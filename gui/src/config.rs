//! Persistent GUI settings: one small JSON file under `$XDG_CONFIG_HOME/runa`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GuiConfig {
    pub root: Option<String>,
    pub user: Option<String>,
    pub snapshots: bool,
    pub with_assets: Option<bool>,
    pub memory_mb: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub loader: Option<String>,
}

impl GuiConfig {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("runa/gui.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_disk() {
        let dir = std::env::temp_dir().join("runa-gui-config-test");
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let _ = std::fs::remove_file(GuiConfig::path());

        let config = GuiConfig {
            root: Some("/tmp/runa".into()),
            user: Some("Steve".into()),
            snapshots: true,
            with_assets: Some(false),
            memory_mb: Some(8192),
            width: Some(1280),
            height: Some(720),
            loader: Some("neoforge".into()),
        };
        config.save().expect("save");

        let loaded = GuiConfig::load();
        assert_eq!(loaded.memory_mb, Some(8192));
        assert_eq!(loaded.loader.as_deref(), Some("neoforge"));
        assert!(loaded.snapshots);
    }
}
