//! QObject facade exposed to QML: builds, shared config, mods and launch glue.

#![allow(clippy::too_many_arguments)]

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use runa_core::config::{Config, WindowFrame};
use runa_core::content::{self, ContentKind};
use runa_core::i18n::{self, tf, tr, Language};
use runa_core::instance::{Instance, Loader};
use runa_core::launcher::{LaunchSettings, VersionInfo};
use runa_core::mods;
use runa_core::net::{self, HelperReport, NetStatus, SavedServer};
use runa_core::paths::{self, RootPaths};
use runa_core::server::{ImportOptions, Server, ServerOptions, ServerSnapshot};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::worker::{self, Event, NetRequest, RunRequest, ServerNetRequest};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, root_path, cxx_name = "rootPath")]
        #[qproperty(QString, config_path, cxx_name = "configPath")]
        #[qproperty(QString, version)]
        #[qproperty(i32, scroll)]
        #[qproperty(QString, user_name, cxx_name = "userName")]
        #[qproperty(QString, status)]
        #[qproperty(QString, progress_label, cxx_name = "progressLabel")]
        #[qproperty(QString, log_text, cxx_name = "logText")]
        #[qproperty(QString, versions_json, cxx_name = "versionsJson")]
        #[qproperty(QString, instances_json, cxx_name = "instancesJson")]
        #[qproperty(QString, content_kind, cxx_name = "contentKind")]
        #[qproperty(QString, content_json, cxx_name = "contentJson")]
        #[qproperty(QString, content_results_json, cxx_name = "contentResultsJson")]
        #[qproperty(bool, content_searching, cxx_name = "contentSearching")]
        #[qproperty(QString, selected_instance, cxx_name = "selectedInstance")]
        #[qproperty(QString, selected_version, cxx_name = "selectedVersion")]
        #[qproperty(QString, selected_loader, cxx_name = "selectedLoader")]
        #[qproperty(QString, selected_instance_path, cxx_name = "selectedInstancePath")]
        #[qproperty(i32, memory_mb, cxx_name = "memoryMb")]
        #[qproperty(i32, max_memory_mb, cxx_name = "maxMemoryMb")]
        #[qproperty(f64, progress)]
        #[qproperty(bool, busy)]
        #[qproperty(bool, playing)]
        #[qproperty(bool, snapshots)]
        #[qproperty(bool, with_assets, cxx_name = "withAssets")]
        #[qproperty(i32, jobs)]
        #[qproperty(QString, player_uuid, cxx_name = "playerUuid")]
        #[qproperty(QString, accent)]
        #[qproperty(QString, language)]
        #[qproperty(QString, language_pref, cxx_name = "languagePref")]
        #[qproperty(QString, start_page, cxx_name = "startPage")]
        #[qproperty(QString, screenshot_path, cxx_name = "screenshotPath")]
        #[qproperty(i32, screenshot_delay, cxx_name = "screenshotDelay")]
        #[qproperty(bool, splash_enabled, cxx_name = "splashEnabled")]
        #[qproperty(QString, window_frame, cxx_name = "windowFrame")]
        #[qproperty(bool, frameless)]
        #[qproperty(QString, net_json, cxx_name = "netJson")]
        #[qproperty(bool, net_busy, cxx_name = "netBusy")]
        #[qproperty(QString, servers_json, cxx_name = "serversJson")]
        #[qproperty(QString, selected_server, cxx_name = "selectedServer")]
        #[qproperty(QString, server_mods_json, cxx_name = "serverModsJson")]
        #[qproperty(QString, server_mod_results_json, cxx_name = "serverModResultsJson")]
        #[qproperty(
            QString,
            server_resourcepacks_json,
            cxx_name = "serverResourcePacksJson"
        )]
        #[qproperty(
            QString,
            server_resourcepack_results_json,
            cxx_name = "serverResourcePackResultsJson"
        )]
        #[qproperty(bool, server_resourcepacks_busy, cxx_name = "serverResourcePacksBusy")]
        #[qproperty(QString, server_resource_pack_url, cxx_name = "serverResourcePackUrl")]
        #[qproperty(
            QString,
            server_resource_pack_sha1,
            cxx_name = "serverResourcePackSha1"
        )]
        #[qproperty(
            bool,
            server_resource_pack_required,
            cxx_name = "serverResourcePackRequired"
        )]
        #[qproperty(QString, server_pack_host_url, cxx_name = "serverResourcePackHostUrl")]
        #[qproperty(
            QString,
            server_pack_host_file,
            cxx_name = "serverResourcePackHostFile"
        )]
        #[qproperty(
            QString,
            server_pack_host_server,
            cxx_name = "serverResourcePackHostServer"
        )]
        #[qproperty(bool, server_pack_host_busy, cxx_name = "serverResourcePackHostBusy")]
        #[qproperty(QString, server_log_text, cxx_name = "serverLogText")]
        #[qproperty(bool, server_busy, cxx_name = "serverBusy")]
        #[qproperty(QString, server_busy_name, cxx_name = "serverBusyName")]
        #[qproperty(QString, server_busy_label, cxx_name = "serverBusyLabel")]
        #[qproperty(bool, server_mods_busy, cxx_name = "serverModsBusy")]
        #[qproperty(bool, server_console, cxx_name = "serverConsole")]
        type Backend = super::BackendRust;

        #[qinvokable]
        fn refresh(self: Pin<&mut Self>);

        #[qinvokable]
        fn poll(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "selectInstance"]
        fn select_instance(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "createInstance"]
        fn create_instance(
            self: Pin<&mut Self>,
            name: &QString,
            version: &QString,
            loader: &QString,
            loader_version: &QString,
        );

        #[qinvokable]
        #[cxx_name = "removeInstance"]
        fn remove_instance(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "installSelected"]
        fn install_selected(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "playSelected"]
        fn play_selected(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "selectContentKind"]
        fn select_content_kind(self: Pin<&mut Self>, kind: &QString);

        #[qinvokable]
        #[cxx_name = "searchContent"]
        fn search_content(self: Pin<&mut Self>, query: &QString);

        #[qinvokable]
        #[cxx_name = "installContent"]
        fn install_content(self: Pin<&mut Self>, slugs_json: &QString);

        #[qinvokable]
        #[cxx_name = "refreshContent"]
        fn refresh_content(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "openContentDir"]
        fn open_content_dir(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "removeContent"]
        fn remove_content(self: Pin<&mut Self>, file: &QString);

        #[qinvokable]
        #[cxx_name = "addContentFileUrl"]
        fn add_content_file_url(self: Pin<&mut Self>, url: &QString);

        #[qinvokable]
        #[cxx_name = "applyMemory"]
        fn apply_memory(self: Pin<&mut Self>, mb: i32);

        #[qinvokable]
        #[cxx_name = "applyAssets"]
        fn apply_assets(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "applySnapshots"]
        fn apply_snapshots(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "applyJobs"]
        fn apply_jobs(self: Pin<&mut Self>, jobs: i32);

        #[qinvokable]
        #[cxx_name = "applyAccent"]
        fn apply_accent(self: Pin<&mut Self>, value: &QString);

        #[qinvokable]
        #[cxx_name = "applyLanguage"]
        fn apply_language(self: Pin<&mut Self>, pref: &QString);

        #[qinvokable]
        #[cxx_name = "applySplash"]
        fn apply_splash(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "applyWindowFrame"]
        fn apply_window_frame(self: Pin<&mut Self>, mode: &QString);

        #[qinvokable]
        #[cxx_name = "openDataDir"]
        fn open_data_dir(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "openInstanceDir"]
        fn open_instance_dir(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "setUser"]
        fn set_user(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "setRoot"]
        fn set_root(self: Pin<&mut Self>, path: &QString);

        #[qinvokable]
        #[cxx_name = "refreshNet"]
        fn refresh_net(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "selectZerotierNetwork"]
        fn select_zerotier_network(self: Pin<&mut Self>, id: &QString);

        #[qinvokable]
        #[cxx_name = "joinNetwork"]
        fn join_network(self: Pin<&mut Self>, id: &QString);

        #[qinvokable]
        #[cxx_name = "prepareNetwork"]
        fn prepare_network(self: Pin<&mut Self>, id: &QString, port: i32);

        #[qinvokable]
        #[cxx_name = "updatePort"]
        fn update_port(self: Pin<&mut Self>, port: i32);

        #[qinvokable]
        #[cxx_name = "resetNetwork"]
        fn reset_network(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "grantNetAccess"]
        fn grant_net_access(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "applyZerotierPort"]
        fn apply_zerotier_port(self: Pin<&mut Self>, port: i32);

        #[qinvokable]
        #[cxx_name = "applyZerotierAutoPrepare"]
        fn apply_zerotier_auto_prepare(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "addSavedServer"]
        fn add_saved_server(self: Pin<&mut Self>, name: &QString, address: &QString, port: i32);

        #[qinvokable]
        #[cxx_name = "removeSavedServer"]
        fn remove_saved_server(self: Pin<&mut Self>, index: i32);

        #[qinvokable]
        #[cxx_name = "confirmLanPort"]
        fn confirm_lan_port(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "dismissLanPort"]
        fn dismiss_lan_port(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "refreshServers"]
        fn refresh_servers(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "selectServer"]
        fn select_server(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "createServer"]
        fn create_server(
            self: Pin<&mut Self>,
            name: &QString,
            version: &QString,
            loader: &QString,
            loader_version: &QString,
            port: i32,
            memory: i32,
            accept_eula: bool,
            install: bool,
        );

        #[qinvokable]
        #[cxx_name = "importServer"]
        fn import_server(
            self: Pin<&mut Self>,
            name: &QString,
            path: &QString,
            version: &QString,
            loader: &QString,
            loader_version: &QString,
            port: &QString,
            memory: &QString,
        );

        #[qinvokable]
        #[cxx_name = "removeServer"]
        fn remove_server(self: Pin<&mut Self>, name: &QString, files: bool);

        #[qinvokable]
        #[cxx_name = "wipeServer"]
        fn wipe_server(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "installServer"]
        fn install_server(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "startServer"]
        fn start_server(self: Pin<&mut Self>, name: &QString, memory: i32, use_net: bool);

        #[qinvokable]
        #[cxx_name = "stopServer"]
        fn stop_server(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "sendServerCommand"]
        fn send_server_command(self: Pin<&mut Self>, name: &QString, command: &QString);

        #[qinvokable]
        #[cxx_name = "acceptServerEula"]
        fn accept_server_eula(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "prepareServerNet"]
        fn prepare_server_net(
            self: Pin<&mut Self>,
            name: &QString,
            network: &QString,
            port: &QString,
        );

        #[qinvokable]
        #[cxx_name = "removeServerNet"]
        fn remove_server_net(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "searchServerMods"]
        fn search_server_mods(self: Pin<&mut Self>, name: &QString, query: &QString);

        #[qinvokable]
        #[cxx_name = "installServerMods"]
        fn install_server_mods(self: Pin<&mut Self>, name: &QString, slugs_json: &QString);

        #[qinvokable]
        #[cxx_name = "refreshServerMods"]
        fn refresh_server_mods(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "addServerModFile"]
        fn add_server_mod_file(self: Pin<&mut Self>, name: &QString, path: &QString);

        #[qinvokable]
        #[cxx_name = "removeServerMod"]
        fn remove_server_mod(self: Pin<&mut Self>, name: &QString, file: &QString);

        #[qinvokable]
        #[cxx_name = "searchServerResourcePacks"]
        fn search_server_resource_packs(self: Pin<&mut Self>, name: &QString, query: &QString);

        #[qinvokable]
        #[cxx_name = "installServerResourcePacks"]
        fn install_server_resource_packs(
            self: Pin<&mut Self>,
            name: &QString,
            slugs_json: &QString,
        );

        #[qinvokable]
        #[cxx_name = "refreshServerResourcePacks"]
        fn refresh_server_resource_packs(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "addServerResourcePackFileUrl"]
        fn add_server_resource_pack_file_url(self: Pin<&mut Self>, name: &QString, url: &QString);

        #[qinvokable]
        #[cxx_name = "removeServerResourcePackFile"]
        fn remove_server_resource_pack_file(self: Pin<&mut Self>, name: &QString, file: &QString);

        #[qinvokable]
        #[cxx_name = "useServerResourcePack"]
        fn use_server_resource_pack(
            self: Pin<&mut Self>,
            name: &QString,
            file: &QString,
            url: &QString,
            require: bool,
        );

        #[qinvokable]
        #[cxx_name = "clearServerResourcePack"]
        fn clear_server_resource_pack(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "startServerResourcePackHost"]
        fn start_server_resource_pack_host(
            self: Pin<&mut Self>,
            name: &QString,
            file: &QString,
            require: bool,
        );

        #[qinvokable]
        #[cxx_name = "stopServerResourcePackHost"]
        fn stop_server_resource_pack_host(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "shutdownPackHost"]
        fn shutdown_pack_host(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "openServerResourcePackDir"]
        fn open_server_resource_pack_dir(self: Pin<&mut Self>, name: &QString);

        #[qinvokable]
        #[cxx_name = "openServerDir"]
        fn open_server_dir(self: Pin<&mut Self>, name: &QString, mods: bool);
    }
}

