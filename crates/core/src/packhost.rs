//! Tiny read-only HTTP server that shares one resource pack `.zip` over the
//! local network / ZeroTier so joining Minecraft clients can download it.
//!
//! Only a single fixed path (`/resourcepack.zip`) is served; everything else
//! gets 404. No directory listing, uploads or path traversal are possible.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// Path clients download the pack from.
pub const PACK_PATH: &str = "/resourcepack.zip";

/// Running HTTP pack host. Stops when [`PackHost::stop`] is called or dropped.
pub struct PackHost {
    /// URL clients should use (`http://host:port/resourcepack.zip`).
    pub url: String,
    /// Actual bound address.
    pub addr: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
}

impl PackHost {
    /// Serve `file` on `0.0.0.0:<port>` (`port` 0 picks a free port).
    /// `host` is the address clients should connect to (ZeroTier IP, LAN IP…).
    pub async fn start(file: PathBuf, host: impl Into<String>, port: u16) -> Result<Self> {
        let file = file
            .canonicalize()
            .with_context(|| format!("open resource pack {}", file.display()))?;
        if !file.is_file() {
            anyhow::bail!("resource pack is not a file: {}", file.display());
        }
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
            .await
            .with_context(|| format!("bind resource pack host on port {port}"))?;
        let addr = listener.local_addr()?;
        let host = host.into();
        let host = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host
        };
        let url = format!("http://{host}:{}{PACK_PATH}", addr.port());
        let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
        let shared = Arc::new(file);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop_rx => break,
                    accepted = listener.accept() => match accepted {
                        Ok((stream, _peer)) => {
                            let file = shared.clone();
                            tokio::spawn(async move {
                                let _ = serve_connection(stream, file).await;
                            });
                        }
                        Err(_) => break,
                    }
                }
            }
        });

        Ok(Self {
            url,
            addr,
            stop: Some(stop_tx),
        })
    }

    /// Stop serving.
    pub fn stop(mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

impl Drop for PackHost {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

/// Best default host to put in the URL: selected/first ready ZeroTier network,
/// then the machine's LAN IPv4, then loopback as a last resort.
pub fn default_host(network: Option<&str>) -> String {
    if let Some(addr) = crate::net::zerotier_ipv4(network) {
        return addr;
    }
    if let Some(addr) = lan_ipv4() {
        return addr.to_string();
    }
    "127.0.0.1".to_string()
}

/// IPv4 address of the interface used for the default route.
pub fn lan_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // UDP connect sends no packets; it only asks the kernel for a route.
    socket.connect((Ipv4Addr::new(8, 8, 8, 8), 80)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(addr) if !addr.is_loopback() && !addr.is_unspecified() => Some(addr),
        _ => None,
    }
}

async fn serve_connection(mut stream: TcpStream, file: Arc<PathBuf>) -> Result<()> {
    let mut buffer = vec![0u8; 8192];
    let mut read = 0usize;
    loop {
        if read == buffer.len() {
            break;
        }
        let count =
            match tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buffer[read..]))
                .await
            {
                Ok(Ok(count)) => count,
                _ => break,
            };
        if count == 0 {
            break;
        }
        read += count;
        if buffer[..read].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let request = String::from_utf8_lossy(&buffer[..read]);
    let mut lines = request.lines();
    let mut parts = lines.next().unwrap_or("").split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    let path = target.split('?').next().unwrap_or(target);

    if method != "GET" && method != "HEAD" {
        write_response(
            &mut stream,
            405,
            "Method Not Allowed",
            "text/plain",
            b"",
            method == "HEAD",
        )
        .await?;
        return Ok(());
    }
    if path != PACK_PATH && path != "/" {
        write_response(
            &mut stream,
            404,
            "Not Found",
            "text/plain",
            b"not found",
            method == "HEAD",
        )
        .await?;
        return Ok(());
    }

    let mut source = match tokio::fs::File::open(file.as_ref()).await {
        Ok(source) => source,
        Err(_) => {
            write_response(
                &mut stream,
                500,
                "Internal Server Error",
                "text/plain",
                b"",
                method == "HEAD",
            )
            .await?;
            return Ok(());
        }
    };
    let length = match source.metadata().await {
        Ok(meta) => meta.len(),
        Err(_) => {
            write_response(
                &mut stream,
                500,
                "Internal Server Error",
                "text/plain",
                b"",
                method == "HEAD",
            )
            .await?;
            return Ok(());
        }
    };
    write_headers(&mut stream, 200, "OK", "application/zip", length).await?;
    if method != "HEAD" {
        tokio::io::copy(&mut source, &mut stream).await?;
    }
    stream.flush().await?;
    let _ = tokio::time::timeout(Duration::from_secs(1), stream.shutdown()).await;
    Ok(())
}

async fn write_response(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    head_only: bool,
) -> Result<()> {
    write_headers(stream, code, reason, content_type, body.len() as u64).await?;
    if !head_only && !body.is_empty() {
        stream.write_all(body).await?;
    }
    stream.flush().await?;
    Ok(())
}

async fn write_headers(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    content_type: &str,
    length: u64,
) -> Result<()> {
    let header = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(header.as_bytes()).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn serves_pack_and_rejects_other_paths() {
        let dir = std::env::temp_dir().join(format!("runa-packhost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("pack.zip");
        std::fs::write(&file, b"PK-fake-pack").unwrap();

        let host = PackHost::start(file, "127.0.0.1", 0).await.unwrap();
        assert!(host.url.starts_with("http://127.0.0.1:"));
        let port = host.addr.port();

        let client = reqwest::Client::new();
        let response = client.get(&host.url).send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "application/zip");
        assert_eq!(response.bytes().await.unwrap().as_ref(), b"PK-fake-pack");

        let missing = client
            .get(format!("http://127.0.0.1:{port}/etc/passwd"))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status(), 404);

        let head = client.head(&host.url).send().await.unwrap();
        assert_eq!(head.status(), 200);
        assert!(head.bytes().await.unwrap().is_empty());

        host.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
