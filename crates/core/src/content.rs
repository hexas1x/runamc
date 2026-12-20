//! Modrinth content: mods, resource packs and shader packs.
//!
//! Only the official API is used: `https://api.modrinth.com/v2`. Files go
//! straight into the matching game folder (`mods/`, `resourcepacks/`,
//! `shaderpacks/`) and are verified by SHA1.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Deserialize;
use sha1::{Digest, Sha1};

use crate::download::{DownloadTask, download};
use crate::instance::Loader;

const API: &str = "https://api.modrinth.com/v2";

/// Kind of Modrinth project a build or server folder can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Mod,
    ResourcePack,
    Shader,
}

impl ContentKind {
    /// Modrinth `project_type` value.
    pub fn project_type(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::ResourcePack => "resourcepack",
            Self::Shader => "shader",
        }
    }

    /// Game-directory folder that holds this content.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resourcepacks",
            Self::Shader => "shaderpacks",
        }
    }

    /// Human-readable plural used in CLI messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resource packs",
            Self::Shader => "shader packs",
        }
    }

    /// Stable key shared by the GUI, CLI and API (`mods|resourcepacks|shaders`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::ResourcePack => "resourcepacks",
            Self::Shader => "shaders",
        }
    }

    /// Parse the stable key (accepts a few friendly aliases).
    pub fn parse_key(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "mod" | "mods" => Some(Self::Mod),
            "resourcepack" | "resourcepacks" | "resource-pack" | "resource-packs" | "rp" => {
                Some(Self::ResourcePack)
            }
            "shader" | "shaders" | "shaderpack" | "shaderpacks" | "shader-pack"
            | "shader-packs" => Some(Self::Shader),
            _ => None,
        }
    }

    /// File suffixes accepted by `list` (including disabled files).
    fn list_suffixes(self) -> &'static [&'static str] {
        match self {
            Self::Mod => &[".jar", ".jar.disabled"],
            Self::ResourcePack | Self::Shader => &[".zip", ".zip.disabled"],
        }
    }

    /// File suffix required when copying a local file in.
    fn file_suffix(self) -> &'static str {
        match self {
            Self::Mod => ".jar",
            Self::ResourcePack | Self::Shader => ".zip",
        }
    }

    /// Modrinth loader tag used to filter versions. Resource packs are
    /// loader-independent; mods and shaders need a loader that can load them.
    fn loader_tag(self, loader: Loader) -> Result<Option<&'static str>> {
        match self {
            Self::Mod => require_loader(self, loader).map(|()| Some("neoforge")),
            Self::Shader => require_loader(self, loader).map(|()| Some("iris")),
            Self::ResourcePack => Ok(None),
        }
    }
}

fn require_loader(kind: ContentKind, loader: Loader) -> Result<()> {
    if loader == Loader::Vanilla {
        bail!(
            "this build is vanilla and cannot use {}; create a build with a loader (neoforge)",
            kind.label()
        );
    }
    Ok(())
}

/// One search result, ready for a UI list.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ContentHit {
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

/// A content file that was written into the game folder.
#[derive(Debug, Clone)]
pub struct InstalledContent {
    pub name: String,
    pub version: String,
    pub path: PathBuf,
}

fn facets(kind: ContentKind, mc: &str, loader: Loader) -> Result<String> {
    let mut parts = vec![
        format!("[\"project_type:{}\"]", kind.project_type()),
        format!("[\"versions:{mc}\"]"),
    ];
    if let Some(tag) = kind.loader_tag(loader)? {
        parts.push(format!("[\"categories:{tag}\"]"));
    }
    Ok(format!("[{}]", parts.join(",")))
}

/// Query parameters for Modrinth search: empty query returns popular projects.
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

/// Search Modrinth for content compatible with the build's version and loader.
pub async fn search(
    kind: ContentKind,
    client: &Client,
    query: &str,
    mc: &str,
    loader: Loader,
    limit: usize,
) -> Result<Vec<ContentHit>> {
    let facets = facets(kind, mc, loader)?;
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
        .map(|hit| ContentHit {
            slug: hit.slug,
            title: hit.title,
            description: hit.description,
            downloads: hit.downloads,
            icon_url: hit.icon_url,
        })
        .collect())
}

/// Download the newest compatible file of `project` into `dir`.
pub async fn install(
    kind: ContentKind,
    client: &Client,
    mc_version: &str,
    loader: Loader,
    dir: &Path,
    project: &str,
) -> Result<InstalledContent> {
    let loader_tag = kind.loader_tag(loader)?;
    let url = format!("{API}/project/{project}/version");

    let mut request = client
        .get(&url)
        .query(&[("game_versions", format!("[\"{mc_version}\"]"))]);
    if let Some(tag) = loader_tag {
        request = request.query(&[("loaders", format!("[\"{tag}\"]"))]);
    }

    let versions = request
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

    if !file.filename.ends_with(kind.file_suffix()) {
        bail!(
            "{project} file is not a {}: {}",
            kind.file_suffix(),
            file.filename
        );
    }

    let dest = dir.join(&file.filename);
    let task = DownloadTask {
        url: file.url.clone(),
        dest: dest.clone(),
        sha1: file.hashes.sha1.clone(),
        size: None,
        label: format!("{project} {}", version.version_number),
    };
    download(client, &task).await?;

    Ok(InstalledContent {
        name: project.to_string(),
        version: version.version_number,
        path: dest,
    })
}

