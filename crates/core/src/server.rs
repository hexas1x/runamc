//! Dedicated ("folder") Minecraft servers.
//!
//! Two flavours share one model:
//!   * auto-created — `<data root>/servers/<name>/`;
//!   * imported     — any existing folder (e.g. `~/mc-server-1.21.1`).
//!
//! Metadata lives in `runa-server.json` inside the folder (self-describing:
//! moving the folder keeps the settings) and the folder is registered by name
//! in `<data root>/server-registry.json`.
//!
//! The actual port is always read from `server.properties` when present, so a
//! server edited by hand (or by the Minecraft server itself) stays in sync
//! with the network rule.

use std::collections::HashSet;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, mpsc, oneshot};

use crate::config::Config;
use crate::download::{DownloadTask, download};
use crate::i18n::tf;
use crate::instance::{Loader, validate_name};
use crate::java::ensure_runtime;
use crate::loader::neoforge;
use crate::meta::manifest::VersionManifest;
use crate::meta::version::VersionJson;
use crate::paths::RootPaths;

/// Metadata file inside every managed server folder.
pub const META_FILE: &str = "runa-server.json";
pub const DEFAULT_PORT: u16 = 25565;
pub const DEFAULT_MEMORY_MB: u32 = 2048;
pub const DEFAULT_STOP_TIMEOUT: Duration = Duration::from_secs(30);
const PORT_WATCH_INTERVAL: Duration = Duration::from_millis(200);

/// Human-readable byte count used in wipe summaries.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

const PID_FILE: &str = ".runa-server.pid";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    /// Minecraft version id, e.g. `1.21.1`.
    pub version: String,
    pub loader: Loader,
    /// Resolved NeoForge version once installed.
    #[serde(default)]
    pub loader_version: Option<String>,
    /// Configured port; `effective_port()` reads `server.properties` first.
    pub port: u16,
    pub memory_mb: u32,
    #[serde(default)]
    pub created: u64,
    /// Set when `server.properties` advertises a pack served by Runa's own
    /// in-memory `PackHost`; lets startup/CLI detect a stale URL after a crash
    /// or GUI restart.
    #[serde(default)]
    pub resource_pack_host: Option<HostedResourcePack>,
    #[serde(skip)]
    folder: Option<PathBuf>,
}

/// Marker recorded when Runa itself hosts the advertised resource pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostedResourcePack {
    pub file: String,
    pub url: String,
}

/// Options for auto-creating a new server.
#[derive(Debug, Clone)]
pub struct ServerOptions {
    pub version: String,
    pub loader: Loader,
    pub loader_version: Option<String>,
    pub port: u16,
    pub memory_mb: u32,
    /// Write `eula=true` (auto-creation only; import never rewrites EULA).
    pub accept_eula: bool,
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            version: String::new(),
            loader: Loader::Vanilla,
            loader_version: None,
            port: DEFAULT_PORT,
            memory_mb: DEFAULT_MEMORY_MB,
            accept_eula: false,
        }
    }
}

/// Optional overrides when importing an existing folder.
#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    pub version: Option<String>,
    pub loader: Option<Loader>,
    pub loader_version: Option<String>,
    pub port: Option<u16>,
    pub memory_mb: Option<u32>,
}

/// Arguments needed to start the server process.
#[derive(Debug, Clone)]
pub struct ServerCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

/// Result of sending a stop request to a detached/foreground server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StopResult {
    pub pid: u32,
    /// True when the process ignored SIGTERM and had to be killed.
    pub forced: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub running: bool,
    pub pid: Option<u32>,
    /// A PID file exists but its process is gone (e.g. crash/reboot).
    pub stale_pid: bool,
}

/// Self-contained public description of a server for CLI `--json` and the GUI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerSnapshot {
    pub name: String,
    pub version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub port: u16,
    pub memory_mb: u32,
    pub created: u64,
    pub folder: String,
    pub mods: String,
    pub log: String,
    pub eula_accepted: bool,
    pub installed: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub stale_pid: bool,
    /// Existing world folders (Overworld, Nether, End and custom `level.dat` maps).
    pub worlds: Vec<String>,
}

/// Outcome of wiping a server's worlds (fresh map on the next start).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WipeResult {
    /// World folder names removed from the server folder.
    pub removed: Vec<String>,
    /// Approximate disk space freed by deleting them.
    pub freed_bytes: u64,
}

/// Resource pack a server offers to joining clients (`server.properties`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerResourcePack {
    /// Public download URL (`resource-pack`), empty when no pack is active.
    pub url: Option<String>,
    /// SHA1 of the served file (`resource-pack-sha1`).
    pub sha1: Option<String>,
    /// `require-resource-pack`: clients must accept the pack.
    pub required: bool,
}

/// A running server process driven interactively (stdin commands, log file).
/// The output is streamed to `<server>/logs/runa-server.log`; callers can tail
/// that file or use the session to send console commands and await exit.
pub struct ManagedServer {
    pub pid: u32,
    pub log_path: PathBuf,
    input: mpsc::UnboundedSender<String>,
    exit: oneshot::Receiver<Result<i32>>,
}

impl ManagedServer {
    /// Clone of the stdin command sender (`"stop"`, `"list"`, …).
    pub fn command_sender(&self) -> mpsc::UnboundedSender<String> {
        self.input.clone()
    }

    /// Send one console command line to the server's stdin.
    pub fn send_command(&self, command: &str) -> Result<()> {
        let line = command.trim();
        if line.is_empty() {
            return Ok(());
        }
        self.input
            .send(line.to_string())
            .map_err(|_| anyhow!("server stdin is closed"))
    }

    /// Wait for the server process to exit and return its exit code.
    pub async fn wait(self) -> Result<i32> {
        self.exit
            .await
            .map_err(|_| anyhow!("server process task ended unexpectedly"))?
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Registry {
    #[serde(default)]
    servers: Vec<RegistryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RegistryEntry {
    name: String,
    path: PathBuf,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn load_registry(root: &RootPaths) -> Result<Registry> {
    let path = root.servers_registry_file();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Registry::default());
        }
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

fn save_registry(root: &RootPaths, registry: &Registry) -> Result<()> {
    let path = root.servers_registry_file();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(registry).context("serialize server registry")?;
    std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("rename {}", path.display()))
}

fn register_server(root: &RootPaths, name: &str, folder: &Path) -> Result<()> {
    let mut registry = load_registry(root)?;
    registry.servers.retain(|entry| entry.name != name);
    registry.servers.push(RegistryEntry {
        name: name.to_string(),
        path: folder.to_path_buf(),
    });
    registry.servers.sort_by(|a, b| a.name.cmp(&b.name));
    save_registry(root, &registry)
}

fn unregister_server(root: &RootPaths, name: &str) -> Result<()> {
    let mut registry = load_registry(root)?;
    let before = registry.servers.len();
    registry.servers.retain(|entry| entry.name != name);
    if registry.servers.len() != before {
        save_registry(root, &registry)?;
    }
    Ok(())
}

/// Normalize a folder path for stable registry comparisons.
fn canonical_dir(path: &Path) -> Result<PathBuf> {
    std::fs::canonicalize(path).with_context(|| format!("resolve {}", path.display()))
}

fn read_meta(dir: &Path) -> Result<Server> {
    let path = dir.join(META_FILE);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("read {} (is it a Runa server?)", path.display()))?;
    let mut server: Server =
        serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    server.folder = Some(dir.to_path_buf());
    Ok(server)
}

fn validate_version(version: &str) -> Result<()> {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        bail!("Minecraft version must not be empty");
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        bail!("Minecraft version contains control characters");
    }
    Ok(())
}

fn validate_memory(memory_mb: u32) -> Result<()> {
    if memory_mb == 0 {
        bail!("server memory must be greater than 0 MiB");
    }
    Ok(())
}

fn validate_port(port: u16) -> Result<()> {
    if port == 0 {
        bail!("server port must be between 1 and 65535");
    }
    Ok(())
}

fn validate_loader_options(loader: Loader, loader_version: &Option<String>) -> Result<()> {
    if loader_version.is_some() && loader != Loader::NeoForge {
        bail!("--loader-version only applies to the neoforge loader");
    }
    Ok(())
}

impl Server {
    /// Folder of this server (metadata is stored inside it).
    pub fn folder(&self) -> Result<&Path> {
        self.folder
            .as_deref()
            .ok_or_else(|| anyhow!("server folder is not known (load it through Runa first)"))
    }

    /// `mods/` folder of this server.
    pub fn mods_dir(&self) -> Result<PathBuf> {
        Ok(self.folder()?.join("mods"))
    }

    /// `resourcepacks/` folder of this server (local pack library).
    pub fn resourcepacks_dir(&self) -> Result<PathBuf> {
        Ok(self.folder()?.join("resourcepacks"))
    }

