//! QObject facade exposed to QML: builds, shared config, mods and launch glue.

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use runa_core::config::Config;
use runa_core::instance::{Instance, Loader};
use runa_core::launcher::{LaunchSettings, VersionInfo};
use runa_core::mods;
use runa_core::net::{self, HelperReport, NetStatus, SavedServer};
use runa_core::paths::{self, RootPaths};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::worker::{self, Event, NetRequest, RunRequest};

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
        #[qproperty(QString, user_name, cxx_name = "userName")]
        #[qproperty(QString, status)]
        #[qproperty(QString, progress_label, cxx_name = "progressLabel")]
        #[qproperty(QString, log_text, cxx_name = "logText")]
        #[qproperty(QString, versions_json, cxx_name = "versionsJson")]
        #[qproperty(QString, instances_json, cxx_name = "instancesJson")]
        #[qproperty(QString, mods_json, cxx_name = "modsJson")]
        #[qproperty(QString, mod_results_json, cxx_name = "modResultsJson")]
        #[qproperty(QString, selected_instance, cxx_name = "selectedInstance")]
        #[qproperty(QString, selected_version, cxx_name = "selectedVersion")]
        #[qproperty(QString, selected_loader, cxx_name = "selectedLoader")]
        #[qproperty(QString, selected_instance_path, cxx_name = "selectedInstancePath")]
        #[qproperty(i32, memory_mb, cxx_name = "memoryMb")]
        #[qproperty(i32, res_width, cxx_name = "resWidth")]
        #[qproperty(i32, res_height, cxx_name = "resHeight")]
        #[qproperty(f64, progress)]
        #[qproperty(bool, busy)]
        #[qproperty(bool, playing)]
        #[qproperty(bool, snapshots)]
        #[qproperty(bool, with_assets, cxx_name = "withAssets")]
        #[qproperty(QString, net_json, cxx_name = "netJson")]
        #[qproperty(bool, net_busy, cxx_name = "netBusy")]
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
        #[cxx_name = "searchMods"]
        fn search_mods(self: Pin<&mut Self>, query: &QString);

        #[qinvokable]
        #[cxx_name = "installMods"]
        fn install_mods(self: Pin<&mut Self>, slugs_json: &QString);

        #[qinvokable]
        #[cxx_name = "refreshMods"]
        fn refresh_mods(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "openModsDir"]
        fn open_mods_dir(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "removeMod"]
        fn remove_mod(self: Pin<&mut Self>, file: &QString);

        #[qinvokable]
        #[cxx_name = "applyMemory"]
        fn apply_memory(self: Pin<&mut Self>, mb: i32);

        #[qinvokable]
        #[cxx_name = "applyResolution"]
        fn apply_resolution(self: Pin<&mut Self>, width: i32, height: i32);

        #[qinvokable]
        #[cxx_name = "applyAssets"]
        fn apply_assets(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "applySnapshots"]
        fn apply_snapshots(self: Pin<&mut Self>, on: bool);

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
    }
}

pub struct BackendRust {
    // QML-facing properties (storage lives here, cxx-qt exposes the setters).
    root_path: QString,
    config_path: QString,
    user_name: QString,
    status: QString,
    progress_label: QString,
    log_text: QString,
    versions_json: QString,
    instances_json: QString,
    mods_json: QString,
    mod_results_json: QString,
    selected_instance: QString,
    selected_version: QString,
    selected_loader: QString,
    selected_instance_path: QString,
    memory_mb: i32,
    res_width: i32,
    res_height: i32,
    progress: f64,
    busy: bool,
    playing: bool,
    snapshots: bool,
    with_assets: bool,
    net_json: QString,
    net_busy: bool,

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
            })
        })
        .collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
}

