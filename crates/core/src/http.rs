//! Minimal HTTP layer: a shared client plus retrying byte/JSON fetches.

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde::de::DeserializeOwned;

const MAX_ATTEMPTS: u32 = 3;

/// Build the shared HTTP client (rustls, gzip, sane timeouts).
pub fn client() -> Result<Client> {
    Client::builder()
        .user_agent(concat!("Runa/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .context("build HTTP client")
}

/// Fetch a URL as raw bytes, retrying on transport errors and non-2xx replies.
pub async fn get_bytes(client: &Client, url: &str) -> Result<Vec<u8>> {
    let mut last_err = None;

    for attempt in 1..=MAX_ATTEMPTS {
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                return resp
                    .bytes()
                    .await
                    .map(|b| b.to_vec())
                    .with_context(|| format!("read body of {url}"));
            }
            Ok(resp) => last_err = Some(anyhow!("GET {url}: HTTP {}", resp.status())),
            Err(err) => last_err = Some(anyhow!("GET {url}: {err}")),
        }

        if attempt < MAX_ATTEMPTS {
            tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt))).await;
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow!("GET {url}: unknown error")))
}

/// Fetch a URL and deserialize the JSON body.
pub async fn get_json<T: DeserializeOwned>(client: &Client, url: &str) -> Result<T> {
    let bytes = get_bytes(client, url).await?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse JSON from {url}"))
}