/// Content files currently present in `dir` (enabled and disabled).
pub fn list(kind: ContentKind, dir: &Path) -> Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("read {}", dir.display())),
    };

    let mut files: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| {
            kind.list_suffixes()
                .iter()
                .any(|suffix| name.ends_with(suffix))
        })
        .collect();
    files.sort();
    Ok(files)
}

/// Copy a locally downloaded file into `dir`.
pub fn install_file(
    kind: ContentKind,
    loader: Loader,
    dir: &Path,
    source: &Path,
) -> Result<String> {
    if kind != ContentKind::ResourcePack {
        require_loader(kind, loader)?;
    }
    let file_name = source
        .file_name()
        .and_then(|name| name.to_str())
        .with_context(|| format!("invalid {} file path: {}", kind.label(), source.display()))?;
    if !file_name.ends_with(kind.file_suffix()) {
        bail!(
            "{} file must be a {}: {file_name}",
            kind.label(),
            kind.file_suffix()
        );
    }

    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let dest = dir.join(file_name);
    if dest != source {
        std::fs::copy(source, &dest)
            .with_context(|| format!("copy {} to {}", source.display(), dest.display()))?;
    }
    Ok(file_name.to_string())
}

/// Outcome of copying a folder of local files into `dir`.
#[derive(Debug, Default, Clone)]
pub struct FolderImport {
    /// Files copied into `dir` under their original name.
    pub copied: Vec<String>,
    /// Files skipped because an identical file (same SHA1) is already present.
    pub duplicates: Vec<String>,
    /// Files copied under a different name because the original name was taken.
    pub renamed: Vec<(String, String)>,
    /// Entries skipped because they are not content files of this kind.
    pub ignored: Vec<String>,
}

impl FolderImport {
    /// Total number of files written into the destination folder.
    pub fn added(&self) -> usize {
        self.copied.len() + self.renamed.len()
    }
}

/// Copy every matching content file from a folder into `dir`.
///
/// Duplicates are detected by content hash: if `dir` already holds a file with
/// the same SHA1 the source file is skipped, so importing the same folder twice
/// (or a folder that overlaps the destination) never creates copies. When a
/// different file already uses the source name, the new file gets a numbered
/// suffix (`name (2).jar`) instead of overwriting it.
pub fn install_folder(
    kind: ContentKind,
    loader: Loader,
    dir: &Path,
    source: &Path,
) -> Result<FolderImport> {
    if kind != ContentKind::ResourcePack {
        require_loader(kind, loader)?;
    }
    let metadata =
        std::fs::metadata(source).with_context(|| format!("read {}", source.display()))?;
    if !metadata.is_dir() {
        bail!("{} is not a folder", source.display());
    }

    let mut result = FolderImport::default();
    let mut sources: Vec<PathBuf> = Vec::new();
    let entries =
        std::fs::read_dir(source).with_context(|| format!("read folder {}", source.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_file() && name.ends_with(kind.file_suffix()) {
            sources.push(path);
        } else {
            result.ignored.push(name);
        }
    }
    sources.sort();

    std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;

    // Hashes of everything already in the destination, for duplicate detection.
    let mut known: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !path.is_file() || !name.ends_with(kind.file_suffix()) {
                continue;
            }
            if let Ok(hash) = file_sha1(&path) {
                known.push((hash, name));
            }
        }
    }

    for path in sources {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let hash = file_sha1(&path)?;
        if known.iter().any(|(known_hash, _)| *known_hash == hash) {
            result.duplicates.push(name);
            continue;
        }

        let mut dest = dir.join(&name);
        let mut stored = name.clone();
        if dest.exists() {
            stored = unique_name(dir, kind.file_suffix(), &name);
            dest = dir.join(&stored);
            result.renamed.push((name, stored.clone()));
        } else {
            result.copied.push(stored.clone());
        }
        std::fs::copy(&path, &dest)
            .with_context(|| format!("copy {} to {}", path.display(), dest.display()))?;
        known.push((hash, stored));
    }

    Ok(result)
}

