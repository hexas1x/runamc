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
use runa_core::paths::{self, RootPaths};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::worker::{self, Event, RunRequest};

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
                    }
                    self.as_mut().set_log_text(QString::from(""));
                    self.as_mut().set_playing(true);
                }
                Event::Exited(code) => {
                    self.as_mut().set_playing(false);
                    self.as_mut().set_busy(false);
                    self.as_mut().set_progress(0.0);
                    self.as_mut()
                        .set_status(QString::from(format!("Игра завершилась (код {code})")));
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
            }
        }

        self.as_mut().tail_log();
    }
}

impl qobject::Backend {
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
        let existing = self.log_text().to_string();
        self.as_mut()
            .set_log_text(QString::from(format!("{existing}{chunk}")));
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
