//! High-level embeddable API. A GUI links this instead of shelling out to the CLI.

use std::path::PathBuf;

use anyhow::Result;
use reqwest::Client;
use serde::Serialize;

use crate::command::{LaunchCommand, LaunchOptions};
use crate::download::DownloadTask;
use crate::install::{InstallPlan, install};
use crate::java::ensure_runtime;
use crate::launch::{extract_natives, launch, warn_if_narrator_unavailable};
use crate::meta::manifest::VersionManifest;
use crate::meta::rules::Features;
use crate::paths::RootPaths;

/// Lightweight version row for GUIs: just what a list needs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    pub kind: String,
    pub release_time: String,
}

pub struct Launcher {
    root: RootPaths,
    client: Client,
    jobs: usize,
}

impl Launcher {
    pub fn new(root: impl Into<PathBuf>, jobs: usize) -> Result<Self> {
        Ok(Self {
            root: RootPaths::new(root),
            client: crate::http::client()?,
            jobs: jobs.max(1),
        })
    }

    pub fn root(&self) -> &RootPaths {
        &self.root
    }

    pub async fn versions(&self) -> Result<VersionManifest> {
        VersionManifest::fetch(&self.client).await
    }

    /// Versions ready to show in a UI, newest first.
    pub async fn list_versions(&self, snapshots: bool, old: bool) -> Result<Vec<VersionInfo>> {
        let manifest = self.versions().await?;
        Ok(manifest
            .versions
            .into_iter()
            .filter(|version| {
                let kind = version.kind.as_str();
                kind == "release"
                    || (snapshots && kind == "snapshot")
                    || (old && matches!(kind, "old_alpha" | "old_beta"))
            })
            .map(|version| VersionInfo {
                id: version.id,
                kind: version.kind,
                release_time: version.release_time,
            })
            .collect())
    }

    /// Whether a version JSON is already on disk.
    pub fn is_installed(&self, version_id: &str) -> bool {
        self.root
            .versions_dir()
            .join(version_id)
            .join(format!("{version_id}.json"))
            .is_file()
    }

    pub fn instance_dir(&self, name: &str) -> PathBuf {
        self.root.instance_dir(name)
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root.logs_dir()
    }

    pub async fn plan(&self, version_id: &str, with_assets: bool) -> Result<InstallPlan> {
        InstallPlan::build(&self.client, &self.root, version_id, with_assets).await
    }

    pub async fn install(
        &self,
        plan: &InstallPlan,
        on_done: impl Fn(&DownloadTask) + Sync,
    ) -> Result<()> {
        install(&self.client, plan, self.jobs, on_done).await
    }

    /// Plan and install in one call — the usual GUI entry point.
    pub async fn install_version(
        &self,
        version_id: &str,
        with_assets: bool,
        on_done: impl Fn(&DownloadTask) + Sync,
    ) -> Result<InstallPlan> {
        let plan = self.plan(version_id, with_assets).await?;
        self.install(&plan, on_done).await?;
        Ok(plan)
    }

    /// Path to the Java binary this version needs, downloading it if absent.
    pub async fn java(&self, plan: &InstallPlan) -> Result<PathBuf> {
        ensure_runtime(&self.client, &self.root, &plan.version, self.jobs).await
    }

    /// Build the Java command (downloads the runtime if needed).
    pub async fn command(
        &self,
        plan: &InstallPlan,
        user: &str,
        instance: &str,
    ) -> Result<LaunchCommand> {
        let java = ensure_runtime(&self.client, &self.root, &plan.version, self.jobs).await?;
        let instance_dir = self.root.instance_dir(instance);
        let assets_index = plan
            .version
            .asset_index
            .as_ref()
            .map(|index| index.id.clone())
            .unwrap_or_else(|| "legacy".to_string());

        let mut classpath = plan.classpath.clone();
        classpath.push(plan.client_jar.clone());

        let options = LaunchOptions {
            java,
            version: plan.version.clone(),
            root: self.root.clone(),
            instance_dir,
            username: user.to_string(),
            uuid: crate::auth::offline::offline_uuid(user),
            access_token: "0".to_string(),
            classpath,
            natives_dir: plan.natives_dir.clone(),
            assets_index,
            features: Features::none(),
        };

        LaunchCommand::build(&options)
    }

    /// Prepare the instance, spawn the game and wait for it.
    pub async fn launch(&self, plan: &InstallPlan, user: &str, instance: &str) -> Result<i32> {
        let command = self.command(plan, user, instance).await?;
        tokio::fs::create_dir_all(&command.game_dir).await?;
        tokio::fs::create_dir_all(self.root.assets_dir()).await?;
        extract_natives(&plan.natives_dir, &plan.natives)?;
        warn_if_narrator_unavailable(&plan.version);

        let log = self
            .root
            .logs_dir()
            .join(format!("{}.log", plan.version.id));
        launch(&command, &log).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_exposes_paths_without_network() {
        let root = std::env::temp_dir().join("runa-launcher-test");
        let launcher = Launcher::new(&root, 0).expect("create launcher");

        assert_eq!(
            launcher.instance_dir("vanilla-1.21.4"),
            root.join("instances/vanilla-1.21.4")
        );
        assert_eq!(launcher.logs_dir(), root.join("logs"));
        assert!(!launcher.is_installed("1.21.4"));
    }

    #[test]
    fn version_info_is_serializable() {
        let info = VersionInfo {
            id: "1.21.4".into(),
            kind: "release".into(),
            release_time: "2024-12-03T10:12:34+00:00".into(),
        };
        let json = serde_json::to_string(&info).expect("serialize");
        assert!(json.contains("\"releaseTime\""));
    }
}