pub struct BackendRust {
    // QML-facing properties (storage lives here, cxx-qt exposes the setters).
    root_path: QString,
    config_path: QString,
    version: QString,
    scroll: i32,
    user_name: QString,
    status: QString,
    progress_label: QString,
    log_text: QString,
    versions_json: QString,
    instances_json: QString,
    content_kind: QString,
    content_kind_value: ContentKind,
    content_json: QString,
    content_results_json: QString,
    content_searching: bool,
    selected_instance: QString,
    selected_version: QString,
    selected_loader: QString,
    selected_instance_path: QString,
    memory_mb: i32,
    max_memory_mb: i32,
    progress: f64,
    busy: bool,
    playing: bool,
    snapshots: bool,
    with_assets: bool,
    jobs: i32,
    player_uuid: QString,
    accent: QString,
    language: QString,
    language_pref: QString,
    start_page: QString,
    screenshot_path: QString,
    screenshot_delay: i32,
    splash_enabled: bool,
    window_frame: QString,
    frameless: bool,
    /// Dev env overrides (`RUNA_PAGE`, `RUNA_SCREENSHOT`, `RUNA_NO_SPLASH`) own
    /// the splash; saving settings must not overwrite the stored preference.
    splash_locked: bool,
    net_json: QString,
    net_busy: bool,
    servers_json: QString,
    selected_server: QString,
    server_mods_json: QString,
    server_mod_results_json: QString,
    server_resourcepacks_json: QString,
    server_resourcepack_results_json: QString,
    server_resourcepacks_busy: bool,
    server_resource_pack_url: QString,
    server_resource_pack_sha1: QString,
    server_resource_pack_required: bool,
    server_pack_host_url: QString,
    server_pack_host_file: QString,
    server_pack_host_server: QString,
    server_pack_host_busy: bool,
    server_log_text: QString,
    server_busy: bool,
    server_busy_name: QString,
    server_busy_label: QString,
    server_mods_busy: bool,
    server_console: bool,

    root: PathBuf,
    rt: Runtime,
    tx: UnboundedSender<Event>,
    rx: UnboundedReceiver<Event>,
    rows: Vec<VersionInfo>,
    instances: Vec<Instance>,
    selected_build: Option<Instance>,
    log_path: Option<PathBuf>,
    log_offset: u64,
    autostart: Option<String>,
    config: Config,
    zerotier_status: NetStatus,
    helper_report: HelperReport,
    saved_servers: Vec<SavedServer>,
    servers_error: Option<String>,
    session_port: Option<u16>,
    pending_lan_port: Option<u16>,
    auto_session_approved: bool,
    server_rows: Vec<ServerSnapshot>,
    selected_server_name: Option<String>,
    server_log_path: Option<PathBuf>,
    server_log_offset: u64,
    server_sessions: HashMap<String, UnboundedSender<String>>,
    server_busy_labels: HashMap<String, String>,
    server_load_error: Option<String>,
    pack_host_generation: u64,
    pack_host_stop: Option<tokio::sync::oneshot::Sender<()>>,
}

fn instances_json(instances: &[Instance], root: &RootPaths) -> String {
    let rows: Vec<serde_json::Value> = instances
        .iter()
        .map(|build| {
            serde_json::json!({
                "name": build.name,
                "version": build.version,
                "loader": build.loader.as_str(),
                "loaderVersion": build.loader_version,
                "resolvedVersion": build.resolved_version(),
                "path": build.dir(root).display().to_string(),
                "mods": build.mods_dir(root).display().to_string(),
                "installed": version_installed(root, build),
                "accentSeed": accent_seed(&build.name),
                "created": build.created,
            })
        })
        .collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
}

/// Whether the version JSON a build needs is already on disk.
fn version_installed(root: &RootPaths, build: &Instance) -> bool {
    let ids = [build.resolved_version(), build.version.clone()];
    ids.iter().any(|id| {
        root.versions_dir()
            .join(id)
            .join(format!("{id}.json"))
            .is_file()
    })
}

fn server_mods_json(server: Option<&Server>) -> String {
    let mods = server
        .and_then(|server| server.mods_dir().ok())
        .and_then(|dir| mods::list_dir(&dir).ok())
        .unwrap_or_default();
    serde_json::to_string(&mods).unwrap_or_else(|_| "[]".to_string())
}

fn server_resourcepacks_json(server: Option<&Server>) -> String {
    let packs = server
        .and_then(|server| server.resourcepacks_dir().ok())
        .and_then(|dir| content::list(ContentKind::ResourcePack, &dir).ok())
        .unwrap_or_default();
    serde_json::to_string(&packs).unwrap_or_else(|_| "[]".to_string())
}

/// Convert a QML file-dialog URL (`file:///path` with percent escapes) or a
/// plain path into a local filesystem path.
fn local_path_from_url(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix("file://") else {
        return PathBuf::from(trimmed);
    };
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = &rest[index + 1..index + 3];
            if let Ok(value) = u8::from_str_radix(hex, 16) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    PathBuf::from(String::from_utf8_lossy(&out).into_owned())
}

fn build_servers_json(rows: &[ServerSnapshot], config: &Config, helper: &HelperReport) -> String {
    let state = helper.response.as_ref().and_then(|r| r.state.as_ref());
    let applied = state.is_some_and(|state| state.applied);
    let list: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let mut value = serde_json::to_value(row).unwrap_or_else(|_| serde_json::json!({}));
            if let Some(object) = value.as_object_mut() {
                object.insert("firewallApplied".into(), serde_json::json!(applied));
                object.insert(
                    "firewallPort".into(),
                    serde_json::json!(state.map(|state| state.port)),
                );
                object.insert(
                    "firewallNetwork".into(),
                    serde_json::json!(state.map(|state| state.network.clone())),
                );
                object.insert(
                    "firewallPortMatches".into(),
                    serde_json::json!(applied && state.is_some_and(|state| state.port == row.port)),
                );
                object.insert(
                    "networkSelected".into(),
                    serde_json::json!(config.zerotier_network.clone()),
                );
            }
            value
        })
        .collect();
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
}

fn parse_optional_u32(raw: &str) -> anyhow::Result<Option<u32>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let value = trimmed
        .parse::<u32>()
        .map_err(|_| anyhow::anyhow!("invalid number: {trimmed}"))?;
    Ok(Some(value))
}

/// Stable 0..7 index used by QML to pick a card artwork gradient.
fn accent_seed(name: &str) -> i32 {
    let mut hash: u32 = 2_166_136_261;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    (hash % 8) as i32
}

fn content_json(root: &RootPaths, build: Option<&Instance>, kind: ContentKind) -> String {
    let files = build
        .and_then(|build| content::list(kind, &build.dir(root).join(kind.folder())).ok())
        .unwrap_or_default();
    serde_json::to_string(&files).unwrap_or_else(|_| "[]".to_string())
}

fn content_search_status(kind: ContentKind) -> &'static str {
    match kind {
        ContentKind::Mod => tr("Loading mods from Modrinth…"),
        ContentKind::ResourcePack => tr("Loading resource packs from Modrinth…"),
        ContentKind::Shader => tr("Loading shader packs from Modrinth…"),
    }
}

fn content_found_status(kind: ContentKind, count: usize) -> String {
    match kind {
        ContentKind::Mod => tf("Mods found: {0}", &[&count]),
        ContentKind::ResourcePack => tf("Resource packs found: {0}", &[&count]),
        ContentKind::Shader => tf("Shader packs found: {0}", &[&count]),
    }
}

fn content_install_status(kind: ContentKind) -> &'static str {
    match kind {
        ContentKind::Mod => tr("Installing selected mods…"),
        ContentKind::ResourcePack => tr("Installing selected resource packs…"),
        ContentKind::Shader => tr("Installing selected shader packs…"),
    }
}

fn content_added_status(kind: ContentKind, file: &str) -> String {
    match kind {
        ContentKind::Mod => tf("Mod {0} added", &[&file]),
        ContentKind::ResourcePack => tf("Resource pack {0} added", &[&file]),
        ContentKind::Shader => tf("Shader pack {0} added", &[&file]),
    }
}

fn content_removed_status(kind: ContentKind, file: &str) -> String {
    match kind {
        ContentKind::Mod => tf("Mod {0} removed", &[&file]),
        ContentKind::ResourcePack => tf("Resource pack {0} removed", &[&file]),
        ContentKind::Shader => tf("Shader pack {0} removed", &[&file]),
    }
}

fn build_net_json(
    config: &Config,
    zero_tier: &NetStatus,
    helper: &HelperReport,
    servers: &[SavedServer],
    servers_error: &Option<String>,
    session_port: Option<u16>,
    pending_lan_port: Option<u16>,
) -> String {
    let selected = config.zerotier_network.as_deref();
    let selected_net = zero_tier.selected(selected);
    let effective_port = session_port.unwrap_or(config.zerotier_port);
    let connection = selected_net
        .and_then(|network| network.primary_address())
        .map(|address| net::connection_address(&address, effective_port));
    let state = helper.response.as_ref().and_then(|r| r.state.as_ref());
    let prepared = state.is_some_and(|state| {
        state.applied && selected.is_some_and(|id| state.network.eq_ignore_ascii_case(id))
    });
    let port_fresh = state.is_some_and(|state| state.port == effective_port);
    let central_url = selected.map(|id| format!("{}/network/{id}", net::CENTRAL_URL));
    let value = serde_json::json!({
        "zeroTier": zero_tier,
        "helper": helper,
        "selectedNetwork": selected,
        "port": effective_port,
        "defaultPort": config.zerotier_port,
        "autoPrepare": config.zerotier_auto_prepare,
        "servers": servers,
        "serversError": servers_error,
        "lanPort": session_port,
        "pendingLanPort": pending_lan_port,
        "connectionAddress": connection,
        "prepared": prepared,
        "stateApplied": state.map(|state| state.applied).unwrap_or(false),
        "stateNetwork": state.map(|state| state.network.clone()),
        "statePort": state.map(|state| state.port),
        "stateInterface": state.map(|state| state.interface.clone()),
        "portFresh": port_fresh,
        "centralUrl": central_url,
        "platform": std::env::consts::OS,
    });
    serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string())
}

