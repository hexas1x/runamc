use std::path::{Path, PathBuf};

/// `$XDG_DATA_HOME/runa` (usually `~/.local/share/runa`).
///
/// `RUNA_DATA` (or the GUI-friendly alias `RUNA_ROOT`) overrides the XDG base.
/// Every build lives in `<data root>/instances/<name>/`, so the folder name
/// makes it obvious the data belongs to Runa and stays per-user.
pub fn data_root() -> PathBuf {
    if let Some(path) = std::env::var_os("RUNA_DATA").or_else(|| std::env::var_os("RUNA_ROOT")) {
        return PathBuf::from(path);
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("runa")
}

/// `$XDG_CONFIG_HOME/runa` (usually `~/.config/runa`).
pub fn config_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("RUNA_CONFIG") {
        return PathBuf::from(path);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("runa")
}

/// Default config file: `$XDG_CONFIG_HOME/runa/config.json`.
pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

/// Layout of the launcher's data directory (the "root").
#[derive(Debug, Clone)]
pub struct RootPaths {
    root: PathBuf,
}

impl RootPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub fn asset_indexes_dir(&self) -> PathBuf {
        self.assets_dir().join("indexes")
    }

    pub fn asset_objects_dir(&self) -> PathBuf {
        self.assets_dir().join("objects")
    }

    pub fn asset_log_configs_dir(&self) -> PathBuf {
        self.assets_dir().join("log_configs")
    }

    pub fn runtime_dir(&self) -> PathBuf {
        self.root.join("runtime")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }

    pub fn instance_dir(&self, name: &str) -> PathBuf {
        self.instances_dir().join(name)
    }

    /// Auto-created dedicated servers: `<data root>/servers/<name>/`.
    pub fn servers_dir(&self) -> PathBuf {
        self.root.join("servers")
    }

    pub fn server_dir(&self, name: &str) -> PathBuf {
        self.servers_dir().join(name)
    }

    /// Registry mapping server names to folders (imported servers live anywhere).
    pub fn servers_registry_file(&self) -> PathBuf {
        self.root.join("server-registry.json")
    }
}