    /// Names of world folders that currently exist in this server folder:
    /// the configured `level-name`, its `_nether`/`_the_end` siblings and any
    /// other top-level directory containing a `level.dat`.
    pub fn worlds(&self) -> Result<Vec<String>> {
        server_world_names(self.folder()?)
    }

    /// Delete every world folder of this server so the next start generates a
    /// fresh map. Configs, mods, packs and installed server files stay intact.
    /// Refuses to run while the server process is alive.
    pub fn wipe_worlds(&self) -> Result<WipeResult> {
        if self.status()?.running {
            bail!(
                "{}",
                tf(
                    "server {0} is running — stop it before wiping worlds",
                    &[&self.name]
                )
            );
        }
        let dir = self.folder()?;
        let mut removed = Vec::new();
        let mut freed_bytes = 0u64;
        for name in server_world_names(dir)? {
            let path = dir.join(&name);
            let metadata = std::fs::symlink_metadata(&path)
                .with_context(|| format!("inspect {}", path.display()))?;
            // Never follow a symlinked world out of the server folder.
            if !metadata.file_type().is_dir() {
                continue;
            }
            freed_bytes += directory_size(&path);
            std::fs::remove_dir_all(&path).with_context(|| format!("delete {}", path.display()))?;
            removed.push(name);
        }
        Ok(WipeResult {
            removed,
            freed_bytes,
        })
    }

    /// Resource pack currently advertised in `server.properties`.
    pub fn resource_pack_status(&self) -> Result<ServerResourcePack> {
        let dir = self.folder()?;
        let url = property_value(dir, "resource-pack").filter(|value| !value.is_empty());
        let sha1 = property_value(dir, "resource-pack-sha1").filter(|value| !value.is_empty());
        let required = property_value(dir, "require-resource-pack")
            .map(|value| value.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Ok(ServerResourcePack {
            url,
            sha1,
            required,
        })
    }

    /// Advertise a local pack from `resourcepacks/` using an external URL.
    pub fn set_resource_pack(
        &mut self,
        file: &str,
        url: &str,
        require: bool,
    ) -> Result<ServerResourcePack> {
        let status = self.write_resource_pack_properties(file, url, require)?;
        self.resource_pack_host = None;
        self.save()?;
        Ok(status)
    }

    /// Advertise a pack served by Runa's own in-memory pack host.
    pub fn set_hosted_resource_pack(
        &mut self,
        file: &str,
        url: &str,
        require: bool,
    ) -> Result<ServerResourcePack> {
        let status = self.write_resource_pack_properties(file, url, require)?;
        self.resource_pack_host = Some(HostedResourcePack {
            file: file.to_string(),
            url: url.trim().to_string(),
        });
        self.save()?;
        Ok(status)
    }

    fn write_resource_pack_properties(
        &self,
        file: &str,
        url: &str,
        require: bool,
    ) -> Result<ServerResourcePack> {
        let folder = self.folder()?;
        let dir = self.resourcepacks_dir()?;
        if file.contains('/') || file.contains('\\') || file.contains("..") {
            bail!("invalid resource pack file name: {file}");
        }
        let path = dir.join(file);
        if !path.is_file() {
            bail!("resource pack not found in {}: {file}", dir.display());
        }
        let url = url.trim();
        if url.is_empty() || url.chars().any(char::is_whitespace) {
            bail!("resource pack URL must be a single non-empty value");
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            bail!("resource pack URL must start with http:// or https://");
        }
        let sha1 = sha1_file(&path)?;
        write_properties(
            folder,
            &[
                ("resource-pack", Some(url)),
                ("resource-pack-sha1", Some(sha1.as_str())),
                (
                    "require-resource-pack",
                    Some(if require { "true" } else { "false" }),
                ),
            ],
        )?;
        self.resource_pack_status()
    }

    /// Stop advertising a resource pack (players fall back to their own).
    pub fn clear_resource_pack(&mut self) -> Result<ServerResourcePack> {
        write_properties(
            self.folder()?,
            &[
                ("resource-pack", None),
                ("resource-pack-sha1", None),
                ("require-resource-pack", Some("false")),
            ],
        )?;
        self.resource_pack_host = None;
        self.save()?;
        self.resource_pack_status()
    }

    /// Marker of a pack currently served by Runa's in-process host, if any.
    pub fn hosted_resource_pack(&self) -> Option<&HostedResourcePack> {
        self.resource_pack_host.as_ref()
    }

    /// Disable a Runa-hosted pack when its local HTTP host is no longer
    /// listening (e.g. after a GUI crash/restart). External URLs and a
    /// manually replaced URL are never cleared: only Runa's stale marker is
    /// dropped in that case. Returns the previous pack status when cleared.
    pub fn reconcile_hosted_resource_pack(&mut self) -> Result<Option<ServerResourcePack>> {
        let Some(host) = self.resource_pack_host.clone() else {
            return Ok(None);
        };
        let status = self.resource_pack_status()?;
        if status.url.as_deref() != Some(host.url.as_str()) {
            self.resource_pack_host = None;
            self.save()?;
            return Ok(None);
        }
        if resource_pack_url_reachable(&host.url) {
            return Ok(None);
        }
        let previous = status;
        self.clear_resource_pack()?;
        Ok(Some(previous))
    }

    /// Log file used by both foreground and detached starts.
    pub fn log_path(&self) -> Result<PathBuf> {
        Ok(self.folder()?.join("logs").join("runa-server.log"))
    }

    fn pid_path(&self) -> Result<PathBuf> {
        Ok(self.folder()?.join(PID_FILE))
    }

    fn write_meta(&self, dir: &Path) -> Result<()> {
        let path = dir.join(META_FILE);
        let text = serde_json::to_string_pretty(self).context("serialize server")?;
        std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))
    }

    /// Save metadata into the server folder.
    pub fn save(&self) -> Result<()> {
        self.write_meta(self.folder()?)
    }

    /// Locate a registered server folder by name.
    pub fn locate(root: &RootPaths, name: &str) -> Result<PathBuf> {
        validate_name(name)?;
        let name = name.trim();
        let registry = load_registry(root)?;
        if let Some(entry) = registry.servers.iter().find(|entry| entry.name == name) {
            if entry.path.join(META_FILE).is_file() {
                return Ok(entry.path.clone());
            }
            bail!(
                "server {name} is registered at {} but {META_FILE} is missing",
                entry.path.display()
            );
        }
        let auto = root.server_dir(name);
        if auto.join(META_FILE).is_file() {
            return Ok(auto);
        }
        bail!("server not found: {name}")
    }

    /// Load a server by name (from the registry, or an auto-created folder).
    pub fn load(root: &RootPaths, name: &str) -> Result<Self> {
        read_meta(&Self::locate(root, name)?)
    }

    /// Load metadata directly from a folder (without enrolling it).
    pub fn load_dir(dir: &Path) -> Result<Self> {
        read_meta(dir)
    }

    pub fn exists(root: &RootPaths, name: &str) -> bool {
        Self::locate(root, name).is_ok()
    }

    /// All known servers: registered folders plus auto-created ones found on
    /// disk. Stale registry entries (folder deleted) are ignored.
    pub fn list(root: &RootPaths) -> Result<Vec<Server>> {
        let registry = load_registry(root)?;
        let mut seen = HashSet::new();
        let mut servers = Vec::new();

        for entry in registry.servers {
            if !entry.path.join(META_FILE).is_file() {
                continue;
            }
            if let Ok(server) = read_meta(&entry.path)
                && seen.insert(server.name.clone())
            {
                servers.push(server);
            }
        }

        let auto_dir = root.servers_dir();
        if let Ok(entries) = std::fs::read_dir(&auto_dir) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if !dir.join(META_FILE).is_file() {
                    continue;
                }
                if let Ok(server) = read_meta(&dir)
                    && seen.insert(server.name.clone())
                {
                    servers.push(server);
                }
            }
        }

        servers.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(servers)
    }

    /// Create a server folder under `<data root>/servers/<name>/`.
    pub fn create(root: &RootPaths, name: &str, options: &ServerOptions) -> Result<Self> {
        validate_name(name)?;
        let name = name.trim();
        let version = options.version.trim();
        validate_version(version)?;
        validate_port(options.port)?;
        validate_memory(options.memory_mb)?;
        validate_loader_options(options.loader, &options.loader_version)?;

        let dir = root.server_dir(name);
        let registry = load_registry(root)?;
        let registered_present = registry
            .servers
            .iter()
            .any(|entry| entry.name == name && entry.path.join(META_FILE).is_file());
        if registered_present || dir.exists() {
            bail!("server already exists: {name}");
        }

        std::fs::create_dir_all(dir.join("mods"))
            .with_context(|| format!("create {}", dir.join("mods").display()))?;
        std::fs::create_dir_all(dir.join("logs"))
            .with_context(|| format!("create {}", dir.join("logs").display()))?;

        let properties = format!(
            "online-mode=false\nserver-port={}\nserver-ip=\nmotd={}\n",
            options.port, name
        );
        std::fs::write(dir.join("server.properties"), properties)
            .with_context(|| format!("write {}", dir.join("server.properties").display()))?;
        if options.accept_eula {
            std::fs::write(dir.join("eula.txt"), "eula=true\n")
                .with_context(|| format!("write {}", dir.join("eula.txt").display()))?;
        }

        let folder = canonical_dir(&dir)?;
        let server = Self {
            name: name.to_string(),
            version: version.to_string(),
            loader: options.loader,
            loader_version: options.loader_version.clone(),
            port: options.port,
            memory_mb: options.memory_mb,
            created: now(),
            resource_pack_host: None,
            folder: Some(folder.clone()),
        };
        server.save()?;
        register_server(root, name, &folder)?;
        Ok(server)
    }

    /// Enroll an existing server folder (writes `runa-server.json` inside it,
    /// never touching worlds/configs/EULA). Detects port, EULA state and
    /// NeoForge libraries; `overrides` win over detected values.
    pub fn import(
        root: &RootPaths,
        name: &str,
        folder: &Path,
        overrides: &ImportOptions,
    ) -> Result<Self> {
        validate_name(name)?;
        let name = name.trim();
        if !folder.is_dir() {
            bail!("server folder not found: {}", folder.display());
        }
        let folder = canonical_dir(folder)?;

        let registry = load_registry(root)?;
        if let Some(entry) = registry
            .servers
            .iter()
            .find(|entry| entry.name == name && entry.path.join(META_FILE).is_file())
        {
            bail!(
                "server already exists: {name} (at {})",
                entry.path.display()
            );
        }
        if let Some(entry) = registry
            .servers
            .iter()
            .find(|entry| entry.path == folder && entry.name != name)
            && entry.path.join(META_FILE).is_file()
        {
            bail!(
                "folder is already imported as server {}; remove it first",
                entry.name
            );
        }
        let auto = root.server_dir(name);
        if auto != folder && auto.join(META_FILE).is_file() {
            bail!("server already exists: {name}");
        }

        let existing = read_meta(&folder).ok();
        let detected = detect_folder(&folder)?;
        let version = overrides
            .version
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| existing.as_ref().map(|server| server.version.clone()))
            .or(detected.version)
            .ok_or_else(|| {
                anyhow!(
                    "cannot detect the Minecraft version of {} — pass --version <mc>",
                    folder.display()
                )
            })?;
        validate_version(&version)?;

        let loader = overrides
            .loader
            .or_else(|| existing.as_ref().map(|server| server.loader))
            .unwrap_or(detected.loader);
        let mut loader_version = overrides
            .loader_version
            .clone()
            .or_else(|| {
                existing
                    .as_ref()
                    .and_then(|server| server.loader_version.clone())
            })
            .or_else(|| {
                if detected.loader == loader {
                    detected.loader_version
                } else {
                    None
                }
            });
        if loader != Loader::NeoForge {
            loader_version = None;
        }
        validate_loader_options(loader, &loader_version)?;

        let port = overrides
            .port
            .or_else(|| server_properties_port(&folder))
            .or_else(|| existing.as_ref().map(|server| server.port))
            .unwrap_or(DEFAULT_PORT);
        validate_port(port)?;
        let memory_mb = overrides
            .memory_mb
            .or_else(|| existing.as_ref().map(|server| server.memory_mb))
            .unwrap_or(DEFAULT_MEMORY_MB);
        validate_memory(memory_mb)?;

        let server = Self {
            name: name.to_string(),
            version,
            loader,
            loader_version,
            port,
            memory_mb,
            created: existing
                .as_ref()
                .map(|server| server.created)
                .filter(|created| *created > 0)
                .unwrap_or_else(now),
            resource_pack_host: None,
            folder: Some(folder.clone()),
        };
        std::fs::create_dir_all(folder.join("mods")).ok();
        server.save()?;
        register_server(root, name, &folder)?;
        Ok(server)
    }

    /// Remove a server from Runa. With `delete_files` the whole folder (worlds,
    /// mods, configs) is deleted; otherwise Runa's metadata file is removed
    /// and everything else stays in place (can be imported again later).
    pub fn remove(root: &RootPaths, name: &str, delete_files: bool) -> Result<PathBuf> {
        let folder = Self::locate(root, name)?;
        if delete_files {
            std::fs::remove_dir_all(&folder)
                .with_context(|| format!("delete {}", folder.display()))?;
        } else {
            let meta = folder.join(META_FILE);
            match std::fs::remove_file(&meta) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(error).with_context(|| format!("remove {}", meta.display()));
                }
            }
        }
        unregister_server(root, name)?;
        Ok(folder)
    }
}

fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|metadata| metadata.file_type().is_dir())
        .unwrap_or(false)
}

/// Approximate total size of files below `dir` without following symlinks.
fn directory_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return total;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            total = total.saturating_add(directory_size(&path));
        } else {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

/// World folders of a server: configured `level-name` (+ nether/end siblings)
/// and any top-level folder that holds a `level.dat`.
fn server_world_names(dir: &Path) -> Result<Vec<String>> {
    let level = property_value(dir, "level-name").unwrap_or_else(|| "world".to_string());
    let level = level.trim();
    if level.is_empty() || level == "." || level == ".." || level.contains(['/', '\\', '\0']) {
        bail!(
            "{}",
            tf("invalid level-name in server.properties: {0}", &[&level])
        );
    }
    let mut names: Vec<String> = Vec::new();
    let mut push = |name: String| {
        if !names.contains(&name) {
            names.push(name);
        }
    };
    for candidate in [
        level.to_string(),
        format!("{level}_nether"),
        format!("{level}_the_end"),
    ] {
        if is_real_dir(&dir.join(&candidate)) {
            push(candidate);
        }
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if is_real_dir(&path) && path.join("level.dat").is_file() {
                push(name);
            }
        }
    }
    names.sort();
    Ok(names)
}

fn property_value(dir: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("server.properties")).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            return Some(value.trim().to_string());
        }
    }
    None
}

/// Update `server.properties` in place: replace existing keys, drop keys with a
/// `None` value and append missing ones. Comments and unknown lines are kept.
fn write_properties(dir: &Path, updates: &[(&str, Option<&str>)]) -> Result<()> {
    let path = dir.join("server.properties");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let mut applied = vec![false; updates.len()];
    let mut out = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let Some((key, _)) = trimmed.split_once('=') else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let key = key.trim();
        let Some(index) = updates.iter().position(|(name, _)| *name == key) else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        if applied[index] {
            continue;
        }
        applied[index] = true;
        if let Some(value) = updates[index].1 {
            out.push_str(&format!("{key}={value}\n"));
        }
    }

    for (index, (key, value)) in updates.iter().enumerate() {
        if !applied[index]
            && let Some(value) = value
        {
            out.push_str(&format!("{key}={value}\n"));
        }
    }

    std::fs::write(&path, out).with_context(|| format!("write {}", path.display()))
}

fn sha1_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

fn resource_pack_authority(url: &str) -> Option<(String, u16)> {
    let (rest, default_port) = if let Some(rest) = url.strip_prefix("http://") {
        (rest, 80u16)
    } else {
        (url.strip_prefix("https://")?, 443u16)
    };
    let authority = rest.split('/').next()?;
    let authority = authority.rsplit('@').next()?;
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = match after.strip_prefix(':') {
            Some(value) => value.parse().ok()?,
            None if after.is_empty() => default_port,
            None => return None,
        };
        return Some((host.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') => Some((host.to_string(), port.parse().ok()?)),
        Some(_) => None,
        None => Some((authority.to_string(), default_port)),
    }
}

fn resource_pack_url_port(url: &str) -> Option<u16> {
    resource_pack_authority(url).map(|(_, port)| port)
}

fn resource_pack_url_reachable(url: &str) -> bool {
    let Some((host, port)) = resource_pack_authority(url) else {
        return false;
    };
    let Ok(addrs) = (host.as_str(), port).to_socket_addrs() else {
        return false;
    };
    for addr in addrs.take(4) {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
            return true;
        }
    }
    false
}

fn server_properties_port(dir: &Path) -> Option<u16> {
    property_value(dir, "server-port")
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|port| *port > 0)
}

struct DetectedFolder {
    version: Option<String>,
    loader: Loader,
    loader_version: Option<String>,
}

/// Derive the Minecraft version from a NeoForge version such as `21.1.268`
/// (`1.21.1`) or `21.4.161` (`1.21.4`).
pub fn minecraft_for_neoforge(loader: &str) -> Option<String> {
    let mut parts = loader.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    if major.is_empty()
        || minor.is_empty()
        || !major.chars().all(|ch| ch.is_ascii_digit())
        || !minor.chars().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    if minor == "0" {
        Some(format!("1.{major}"))
    } else {
        Some(format!("1.{major}.{minor}"))
    }
}

