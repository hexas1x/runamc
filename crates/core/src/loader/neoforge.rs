//! NeoForge: resolve a loader version for a Minecraft version and build the
//! installer URL.

use anyhow::{Context, Result, anyhow, bail};
use reqwest::Client;
use serde::Deserialize;

use crate::download::{DownloadTask, download};
use crate::http;
use crate::install::InstallPlan;
use crate::java::ensure_runtime;
use crate::meta::version::{Arguments, VersionJson};
use crate::paths::RootPaths;

pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";
pub const NEOFORGE_VERSIONS_API: &str =
    "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge";

#[derive(Debug, Deserialize)]
struct VersionsResponse {
    #[serde(default)]
    versions: Vec<String>,
}

/// Listing of all published NeoForge versions.
pub async fn list_versions(client: &Client) -> Result<Vec<String>> {
    let response: VersionsResponse = http::get_json(client, NEOFORGE_VERSIONS_API)
        .await
        .context("fetch NeoForge versions")?;
    Ok(response.versions)
}

/// URL of the NeoForge installer jar for a loader version.
pub fn installer_url(loader: &str) -> String {
    format!("{NEOFORGE_MAVEN}/{loader}/neoforge-{loader}-installer.jar")
}

/// Resolve the loader version: an explicit one wins, otherwise pick the newest
/// stable match for the Minecraft version (betas only if nothing stable exists).
pub fn resolve_loader<'a>(
    versions: &'a [String],
    mc_version: &str,
    explicit: Option<&str>,
) -> Result<&'a str> {
    if let Some(explicit) = explicit {
        return versions
            .iter()
            .find(|version| version.as_str() == explicit)
            .map(String::as_str)
            .ok_or_else(|| anyhow!("NeoForge {explicit} not found in the version list"));
    }

    for prefix in mc_prefixes(mc_version) {
        let matching: Vec<&str> = versions
            .iter()
            .filter(|version| {
                version.as_str() == prefix || version.starts_with(&format!("{prefix}."))
            })
            .map(String::as_str)
            .collect();

        if matching.is_empty() {
            continue;
        }

        let stable: Vec<&str> = matching
            .iter()
            .copied()
            .filter(|version| !version.contains('-'))
            .collect();

        return stable
            .last()
            .or_else(|| matching.last())
            .copied()
            .ok_or_else(|| anyhow!("no NeoForge version for Minecraft {mc_version}"));
    }

    Err(anyhow!(
        "no NeoForge version for Minecraft {mc_version} in the version list"
    ))
}

/// Candidate version prefixes, most specific first.
fn mc_prefixes(mc_version: &str) -> Vec<String> {
    let mut prefixes = vec![mc_version.to_string()];

    if let Some(stripped) = mc_version.strip_prefix("1.") {
        prefixes.push(stripped.to_string());
        if !stripped.contains('.') {
            prefixes.push(format!("{stripped}.0"));
        }
    }

    prefixes.sort_by_key(|prefix| std::cmp::Reverse(prefix.len()));
    prefixes.dedup();
    prefixes
}

/// Run the NeoForge installer headlessly and return the installed version id.
pub async fn install(
    client: &Client,
    root: &RootPaths,
    loader: &str,
    java: &std::path::Path,
) -> Result<String> {
    let cache = root.root().join("installers");
    let jar = cache.join(format!("neoforge-{loader}-installer.jar"));

    download(
        client,
        &DownloadTask::new(
            installer_url(loader),
            jar.clone(),
            None,
            None,
            format!("neoforge-{loader} installer"),
        ),
    )
    .await?;

    let version_id = read_installer_id(&jar).unwrap_or_else(|| format!("neoforge-{loader}"));

    let profiles = root.root().join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, r#"{"profiles":{},"settings":{},"version":3}"#)
            .with_context(|| format!("write {}", profiles.display()))?;
    }

    let status = tokio::process::Command::new(java)
        .current_dir(&cache)
        .arg("-jar")
        .arg(&jar)
        .arg("--installClient")
        .arg(root.root())
        .status()
        .await
        .with_context(|| format!("run NeoForge installer with {}", java.display()))?;

    if !status.success() {
        return Err(anyhow!("NeoForge installer failed with {status}"));
    }

    let json = root
        .versions_dir()
        .join(&version_id)
        .join(format!("{version_id}.json"));
    if !json.exists() {
        return Err(anyhow!(
            "installer finished but {} is missing",
            json.display()
        ));
    }

    Ok(version_id)
}

/// Install a NeoForge dedicated server into `server_dir` (`--installServer`).
///
/// Produces `libraries/`, `user_jvm_args.txt` and `run.sh`; the server is then
/// started with `@libraries/net/neoforged/neoforge/<loader>/unix_args.txt nogui`.
pub async fn install_server(
    client: &Client,
    root: &RootPaths,
    mc: &str,
    explicit_loader: Option<&str>,
    java: &std::path::Path,
    server_dir: &std::path::Path,
) -> Result<String> {
    let versions = list_versions(client).await?;
    let loader = resolve_loader(&versions, mc, explicit_loader)?.to_string();

    let cache = root.root().join("installers");
    let jar = cache.join(format!("neoforge-{loader}-installer.jar"));
    download(
        client,
        &DownloadTask::new(
            installer_url(&loader),
            jar.clone(),
            None,
            None,
            format!("neoforge-{loader} installer"),
        ),
    )
    .await?;

    std::fs::create_dir_all(server_dir)
        .with_context(|| format!("create {}", server_dir.display()))?;

    let status = tokio::process::Command::new(java)
        .current_dir(server_dir)
        .arg("-jar")
        .arg(&jar)
        .arg("--installServer")
        .arg(server_dir)
        .status()
        .await
        .with_context(|| format!("run NeoForge server installer with {}", java.display()))?;
    if !status.success() {
        bail!("NeoForge server installer failed with {status}");
    }

    let args = server_dir
        .join("libraries/net/neoforged/neoforge")
        .join(&loader)
        .join("unix_args.txt");
    if !args.is_file() {
        bail!(
            "NeoForge installer finished but {} is missing",
            args.display()
        );
    }
    Ok(loader)
}

