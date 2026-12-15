//! Install orchestration: build a download plan and materialise it on disk.

use std::collections::HashSet;
use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use reqwest::Client;

use crate::assets::{AssetIndex, RESOURCES_BASE};
use crate::download::{DownloadTask, execute_downloads};
use crate::http;
use crate::meta::manifest::VersionManifest;
use crate::meta::rules::{Env, Features};
use crate::meta::version::VersionJson;
use crate::paths::RootPaths;

/// Where vanilla libraries are served from.
pub const LIBRARIES_BASE: &str = "https://libraries.minecraft.net";

/// A native jar plus its extraction exclusions.
#[derive(Debug, Clone)]
pub struct NativeJar {
    pub path: PathBuf,
    pub exclude: Vec<String>,
}

/// Everything needed to install one version: parsed metadata, target paths,
/// resolved classpath/natives and the concrete download list.
pub struct InstallPlan {
    pub version: VersionJson,
    pub env: Env,
    pub version_dir: PathBuf,
    pub client_jar: PathBuf,
    pub natives_dir: PathBuf,
    pub asset_index_path: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub natives: Vec<NativeJar>,
    pub tasks: Vec<DownloadTask>,
    version_json_bytes: Vec<u8>,
    asset_index_bytes: Option<Vec<u8>>,
}

impl InstallPlan {
    /// Resolve a version by id from the official manifest.
    pub async fn build(
        client: &Client,
        root: &RootPaths,
        version_id: &str,
        with_assets: bool,
    ) -> Result<Self> {
        let manifest = VersionManifest::fetch(client).await?;
        let entry = manifest
            .find(version_id)
            .ok_or_else(|| anyhow!("version '{version_id}' not found in manifest"))?;
        let bytes = http::get_bytes(client, &entry.url).await?;
        let version: VersionJson = serde_json::from_slice(&bytes).context("parse version JSON")?;
        Self::from_version(client, root, version, bytes, with_assets).await
    }

    /// Build a plan from already-loaded metadata (vanilla or a merged loader).
    pub async fn from_version(
        client: &Client,
        root: &RootPaths,
        version: VersionJson,
        version_bytes: Vec<u8>,
        with_assets: bool,
    ) -> Result<Self> {
        let env = Env::current();
        let features = Features::none();

        let version_dir = root.versions_dir().join(&version.id);
        let client_jar = version_dir.join(format!("{}.jar", version.id));
        let natives_dir = version_dir.join("natives");
        let asset_index_path = root.asset_indexes_dir().join(format!(
            "{}.json",
            version
                .asset_index
                .as_ref()
                .map(|index| index.id.as_str())
                .unwrap_or("legacy")
        ));

        let mut tasks = Vec::new();

        if let Some(download) = version.downloads.as_ref().and_then(|d| d.client.as_ref()) {
            tasks.push(DownloadTask::new(
                download.url.clone(),
                client_jar.clone(),
                Some(download.sha1.clone()),
                Some(download.size),
                "client jar",
            ));
        }

        let mut classpath = Vec::new();
        let mut natives = Vec::new();

        for library in &version.libraries {
            if !library.is_allowed(&env, &features) {
                continue;
            }

            let main_artifact = library
                .artifact()
                .filter(|artifact| !artifact.path.is_empty());
            if let Some(artifact) = main_artifact {
                let dest = root.libraries_dir().join(&artifact.path);
                tasks.push(DownloadTask::new(
                    artifact.url.clone(),
                    dest.clone(),
                    Some(artifact.sha1.clone()),
                    Some(artifact.size),
                    library.name.clone(),
                ));
                classpath.push(dest);
            } else if library.downloads.is_none()
                && let Some(path) = library.maven_path()
            {
                let dest = root.libraries_dir().join(&path);
                tasks.push(DownloadTask::new(
                    format!("{LIBRARIES_BASE}/{path}"),
                    dest.clone(),
                    None,
                    None,
                    library.name.clone(),
                ));
                classpath.push(dest);
            }

            if let Some(native) = library.native_artifact(&env) {
                let dest = root.libraries_dir().join(&native.path);
                tasks.push(DownloadTask::new(
                    native.url.clone(),
                    dest.clone(),
                    Some(native.sha1.clone()),
                    Some(native.size),
                    format!("{} (natives)", library.name),
                ));
                natives.push(NativeJar {
                    path: dest,
                    exclude: library
                        .extract
                        .as_ref()
                        .map(|extract| extract.exclude.clone())
                        .unwrap_or_default(),
                });
            }
        }

        let mut asset_index_bytes = None;
        if with_assets && let Some(index) = &version.asset_index {
            let bytes = http::get_bytes(client, &index.url).await?;
            let parsed: AssetIndex = serde_json::from_slice(&bytes).context("parse asset index")?;

            if parsed.is_virtual || parsed.map_to_resources {
                tracing::warn!(
                    "version {} uses legacy virtual assets; mapping is not implemented yet",
                    version.id
                );
            }

            let mut seen = HashSet::new();
            for object in parsed.objects.values() {
                if !seen.insert(object.hash.as_str()) {
                    continue;
                }
                let relative = object.relative_path();
                let dest = root.asset_objects_dir().join(&relative);
                tasks.push(DownloadTask::new(
                    format!("{RESOURCES_BASE}/{relative}"),
                    dest,
                    Some(object.hash.clone()),
                    Some(object.size),
                    format!("asset {}", &object.hash[..object.hash.len().min(8)]),
                ));
            }

            asset_index_bytes = Some(bytes);
        }

        Ok(Self {
            version,
            env,
            version_dir,
            client_jar,
            natives_dir,
            asset_index_path,
            classpath,
            natives,
            tasks,
            version_json_bytes: version_bytes,
            asset_index_bytes,
        })
    }
}

/// Write metadata (version JSON, asset index) and run the download plan.
pub async fn install(
    client: &Client,
    plan: &InstallPlan,
    jobs: usize,
    on_done: impl Fn(&DownloadTask) + Sync,
) -> Result<()> {
    tokio::fs::create_dir_all(&plan.version_dir)
        .await
        .with_context(|| format!("create {}", plan.version_dir.display()))?;

    let json_path = plan.version_dir.join(format!("{}.json", plan.version.id));
    tokio::fs::write(&json_path, &plan.version_json_bytes)
        .await
        .with_context(|| format!("write {}", json_path.display()))?;

    if let Some(bytes) = &plan.asset_index_bytes {
        if let Some(parent) = plan.asset_index_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .with_context(|| format!("create {}", parent.display()))?;
        }
        tokio::fs::write(&plan.asset_index_path, bytes)
            .await
            .with_context(|| format!("write {}", plan.asset_index_path.display()))?;
    }

    execute_downloads(client, plan.tasks.clone(), jobs, &on_done).await
}
