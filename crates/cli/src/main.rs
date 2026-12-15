use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::{Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use runa_core::auth::offline::OfflineAccount;
use runa_core::command::{LaunchCommand, LaunchOptions};
use runa_core::config::Config;
use runa_core::download::DownloadTask;
use runa_core::http;
use runa_core::install::InstallPlan;
use runa_core::instance::{Instance, Loader};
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
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(long)]
        root: Option<PathBuf>,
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
        /// Offline username (default from config)
        #[arg(long)]
        user: Option<String>,
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(long)]
        root: Option<PathBuf>,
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
        /// Offline username (default from config)
        #[arg(long)]
        user: Option<String>,
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(long)]
        root: Option<PathBuf>,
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
    /// Show or change launcher settings (~/.config/runa/config.json)
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Manage builds (instances): one game folder per build
    Instance {
        #[command(subcommand)]
        action: InstanceAction,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Set a value, e.g. `runa config set user Steve`
    Set { key: String, value: String },
    /// Print the config file path
    Path,
}

#[derive(Subcommand)]
enum InstanceAction {
    /// List builds
    List {
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a build
    New {
        /// Build name (folder name)
        name: String,
        /// Minecraft version id (e.g. 1.21.4)
        #[arg(long)]
        version: String,
        /// Loader: vanilla or neoforge
        #[arg(long, default_value = "vanilla")]
        loader: String,
        /// Pin a specific NeoForge version
        #[arg(long)]
        loader_version: Option<String>,
    },
    /// Show build details
    Info {
        name: String,
        /// Print JSON
        #[arg(long)]
        json: bool,
    },
    /// Delete a build with its worlds, mods and configs
    Remove {
        name: String,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Manage mods of a build (Modrinth)
    Mods {
        name: String,
        #[command(subcommand)]
        action: ModsAction,
    },
    /// Install (if needed) and launch a build
    Launch {
        name: String,
        /// Offline username (default from config)
        #[arg(long)]
        user: Option<String>,
        /// Skip asset downloads
        #[arg(long)]
        no_assets: bool,
        /// Number of parallel downloads
        #[arg(long)]
        jobs: Option<usize>,
        /// Print the Java command instead of launching
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum ModsAction {
    /// List installed mod jars
    List,
    /// Search Modrinth for this build's version and loader
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Download a mod by project slug (e.g. `jei`) into mods/
    Add { project: String },
    /// Delete a mod jar by file name
    Remove { file: String },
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
        Command::Config { action, json } => config_cmd(action, json)?,
        Command::Instance { action } => instance_cmd(action).await?,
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
    root: Option<PathBuf>,
    no_assets: bool,
    jobs: usize,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = resolve_root(root);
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
    println!(
        "installed {} into {}",
        plan.version.id,
        paths.root().display()
    );
    Ok(())
}

async fn run_launch(
    version: String,
    user: Option<String>,
    root: Option<PathBuf>,
    jobs: usize,
    no_assets: bool,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = resolve_root(root);
    let user = resolve_user(user);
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
    let settings = runa_core::launcher::LaunchSettings::default();
    prepare_command_with(plan, paths, java, user, instance_dir, &settings)
}

fn prepare_command_with(
    plan: &InstallPlan,
    paths: &RootPaths,
    java: PathBuf,
    user: &str,
    instance_dir: PathBuf,
    settings: &runa_core::launcher::LaunchSettings,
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

    let mut features = Features::none();
    if settings.resolution.is_some() {
        features.set("has_custom_resolution", true);
    }
    let mut jvm_args = Vec::new();
    if settings.memory_mb > 0 {
        jvm_args.push(format!("-Xmx{}M", settings.memory_mb));
    }
    jvm_args.extend(settings.extra_jvm_args.iter().cloned());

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
        features,
        resolution: settings.resolution,
        jvm_args,
    };

    LaunchCommand::build(&options)
}

async fn run_neoforge(
    mc: String,
    loader: Option<String>,
    user: Option<String>,
    root: Option<PathBuf>,
    jobs: usize,
    no_assets: bool,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let paths = resolve_root(root);
    let user = resolve_user(user);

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

fn resolve_root(root: Option<PathBuf>) -> RootPaths {
    RootPaths::new(root.unwrap_or_else(|| Config::load().data_root()))
}

fn resolve_user(user: Option<String>) -> String {
    user.unwrap_or_else(|| Config::load().user)
}

fn config_cmd(action: Option<ConfigAction>, json: bool) -> Result<()> {
    let mut config = Config::load();

    match action {
        None => {
            if json {
                let map: std::collections::BTreeMap<_, _> = config.rows().into_iter().collect();
                print_json(&serde_json::json!(map))?;
            } else {
                println!("config: {}", runa_core::paths::config_file().display());
                for (key, value) in config.rows() {
                    println!("  {key:<12} {value}");
                }
            }
        }
        Some(ConfigAction::Path) => println!("{}", runa_core::paths::config_file().display()),
        Some(ConfigAction::Set { key, value }) => {
            config.set(&key, &value)?;
            config.save()?;
            println!("{key} = {value}");
        }
    }

    Ok(())
}

async fn instance_cmd(action: InstanceAction) -> Result<()> {
    let config = Config::load();
    let paths = RootPaths::new(config.data_root());

    match action {
        InstanceAction::List { json } => {
            let builds = Instance::list(&paths)?;
            if json {
                print_json(&serde_json::json!(builds))?;
            } else if builds.is_empty() {
                println!(
                    "no builds yet — create one with: runa instance new <name> --version <mc>"
                );
            } else {
                for build in builds {
                    let loader = match build.loader {
                        Loader::Vanilla => "vanilla".to_string(),
                        Loader::NeoForge => match &build.loader_version {
                            Some(version) => format!("neoforge {version}"),
                            None => "neoforge".to_string(),
                        },
                    };
                    println!("{:<24} {:<12} {}", build.name, build.version, loader);
                }
            }
        }
        InstanceAction::New {
            name,
            version,
            loader,
            loader_version,
        } => {
            let loader = Loader::parse(&loader)?;
            let mut build = Instance::create(&paths, &name, &version, loader)?;
            if let Some(loader_version) = loader_version {
                if loader != Loader::NeoForge {
                    anyhow::bail!("--loader-version only applies to neoforge builds");
                }
                build.loader_version = Some(loader_version);
                build.save(&paths)?;
            }
            println!(
                "created build {name} ({version}, {}) at {}",
                build.loader.as_str(),
                build.dir(&paths).display()
            );
        }
        InstanceAction::Info { name, json } => {
            let build = Instance::load(&paths, &name)?;
            if json {
                print_json(&serde_json::json!(build))?;
            } else {
                println!("build:    {}", build.name);
                println!("version:  {}", build.version);
                println!("loader:   {}", build.loader.as_str());
                if let Some(loader) = &build.loader_version {
                    println!("loader v: {loader}");
                }
                println!("folder:   {}", build.dir(&paths).display());
                println!("mods:     {}", build.mods_dir(&paths).display());
            }
        }
        InstanceAction::Remove { name, yes } => {
            if !yes {
                anyhow::bail!("refusing to delete {name} without --yes (worlds and mods are lost)");
            }
            Instance::remove(&paths, &name)?;
            println!("removed build {name}");
        }
        InstanceAction::Mods { name, action } => {
            let build = Instance::load(&paths, &name)?;
            let client = http::client()?;
            match action {
                ModsAction::List => {
                    let mods = runa_core::mods::list(&paths, &build)?;
                    if mods.is_empty() {
                        println!("no mods in {name}");
                    } else {
                        for file in mods {
                            println!("{file}");
                        }
                    }
                }
                ModsAction::Search { query, limit } => {
                    let hits = runa_core::mods::search(
                        &client,
                        &query,
                        &build.version,
                        build.loader,
                        limit,
                    )
                    .await?;
                    if hits.is_empty() {
                        println!("nothing found for \"{query}\"");
                    }
                    for hit in hits {
                        println!(
                            "{:<28} {:>10}  {}",
                            hit.slug,
                            hit.downloads,
                            hit.description.lines().next().unwrap_or("")
                        );
                    }
                }
                ModsAction::Add { project } => {
                    let installed =
                        runa_core::mods::install(&client, &paths, &build, &project).await?;
                    println!(
                        "added {} {} -> {}",
                        installed.name,
                        installed.version,
                        installed.path.display()
                    );
                }
                ModsAction::Remove { file } => {
                    runa_core::mods::remove(&paths, &build, &file)?;
                    println!("removed {file}");
                }
            }
        }
        InstanceAction::Launch {
            name,
            user,
            no_assets,
            jobs,
            dry_run,
        } => {
            let mut build = Instance::load(&paths, &name)?;
            let user = resolve_user(user);
            let jobs = jobs.unwrap_or(config.jobs);
            let with_assets = !no_assets && config.with_assets;

            let client = http::client()?;
            let plan = build.plan(&client, &paths, with_assets, jobs).await?;
            let java = ensure_runtime(&client, &paths, &plan.version, jobs).await?;
            let instance_dir = build.dir(&paths);

            let settings = runa_core::launcher::LaunchSettings {
                memory_mb: config.memory_mb,
                resolution: Some((config.width, config.height)),
                extra_jvm_args: Vec::new(),
            };

            if dry_run {
                let command =
                    prepare_command_with(&plan, &paths, java, &user, instance_dir, &settings)?;
                let lines = std::iter::once(command.program.display().to_string())
                    .chain(command.args.iter().cloned());
                print_lines(lines)?;
                return Ok(());
            }

            install_with_progress(&client, &plan, jobs).await?;
            tokio::fs::create_dir_all(&instance_dir).await?;
            extract_natives(&plan.natives_dir, &plan.natives)?;
            warn_if_narrator_unavailable(&plan.version);

            let command =
                prepare_command_with(&plan, &paths, java, &user, instance_dir.clone(), &settings)?;

            println!(
                "launching build {name} ({}) into {}",
                build.resolved_version(),
                instance_dir.display()
            );
            let log = paths.logs_dir().join(format!("{name}.log"));
            let code = launch(&command, &log).await?;
            println!("Minecraft exited with code {code}");
        }
    }

    Ok(())
}
