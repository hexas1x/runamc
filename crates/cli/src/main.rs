use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use runa_core::auth::offline::OfflineAccount;
use runa_core::command::{LaunchCommand, LaunchOptions};
use runa_core::download::DownloadTask;
use runa_core::http;
use runa_core::install::InstallPlan;
use runa_core::java::ensure_runtime;
use runa_core::launch::{extract_natives, launch, warn_if_narrator_unavailable};
use runa_core::loader::neoforge;
use runa_core::meta::library::Library;
use runa_core::meta::manifest::VersionManifest;
use runa_core::meta::rules::{Env, Features};
use runa_core::meta::version::VersionJson;
use runa_core::paths::RootPaths;

/// Runa — an independent offline Minecraft launcher.
#[derive(Parser)]
#[command(name = "runa", version, about = "Runa — offline Minecraft launcher")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Print launcher and environment info
    Info,
    /// List Minecraft versions from the official manifest
    Versions {
        /// Include snapshots
        #[arg(long)]
        snapshots: bool,
        /// Include old alpha/beta versions
        #[arg(long)]
        old: bool,
        /// Print only the latest release and snapshot
        #[arg(long)]
        latest: bool,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Inspect a Minecraft version: resolver result for this platform
    Inspect {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Download a version and its libraries/assets into the data directory
    Install {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Root directory for game data
        #[arg(long, default_value = ".runa")]
        root: PathBuf,
        /// Skip asset downloads
        #[arg(long)]
        no_assets: bool,
        /// Number of parallel downloads
        #[arg(long, default_value_t = 8)]
        jobs: usize,
        /// Show the download plan without fetching anything
        #[arg(long)]
        dry_run: bool,
    },
    /// Install (if needed) and launch a version offline
    Launch {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Offline username
        #[arg(long, default_value = "Player")]
        user: String,
        /// Root directory for game data
        #[arg(long, default_value = ".runa")]
        root: PathBuf,
        /// Number of parallel downloads
        #[arg(long, default_value_t = 8)]
        jobs: usize,
        /// Skip asset downloads (metadata/libraries are still installed)
        #[arg(long)]
        no_assets: bool,
        /// Print the Java command instead of launching
        #[arg(long)]
        dry_run: bool,
    },
    /// Install and launch NeoForge for a Minecraft version
    Neoforge {
        /// Minecraft version id (e.g. 1.21.4)
        mc: String,
        /// NeoForge loader version (auto-detected if omitted)
        #[arg(long)]
        loader: Option<String>,
        /// Offline username
        #[arg(long, default_value = "Player")]
        user: String,
        /// Root directory for game data
        #[arg(long, default_value = ".runa")]
        root: PathBuf,
        /// Number of parallel downloads
        #[arg(long, default_value_t = 8)]
        jobs: usize,
        /// Skip asset downloads
        #[arg(long)]
        no_assets: bool,
        /// Print the Java command instead of launching
        #[arg(long)]
        dry_run: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command.unwrap_or(Command::Info) {
        Command::Info => info()?,
        Command::Versions {
            snapshots,
            old,
            latest,
            json,
        } => versions(snapshots, old, latest, json).await?,
        Command::Inspect { version, json } => inspect(&version, json).await?,
        Command::Install {
            version,
            root,
            no_assets,
            jobs,
            dry_run,
        } => run_install(version, root, no_assets, jobs, dry_run).await?,
        Command::Launch {
            version,
            user,
            root,
            jobs,
            no_assets,
            dry_run,
        } => run_launch(version, user, root, jobs, no_assets, dry_run).await?,
        Command::Neoforge {
            mc,
            loader,
            user,
            root,
            jobs,
            no_assets,
            dry_run,
        } => run_neoforge(mc, loader, user, root, jobs, no_assets, dry_run).await?,
    }

    Ok(())
}

fn info() -> Result<()> {
    print_lines([
        format!("Runa {} — offline Minecraft launcher", runa_core::VERSION),
        "status: vanilla + NeoForge launch, offline accounts".to_string(),
    ])?;
    Ok(())
}

async fn versions(snapshots: bool, old: bool, latest: bool, json: bool) -> Result<()> {
    let client = http::client()?;
    let manifest = VersionManifest::fetch(&client).await?;

    if latest {
        if json {
            print_json(&serde_json::json!({
                "release": manifest.latest.release,
                "snapshot": manifest.latest.snapshot,
            }))?;
        } else {
            print_lines([
                format!("latest release:  {}", manifest.latest.release),
                format!("latest snapshot: {}", manifest.latest.snapshot),
            ])?;
        }
        return Ok(());
    }

    let selected: Vec<_> = manifest
        .versions
        .iter()
        .filter(|version| {
            let kind = version.kind.as_str();
            kind == "release"
                || (snapshots && kind == "snapshot")
                || (old && matches!(kind, "old_alpha" | "old_beta"))
        })
        .collect();

    if json {
        let items: Vec<_> = selected
            .iter()
            .map(|version| {
                serde_json::json!({
                    "id": version.id,
                    "type": version.kind,
                    "releaseTime": version.release_time,
                    "time": version.time,
                    "url": version.url,
                })
            })
            .collect();
        print_json(&serde_json::json!(items))?;
    } else {
        print_lines(selected.iter().map(|version| version.id.as_str()))?;
    }

    Ok(())
}

async fn inspect(version_id: &str, json: bool) -> Result<()> {
    let client = http::client()?;
    let manifest = VersionManifest::fetch(&client).await?;
    let entry = manifest
        .find(version_id)
        .ok_or_else(|| anyhow::anyhow!("version '{version_id}' not found in manifest"))?;
    let version = VersionJson::fetch(&client, &entry.url).await?;

    let env = Env::current();
    let features = Features::none();

    let allowed: Vec<&Library> = version
        .libraries
        .iter()
        .filter(|library| library.is_allowed(&env, &features))
        .collect();
    let natives = allowed
        .iter()
        .filter(|library| library.native_artifact(&env).is_some())
        .count();

    let java = version
        .java_version
        .as_ref()
        .map(|java| {
            format!(
                "{} (major {})",
                java.component.as_deref().unwrap_or("?"),
                java.major_version
            )
        })
        .unwrap_or_else(|| "unspecified".to_string());

    let assets = version
        .asset_index
        .as_ref()
        .map(|index| index.id.as_str())
        .unwrap_or("-");

    let client_jar = version
        .downloads
        .as_ref()
        .and_then(|downloads| downloads.client.as_ref())
        .map(|client| format!("{} ({} bytes)", short_sha(&client.sha1), client.size))
        .unwrap_or_else(|| "-".to_string());

    if json {
        print_json(&serde_json::json!({
            "id": version.id,
            "type": version.kind,
            "mainClass": version.main_class,
            "java": java,
            "assets": assets,
            "libraries": {
                "total": version.libraries.len(),
                "allowed": allowed.len(),
                "natives": natives,
            },
            "platform": { "os": env.os_name, "arch": env.os_arch },
            "inheritsFrom": version.inherits_from,
        }))?;
        return Ok(());
    }

    let mut lines = vec![
        format!("version:     {}", version.id),
        format!("type:        {}", version.kind),
        format!("main class:  {}", version.main_class),
        format!("java:        {java}"),
        format!("assets:      {assets}"),
        format!("client jar:  {client_jar}"),
        format!("platform:    {} / {}", env.os_name, env.os_arch),
        format!(
            "libraries:   {} total, {} for platform, {} natives",
            version.libraries.len(),
            allowed.len(),
            natives
        ),
    ];

    if let Some(parent) = &version.inherits_from {
        lines.push(format!("inherits:    {parent}"));
    }

    print_lines(lines)?;
    Ok(())
}

async fn run_install(
    version: String,
    root: PathBuf,
    no_assets: bool,
    jobs: usize,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = RootPaths::new(root.clone());
    let plan = InstallPlan::build(&client, &paths, &version, !no_assets).await?;

    let total: u64 = plan.tasks.iter().filter_map(|task| task.size).sum();
    print_lines([
        format!("version:   {}", plan.version.id),
        format!(
            "downloads: {} files, ~{} MiB",
            plan.tasks.len(),
            total / 1024 / 1024
        ),
    ])?;

    if dry_run {
        let lines = plan
            .tasks
            .iter()
            .map(|task| format!("  {} -> {}", task.label, task.dest.display()));
        print_lines(lines)?;
        return Ok(());
    }

    install_with_progress(&client, &plan, jobs).await?;
    println!("installed {} into {}", plan.version.id, root.display());
    Ok(())
}

async fn run_launch(
    version: String,
    user: String,
    root: PathBuf,
    jobs: usize,
    no_assets: bool,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = RootPaths::new(root);
    let plan = InstallPlan::build(&client, &paths, &version, !no_assets).await?;
    let java = ensure_runtime(&client, &paths, &plan.version, jobs).await?;
    let instance_dir = paths.instance_dir(&format!("vanilla-{}", plan.version.id));

    if dry_run {
        let command = prepare_command(&plan, &paths, java, &user, instance_dir.clone())?;
        let lines = std::iter::once(command.program.display().to_string())
            .chain(command.args.iter().cloned());
        print_lines(lines)?;
        return Ok(());
    }

    install_with_progress(&client, &plan, jobs).await?;

    tokio::fs::create_dir_all(&instance_dir).await?;
    extract_natives(&plan.natives_dir, &plan.natives)?;
    warn_if_narrator_unavailable(&plan.version);

    let command = prepare_command(&plan, &paths, java, &user, instance_dir.clone())?;

    println!(
        "launching {} into {}",
        plan.version.id,
        instance_dir.display()
    );
    let log = paths.logs_dir().join(format!("{}.log", plan.version.id));
    let code = launch(&command, &log).await?;
    println!("Minecraft exited with code {code}");

    Ok(())
}

fn prepare_command(
    plan: &InstallPlan,
    paths: &RootPaths,
    java: PathBuf,
    user: &str,
    instance_dir: PathBuf,
) -> Result<LaunchCommand> {
    let account = OfflineAccount::new(user);
    let assets_index = plan
        .version
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .unwrap_or_else(|| "legacy".to_string());

    let mut classpath = plan.classpath.clone();
    classpath.push(plan.client_jar.clone());

    let options = LaunchOptions {
        java,
        version: plan.version.clone(),
        root: paths.clone(),
        instance_dir,
        username: account.username,
        uuid: account.uuid,
        access_token: account.access_token,
        classpath,
        natives_dir: plan.natives_dir.clone(),
        assets_index,
        features: Features::none(),
        resolution: None,
        jvm_args: Vec::new(),
    };

    LaunchCommand::build(&options)
}

async fn run_neoforge(
    mc: String,
    loader: Option<String>,
    user: String,
    root: PathBuf,
    jobs: usize,
    no_assets: bool,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = RootPaths::new(root);

    let (loader, version_id) =
        neoforge::install_stack(&client, &paths, &mc, loader.as_deref(), !no_assets, jobs).await?;
    println!("installed NeoForge {loader} as {version_id}");

    let plan = neoforge::plan(&client, &paths, &version_id, !no_assets).await?;
    install_with_progress(&client, &plan, jobs).await?;

    let java = ensure_runtime(&client, &paths, &plan.version, jobs).await?;
    let instance_dir = paths.instance_dir(&format!("neoforge-{mc}"));

    if dry_run {
        let command = prepare_command(&plan, &paths, java, &user, instance_dir.clone())?;
        let lines = std::iter::once(command.program.display().to_string())
            .chain(command.args.iter().cloned());
        print_lines(lines)?;
        return Ok(());
    }

    tokio::fs::create_dir_all(&instance_dir).await?;
    extract_natives(&plan.natives_dir, &plan.natives)?;
    warn_if_narrator_unavailable(&plan.version);

    let command = prepare_command(&plan, &paths, java, &user, instance_dir.clone())?;
    println!(
        "launching NeoForge {loader} into {}",
        instance_dir.display()
    );
    let log = paths.logs_dir().join(format!("{version_id}.log"));
    let code = launch(&command, &log).await?;
    println!("Minecraft exited with code {code}");

    Ok(())
}

async fn install_with_progress(client: &Client, plan: &InstallPlan, jobs: usize) -> Result<()> {
    let bar = ProgressBar::new(plan.tasks.len() as u64);
    bar.set_style(ProgressStyle::with_template("{bar:40} {pos}/{len} {msg}")?);
    bar.set_message("downloading");

    let bar = Arc::new(bar);
    let progress = {
        let bar = Arc::clone(&bar);
        move |_task: &DownloadTask| bar.inc(1)
    };

    runa_core::install::install(client, plan, jobs, progress).await?;
    bar.finish_and_clear();
    Ok(())
}

fn short_sha(sha1: &str) -> &str {
    &sha1[..sha1.len().min(8)]
}

fn print_json(value: &serde_json::Value) -> io::Result<()> {
    let text =
        serde_json::to_string_pretty(value).map_err(|err| io::Error::other(err.to_string()))?;
    print_lines([text])
}

/// Write lines to stdout, swallowing `BrokenPipe` so pipes like `| head` are fine.
fn print_lines<I, S>(lines: I) -> io::Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in lines {
        if let Err(err) = writeln!(out, "{}", line.as_ref()) {
            return ignore_broken_pipe(err);
        }
    }

    out.flush().or_else(ignore_broken_pipe)
}

fn ignore_broken_pipe(err: io::Error) -> io::Result<()> {
    if err.kind() == io::ErrorKind::BrokenPipe {
        Ok(())
    } else {
        Err(err)
    }
}
