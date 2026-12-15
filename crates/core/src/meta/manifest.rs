//! The official version manifest (`version_manifest_v2.json`).

use anyhow::{Context, Result};
use reqwest::Client;
use serde::Deserialize;

use crate::http;

/// Canonical URL of the version manifest.
pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Parsed version manifest.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionEntry>,
}

/// The "latest" block: ids of the newest release and snapshot.
#[derive(Debug, Clone, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

/// A single version listed in the manifest.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    pub time: String,
}

impl VersionManifest {
    /// Download and parse the manifest.
    pub async fn fetch(client: &Client) -> Result<Self> {
        http::get_json(client, VERSION_MANIFEST_URL)
            .await
            .context("fetch version manifest")
    }

    /// Look up a version entry by its id (e.g. `1.21.4`).
    pub fn find(&self, id: &str) -> Option<&VersionEntry> {
        self.versions.iter().find(|v| v.id == id)
    }
}
