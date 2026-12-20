//! Background jobs for the GUI: install/launch a build and talk to Modrinth.
//! The QML thread only drains [`Event`]s in `Backend::poll`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use runa_core::config::Config;
use runa_core::content::{self, ContentHit, ContentKind};
use runa_core::http;
use runa_core::i18n::{tf, tr};
use runa_core::instance::Instance;
use runa_core::launcher::{LaunchSettings, Launcher, VersionInfo};
use runa_core::mods::{self, ModHit};
use runa_core::net::{self, HelperReport, HelperResponse, NetStatus};
use runa_core::packhost::PackHost;
use runa_core::paths::RootPaths;
use runa_core::server::{self, Server, DEFAULT_STOP_TIMEOUT};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;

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
    ContentResults {
        kind: ContentKind,
        hits: Vec<ContentHit>,
    },
    ContentSearching {
        kind: ContentKind,
        busy: bool,
    },
    ContentChanged {
        kind: ContentKind,
    },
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
    ServerResourcePacksBusy(bool),
    ServerResourcePackResults(Vec<ContentHit>),
    ServerResourcePacksChanged,
    ServerPackHostBusy {
        generation: u64,
        busy: bool,
    },
    ServerPackHostStarted {
        generation: u64,
        server: String,
        file: String,
        url: String,
    },
    ServerPackHostStopped {
        generation: u64,
        server: String,
    },
    ServerPackHostInvalidate {
        server: String,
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

pub fn search_content(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    build: String,
    kind: ContentKind,
    query: String,
) {
    rt.spawn(async move {
        let result = async {
            let client = http::client()?;
            let instance = Instance::load(&root, &build)?;
            content::search(
                kind,
                &client,
                &query,
                &instance.version,
                instance.loader,
                100,
            )
            .await
        }
        .await;
        match result {
            Ok(hits) => {
                let _ = tx.send(Event::ContentResults { kind, hits });
            }
            Err(error) => {
                let _ = tx.send(Event::Error(format!("{error:#}")));
            }
        }
        let _ = tx.send(Event::ContentSearching { kind, busy: false });
    });
}

fn install_prepare_message(kind: ContentKind, count: usize) -> String {
    match kind {
        ContentKind::Mod => tf("Preparing to install mods ({0})…", &[&count]),
        ContentKind::ResourcePack => tf("Preparing to install resource packs ({0})…", &[&count]),
        ContentKind::Shader => tf("Preparing to install shader packs ({0})…", &[&count]),
    }
}

fn download_message(kind: ContentKind, slug: &str, index: usize, total: usize) -> String {
    match kind {
        ContentKind::Mod => tf("Downloading mod {0} ({1}/{2})…", &[&slug, &index, &total]),
        ContentKind::ResourcePack => tf(
            "Downloading resource pack {0} ({1}/{2})…",
            &[&slug, &index, &total],
        ),
        ContentKind::Shader => tf(
            "Downloading shader pack {0} ({1}/{2})…",
            &[&slug, &index, &total],
        ),
    }
}

fn installed_message(kind: ContentKind, count: usize) -> String {
    match kind {
        ContentKind::Mod => tf("Mods installed: {0}", &[&count]),
        ContentKind::ResourcePack => tf("Resource packs installed: {0}", &[&count]),
        ContentKind::Shader => tf("Shader packs installed: {0}", &[&count]),
    }
}

pub fn install_content(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    build: String,
    kind: ContentKind,
    slugs: Vec<String>,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::Busy(true));
        let total = slugs.len();
        let _ = tx.send(Event::Status(install_prepare_message(kind, total)));

        let result = async {
            let client = http::client()?;
            let instance = Instance::load(&root, &build)?;
            let dir = instance.dir(&root).join(kind.folder());
            let mut installed = 0usize;
            let mut failures = Vec::new();
            for (index, slug) in slugs.iter().enumerate() {
                let _ = tx.send(Event::Status(download_message(
                    kind,
                    slug,
                    index + 1,
                    total,
                )));
                let _ = tx.send(Event::Progress {
                    done: index,
                    total,
                    label: slug.clone(),
                });
                match content::install(
                    kind,
                    &client,
                    &instance.version,
                    instance.loader,
                    &dir,
                    slug,
                )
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
                    let _ = tx.send(Event::ContentChanged { kind });
                }
                let _ = tx.send(Event::Progress {
                    done: total,
                    total,
                    label: String::new(),
                });
                if failures.is_empty() {
                    let _ = tx.send(Event::Status(installed_message(kind, installed)));
                } else {
                    let _ = tx.send(Event::Status(tf(
                        "Installed: {0}, errors: {1} — {2}",
                        &[&installed, &failures.len(), &failures.join("; ")],
                    )));
                }
            }
            Err(error) => fail(&tx, error),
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
            if server.reconcile_hosted_resource_pack()?.is_some() {
                let _ = tx.send(Event::ServersChanged);
                let _ = tx.send(Event::ServerMessage(tf(
                    "Resource pack disabled on server {0}: its local host is not running",
                    &[&name],
                )));
            }
            if !server.eula_accepted()? {
                anyhow::bail!(
                    "{}",
                    tr("eula.txt is not accepted — accept the Minecraft EULA first")
                );
            }
            if use_net {
                let server_for_net = server.clone();
                let prepared = tokio::task::spawn_blocking(move || {
                    server::prepare_server_network(&server_for_net, None, None)
                })
                .await?;
                if let Err(error) = prepared {
                    let still_hosted = Server::load(&root, &name)
                        .ok()
                        .and_then(|loaded| loaded.resource_pack_host)
                        .is_some();
                    if !still_hosted {
                        let _ = tx.send(Event::ServerPackHostInvalidate {
                            server: name.clone(),
                        });
                    }
                    return Err(error);
                }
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

/// Delete every world folder of a server so the next start generates a fresh map.
pub fn wipe_server(rt: &Handle, root: RootPaths, tx: UnboundedSender<Event>, name: String) {
    rt.spawn(async move {
        server_busy(
            &tx,
            &name,
            true,
            tf("Wiping worlds of server {0}…", &[&name]),
        );
        let result: anyhow::Result<runa_core::server::WipeResult> = async {
            let root_for_task = root.clone();
            let name_for_task = name.clone();
            tokio::task::spawn_blocking(move || {
                let server = Server::load(&root_for_task, &name_for_task)?;
                server.wipe_worlds()
            })
            .await?
        }
        .await;
        let _ = tx.send(Event::ServersChanged);
        match result {
            Ok(wipe) if wipe.removed.is_empty() => {
                let _ = tx.send(Event::ServerMessage(tf(
                    "No worlds found to wipe on server {0}",
                    &[&name],
                )));
            }
            Ok(wipe) => {
                let _ = tx.send(Event::ServerMessage(tf(
                    "Wiped worlds of server {0}: {1} folder(s), freed {2}",
                    &[
                        &name,
                        &wipe.removed.len(),
                        &runa_core::server::format_bytes(wipe.freed_bytes),
                    ],
                )));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        server_busy(&tx, &name, false, String::new());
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
        let is_prepare = matches!(&request, ServerNetRequest::Prepare { .. });
        let root_for_net = root.clone();
        let name_for_net = name.clone();
        let result: anyhow::Result<HelperResponse> =
            tokio::task::spawn_blocking(move || match request {
                ServerNetRequest::Prepare { network, port } => {
                    let server = Server::load(&root_for_net, &name_for_net)?;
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
                if is_prepare {
                    let still_hosted = Server::load(&root, &busy_name)
                        .ok()
                        .and_then(|loaded| loaded.resource_pack_host)
                        .is_some();
                    if !still_hosted {
                        let _ = tx.send(Event::ServerPackHostInvalidate {
                            server: busy_name.clone(),
                        });
                    }
                }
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

pub fn search_server_resource_packs(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    query: String,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::ServerResourcePacksBusy(true));
        let result = async {
            let client = http::client()?;
            let server = Server::load(&root, &name)?;
            content::search(
                ContentKind::ResourcePack,
                &client,
                &query,
                &server.version,
                server.loader,
                100,
            )
            .await
        }
        .await;
        match result {
            Ok(hits) => {
                let _ = tx.send(Event::ServerResourcePackResults(hits));
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
            }
        }
        let _ = tx.send(Event::ServerResourcePacksBusy(false));
    });
}

pub fn install_server_resource_packs(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    name: String,
    slugs: Vec<String>,
) {
    rt.spawn(async move {
        let total = slugs.len();
        server_busy(
            &tx,
            &name,
            true,
            tf("Installing resource packs ({0})…", &[&total]),
        );
        let result = async {
            let client = http::client()?;
            let server = Server::load(&root, &name)?;
            let dir = server.resourcepacks_dir()?;
            let mut installed = 0usize;
            let mut failures = Vec::new();
            for (index, slug) in slugs.iter().enumerate() {
                server_busy(
                    &tx,
                    &name,
                    true,
                    tf(
                        "Downloading resource pack {0} ({1}/{2})…",
                        &[&slug, &(index + 1), &total],
                    ),
                );
                match content::install(
                    ContentKind::ResourcePack,
                    &client,
                    &server.version,
                    server.loader,
                    &dir,
                    slug,
                )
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
                    let _ = tx.send(Event::ServerResourcePacksChanged);
                }
                let text = if failures.is_empty() {
                    tf("Server resource packs installed: {0}", &[&installed])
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

/// Serve one local server resource pack over HTTP and advertise it until
/// `stop` fires or the sender is dropped.
pub fn start_server_pack_host(
    rt: &Handle,
    root: RootPaths,
    tx: UnboundedSender<Event>,
    generation: u64,
    name: String,
    file: String,
    require: bool,
    firewall_applied: bool,
    stop: oneshot::Receiver<()>,
) {
    rt.spawn(async move {
        let _ = tx.send(Event::ServerPackHostBusy {
            generation,
            busy: true,
        });
        let stop = stop;
        let result = async {
            let mut server = Server::load(&root, &name)?;
            let dir = server.resourcepacks_dir()?;
            if file.contains('/') || file.contains('\\') || file.contains("..") {
                anyhow::bail!("{}", tf("invalid resource pack file name: {0}", &[&file]));
            }
            let path = dir.join(&file);
            if !path.is_file() {
                anyhow::bail!(
                    "{}",
                    tf(
                        "resource pack not found in {0}: {1}",
                        &[&dir.display().to_string(), &file]
                    )
                );
            }
            let config = Config::load();
            let host = runa_core::packhost::default_host(config.zerotier_network.as_deref());
            let host_handle = PackHost::start(path, host, 0).await?;
            if firewall_applied {
                let port = host_handle.addr.port();
                let opened =
                    tokio::task::spawn_blocking(move || set_pack_host_port(Some(port))).await;
                let error = match opened {
                    Ok(Ok(())) => None,
                    Ok(Err(error)) => Some(format!("{error:#}")),
                    Err(error) => Some(error.to_string()),
                };
                if let Some(error) = error {
                    host_handle.stop();
                    anyhow::bail!(
                        "{}",
                        tf(
                            "Resource pack was not offered: the firewall port could not be opened: {0}",
                            &[&error]
                        )
                    );
                }
            }
            let status = match server.set_hosted_resource_pack(&file, &host_handle.url, require) {
                Ok(status) => status,
                Err(error) => {
                    if firewall_applied {
                        let _ = tokio::task::spawn_blocking(|| set_pack_host_port(None)).await;
                    }
                    host_handle.stop();
                    return Err(error);
                }
            };
            Ok::<_, anyhow::Error>((server, host_handle, status.url.unwrap_or_default()))
        }
        .await;
        match result {
            Ok((mut server, host_handle, url)) => {
                let _ = tx.send(Event::ServerPackHostStarted {
                    generation,
                    server: name.clone(),
                    file,
                    url: url.clone(),
                });
                let _ = tx.send(Event::ServerPackHostBusy {
                    generation,
                    busy: false,
                });
                let _ = stop.await;
                if server.resource_pack_status().ok().and_then(|s| s.url).as_deref()
                    == Some(url.as_str())
                {
                    let _ = server.clear_resource_pack();
                }
                host_handle.stop();
                if firewall_applied {
                    let _ = tokio::task::spawn_blocking(|| set_pack_host_port(None)).await;
                }
                let _ = tx.send(Event::ServerPackHostStopped {
                    generation,
                    server: name,
                });
            }
            Err(error) => {
                let _ = tx.send(Event::ServerMessage(format!("{error:#}")));
                let _ = tx.send(Event::ServerPackHostBusy {
                    generation,
                    busy: false,
                });
                let _ = tx.send(Event::ServerPackHostStopped {
                    generation,
                    server: name,
                });
            }
        }
    });
}

fn set_pack_host_port(port: Option<u16>) -> anyhow::Result<()> {
    let value = port
        .map(|port| port.to_string())
        .unwrap_or_else(|| "0".to_string());
    net::invoke_net_helper(&["pack-port", "--port", &value])?;
    Ok(())
}