fn detect_folder(dir: &Path) -> Result<DetectedFolder> {
    let neo_root = dir.join("libraries/net/neoforged/neoforge");
    let mut loader_versions = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&neo_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.join("unix_args.txt").is_file()
                && let Some(name) = path.file_name().and_then(|name| name.to_str())
            {
                loader_versions.push(name.to_string());
            }
        }
    }
    loader_versions.sort();
    if let Some(loader_version) = loader_versions.pop() {
        let version = minecraft_for_neoforge(&loader_version);
        return Ok(DetectedFolder {
            version,
            loader: Loader::NeoForge,
            loader_version: Some(loader_version),
        });
    }
    Ok(DetectedFolder {
        version: None,
        loader: Loader::Vanilla,
        loader_version: None,
    })
}

async fn fetch_version_json(client: &Client, mc: &str) -> Result<VersionJson> {
    let manifest = VersionManifest::fetch(client)
        .await
        .context("fetch version manifest")?;
    let entry = manifest
        .find(mc)
        .ok_or_else(|| anyhow!("Minecraft version {mc} not found in the manifest"))?;
    VersionJson::fetch(client, &entry.url)
        .await
        .with_context(|| format!("fetch version JSON for {mc}"))
}

impl Server {
    /// Port the server will actually listen on: `server.properties` wins over
    /// the value stored at creation/import time.
    pub fn effective_port(&self) -> Result<u16> {
        let dir = self.folder()?;
        Ok(server_properties_port(dir).unwrap_or(self.port))
    }

    /// Whether `eula.txt` currently accepts the Minecraft EULA.
    pub fn eula_accepted(&self) -> Result<bool> {
        let path = self.folder()?.join("eula.txt");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
        };
        Ok(text.lines().any(|line| {
            let line = line.trim();
            !line.starts_with('#')
                && line
                    .split_once('=')
                    .is_some_and(|(key, value)| key.trim() == "eula" && value.trim() == "true")
        }))
    }

    /// Write `eula=true` into `eula.txt` (accepting the Minecraft EULA).
    pub fn accept_eula(&self) -> Result<()> {
        let path = self.folder()?.join("eula.txt");
        std::fs::write(&path, "eula=true\n").with_context(|| format!("write {}", path.display()))
    }

    /// Public snapshot used by CLI JSON output and the GUI.
    pub fn snapshot(&self) -> Result<ServerSnapshot> {
        let status = self.status()?;
        let folder = self.folder()?.to_path_buf();
        Ok(ServerSnapshot {
            name: self.name.clone(),
            version: self.version.clone(),
            loader: self.loader.as_str().to_string(),
            loader_version: self.loader_version.clone(),
            port: self.effective_port()?,
            memory_mb: self.memory_mb,
            created: self.created,
            folder: folder.display().to_string(),
            mods: self.mods_dir()?.display().to_string(),
            log: self.log_path()?.display().to_string(),
            eula_accepted: self.eula_accepted()?,
            installed: self.is_installed()?,
            running: status.running,
            pid: status.pid,
            stale_pid: status.stale_pid,
            worlds: server_world_names(&folder)?,
        })
    }

    /// Whether the server files (vanilla jar or NeoForge libraries) are present.
    pub fn is_installed(&self) -> Result<bool> {
        let dir = self.folder()?;
        Ok(match self.loader {
            Loader::Vanilla => dir.join("server.jar").is_file(),
            Loader::NeoForge => self
                .loader_version
                .as_deref()
                .map(|loader| {
                    dir.join("libraries/net/neoforged/neoforge")
                        .join(loader)
                        .join("unix_args.txt")
                        .is_file()
                })
                .unwrap_or(false),
        })
    }

    /// Ensure the Java runtime and the server distribution are installed, then
    /// return the command to launch it. Saves a resolved `loaderVersion`.
    pub async fn prepare(
        &mut self,
        client: &Client,
        root: &RootPaths,
        jobs: usize,
    ) -> Result<ServerCommand> {
        validate_port(self.port)?;
        validate_memory(self.memory_mb)?;
        let _ = self.reconcile_hosted_resource_pack()?;
        let version = fetch_version_json(client, &self.version).await?;
        let java = ensure_runtime(client, root, &version, jobs).await?;
        self.ensure_files(client, root, &version, &java).await?;
        self.command(&java)
    }

    async fn ensure_files(
        &mut self,
        client: &Client,
        root: &RootPaths,
        version: &VersionJson,
        java: &Path,
    ) -> Result<()> {
        let dir = self.folder()?.to_path_buf();
        match self.loader {
            Loader::Vanilla => {
                let descriptor = version
                    .downloads
                    .as_ref()
                    .and_then(|downloads| downloads.server.as_ref())
                    .ok_or_else(|| anyhow!("version {} has no server download", self.version))?;
                let task = DownloadTask::new(
                    descriptor.url.clone(),
                    dir.join("server.jar"),
                    Some(descriptor.sha1.clone()),
                    Some(descriptor.size),
                    format!("{} server", self.version),
                );
                download(client, &task).await?;
            }
            Loader::NeoForge => {
                let versions = neoforge::list_versions(client).await?;
                let loader = match &self.loader_version {
                    Some(loader) => {
                        if !versions.iter().any(|known| known == loader) {
                            bail!("NeoForge {loader} not found in the version list");
                        }
                        loader.clone()
                    }
                    None => neoforge::resolve_loader(&versions, &self.version, None)?.to_string(),
                };
                let args = dir
                    .join("libraries/net/neoforged/neoforge")
                    .join(&loader)
                    .join("unix_args.txt");
                if !args.is_file() {
                    let installed = neoforge::install_server(
                        client,
                        root,
                        &self.version,
                        Some(&loader),
                        java,
                        &dir,
                    )
                    .await?;
                    self.loader_version = Some(installed);
                    self.save()?;
                } else if self.loader_version.as_deref() != Some(loader.as_str()) {
                    self.loader_version = Some(loader);
                    self.save()?;
                }
            }
        }
        Ok(())
    }

    /// Build the launch argv using the given Java runtime. The files are
    /// expected to exist after `prepare` (this also works for GUI/tests).
    pub fn command(&self, java: &Path) -> Result<ServerCommand> {
        validate_memory(self.memory_mb)?;
        let dir = self.folder()?.to_path_buf();
        let mut args = vec![format!("-Xmx{}M", self.memory_mb)];
        match self.loader {
            Loader::Vanilla => {
                if !dir.join("server.jar").is_file() {
                    bail!(
                        "server.jar is missing in {} — start the server once to install it",
                        dir.display()
                    );
                }
                args.push("-jar".to_string());
                args.push("server.jar".to_string());
                args.push("nogui".to_string());
            }
            Loader::NeoForge => {
                let loader = self.loader_version.as_deref().ok_or_else(|| {
                    anyhow!(
                        "NeoForge version is not resolved yet — start the server once to install it"
                    )
                })?;
                let relative = PathBuf::from("libraries/net/neoforged/neoforge")
                    .join(loader)
                    .join("unix_args.txt");
                if !dir.join(&relative).is_file() {
                    bail!(
                        "NeoForge {loader} is not installed in {} — start the server once to install it",
                        dir.display()
                    );
                }
                if dir.join("user_jvm_args.txt").is_file() {
                    args.push("@user_jvm_args.txt".to_string());
                    // Placed after user_jvm_args so the configured memory wins.
                    args.push(format!("-Xmx{}M", self.memory_mb));
                }
                args.push(format!("@{}", relative.display()));
                args.push("nogui".to_string());
            }
        }
        Ok(ServerCommand {
            program: java.to_path_buf(),
            args,
            cwd: dir,
        })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortUpdate {
    pub port: u16,
    pub config_changed: bool,
    pub firewall_updated: bool,
    pub firewall_message: Option<String>,
    pub warning: Option<String>,
}

/// Detect the TCP port Minecraft actually opened from a log line:
/// dedicated server (`Starting Minecraft server on *:25565`) or Open to LAN
/// (`Started serving on 51234` / `Local game hosted on port 51234`).
pub fn parse_opened_port(line: &str) -> Option<u16> {
    if let Some(port) = crate::net::parse_lan_port(line) {
        return Some(port);
    }
    let marker = "Starting Minecraft server on ";
    let index = line.find(marker)?;
    let rest = &line[index + marker.len()..];
    let token = rest.split_whitespace().next()?;
    let token = token.trim_end_matches(|ch: char| !ch.is_ascii_digit());
    let digits = token.rsplit(':').next().unwrap_or(token);
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
    let port = digits.parse::<u16>().ok()?;
    (port > 0).then_some(port)
}

fn report_port_update(update: &PortUpdate) {
    if update.config_changed {
        println!(
            "{}",
            tf(
                "server reports TCP port {0}; updated zerotierPort in config",
                &[&update.port]
            )
        );
    }
    if update.firewall_updated {
        match update
            .firewall_message
            .as_deref()
            .filter(|text| !text.is_empty())
        {
            Some(message) => println!("{message}"),
            None => println!(
                "{}",
                tf("Runa firewall rule updated for TCP {0}", &[&update.port])
            ),
        }
    }
    if let Some(warning) = &update.warning {
        eprintln!(
            "{}",
            tf(
                "warning: failed to update Runa firewall for TCP {0}: {1}",
                &[&update.port, warning]
            )
        );
    }
}

/// Apply the TCP port reported by a running server: persist it as
/// `zerotierPort` in the shared config and update Runa's nftables rule when
/// the ZeroTier network is already prepared.
pub fn apply_opened_port(port: u16) -> Result<PortUpdate> {
    validate_port(port)?;
    let mut config = Config::load();
    let config_changed = config.zerotier_port != port;
    if config_changed {
        config.zerotier_port = port;
        config.save().context("save config")?;
    }
    let mut update = PortUpdate {
        port,
        config_changed,
        firewall_updated: false,
        firewall_message: None,
        warning: None,
    };

    let report = crate::net::fetch_helper_report();
    let Some(state) = report
        .response
        .as_ref()
        .and_then(|response| response.state.as_ref())
        .filter(|state| state.applied)
    else {
        return Ok(update);
    };
    if state.port == port {
        return Ok(update);
    }

    let port_text = port.to_string();
    match crate::net::invoke_net_helper(&["update-port", "--port", &port_text]) {
        Ok(response) => {
            update.firewall_updated = true;
            update.firewall_message = response.message;
        }
        Err(error) => update.warning = Some(format!("{error:#}")),
    }
    Ok(update)
}

/// Resolve the ZeroTier network and TCP port for a server and apply Runa's
/// firewall rules through the helper. Persists `zerotierNetwork` and
/// `zerotierPort` in the shared config. Shared by `runa server net` and the GUI.
pub fn prepare_server_network(
    server: &Server,
    network: Option<String>,
    port: Option<u16>,
) -> Result<crate::net::HelperResponse> {
    let config = Config::load();
    let network = match network {
        Some(value) => crate::net::normalize_network_id(&value)?,
        None => config.zerotier_network.clone().ok_or_else(|| {
            anyhow!(
                "{}",
                crate::i18n::tr(
                    "network not selected: pass --network or `runa config set zerotierNetwork <id>`"
                )
            )
        })?,
    };
    let port = match port {
        Some(port) => crate::net::validate_port(port)?,
        None => server.effective_port()?,
    };
    let port_text = port.to_string();
    let mut response =
        crate::net::invoke_net_helper(&["prepare", "--network", &network, "--port", &port_text])?;
    // `prepare` resets the optional pack-host firewall port. If this server
    // still has a live Runa-hosted pack, reopen its TCP port; if that fails,
    // disable the pack instead of leaving a required dead URL behind.
    if let Some(host) = server.hosted_resource_pack() {
        let status = server.resource_pack_status()?;
        if status.url.as_deref() == Some(host.url.as_str())
            && resource_pack_url_reachable(&host.url)
            && let Some(pack_port) = resource_pack_url_port(&host.url)
        {
            let pack_port_text = pack_port.to_string();
            match crate::net::invoke_net_helper(&["pack-port", "--port", &pack_port_text]) {
                Ok(_) => {
                    if let Some(state) = response.state.as_mut() {
                        state.pack_port = Some(pack_port);
                    }
                }
                Err(error) => {
                    let mut stale = server.clone();
                    stale.clear_resource_pack()?;
                    return Err(anyhow!(tf(
                        "Resource pack host port could not be reopened: {0}",
                        &[&format!("{error:#}")]
                    )));
                }
            }
        }
    }
    let mut config = Config::load();
    config.zerotier_network = Some(network);
    config.zerotier_port = port;
    config.save()?;
    Ok(response)
}

/// Remove Runa's firewall rules through the helper (`runa server net --remove`).
pub fn unprepare_server_network() -> Result<crate::net::HelperResponse> {
    crate::net::invoke_net_helper(&["unprepare"])
}

fn read_pid(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|pid| *pid > 0 && *pid <= i32::MAX as u32)
}

