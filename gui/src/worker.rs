//! Background jobs. Everything network- or process-heavy runs on the tokio
//! runtime; the QML thread only drains [`Event`]s in `Backend::poll`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use runa_core::launcher::Launcher;
use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;

/// One row of the version list handed to QML.
#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub id: String,
    pub kind: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
    pub installed: bool,
}

pub enum Event {
    Versions(Vec<Row>),
    Status(String),
    Progress {
        done: usize,
        total: usize,
        label: String,
    },
    Busy(bool),
    Installed(String),
    Launched {
        log: PathBuf,
    },
    Exited(i32),
    Error(String),
}

pub fn refresh(
    rt: &Handle,
    launcher: Arc<Launcher>,
    tx: UnboundedSender<Event>,
    snapshots: bool,
) {
    rt.spawn(async move {
        match launcher.list_versions(snapshots, false).await {
            Ok(versions) => {
                let rows = versions
                    .into_iter()
                    .map(|version| Row {
                        installed: launcher.is_installed(&version.id),
                        id: version.id,
                        kind: version.kind,
                        release_time: version.release_time,
                    })
                    .collect();
                let _ = tx.send(Event::Versions(rows));
            }
            Err(error) => {
                let _ = tx.send(Event::Error(format!("{error:#}")));
            }
        }
    });
}

/// Install the version and, when `launch` is set, start the game afterwards.
pub fn run(
    rt: &Handle,
    launcher: Arc<Launcher>,
    tx: UnboundedSender<Event>,
    id: String,
    user: String,
    instance: String,
    launch: bool,
    with_assets: bool,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::Busy(true));
        let _ = tx.send(Event::Status(format!("Подготовка {id}…")));

        let plan = match launcher.plan(&id, with_assets).await {
            Ok(plan) => plan,
            Err(error) => {
                let _ = tx.send(Event::Error(format!("{error:#}")));
                let _ = tx.send(Event::Busy(false));
                return;
            }
        };

        let total = plan.tasks.len();
        let done = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&done);
        let progress_tx = tx.clone();
        let _ = tx.send(Event::Progress {
            done: 0,
            total,
            label: format!("{total} файлов"),
        });

        let installed = launcher
            .install(&plan, move |task| {
                let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
                let _ = progress_tx.send(Event::Progress {
                    done: n,
                    total,
                    label: task.label.clone(),
                });
            })
            .await;

        if let Err(error) = installed {
            let _ = tx.send(Event::Error(format!("{error:#}")));
            let _ = tx.send(Event::Busy(false));
            return;
        }

        let _ = tx.send(Event::Installed(id.clone()));

        if !launch {
            let _ = tx.send(Event::Status(format!("{id} установлена")));
            let _ = tx.send(Event::Busy(false));
            return;
        }

        let log = launcher.logs_dir().join(format!("{id}.log"));
        let _ = tx.send(Event::Launched { log });
        let _ = tx.send(Event::Status("Игра запущена".to_string()));

        match launcher.launch(&plan, &user, &instance).await {
            Ok(code) => {
                let _ = tx.send(Event::Exited(code));
            }
            Err(error) => {
                let _ = tx.send(Event::Error(format!("{error:#}")));
                let _ = tx.send(Event::Busy(false));
            }
        }
    });
}
