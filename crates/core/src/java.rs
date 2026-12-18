//! Mojang Java runtime: resolve, download and expose the `java` binary.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use reqwest::Client;
use serde::Deserialize;

use crate::download::{DownloadTask, execute_downloads};
use crate::http;
use crate::meta::rules::Env;
use crate::meta::version::VersionJson;
use crate::paths::RootPaths;

/// Mojang's per-platform Java runtime catalogue.
pub const RUNTIME_MANIFEST_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

#[derive(Debug, Deserialize)]
struct RuntimeEntry {
    manifest: RuntimeRef,
}

#[derive(Debug, Deserialize)]
struct RuntimeRef {
    url: String,
}

#[derive(Debug, Deserialize)]
struct RuntimeManifest {
    files: HashMap<String, RuntimeFile>,
}

#[derive(Debug, Deserialize)]
struct RuntimeFile {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    executable: bool,
    #[serde(default)]
    downloads: Option<RuntimeDownloads>,
}

#[derive(Debug, Deserialize)]
struct RuntimeDownloads {
    #[serde(default)]
    raw: Option<RuntimeDownload>,
}

#[derive(Debug, Deserialize)]
struct RuntimeDownload {
    url: String,
    sha1: String,
    size: u64,
}

/// Download the Java runtime required by the version (if not cached) and
/// return the path to its `java` binary.
pub async fn ensure_runtime(
    client: &Client,
    root: &RootPaths,
    version: &VersionJson,
    jobs: usize,
) -> Result<PathBuf> {
    let (component, platform) = target(version)?;
    let dir = root.runtime_dir().join(&component).join(platform);
    let java = java_binary(&dir, platform);

    // Only reuse a runtime whose install finished completely: an interrupted
    // download can leave a valid-looking `bin/java` with missing libraries or
    // without the executable bit, because the chmod pass runs last.
    let marker = dir.join(RUNTIME_READY_MARKER);
    if java.exists() && marker.exists() {
        ensure_runtime_permissions(&dir, platform)?;
        return Ok(java);
    }

    let all: HashMap<String, HashMap<String, Vec<RuntimeEntry>>> =
        http::get_json(client, RUNTIME_MANIFEST_URL)
            .await
            .context("fetch Java runtime catalogue")?;

    let entry = all
        .get(platform)
        .and_then(|components| components.get(&component))
        .and_then(|entries| entries.first())
        .ok_or_else(|| anyhow!("no Java runtime '{component}' for platform '{platform}'"))?;

    let manifest: RuntimeManifest = http::get_json(client, &entry.manifest.url)
        .await
        .context("fetch Java runtime files")?;

    let mut tasks = Vec::new();
    for (relative, file) in &manifest.files {
        if file.kind != "file" {
            continue;
        }
        if let Some(raw) = file.downloads.as_ref().and_then(|d| d.raw.as_ref()) {
            tasks.push(DownloadTask::new(
                raw.url.clone(),
                dir.join(relative),
                Some(raw.sha1.clone()),
                Some(raw.size),
                format!("java {relative}"),
            ));
        }
    }

    execute_downloads(client, tasks, jobs, &|_| {}).await?;

    for (relative, file) in &manifest.files {
        if file.executable {
            set_executable(&dir.join(relative))?;
        }
    }

    std::fs::write(&marker, b"ok")?;

    Ok(java_binary(&dir, platform))
}

fn target(version: &VersionJson) -> Result<(String, &'static str)> {
    let env = Env::current();
    let platform = platform_key(&env)
        .ok_or_else(|| anyhow!("unsupported platform: {} / {}", env.os_name, env.os_arch))?;

    let java = version
        .java_version
        .as_ref()
        .ok_or_else(|| anyhow!("version has no javaVersion block"))?;

    let component = java
        .component
        .clone()
        .unwrap_or_else(|| component_for_major(java.major_version).to_string());

    Ok((component, platform))
}

fn component_for_major(major: i32) -> &'static str {
    match major {
        8 => "jre-legacy",
        16 => "java-runtime-alpha",
        17 => "java-runtime-gamma",
        21 => "java-runtime-delta",
        _ => "java-runtime-gamma",
    }
}

fn platform_key(env: &Env) -> Option<&'static str> {
    Some(match (env.os_name, env.os_arch) {
        ("linux", "x86_64") => "linux",
        ("linux", "x86") => "linux-i386",
        ("windows", "x86_64") => "windows-x64",
        ("windows", "x86") => "windows-x86",
        ("osx", "x86_64") => "mac-os",
        ("osx", "aarch64") => "mac-os-arm64",
        _ => return None,
    })
}

fn java_binary(dir: &Path, platform: &str) -> PathBuf {
    if platform.starts_with("windows") {
        dir.join("bin").join("java.exe")
    } else {
        dir.join("bin").join("java")
    }
}

const RUNTIME_READY_MARKER: &str = ".runa-runtime-ok";

fn ensure_runtime_permissions(dir: &Path, platform: &str) -> Result<()> {
    set_executable(&java_binary(dir, platform))?;
    if !platform.starts_with("windows") {
        let spawn_helper = dir.join("lib").join("jspawnhelper");
        if spawn_helper.exists() {
            set_executable(&spawn_helper)?;
        }
    }
    Ok(())
}

fn set_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(path)?.permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(unix))]
    let _ = path;

    Ok(())
}
