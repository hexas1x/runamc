//! Background jobs for the GUI: install/launch a build and talk to Modrinth.
//! The QML thread only drains [`Event`]s in `Backend::poll`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use runa_core::http;
use runa_core::instance::Instance;
use runa_core::launcher::{LaunchSettings, Launcher, VersionInfo};
use runa_core::mods::{self, ModHit};
use runa_core::net::{self, HelperReport, HelperResponse, NetStatus};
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
    NetStatus(NetStatusPayload),
    NetAction {
        text: String,
    },
}

pub struct NetStatusPayload {
    pub zero_tier: NetStatus,
    pub helper: HelperReport,
}

pub enum NetRequest {
    Join(String),
    Prepare { network: String, port: u16 },
    UpdatePort(u16),
    Reset,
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

pub fn net_status(rt: &Handle, tx: UnboundedSender<Event>) {
    rt.spawn(async move {
        let payload = tokio::task::spawn_blocking(|| NetStatusPayload {
            zero_tier: net::fetch_status(),
            helper: net::fetch_helper_report(),
        })
        .await;
        match payload {
            Ok(payload) => {
                let _ = tx.send(Event::NetStatus(payload));
            }
            Err(error) => {
                let _ = tx.send(Event::NetStatus(NetStatusPayload {
                    zero_tier: NetStatus::unavailable(format!(
                        "Не удалось выполнить диагностику ZeroTier: {error}"
                    )),
                    helper: HelperReport::default(),
                }));
            }
        }
    });
}

pub fn net_action(rt: &Handle, tx: UnboundedSender<Event>, request: NetRequest) {
    rt.spawn(async move {
        match run_net_action(request).await {
            Ok(text) => {
                let _ = tx.send(Event::NetAction { text });
            }
            Err(error) => {
                let _ = tx.send(Event::NetAction {
                    text: format!("{error:#}"),
                });
            }
        }
    });
}

async fn run_net_action(request: NetRequest) -> anyhow::Result<String> {
    let args: Vec<String> = match request {
        NetRequest::Join(network) => vec!["join".into(), "--network".into(), network],
        NetRequest::Prepare { network, port } => vec![
            "prepare".into(),
            "--network".into(),
            network,
            "--port".into(),
            port.to_string(),
        ],
        NetRequest::UpdatePort(port) => {
            vec!["update-port".into(), "--port".into(), port.to_string()]
        }
        NetRequest::Reset => vec!["reset".into()],
    };
    let helper = net::find_net_helper().ok_or_else(|| {
        anyhow::anyhow!("runa-net-helper не установлен — переустановите Runa (./install.sh или скрипт установки)")
    })?;
    let pkexec = net::find_executable("pkexec")
        .ok_or_else(|| anyhow::anyhow!("pkexec не найден (нужен polkit)"))?;
    let output = tokio::process::Command::new(pkexec)
        .arg(&helper)
        .args(&args)
        .output()
        .await
        .map_err(|error| anyhow::anyhow!("не удалось запустить pkexec: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let response: HelperResponse = serde_json::from_str(stdout.trim()).map_err(|error| {
        anyhow::anyhow!(
            "helper не вернул JSON (код {}): {error}; stdout: {}; stderr: {}",
            output.status,
            stdout.trim(),
            stderr.trim()
        )
    })?;
    if !response.ok {
        let mut message = response
            .error
            .clone()
            .unwrap_or_else(|| "helper завершился с ошибкой".to_string());
        if let Some(manual) = &response.manual {
            message.push_str("\n\n");
            message.push_str(manual);
        }
        anyhow::bail!(message);
    }
    Ok(response
        .message
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| "Готово".to_string()))
}

fn fail(tx: &UnboundedSender<Event>, error: anyhow::Error) {
    let _ = tx.send(Event::Error(format!("{error:#}")));
    let _ = tx.send(Event::Busy(false));
}