#[cfg(unix)]
fn pid_alive(pid: u32) -> bool {
    if pid == 0 || pid > i32::MAX as u32 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        let proc_entry = Path::new("/proc").join(pid.to_string());
        if !proc_entry.exists() {
            return false;
        }
        if let Ok(stat) = std::fs::read_to_string(proc_entry.join("stat"))
            && let Some(index) = stat.rfind(')')
        {
            let state = stat[index + 1..].trim_start().chars().next();
            if matches!(state, Some('Z' | 'X' | 'x')) {
                return false;
            }
        }
    }
    let result = unsafe { libc::kill(pid as i32, 0) };
    if result == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(unix))]
fn pid_alive(_pid: u32) -> bool {
    false
}

#[cfg(unix)]
fn send_signal(pid: u32, signal: i32) -> std::io::Result<()> {
    if pid == 0 || pid > i32::MAX as u32 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid pid",
        ));
    }
    let result = unsafe { libc::kill(pid as i32, signal) };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn print_line(is_stderr: bool, line: &str) {
    if is_stderr {
        let _ = writeln!(std::io::stderr(), "{line}");
    } else {
        let _ = writeln!(std::io::stdout(), "{line}");
    }
}

async fn pump_lines<R>(
    reader: R,
    tx: mpsc::UnboundedSender<(bool, String)>,
    is_stderr: bool,
) -> std::io::Result<()>
where
    R: AsyncRead + Unpin,
{
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        print_line(is_stderr, &line);
        let _ = tx.send((is_stderr, line));
    }
    Ok(())
}

async fn pump_session_lines<R>(
    reader: R,
    log: std::sync::Arc<Mutex<tokio::fs::File>>,
) -> std::io::Result<()>
where
    R: AsyncRead + Unpin,
{
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        let mut file = log.lock().await;
        file.write_all(line.as_bytes()).await?;
        file.write_all(b"\n").await?;
        file.flush().await?;
    }
    Ok(())
}

async fn write_log(
    mut file: tokio::fs::File,
    mut rx: mpsc::UnboundedReceiver<(bool, String)>,
) -> std::io::Result<()> {
    while let Some((_, line)) = rx.recv().await {
        file.write_all(line.as_bytes()).await?;
        file.write_all(b"\n").await?;
        file.flush().await?;
    }
    file.flush().await
}

impl Server {
    fn ensure_not_running(&self) -> Result<()> {
        let status = self.status()?;
        if let Some(pid) = status.pid {
            bail!("server {} is already running (pid {pid})", self.name);
        }
        if status.stale_pid {
            let _ = std::fs::remove_file(self.pid_path()?);
        }
        Ok(())
    }

    fn write_pid(&self, pid: u32) -> Result<()> {
        let path = self.pid_path()?;
        std::fs::write(&path, format!("{pid}\n"))
            .with_context(|| format!("write {}", path.display()))
    }

    fn remove_pid(&self) {
        if let Ok(path) = self.pid_path() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Whether a server process is running, according to its PID file.
    pub fn status(&self) -> Result<ServerStatus> {
        let path = self.pid_path()?;
        if !path.exists() {
            return Ok(ServerStatus {
                running: false,
                pid: None,
                stale_pid: false,
            });
        }
        match read_pid(&path) {
            Some(pid) if pid_alive(pid) => Ok(ServerStatus {
                running: true,
                pid: Some(pid),
                stale_pid: false,
            }),
            _ => Ok(ServerStatus {
                running: false,
                pid: None,
                stale_pid: true,
            }),
        }
    }

    /// Follow the server log from `start_offset` until the process with
    /// `expected_pid` exits; call `on_port` for each newly reported port.
    async fn watch_log_ports<F>(
        &self,
        log_path: &Path,
        start_offset: u64,
        expected_pid: u32,
        mut on_port: F,
    ) -> Result<()>
    where
        F: FnMut(u16),
    {
        let mut file = std::fs::File::open(log_path)
            .with_context(|| format!("open {}", log_path.display()))?;
        file.seek(SeekFrom::Start(start_offset))
            .with_context(|| format!("seek {}", log_path.display()))?;
        let mut pending = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            loop {
                match file.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        pending.extend_from_slice(&buffer[..count]);
                        while let Some(index) = pending.iter().position(|byte| *byte == b'\n') {
                            let line: Vec<u8> = pending.drain(..=index).collect();
                            let line = String::from_utf8_lossy(&line);
                            let line = line.trim_end_matches(['\r', '\n']);
                            if let Some(port) = parse_opened_port(line) {
                                on_port(port);
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        return Err(error).with_context(|| format!("read {}", log_path.display()));
                    }
                }
            }
            if self.status()?.pid != Some(expected_pid) {
                break;
            }
            tokio::time::sleep(PORT_WATCH_INTERVAL).await;
        }
        if !pending.is_empty() {
            let line = String::from_utf8_lossy(&pending);
            if let Some(port) = parse_opened_port(line.trim_end_matches(['\r', '\n'])) {
                on_port(port);
            }
        }
        Ok(())
    }

