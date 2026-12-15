//! QObject facade exposed to QML. All work is delegated to [`crate::worker`];
//! this file only translates events into QML-friendly properties.

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use runa_core::launcher::Launcher;

use crate::worker::{self, Event, Row};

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
        #[qproperty(QString, user_name, cxx_name = "userName")]
        #[qproperty(QString, status)]
        #[qproperty(QString, progress_label, cxx_name = "progressLabel")]
        #[qproperty(QString, log_text, cxx_name = "logText")]
        #[qproperty(QString, versions_json, cxx_name = "versionsJson")]
        #[qproperty(QString, selected_id, cxx_name = "selectedId")]
        #[qproperty(QString, selected_kind, cxx_name = "selectedKind")]
        #[qproperty(i32, version_count, cxx_name = "versionCount")]
        #[qproperty(f64, progress)]
        #[qproperty(bool, busy)]
        #[qproperty(bool, playing)]
        #[qproperty(bool, snapshots)]
        #[qproperty(bool, with_assets, cxx_name = "withAssets")]
        #[qproperty(bool, selected_installed, cxx_name = "selectedInstalled")]
        type Backend = super::BackendRust;

        #[qinvokable]
        fn refresh(self: Pin<&mut Self>);

        #[qinvokable]
        fn poll(self: Pin<&mut Self>);

        #[qinvokable]
        fn select(self: Pin<&mut Self>, id: &QString, kind: &QString, installed: bool);

        #[qinvokable]
        #[cxx_name = "installSelected"]
        fn install_selected(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "playSelected"]
        fn play_selected(self: Pin<&mut Self>);

        #[qinvokable]
        #[cxx_name = "toggleAssets"]
        fn apply_assets(self: Pin<&mut Self>, on: bool);

        #[qinvokable]
        #[cxx_name = "toggleSnapshots"]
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
    user_name: QString,
    status: QString,
    progress_label: QString,
    log_text: QString,
    versions_json: QString,
    selected_id: QString,
    selected_kind: QString,
    version_count: i32,
    progress: f64,
    busy: bool,
    playing: bool,
    snapshots: bool,
    with_assets: bool,
    selected_installed: bool,

    root: PathBuf,
    user: String,
    launcher: Arc<Launcher>,
    rt: Runtime,
    tx: UnboundedSender<Event>,
    rx: UnboundedReceiver<Event>,
    rows: Vec<Row>,
    log_path: Option<PathBuf>,
    log_offset: u64,
    selected: Option<(String, String)>,
    autostart: Option<String>,
}

fn default_root() -> PathBuf {
    if let Some(root) = std::env::var_os("RUNA_ROOT") {
        return PathBuf::from(root);
    }
    let home = std::env::var_os("HOME").unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".local/share/runa")
}

impl Default for BackendRust {
    fn default() -> Self {
        let root = default_root();
        let initial_user = std::env::var("RUNA_USER").unwrap_or_else(|_| "Steve".to_string());
        let jobs = 8;
        let launcher = Arc::new(
            Launcher::new(root.clone(), jobs).expect("create launcher (HTTP client)"),
        );
        let _ = jobs;
        let (tx, rx) = unbounded_channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("create tokio runtime");

        Self {
            root_path: QString::from(root.to_string_lossy().as_ref()),
            root,
            user_name: QString::from(initial_user.as_str()),
            user: initial_user.clone(),
            status: QString::from("Выберите версию"),
            progress_label: QString::from(""),
            log_text: QString::from(""),
            versions_json: QString::from("[]"),
            selected_id: QString::from(""),
            selected_kind: QString::from(""),
            version_count: 0,
            progress: 0.0,
            busy: false,
            playing: false,
            snapshots: false,
            with_assets: std::env::var_os("RUNA_NO_ASSETS").is_none(),
            selected_installed: false,
            launcher,
            rt,
            tx,
            rx,
            rows: Vec::new(),
            log_path: None,
            log_offset: 0,
            selected: None,
            autostart: std::env::var("RUNA_AUTOSTART").ok(),
        }
    }
}

impl qobject::Backend {
    pub fn refresh(mut self: Pin<&mut Self>) {
        let snapshots = *self.snapshots();
        let (rt, launcher, tx) = {
            let rust = self.as_mut().rust_mut();
            (
                rust.rt.handle().clone(),
                Arc::clone(&rust.launcher),
                rust.tx.clone(),
            )
        };
        worker::refresh(&rt, launcher, tx, snapshots);
        self.as_mut().set_status(QString::from("Обновляю список версий…"));
    }

    pub fn select(mut self: Pin<&mut Self>, id: &QString, kind: &QString, installed: bool) {
        let id = id.to_string();
        let kind = kind.to_string();
        self.as_mut().rust_mut().selected = Some((id.clone(), kind.clone()));
        self.as_mut().set_selected_id(QString::from(&id));
        self.as_mut().set_selected_kind(QString::from(&kind));
        self.as_mut().set_selected_installed(installed);
        self.as_mut()
            .set_status(QString::from(if installed { "Готова к запуску" } else { "Не установлена" }));
    }

