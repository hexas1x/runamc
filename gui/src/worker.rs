//! Background jobs for the GUI: install/launch a build and talk to Modrinth.
//! The QML thread only drains [`Event`]s in `Backend::poll`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use runa_core::http;
use runa_core::i18n::{tf, tr};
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
    GrantAccess,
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
        let _ = tx.send(Event::Status(tf("Preparing build {0}…", &[&build_name])));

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
            label: tf("{0} files", &[&total]),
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
            let _ = tx.send(Event::Status(tf("Build {0} installed", &[&build_name])));
            let _ = tx.send(Event::Busy(false));
            return;
        }

        let launcher = match Launcher::new(root.root(), jobs) {
            Ok(launcher) => launcher,
            Err(error) => return fail(&tx, error),
        };
        let log = launcher.log_path(&build_name);
        let _ = tx.send(Event::Launched { log });
        let _ = tx.send(Event::Status(tr("Game launched").to_string()));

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
        let _ = tx.send(Event::Status(tf(
            "Preparing to install mods ({0})…",
            &[&slugs.len()],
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
            let _ = tx.send(Event::Status(tf(
                "Downloading mod {0} ({1}/{2})…",
                &[&slug, &(index + 1), &total],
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
            let _ = tx.send(Event::Status(tf("Mods installed: {0}", &[&installed])));
        } else {
            let _ = tx.send(Event::Status(tf(
                "Installed: {0}, errors: {1} — {2}",
                &[&installed, &failures.len(), &failures.join("; ")],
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
                    zero_tier: NetStatus::unavailable(tf(
                        "ZeroTier diagnostics failed: {0}",
                        &[&error],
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
        NetRequest::GrantAccess => vec!["grant-access".into()],
    };
    let helper = net::find_net_helper().ok_or_else(|| {
        anyhow::anyhow!(
            "{}",
            tr("runa-net-helper is not installed — reinstall Runa (./install.sh or the install script)")
        )
    })?;
    let pkexec = net::find_executable("pkexec")
        .ok_or_else(|| anyhow::anyhow!("{}", tr("pkexec not found (polkit required)")))?;
    let lang = runa_core::i18n::current().code();
    let run = |with_lang: bool| {
        let mut command = tokio::process::Command::new(&pkexec);
        command.arg(&helper);
        if with_lang {
            command.arg("--lang").arg(lang);
        }
        command.args(&args).output()
    };
    let mut output = run(true)
        .await
        .map_err(|error| anyhow::anyhow!("{}", tf("failed to run pkexec: {0}", &[&error])))?;
    if !output.status.success() && output.stdout.iter().all(u8::is_ascii_whitespace) {
        let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        let legacy_cli = stderr.contains("--lang")
            || stderr.contains("unexpected argument")
            || stderr.contains("unrecognized")
            || stderr.contains("found argument");
        if legacy_cli {
            output = run(false).await.map_err(|error| {
                anyhow::anyhow!("{}", tf("failed to run pkexec: {0}", &[&error]))
            })?;
        }
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.trim().is_empty() {
        let detail = stderr.trim();
        anyhow::bail!(
            "{}",
            if detail.is_empty() {
                tr("Administrator authorisation was cancelled").to_string()
            } else {
                tf(
                    "Administrator authorisation was cancelled or failed: {0}",
                    &[&detail],
                )
            }
        );
    }
    let response: HelperResponse = serde_json::from_str(stdout.trim()).map_err(|error| {
        anyhow::anyhow!(
            "{}",
            tf(
                "helper returned no JSON (code {0}): {1}; stdout: {2}; stderr: {3}",
                &[&output.status, &error, &stdout.trim(), &stderr.trim()]
            )
        )
    })?;
    if !response.ok {
        let mut message = response
            .error
            .clone()
            .unwrap_or_else(|| tr("helper failed").to_string());
        if let Some(manual) = &response.manual {
            message.push_str("\n\n");
            message.push_str(manual);
        }
        anyhow::bail!(message);
    }
    Ok(response
        .message
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| tr("Done").to_string()))
}

fn fail(tx: &UnboundedSender<Event>, error: anyhow::Error) {
    let _ = tx.send(Event::Error(format!("{error:#}")));
    let _ = tx.send(Event::Busy(false));
}