    /// Watch a running server's log and apply the TCP port Minecraft reports:
    /// update `zerotierPort` in the config and refresh the prepared nftables
    /// rule without any manual `net prepare` / `config set`.
    pub async fn watch_runtime_port(&self, expected_pid: u32, start_offset: u64) -> Result<()> {
        let log_path = self.log_path()?;
        let mut last_port = None;
        self.watch_log_ports(&log_path, start_offset, expected_pid, |port| {
            if last_port == Some(port) {
                return;
            }
            last_port = Some(port);
            match apply_opened_port(port) {
                Ok(update) => report_port_update(&update),
                Err(error) => eprintln!(
                    "{}",
                    tf(
                        "warning: failed to apply server TCP port {0}: {1}",
                        &[&port, &format!("{error:#}")]
                    )
                ),
            }
        })
        .await
    }

    /// Run the server attached to the terminal: stdin is forwarded (so `op`,
    /// `gamerule`, `stop` work) and stdout/stderr go both to the terminal and
    /// to `<server>/logs/runa-server.log`. The log is watched for the port
    /// Minecraft actually opens.
    pub async fn run_foreground(&self, command: &ServerCommand) -> Result<i32> {
        self.ensure_not_running()?;
        let log_path = self.log_path()?;
        if let Some(parent) = log_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let log_file = tokio::fs::File::create(&log_path)
            .await
            .with_context(|| format!("create {}", log_path.display()))?;

        let mut child = tokio::process::Command::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .stdin(Stdio::inherit())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("spawn {}", command.program.display()))?;
        let pid = child
            .id()
            .ok_or_else(|| anyhow!("server process has no PID"))?;
        if let Err(error) = self.write_pid(pid) {
            let _ = child.kill().await;
            return Err(error);
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("server stdout pipe is missing"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow!("server stderr pipe is missing"))?;
        let (tx, rx) = mpsc::unbounded_channel::<(bool, String)>();
        let stdout_pump = tokio::spawn(pump_lines(stdout, tx.clone(), false));
        let stderr_pump = tokio::spawn(pump_lines(stderr, tx, true));
        let log_writer = tokio::spawn(write_log(log_file, rx));
        let watcher = self.clone();
        let port_watcher = tokio::spawn(async move {
            if let Err(error) = watcher.watch_runtime_port(pid, 0).await {
                eprintln!(
                    "{}",
                    tf(
                        "warning: server port watcher stopped: {0}",
                        &[&format!("{error:#}")]
                    )
                );
            }
        });

        let wait = child.wait().await;
        let _ = stdout_pump.await;
        let _ = stderr_pump.await;
        let _ = log_writer.await;
        self.remove_pid();
        let _ = port_watcher.await;

        let status = wait.context("wait for Minecraft server")?;
        Ok(status.code().unwrap_or(-1))
    }

    /// Start the server with piped stdin/stdout/stderr for an interactive GUI
    /// console. Output is written (and flushed line by line) to
    /// `<server>/logs/runa-server.log`; commands go to stdin via
    /// [`ManagedServer::send_command`]. Requires a Tokio runtime context.
    pub fn spawn_managed(&self, command: &ServerCommand) -> Result<ManagedServer> {
        self.ensure_not_running()?;
        let log_path = self.log_path()?;
        if let Some(parent) = log_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let log_file = std::fs::File::create(&log_path)
            .with_context(|| format!("create {}", log_path.display()))?;

        let mut child = tokio::process::Command::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("spawn {}", command.program.display()))?;
        let pid = child
            .id()
            .ok_or_else(|| anyhow!("server process has no PID"))?;
        if let Err(error) = self.write_pid(pid) {
            let _ = child.start_kill();
            return Err(error);
        }

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("server stdin pipe is missing"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("server stdout pipe is missing"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| anyhow!("server stderr pipe is missing"))?;

        let log = std::sync::Arc::new(Mutex::new(tokio::fs::File::from_std(log_file)));
        let (input_tx, mut input_rx) = mpsc::unbounded_channel::<String>();
        let (exit_tx, exit_rx) = oneshot::channel();
        let server = self.clone();

        tokio::spawn(async move {
            let mut stdin = stdin;
            let writer = tokio::spawn(async move {
                while let Some(line) = input_rx.recv().await {
                    if stdin.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                    if stdin.write_all(b"\n").await.is_err() {
                        break;
                    }
                    if stdin.flush().await.is_err() {
                        break;
                    }
                }
            });
            let stdout_pump = tokio::spawn(pump_session_lines(stdout, log.clone()));
            let stderr_pump = tokio::spawn(pump_session_lines(stderr, log));
            let watcher = server.clone();
            let port_watcher = tokio::spawn(async move {
                if let Err(error) = watcher.watch_runtime_port(pid, 0).await {
                    eprintln!(
                        "{}",
                        tf(
                            "warning: server port watcher stopped: {0}",
                            &[&format!("{error:#}")]
                        )
                    );
                }
            });

            let wait = child.wait().await;
            let _ = stdout_pump.await;
            let _ = stderr_pump.await;
            writer.abort();
            server.remove_pid();
            let _ = port_watcher.await;
            let result = wait
                .map(|status| status.code().unwrap_or(-1))
                .context("wait for Minecraft server");
            let _ = exit_tx.send(result);
        });

        Ok(ManagedServer {
            pid,
            log_path,
            input: input_tx,
            exit: exit_rx,
        })
    }

