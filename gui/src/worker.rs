//! Background jobs for the GUI: install/launch a build and talk to Modrinth.
//! The QML thread only drains [`Event`]s in `Backend::poll`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use runa_core::http;
use runa_core::instance::Instance;
use runa_core::launcher::{LaunchSettings, Launcher, VersionInfo};
use runa_core::mods::{self, ModHit};
use runa_core::paths::RootPaths;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;

pub enum Event {
    Status(String),
    Progress {
        done: usize,
        total: usize,
        label: String,
    },
    Busy(bool),
    Finished {
        build: String,
    },
    Launched {
        log: PathBuf,
    },
    Exited(i32),
    Error(String),
    ModResults(Vec<ModHit>),
    ModsChanged,
    Versions(Vec<VersionInfo>),
}

/// Install the build's version/loader and, if `launch`, start the game.
pub struct RunRequest {
    pub build: String,
    pub user: String,
    pub launch: bool,
    pub with_assets: bool,
    pub jobs: usize,
    pub settings: LaunchSettings,
}

pub fn run(rt: &Handle, root: RootPaths, tx: UnboundedSender<Event>, request: RunRequest) {
    rt.spawn(async move {
        let RunRequest {
            build: build_name,
            user,
            launch,
            with_assets,
            jobs,
            settings,
        } = request;

        let _ = tx.send(Event::Busy(true));
        let _ = tx.send(Event::Status(format!("Подготовка сборки {build_name}…")));

        let client = match http::client() {
            Ok(client) => client,
            Err(error) => return fail(&tx, error),
        };
        let mut build = match Instance::load(&root, &build_name) {
            Ok(build) => build,
            Err(error) => return fail(&tx, error),
        };

        let plan = match build.plan(&client, &root, with_assets, jobs).await {
            Ok(plan) => plan,
            Err(error) => return fail(&tx, error),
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

        let result = runa_core::install::install(&client, &plan, jobs, move |task| {
            let n = counter.fetch_add(1, Ordering::SeqCst) + 1;
            let _ = progress_tx.send(Event::Progress {
                done: n,
                total,
                label: task.label.clone(),
            });
        })
        .await;

        if let Err(error) = result {
            return fail(&tx, error);
        }

        let _ = tx.send(Event::Finished {
            build: build_name.clone(),
        });

        if !launch {
            let _ = tx.send(Event::Status(format!("Сборка {build_name} установлена")));
            let _ = tx.send(Event::Busy(false));
            return;
        }

        let launcher = match Launcher::new(root.root(), jobs) {
            Ok(launcher) => launcher,
            Err(error) => return fail(&tx, error),
        };
        let log = launcher.log_path(&build_name);
        let _ = tx.send(Event::Launched { log });
        let _ = tx.send(Event::Status("Игра запущена".to_string()));

        match launcher
            .launch_with(&plan, &user, &build_name, &settings)
            .await
        {
            Ok(code) => {
                let _ = tx.send(Event::Exited(code));
            }
            Err(error) => fail(&tx, error),
        }
    });
}

pub fn search_mods(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    build: String,
    query: String,
) {
    rt.spawn(async move {
        let client = match http::client() {
            Ok(client) => client,
            Err(error) => return fail(&tx, error),
        };
        let instance = match Instance::load(&root, &build) {
            Ok(instance) => instance,
            Err(error) => return fail(&tx, error),
        };
        match mods::search(&client, &query, &instance.version, instance.loader, 100).await {
            Ok(hits) => {
                let _ = tx.send(Event::ModResults(hits));
            }
            Err(error) => fail(&tx, error),
        }
    });
}

pub fn install_mods(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    build: String,
    slugs: Vec<String>,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::Busy(true));
        let _ = tx.send(Event::Status(format!(
            "Подготовка установки модов ({})…",
            slugs.len()
        )));

        let client = match http::client() {
            Ok(client) => client,
            Err(error) => return fail(&tx, error),
        };
        let instance = match Instance::load(&root, &build) {
            Ok(instance) => instance,
            Err(error) => return fail(&tx, error),
        };

        let total = slugs.len();
        let mut installed = 0usize;
        let mut failures = Vec::new();
        for (index, slug) in slugs.iter().enumerate() {
            let _ = tx.send(Event::Status(format!(
                "Скачиваю мод {slug} ({}/{total})…",
                index + 1
            )));
            let _ = tx.send(Event::Progress {
                done: index,
                total,
                label: slug.clone(),
            });
            match mods::install(&client, &root, &instance, slug).await {
                Ok(_) => installed += 1,
                Err(error) => failures.push(format!("{slug}: {error:#}")),
            }
        }

        if installed > 0 {
            let _ = tx.send(Event::ModsChanged);
        }
        let _ = tx.send(Event::Progress {
            done: total,
            total,
            label: String::new(),
        });
        if failures.is_empty() {
            let _ = tx.send(Event::Status(format!("Установлено модов: {installed}")));
        } else {
            let _ = tx.send(Event::Status(format!(
                "Установлено: {installed}, ошибок: {} — {}",
                failures.len(),
                failures.join("; ")
            )));
        }
        let _ = tx.send(Event::Busy(false));
    });
}

pub fn list_versions(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    snapshots: bool,
    jobs: usize,
) {
    rt.spawn(async move {
        let launcher = match Launcher::new(root.root(), jobs) {
            Ok(launcher) => launcher,
            Err(error) => return fail(&tx, error),
        };
        match launcher.list_versions(snapshots, false).await {
            Ok(versions) => {
                let _ = tx.send(Event::Versions(versions));
            }
            Err(error) => fail(&tx, error),
        }
    });
}

fn fail(tx: &UnboundedSender<Event>, error: anyhow::Error) {
    let _ = tx.send(Event::Error(format!("{error:#}")));
    let _ = tx.send(Event::Busy(false));
}
