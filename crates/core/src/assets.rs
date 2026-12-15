//! Asset index (`assets/indexes/<id>.json`).

use std::collections::HashMap;

use serde::Deserialize;

/// Base URL for asset objects.
pub const RESOURCES_BASE: &str = "https://resources.download.minecraft.net";

/// Parsed asset index.
#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    /// Legacy layout (pre-1.7.3): objects are copied into `virtual/`.
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    /// Legacy layout: objects are mapped into `resources/`.
    #[serde(default, rename = "map_to_resources")]
    pub map_to_resources: bool,
}

/// One asset object.
#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    #[serde(default)]
    pub size: u64,
}

impl AssetObject {
    /// Relative path under `assets/objects/` (`ab/abcdef…`).
    pub fn relative_path(&self) -> String {
        let prefix = self.hash.get(..2).unwrap_or(&self.hash);
        format!("{prefix}/{}", self.hash)
    }
}