    /// Start the server in the background (stdin closed, output appended to
    /// `<server>/logs/runa-server.log`, PID stored in the folder).
    pub fn spawn_detached(&self, command: &ServerCommand) -> Result<u32> {
        self.ensure_not_running()?;
        let log_path = self.log_path()?;
        if let Some(parent) = log_path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .with_context(|| format!("open {}", log_path.display()))?;
        let log_err = log
            .try_clone()
            .with_context(|| format!("clone {}", log_path.display()))?;

        let child = tokio::process::Command::new(&command.program)
            .args(&command.args)
            .current_dir(&command.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn()
            .with_context(|| format!("spawn {}", command.program.display()))?;
        let pid = child
            .id()
            .ok_or_else(|| anyhow!("server process has no PID"))?;

        if let Err(error) = self.write_pid(pid) {
            #[cfg(unix)]
            let _ = send_signal(pid, libc::SIGKILL);
            return Err(error);
        }
        Ok(pid)
    }

    /// Ask the running server to stop (SIGTERM first, SIGKILL after timeout).
    pub async fn stop(&self, timeout: Duration) -> Result<StopResult> {
        let pid_path = self.pid_path()?;
        let Some(pid) = read_pid(&pid_path) else {
            if pid_path.exists() {
                let _ = std::fs::remove_file(&pid_path);
            }
            bail!("server {} is not running", self.name);
        };
        if !pid_alive(pid) {
            let _ = std::fs::remove_file(&pid_path);
            bail!(
                "server {} is not running (removed stale pid {pid})",
                self.name
            );
        }

        #[cfg(unix)]
        {
            send_signal(pid, libc::SIGTERM)
                .with_context(|| format!("send SIGTERM to pid {pid}"))?;
            let deadline = Instant::now() + timeout;
            while Instant::now() < deadline {
                if !pid_alive(pid) {
                    let _ = std::fs::remove_file(&pid_path);
                    return Ok(StopResult { pid, forced: false });
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            send_signal(pid, libc::SIGKILL)
                .with_context(|| format!("send SIGKILL to pid {pid}"))?;
            for _ in 0..25 {
                if !pid_alive(pid) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let _ = std::fs::remove_file(&pid_path);
            Ok(StopResult { pid, forced: true })
        }
        #[cfg(not(unix))]
        {
            let _ = timeout;
            bail!("stopping a server is not supported on this platform yet")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> RootPaths {
        let dir = std::env::temp_dir().join(format!("runa-server-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        RootPaths::new(dir)
    }

    #[test]
    fn maps_neoforge_versions_to_minecraft() {
        assert_eq!(
            minecraft_for_neoforge("21.1.268").as_deref(),
            Some("1.21.1")
        );
        assert_eq!(
            minecraft_for_neoforge("21.4.161").as_deref(),
            Some("1.21.4")
        );
        assert_eq!(minecraft_for_neoforge("21.0.167").as_deref(), Some("1.21"));
        assert_eq!(minecraft_for_neoforge("bad"), None);
    }

    #[test]
    fn parses_opened_ports_from_minecraft_logs() {
        assert_eq!(
            parse_opened_port(
                "[12:00:00] [Server thread/INFO]: Starting Minecraft server on *:25565"
            ),
            Some(25565)
        );
        assert_eq!(
            parse_opened_port(
                "[12:00:00] [Server thread/INFO]: Starting Minecraft server on 0.0.0.0:25570"
            ),
            Some(25570)
        );
        assert_eq!(
            parse_opened_port("Starting Minecraft server on [::]:25572"),
            Some(25572)
        );
        assert_eq!(
            parse_opened_port("[12:00:00] [Server thread/INFO]: Started serving on 51234"),
            Some(51234)
        );
        assert_eq!(
            parse_opened_port("Local game hosted on port 51235"),
            Some(51235)
        );
        assert_eq!(parse_opened_port("Preparing level \"world\""), None);
        assert_eq!(parse_opened_port("Starting Minecraft server on *:0"), None);
    }

    #[tokio::test]
    async fn watches_only_new_log_lines_for_port() {
        let root = temp_root("watch");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "watched", &options).unwrap();
        let folder = server.folder().unwrap().to_path_buf();
        let log = folder.join("logs/runa-server.log");
        std::fs::write(&log, "Starting Minecraft server on *:12345\n").unwrap();
        let offset = std::fs::metadata(&log).unwrap().len();
        let pid = std::process::id();
        std::fs::write(folder.join(PID_FILE), format!("{pid}\n")).unwrap();

        let (tx, mut rx) = mpsc::unbounded_channel::<u16>();
        let watcher = server.clone();
        let log_clone = log.clone();
        let task = tokio::spawn(async move {
            watcher
                .watch_log_ports(&log_clone, offset, pid, |port| {
                    let _ = tx.send(port);
                })
                .await
        });
        let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
        file.write_all(b"[Server thread/INFO]: Starting Minecraft server on *:25577\n")
            .unwrap();
        file.flush().unwrap();
        let port = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(port, 25577);
        std::fs::remove_file(folder.join(PID_FILE)).unwrap();
        tokio::time::timeout(Duration::from_secs(3), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }

    #[test]
    fn creates_lists_and_removes_vanilla() {
        let root = temp_root("create");
        let options = ServerOptions {
            version: "1.21.1".into(),
            accept_eula: true,
            port: 25570,
            memory_mb: 1536,
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "survival", &options).unwrap();
        assert_eq!(server.name, "survival");
        assert_eq!(server.version, "1.21.1");
        assert_eq!(server.loader, Loader::Vanilla);
        assert_eq!(server.effective_port().unwrap(), 25570);
        assert!(server.folder().unwrap().join("mods").is_dir());
        assert!(server.folder().unwrap().join("eula.txt").is_file());
        let props =
            std::fs::read_to_string(server.folder().unwrap().join("server.properties")).unwrap();
        assert!(props.contains("online-mode=false"));
        assert!(props.contains("server-port=25570"));

        let snapshot = server.snapshot().unwrap();
        assert_eq!(snapshot.name, "survival");
        assert_eq!(snapshot.port, 25570);
        assert_eq!(snapshot.loader, "vanilla");
        assert!(snapshot.eula_accepted);
        assert!(!snapshot.installed);
        assert!(!snapshot.running);

        let loaded = Server::load(&root, "survival").unwrap();
        assert_eq!(loaded.memory_mb, 1536);
        assert_eq!(Server::list(&root).unwrap().len(), 1);
        assert!(Server::create(&root, "survival", &options).is_err());
        assert!(loaded.eula_accepted().unwrap());
        std::fs::remove_file(loaded.folder().unwrap().join("eula.txt")).unwrap();
        assert!(!loaded.eula_accepted().unwrap());
        loaded.accept_eula().unwrap();
        assert!(loaded.eula_accepted().unwrap());

        // Removing only Runa's metadata keeps the world and folder intact.
        let folder = Server::remove(&root, "survival", false).unwrap();
        assert!(folder.exists());
        assert!(!folder.join(META_FILE).exists());
        assert!(Server::list(&root).unwrap().is_empty());
        let reimport = ImportOptions {
            version: Some("1.21.1".into()),
            ..ImportOptions::default()
        };
        assert!(Server::import(&root, "survival", &folder, &reimport).is_ok());
        let folder = Server::remove(&root, "survival", true).unwrap();
        assert!(!folder.exists());
        assert!(Server::list(&root).unwrap().is_empty());
        assert!(Server::load(&root, "survival").is_err());
    }

    #[test]
    fn create_without_eula_leaves_file_absent() {
        let root = temp_root("no-eula");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "fresh", &options).unwrap();
        assert!(!server.folder().unwrap().join("eula.txt").exists());
    }

    #[test]
    fn imports_existing_neoforge_folder_without_touching_files() {
        let root = temp_root("import");
        let folder = root.root().join("existing-server");
        let libs = folder.join("libraries/net/neoforged/neoforge/21.1.268");
        std::fs::create_dir_all(&libs).unwrap();
        std::fs::write(libs.join("unix_args.txt"), "-cp libs/*").unwrap();
        std::fs::write(
            folder.join("server.properties"),
            "# comment\nonline-mode=false\nserver-port=25580\n",
        )
        .unwrap();
        std::fs::write(folder.join("eula.txt"), "eula=false\n").unwrap();
        std::fs::write(folder.join("world.marker"), "keep").unwrap();

        let server = Server::import(&root, "imported", &folder, &ImportOptions::default()).unwrap();
        assert_eq!(server.version, "1.21.1");
        assert_eq!(server.loader, Loader::NeoForge);
        assert_eq!(server.loader_version.as_deref(), Some("21.1.268"));
        assert_eq!(server.port, 25580);
        assert_eq!(server.effective_port().unwrap(), 25580);
        assert!(folder.join(META_FILE).is_file());
        assert_eq!(
            std::fs::read_to_string(folder.join("eula.txt")).unwrap(),
            "eula=false\n"
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("world.marker")).unwrap(),
            "keep"
        );
        assert_eq!(Server::load(&root, "imported").unwrap().version, "1.21.1");

        // A second import of the same folder (under another name) is refused.
        assert!(Server::import(&root, "second", &folder, &ImportOptions::default()).is_err());

        // Path edits are reflected by effective_port().
        std::fs::write(folder.join("server.properties"), "server-port=25600\n").unwrap();
        assert_eq!(server.effective_port().unwrap(), 25600);
    }

    #[test]
    fn import_requires_version_when_it_cannot_be_detected() {
        let root = temp_root("import-vanilla");
        let folder = root.root().join("plain");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("server.jar"), "jar").unwrap();
        assert!(Server::import(&root, "plain", &folder, &ImportOptions::default()).is_err());
        let overrides = ImportOptions {
            version: Some("1.20.1".into()),
            loader: Some(Loader::Vanilla),
            ..ImportOptions::default()
        };
        let server = Server::import(&root, "plain", &folder, &overrides).unwrap();
        assert_eq!(server.version, "1.20.1");
        assert_eq!(server.loader, Loader::Vanilla);
        assert_eq!(server.effective_port().unwrap(), DEFAULT_PORT);
    }

    #[test]
    fn command_uses_expected_arguments() {
        let root = temp_root("command");
        let options = ServerOptions {
            version: "1.21.1".into(),
            memory_mb: 3072,
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "cmd", &options).unwrap();
        let folder = server.folder().unwrap().to_path_buf();
        std::fs::write(folder.join("server.jar"), "jar").unwrap();
        let command = server.command(Path::new("/java")).unwrap();
        assert_eq!(command.program, PathBuf::from("/java"));
        assert_eq!(
            command.args,
            vec!["-Xmx3072M", "-jar", "server.jar", "nogui"]
        );
        assert_eq!(command.cwd, folder);

        server.loader = Loader::NeoForge;
        server.loader_version = Some("21.1.268".into());
        let libs = folder.join("libraries/net/neoforged/neoforge/21.1.268");
        std::fs::create_dir_all(&libs).unwrap();
        std::fs::write(libs.join("unix_args.txt"), "-cp libs/*").unwrap();
        std::fs::write(folder.join("user_jvm_args.txt"), "-Xmx1G\n").unwrap();
        let command = server.command(Path::new("/java")).unwrap();
        assert_eq!(
            command.args,
            vec![
                "-Xmx3072M".to_string(),
                "@user_jvm_args.txt".to_string(),
                "-Xmx3072M".to_string(),
                "@libraries/net/neoforged/neoforge/21.1.268/unix_args.txt".to_string(),
                "nogui".to_string(),
            ]
        );
    }

    #[test]
    fn status_reports_stale_pid() {
        let root = temp_root("status");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "stale", &options).unwrap();
        std::fs::write(server.folder().unwrap().join(PID_FILE), "4294967295\n").unwrap();
        let status = server.status().unwrap();
        assert!(!status.running);
        assert!(status.stale_pid);
        assert!(status.pid.is_none());
        assert!(server.ensure_not_running().is_ok());
        assert!(!server.folder().unwrap().join(PID_FILE).exists());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn managed_session_accepts_commands_and_streams_log() {
        let root = temp_root("managed");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "managed", &options).unwrap();
        let command = ServerCommand {
            program: PathBuf::from("/bin/sh"),
            args: vec![
                "-c".into(),
                "read line; echo \"cmd:$line\"; exec sleep 0.2".into(),
            ],
            cwd: server.folder().unwrap().to_path_buf(),
        };
        let session = server.spawn_managed(&command).unwrap();
        assert!(session.pid > 1);
        assert!(server.status().unwrap().running);
        session.command_sender().send("list".into()).unwrap();
        let code = session.wait().await.unwrap();
        assert_eq!(code, 0);
        let log = std::fs::read_to_string(server.log_path().unwrap()).unwrap();
        assert!(log.contains("cmd:list"));
        let status = server.status().unwrap();
        assert!(!status.running);
        assert!(!status.stale_pid);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn detached_process_status_and_stop() {
        let root = temp_root("detached");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "proc", &options).unwrap();
        let command = ServerCommand {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), "echo server-ready; exec sleep 30".into()],
            cwd: server.folder().unwrap().to_path_buf(),
        };
        let pid = server.spawn_detached(&command).unwrap();
        assert!(pid > 1);
        let status = server.status().unwrap();
        assert!(status.running);
        assert_eq!(status.pid, Some(pid));

        let log = server.log_path().unwrap();
        for _ in 0..25 {
            if std::fs::read_to_string(&log)
                .map(|text| text.contains("server-ready"))
                .unwrap_or(false)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .contains("server-ready")
        );

        let result = server.stop(Duration::from_secs(5)).await.unwrap();
        assert_eq!(result.pid, pid);
        assert!(!result.forced);
        let status = server.status().unwrap();
        assert!(!status.running);
        assert!(!status.stale_pid);
    }

    #[test]
    fn resource_pack_properties_roundtrip() {
        let root = temp_root("resourcepack");
        let options = ServerOptions {
            version: "1.21.4".into(),
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "pack", &options).unwrap();
        let dir = server.resourcepacks_dir().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.zip"), b"zipdata").unwrap();

        let status = server.resource_pack_status().unwrap();
        assert!(status.url.is_none());
        assert!(!status.required);

        let status = server
            .set_resource_pack("pack.zip", "https://example.com/pack.zip", true)
            .unwrap();
        assert_eq!(status.url.as_deref(), Some("https://example.com/pack.zip"));
        assert!(status.required);
        assert_eq!(status.sha1.as_deref().map(str::len), Some(40));
        let props_path = server.folder().unwrap().join("server.properties");
        let props = std::fs::read_to_string(&props_path).unwrap();
        assert!(props.contains("resource-pack=https://example.com/pack.zip"));
        assert!(props.contains("require-resource-pack=true"));
        assert!(props.contains("online-mode=false"));

        assert!(
            server
                .set_resource_pack("missing.zip", "https://example.com/x.zip", false)
                .is_err()
        );
        assert!(
            server
                .set_resource_pack("pack.zip", "ftp://example.com/x.zip", false)
                .is_err()
        );

        let status = server.clear_resource_pack().unwrap();
        assert!(status.url.is_none());
        assert!(!status.required);
        let props = std::fs::read_to_string(&props_path).unwrap();
        assert!(!props.lines().any(|line| line.starts_with("resource-pack=")));
        assert!(
            !props
                .lines()
                .any(|line| line.starts_with("resource-pack-sha1="))
        );
        assert!(props.contains("require-resource-pack=false"));
        assert!(props.contains("online-mode=false"));
    }

    #[test]
    fn stale_hosted_resource_pack_is_disabled() {
        use std::net::TcpListener;

        let root = temp_root("hosted-pack");
        let options = ServerOptions {
            version: "1.21.4".into(),
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "hosted", &options).unwrap();
        let dir = server.resourcepacks_dir().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.zip"), b"zipdata").unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}/resourcepack.zip");
        server
            .set_hosted_resource_pack("pack.zip", &url, true)
            .unwrap();
        assert!(server.hosted_resource_pack().is_some());
        assert!(server.reconcile_hosted_resource_pack().unwrap().is_none());

        drop(listener);
        let previous = server.reconcile_hosted_resource_pack().unwrap();
        assert!(previous.is_some());
        let status = server.resource_pack_status().unwrap();
        assert!(status.url.is_none());
        assert!(!status.required);
        let reloaded = Server::load(&root, "hosted").unwrap();
        assert!(reloaded.hosted_resource_pack().is_none());
    }

    #[test]
    fn external_resource_pack_is_not_disabled() {
        let root = temp_root("external-pack");
        let options = ServerOptions {
            version: "1.21.4".into(),
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "external", &options).unwrap();
        let dir = server.resourcepacks_dir().unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pack.zip"), b"zipdata").unwrap();
        server
            .set_resource_pack("pack.zip", "https://example.invalid/pack.zip", true)
            .unwrap();
        assert!(server.hosted_resource_pack().is_none());
        assert!(server.reconcile_hosted_resource_pack().unwrap().is_none());
        let status = server.resource_pack_status().unwrap();
        assert_eq!(
            status.url.as_deref(),
            Some("https://example.invalid/pack.zip")
        );
        assert!(status.required);
    }

    #[test]
    fn wipe_removes_worlds_and_keeps_server_files() {
        let root = temp_root("wipe");
        let options = ServerOptions {
            version: "1.21.1".into(),
            accept_eula: true,
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "wipe-me", &options).unwrap();
        let folder = server.folder().unwrap().to_path_buf();
        std::fs::create_dir_all(folder.join("world/region")).unwrap();
        std::fs::write(folder.join("world/level.dat"), b"level").unwrap();
        std::fs::write(folder.join("world/region/r.0.0.mca"), b"region").unwrap();
        std::fs::create_dir_all(folder.join("world_nether/DIM-1")).unwrap();
        std::fs::write(folder.join("world_nether/DIM-1/data"), b"nether").unwrap();
        std::fs::create_dir_all(folder.join("world_the_end")).unwrap();
        std::fs::create_dir_all(folder.join("custom")).unwrap();
        std::fs::write(folder.join("custom/level.dat"), b"custom").unwrap();
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(folder.join("mods/keep.jar"), b"mod").unwrap();
        std::fs::write(
            folder.join("server.properties"),
            "level-name=world\nport=25565\n",
        )
        .unwrap();

        assert_eq!(
            server.worlds().unwrap(),
            vec!["custom", "world", "world_nether", "world_the_end"]
        );
        let result = server.wipe_worlds().unwrap();
        assert_eq!(
            result.removed,
            vec!["custom", "world", "world_nether", "world_the_end"]
        );
        assert!(result.freed_bytes >= 20);
        assert!(!folder.join("world").exists());
        assert!(!folder.join("custom").exists());
        assert!(folder.join("mods/keep.jar").is_file());
        assert!(folder.join("server.properties").is_file());
        assert!(folder.join(META_FILE).is_file());
        assert!(server.worlds().unwrap().is_empty());
        Server::remove(&root, "wipe-me", true).unwrap();
    }

    #[test]
    fn wipe_rejects_level_name_traversal() {
        let root = temp_root("wipe-traversal");
        let options = ServerOptions {
            version: "1.21.1".into(),
            ..ServerOptions::default()
        };
        let server = Server::create(&root, "bad-level", &options).unwrap();
        let folder = server.folder().unwrap().to_path_buf();
        std::fs::write(folder.join("server.properties"), "level-name=../outside\n").unwrap();
        let error = server.wipe_worlds().unwrap_err().to_string();
        assert!(error.contains("level-name"), "{error}");
        std::fs::remove_dir_all(&folder).ok();
    }

    #[tokio::test]
    #[ignore = "network: downloads a Minecraft server and Java runtime"]
    async fn downloads_vanilla_server() {
        let root = temp_root("network-vanilla");
        let options = ServerOptions {
            version: "1.21.1".into(),
            accept_eula: true,
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "vanilla", &options).unwrap();
        let client = crate::http::client().unwrap();
        let command = server.prepare(&client, &root, 4).await.unwrap();
        assert!(server.is_installed().unwrap());
        assert!(command.args.contains(&"server.jar".to_string()));
    }

    #[tokio::test]
    #[ignore = "network: downloads NeoForge and a Minecraft server"]
    async fn installs_neoforge_server() {
        let root = temp_root("network-neoforge");
        let options = ServerOptions {
            version: "1.21.1".into(),
            loader: Loader::NeoForge,
            accept_eula: true,
            ..ServerOptions::default()
        };
        let mut server = Server::create(&root, "neoforge", &options).unwrap();
        let client = crate::http::client().unwrap();
        let command = server.prepare(&client, &root, 4).await.unwrap();
        assert!(server.loader_version.is_some());
        assert!(server.is_installed().unwrap());
        assert!(
            command
                .args
                .iter()
                .any(|arg| arg.ends_with("unix_args.txt"))
        );
    }
}
