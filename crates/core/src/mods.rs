//! Mod downloads through the public Modrinth API.
//!
//! Only the official API is used: `https://api.modrinth.com/v2`. Files go
//! straight into `<build>/mods` and are verified by SHA1.

use std::path::PathBuf;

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

fn facets(mc: &str, loader: Loader) -> String {
    let mut parts = vec![
        "[\"project_type:mod\"]".to_string(),
        format!("[\"versions:{mc}\"]"),
    ];
    if let Some(category) = loader_category(loader) {
        parts.push(format!("[\"categories:{category}\"]"));
    }
    format!("[{}]", parts.join(","))
}

/// Search mods compatible with the build's version and loader.
pub async fn search(
    client: &Client,
    query: &str,
    mc: &str,
    loader: Loader,
    limit: usize,
) -> Result<Vec<ModHit>> {
    let url = format!("{API}/search");
    let response = client
        .get(&url)
        .query(&[
            ("query", query.to_string()),
            ("limit", limit.clamp(1, 50).to_string()),
            ("facets", facets(mc, loader)),
        ])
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
    let url = format!("{API}/project/{project}/version");
    let loaders = match loader_category(instance.loader) {
        Some(loader) => format!("[\"{loader}\"]"),
        None => "[\"minecraft\"]".to_string(),
    };

    let versions = client
        .get(&url)
        .query(&[
            ("game_versions", format!("[\"{}\"]", instance.version)),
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
        .with_context(|| format!("{project} has no build for {}", instance.version))?;

    let file = version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .with_context(|| format!("{project} version has no files"))?;

    if !file.filename.ends_with(".jar") {
        bail!("{project} file is not a jar: {}", file.filename);
    }

    let dest = instance.mods_dir(root).join(&file.filename);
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
    let dir = instance.mods_dir(root);
    let entries = match std::fs::read_dir(&dir) {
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

/// Remove a mod by file name (must stay inside `mods/`).
pub fn remove(root: &RootPaths, instance: &Instance, file: &str) -> Result<()> {
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        bail!("invalid mod file name: {file}");
    }
    let path = instance.mods_dir(root).join(file);
    std::fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))
}
