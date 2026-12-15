//! Native extraction and process launch (with log teeing).

use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, Result, anyhow};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use crate::command::LaunchCommand;
use crate::install::NativeJar;

/// Unpack old-style native jars into `natives_dir`, honouring each `exclude`.
pub fn extract_natives(natives_dir: &Path, natives: &[NativeJar]) -> Result<()> {
    if natives_dir.exists() {
        std::fs::remove_dir_all(natives_dir)
            .with_context(|| format!("clear {}", natives_dir.display()))?;
    }
    std::fs::create_dir_all(natives_dir)?;

    for native in natives {
        let file = std::fs::File::open(&native.path)
            .with_context(|| format!("open native {}", native.path.display()))?;
        let mut archive = zip::ZipArchive::new(file)
            .with_context(|| format!("read native {}", native.path.display()))?;

        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let name = entry.name().to_string();

            if name.ends_with('/') || name.contains("..") {
                continue;
            }
            if native.exclude.iter().any(|prefix| name.starts_with(prefix)) {
                continue;
            }

            let out = natives_dir.join(&name);
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut target = std::fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut target)?;
        }
    }

    Ok(())
}

/// Spawn the game, tee stdout/stderr to the console and a log file, and wait.
pub async fn launch(command: &LaunchCommand, log_path: &Path) -> Result<i32> {
    if let Some(parent) = log_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let mut child = tokio::process::Command::new(&command.program)
        .args(&command.args)
        .current_dir(&command.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("spawn {}", command.program.display()))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("missing stdout pipe"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| anyhow!("missing stderr pipe"))?;

    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let stdout_pump = tokio::spawn(pump(stdout, tx.clone(), false));
    let stderr_pump = tokio::spawn(pump(stderr, tx, true));

    let log_path = log_path.to_path_buf();
    let writer = tokio::spawn(async move {
        let mut file = tokio::fs::File::create(&log_path).await?;
        while let Some(line) = rx.recv().await {
            file.write_all(line.as_bytes()).await?;
            file.write_all(b"\n").await?;
        }
        file.flush().await?;
        Ok::<(), std::io::Error>(())
    });

    let status = child.wait().await.context("wait for Minecraft")?;
    let _ = stdout_pump.await;
    let _ = stderr_pump.await;
    let _ = writer.await;

    Ok(status.code().unwrap_or(-1))
}

async fn pump<R>(
    reader: R,
    tx: mpsc::UnboundedSender<String>,
    is_stderr: bool,
) -> std::io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
{
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        if is_stderr {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
        let _ = tx.send(line);
    }
    Ok(())
}

/// Warn when the version bundles the legacy narrator native but the system
/// lacks `flite` — without it the in-game narrator is completely silent.
pub fn warn_if_narrator_unavailable(version: &crate::meta::version::VersionJson) {
    if !cfg!(target_os = "linux") {
        return;
    }

    let uses_narrator = version
        .libraries
        .iter()
        .any(|library| library.name.contains("text2speech"));
    if !uses_narrator || flite_available() {
        return;
    }

    eprintln!(
        "warning: system flite (libflite.so.1) not found — the in-game narrator \
         will be silent."
    );
    eprintln!(
        "         install it: Arch: sudo pacman -S flite | Debian/Ubuntu: \
         sudo apt install flite"
    );
}

fn flite_available() -> bool {
    if let Ok(output) = std::process::Command::new("ldconfig").arg("-p").output()
        && String::from_utf8_lossy(&output.stdout).contains("libflite.so.1")
    {
        return true;
    }

    [
        "/usr/lib/libflite.so.1",
        "/usr/lib64/libflite.so.1",
        "/usr/lib/x86_64-linux-gnu/libflite.so.1",
        "/lib/libflite.so.1",
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists())
}