/// Physical RAM reported by the OS, rounded up to whole GiB and capped at
/// 128 GiB (the launcher's upper limit). Falls back to 16 GiB off Linux.
fn system_memory_mb() -> i32 {
    const CAP_MB: i32 = 131_072;
    let total_mb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("MemTotal:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        })
        .map(|kb| (kb / 1024) as i32)
        .filter(|mb| *mb >= 1024)
        .unwrap_or(16_384);
    let gib = (total_mb + 1023) / 1024;
    (gib * 1024).clamp(1024, CAP_MB)
}

impl Default for BackendRust {
    fn default() -> Self {
        let config = Config::load();
        let root = std::env::var_os("RUNA_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| config.data_root());
        let initial_user = std::env::var("RUNA_USER").unwrap_or_else(|_| config.user.clone());
        let max_memory_mb = system_memory_mb();
        let memory_mb = (config.memory_mb.min(131_072) as i32).min(max_memory_mb);
        let with_assets = config.with_assets && std::env::var_os("RUNA_NO_ASSETS").is_none();
        let jobs = config.jobs.clamp(1, 64) as i32;
        let player_uuid = runa_core::auth::offline::offline_uuid(&initial_user);
        let accent = config.accent.clone().unwrap_or_default();
        let start_page = std::env::var("RUNA_PAGE").unwrap_or_default();
        let screenshot_path = std::env::var("RUNA_SCREENSHOT").unwrap_or_default();
        let screenshot_delay = std::env::var("RUNA_SCREENSHOT_AT")
            .ok()
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(1400)
            .clamp(0, 20_000);
        // Dev pages/screenshots skip the boot animation so they open on the
        // requested screen at once; `RUNA_PAGE=splash` forces it for captures.
        let splash_forced = start_page == "splash";
        let splash_dev = std::env::var_os("RUNA_PAGE").is_some()
            || std::env::var_os("RUNA_SCREENSHOT").is_some()
            || std::env::var_os("RUNA_NO_SPLASH").is_some();
        let splash_locked = splash_forced || splash_dev;
        let splash_enabled = splash_forced || (config.splash && !splash_dev);
        // Window frame: the saved preference, with `RUNA_FRAME=system|none`
        // as a dev override for screenshots of both layouts.
        let window_frame = config.window_frame;
        let mut frameless = window_frame.frameless();
        if let Ok(frame) = std::env::var("RUNA_FRAME") {
            match frame.trim().to_ascii_lowercase().as_str() {
                "gtk" | "system" | "native" => frameless = false,
                "qt" | "none" | "frameless" => frameless = true,
                _ => {}
            }
        }
        let root_paths = RootPaths::new(root.clone());
        let instances = Instance::list(&root_paths).unwrap_or_default();
        let selected = instances.first().cloned();
        let initial_kind = match start_page.as_str() {
            "resourcepacks" | "resourcepacks-installed" => ContentKind::ResourcePack,
            "shaders" | "shaders-installed" => ContentKind::Shader,
            _ => ContentKind::Mod,
        };
        let content_json = content_json(&root_paths, selected.as_ref(), initial_kind);
        let (sel_name, sel_version, sel_loader, sel_path) = match &selected {
            Some(build) => (
                build.name.clone(),
                build.version.clone(),
                build.loader.as_str().to_string(),
                build.dir(&root_paths).display().to_string(),
            ),
            None => (String::new(), String::new(), String::new(), String::new()),
        };
        let resolved_language = i18n::init(config.language);
        let instances_json = instances_json(&instances, &root_paths);
        let zerotier_status = NetStatus::default();
        let helper_report = HelperReport::default();
        let (saved_servers, servers_error) = match net::load_servers(&root_paths) {
            Ok(servers) => (servers, None),
            Err(error) => (Vec::new(), Some(format!("{error:#}"))),
        };
        let net_json = build_net_json(
            &config,
            &zerotier_status,
            &helper_report,
            &saved_servers,
            &servers_error,
            None,
            None,
        );
        let (mut server_list, server_load_error) = match Server::list(&root_paths) {
            Ok(list) => (list, None),
            Err(error) => (Vec::new(), Some(format!("{error:#}"))),
        };
        let mut stale_pack_servers = Vec::new();
        for server in &mut server_list {
            if let Ok(Some(_)) = server.reconcile_hosted_resource_pack() {
                stale_pack_servers.push(server.name.clone());
            }
        }
        let stale_pack_notice = (!stale_pack_servers.is_empty()).then(|| {
            tf(
                "Resource pack disabled on server {0}: its local host is not running",
                &[&stale_pack_servers.join(", ")],
            )
        });
        let server_rows: Vec<ServerSnapshot> = server_list
            .iter()
            .filter_map(|server| server.snapshot().ok())
            .collect();
        let servers_json = build_servers_json(&server_rows, &config, &helper_report);
        let selected_server_name = server_list.first().map(|server| server.name.clone());
        let selected_server_build = server_list.first().cloned();
        let server_mods = server_mods_json(selected_server_build.as_ref());
        let server_resourcepacks = server_resourcepacks_json(selected_server_build.as_ref());
        let server_pack_status = selected_server_build
            .as_ref()
            .and_then(|server| server.resource_pack_status().ok());
        let (server_pack_url, server_pack_sha1, server_pack_required) = match server_pack_status {
            Some(status) => (
                status.url.unwrap_or_default(),
                status.sha1.unwrap_or_default(),
                status.required,
            ),
            None => (String::new(), String::new(), false),
        };
        let server_log_path = selected_server_build
            .as_ref()
            .and_then(|server| server.log_path().ok());
        let config_path = paths::config_file().display().to_string();
        let status = if instances.is_empty() {
            tr("Create your first build")
        } else {
            tr("Select a build or launch it")
        };

        let (tx, rx) = unbounded_channel();
        if let Some(notice) = stale_pack_notice {
            let _ = tx.send(Event::ServerMessage(notice));
        }
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("create tokio runtime");

        Self {
            root_path: QString::from(root.to_string_lossy().as_ref()),
            config_path: QString::from(config_path.as_str()),
            version: QString::from(runa_core::VERSION),
            scroll: std::env::var("RUNA_SCROLL")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            user_name: QString::from(initial_user.as_str()),
            status: QString::from(status),
            progress_label: QString::from(""),
            log_text: QString::from(""),
            versions_json: QString::from("[]"),
            instances_json: QString::from(instances_json.as_str()),
            content_kind: QString::from(initial_kind.key()),
            content_kind_value: initial_kind,
            content_json: QString::from(content_json.as_str()),
            content_results_json: QString::from("[]"),
            content_searching: false,
            selected_instance: QString::from(sel_name.as_str()),
            selected_version: QString::from(sel_version.as_str()),
            selected_loader: QString::from(sel_loader.as_str()),
            selected_instance_path: QString::from(sel_path.as_str()),
            memory_mb,
            max_memory_mb,
            progress: 0.0,
            busy: false,
            playing: false,
            snapshots: config.snapshots,
            with_assets,
            jobs,
            player_uuid: QString::from(player_uuid.as_str()),
            accent: QString::from(accent.as_str()),
            language: QString::from(resolved_language.code()),
            language_pref: QString::from(config.language.as_str()),
            start_page: QString::from(start_page.as_str()),
            screenshot_path: QString::from(screenshot_path.as_str()),
            screenshot_delay,
            splash_enabled,
            window_frame: QString::from(window_frame.as_str()),
            frameless,
            splash_locked,
            net_json: QString::from(net_json.as_str()),
            net_busy: false,
            servers_json: QString::from(servers_json.as_str()),
            selected_server: QString::from(selected_server_name.as_deref().unwrap_or_default()),
            server_mods_json: QString::from(server_mods.as_str()),
            server_mod_results_json: QString::from("[]"),
            server_resourcepacks_json: QString::from(server_resourcepacks.as_str()),
            server_resourcepack_results_json: QString::from("[]"),
            server_resourcepacks_busy: false,
            server_resource_pack_url: QString::from(server_pack_url.as_str()),
            server_resource_pack_sha1: QString::from(server_pack_sha1.as_str()),
            server_resource_pack_required: server_pack_required,
            server_pack_host_url: QString::from(""),
            server_pack_host_file: QString::from(""),
            server_pack_host_server: QString::from(""),
            server_pack_host_busy: false,
            server_log_text: QString::from(""),
            server_busy: false,
            server_busy_name: QString::from(""),
            server_busy_label: QString::from(""),
            server_mods_busy: false,
            server_console: false,
            root,
            rt,
            tx,
            rx,
            rows: Vec::new(),
            instances,
            selected_build: selected,
            log_path: None,
            log_offset: 0,
            autostart: std::env::var("RUNA_AUTOSTART").ok(),
            config,
            zerotier_status,
            helper_report,
            saved_servers,
            servers_error,
            session_port: None,
            pending_lan_port: None,
            auto_session_approved: false,
            server_rows,
            selected_server_name,
            server_log_path,
            server_log_offset: 0,
            server_sessions: HashMap::new(),
            server_busy_labels: HashMap::new(),
            server_load_error,
            pack_host_generation: 0,
            pack_host_stop: None,
        }
    }
}

impl qobject::Backend {
    pub fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().reload_instances(None);

        let snapshots = *self.snapshots();
        let (rt, tx, root, jobs) = {
            let rust = self.as_mut().rust_mut();
            (
                rust.rt.handle().clone(),
                rust.tx.clone(),
                RootPaths::new(rust.root.clone()),
                rust.config.jobs.max(1),
            )
        };
        worker::list_versions(&rt, root, tx, snapshots, jobs);
        self.as_mut().refresh_net();
        self.as_mut().refresh_servers();

        let autostart = self.as_mut().rust_mut().autostart.take();
        if let Some(name) = autostart {
            let exists = {
                let rust = self.as_mut().rust_mut();
                rust.instances.iter().any(|build| build.name == name)
            };
            if exists {
                self.as_mut().select_instance(&QString::from(&name));
                self.as_mut().start(true);
            } else {
                self.as_mut()
                    .set_status(QString::from(tf("Build {0} not found", &[&name])));
            }
        }
    }

    pub fn select_instance(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if name.is_empty() {
            self.as_mut().apply_selected(None);
            self.as_mut()
                .set_status(QString::from(tr("No build selected")));
            return;
        }
        let build = {
            let rust = self.as_mut().rust_mut();
            rust.instances
                .iter()
                .find(|build| build.name == name)
                .cloned()
        };
        match build {
            Some(build) => {
                self.as_mut().apply_selected(Some(build));
                self.as_mut()
                    .set_status(QString::from(tr("Build is ready to install or launch")));
            }
            None => {
                self.as_mut()
                    .set_status(QString::from(tf("Build {0} not found", &[&name])));
            }
        }
    }

    pub fn create_instance(
        mut self: Pin<&mut Self>,
        name: &QString,
        version: &QString,
        loader: &QString,
        loader_version: &QString,
    ) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let name_s = name.to_string();
        let version_s = version.to_string();
        let loader_s = loader.to_string();
        let loader_version_s = loader_version.to_string().trim().to_string();

        let result = (|| -> anyhow::Result<Instance> {
            let parsed = Loader::parse(&loader_s)?;
            let mut build = Instance::create(&root, &name_s, &version_s, parsed)?;
            if !loader_version_s.is_empty() {
                if parsed != Loader::NeoForge {
                    anyhow::bail!("loader version only applies to neoforge builds");
                }
                build.loader_version = Some(loader_version_s);
                build.save(&root)?;
            }
            Ok(build)
        })();

        match result {
            Ok(build) => {
                self.as_mut().reload_instances(Some(&build.name));
                self.as_mut()
                    .set_status(QString::from(tf("Build {0} created", &[&build.name])));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
            }
        }
    }

    pub fn remove_instance(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        match Instance::remove(&root, &name) {
            Ok(()) => {
                self.as_mut().reload_instances(None);
                self.as_mut()
                    .set_status(QString::from(tf("Build {0} removed", &[&name])));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
            }
        }
    }

    pub fn install_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(false);
    }

    pub fn play_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(true);
    }

    pub fn select_content_kind(mut self: Pin<&mut Self>, kind: &QString) {
        let Some(parsed) = ContentKind::parse_key(&kind.to_string()) else {
            self.as_mut().set_status(QString::from(tf(
                "Unknown content kind: {0}",
                &[&kind.to_string()],
            )));
            return;
        };
        if self.as_ref().rust().content_kind_value == parsed {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.content_kind_value = parsed;
            rust.content_searching = false;
        }
        self.as_mut().set_content_kind(QString::from(parsed.key()));
        self.as_mut().set_content_searching(false);
        self.as_mut().set_content_results_json(QString::from("[]"));
        self.as_mut().reload_content();
    }

    pub fn search_content(mut self: Pin<&mut Self>, query: &QString) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select a build first")));
            return;
        }
        if *self.busy() {
            return;
        }
        let kind = self.as_ref().rust().content_kind_value;
        let query = query.to_string();
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        self.as_mut().set_content_searching(true);
        worker::search_content(&rt, root, tx, build, kind, query);
        self.as_mut()
            .set_status(QString::from(content_search_status(kind)));
    }

    pub fn install_content(mut self: Pin<&mut Self>, slugs_json: &QString) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select a build first")));
            return;
        }
        if *self.busy() {
            return;
        }
        let kind = self.as_ref().rust().content_kind_value;
        let slugs: Vec<String> = match serde_json::from_str(&slugs_json.to_string()) {
            Ok(slugs) => slugs,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Mod list error: {0}", &[&error])));
                return;
            }
        };
        if slugs.is_empty() {
            let message = match kind {
                ContentKind::Mod => tr("No mod selected"),
                ContentKind::ResourcePack => tr("No resource pack selected"),
                ContentKind::Shader => tr("No shader pack selected"),
            };
            self.as_mut().set_status(QString::from(message));
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::install_content(&rt, root, tx, build, kind, slugs);
        self.as_mut().set_busy(true);
        self.as_mut().set_progress(0.0);
        self.as_mut()
            .set_status(QString::from(content_install_status(kind)));
    }

    pub fn refresh_content(mut self: Pin<&mut Self>) {
        self.as_mut().reload_content();
        self.as_mut().set_content_results_json(QString::from("[]"));
        self.as_mut().set_content_searching(false);
    }

    pub fn open_content_dir(mut self: Pin<&mut Self>) {
        let build_name = self.selected_instance().to_string();
        if build_name.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select a build first")));
            return;
        }
        let kind = self.as_ref().rust().content_kind_value;
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let build = match Instance::load(&root, &build_name) {
            Ok(build) => build,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
                return;
            }
        };
        let dir = build.dir(&root).join(kind.folder());
        self.as_mut().open_dir(dir);
    }

    pub fn add_content_file_url(mut self: Pin<&mut Self>, url: &QString) {
        let build_name = self.selected_instance().to_string();
        if build_name.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select a build first")));
            return;
        }
        let kind = self.as_ref().rust().content_kind_value;
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let source = local_path_from_url(&url.to_string());
        let result = (|| -> anyhow::Result<String> {
            let build = Instance::load(&root, &build_name)?;
            let dir = build.dir(&root).join(kind.folder());
            content::install_file(kind, build.loader, &dir, &source)
        })();
        match result {
            Ok(file) => {
                self.as_mut().reload_content();
                self.as_mut()
                    .set_status(QString::from(content_added_status(kind, &file)));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot add file: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn remove_content(mut self: Pin<&mut Self>, file: &QString) {
        let file = file.to_string();
        let build_name = self.selected_instance().to_string();
        if build_name.is_empty() {
            return;
        }
        let kind = self.as_ref().rust().content_kind_value;
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let result = (|| -> anyhow::Result<()> {
            let build = Instance::load(&root, &build_name)?;
            content::remove(&build.dir(&root).join(kind.folder()), &file)
        })();
        match result {
            Ok(()) => {
                self.as_mut().reload_content();
                self.as_mut()
                    .set_status(QString::from(content_removed_status(kind, &file)));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
            }
        }
    }

    pub fn apply_memory(mut self: Pin<&mut Self>, mb: i32) {
        let max = *self.max_memory_mb();
        let mb = mb.clamp(512, max.max(512));
        self.as_mut().set_memory_mb(mb);
        self.as_mut().persist();
    }

    pub fn apply_assets(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_with_assets(on);
        self.as_mut().persist();
    }

    pub fn apply_snapshots(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_snapshots(on);
        self.as_mut().persist();
        self.as_mut().refresh();
    }

    pub fn apply_jobs(mut self: Pin<&mut Self>, jobs: i32) {
        self.as_mut().set_jobs(jobs.clamp(1, 64));
        self.as_mut().persist();
    }

    pub fn apply_accent(mut self: Pin<&mut Self>, value: &QString) {
        let raw = value.to_string();
        let mut config = self.as_ref().rust().config.clone();
        if let Err(error) = config.set("accent", raw.trim()) {
            self.as_mut()
                .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
            return;
        }
        let stored = config.accent.clone().unwrap_or_default();
        self.as_mut().rust_mut().config = config;
        self.as_mut().set_accent(QString::from(stored.as_str()));
        self.as_mut().persist();
    }

    pub fn apply_language(mut self: Pin<&mut Self>, pref: &QString) {
        let raw = pref.to_string();
        let Some(language) = Language::parse(&raw) else {
            self.as_mut().set_status(QString::from(tf(
                "invalid value for --language: {0}",
                &[&raw],
            )));
            return;
        };
        let resolved = i18n::init(language);
        {
            let mut rust = self.as_mut().rust_mut();
            rust.config.language = language;
        }
        self.as_mut().set_language(QString::from(resolved.code()));
        self.as_mut()
            .set_language_pref(QString::from(language.as_str()));
        self.as_mut().persist();
        crate::boot::set_language(resolved.code());
        // Re-run diagnostics so stored NetStatus/helper messages use the new language.
        self.as_mut().refresh_net();
    }

    pub fn apply_splash(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_splash_enabled(on);
        self.as_mut().persist();
    }

    pub fn apply_window_frame(mut self: Pin<&mut Self>, mode: &QString) {
        let raw = mode.to_string();
        let Some(frame) = WindowFrame::parse(&raw) else {
            self.as_mut()
                .set_status(QString::from(tf("invalid window frame: {0}", &[&raw])));
            return;
        };
        self.as_mut()
            .set_window_frame(QString::from(frame.as_str()));
        self.as_mut().set_frameless(frame.frameless());
        self.as_mut().persist();
    }

    pub fn open_data_dir(mut self: Pin<&mut Self>) {
        let dir = self.as_ref().rust().root.clone();
        self.as_mut().open_dir(dir);
    }

    pub fn open_instance_dir(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if name.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select a build first")));
            return;
        }
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let dir = root.instance_dir(&name);
        self.as_mut().open_dir(dir);
    }

    pub fn set_user(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Player name cannot be empty")));
            return;
        }
        self.as_mut().set_user_name(QString::from(trimmed));
        let uuid = runa_core::auth::offline::offline_uuid(trimmed);
        self.as_mut().set_player_uuid(QString::from(uuid.as_str()));
        self.as_mut().persist();
    }

    pub fn set_root(mut self: Pin<&mut Self>, path: &QString) {
        let raw = path.to_string();
        let trimmed = raw.trim();
        let path = if trimmed.is_empty() {
            paths::data_root()
        } else {
            PathBuf::from(trimmed)
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.root = path.clone();
            rust.instances.clear();
            rust.selected_build = None;
            rust.log_path = None;
            rust.log_offset = 0;
            rust.server_rows.clear();
            rust.selected_server_name = None;
            rust.server_log_path = None;
            rust.server_log_offset = 0;
            rust.server_sessions.clear();
            rust.server_busy_labels.clear();
            rust.server_load_error = None;
        }
        self.as_mut()
            .set_root_path(QString::from(path.to_string_lossy().as_ref()));
        self.as_mut().set_log_text(QString::from(""));
        self.as_mut().set_servers_json(QString::from("[]"));
        self.as_mut().set_selected_server(QString::from(""));
        self.as_mut().set_server_mods_json(QString::from("[]"));
        self.as_mut()
            .set_server_mod_results_json(QString::from("[]"));
        self.as_mut().set_server_log_text(QString::from(""));
        self.as_mut().set_server_busy(false);
        self.as_mut().set_server_busy_name(QString::from(""));
        self.as_mut().set_server_busy_label(QString::from(""));
        self.as_mut().set_server_console(false);
        self.as_mut().persist();
        self.as_mut().reload_instances(None);
        self.as_mut().reload_servers(None);
        self.as_mut()
            .set_status(QString::from(tr("Data directory changed")));
    }

    pub fn refresh_net(self: Pin<&mut Self>) {
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_status(&rt, tx);
    }

    pub fn select_zerotier_network(mut self: Pin<&mut Self>, id: &QString) {
        let raw = id.to_string();
        let normalized = if raw.trim().is_empty() {
            Ok(None)
        } else {
            net::normalize_network_id(&raw).map(Some)
        };
        match normalized {
            Ok(network) => {
                let mut config = self.as_ref().rust().config.clone();
                config.zerotier_network = network;
                {
                    let mut rust = self.as_mut().rust_mut();
                    rust.config = config.clone();
                }
                self.as_mut().persist();
                self.as_mut().publish_net();
                self.as_mut()
                    .set_status(QString::from(if config.zerotier_network.is_some() {
                        tr("ZeroTier network selected")
                    } else {
                        tr("ZeroTier network cleared")
                    }));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Invalid network ID: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn join_network(mut self: Pin<&mut Self>, id: &QString) {
        if *self.net_busy() {
            return;
        }
        let network = match net::normalize_network_id(&id.to_string()) {
            Ok(network) => network,
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Invalid network ID: {0}",
                    &[&format!("{error:#}")],
                )));
                return;
            }
        };
        let mut config = self.as_ref().rust().config.clone();
        config.zerotier_network = Some(network.clone());
        {
            let mut rust = self.as_mut().rust_mut();
            rust.config = config;
        }
        self.as_mut().persist();
        self.as_mut().publish_net();
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::Join(network.clone()));
        self.as_mut().set_net_busy(true);
        self.as_mut()
            .set_status(QString::from(tf("Joining network {0}…", &[&network])));
    }

    pub fn prepare_network(mut self: Pin<&mut Self>, id: &QString, port: i32) {
        if *self.net_busy() {
            return;
        }
        let network = match net::normalize_network_id(&id.to_string()) {
            Ok(network) => network,
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Invalid network ID: {0}",
                    &[&format!("{error:#}")],
                )));
                return;
            }
        };
        let port = match u16::try_from(port)
            .ok()
            .and_then(|p| net::validate_port(p).ok())
        {
            Some(port) => port,
            None => {
                self.as_mut()
                    .set_status(QString::from(tr("Port must be in range 1..65535")));
                return;
            }
        };
        let mut config = self.as_ref().rust().config.clone();
        config.zerotier_network = Some(network.clone());
        {
            let mut rust = self.as_mut().rust_mut();
            rust.config = config;
        }
        self.as_mut().persist();
        self.as_mut().publish_net();
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::Prepare { network, port });
        self.as_mut().set_net_busy(true);
        self.as_mut()
            .set_status(QString::from(tr("Preparing network and nftables rules…")));
    }

    pub fn update_port(mut self: Pin<&mut Self>, port: i32) {
        if *self.net_busy() {
            return;
        }
        let port = match u16::try_from(port)
            .ok()
            .and_then(|p| net::validate_port(p).ok())
        {
            Some(port) => port,
            None => {
                self.as_mut()
                    .set_status(QString::from(tr("Port must be in range 1..65535")));
                return;
            }
        };
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::UpdatePort(port));
        self.as_mut().set_net_busy(true);
        self.as_mut().set_status(QString::from(tf(
            "Updating Runa rule to port {0}…",
            &[&port],
        )));
    }

    pub fn reset_network(mut self: Pin<&mut Self>) {
        if *self.net_busy() {
            return;
        }
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::Reset);
        self.as_mut().set_net_busy(true);
        self.as_mut()
            .set_status(QString::from(tr("Resetting Runa settings…")));
    }

    pub fn grant_net_access(mut self: Pin<&mut Self>) {
        if *self.net_busy() {
            return;
        }
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::GrantAccess);
        self.as_mut().set_net_busy(true);
        self.as_mut().set_status(QString::from(tr(
            "Requesting administrator rights (polkit)…",
        )));
    }

    pub fn apply_zerotier_port(mut self: Pin<&mut Self>, port: i32) {
        let port = match u16::try_from(port)
            .ok()
            .and_then(|p| net::validate_port(p).ok())
        {
            Some(port) => port,
            None => {
                self.as_mut()
                    .set_status(QString::from(tr("Port must be in range 1..65535")));
                return;
            }
        };
        let mut config = self.as_ref().rust().config.clone();
        config.zerotier_port = port;
        {
            let mut rust = self.as_mut().rust_mut();
            rust.config = config;
        }
        self.as_mut().persist();
        self.as_mut().publish_net();
    }

    pub fn apply_zerotier_auto_prepare(mut self: Pin<&mut Self>, on: bool) {
        let mut config = self.as_ref().rust().config.clone();
        config.zerotier_auto_prepare = on;
        {
            let mut rust = self.as_mut().rust_mut();
            rust.config = config;
        }
        self.as_mut().persist();
        self.as_mut().publish_net();
    }

    pub fn add_saved_server(
        mut self: Pin<&mut Self>,
        name: &QString,
        address: &QString,
        port: i32,
    ) {
        let port = match u16::try_from(port).ok() {
            Some(port) => port,
            None => {
                self.as_mut()
                    .set_status(QString::from(tr("Port must be in range 1..65535")));
                return;
            }
        };
        let server = match net::validate_saved_server(&name.to_string(), &address.to_string(), port)
        {
            Ok(server) => server,
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Server not saved: {0}",
                    &[&format!("{error:#}")],
                )));
                return;
            }
        };
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let mut servers = self.as_ref().rust().saved_servers.clone();
        servers.push(server.clone());
        match net::save_servers(&root, &servers) {
            Ok(()) => {
                {
                    let mut rust = self.as_mut().rust_mut();
                    rust.saved_servers = servers;
                    rust.servers_error = None;
                }
                self.as_mut().publish_net();
                self.as_mut()
                    .set_status(QString::from(tf("Server {0} saved", &[&server.name])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Server save error: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn remove_saved_server(mut self: Pin<&mut Self>, index: i32) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let mut servers = self.as_ref().rust().saved_servers.clone();
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        if index >= servers.len() {
            return;
        }
        let removed = servers.remove(index);
        match net::save_servers(&root, &servers) {
            Ok(()) => {
                {
                    let mut rust = self.as_mut().rust_mut();
                    rust.saved_servers = servers;
                    rust.servers_error = None;
                }
                self.as_mut().publish_net();
                self.as_mut()
                    .set_status(QString::from(tf("Server {0} removed", &[&removed.name])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Server save error: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn confirm_lan_port(mut self: Pin<&mut Self>) {
        let Some(port) = self.as_ref().rust().pending_lan_port else {
            return;
        };
        if *self.net_busy() {
            return;
        }
        let auto_prepare = self.as_ref().rust().config.zerotier_auto_prepare;
        {
            let mut rust = self.as_mut().rust_mut();
            rust.pending_lan_port = None;
            rust.session_port = Some(port);
            if auto_prepare {
                rust.auto_session_approved = true;
            }
        }
        self.as_mut().publish_net();
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::UpdatePort(port));
        self.as_mut().set_net_busy(true);
        self.as_mut().set_status(QString::from(tf(
            "Updating Runa rule to port {0}…",
            &[&port],
        )));
    }

    pub fn dismiss_lan_port(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.pending_lan_port = None;
        }
        self.as_mut().publish_net();
    }

    pub fn refresh_servers(mut self: Pin<&mut Self>) {
        let keep = self.as_ref().rust().selected_server_name.clone();
        self.as_mut().reload_servers(keep.as_deref());
    }

    pub fn select_server(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let exists = self
            .as_ref()
            .rust()
            .server_rows
            .iter()
            .any(|server| server.name == name);
        if !exists {
            self.as_mut()
                .set_status(QString::from(tf("Server {0} was not found", &[&name])));
            return;
        }
        self.as_mut().apply_server_selection(Some(name));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_server(
        mut self: Pin<&mut Self>,
        name: &QString,
        version: &QString,
        loader: &QString,
        loader_version: &QString,
        port: i32,
        memory: i32,
        accept_eula: bool,
        install: bool,
    ) {
        let name = name.to_string().trim().to_string();
        let version = version.to_string();
        let loader_name = loader.to_string();
        let loader_version_raw = loader_version.to_string();
        let loader_version_trimmed = loader_version_raw.trim();
        if let Err(error) = (|| -> anyhow::Result<()> {
            if name.is_empty() {
                anyhow::bail!("{}", tr("Enter a server name"));
            }
            let port = u16::try_from(port)
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| anyhow::anyhow!("{}", tr("Port must be in range 1..65535")))?;
            let memory = u32::try_from(memory)
                .ok()
                .filter(|memory| *memory > 0)
                .ok_or_else(|| {
                    anyhow::anyhow!("{}", tr("Server memory must be greater than 0 MiB"))
                })?;
            let loader = Loader::parse(&loader_name)?;
            let options = ServerOptions {
                version: version.trim().to_string(),
                loader,
                loader_version: (!loader_version_trimmed.is_empty())
                    .then(|| loader_version_trimmed.to_string()),
                port,
                memory_mb: memory,
                accept_eula,
            };
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            Server::create(&root, &name, &options)?;
            Ok(())
        })() {
            self.as_mut().set_status(QString::from(tf(
                "Cannot create server: {0}",
                &[&format!("{error:#}")],
            )));
            return;
        }
        self.as_mut().reload_servers(Some(&name));
        self.as_mut()
            .set_status(QString::from(tf("Server {0} created", &[&name])));
        if install {
            let (rt, tx, root, jobs) = self.as_ref().worker_handle();
            worker::install_server(&rt, root, tx, name, jobs);
        }
    }

    pub fn import_server(
        mut self: Pin<&mut Self>,
        name: &QString,
        path: &QString,
        version: &QString,
        loader: &QString,
        loader_version: &QString,
        port: &QString,
        memory: &QString,
    ) {
        let name = name.to_string().trim().to_string();
        let result = (|| -> anyhow::Result<Server> {
            let raw_path = path.to_string();
            let raw_path = raw_path.trim();
            if raw_path.is_empty() {
                anyhow::bail!("{}", tr("Enter the server folder path"));
            }
            let raw_version = version.to_string();
            let raw_version = raw_version.trim();
            let raw_loader = loader.to_string();
            let raw_loader = raw_loader.trim();
            let raw_loader_version = loader_version.to_string();
            let raw_loader_version = raw_loader_version.trim();
            let port_raw = port.to_string();
            let port = parse_optional_u32(&port_raw)?
                .map(|value| {
                    u16::try_from(value)
                        .ok()
                        .filter(|value| *value > 0)
                        .ok_or_else(|| anyhow::anyhow!("{}", tr("Port must be in range 1..65535")))
                })
                .transpose()?;
            let memory = parse_optional_u32(&memory.to_string())?;
            let loader = if raw_loader.is_empty() {
                None
            } else {
                Some(Loader::parse(raw_loader)?)
            };
            let overrides = ImportOptions {
                version: (!raw_version.is_empty()).then(|| raw_version.to_string()),
                loader,
                loader_version: (!raw_loader_version.is_empty())
                    .then(|| raw_loader_version.to_string()),
                port,
                memory_mb: memory,
            };
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            Server::import(&root, &name, std::path::Path::new(raw_path), &overrides)
        })();
        match result {
            Ok(server) => {
                self.as_mut().reload_servers(Some(&server.name));
                self.as_mut()
                    .set_status(QString::from(tf("Server {0} imported", &[&server.name])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot import server: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn remove_server(mut self: Pin<&mut Self>, name: &QString, files: bool) {
        let name = name.to_string();
        let running = self
            .as_ref()
            .rust()
            .server_rows
            .iter()
            .find(|server| server.name == name)
            .is_some_and(|server| server.running);
        if running {
            self.as_mut().set_status(QString::from(tf(
                "Stop server {0} before removing it",
                &[&name],
            )));
            return;
        }
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        match Server::remove(&root, &name, files) {
            Ok(_) => {
                {
                    let mut rust = self.as_mut().rust_mut();
                    rust.server_sessions.remove(&name);
                }
                self.as_mut().reload_servers(None);
                self.as_mut().set_status(QString::from(if files {
                    tf("Server {0} and its files removed", &[&name])
                } else {
                    tf("Server {0} removed from Runa", &[&name])
                }));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot remove server: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn wipe_server(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let running = self
            .as_ref()
            .rust()
            .server_rows
            .iter()
            .find(|server| server.name == name)
            .is_some_and(|server| server.running);
        if running {
            self.as_mut().set_status(QString::from(tf(
                "Stop server {0} before wiping its worlds",
                &[&name],
            )));
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::wipe_server(&rt, root, tx, name);
    }

    pub fn install_server(self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let (rt, tx, root, jobs) = self.as_ref().worker_handle();
        worker::install_server(&rt, root, tx, name, jobs);
    }

    pub fn start_server(mut self: Pin<&mut Self>, name: &QString, memory: i32, use_net: bool) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        if memory <= 0 {
            self.as_mut().set_status(QString::from(tr(
                "Server memory must be greater than 0 MiB",
            )));
            return;
        }
        let (rt, tx, root, jobs) = self.as_ref().worker_handle();
        worker::start_server(&rt, root, tx, name, Some(memory as u32), use_net, jobs);
    }

    pub fn stop_server(self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::stop_server(&rt, root, tx, name);
    }

    pub fn send_server_command(mut self: Pin<&mut Self>, name: &QString, command: &QString) {
        let name = name.to_string();
        let line = command.to_string().trim().to_string();
        if line.is_empty() {
            return;
        }
        let sent = self
            .as_ref()
            .rust()
            .server_sessions
            .get(&name)
            .map(|sender| sender.send(line.clone()).is_ok());
        match sent {
            Some(true) => {}
            _ => {
                self.as_mut().set_status(QString::from(tr(
                    "Console input is available only for servers started from Runa",
                )));
            }
        }
    }

    pub fn accept_server_eula(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        match Server::load(&root, &name).and_then(|server| server.accept_eula()) {
            Ok(()) => {
                self.as_mut().reload_servers(Some(&name));
                self.as_mut().set_status(QString::from(tf(
                    "Minecraft EULA accepted for {0}",
                    &[&name],
                )));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot accept EULA: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn prepare_server_net(
        mut self: Pin<&mut Self>,
        name: &QString,
        network: &QString,
        port: &QString,
    ) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let raw_network = network.to_string();
        let raw_network = raw_network.trim();
        let network = if raw_network.is_empty() {
            None
        } else {
            match net::normalize_network_id(raw_network) {
                Ok(network) => Some(network),
                Err(error) => {
                    self.as_mut().set_status(QString::from(tf(
                        "Invalid network ID: {0}",
                        &[&format!("{error:#}")],
                    )));
                    return;
                }
            }
        };
        let port = match parse_optional_u32(&port.to_string()) {
            Ok(None) => None,
            Ok(Some(value)) => match u16::try_from(value).ok().filter(|port| *port > 0) {
                Some(port) => Some(port),
                None => {
                    self.as_mut()
                        .set_status(QString::from(tr("Port must be in range 1..65535")));
                    return;
                }
            },
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Invalid port: {0}",
                    &[&format!("{error:#}")],
                )));
                return;
            }
        };
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::server_net(
            &rt,
            root,
            tx,
            name,
            ServerNetRequest::Prepare { network, port },
        );
    }

    pub fn remove_server_net(self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::server_net(&rt, root, tx, name, ServerNetRequest::Remove);
    }

    pub fn search_server_mods(self: Pin<&mut Self>, name: &QString, query: &QString) {
        let name = name.to_string();
        if name.is_empty() {
            return;
        }
        let query = query.to_string();
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::search_server_mods(&rt, root, tx, name, query);
    }

    pub fn install_server_mods(mut self: Pin<&mut Self>, name: &QString, slugs_json: &QString) {
        let name = name.to_string();
        if name.is_empty() || self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let slugs: Vec<String> = match serde_json::from_str(&slugs_json.to_string()) {
            Ok(slugs) => slugs,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Mod list error: {0}", &[&error])));
                return;
            }
        };
        if slugs.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("No mod selected")));
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::install_server_mods(&rt, root, tx, name, slugs);
    }

    pub fn refresh_server_mods(mut self: Pin<&mut Self>) {
        self.as_mut().reload_server_mods();
        self.as_mut()
            .set_server_mod_results_json(QString::from("[]"));
    }

    pub fn add_server_mod_file(mut self: Pin<&mut Self>, name: &QString, path: &QString) {
        let name = name.to_string();
        let source = path.to_string();
        let result = (|| -> anyhow::Result<String> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let server = Server::load(&root, &name)?;
            let dir = server.mods_dir()?;
            mods::install_file_into(server.loader, &dir, std::path::Path::new(source.trim()))
        })();
        match result {
            Ok(file) => {
                self.as_mut().reload_server_mods();
                self.as_mut()
                    .set_status(QString::from(tf("Mod {0} added", &[&file])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot add mod: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn remove_server_mod(mut self: Pin<&mut Self>, name: &QString, file: &QString) {
        let name = name.to_string();
        let file = file.to_string();
        let result = (|| -> anyhow::Result<()> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let server = Server::load(&root, &name)?;
            mods::remove_in(&server.mods_dir()?, &file)
        })();
        match result {
            Ok(()) => {
                self.as_mut().reload_server_mods();
                self.as_mut()
                    .set_status(QString::from(tf("Mod {0} removed", &[&file])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot remove mod: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn search_server_resource_packs(self: Pin<&mut Self>, name: &QString, query: &QString) {
        let name = name.to_string();
        if name.is_empty() {
            return;
        }
        let query = query.to_string();
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::search_server_resource_packs(&rt, root, tx, name, query);
    }

    pub fn install_server_resource_packs(
        mut self: Pin<&mut Self>,
        name: &QString,
        slugs_json: &QString,
    ) {
        let name = name.to_string();
        if name.is_empty() || self.as_ref().rust().server_busy_labels.contains_key(&name) {
            return;
        }
        let slugs: Vec<String> = match serde_json::from_str(&slugs_json.to_string()) {
            Ok(slugs) => slugs,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Mod list error: {0}", &[&error])));
                return;
            }
        };
        if slugs.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("No resource pack selected")));
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::install_server_resource_packs(&rt, root, tx, name, slugs);
    }

    pub fn refresh_server_resource_packs(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if name.is_empty()
            || self.as_ref().rust().selected_server_name.as_deref() != Some(name.as_str())
        {
            return;
        }
        self.as_mut().reload_server_resourcepacks();
        self.as_mut()
            .set_server_resourcepack_results_json(QString::from("[]"));
    }

    pub fn add_server_resource_pack_file_url(
        mut self: Pin<&mut Self>,
        name: &QString,
        url: &QString,
    ) {
        let name = name.to_string();
        let source = local_path_from_url(&url.to_string());
        let result = (|| -> anyhow::Result<String> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let server = Server::load(&root, &name)?;
            let dir = server.resourcepacks_dir()?;
            content::install_file(ContentKind::ResourcePack, server.loader, &dir, &source)
        })();
        match result {
            Ok(file) => {
                self.as_mut().reload_server_resourcepacks();
                self.as_mut()
                    .set_status(QString::from(tf("Resource pack {0} added", &[&file])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot add resource pack: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn remove_server_resource_pack_file(
        mut self: Pin<&mut Self>,
        name: &QString,
        file: &QString,
    ) {
        let name = name.to_string();
        let file = file.to_string();
        let result = (|| -> anyhow::Result<()> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let server = Server::load(&root, &name)?;
            let dir = server.resourcepacks_dir()?;
            content::remove(&dir, &file)
        })();
        match result {
            Ok(()) => {
                self.as_mut().reload_server_resourcepacks();
                self.as_mut()
                    .set_status(QString::from(tf("Resource pack {0} removed", &[&file])));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot remove resource pack: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn use_server_resource_pack(
        mut self: Pin<&mut Self>,
        name: &QString,
        file: &QString,
        url: &QString,
        require: bool,
    ) {
        if self.as_ref().rust().server_pack_host_server.to_string() == name.to_string() {
            if let Some(stop) = self.as_mut().rust_mut().pack_host_stop.take() {
                let _ = stop.send(());
            }
        }
        let name = name.to_string();
        let file = file.to_string();
        let url = url.to_string();
        let result = (|| -> anyhow::Result<()> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let mut server = Server::load(&root, &name)?;
            server.set_resource_pack(&file, &url, require)?;
            self.as_mut().publish_server_pack_status(Some(&server));
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.as_mut().set_status(QString::from(tf(
                    "Resource pack {0} is offered to players",
                    &[&file],
                )));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot offer resource pack: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn clear_server_resource_pack(mut self: Pin<&mut Self>, name: &QString) {
        if self.as_ref().rust().server_pack_host_server.to_string() == name.to_string() {
            if let Some(stop) = self.as_mut().rust_mut().pack_host_stop.take() {
                let _ = stop.send(());
            }
        }
        let name = name.to_string();
        let result = (|| -> anyhow::Result<()> {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let mut server = Server::load(&root, &name)?;
            server.clear_resource_pack()?;
            self.as_mut().publish_server_pack_status(Some(&server));
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.as_mut().set_status(QString::from(tr(
                    "Resource pack disabled — players use their own packs",
                )));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot disable resource pack: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn start_server_resource_pack_host(
        mut self: Pin<&mut Self>,
        name: &QString,
        file: &QString,
        require: bool,
    ) {
        let name = name.to_string();
        let file = file.to_string();
        let (rt, tx) = self.as_ref().net_handle();
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        let generation = {
            let mut rust = self.as_mut().rust_mut();
            if let Some(previous) = rust.pack_host_stop.take() {
                let _ = previous.send(());
            }
            rust.pack_host_generation = rust.pack_host_generation.wrapping_add(1);
            rust.pack_host_stop = Some(stop_tx);
            rust.pack_host_generation
        };
        self.as_mut().set_server_pack_host_busy(true);
        self.as_mut()
            .set_server_pack_host_server(QString::from(&name));
        self.as_mut()
            .set_server_pack_host_file(QString::from(&file));
        self.as_mut().set_server_pack_host_url(QString::from(""));
        let firewall_applied = self
            .as_ref()
            .rust()
            .helper_report
            .response
            .as_ref()
            .and_then(|response| response.state.as_ref())
            .is_some_and(|state| state.applied);
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        worker::start_server_pack_host(
            &rt,
            root,
            tx,
            generation,
            name,
            file,
            require,
            firewall_applied,
            stop_rx,
        );
    }

    pub fn stop_server_resource_pack_host(mut self: Pin<&mut Self>) {
        let name = self.as_ref().rust().server_pack_host_server.to_string();
        let url = self.as_ref().rust().server_pack_host_url.to_string();
        if let Some(stop) = self.as_mut().rust_mut().pack_host_stop.take() {
            let _ = stop.send(());
        }
        if !name.is_empty() {
            self.as_mut().clear_hosted_pack_for(&name, &url);
            self.as_mut().refresh_pack_status_if_selected(&name);
        }
    }

    /// Called when the window closes: stop the pack host and remove the now
    /// dead URL from `server.properties` synchronously.
    pub fn shutdown_pack_host(mut self: Pin<&mut Self>) {
        let name = self.as_ref().rust().server_pack_host_server.to_string();
        let url = self.as_ref().rust().server_pack_host_url.to_string();
        if let Some(stop) = self.as_mut().rust_mut().pack_host_stop.take() {
            let _ = stop.send(());
        }
        if !name.is_empty() {
            self.as_mut().clear_hosted_pack_for(&name, &url);
        }
    }

    pub fn open_server_resource_pack_dir(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        match Server::load(&root, &name).and_then(|server| server.resourcepacks_dir()) {
            Ok(dir) => self.as_mut().open_dir(dir),
            Err(error) => {
                self.as_mut().set_status(QString::from(tf(
                    "Cannot open folder: {0}",
                    &[&format!("{error:#}")],
                )));
            }
        }
    }

    pub fn open_server_dir(mut self: Pin<&mut Self>, name: &QString, mods: bool) {
        let name = name.to_string();
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        match Server::load(&root, &name) {
            Ok(server) => {
                let dir = if mods {
                    server.mods_dir()
                } else {
                    server.folder().map(|path| path.to_path_buf())
                };
                match dir {
                    Ok(dir) => self.as_mut().open_dir(dir),
                    Err(error) => {
                        self.as_mut().set_status(QString::from(tf(
                            "Cannot open folder: {0}",
                            &[&format!("{error:#}")],
                        )));
                    }
                }
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(tf("Error: {0}", &[&format!("{error:#}")])));
            }
        }
    }

    pub fn poll(mut self: Pin<&mut Self>) {
        let mut events = Vec::new();
        {
            let mut rust = self.as_mut().rust_mut();
            while let Ok(event) = rust.rx.try_recv() {
                events.push(event);
            }
        }

        for event in events {
            match event {
                Event::Versions(rows) => {
                    let json = serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string());
                    self.as_mut().rust_mut().rows = rows;
                    self.as_mut().set_versions_json(QString::from(&json));
                }
                Event::Status(text) => self.as_mut().set_status(QString::from(text)),
                Event::Progress { done, total, label } => {
                    let ratio = if total == 0 {
                        0.0
                    } else {
                        done as f64 / total as f64
                    };
                    self.as_mut().set_progress(ratio);
                    self.as_mut()
                        .set_progress_label(QString::from(format!("{done}/{total} · {label}")));
                }
                Event::Busy(busy) => {
                    self.as_mut().set_busy(busy);
                    if !busy {
                        self.as_mut().set_progress(0.0);
                    }
                }
                Event::Finished { build } => {
                    self.as_mut().reload_instances(Some(&build));
                }
                Event::Launched { log } => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.log_path = Some(log);
                        rust.log_offset = 0;
                        rust.session_port = None;
                        rust.pending_lan_port = None;
                        rust.auto_session_approved = false;
                    }
                    self.as_mut().set_log_text(QString::from(""));
                    self.as_mut().set_playing(true);
                    self.as_mut().publish_net();
                }
                Event::Exited(code) => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.session_port = None;
                        rust.pending_lan_port = None;
                        rust.auto_session_approved = false;
                    }
                    self.as_mut().set_playing(false);
                    self.as_mut().set_busy(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut()
                        .set_status(QString::from(tf("Game exited (code {0})", &[&code])));
                    self.as_mut().publish_net();
                    self.as_mut().refresh_net();
                }
                Event::Error(error) => {
                    self.as_mut().set_playing(false);
                    self.as_mut().set_busy(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut().set_status(QString::from(error));
                }
                Event::ContentResults { kind, hits } => {
                    if self.as_ref().rust().content_kind_value == kind {
                        let count = hits.len();
                        let json =
                            serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string());
                        self.as_mut().set_content_results_json(QString::from(&json));
                        self.as_mut()
                            .set_status(QString::from(content_found_status(kind, count)));
                    }
                }
                Event::ContentSearching { kind, busy } => {
                    if self.as_ref().rust().content_kind_value == kind {
                        self.as_mut().set_content_searching(busy);
                    }
                }
                Event::ContentChanged { kind } => {
                    if self.as_ref().rust().content_kind_value == kind {
                        self.as_mut().reload_content();
                    }
                }
                Event::NetStatus(payload) => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.zerotier_status = payload.zero_tier;
                        rust.helper_report = payload.helper;
                    }
                    self.as_mut().publish_net();
                    self.as_mut().update_servers_json();
                }
                Event::NetAction { text } => {
                    self.as_mut().set_net_busy(false);
                    self.as_mut().set_status(QString::from(text));
                    self.as_mut().refresh_net();
                    let keep = self.as_ref().rust().selected_server_name.clone();
                    self.as_mut().reload_servers(keep.as_deref());
                }
                Event::NetRefresh => {
                    let disk = Config::load();
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.config.zerotier_network = disk.zerotier_network;
                        rust.config.zerotier_port = disk.zerotier_port;
                        rust.config.zerotier_auto_prepare = disk.zerotier_auto_prepare;
                    }
                    self.as_mut().publish_net();
                    self.as_mut().update_servers_json();
                    self.as_mut().refresh_net();
                }
                Event::ServersChanged => {
                    let keep = self.as_ref().rust().selected_server_name.clone();
                    self.as_mut().reload_servers(keep.as_deref());
                }
                Event::ServerBusy { name, busy, label } => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        if busy {
                            rust.server_busy_labels.insert(name, label);
                        } else {
                            rust.server_busy_labels.remove(&name);
                        }
                    }
                    self.as_mut().update_server_busy_state();
                }
                Event::ServerMessage(text) => {
                    self.as_mut().set_status(QString::from(text));
                }
                Event::ServerStarted { name, pid, input } => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.server_sessions.insert(name.clone(), input);
                        if rust.selected_server_name.as_deref() == Some(name.as_str()) {
                            rust.server_log_offset = 0;
                        }
                    }
                    if self.as_ref().rust().selected_server_name.as_deref() == Some(name.as_str()) {
                        self.as_mut().set_server_log_text(QString::from(""));
                    }
                    self.as_mut().sync_server_console();
                    self.as_mut().set_status(QString::from(tf(
                        "Server {0} started (pid {1})",
                        &[&name, &pid],
                    )));
                }
                Event::ServerExited { name, code } => {
                    let selected = {
                        let mut rust = self.as_mut().rust_mut();
                        rust.server_sessions.remove(&name);
                        rust.selected_server_name.as_deref() == Some(name.as_str())
                    };
                    let _ = selected;
                    self.as_mut().sync_server_console();
                    self.as_mut().set_status(QString::from(tf(
                        "Server {0} stopped (code {1})",
                        &[&name, &code],
                    )));
                }
                Event::ServerModsBusy(busy) => {
                    self.as_mut().set_server_mods_busy(busy);
                }
                Event::ServerModResults(hits) => {
                    let count = hits.len();
                    let json = serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string());
                    self.as_mut()
                        .set_server_mod_results_json(QString::from(&json));
                    self.as_mut()
                        .set_status(QString::from(tf("Mods found: {0}", &[&count])));
                }
                Event::ServerModsChanged => {
                    self.as_mut().reload_server_mods();
                }
                Event::ServerResourcePacksBusy(busy) => {
                    self.as_mut().set_server_resourcepacks_busy(busy);
                }
                Event::ServerResourcePackResults(hits) => {
                    let count = hits.len();
                    let json = serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string());
                    self.as_mut()
                        .set_server_resourcepack_results_json(QString::from(&json));
                    self.as_mut().set_status(QString::from(tf(
                        "Server resource packs found: {0}",
                        &[&count],
                    )));
                }
                Event::ServerResourcePacksChanged => {
                    self.as_mut().reload_server_resourcepacks();
                }
                Event::ServerPackHostBusy { generation, busy } => {
                    if self.as_ref().rust().pack_host_generation == generation {
                        self.as_mut().set_server_pack_host_busy(busy);
                    }
                }
                Event::ServerPackHostStarted {
                    generation,
                    server,
                    file,
                    url,
                } => {
                    if self.as_ref().rust().pack_host_generation == generation {
                        self.as_mut().set_server_pack_host_busy(false);
                        self.as_mut()
                            .set_server_pack_host_server(QString::from(&server));
                        self.as_mut()
                            .set_server_pack_host_file(QString::from(&file));
                        self.as_mut().set_server_pack_host_url(QString::from(&url));
                    }
                    self.as_mut().refresh_pack_status_if_selected(&server);
                    self.as_mut().set_status(QString::from(tf(
                        "Resource pack {0} is hosted at {1}",
                        &[&file, &url],
                    )));
                }
                Event::ServerPackHostStopped { generation, server } => {
                    if self.as_ref().rust().pack_host_generation == generation {
                        self.as_mut().set_server_pack_host_busy(false);
                        self.as_mut().set_server_pack_host_server(QString::from(""));
                        self.as_mut().set_server_pack_host_file(QString::from(""));
                        self.as_mut().set_server_pack_host_url(QString::from(""));
                        self.as_mut().rust_mut().pack_host_stop = None;
                    }
                    self.as_mut().refresh_pack_status_if_selected(&server);
                }
                Event::ServerPackHostInvalidate { server } => {
                    if self.as_ref().rust().server_pack_host_server.to_string() == server {
                        let url = self.as_ref().rust().server_pack_host_url.to_string();
                        if let Some(stop) = self.as_mut().rust_mut().pack_host_stop.take() {
                            let _ = stop.send(());
                        }
                        self.as_mut().clear_hosted_pack_for(&server, &url);
                        self.as_mut().refresh_pack_status_if_selected(&server);
                    }
                }
            }
        }

        self.as_mut().tail_log();
        self.as_mut().tail_server_log();
    }
}

impl qobject::Backend {
    fn net_handle(self: Pin<&Self>) -> (tokio::runtime::Handle, UnboundedSender<Event>) {
        let rust = self.rust();
        (rust.rt.handle().clone(), rust.tx.clone())
    }

    fn publish_net(mut self: Pin<&mut Self>) {
        let json = {
            let this = self.as_ref();
            let rust = this.rust();
            build_net_json(
                &rust.config,
                &rust.zerotier_status,
                &rust.helper_report,
                &rust.saved_servers,
                &rust.servers_error,
                rust.session_port,
                rust.pending_lan_port,
            )
        };
        self.as_mut().set_net_json(QString::from(&json));
    }

    fn on_lan_port_detected(mut self: Pin<&mut Self>, port: u16) {
        let (prepared, busy, auto_prepare, approved) = {
            let this = self.as_ref();
            let rust = this.rust();
            if rust.session_port == Some(port) {
                return;
            }
            let selected = rust.config.zerotier_network.as_deref();
            let state = rust
                .helper_report
                .response
                .as_ref()
                .and_then(|response| response.state.as_ref());
            let prepared = state.is_some_and(|state| {
                state.applied && selected.is_some_and(|id| state.network.eq_ignore_ascii_case(id))
            });
            (
                prepared,
                rust.net_busy,
                rust.config.zerotier_auto_prepare,
                rust.auto_session_approved,
            )
        };
        let auto_run = prepared && auto_prepare && approved && !busy;
        {
            let mut rust = self.as_mut().rust_mut();
            rust.session_port = Some(port);
            if !prepared {
                rust.pending_lan_port = None;
            } else if busy {
                rust.pending_lan_port = Some(port);
            } else if auto_run {
                rust.pending_lan_port = None;
            } else {
                rust.pending_lan_port = Some(port);
            }
        }
        self.as_mut().publish_net();
        if !prepared {
            self.as_mut().set_status(QString::from(tf(
                "Open to LAN detected on port {0}; Runa network is not prepared",
                &[&port],
            )));
            return;
        }
        if busy {
            return;
        }
        if auto_run {
            let (rt, tx) = self.as_ref().net_handle();
            worker::net_action(&rt, tx, NetRequest::UpdatePort(port));
            self.as_mut().set_net_busy(true);
            self.as_mut().set_status(QString::from(tf(
                "Auto-updating Runa rule to port {0}…",
                &[&port],
            )));
        } else {
            self.as_mut().set_status(QString::from(tf(
                "Open to LAN detected on port {0}. Confirm updating the Runa rule.",
                &[&port],
            )));
        }
    }

    /// Install (and optionally launch) the selected build on the runtime.
    fn start(mut self: Pin<&mut Self>, launch: bool) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from(tr("Select or create a build first")));
            return;
        }
        if *self.busy() {
            return;
        }

        let settings = LaunchSettings {
            memory_mb: (*self.memory_mb()).max(0) as u32,
            // Window size is managed by Minecraft itself (options.txt).
            resolution: None,
            extra_jvm_args: Vec::new(),
        };
        let user = self.user_name().to_string();
        let with_assets = *self.with_assets();
        let (rt, tx, root, jobs) = self.as_ref().worker_handle();
        worker::run(
            &rt,
            root,
            tx,
            RunRequest {
                build,
                user,
                launch,
                with_assets,
                jobs,
                settings,
            },
        );
        self.as_mut().set_busy(true);
        self.as_mut().set_progress(0.0);
        self.as_mut().set_progress_label(QString::from(""));
    }

    fn worker_handle(
        self: Pin<&Self>,
    ) -> (
        tokio::runtime::Handle,
        UnboundedSender<Event>,
        RootPaths,
        usize,
    ) {
        let rust = self.rust();
        (
            rust.rt.handle().clone(),
            rust.tx.clone(),
            RootPaths::new(rust.root.clone()),
            rust.config.jobs.max(1),
        )
    }

    /// Open a folder in the system file manager.
    fn open_dir(mut self: Pin<&mut Self>, dir: PathBuf) {
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.as_mut().set_status(QString::from(tf(
                "Cannot create {0}: {1}",
                &[&dir.display(), &error],
            )));
            return;
        }
        let spawned = if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(&dir).spawn()
        } else if cfg!(windows) {
            std::process::Command::new("explorer").arg(&dir).spawn()
        } else {
            std::process::Command::new("xdg-open").arg(&dir).spawn()
        };
        match spawned {
            Ok(_) => self
                .as_mut()
                .set_status(QString::from(tf("Opened folder {0}", &[&dir.display()]))),
            Err(error) => self.as_mut().set_status(QString::from(tf(
                "Cannot open {0}: {1}",
                &[&dir.display(), &error],
            ))),
        }
    }

    /// Reload builds from disk and keep (or change) the selection.
    fn reload_instances(mut self: Pin<&mut Self>, want: Option<&str>) {
        let (json, chosen) = {
            let mut rust = self.as_mut().rust_mut();
            let root = RootPaths::new(rust.root.clone());
            let list = Instance::list(&root).unwrap_or_default();
            let json = instances_json(&list, &root);
            let target = want
                .map(str::to_string)
                .or_else(|| rust.selected_build.as_ref().map(|build| build.name.clone()));
            let chosen = target
                .and_then(|name| list.iter().find(|build| build.name == name).cloned())
                .or_else(|| list.first().cloned());
            rust.instances = list;
            (json, chosen)
        };
        self.as_mut().set_instances_json(QString::from(&json));
        self.as_mut().apply_selected(chosen);
    }

    fn apply_selected(mut self: Pin<&mut Self>, build: Option<Instance>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let kind = self.as_ref().rust().content_kind_value;
        let (name, version, loader, path, files) = match &build {
            Some(build) => (
                build.name.clone(),
                build.version.clone(),
                build.loader.as_str().to_string(),
                build.dir(&root).display().to_string(),
                content_json(&root, Some(build), kind),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "[]".to_string(),
            ),
        };
        self.as_mut().rust_mut().selected_build = build;
        self.as_mut().set_selected_instance(QString::from(&name));
        self.as_mut().set_selected_version(QString::from(&version));
        self.as_mut().set_selected_loader(QString::from(&loader));
        self.as_mut()
            .set_selected_instance_path(QString::from(&path));
        self.as_mut().set_content_json(QString::from(&files));
        self.as_mut().set_content_results_json(QString::from("[]"));
        self.as_mut().set_content_searching(false);
    }

    fn reload_content(mut self: Pin<&mut Self>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let (build, kind) = {
            let this = self.as_ref();
            let rust = this.rust();
            (rust.selected_build.clone(), rust.content_kind_value)
        };
        let json = content_json(&root, build.as_ref(), kind);
        self.as_mut().set_content_json(QString::from(&json));
    }

    /// Reload dedicated servers from disk and update the selected server.
    fn reload_servers(mut self: Pin<&mut Self>, want: Option<&str>) {
        let (want, list_result) = {
            let this = self.as_ref();
            let rust = this.rust();
            let root = RootPaths::new(rust.root.clone());
            (
                want.map(str::to_string)
                    .or_else(|| rust.selected_server_name.clone()),
                Server::list(&root),
            )
        };
        let (rows, error) = match list_result {
            Ok(list) => (
                list.iter()
                    .filter_map(|server| server.snapshot().ok())
                    .collect(),
                None,
            ),
            Err(error) => (Vec::new(), Some(format!("{error:#}"))),
        };
        if let Some(message) = &error {
            self.as_mut()
                .set_status(QString::from(tf("Cannot read servers: {0}", &[message])));
        }
        let json = {
            let mut rust = self.as_mut().rust_mut();
            rust.server_rows = rows;
            rust.server_load_error = error;
            build_servers_json(&rust.server_rows, &rust.config, &rust.helper_report)
        };
        self.as_mut().set_servers_json(QString::from(&json));
        let has_want = want.as_deref().is_some_and(|name| {
            self.as_ref()
                .rust()
                .server_rows
                .iter()
                .any(|row| row.name == name)
        });
        let chosen = if has_want {
            want
        } else {
            self.as_ref()
                .rust()
                .server_rows
                .first()
                .map(|row| row.name.clone())
        };
        self.as_mut().apply_server_selection(chosen);
    }

    fn apply_server_selection(mut self: Pin<&mut Self>, name: Option<String>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let valid = name.as_deref().is_some_and(|name| {
            self.as_ref()
                .rust()
                .server_rows
                .iter()
                .any(|row| row.name == name)
        });
        let chosen = valid.then_some(name).flatten();
        let server = chosen
            .as_deref()
            .and_then(|name| Server::load(&root, name).ok());
        let mods_json = server_mods_json(server.as_ref());
        let resourcepacks_json = server_resourcepacks_json(server.as_ref());
        let log_path = server.as_ref().and_then(|server| server.log_path().ok());
        let changed = {
            let this = self.as_ref();
            let rust = this.rust();
            rust.selected_server_name != chosen
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.selected_server_name = chosen.clone();
            if changed {
                rust.server_log_path = log_path;
                rust.server_log_offset = 0;
            } else if rust.server_log_path.is_none() {
                rust.server_log_path = log_path;
            }
        }
        let name_string = chosen.unwrap_or_default();
        self.as_mut()
            .set_selected_server(QString::from(&name_string));
        self.as_mut()
            .set_server_mods_json(QString::from(&mods_json));
        self.as_mut()
            .set_server_mod_results_json(QString::from("[]"));
        self.as_mut()
            .set_server_resourcepacks_json(QString::from(&resourcepacks_json));
        self.as_mut()
            .set_server_resourcepack_results_json(QString::from("[]"));
        self.as_mut().publish_server_pack_status(server.as_ref());
        if changed {
            self.as_mut().set_server_log_text(QString::from(""));
        }
        self.as_mut().sync_server_console();
    }

    fn clear_hosted_pack_for(self: Pin<&mut Self>, name: &str, url: &str) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        if let Ok(mut server) = Server::load(&root, name) {
            let current = server.resource_pack_status().ok().and_then(|s| s.url);
            let should_clear = if url.is_empty() {
                server.hosted_resource_pack().is_some()
            } else {
                current.as_deref() == Some(url)
            };
            if should_clear {
                let _ = server.clear_resource_pack();
            }
        }
    }

    fn publish_server_pack_status(mut self: Pin<&mut Self>, server: Option<&Server>) {
        let status = server.and_then(|server| server.resource_pack_status().ok());
        let (url, sha1, required) = match status {
            Some(status) => (
                status.url.unwrap_or_default(),
                status.sha1.unwrap_or_default(),
                status.required,
            ),
            None => (String::new(), String::new(), false),
        };
        self.as_mut()
            .set_server_resource_pack_url(QString::from(url.as_str()));
        self.as_mut()
            .set_server_resource_pack_sha1(QString::from(sha1.as_str()));
        self.as_mut().set_server_resource_pack_required(required);
    }

    fn refresh_pack_status_if_selected(mut self: Pin<&mut Self>, server: &str) {
        let selected = self.as_ref().rust().selected_server_name.clone();
        if selected.as_deref() == Some(server) {
            let root = RootPaths::new(self.as_ref().rust().root.clone());
            let server = Server::load(&root, server).ok();
            self.as_mut().publish_server_pack_status(server.as_ref());
        }
    }

    fn reload_server_resourcepacks(mut self: Pin<&mut Self>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let server = self
            .as_ref()
            .rust()
            .selected_server_name
            .clone()
            .and_then(|name| Server::load(&root, &name).ok());
        let json = server_resourcepacks_json(server.as_ref());
        self.as_mut()
            .set_server_resourcepacks_json(QString::from(&json));
    }

    fn reload_server_mods(mut self: Pin<&mut Self>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let server = self
            .as_ref()
            .rust()
            .selected_server_name
            .clone()
            .and_then(|name| Server::load(&root, &name).ok());
        let json = server_mods_json(server.as_ref());
        self.as_mut().set_server_mods_json(QString::from(&json));
    }

    fn update_servers_json(mut self: Pin<&mut Self>) {
        let json = {
            let this = self.as_ref();
            let rust = this.rust();
            build_servers_json(&rust.server_rows, &rust.config, &rust.helper_report)
        };
        self.as_mut().set_servers_json(QString::from(&json));
    }

    fn sync_server_console(mut self: Pin<&mut Self>) {
        let ready = {
            let this = self.as_ref();
            let rust = this.rust();
            rust.selected_server_name
                .as_ref()
                .is_some_and(|name| rust.server_sessions.contains_key(name))
        };
        self.as_mut().set_server_console(ready);
    }

    fn update_server_busy_state(mut self: Pin<&mut Self>) {
        let (any, name, label) = {
            let this = self.as_ref();
            let rust = this.rust();
            let selected = rust
                .selected_server_name
                .as_ref()
                .and_then(|name| {
                    rust.server_busy_labels
                        .get(name)
                        .map(|label| (name.clone(), label.to_string()))
                })
                .or_else(|| {
                    rust.server_busy_labels
                        .iter()
                        .next()
                        .map(|(name, label)| (name.clone(), label.to_string()))
                });
            let any = !rust.server_busy_labels.is_empty();
            match selected {
                Some((name, label)) => (any, name, label),
                None => (any, String::new(), String::new()),
            }
        };
        self.as_mut().set_server_busy(any);
        self.as_mut().set_server_busy_name(QString::from(&name));
        self.as_mut().set_server_busy_label(QString::from(&label));
    }

    /// Append whatever the selected dedicated server wrote since the last poll.
    fn tail_server_log(mut self: Pin<&mut Self>) {
        let (path, offset) = {
            let this = self.as_ref();
            let rust = this.rust();
            match rust.server_log_path.clone() {
                Some(path) => (path, rust.server_log_offset),
                None => return,
            }
        };
        let mut file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(_) => return,
        };
        let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        let mut reset = false;
        let mut offset = offset;
        if len < offset {
            offset = 0;
            reset = true;
        }
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return;
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() || bytes.is_empty() {
            if reset {
                let mut rust = self.as_mut().rust_mut();
                rust.server_log_offset = 0;
                self.as_mut().set_server_log_text(QString::from(""));
            }
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.server_log_offset = offset + bytes.len() as u64;
        }
        let chunk = String::from_utf8_lossy(&bytes);
        let existing = if reset {
            String::new()
        } else {
            self.server_log_text().to_string()
        };
        let combined = format!("{existing}{chunk}");
        // Keep the viewer responsive on long-running servers.
        let trimmed: String = if combined.chars().count() > 120_000 {
            let skip = combined.chars().count() - 120_000;
            combined.chars().skip(skip).collect()
        } else {
            combined
        };
        self.as_mut().set_server_log_text(QString::from(trimmed));
    }

    /// Append whatever the game wrote since the last poll.
    fn tail_log(mut self: Pin<&mut Self>) {
        let (path, offset) = {
            let rust = self.as_mut().rust_mut();
            match rust.log_path.clone() {
                Some(path) => (path, rust.log_offset),
                None => return,
            }
        };
        let mut file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(_) => return,
        };
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return;
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() || bytes.is_empty() {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.log_offset = offset + bytes.len() as u64;
        }
        let chunk = String::from_utf8_lossy(&bytes);
        let detected = chunk.lines().filter_map(net::parse_lan_port).next_back();
        let existing = self.log_text().to_string();
        self.as_mut()
            .set_log_text(QString::from(format!("{existing}{chunk}")));
        if let Some(port) = detected {
            self.as_mut().on_lan_port_detected(port);
        }
    }

    /// Persist the current settings to the shared config file.
    fn persist(mut self: Pin<&mut Self>) {
        let mut config = self.as_ref().rust().config.clone();
        config.root = {
            let root = self.as_ref().rust().root.clone();
            if root == paths::data_root() {
                None
            } else {
                Some(root.display().to_string())
            }
        };
        config.user = self.user_name().to_string();
        config.memory_mb = (*self.memory_mb()).max(0) as u32;
        config.with_assets = *self.with_assets();
        config.snapshots = *self.snapshots();
        config.jobs = (*self.jobs()).clamp(1, 64) as usize;
        if !self.as_ref().rust().splash_locked {
            config.splash = *self.splash_enabled();
        }
        config.window_frame =
            WindowFrame::parse(&self.window_frame().to_string()).unwrap_or(WindowFrame::Auto);

        if let Err(error) = config.save() {
            eprintln!("runa-gui: cannot save settings: {error}");
        }
        self.as_mut().rust_mut().config = config;
    }
}
