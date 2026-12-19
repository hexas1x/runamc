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
use runa_core::server::{self, Server, DEFAULT_STOP_TIMEOUT};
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
    NetStatus(Box<NetStatusPayload>),
    NetAction {
        text: String,
    },
    NetRefresh,
    ServersChanged,
    ServerBusy {
        name: String,
        busy: bool,
        label: String,
    },
    ServerMessage(String),
    ServerStarted {
        name: String,
        pid: u32,
        input: UnboundedSender<String>,
    },
    ServerExited {
        name: String,
        code: i32,
    },
    ServerModsBusy(bool),
    ServerModResults(Vec<ModHit>),
    ServerModsChanged,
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

pub enum ServerNetRequest {
    Prepare {
        network: Option<String>,
        port: Option<u16>,
    },
    Remove,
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
                let _ = tx.send(Event::NetStatus(Box::new(payload)));
            }
            Err(error) => {
                let _ = tx.send(Event::NetStatus(Box::new(NetStatusPayload {
                    zero_tier: NetStatus::unavailable(tf(
                        "ZeroTier diagnostics failed: {0}",
                        &[&error],
                    )),
                    helper: HelperReport::default(),
                })));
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

// ------------------------------------------------------------- local servers

fn server_busy(tx: &UnboundedSender<Event>, name: &str, busy: bool, label: String) {
    let _ = tx.send(Event::ServerBusy {
        name: name.to_string(),
        busy,
        label,
    });
}

/// Download the Java runtime and server files (vanilla jar / NeoForge).
pub fn install_server(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    jobs: usize,
) {
    rt.spawn(async move {
        server_busy(&tx, &name, true, tf("Installing server {0}…", &[&name]));
        let result: anyhow::Result<()> = async {
            let client = http::client()?;
            let mut server = Server::load(&root, &name)?;
            server.prepare(&client, &root, jobs).await?;
            Ok(())
        }
        .await;
        let _ = tx.send(Event::ServersChanged);
        match result {
            Ok(()) => {
                let _ = tx.send(Event::ServerMessage(tf(
                    "Server {0} files installed",
                    &[&name],
                )));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        server_busy(&tx, &name, false, String::new());
    });
}

/// Prepare (if needed), spawn with piped stdio and keep the console session.
pub fn start_server(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    memory_mb: Option<u32>,
    use_net: bool,
    jobs: usize,
) {
    rt.spawn(async move {
        server_busy(&tx, &name, true, tf("Preparing server {0}…", &[&name]));
        let result: anyhow::Result<()> = async {
            let mut server = Server::load(&root, &name)?;
            if let Some(memory) = memory_mb {
                if memory == 0 {
                    anyhow::bail!("{}", tr("server memory must be greater than 0 MiB"));
                }
                if server.memory_mb != memory {
                    server.memory_mb = memory;
                    server.save()?;
                }
            }
            if !server.eula_accepted()? {
                anyhow::bail!(
                    "{}",
                    tr("eula.txt is not accepted — accept the Minecraft EULA first")
                );
            }
            if use_net {
                let server_for_net = server.clone();
                tokio::task::spawn_blocking(move || {
                    server::prepare_server_network(&server_for_net, None, None)
                })
                .await??;
                let _ = tx.send(Event::NetRefresh);
            }
            let client = http::client()?;
            server_busy(&tx, &name, true, tf("Starting server {0}…", &[&name]));
            let command = server.prepare(&client, &root, jobs).await?;
            let managed = server.spawn_managed(&command)?;
            let pid = managed.pid;
            let input = managed.command_sender();
            let _ = tx.send(Event::ServerStarted {
                name: name.clone(),
                pid,
                input,
            });
            let _ = tx.send(Event::ServersChanged);
            server_busy(&tx, &name, false, String::new());
            match managed.wait().await {
                Ok(code) => {
                    let _ = tx.send(Event::ServersChanged);
                    let _ = tx.send(Event::ServerExited {
                        name: name.clone(),
                        code,
                    });
                }
                Err(error) => {
                    let _ = tx.send(Event::ServersChanged);
                    let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
                }
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            let _ = tx.send(Event::ServersChanged);
            let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            server_busy(&tx, &name, false, String::new());
        }
    });
}

pub fn stop_server(rt: &Handle, root: RootPaths, tx: UnboundedSender<Event>, name: String) {
    rt.spawn(async move {
        server_busy(&tx, &name, true, tf("Stopping server {0}…", &[&name]));
        let result: anyhow::Result<String> = async {
            let server = Server::load(&root, &name)?;
            let result = server.stop(DEFAULT_STOP_TIMEOUT).await?;
            if result.forced {
                Ok(tf(
                    "warning: server {0} did not stop within {1}s and was killed (pid {2})",
                    &[&name, &DEFAULT_STOP_TIMEOUT.as_secs(), &result.pid],
                ))
            } else {
                Ok(tf("stopped server {0} (pid {1})", &[&name, &result.pid]))
            }
        }
        .await;
        match result {
            Ok(text) => {
                let _ = tx.send(Event::ServerMessage(text));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        let _ = tx.send(Event::ServersChanged);
        let _ = tx.send(Event::NetRefresh);
        server_busy(&tx, &name, false, String::new());
    });
}

/// Apply or remove Runa's firewall rules for a server folder (helper/polkit).
pub fn server_net(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    request: ServerNetRequest,
) {
    rt.spawn(async move {
        server_busy(
            &tx,
            &name,
            true,
            tr("Preparing network and nftables rules…").to_string(),
        );
        let busy_name = name.clone();
        let result: anyhow::Result<HelperResponse> =
            tokio::task::spawn_blocking(move || match request {
                ServerNetRequest::Prepare { network, port } => {
                    let server = Server::load(&root, &name)?;
                    server::prepare_server_network(&server, network, port)
                }
                ServerNetRequest::Remove => server::unprepare_server_network(),
            })
            .await
            .unwrap_or_else(|error| Err(anyhow::anyhow!("{error}")));
        match result {
            Ok(response) => {
                let text = response
                    .message
                    .filter(|message| !message.is_empty())
                    .unwrap_or_else(|| tr("Done").to_string());
                let _ = tx.send(Event::NetAction { text });
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        let _ = tx.send(Event::ServersChanged);
        server_busy(&tx, &busy_name, false, String::new());
    });
}

pub fn search_server_mods(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    query: String,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::ServerModsBusy(true));
        let result = async {
            let client = http::client()?;
            let server = Server::load(&root, &name)?;
            mods::search(&client, &query, &server.version, server.loader, 100).await
        }
        .await;
        match result {
            Ok(hits) => {
                let _ = tx.send(Event::ServerModResults(hits));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        let _ = tx.send(Event::ServerModsBusy(false));
    });
}

pub fn install_server_mods(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    slugs: Vec<String>,
) {
    rt.spawn(async move {
        let total = slugs.len();
        server_busy(&tx, &name, true, tf("Installing mods ({0})…", &[&total]));
        let result = async {
            let client = http::client()?;
            let server = Server::load(&root, &name)?;
            let mods_dir = server.mods_dir()?;
            let mut installed = 0usize;
            let mut failures = Vec::new();
            for (index, slug) in slugs.iter().enumerate() {
                server_busy(
                    &tx,
                    &name,
                    true,
                    tf(
                        "Downloading mod {0} ({1}/{2})…",
                        &[&slug, &(index + 1), &total],
                    ),
                );
                match mods::install_into(&client, &server.version, server.loader, &mods_dir, slug)
                    .await
                {
                    Ok(_) => installed += 1,
                    Err(error) => failures.push(format!("{slug}: {error:#}")),
                }
            }
            Ok::<_, anyhow::Error>((installed, failures))
        }
        .await;
        match result {
            Ok((installed, failures)) => {
                if installed > 0 {
                    let _ = tx.send(Event::ServerModsChanged);
                }
                let text = if failures.is_empty() {
                    tf("Server mods installed: {0}", &[&installed])
                } else {
                    tf(
                        "Installed: {0}, errors: {1} — {2}",
                        &[&installed, &failures.len(), &failures.join("; ")],
                    )
                };
                let _ = tx.send(Event::ServerMessage(text));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        server_busy(&tx, &name, false, String::new());
    });
}