fn mods_json(root: &RootPaths, build: Option<&Instance>) -> String {
    let mods = build
        .and_then(|build| mods::list(root, build).ok())
        .unwrap_or_default();
    serde_json::to_string(&mods).unwrap_or_else(|_| "[]".to_string())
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

impl Default for BackendRust {
    fn default() -> Self {
        let config = Config::load();
        let root = std::env::var_os("RUNA_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| config.data_root());
        let initial_user = std::env::var("RUNA_USER").unwrap_or_else(|_| config.user.clone());
        let memory_mb = config.memory_mb.min(65536) as i32;
        let res_width = config.width.clamp(320, 16384) as i32;
        let res_height = config.height.clamp(240, 16384) as i32;
        let with_assets = config.with_assets && std::env::var_os("RUNA_NO_ASSETS").is_none();
        let root_paths = RootPaths::new(root.clone());
        let instances = Instance::list(&root_paths).unwrap_or_default();
        let selected = instances.first().cloned();
        let mods = mods_json(&root_paths, selected.as_ref());
        let (sel_name, sel_version, sel_loader, sel_path) = match &selected {
            Some(build) => (
                build.name.clone(),
                build.version.clone(),
                build.loader.as_str().to_string(),
                build.dir(&root_paths).display().to_string(),
            ),
            None => (String::new(), String::new(), String::new(), String::new()),
        };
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
        let config_path = paths::config_file().display().to_string();
        let status = if instances.is_empty() {
            "Создайте первую сборку"
        } else {
            "Выберите сборку или запустите её"
        };

        let (tx, rx) = unbounded_channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("create tokio runtime");

        Self {
            root_path: QString::from(root.to_string_lossy().as_ref()),
            config_path: QString::from(config_path.as_str()),
            user_name: QString::from(initial_user.as_str()),
            status: QString::from(status),
            progress_label: QString::from(""),
            log_text: QString::from(""),
            versions_json: QString::from("[]"),
            instances_json: QString::from(instances_json.as_str()),
            mods_json: QString::from(mods.as_str()),
            mod_results_json: QString::from("[]"),
            selected_instance: QString::from(sel_name.as_str()),
            selected_version: QString::from(sel_version.as_str()),
            selected_loader: QString::from(sel_loader.as_str()),
            selected_instance_path: QString::from(sel_path.as_str()),
            memory_mb,
            res_width,
            res_height,
            progress: 0.0,
            busy: false,
            playing: false,
            snapshots: config.snapshots,
            with_assets,
            net_json: QString::from(net_json.as_str()),
            net_busy: false,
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
                    .set_status(QString::from(format!("Сборка {name} не найдена")));
            }
        }
    }

    pub fn select_instance(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if name.is_empty() {
            self.as_mut().apply_selected(None);
            self.as_mut().set_status(QString::from("Сборка не выбрана"));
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
                    .set_status(QString::from("Сборка готова к установке/запуску"));
            }
            None => {
                self.as_mut()
                    .set_status(QString::from(format!("Сборка {name} не найдена")));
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
                    .set_status(QString::from(format!("Создана сборка {}", build.name)));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка: {error:#}")));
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
                    .set_status(QString::from(format!("Сборка {name} удалена")));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка: {error:#}")));
            }
        }
    }

    pub fn install_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(false);
    }

    pub fn play_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(true);
    }

    pub fn search_mods(mut self: Pin<&mut Self>, query: &QString) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from("Сначала выберите сборку"));
            return;
        }
        if *self.busy() {
            return;
        }
        let query = query.to_string();
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::search_mods(&rt, root, tx, build, query);
        self.as_mut()
            .set_status(QString::from("Загружаю моды с Modrinth…"));
    }

    pub fn install_mods(mut self: Pin<&mut Self>, slugs_json: &QString) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from("Сначала выберите сборку"));
            return;
        }
        if *self.busy() {
            return;
        }
        let slugs: Vec<String> = match serde_json::from_str(&slugs_json.to_string()) {
            Ok(slugs) => slugs,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка списка модов: {error}")));
                return;
            }
        };
        if slugs.is_empty() {
            self.as_mut()
                .set_status(QString::from("Не выбрано ни одного мода"));
            return;
        }
        let (rt, tx, root, _jobs) = self.as_ref().worker_handle();
        worker::install_mods(&rt, root, tx, build, slugs);
        self.as_mut().set_busy(true);
        self.as_mut().set_progress(0.0);
        self.as_mut()
            .set_status(QString::from("Установка выбранных модов…"));
    }

    pub fn refresh_mods(mut self: Pin<&mut Self>) {
        self.as_mut().reload_mods();
        self.as_mut().set_mod_results_json(QString::from("[]"));
    }

    pub fn open_mods_dir(mut self: Pin<&mut Self>) {
        let build_name = self.selected_instance().to_string();
        if build_name.is_empty() {
            self.as_mut()
                .set_status(QString::from("Сначала выберите сборку"));
            return;
        }
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let build = match Instance::load(&root, &build_name) {
            Ok(build) => build,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка: {error:#}")));
                return;
            }
        };
        let dir = build.mods_dir(&root);
        if let Err(error) = std::fs::create_dir_all(&dir) {
            self.as_mut().set_status(QString::from(format!(
                "Не удалось создать {}: {error}",
                dir.display()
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
                .set_status(QString::from("Открыта папка модов")),
            Err(error) => self.as_mut().set_status(QString::from(format!(
                "Не удалось открыть {}: {error}",
                dir.display()
            ))),
        }
    }

    pub fn remove_mod(mut self: Pin<&mut Self>, file: &QString) {
        let file = file.to_string();
        let build_name = self.selected_instance().to_string();
        if build_name.is_empty() {
            return;
        }
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let build = match Instance::load(&root, &build_name) {
            Ok(build) => build,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка: {error:#}")));
                return;
            }
        };
        match mods::remove(&root, &build, &file) {
            Ok(()) => {
                self.as_mut().reload_mods();
                self.as_mut()
                    .set_status(QString::from(format!("Удалён мод {file}")));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Ошибка: {error:#}")));
            }
        }
    }

    pub fn apply_memory(mut self: Pin<&mut Self>, mb: i32) {
        let mb = mb.clamp(512, 65536);
        self.as_mut().set_memory_mb(mb);
        self.as_mut().persist();
    }

    pub fn apply_resolution(mut self: Pin<&mut Self>, width: i32, height: i32) {
        self.as_mut().set_res_width(width.clamp(320, 16384));
        self.as_mut().set_res_height(height.clamp(240, 16384));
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

    pub fn set_user(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.as_mut()
                .set_status(QString::from("Имя игрока не может быть пустым"));
            return;
        }
        self.as_mut().set_user_name(QString::from(trimmed));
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
        }
        self.as_mut()
            .set_root_path(QString::from(path.to_string_lossy().as_ref()));
        self.as_mut().set_log_text(QString::from(""));
        self.as_mut().persist();
        self.as_mut().reload_instances(None);
        self.as_mut()
            .set_status(QString::from("Каталог данных изменён"));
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
                        "Сеть ZeroTier выбрана"
                    } else {
                        "Сеть ZeroTier не выбрана"
                    }));
            }
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Некорректный network ID: {error:#}")));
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
                self.as_mut()
                    .set_status(QString::from(format!("Некорректный network ID: {error:#}")));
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
            .set_status(QString::from(format!("Подключение к сети {network}…")));
    }

    pub fn prepare_network(mut self: Pin<&mut Self>, id: &QString, port: i32) {
        if *self.net_busy() {
            return;
        }
        let network = match net::normalize_network_id(&id.to_string()) {
            Ok(network) => network,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Некорректный network ID: {error:#}")));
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
                    .set_status(QString::from("Порт должен быть в диапазоне 1..65535"));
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
            .set_status(QString::from("Подготовка сети и правил nftables…"));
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
                    .set_status(QString::from("Порт должен быть в диапазоне 1..65535"));
                return;
            }
        };
        let (rt, tx) = self.as_ref().net_handle();
        worker::net_action(&rt, tx, NetRequest::UpdatePort(port));
        self.as_mut().set_net_busy(true);
        self.as_mut().set_status(QString::from(format!(
            "Обновление правила Runa на порт {port}…"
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
            .set_status(QString::from("Сброс настроек Runa…"));
    }

    pub fn apply_zerotier_port(mut self: Pin<&mut Self>, port: i32) {
        let port = match u16::try_from(port)
            .ok()
            .and_then(|p| net::validate_port(p).ok())
        {
            Some(port) => port,
            None => {
                self.as_mut()
                    .set_status(QString::from("Порт должен быть в диапазоне 1..65535"));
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
                    .set_status(QString::from("Порт должен быть в диапазоне 1..65535"));
                return;
            }
        };
        let server = match net::validate_saved_server(&name.to_string(), &address.to_string(), port)
        {
            Ok(server) => server,
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Сервер не сохранён: {error:#}")));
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
                    .set_status(QString::from(format!("Сервер {} сохранён", server.name)));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(format!(
                    "Ошибка сохранения сервера: {error:#}"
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
                    .set_status(QString::from(format!("Сервер {} удалён", removed.name)));
            }
            Err(error) => {
                self.as_mut().set_status(QString::from(format!(
                    "Ошибка сохранения сервера: {error:#}"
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
        self.as_mut().set_status(QString::from(format!(
            "Обновление правила Runa на порт {port}…"
        )));
    }

    pub fn dismiss_lan_port(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            rust.pending_lan_port = None;
        }
        self.as_mut().publish_net();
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
                        .set_status(QString::from(format!("Игра завершилась (код {code})")));
                    self.as_mut().publish_net();
                    self.as_mut().refresh_net();
                }
                Event::Error(error) => {
                    self.as_mut().set_playing(false);
                    self.as_mut().set_busy(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut().set_status(QString::from(error));
                }
                Event::ModResults(hits) => {
                    let count = hits.len();
                    let json = serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string());
                    self.as_mut().set_mod_results_json(QString::from(&json));
                    self.as_mut()
                        .set_status(QString::from(format!("Найдено модов: {count}")));
                }
                Event::ModsChanged => {
                    self.as_mut().reload_mods();
                }
                Event::NetStatus(payload) => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        rust.zerotier_status = payload.zero_tier;
                        rust.helper_report = payload.helper;
                    }
                    self.as_mut().publish_net();
                }
                Event::NetAction { text } => {
                    self.as_mut().set_net_busy(false);
                    self.as_mut().set_status(QString::from(text));
                    self.as_mut().refresh_net();
                }
            }
        }

        self.as_mut().tail_log();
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
            self.as_mut().set_status(QString::from(format!(
                "Open to LAN обнаружен на порту {port}; сеть Runa не подготовлена"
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
            self.as_mut().set_status(QString::from(format!(
                "Автообновление правила Runa на порт {port}…"
            )));
        } else {
            self.as_mut().set_status(QString::from(format!(
                "Обнаружен Open to LAN на порту {port}. Подтвердите обновление правила Runa."
            )));
        }
    }

    /// Install (and optionally launch) the selected build on the runtime.
    fn start(mut self: Pin<&mut Self>, launch: bool) {
        let build = self.selected_instance().to_string();
        if build.is_empty() {
            self.as_mut()
                .set_status(QString::from("Сначала выберите или создайте сборку"));
            return;
        }
        if *self.busy() {
            return;
        }

        let settings = LaunchSettings {
            memory_mb: (*self.memory_mb()).max(0) as u32,
            resolution: Some((
                (*self.res_width()).clamp(1, 16384) as u32,
                (*self.res_height()).clamp(1, 16384) as u32,
            )),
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
        let (name, version, loader, path, mods) = match &build {
            Some(build) => (
                build.name.clone(),
                build.version.clone(),
                build.loader.as_str().to_string(),
                build.dir(&root).display().to_string(),
                mods_json(&root, Some(build)),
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
        self.as_mut().set_mods_json(QString::from(&mods));
        self.as_mut().set_mod_results_json(QString::from("[]"));
    }

    fn reload_mods(mut self: Pin<&mut Self>) {
        let root = RootPaths::new(self.as_ref().rust().root.clone());
        let build = self.as_ref().rust().selected_build.clone();
        let json = mods_json(&root, build.as_ref());
        self.as_mut().set_mods_json(QString::from(&json));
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
        let detected = chunk.lines().filter_map(net::parse_lan_port).last();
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
        config.width = (*self.res_width()).clamp(1, 16384) as u32;
        config.height = (*self.res_height()).clamp(1, 16384) as u32;
        config.with_assets = *self.with_assets();
        config.snapshots = *self.snapshots();

        if let Err(error) = config.save() {
            eprintln!("runa-gui: cannot save settings: {error}");
        }
        self.as_mut().rust_mut().config = config;
    }
}
