//! Download engine: SHA1-verified, resumable, concurrent file fetches.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use futures::StreamExt;
use reqwest::Client;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

const MAX_ATTEMPTS: u32 = 4;

/// A single file to download.
#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    /// Expected lowercase hex SHA1, if known.
    pub sha1: Option<String>,
    /// Expected size in bytes, if known.
    pub size: Option<u64>,
    /// Human-readable label for progress output.
    pub label: String,
}

impl DownloadTask {
    pub fn new(
        url: impl Into<String>,
        dest: impl Into<PathBuf>,
        sha1: Option<String>,
        size: Option<u64>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            sha1,
            size,
            label: label.into(),
        }
    }
}

/// Download many files concurrently, calling `on_done` after each one.
pub async fn execute_downloads(
    client: &Client,
    tasks: Vec<DownloadTask>,
    jobs: usize,
    on_done: &(impl Fn(&DownloadTask) + Sync),
) -> Result<()> {
    let stream = futures::stream::iter(tasks)
        .map(|task| async move {
            let result = download(client, &task).await;
            on_done(&task);
            result
        })
        .buffer_unordered(jobs.max(1));

    futures::pin_mut!(stream);

    while let Some(result) = stream.next().await {
        result?;
    }

    Ok(())
}

/// Download one file. Skips it when the destination already matches `sha1`.
pub async fn download(client: &Client, task: &DownloadTask) -> Result<()> {
    if let Some(expected) = &task.sha1
        && task.dest.exists()
        && file_sha1(&task.dest).await? == *expected
    {
        return Ok(());
    }

    if let Some(parent) = task.dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("create {}", parent.display()))?;
    }

    let tmp = part_path(&task.dest);
    let mut last_err = None;

    for attempt in 1..=MAX_ATTEMPTS {
        match download_once(client, &task.url, &tmp, task.sha1.as_deref()).await {
            Ok(()) => {
                tokio::fs::rename(&tmp, &task.dest)
                    .await
                    .with_context(|| format!("move download into {}", task.dest.display()))?;
                return Ok(());
            }
            Err(err) => {
                last_err = Some(err);
                let _ = tokio::fs::remove_file(&tmp).await;
                if attempt < MAX_ATTEMPTS {
                    tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt))).await;
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("download failed: {}", task.url)))
}

async fn download_once(
    client: &Client,
    url: &str,
    tmp: &Path,
    expected_sha1: Option<&str>,
) -> Result<()> {
    let mut response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("GET {url}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(anyhow!("GET {url}: HTTP {status}"));
    }

    let mut file = tokio::fs::File::create(tmp)
        .await
        .with_context(|| format!("create {}", tmp.display()))?;
    let mut hasher = Sha1::new();

    while let Some(chunk) = response
        .chunk()
        .await
        .with_context(|| format!("read body of {url}"))?
    {
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .with_context(|| format!("write {}", tmp.display()))?;
    }

    file.flush().await.context("flush download")?;
    drop(file);

    if let Some(expected) = expected_sha1 {
        let actual = hex::encode(hasher.finalize());
        if actual != expected {
            return Err(anyhow!(
                "SHA1 mismatch for {url}: expected {expected}, got {actual}"
            ));
        }
    }

    Ok(())
}

async fn file_sha1(path: &Path) -> Result<String> {
    let bytes = tokio::fs::read(path)
        .await
        .with_context(|| format!("read {}", path.display()))?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.as_os_str().to_os_string();
    name.push(".part");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_path_appends_suffix() {
        assert_eq!(
            part_path(Path::new("/tmp/a/b.jar")),
            PathBuf::from("/tmp/a/b.jar.part")
        );
    }
}
