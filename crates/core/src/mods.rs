//! Mods through the public Modrinth API.
//!
//! This is the mod-flavoured facade over [`crate::content`]; builds, servers
//! and the GUI keep using these helpers unchanged.

use std::path::Path;

use anyhow::Result;
use reqwest::Client;

use crate::content::{self, ContentKind};
use crate::instance::{Instance, Loader};
use crate::paths::RootPaths;

pub use crate::content::{ContentHit as ModHit, InstalledContent as InstalledMod};

/// Search mods compatible with the build's version and loader.
pub async fn search(
    client: &Client,
    query: &str,
    mc: &str,
    loader: Loader,
    limit: usize,
) -> Result<Vec<ModHit>> {
    content::search(ContentKind::Mod, client, query, mc, loader, limit).await
}

/// Download the newest compatible file of `project` into the build's `mods/`.
pub async fn install(
    client: &Client,
    root: &RootPaths,
    instance: &Instance,
    project: &str,
) -> Result<InstalledMod> {
    install_into(
        client,
        &instance.version,
        instance.loader,
        &instance.mods_dir(root),
        project,
    )
    .await
}

/// Download a mod into an explicit `mods/` folder (builds, servers, …).
pub async fn install_into(
    client: &Client,
    mc_version: &str,
    loader: Loader,
    mods_dir: &Path,
    project: &str,
) -> Result<InstalledMod> {
    content::install(
        ContentKind::Mod,
        client,
        mc_version,
        loader,
        mods_dir,
        project,
    )
    .await
}

/// Mods currently present in the build folder (`.jar` files only).
pub fn list(root: &RootPaths, instance: &Instance) -> Result<Vec<String>> {
    list_dir(&instance.mods_dir(root))
}

pub fn list_dir(dir: &Path) -> Result<Vec<String>> {
    content::list(ContentKind::Mod, dir)
}

/// Copy a locally downloaded `.jar` into the build's `mods/` folder.
pub fn install_file(root: &RootPaths, instance: &Instance, source: &Path) -> Result<String> {
    install_file_into(instance.loader, &instance.mods_dir(root), source)
}

pub fn install_file_into(loader: Loader, dir: &Path, source: &Path) -> Result<String> {
    content::install_file(ContentKind::Mod, loader, dir, source)
}

/// Remove a mod by file name (must stay inside `mods/`).
pub fn remove(root: &RootPaths, instance: &Instance, file: &str) -> Result<()> {
    remove_in(&instance.mods_dir(root), file)
}

pub fn remove_in(dir: &Path, file: &str) -> Result<()> {
    content::remove(dir, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> RootPaths {
        let dir = std::env::temp_dir().join(format!("runa-mods-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        RootPaths::new(dir)
    }

    #[test]
    fn manual_mod_copy_and_loader_check() {
        let root = temp_root("manual");
        let vanilla = Instance::create(&root, "Vanilla", "1.21.4", Loader::Vanilla).unwrap();
        let source = root.root().join("example.jar");
        std::fs::create_dir_all(root.root()).unwrap();
        std::fs::write(&source, b"jar").unwrap();
        assert!(install_file(&root, &vanilla, &source).is_err());

        let neo = Instance::create(&root, "Neo", "1.21.4", Loader::NeoForge).unwrap();
        assert_eq!(install_file(&root, &neo, &source).unwrap(), "example.jar");
        assert!(neo.mods_dir(&root).join("example.jar").is_file());
        assert_eq!(list(&root, &neo).unwrap(), vec!["example.jar"]);

        let bad = root.root().join("notes.txt");
        std::fs::write(&bad, b"text").unwrap();
        assert!(install_file(&root, &neo, &bad).is_err());

        remove(&root, &neo, "example.jar").unwrap();
        assert!(list(&root, &neo).unwrap().is_empty());
    }
}