    pub fn install_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(false);
    }

    pub fn play_selected(mut self: Pin<&mut Self>) {
        self.as_mut().start(true);
    }

    pub fn apply_assets(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_with_assets(on);
    }

    pub fn apply_snapshots(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_snapshots(on);
        self.as_mut().refresh();
    }

    pub fn set_user(mut self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        self.as_mut().rust_mut().user = name.clone();
        self.as_mut().set_user_name(QString::from(&name));
    }

    pub fn set_root(mut self: Pin<&mut Self>, path: &QString) {
        let path = PathBuf::from(path.to_string());
        let launcher = match Launcher::new(path.clone(), 8) {
            Ok(launcher) => Arc::new(launcher),
            Err(error) => {
                self.as_mut()
                    .set_status(QString::from(format!("Некорректный путь: {error:#}")));
                return;
            }
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.root = path.clone();
            rust.launcher = launcher;
            rust.rows.clear();
            rust.selected = None;
        }
        self.as_mut()
            .set_root_path(QString::from(path.to_string_lossy().as_ref()));
        self.as_mut().set_versions_json(QString::from("[]"));
        self.as_mut().set_version_count(0);
        self.as_mut().refresh();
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
                    self.as_mut().rust_mut().rows = rows;
                    self.as_mut().sync_versions();
                    self.as_mut().maybe_autostart();
                }
                Event::Installed(id) => {
                    {
                        let mut rust = self.as_mut().rust_mut();
                        for row in &mut rust.rows {
                            if row.id == id {
                                row.installed = true;
                            }
                        }
                    }
                    self.as_mut().sync_versions();
                }
                Event::Status(text) => self.as_mut().set_status(QString::from(text)),
                Event::Progress { done, total, label } => {
                    let ratio = if total == 0 {
                        0.0
                    } else {
                        done as f64 / total as f64
                    };
                    self.as_mut().set_progress(ratio);
                    self.as_mut().set_progress_label(QString::from(format!(
                        "{done}/{total} · {label}"
                    )));
                }
                Event::Busy(busy) => {
                    self.as_mut().set_busy(busy);
                    if !busy {
                        self.as_mut().set_progress(0.0);
                    }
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
                    self.as_mut().set_status(QString::from(format!("Игра завершилась (код {code})")));
                }
                Event::Error(error) => {
                    self.as_mut().set_playing(false);
                    self.as_mut().set_busy(false);
                    self.as_mut().set_status(QString::from(error));
                }
            }
        }

        self.as_mut().tail_log();
    }
}

impl qobject::Backend {
    /// Install (and optionally launch) the selected version on the runtime.
    fn start(mut self: Pin<&mut Self>, launch: bool) {
        let id = self.selected_id().to_string();
        if id.is_empty() {
            self.as_mut().set_status(QString::from("Сначала выберите версию"));
            return;
        }
        if *self.busy() {
            return;
        }

        let with_assets = *self.with_assets();
        let instance = format!("vanilla-{id}");
        let user = self.user_name().to_string();
        let (rt, launcher, tx) = {
            let rust = self.as_mut().rust_mut();
            (
                rust.rt.handle().clone(),
                Arc::clone(&rust.launcher),
                rust.tx.clone(),
            )
        };
        worker::run(&rt, launcher, tx, id, user, instance, launch, with_assets);
        self.as_mut().set_busy(true);
        self.as_mut().set_progress(0.0);
    }

    /// Debug hook: `RUNA_AUTOSTART=<id>` starts that version once the list loads.
    fn maybe_autostart(mut self: Pin<&mut Self>) {
        let Some(id) = self.as_mut().rust_mut().autostart.take() else {
            return;
        };
        let found = {
            let rust = self.as_mut().rust_mut();
            rust.rows
                .iter()
                .find(|row| row.id == id)
                .map(|row| (row.id.clone(), row.kind.clone(), row.installed))
        };
        if let Some((id, kind, installed)) = found {
            self.as_mut()
                .select(&QString::from(&id), &QString::from(&kind), installed);
            self.as_mut().start(true);
        } else {
            self.as_mut()
                .set_status(QString::from(format!("Версия {id} не найдена")));
        }
    }

    /// Re-serialize rows so QML can rebuild its `ListModel`.
    fn sync_versions(mut self: Pin<&mut Self>) {
        let (json, count) = {
            let rust = self.as_mut().rust_mut();
            (
                serde_json::to_string(&rust.rows).unwrap_or_else(|_| "[]".to_string()),
                rust.rows.len() as i32,
            )
        };
        self.as_mut().set_versions_json(QString::from(&json));
        self.as_mut().set_version_count(count);
        if !*self.busy() {
            self.as_mut()
                .set_status(QString::from(format!("Версий: {count}")));
        }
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
        let mut chunk = String::new();
        if file.read_to_string(&mut chunk).is_err() || chunk.is_empty() {
            return;
        }
        let mut rust = self.as_mut().rust_mut();
        rust.log_offset = offset + chunk.len() as u64;
        drop(rust);

        let existing = self.log_text().to_string();
        self.as_mut()
            .set_log_text(QString::from(format!("{existing}{chunk}")));
    }
}
