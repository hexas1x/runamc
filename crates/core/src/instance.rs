//! Launcher builds ("instances"), Prism-style: one folder per build that holds
//! the whole game directory — worlds, mods, configs, shaders, datapacks.
//!
//! Layout: `<data root>/instances/<name>/`
//!   runa-instance.json   metadata (version, loader)
//!   mods/ saves/ config/ …  the usual Minecraft folders

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::install::InstallPlan;
use crate::loader::neoforge;
use crate::paths::RootPaths;

/// Metadata file inside every build folder.
pub const META_FILE: &str = "runa-instance.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Loader {
    Vanilla,
    NeoForge,
}

impl Loader {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::NeoForge => "neoforge",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "none" | "vanilla" => Ok(Self::Vanilla),
            "neoforge" | "neo" => Ok(Self::NeoForge),
            other => bail!("unknown loader: {other} (use vanilla or neoforge)"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub name: String,
    /// Minecraft version id, e.g. `1.21.4`.
    pub version: String,
    pub loader: Loader,
    /// Resolved NeoForge version once installed.
    pub loader_version: Option<String>,
    /// Unix timestamp of creation.
    pub created: u64,
}

/// Standard game-directory subfolders created with every build.
pub const GAME_DIRS: [&str; 5] = ["mods", "saves", "config", "resourcepacks", "shaderpacks"];

impl Instance {
    /// Create a build folder and its metadata file.
    pub fn create(root: &RootPaths, name: &str, version: &str, loader: Loader) -> Result<Self> {
        let name = name.trim();
        let version = version.trim();
        validate_name(name)?;
        if version.is_empty() {
            bail!("Minecraft version must not be empty");
        }
        if version.chars().any(|ch| ch.is_control()) {
            bail!("Minecraft version contains control characters");
        }
        let instance = Self {
            name: name.to_string(),
            version: version.to_string(),
            loader,
            loader_version: None,
            created: now(),
        };

        let dir = instance.dir(root);
        if dir.join(META_FILE).exists() {
            bail!("build already exists: {name}");
        }
        for subdir in GAME_DIRS {
            let path = dir.join(subdir);
            std::fs::create_dir_all(&path).with_context(|| format!("create {}", path.display()))?;
        }
        instance.save(root)?;
        Ok(instance)
    }

    /// Whether a build with this name exists on disk.
    pub fn exists(root: &RootPaths, name: &str) -> bool {
        validate_name(name).is_ok() && root.instance_dir(name.trim()).join(META_FILE).is_file()
    }

    pub fn load(root: &RootPaths, name: &str) -> Result<Self> {
        validate_name(name)?;
        let path = root.instance_dir(name).join(META_FILE);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("read {} (is it a Runa build?)", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
    }

    pub fn save(&self, root: &RootPaths) -> Result<()> {
        let path = self.dir(root).join(META_FILE);
        let text = serde_json::to_string_pretty(self).context("serialize build")?;
        std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))
    }

    /// All builds found in `<root>/instances`, sorted by name.
    pub fn list(root: &RootPaths) -> Result<Vec<Self>> {
        let dir = root.instances_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error).with_context(|| format!("read {}", dir.display())),
        };

        let mut builds = Vec::new();
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(instance) = Self::load(root, &name) {
                builds.push(instance);
            }
        }
        builds.sort_by_key(|build| build.name.to_lowercase());
        Ok(builds)
    }

    /// Delete the build folder with everything inside it.
    pub fn remove(root: &RootPaths, name: &str) -> Result<()> {
        validate_name(name)?;
        let dir = root.instance_dir(name);
        if !dir.join(META_FILE).exists() {
            bail!("build not found: {name}");
        }
        std::fs::remove_dir_all(&dir).with_context(|| format!("remove {}", dir.display()))
    }

    /// Game directory for this build (worlds, mods, configs live here).
    pub fn dir(&self, root: &RootPaths) -> PathBuf {
        root.instance_dir(&self.name)
    }

    pub fn mods_dir(&self, root: &RootPaths) -> PathBuf {
        self.dir(root).join("mods")
    }

    pub fn saves_dir(&self, root: &RootPaths) -> PathBuf {
        self.dir(root).join("saves")
    }

    /// Version id used in `<root>/versions` for this build.
    pub fn resolved_version(&self) -> String {
        match (&self.loader, &self.loader_version) {
            (Loader::NeoForge, Some(loader)) => format!("neoforge-{loader}"),
            _ => self.version.clone(),
        }
    }

    /// Install (if needed) the loader and return the download plan.
    pub async fn plan(
        &mut self,
        client: &Client,
        root: &RootPaths,
        with_assets: bool,
        jobs: usize,
    ) -> Result<InstallPlan> {
        match self.loader {
            Loader::Vanilla => InstallPlan::build(client, root, &self.version, with_assets).await,
            Loader::NeoForge => {
                let (loader, version_id) = neoforge::install_stack(
                    client,
                    root,
                    &self.version,
                    self.loader_version.as_deref(),
                    with_assets,
                    jobs,
                )
                .await?;
                if self.loader_version.as_deref() != Some(loader.as_str()) {
                    self.loader_version = Some(loader);
                    self.save(root)?;
                }
                neoforge::plan(client, root, &version_id, with_assets).await
            }
        }
    }
}

/// Folder names must stay safe: no separators, no traversal, no leading dot.
pub fn validate_name(name: &str) -> Result<()> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        bail!("build name must not be empty");
    }
    if trimmed.len() > 64 {
        bail!("build name is too long (max 64 chars)");
    }
    if trimmed.starts_with('.') {
        bail!("build name must not start with a dot");
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        bail!("build name must not contain path separators");
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        bail!("build name must not contain control characters");
    }
    Ok(())
}

/// Build folder path without loading metadata.
pub fn dir_for(root: &RootPaths, name: &str) -> PathBuf {
    root.instance_dir(name)
}

/// True when `path` looks like a build folder.
pub fn is_instance_dir(path: &Path) -> bool {
    path.join(META_FILE).is_file()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> RootPaths {
        let dir = std::env::temp_dir().join(format!("runa-instance-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        RootPaths::new(dir)
    }

    #[test]
    fn creates_lists_and_removes() {
        let root = temp_root("crud");
        let build = Instance::create(&root, " My Pack ", "1.21.4", Loader::NeoForge).unwrap();
        assert_eq!(build.name, "My Pack");
        assert_eq!(build.version, "1.21.4");
        assert_eq!(build.resolved_version(), "1.21.4");
        assert!(Instance::exists(&root, "My Pack"));

        let loaded = Instance::load(&root, "My Pack").unwrap();
        assert_eq!(loaded.name, "My Pack");
        assert!(loaded.mods_dir(&root).is_dir());
        for subdir in GAME_DIRS {
            assert!(loaded.dir(&root).join(subdir).is_dir(), "{subdir} missing");
        }

        let all = Instance::list(&root).unwrap();
        assert_eq!(all.len(), 1);

        Instance::remove(&root, "My Pack").unwrap();
        assert!(Instance::list(&root).unwrap().is_empty());
        assert!(!Instance::exists(&root, "My Pack"));
    }

    #[test]
    fn rejects_empty_version() {
        let root = temp_root("empty-version");
        assert!(Instance::create(&root, "Pack", "  ", Loader::Vanilla).is_err());
    }

    #[test]
    fn rejects_unsafe_names() {
        for name in ["", "..", ".hidden", "a/b", "a\\b"] {
            assert!(validate_name(name).is_err(), "{name} should be rejected");
        }
        assert!(validate_name("Сборка 1").is_ok());
    }
}