fn file_sha1(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

/// Pick a free `stem (n).ext` name inside `dir`.
fn unique_name(dir: &Path, suffix: &str, name: &str) -> String {
    let stem = name.strip_suffix(suffix).unwrap_or(name);
    for index in 2.. {
        let candidate = format!("{stem} ({index}){suffix}");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    unreachable!("unique file name search is unbounded")
}

/// Remove a content file by name (must stay inside `dir`).
pub fn remove(dir: &Path, file: &str) -> Result<()> {
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        bail!("invalid content file name: {file}");
    }
    let path = dir.join(file);
    std::fs::remove_file(&path).with_context(|| format!("remove {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn facets_follow_content_kind() {
        let mods = facets(ContentKind::Mod, "1.21.4", Loader::NeoForge).unwrap();
        assert!(mods.contains("project_type:mod"));
        assert!(mods.contains("categories:neoforge"));

        let packs = facets(ContentKind::ResourcePack, "1.21.4", Loader::Vanilla).unwrap();
        assert!(packs.contains("project_type:resourcepack"));
        assert!(!packs.contains("categories:"));

        let shaders = facets(ContentKind::Shader, "1.21.4", Loader::NeoForge).unwrap();
        assert!(shaders.contains("project_type:shader"));
        assert!(shaders.contains("categories:iris"));

        assert!(facets(ContentKind::Shader, "1.21.4", Loader::Vanilla).is_err());
        assert!(facets(ContentKind::Mod, "1.21.4", Loader::Vanilla).is_err());
    }

    #[test]
    fn local_files_are_copied_by_kind() {
        let dir = std::env::temp_dir().join("runa-content-local");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let jar = dir.join("example.jar");
        let zip = dir.join("example.zip");
        let text = dir.join("notes.txt");
        std::fs::write(&jar, b"jar").unwrap();
        std::fs::write(&zip, b"zip").unwrap();
        std::fs::write(&text, b"text").unwrap();

        let packs = dir.join("resourcepacks");
        assert_eq!(
            install_file(ContentKind::ResourcePack, Loader::Vanilla, &packs, &zip).unwrap(),
            "example.zip"
        );
        assert!(install_file(ContentKind::ResourcePack, Loader::Vanilla, &packs, &jar).is_err());
        assert_eq!(
            list(ContentKind::ResourcePack, &packs).unwrap(),
            vec!["example.zip"]
        );
        remove(&packs, "example.zip").unwrap();
        assert!(list(ContentKind::ResourcePack, &packs).unwrap().is_empty());

        let shaders = dir.join("shaderpacks");
        assert!(install_file(ContentKind::Shader, Loader::Vanilla, &shaders, &zip).is_err());
        assert_eq!(
            install_file(ContentKind::Shader, Loader::NeoForge, &shaders, &zip).unwrap(),
            "example.zip"
        );

        let mods = dir.join("mods");
        assert_eq!(
            install_file(ContentKind::Mod, Loader::NeoForge, &mods, &jar).unwrap(),
            "example.jar"
        );
        assert!(install_file(ContentKind::Mod, Loader::NeoForge, &mods, &text).is_err());
    }

    #[test]
    fn folder_import_copies_new_files_and_skips_duplicates() {
        let root = std::env::temp_dir().join("runa-content-folder");
        let _ = std::fs::remove_dir_all(&root);
        let source = root.join("downloads");
        let mods = root.join("instances/demo/mods");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&mods).unwrap();

        std::fs::write(source.join("jei.jar"), b"jei").unwrap();
        std::fs::write(source.join("sodium.jar"), b"sodium").unwrap();
        std::fs::write(source.join("readme.txt"), b"text").unwrap();
        std::fs::write(source.join("nested"), b"").unwrap();
        std::fs::create_dir_all(source.join("sub")).unwrap();

        // Already installed mod with the same content, but a different name.
        std::fs::write(mods.join("jei-1.0.jar"), b"jei").unwrap();
        // Same name, different content: must be renamed, not overwritten.
        std::fs::write(mods.join("sodium.jar"), b"old").unwrap();

        let import = install_folder(ContentKind::Mod, Loader::NeoForge, &mods, &source).unwrap();
        assert_eq!(import.duplicates, vec!["jei.jar".to_string()]);
        assert_eq!(
            import.renamed,
            vec![("sodium.jar".to_string(), "sodium (2).jar".to_string())]
        );
        assert!(import.ignored.contains(&"readme.txt".to_string()));
        assert!(import.ignored.contains(&"nested".to_string()));
        assert!(import.ignored.contains(&"sub".to_string()));
        assert_eq!(import.added(), 1);

        let mut installed = list(ContentKind::Mod, &mods).unwrap();
        installed.sort();
        assert_eq!(
            installed,
            vec![
                "jei-1.0.jar".to_string(),
                "sodium (2).jar".to_string(),
                "sodium.jar".to_string(),
            ]
        );
        assert_eq!(
            std::fs::read(mods.join("sodium (2).jar")).unwrap(),
            b"sodium"
        );
        assert_eq!(std::fs::read(mods.join("sodium.jar")).unwrap(), b"old");

        // Importing the same folder again adds nothing.
        let again = install_folder(ContentKind::Mod, Loader::NeoForge, &mods, &source).unwrap();
        assert_eq!(again.added(), 0);
        assert_eq!(again.duplicates.len(), 2);

        assert!(
            install_folder(ContentKind::Mod, Loader::Vanilla, &mods, &source).is_err(),
            "vanilla builds cannot take mods"
        );
        assert!(
            install_folder(
                ContentKind::Mod,
                Loader::NeoForge,
                &mods,
                &source.join("jei.jar")
            )
            .is_err(),
            "a file is not a folder"
        );
    }
}
