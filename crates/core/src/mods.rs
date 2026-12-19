//! Mod downloads through the public Modrinth API.
//!
//! Only the official API is used: `https://api.modrinth.com/v2`. Files go
//! straight into `<build>/mods` and are verified by SHA1.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Deserialize;

use crate::download::{DownloadTask, download};
use crate::instance::{Instance, Loader};
use crate::paths::RootPaths;

const API: &str = "https://api.modrinth.com/v2";

/// One search result, ready for a UI list.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ModHit {
    pub slug: String,
    pub title: String,
    pub description: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
}

#[derive(Deserialize)]
struct SearchResponse {
    hits: Vec<SearchHit>,
}

#[derive(Deserialize)]
struct SearchHit {
    slug: String,
    title: String,
    description: String,
    downloads: u64,
    icon_url: Option<String>,
}

#[derive(Deserialize)]
struct Version {
    version_number: String,
    files: Vec<VersionFile>,
}

#[derive(Deserialize)]
struct VersionFile {
    url: String,
    filename: String,
    primary: bool,
    hashes: Hashes,
}

#[derive(Deserialize)]
struct Hashes {
    sha1: Option<String>,
}

/// A mod file that was written into the build.
#[derive(Debug, Clone)]
pub struct InstalledMod {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
}

fn loader_category(loader: Loader) -> Option<&'static str> {
    match loader {
        Loader::Vanilla => None,
        Loader::NeoForge => Some("neoforge"),
    }
}

fn require_loader(loader: Loader) -> Result<&'static str> {
    loader_category(loader).ok_or_else(|| {
        anyhow::anyhow!(
            "this build is vanilla and cannot load mods; create a build with a loader (neoforge)"
        )
    })
}

fn facets(mc: &str, loader: Loader) -> Result<String> {
    let category = require_loader(loader)?;
    let parts = [
        "[\"project_type:mod\"]".to_string(),
        format!("[\"versions:{mc}\"]"),
        format!("[\"categories:{category}\"]"),
    ];
    Ok(format!("[{}]", parts.join(",")))
}

/// Query parameters for Modrinth search: empty query returns popular mods.
pub(crate) fn search_params(
    query: &str,
    limit: usize,
    facets: String,
) -> Vec<(&'static str, String)> {
    let mut params = vec![
        ("limit", limit.clamp(1, 100).to_string()),
        ("facets", facets),
    ];
    let query = query.trim();
    if query.is_empty() {
        params.push(("index", "downloads".to_string()));
    } else {
        params.push(("query", query.to_string()));
        params.push(("index", "relevance".to_string()));
    }
    params
}

/// Search mods compatible with the build's version and loader.
pub async fn search(
    client: &Client,
    query: &str,
    mc: &str,
    loader: Loader,
    limit: usize,
) -> Result<Vec<ModHit>> {
    let facets = facets(mc, loader)?;
    let params = search_params(query, limit, facets);
    let url = format!("{API}/search");
    let response = client
        .get(&url)
        .query(&params)
        .send()
        .await
        .context("search Modrinth")?
        .error_for_status()
        .context("Modrinth search failed")?
        .json::<SearchResponse>()
        .await
        .context("parse Modrinth search")?;

    Ok(response
        .hits
        .into_iter()
        .map(|hit| ModHit {
            slug: hit.slug,
            title: hit.title,
            description: hit.description,
            downloads: hit.downloads,
            icon_url: hit.icon_url,
        })
        .collect())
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
    let category = require_loader(loader)?;
    let url = format!("{API}/project/{project}/version");
    let loaders = format!("[\"{category}\"]");

    let versions = client
        .get(&url)
        .query(&[
            ("game_versions", format!("[\"{mc_version}\"]")),
            ("loaders", loaders),
        ])
        .send()
        .await
        .with_context(|| format!("fetch versions for {project}"))?
        .error_for_status()
        .with_context(|| format!("no compatible files for {project}"))?
        .json::<Vec<Version>>()
        .await
        .context("parse Modrinth versions")?;

    let version = versions
        .into_iter()
        .next()
        .with_context(|| format!("{project} has no build for {mc_version}"))?;

    let file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .with_context(|| format!("{project} version has no files"))?;

    if !file.filename.ends_with(".jar") {
        bail!("{project} file is not a jar: {}", file.filename);
    }

    let dest = mods_dir.join(&file.filename);
    let task = DownloadTask {
        url: file.url.clone(),
        dest: dest.clone(),
        sha1: file.hashes.sha1.clone(),
        size: None,
        label: format!("{project} {}", version.version_number),
    };
    download(client, &task).await?;

    Ok(InstalledMod {
        name: project.to_string(),
        version: version.version_number,
        path: dest,
    })
}

/// Mods currently present in the build folder (`.jar` files only).
pub fn list(root: &RootPaths, instance: &Instance) -> Result<Vec<String>> {
    list_dir(&instance.mods_dir(root))
}

pub fn list_dir(dir: &Path) -> Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("read {}", dir.display())),
    };

    let mut mods: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".jar") || name.ends_with(".jar.disabled"))
        .collect();
    mods.sort();
    Ok(mods)
}

/// Copy a locally downloaded `.jar` into the build's `mods/` folder.
pub fn install_file(
    root: &RootPaths,
    instance: &Instance,
    source: &std::path::Path,
) -> Result<String> {
    install_file_into(instance.loader, &instance.mods_dir(root), source)
}

pub fn install_file_into(loader: Loader, dir: &Path, source: &Path) -> Result<String> {
    require_loader(loader)?;
    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("invalid mod file path: {}", source.display()))?;
    if !file_name.ends_with(".jar") {
        bail!("mod file must be a .jar: {file_name}");
    }

    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let dest = dir.join(file_name);
    if dest != source {
        std::fs::copy(source, &dest)
            .with_context(|| format!("copy {} to {}", source.display(), dest.display()))?;
    }
    Ok(file_name.to_string())
}

/// Remove a mod by file name (must stay inside `mods/`).
pub fn remove(root: &RootPaths, instance: &Instance, file: &str) -> Result<()> {
    remove_in(&instance.mods_dir(root), file)
}

pub fn remove_in(dir: &Path, file: &str) -> Result<()> {
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        bail!("invalid mod file name: {file}");
    }
    let path = dir.join(file);
    std::fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))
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
    fn search_params_default_to_popular() {
        let params = search_params("  ", 250, "[]".into());
        assert!(params.contains(&("index", "downloads".to_string())));
        assert!(params.contains(&("limit", "100".to_string())));
        assert!(!params.iter().any(|(key, _)| *key == "query"));

        let params = search_params(" jei ", 10, "[]".into());
        assert!(params.contains(&("query", "jei".to_string())));
        assert!(params.contains(&("index", "relevance".to_string())));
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