/// The `id` from `version.json` embedded in the installer jar.
fn read_installer_id(jar: &std::path::Path) -> Option<String> {
    let file = std::fs::File::open(jar).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name("version.json").ok()?;
    let mut text = String::new();
    std::io::Read::read_to_string(&mut entry, &mut text).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value.get("id")?.as_str().map(str::to_string)
}

/// Merge a loader version over its vanilla parent (`inheritsFrom` semantics).
pub fn merge(parent: &VersionJson, child: &VersionJson) -> VersionJson {
    let mut merged = parent.clone();
    merged.id = child.id.clone();
    if !child.kind.is_empty() {
        merged.kind = child.kind.clone();
    }
    if !child.main_class.is_empty() {
        merged.main_class = child.main_class.clone();
    }
    if child.assets.is_some() {
        merged.assets = child.assets.clone();
    }
    if child.asset_index.is_some() {
        merged.asset_index = child.asset_index.clone();
    }
    if child.java_version.is_some() {
        merged.java_version = child.java_version.clone();
    }
    if child.downloads.is_some() {
        merged.downloads = child.downloads.clone();
    }
    if child.minecraft_arguments.is_some() {
        merged.minecraft_arguments = child.minecraft_arguments.clone();
    }
    merged.inherits_from = None;

    let mut seen = std::collections::HashSet::new();
    merged.libraries = child
        .libraries
        .iter()
        .chain(parent.libraries.iter())
        .filter(|library| seen.insert(library_key(&library.name)))
        .cloned()
        .collect();

    merged.arguments = match (&parent.arguments, &child.arguments) {
        (None, None) => None,
        _ => {
            let mut arguments = Arguments::default();
            for source in [&parent.arguments, &child.arguments].into_iter().flatten() {
                arguments.game.extend(source.game.iter().cloned());
                arguments.jvm.extend(source.jvm.iter().cloned());
            }
            Some(arguments)
        }
    };

    merged
}

/// Resolve, install vanilla, then run the NeoForge installer.
pub async fn install_stack(
    client: &Client,
    root: &RootPaths,
    mc: &str,
    explicit_loader: Option<&str>,
    with_assets: bool,
    jobs: usize,
) -> Result<(String, String)> {
    let versions = list_versions(client).await?;
    let loader = resolve_loader(&versions, mc, explicit_loader)?.to_string();

    let vanilla = InstallPlan::build(client, root, mc, with_assets).await?;
    let java = ensure_runtime(client, root, &vanilla.version, jobs).await?;
    crate::install::install(client, &vanilla, jobs, |_| {}).await?;

    let candidate = format!("neoforge-{loader}");
    let existing = root
        .versions_dir()
        .join(&candidate)
        .join(format!("{candidate}.json"));
    let version_id = if existing.exists() {
        candidate
    } else {
        install(client, root, &loader, &java).await?
    };
    Ok((loader, version_id))
}

/// Build a launch plan by merging the installed loader over its vanilla parent.
pub async fn plan(
    client: &Client,
    root: &RootPaths,
    version_id: &str,
    with_assets: bool,
) -> Result<InstallPlan> {
    let child_path = root
        .versions_dir()
        .join(version_id)
        .join(format!("{version_id}.json"));
    let child_bytes =
        std::fs::read(&child_path).with_context(|| format!("read {}", child_path.display()))?;
    let child: VersionJson = serde_json::from_slice(&child_bytes)
        .with_context(|| format!("parse {}", child_path.display()))?;
    let parent_id = child
        .inherits_from
        .clone()
        .ok_or_else(|| anyhow!("{version_id} has no inheritsFrom"))?;
    let parent = read_version(root, &parent_id)?;

    let merged = merge(&parent, &child);
    InstallPlan::from_version(client, root, merged, child_bytes, with_assets).await
}

/// Maven key without the version: `group:artifact[:classifier]`.
fn library_key(name: &str) -> String {
    let mut parts = name.split(':');
    let group = parts.next().unwrap_or("");
    let artifact = parts.next().unwrap_or("");
    let _version = parts.next();
    match parts.next() {
        Some(classifier) => format!("{group}:{artifact}:{classifier}"),
        None => format!("{group}:{artifact}"),
    }
}

fn read_version(root: &RootPaths, id: &str) -> Result<VersionJson> {
    let path = root.versions_dir().join(id).join(format!("{id}.json"));
    let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn versions(list: &[&str]) -> Vec<String> {
        list.iter().map(|v| v.to_string()).collect()
    }

    #[test]
    fn resolves_newest_stable_for_mc() {
        let v = versions(&[
            "21.4.80-beta",
            "21.4.88",
            "21.4.89",
            "21.4.90-beta",
            "21.5.1",
        ]);
        assert_eq!(resolve_loader(&v, "1.21.4", None).unwrap(), "21.4.89");
    }

    #[test]
    fn handles_mc_without_patch() {
        let v = versions(&["21.0.76", "21.0.77", "21.1.5", "21.4.88"]);
        assert_eq!(resolve_loader(&v, "1.21", None).unwrap(), "21.0.77");
    }

    #[test]
    fn explicit_version_wins() {
        let v = versions(&["21.4.88", "21.4.89"]);
        assert_eq!(
            resolve_loader(&v, "1.21.4", Some("21.4.88")).unwrap(),
            "21.4.88"
        );
    }
}
