use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use runa_core::auth::offline::OfflineAccount;
use runa_core::command::{LaunchCommand, LaunchOptions};
use runa_core::config::Config;
use runa_core::content::{self, ContentKind};
use runa_core::download::DownloadTask;
use runa_core::http;
use runa_core::i18n::{self, tf, tr};
use runa_core::install::InstallPlan;
use runa_core::instance::{Instance, Loader};
use runa_core::java::ensure_runtime;
use runa_core::launch::{extract_natives, launch, warn_if_narrator_unavailable};
use runa_core::meta::library::Library;
use runa_core::meta::manifest::VersionManifest;
use runa_core::meta::rules::{Env, Features};
use runa_core::meta::version::VersionJson;
use runa_core::net;
use runa_core::packhost::PackHost;
use runa_core::paths::RootPaths;
use runa_core::server::{
    DEFAULT_MEMORY_MB, DEFAULT_PORT, DEFAULT_STOP_TIMEOUT, ImportOptions, Server, ServerOptions,
};

/// Runa — an independent offline Minecraft launcher.
#[derive(Parser)]
#[command(
    name = "runa",
    version,
    about = "Runa — offline Minecraft launcher",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List Minecraft versions from the official manifest
    Versions {
        /// Include snapshots
        #[arg(short = 's', long)]
        snapshots: bool,
        /// Include old alpha/beta versions
        #[arg(short = 'o', long)]
        old: bool,
        /// Print only the latest release and snapshot
        #[arg(short = 'l', long)]
        latest: bool,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Inspect a Minecraft version: resolver result for this platform
    Inspect {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Download a version and its libraries/assets into the data directory
    Install {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(short = 'r', long)]
        root: Option<PathBuf>,
        /// Skip asset downloads
        #[arg(short = 'n', long)]
        no_assets: bool,
        /// Number of parallel downloads
        #[arg(short = 'p', long, default_value_t = 8)]
        jobs: usize,
        /// Show the download plan without fetching anything
        #[arg(short = 'd', long)]
        dry_run: bool,
    },
    /// Install (if needed) and launch a version offline
    Launch {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
        /// Offline username (default from config)
        #[arg(short = 'u', long)]
        user: Option<String>,
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(short = 'r', long)]
        root: Option<PathBuf>,
        /// Number of parallel downloads
        #[arg(short = 'p', long, default_value_t = 8)]
        jobs: usize,
        /// Skip asset downloads (metadata/libraries are still installed)
        #[arg(short = 'n', long)]
        no_assets: bool,
        /// Print the Java command instead of launching
        #[arg(short = 'd', long)]
        dry_run: bool,
    },
    /// Install and launch NeoForge for a Minecraft version
    Neoforge {
        /// Minecraft version id (e.g. 1.21.4)
        mc: String,
        /// NeoForge loader version (auto-detected if omitted)
        #[arg(short = 'l', long)]
        loader: Option<String>,
        /// Offline username (default from config)
        #[arg(short = 'u', long)]
        user: Option<String>,
        /// Data directory (default: $XDG_DATA_HOME/runa)
        #[arg(short = 'r', long)]
        root: Option<PathBuf>,
        /// Number of parallel downloads
        #[arg(short = 'p', long, default_value_t = 8)]
        jobs: usize,
        /// Skip asset downloads
        #[arg(short = 'n', long)]
        no_assets: bool,
        /// Print the Java command instead of launching
        #[arg(short = 'd', long)]
        dry_run: bool,
    },
    /// Show or change launcher settings (~/.config/runa/config.json)
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Manage builds (instances): one game folder per build
    Instance {
        #[command(subcommand)]
        action: InstanceAction,
    },
    /// Manage local dedicated Minecraft servers
    Server {
        #[command(subcommand)]
        action: ServerAction,
    },
    /// ZeroTier friends network diagnostics and helper actions
    Net {
        #[command(subcommand)]
        action: NetAction,
    },
    /// Show all commands and flags, or help for one command (e.g. `runa help instance mods`)
    #[command(alias = "info")]
    Help {
        /// Command path, e.g. `instance mods`
        #[arg(value_name = "COMMAND")]
        command: Vec<String>,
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
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Create a build
    New {
        /// Build name (folder name)
        name: String,
        /// Minecraft version id (e.g. 1.21.4)
        #[arg(short = 'v', long)]
        version: String,
        /// Loader: vanilla or neoforge
        #[arg(short = 'l', long, default_value = "vanilla")]
        loader: String,
        /// Pin a specific NeoForge version
        #[arg(long)]
        loader_version: Option<String>,
    },
    /// Show build details
    Info {
        name: String,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Delete a build with its worlds, mods and configs
    Remove {
        name: String,
        /// Do not ask for confirmation
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// Manage mods of a build (Modrinth)
    Mods {
        name: String,
        #[command(subcommand)]
        action: ContentAction,
    },
    /// Manage resource packs of a build (Modrinth or local .zip)
    #[command(alias = "rp", alias = "resource-packs")]
    Resourcepacks {
        name: String,
        #[command(subcommand)]
        action: ContentAction,
    },
    /// Manage shader packs of a build (Modrinth or local .zip)
    #[command(alias = "shaderpacks", alias = "shader-packs")]
    Shaders {
        name: String,
        #[command(subcommand)]
        action: ContentAction,
    },
    /// Install (if needed) and launch a build
    Launch {
        name: String,
        /// Offline username (default from config)
        #[arg(short = 'u', long)]
        user: Option<String>,
        /// Skip asset downloads
        #[arg(short = 'n', long)]
        no_assets: bool,
        /// Number of parallel downloads
        #[arg(short = 'p', long)]
        jobs: Option<usize>,
        /// Print the Java command instead of launching
        #[arg(short = 'd', long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum NetAction {
    /// Show ZeroTier, selected network and Runa firewall status
    Status {
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Join a ZeroTier network (16 hex chars) via the helper
    Join {
        /// ZeroTier network ID
        #[arg(short = 'n', long)]
        network: String,
    },
    /// Prepare a PRIVATE network and Runa's firewall rules via the helper
    Prepare {
        /// ZeroTier network ID (default: selected in config)
        #[arg(short = 'n', long)]
        network: Option<String>,
        /// Minecraft TCP port (default: config zerotierPort)
        #[arg(short = 'p', long)]
        port: Option<String>,
    },
    /// Update the open Minecraft port in Runa's firewall rules
    UpdatePort {
        /// Minecraft TCP port
        #[arg(short = 'p', long)]
        port: String,
    },
    /// Remove Runa's firewall rules (nftables, firewalld, ufw, iptables) without restoring ZeroTier flags
    Unprepare,
    /// Remove Runa's firewall rules and restore ZeroTier flags Runa changed
    Reset,
    /// Grant the user read access to ZeroTier's authtoken.secret (root, polkit)
    Access,
}

#[derive(Subcommand)]
enum ServerAction {
    /// List registered servers
    List {
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Create a server folder and install vanilla/NeoForge files
    New {
        /// Server name (folder name)
        name: String,
        /// Minecraft version id (e.g. 1.21.1)
        #[arg(short = 'v', long)]
        version: String,
        /// Loader: vanilla or neoforge
        #[arg(short = 'l', long, default_value = "vanilla")]
        loader: String,
        /// Pin a specific NeoForge version
        #[arg(long)]
        loader_version: Option<String>,
        /// Minecraft TCP port
        #[arg(short = 'p', long, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// JVM memory in MiB
        #[arg(short = 'm', long, default_value_t = DEFAULT_MEMORY_MB)]
        memory: u32,
        /// Create metadata only without downloading server files
        #[arg(long)]
        no_install: bool,
    },
    /// Import an existing server folder
    Import {
        /// Server name in Runa
        name: String,
        /// Existing server folder
        path: PathBuf,
        /// Minecraft version (auto-detected for NeoForge)
        #[arg(short = 'v', long)]
        version: Option<String>,
        /// Loader: vanilla or neoforge
        #[arg(short = 'l', long)]
        loader: Option<String>,
        /// Pin/override the NeoForge version
        #[arg(long)]
        loader_version: Option<String>,
        /// Override the Minecraft TCP port
        #[arg(short = 'p', long)]
        port: Option<u16>,
        /// Override JVM memory in MiB
        #[arg(short = 'm', long)]
        memory: Option<u32>,
    },
    /// Show server details
    Info {
        name: String,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Unregister a server (optionally delete its folder and worlds)
    Remove {
        name: String,
        /// Do not ask for confirmation
        #[arg(short = 'y', long)]
        yes: bool,
        /// Delete the whole server folder including worlds and mods
        #[arg(long)]
        files: bool,
    },
    /// Delete the server's worlds so a fresh map is generated on next start
    Wipe {
        name: String,
        /// Do not ask for confirmation
        #[arg(short = 'y', long)]
        yes: bool,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Install (if needed) and start a server
    Start {
        name: String,
        /// Override and save JVM memory in MiB
        #[arg(short = 'm', long)]
        memory: Option<u32>,
        /// Run in the background (PID file + log file)
        #[arg(long)]
        detach: bool,
        /// Prepare/update Runa's firewall rules for the server port via the helper
        #[arg(long)]
        net: bool,
    },
    /// Prepare or remove Runa's firewall rules for a server folder
    Net {
        name: String,
        /// Override the server's TCP port
        #[arg(short = 'p', long)]
        port: Option<u16>,
        /// ZeroTier network ID (default: selected in config)
        #[arg(short = 'n', long)]
        network: Option<String>,
        /// Remove Runa's firewall rules instead of creating them
        #[arg(long)]
        remove: bool,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Stop a running server
    Stop { name: String },
    /// Show whether a server is running
    Status {
        name: String,
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
    /// Manage mods of a server (Modrinth)
    Mods {
        name: String,
        #[command(subcommand)]
        action: ContentAction,
    },
    /// Manage resource packs of a server (Modrinth, local .zip, active pack)
    #[command(alias = "rp", alias = "resource-packs")]
    Resourcepacks {
        name: String,
        #[command(subcommand)]
        action: ResourcePackAction,
    },
    /// Internal: watch a detached server log for the port Minecraft opened
    #[command(hide = true)]
    Watch {
        name: String,
        #[arg(long)]
        pid: u32,
        #[arg(long, default_value_t = 0)]
        offset: u64,
    },
}

#[derive(Subcommand)]
enum ContentAction {
    /// List installed files
    List,
    /// Search Modrinth for this build's version and loader
    Search {
        query: String,
        #[arg(short = 'l', long, default_value_t = 10)]
        limit: usize,
    },
    /// Download a project by slug (e.g. `jei`) into its folder
    Add { project: String },
    /// Copy a locally downloaded file into its folder
    AddFile { path: PathBuf },
    /// Copy every mod/pack file from a folder, skipping duplicates
    AddFolder { path: PathBuf },
    /// Delete a file by name
    Remove { file: String },
    /// Print the content folder (drop manual files here)
    Dir,
}

#[derive(Subcommand)]
enum ResourcePackAction {
    /// List installed resource pack files
    List,
    /// Search Modrinth for this server's version
    Search {
        query: String,
        #[arg(short = 'l', long, default_value_t = 10)]
        limit: usize,
    },
    /// Download a resource pack by slug into resourcepacks/
    Add { project: String },
    /// Copy a locally downloaded .zip into resourcepacks/
    AddFile { path: PathBuf },
    /// Copy every resource pack .zip from a folder, skipping duplicates
    AddFolder { path: PathBuf },
    /// Delete a resource pack file by name
    Remove { file: String },
    /// Print the server's resourcepacks folder (drop manual zips here)
    Dir,
    /// Advertise a local pack to joining players (writes server.properties)
    Use {
        /// File name inside resourcepacks/
        file: String,
        /// Public http(s) URL clients can download the pack from
        #[arg(short = 'u', long)]
        url: String,
        /// Kick clients that decline the pack (require-resource-pack)
        #[arg(long)]
        require: bool,
    },
    /// Host a local pack from this PC over HTTP and advertise it (Ctrl+C stops)
    Serve {
        /// File name inside resourcepacks/
        file: String,
        /// TCP port (0 picks a free one)
        #[arg(long, default_value_t = 0)]
        port: u16,
        /// Host/IP put into the download URL (defaults to the ZeroTier/LAN address)
        #[arg(long)]
        host: Option<String>,
        /// Kick clients that decline the pack (require-resource-pack)
        #[arg(long)]
        require: bool,
    },
    /// Stop advertising a resource pack
    Off,
    /// Show the pack currently advertised in server.properties
    Status {
        /// Print JSON
        #[arg(short = 'j', long)]
        json: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let startup_config = Config::load();
    i18n::init(startup_config.language);
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.len() == 1 && matches!(raw_args[0].as_str(), "-h" | "--help") {
        help_cmd(&[])?;
        return Ok(());
    }
    if raw_args.first().is_some_and(|arg| arg == "help")
        && raw_args.get(1).is_some_and(|arg| is_short_cluster(arg))
    {
        help_cmd(&raw_args[1..])?;
        return Ok(());
    }
    let args = expand_short_args(raw_args)?;
    let matches = localized_cli().get_matches_from(std::iter::once("runa".to_string()).chain(args));
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    let Some(command) = cli.command else {
        help_cmd(&[])?;
        return Ok(());
    };

    match command {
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
        Command::Server { action } => server_cmd(action).await?,
        Command::Net { action } => net_cmd(action)?,
        Command::Help { command } => help_cmd(&command)?,
    }

    Ok(())
}

fn localized_cli() -> clap::Command {
    let mut cmd = Cli::command();
    cmd = cmd.about(tr("Runa — offline Minecraft launcher").to_string());

    fn sub<'a>(cmd: &'a mut clap::Command, path: &[&str]) -> &'a mut clap::Command {
        let mut current = cmd;
        for name in path {
            current = current
                .find_subcommand_mut(name)
                .unwrap_or_else(|| panic!("missing subcommand {name}"));
        }
        current
    }
    fn about(cmd: &mut clap::Command, key: &'static str) {
        *cmd = cmd.clone().about(tr(key).to_string());
    }
    fn arg(cmd: &mut clap::Command, id: &str, key: &'static str) {
        *cmd = cmd.clone().mut_arg(id, |a| a.help(tr(key).to_string()));
    }
    #[allow(clippy::too_many_arguments)]
    fn content_subcommands(
        c: &mut clap::Command,
        name: &str,
        about_key: &'static str,
        list_key: &'static str,
        search_key: &'static str,
        add_key: &'static str,
        add_file_key: &'static str,
        add_folder_key: &'static str,
        remove_key: &'static str,
        dir_key: &'static str,
    ) {
        let m = sub(c, &[name]);
        about(m, about_key);
        about(sub(m, &["list"]), list_key);
        let s = sub(m, &["search"]);
        about(s, search_key);
        arg(s, "limit", "Maximum number of results");
        about(sub(m, &["add"]), add_key);
        about(sub(m, &["add-file"]), add_file_key);
        about(sub(m, &["add-folder"]), add_folder_key);
        about(sub(m, &["remove"]), remove_key);
        about(sub(m, &["dir"]), dir_key);
    }

    {
        let c = sub(&mut cmd, &["versions"]);
        about(c, "List Minecraft versions from the official manifest");
        arg(c, "snapshots", "Include snapshots");
        arg(c, "old", "Include old alpha/beta versions");
        arg(c, "latest", "Print only the latest release and snapshot");
        arg(c, "json", "Print JSON");
    }
    {
        let c = sub(&mut cmd, &["inspect"]);
        about(
            c,
            "Inspect a Minecraft version: resolver result for this platform",
        );
        arg(c, "version", "Minecraft version id (e.g. 1.21.4)");
        arg(c, "json", "Print JSON");
    }
    {
        let c = sub(&mut cmd, &["install"]);
        about(
            c,
            "Download a version and its libraries/assets into the data directory",
        );
        arg(c, "version", "Minecraft version id (e.g. 1.21.4)");
        arg(c, "root", "Data directory (default: $XDG_DATA_HOME/runa)");
        arg(c, "no_assets", "Skip asset downloads");
        arg(c, "jobs", "Number of parallel downloads");
        arg(
            c,
            "dry_run",
            "Show the download plan without fetching anything",
        );
    }
    {
        let c = sub(&mut cmd, &["launch"]);
        about(c, "Install (if needed) and launch a version offline");
        arg(c, "version", "Minecraft version id (e.g. 1.21.4)");
        arg(c, "user", "Offline username (default from config)");
        arg(c, "root", "Data directory (default: $XDG_DATA_HOME/runa)");
        arg(c, "jobs", "Number of parallel downloads");
        arg(
            c,
            "no_assets",
            "Skip asset downloads (metadata/libraries are still installed)",
        );
        arg(c, "dry_run", "Print the Java command instead of launching");
    }
    {
        let c = sub(&mut cmd, &["neoforge"]);
        about(c, "Install and launch NeoForge for a Minecraft version");
        arg(c, "mc", "Minecraft version id (e.g. 1.21.4)");
        arg(
            c,
            "loader",
            "NeoForge loader version (auto-detected if omitted)",
        );
        arg(c, "user", "Offline username (default from config)");
        arg(c, "root", "Data directory (default: $XDG_DATA_HOME/runa)");
        arg(c, "jobs", "Number of parallel downloads");
        arg(c, "no_assets", "Skip asset downloads");
        arg(c, "dry_run", "Print the Java command instead of launching");
    }
    {
        let c = sub(&mut cmd, &["config"]);
        about(
            c,
            "Show or change launcher settings (~/.config/runa/config.json)",
        );
        arg(c, "json", "Print JSON");
        about(
            sub(c, &["set"]),
            "Set a value, e.g. `runa config set user Steve`",
        );
        about(sub(c, &["path"]), "Print the config file path");
    }
    {
        let c = sub(&mut cmd, &["instance"]);
        about(c, "Manage builds (instances): one game folder per build");
        {
            let s = sub(c, &["list"]);
            about(s, "List builds");
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["new"]);
            about(s, "Create a build");
            arg(s, "name", "Build name (folder name)");
            arg(s, "version", "Minecraft version id (e.g. 1.21.4)");
            arg(s, "loader", "Loader: vanilla or neoforge");
            arg(s, "loader_version", "Pin a specific NeoForge version");
        }
        {
            let s = sub(c, &["info"]);
            about(s, "Show build details");
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["remove"]);
            about(s, "Delete a build with its worlds, mods and configs");
            arg(s, "yes", "Do not ask for confirmation");
        }
        {
            let s = sub(c, &["launch"]);
            about(s, "Install (if needed) and launch a build");
            arg(s, "user", "Offline username (default from config)");
            arg(s, "no_assets", "Skip asset downloads");
            arg(s, "jobs", "Number of parallel downloads");
            arg(s, "dry_run", "Print the Java command instead of launching");
        }
        let m = sub(c, &["mods"]);
        about(m, "Manage mods of a build (Modrinth)");
        about(sub(m, &["list"]), "List installed mod jars");
        {
            let s = sub(m, &["search"]);
            about(s, "Search Modrinth for this build's version and loader");
            arg(s, "limit", "Maximum number of results");
        }
        about(
            sub(m, &["add"]),
            "Download a mod by project slug (e.g. `jei`) into mods/",
        );
        about(
            sub(m, &["add-file"]),
            "Copy a locally downloaded .jar into mods/",
        );
        about(
            sub(m, &["add-folder"]),
            "Copy every .jar from a folder into mods/, skipping duplicates",
        );
        about(sub(m, &["remove"]), "Delete a mod jar by file name");
        about(
            sub(m, &["dir"]),
            "Print the build's mods folder (drop manual jars here)",
        );
        content_subcommands(
            c,
            "resourcepacks",
            "Manage resource packs of a build (Modrinth or local .zip)",
            "List installed resource pack files",
            "Search Modrinth for this build's version",
            "Download a resource pack by slug into resourcepacks/",
            "Copy a locally downloaded .zip into resourcepacks/",
            "Copy every .zip from a folder into resourcepacks/, skipping duplicates",
            "Delete a resource pack file by name",
            "Print the build's resourcepacks folder (drop manual zips here)",
        );
        content_subcommands(
            c,
            "shaders",
            "Manage shader packs of a build (Modrinth or local .zip)",
            "List installed shader pack files",
            "Search Modrinth for this build's version and loader",
            "Download a shader pack by slug into shaderpacks/",
            "Copy a locally downloaded .zip into shaderpacks/",
            "Copy every .zip from a folder into shaderpacks/, skipping duplicates",
            "Delete a shader pack file by name",
            "Print the build's shaderpacks folder (drop manual zips here)",
        );
    }
    {
        let c = sub(&mut cmd, &["server"]);
        about(
            c,
            "Manage local dedicated Minecraft servers (auto-created or imported folders)",
        );
        {
            let s = sub(c, &["list"]);
            about(s, "List registered servers");
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["new"]);
            about(
                s,
                "Create a server folder and install vanilla/NeoForge files",
            );
            arg(s, "name", "Server name (folder name)");
            arg(s, "version", "Minecraft version id (e.g. 1.21.1)");
            arg(s, "loader", "Loader: vanilla or neoforge");
            arg(s, "loader_version", "Pin a specific NeoForge version");
            arg(s, "port", "Minecraft TCP port");
            arg(s, "memory", "JVM memory in MiB");
            arg(
                s,
                "no_install",
                "Create metadata only without downloading server files",
            );
        }
        {
            let s = sub(c, &["import"]);
            about(s, "Import an existing server folder");
            arg(s, "name", "Server name in Runa");
            arg(s, "path", "Existing server folder");
            arg(
                s,
                "version",
                "Minecraft version (auto-detected for NeoForge)",
            );
            arg(s, "loader", "Loader: vanilla or neoforge");
            arg(s, "loader_version", "Pin/override the NeoForge version");
            arg(s, "port", "Override the Minecraft TCP port");
            arg(s, "memory", "Override JVM memory in MiB");
        }
        {
            let s = sub(c, &["info"]);
            about(s, "Show server details");
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["remove"]);
            about(
                s,
                "Unregister a server (optionally delete its folder and worlds)",
            );
            arg(s, "yes", "Do not ask for confirmation");
            arg(
                s,
                "files",
                "Delete the whole server folder including worlds and mods",
            );
        }
        {
            let s = sub(c, &["wipe"]);
            about(
                s,
                "Delete the server's worlds so a fresh map is generated on next start",
            );
            arg(s, "yes", "Do not ask for confirmation");
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["start"]);
            about(s, "Install (if needed) and start a server");
            arg(s, "memory", "Override and save JVM memory in MiB");
            arg(s, "detach", "Run in the background (PID file + log file)");
            arg(
                s,
                "net",
                "Prepare/update Runa's firewall rules for the server port via the helper",
            );
        }
        {
            let s = sub(c, &["net"]);
            about(
                s,
                "Prepare or remove Runa's firewall rules for a server folder",
            );
            arg(s, "port", "Override the server's TCP port");
            arg(
                s,
                "network",
                "ZeroTier network ID (default: selected in config)",
            );
            arg(
                s,
                "remove",
                "Remove Runa's firewall rules instead of creating them",
            );
            arg(s, "json", "Print JSON");
        }
        about(sub(c, &["stop"]), "Stop a running server");
        {
            let s = sub(c, &["status"]);
            about(s, "Show whether a server is running");
            arg(s, "json", "Print JSON");
        }
        let m = sub(c, &["mods"]);
        about(m, "Manage mods of a server (Modrinth)");
        about(sub(m, &["list"]), "List installed mod jars");
        {
            let s = sub(m, &["search"]);
            about(s, "Search Modrinth for this server's version and loader");
            arg(s, "limit", "Maximum number of results");
        }
        about(
            sub(m, &["add"]),
            "Download a mod by project slug (e.g. `jei`) into mods/",
        );
        about(
            sub(m, &["add-file"]),
            "Copy a locally downloaded .jar into mods/",
        );
        about(
            sub(m, &["add-folder"]),
            "Copy every .jar from a folder into mods/, skipping duplicates",
        );
        about(sub(m, &["remove"]), "Delete a mod jar by file name");
        about(
            sub(m, &["dir"]),
            "Print the server's mods folder (drop manual jars here)",
        );
        content_subcommands(
            c,
            "resourcepacks",
            "Manage resource packs of a server (Modrinth, local .zip, active pack)",
            "List installed resource pack files",
            "Search Modrinth for this server's version",
            "Download a resource pack by slug into resourcepacks/",
            "Copy a locally downloaded .zip into resourcepacks/",
            "Copy every .zip from a folder into resourcepacks/, skipping duplicates",
            "Delete a resource pack file by name",
            "Print the server's resourcepacks folder (drop manual zips here)",
        );
        {
            let rp = sub(c, &["resourcepacks"]);
            let s = sub(rp, &["use"]);
            about(
                s,
                "Advertise a local pack to joining players (writes server.properties)",
            );
            arg(s, "file", "File name inside resourcepacks/");
            arg(
                s,
                "url",
                "Public http(s) URL clients can download the pack from",
            );
            arg(
                s,
                "require",
                "Kick clients that decline the pack (require-resource-pack)",
            );
            about(sub(rp, &["off"]), "Stop advertising a resource pack");
            let s = sub(rp, &["status"]);
            about(s, "Show the pack currently advertised in server.properties");
            arg(s, "json", "Print JSON");
        }
    }
    {
        let c = sub(&mut cmd, &["net"]);
        about(c, "ZeroTier friends network diagnostics and helper actions");
        {
            let s = sub(c, &["status"]);
            about(
                s,
                "Show ZeroTier, selected network and Runa firewall status",
            );
            arg(s, "json", "Print JSON");
        }
        {
            let s = sub(c, &["join"]);
            about(s, "Join a ZeroTier network (16 hex chars) via the helper");
            arg(s, "network", "ZeroTier network ID");
        }
        {
            let s = sub(c, &["prepare"]);
            about(
                s,
                "Prepare a PRIVATE network and Runa's firewall rules via the helper",
            );
            arg(
                s,
                "network",
                "ZeroTier network ID (default: selected in config)",
            );
            arg(
                s,
                "port",
                "Minecraft TCP port (default: config zerotierPort)",
            );
        }
        {
            let s = sub(c, &["update-port"]);
            about(s, "Update the open Minecraft port in Runa's firewall rules");
            arg(s, "port", "Minecraft TCP port");
        }
        about(
            sub(c, &["unprepare"]),
            "Remove Runa's firewall rules (nftables, firewalld, ufw, iptables) without restoring ZeroTier flags",
        );
        about(
            sub(c, &["reset"]),
            "Remove Runa's firewall rules and restore ZeroTier flags Runa changed",
        );
        about(
            sub(c, &["access"]),
            "Grant the user read access to ZeroTier's authtoken.secret (root, polkit)",
        );
    }
    {
        let c = sub(&mut cmd, &["help"]);
        about(
            c,
            "Show all commands and flags, or help for one command (e.g. `runa help instance mods`)",
        );
        arg(c, "command", "Command path, e.g. `instance mods`");
    }
    cmd
}

fn help_cmd(path: &[String]) -> Result<()> {
    let mut root = localized_cli();
    root.build();
    let path: Vec<String> = if path.first().is_some_and(|p| is_short_cluster(p)) {
        expand_short_args(path.to_vec())?
            .into_iter()
            .filter(|arg| !arg.starts_with('-'))
            .collect()
    } else {
        path.to_vec()
    };
    if path.is_empty() {
        let mut lines = vec![
            tf(
                "Runa {0} — offline Minecraft launcher",
                &[&runa_core::VERSION],
            ),
            tr("Usage: runa <command> [options]   |   runa -<X>[flags] [args]").to_string(),
            tr("Details: runa help <command> (e.g. runa help instance mods, runa help -S)")
                .to_string(),
            tr("Commands:").to_string(),
        ];
        collect_short_help(&mut root, "", &mut lines);
        lines.push(String::new());
        lines.push(tr("Pacman-style short commands:").to_string());
        lines.extend(
            [
                "  runa -I                          help (alias info)",
                "  runa -V[solj]                    versions (s snapshots, o old, l latest, j json)",
                "  runa -X[j] <version>             inspect",
                "  runa -S[dn] <version>            install (d dry-run, n no-assets; -r root, -p jobs)",
                "  runa -L[dn] <version>            launch (-u user, -r root, -p jobs)",
                "  runa -N[dn] <mc>                 neoforge (-l loader, -u user, -r root, -p jobs)",
                "  runa -C[j]                       config (add s <key> <value> or p)",
                "  runa -B[lj]                      list builds",
                "  runa -Bn <name> -v <mc> [-l loader]   new build",
                "  runa -Bi[j] <name>               build info",
                "  runa -Br[y] <name>               remove build",
                "  runa -Bp[dn] <name>              launch build",
                "  runa -Bm[l|s|a|f|F|r|d] <name>  build mods (F folder import)",
                "  runa -Z[sj]                      net status (s status, j json)",
                "  runa -Zj <network>               net join",
                "  runa -Zp [-n network] [-p port]  net prepare",
                "  runa -Zu -p <port>               net update-port",
                "  runa -Zo                         net unprepare (remove firewall rules)",
                "  runa -Zr                         net reset",
                "  runa -Za                         net access (grant authtoken read access)",
            ]
            .into_iter()
            .map(tr)
            .map(String::from),
        );
        lines.push(tr("Global flags: -h, --help   --version").to_string());
        return Ok(print_lines(lines)?);
    }
    let Some(target) = find_command_mut(&mut root, &path) else {
        anyhow::bail!("{}", tf("unknown command: {0}", &[&path.join(" ")]));
    };
    let text = target.render_long_help().to_string();
    Ok(print_lines(text.lines())?)
}

fn is_short_cluster(arg: &str) -> bool {
    let Some(rest) = arg.strip_prefix('-') else {
        return false;
    };
    let mut chars = rest.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_alphabetic())
}

fn push_mod_flags(
    mods: &str,
    allowed: &[(char, &'static str)],
    context: &str,
    out: &mut Vec<String>,
) -> Result<()> {
    for ch in mods.chars() {
        match allowed.iter().find(|(c, _)| *c == ch) {
            Some((_, flag)) => out.push((*flag).to_string()),
            None => anyhow::bail!(
                "{}",
                tf("unknown short flag '-{0}' for {1}", &[&ch, &context])
            ),
        }
    }
    Ok(())
}

fn expand_short_args(args: Vec<String>) -> Result<Vec<String>> {
    let Some(first) = args.first().cloned() else {
        return Ok(args);
    };
    if !is_short_cluster(&first) {
        return Ok(args);
    }
    let mut tail: Vec<String> = args.into_iter().skip(1).collect();
    let rest = &first[1..];
    let (primary, mods) = rest.split_at(1);
    let mut out: Vec<String> = Vec::new();
    match primary {
        "I" => {
            if !mods.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&mods, &"info"])
                );
            }
            out.push("info".to_string());
        }
        "V" => {
            out.push("versions".to_string());
            push_mod_flags(
                mods,
                &[
                    ('s', "--snapshots"),
                    ('o', "--old"),
                    ('l', "--latest"),
                    ('j', "--json"),
                ],
                "versions",
                &mut out,
            )?;
        }
        "X" => {
            out.push("inspect".to_string());
            push_mod_flags(mods, &[('j', "--json")], "inspect", &mut out)?;
        }
        "S" => {
            out.push("install".to_string());
            push_mod_flags(
                mods,
                &[('d', "--dry-run"), ('n', "--no-assets")],
                "install",
                &mut out,
            )?;
        }
        "L" => {
            out.push("launch".to_string());
            push_mod_flags(
                mods,
                &[('d', "--dry-run"), ('n', "--no-assets")],
                "launch",
                &mut out,
            )?;
        }
        "N" => {
            out.push("neoforge".to_string());
            push_mod_flags(
                mods,
                &[('d', "--dry-run"), ('n', "--no-assets")],
                "neoforge",
                &mut out,
            )?;
        }
        "C" => {
            out.push("config".to_string());
            for ch in mods.chars() {
                match ch {
                    's' => out.push("set".to_string()),
                    'p' => out.push("path".to_string()),
                    'j' => out.push("--json".to_string()),
                    _ => anyhow::bail!(
                        "{}",
                        tf("unknown short flag '-{0}' for {1}", &[&ch, &"config"])
                    ),
                }
            }
        }
        "B" => {
            expand_builds(mods, &mut out)?;
            // `runa -Bm <name> <action> ...` keeps the build name before the action.
            if mods.starts_with('m') && !tail.is_empty() {
                let name = tail.remove(0);
                out.insert(2, name);
            }
        }
        "Z" => expand_net(mods, &mut out)?,
        _ => anyhow::bail!("{}", tf("unknown short command '-{0}'", &[&primary])),
    }
    out.extend(tail);
    Ok(out)
}

fn expand_builds(mods: &str, out: &mut Vec<String>) -> Result<()> {
    out.push("instance".to_string());
    let mut chars = mods.chars();
    match chars.next() {
        None | Some('l') => {
            out.push("list".to_string());
            let tail: String = chars.collect();
            push_mod_flags(&tail, &[('j', "--json")], "builds list", out)?;
        }
        Some('n') => {
            out.push("new".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&tail, &"builds new"])
                );
            }
        }
        Some('i') => {
            out.push("info".to_string());
            let tail: String = chars.collect();
            push_mod_flags(&tail, &[('j', "--json")], "builds info", out)?;
        }
        Some('r') => {
            out.push("remove".to_string());
            let tail: String = chars.collect();
            push_mod_flags(&tail, &[('y', "--yes")], "builds remove", out)?;
        }
        Some('p') => {
            out.push("launch".to_string());
            let tail: String = chars.collect();
            push_mod_flags(
                &tail,
                &[('d', "--dry-run"), ('n', "--no-assets")],
                "builds launch",
                out,
            )?;
        }
        Some('m') => {
            out.push("mods".to_string());
            match chars.next() {
                None | Some('l') => out.push("list".to_string()),
                Some('s') => out.push("search".to_string()),
                Some('a') => out.push("add".to_string()),
                Some('f') => out.push("add-file".to_string()),
                Some('F') => out.push("add-folder".to_string()),
                Some('r') => out.push("remove".to_string()),
                Some('d') => out.push("dir".to_string()),
                Some(ch) => anyhow::bail!("{}", tf("unknown build mods action '-Bm{0}'", &[&ch])),
            }
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&tail, &"build mods"])
                );
            }
        }
        Some(ch) => anyhow::bail!("{}", tf("unknown build action '-B{0}'", &[&ch])),
    }
    Ok(())
}

fn expand_net(mods: &str, out: &mut Vec<String>) -> Result<()> {
    out.push("net".to_string());
    let mut chars = mods.chars();
    match chars.next() {
        None => out.push("status".to_string()),
        Some('s') => {
            out.push("status".to_string());
            let tail: String = chars.collect();
            push_mod_flags(&tail, &[('j', "--json")], "net status", out)?;
        }
        Some('j') => {
            out.push("join".to_string());
            out.push("--network".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&tail, &"net join"])
                );
            }
        }
        Some('p') => {
            out.push("prepare".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf(
                        "unknown short flag '-{0}' for {1}",
                        &[&tail, &"net prepare"]
                    )
                );
            }
        }
        Some('u') => {
            out.push("update-port".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf(
                        "unknown short flag '-{0}' for {1}",
                        &[&tail, &"net update-port"]
                    )
                );
            }
        }
        Some('o') => {
            out.push("unprepare".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf(
                        "unknown short flag '-{0}' for {1}",
                        &[&tail, &"net unprepare"]
                    )
                );
            }
        }
        Some('r') => {
            out.push("reset".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&tail, &"net reset"])
                );
            }
        }
        Some('a') => {
            out.push("access".to_string());
            let tail: String = chars.collect();
            if !tail.is_empty() {
                anyhow::bail!(
                    "{}",
                    tf("unknown short flag '-{0}' for {1}", &[&tail, &"net access"])
                );
            }
        }
        Some(ch) => anyhow::bail!("{}", tf("unknown net action '-Z{0}'", &[&ch])),
    }
    Ok(())
}

fn find_command_mut<'a>(
    cmd: &'a mut clap::Command,
    path: &[String],
) -> Option<&'a mut clap::Command> {
    let mut current = cmd;
    for name in path {
        current = current.find_subcommand_mut(name)?;
    }
    Some(current)
}

fn collect_short_help(cmd: &mut clap::Command, path: &str, lines: &mut Vec<String>) {
    let own = args_spec(cmd);
    let names: Vec<String> = cmd
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set() && sub.get_name() != "help")
        .map(|sub| sub.get_name().to_string())
        .collect();
    if !path.is_empty() && (!own.is_empty() || names.is_empty()) {
        if names.is_empty() {
            lines.push(format!("  runa {path}{own}"));
        } else {
            lines.push(format!("  runa {path}{own} <command>"));
        }
    }
    for name in names {
        let sub_path = if path.is_empty() {
            name.clone()
        } else {
            format!("{path}{own} {name}")
        };
        if let Some(sub) = cmd.find_subcommand_mut(&name) {
            collect_short_help(sub, &sub_path, lines);
        }
    }
}

fn args_spec(cmd: &clap::Command) -> String {
    let mut out = String::new();
    for arg in cmd.get_arguments() {
        let action = arg.get_action();
        if matches!(
            action,
            clap::builder::ArgAction::Help | clap::builder::ArgAction::Version
        ) {
            continue;
        }
        if arg.is_positional() {
            let name = arg.get_id().as_str();
            let part = if arg.is_required_set() {
                format!(" <{name}>")
            } else {
                format!(" [{name}]")
            };
            out.push_str(&part);
        } else if let Some(long) = arg.get_long() {
            let flag = matches!(
                action,
                clap::builder::ArgAction::SetTrue | clap::builder::ArgAction::Count
            );
            let part = if flag {
                format!(" [--{long}]")
            } else if let Some(value) = arg.get_value_names().and_then(|v| v.first()) {
                if arg.is_required_set() {
                    format!(" --{long} <{value}>")
                } else {
                    format!(" [--{long} <{value}>]")
                }
            } else {
                format!(" [--{long}]")
            };
            out.push_str(&part);
        }
    }
    out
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
                tf("latest release:  {0}", &[&manifest.latest.release]),
                tf("latest snapshot: {0}", &[&manifest.latest.snapshot]),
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
    let entry = manifest.find(version_id).ok_or_else(|| {
        anyhow::anyhow!(
            "{}",
            tf("version '{0}' not found in manifest", &[&version_id])
        )
    })?;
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
            tf(
                "{0} (major {1})",
                &[
                    &java.component.as_deref().unwrap_or("?"),
                    &java.major_version,
                ],
            )
        })
        .unwrap_or_else(|| tr("unspecified").to_string());

    let assets = version
        .asset_index
        .as_ref()
        .map(|index| index.id.as_str())
        .unwrap_or("-");

    let client_jar = version
        .downloads
        .as_ref()
        .and_then(|downloads| downloads.client.as_ref())
        .map(|client| tf("{0} ({1} bytes)", &[&short_sha(&client.sha1), &client.size]))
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
        tf("version:     {0}", &[&version.id]),
        tf("type:        {0}", &[&version.kind]),
        tf("main class:  {0}", &[&version.main_class]),
        tf("java:        {0}", &[&java]),
        tf("assets:      {0}", &[&assets]),
        tf("client jar:  {0}", &[&client_jar]),
        tf("platform:    {0} / {1}", &[&env.os_name, &env.os_arch]),
        tf(
            "libraries:   {0} total, {1} for platform, {2} natives",
            &[&version.libraries.len(), &allowed.len(), &natives],
        ),
    ];

    if let Some(parent) = &version.inherits_from {
        lines.push(tf("inherits:    {0}", &[parent]));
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
        tf("version:   {0}", &[&plan.version.id]),
        tf(
            "downloads: {0} files, ~{1} MiB",
            &[&plan.tasks.len(), &(total / 1024 / 1024)],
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
        "{}",
        tf(
            "installed {0} into {1}",
            &[&plan.version.id, &paths.root().display()]
        )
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
    let paths = resolve_root(root);
    let user = resolve_user(user);
    let config = Config::load();
    let name = format!("vanilla-{version}");
    let build = if Instance::exists(&paths, &name) {
        Instance::load(&paths, &name)?
    } else {
        Instance::create(&paths, &name, &version, Loader::Vanilla)?
    };
    launch_build(
        &paths,
        build,
        &user,
        jobs,
        !no_assets && config.with_assets,
        dry_run,
    )
    .await
}

async fn launch_build(
    paths: &RootPaths,
    mut build: Instance,
    user: &str,
    jobs: usize,
    with_assets: bool,
    dry_run: bool,
) -> Result<()> {
    let client = http::client()?;
    let plan = build.plan(&client, paths, with_assets, jobs).await?;
    let java = ensure_runtime(&client, paths, &plan.version, jobs).await?;
    let instance_dir = build.dir(paths);
    let settings = Config::load().launch_settings();

    if dry_run {
        let command = prepare_command_with(&plan, paths, java, user, instance_dir, &settings)?;
        let lines = std::iter::once(command.program.display().to_string())
            .chain(command.args.iter().cloned());
        print_lines(lines)?;
        return Ok(());
    }

    install_with_progress(&client, &plan, jobs).await?;
    tokio::fs::create_dir_all(&instance_dir).await?;
    extract_natives(&plan.natives_dir, &plan.natives)?;
    warn_if_narrator_unavailable(&plan.version);

    let command = prepare_command_with(&plan, paths, java, user, instance_dir.clone(), &settings)?;

    println!(
        "{}",
        tf(
            "launching build {0} ({1}) into {2}",
            &[
                &build.name,
                &build.resolved_version(),
                &instance_dir.display()
            ]
        )
    );
    let log = paths.logs_dir().join(format!("{}.log", build.name));
    let code = launch(&command, &log).await?;
    println!("{}", tf("Minecraft exited with code {0}", &[&code]));

    Ok(())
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
    let paths = resolve_root(root);
    let user = resolve_user(user);
    let config = Config::load();
    let name = format!("neoforge-{mc}");
    let build = if Instance::exists(&paths, &name) {
        let mut existing = Instance::load(&paths, &name)?;
        if let Some(loader) = loader
            && existing.loader_version.as_deref() != Some(loader.as_str())
        {
            existing.loader_version = Some(loader);
            existing.save(&paths)?;
        }
        existing
    } else {
        let mut build = Instance::create(&paths, &name, &mc, Loader::NeoForge)?;
        build.loader_version = loader;
        build.save(&paths)?;
        build
    };
    launch_build(
        &paths,
        build,
        &user,
        jobs,
        !no_assets && config.with_assets,
        dry_run,
    )
    .await
}

async fn install_with_progress(client: &Client, plan: &InstallPlan, jobs: usize) -> Result<()> {
    let bar = ProgressBar::new(plan.tasks.len() as u64);
    bar.set_style(ProgressStyle::with_template("{bar:40} {pos}/{len} {msg}")?);
    bar.set_message(tr("downloading"));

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
                println!(
                    "{}",
                    tf("config: {0}", &[&runa_core::paths::config_file().display()])
                );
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
                    "{}",
                    tr("no builds yet — create one with: runa instance new <name> --version <mc>")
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
            if loader_version.is_some() && loader != Loader::NeoForge {
                anyhow::bail!("{}", tr("--loader-version only applies to neoforge builds"));
            }
            let mut build = Instance::create(&paths, &name, &version, loader)?;
            if let Some(loader_version) = loader_version {
                build.loader_version = Some(loader_version);
                build.save(&paths)?;
            }
            println!(
                "{}",
                tf(
                    "created build {0} ({1}, {2}) at {3}",
                    &[
                        &build.name,
                        &build.version,
                        &build.loader.as_str(),
                        &build.dir(&paths).display()
                    ]
                )
            );
        }
        InstanceAction::Info { name, json } => {
            let build = Instance::load(&paths, &name)?;
            if json {
                print_json(&serde_json::json!(build))?;
            } else {
                println!("{}", tf("build:    {0}", &[&build.name]));
                println!("{}", tf("version:  {0}", &[&build.version]));
                println!("{}", tf("loader:   {0}", &[&build.loader.as_str()]));
                if let Some(loader) = &build.loader_version {
                    println!("{}", tf("loader v: {0}", &[loader]));
                }
                println!("{}", tf("folder:   {0}", &[&build.dir(&paths).display()]));
                println!(
                    "{}",
                    tf("mods:     {0}", &[&build.mods_dir(&paths).display()])
                );
            }
        }
        InstanceAction::Remove { name, yes } => {
            if !yes {
                anyhow::bail!(
                    "{}",
                    tf(
                        "refusing to delete {0} without --yes (worlds and mods are lost)",
                        &[&name]
                    )
                );
            }
            Instance::remove(&paths, &name)?;
            println!("{}", tf("removed build {0}", &[&name]));
        }
        InstanceAction::Mods { name, action } => {
            let build = Instance::load(&paths, &name)?;
            content_cmd(ContentKind::Mod, &build, &paths, action).await?;
        }
        InstanceAction::Resourcepacks { name, action } => {
            let build = Instance::load(&paths, &name)?;
            content_cmd(ContentKind::ResourcePack, &build, &paths, action).await?;
        }
        InstanceAction::Shaders { name, action } => {
            let build = Instance::load(&paths, &name)?;
            content_cmd(ContentKind::Shader, &build, &paths, action).await?;
        }
        InstanceAction::Launch {
            name,
            user,
            no_assets,
            jobs,
            dry_run,
        } => {
            let build = Instance::load(&paths, &name)?;
            let user = resolve_user(user);
            let jobs = jobs.unwrap_or(config.jobs);
            let with_assets = !no_assets && config.with_assets;
            launch_build(&paths, build, &user, jobs, with_assets, dry_run).await?;
        }
    }

    Ok(())
}

fn server_json(server: &Server) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(server.snapshot()?)?)
}

fn prepare_net_for_port(server: &Server, port: u16) -> Result<()> {
    let response = runa_core::server::prepare_server_network(server, None, Some(port))?;
    print_helper_message(
        &response,
        &tf("Preparing Runa firewall for TCP {0}", &[&port]),
    );
    Ok(())
}

async fn server_cmd(action: ServerAction) -> Result<()> {
    let config = Config::load();
    let paths = RootPaths::new(config.data_root());

    match action {
        ServerAction::List { json } => {
            let servers = Server::list(&paths)?;
            if json {
                let mut entries = Vec::new();
                for server in &servers {
                    entries.push(server_json(server)?);
                }
                print_json(&serde_json::json!(entries))?;
            } else if servers.is_empty() {
                println!(
                    "{}",
                    tr("no servers yet — create one with: runa server new <name> --version <mc>")
                );
            } else {
                for server in servers {
                    let status = server.status()?;
                    let port = server.effective_port()?;
                    let loader = match server.loader {
                        Loader::Vanilla => "vanilla".to_string(),
                        Loader::NeoForge => match &server.loader_version {
                            Some(version) => format!("neoforge {version}"),
                            None => "neoforge".to_string(),
                        },
                    };
                    println!(
                        "{:<20} {:<10} {:<22} {:<6} {:<8} {}",
                        server.name,
                        server.version,
                        loader,
                        port,
                        if status.running { "running" } else { "stopped" },
                        server.folder()?.display()
                    );
                }
            }
        }
        ServerAction::New {
            name,
            version,
            loader,
            loader_version,
            port,
            memory,
            no_install,
        } => {
            let loader = Loader::parse(&loader)?;
            if loader_version.is_some() && loader != Loader::NeoForge {
                anyhow::bail!(
                    "{}",
                    tr("--loader-version only applies to neoforge servers")
                );
            }
            let accept_eula = ask_accept_eula();
            let options = ServerOptions {
                version,
                loader,
                loader_version,
                port,
                memory_mb: memory,
                accept_eula,
            };
            let mut server = Server::create(&paths, &name, &options)?;
            println!(
                "{}",
                tf(
                    "created server {0} ({1}, {2}) at {3}",
                    &[
                        &server.name,
                        &server.version,
                        &server.loader.as_str(),
                        &server.folder()?.display()
                    ]
                )
            );
            if !options.accept_eula {
                println!(
                    "{}",
                    tr(
                        "note: eula.txt was not created — set eula=true later to accept the Minecraft EULA"
                    )
                );
            }
            if !no_install {
                let client = http::client()?;
                let command = server.prepare(&client, &paths, config.jobs).await?;
                println!(
                    "{}",
                    tf(
                        "installed {0} server files in {1} (java {2})",
                        &[
                            &server.version,
                            &server.folder()?.display(),
                            &command.program.display()
                        ]
                    )
                );
            }
        }
        ServerAction::Import {
            name,
            path,
            version,
            loader,
            loader_version,
            port,
            memory,
        } => {
            let loader = loader.map(|raw| Loader::parse(&raw)).transpose()?;
            let overrides = ImportOptions {
                version,
                loader,
                loader_version,
                port,
                memory_mb: memory,
            };
            let server = Server::import(&paths, &name, &path, &overrides)?;
            println!(
                "{}",
                tf(
                    "imported server {0} ({1}, {2}, port {3}) at {4}",
                    &[
                        &server.name,
                        &server.version,
                        &server.loader.as_str(),
                        &server.effective_port()?,
                        &server.folder()?.display()
                    ]
                )
            );
        }
        ServerAction::Info { name, json } => {
            let server = Server::load(&paths, &name)?;
            if json {
                print_json(&server_json(&server)?)?;
            } else {
                let port = server.effective_port()?;
                let folder = server.folder()?.to_path_buf();
                println!("{}", tf("server:   {0}", &[&server.name]));
                println!("{}", tf("version:  {0}", &[&server.version]));
                println!("{}", tf("loader:   {0}", &[&server.loader.as_str()]));
                if let Some(loader) = &server.loader_version {
                    println!("{}", tf("loader v: {0}", &[loader]));
                }
                println!("{}", tf("port:     {0}", &[&port]));
                println!("{}", tf("memory:   {0} MiB", &[&server.memory_mb]));
                println!("{}", tf("folder:   {0}", &[&folder.display()]));
                println!("{}", tf("mods:     {0}", &[&server.mods_dir()?.display()]));
                let eula = if server.eula_accepted()? {
                    "accepted"
                } else {
                    "not accepted"
                };
                println!("{}", tf("eula:     {0}", &[&eula]));
                let state = if server.status()?.running {
                    "running"
                } else {
                    "stopped"
                };
                println!("{}", tf("state:    {0}", &[&state]));
            }
        }
        ServerAction::Remove { name, yes, files } => {
            if !yes {
                anyhow::bail!(
                    "{}",
                    tf(
                        "refusing to remove server {0} without --yes (worlds and mods may be lost with --files)",
                        &[&name]
                    )
                );
            }
            let folder = Server::remove(&paths, &name, files)?;
            if files {
                println!(
                    "{}",
                    tf(
                        "removed server {0} and deleted {1}",
                        &[&name, &folder.display()]
                    )
                );
            } else {
                println!(
                    "{}",
                    tf(
                        "removed server {0} from Runa (files kept in {1})",
                        &[&name, &folder.display()]
                    )
                );
            }
        }
        ServerAction::Wipe { name, yes, json } => {
            if !yes {
                anyhow::bail!(
                    "{}",
                    tf(
                        "refusing to wipe server {0} without --yes (all worlds will be deleted)",
                        &[&name]
                    )
                );
            }
            let server = Server::load(&paths, &name)?;
            let result = server.wipe_worlds()?;
            if json {
                let value = serde_json::json!({
                    "server": server.name,
                    "removed": result.removed,
                    "freedBytes": result.freed_bytes,
                });
                print_json(&value)?;
            } else if result.removed.is_empty() {
                println!("{}", tf("no worlds found on server {0}", &[&server.name]));
            } else {
                println!(
                    "{}",
                    tf(
                        "wiped worlds of server {0}: {1} folder(s) removed, {2} freed",
                        &[
                            &server.name,
                            &result.removed.len(),
                            &runa_core::server::format_bytes(result.freed_bytes)
                        ]
                    )
                );
            }
        }
        ServerAction::Net {
            name,
            port,
            network,
            remove,
            json,
        } => {
            let server = Server::load(&paths, &name)?;
            if remove {
                let response = runa_core::server::unprepare_server_network()?;
                if json {
                    print_json(&serde_json::to_value(&response)?)?;
                } else {
                    print_helper_message(&response, tr("Removing Runa firewall rules"));
                }
                return Ok(());
            }
            let display_port = match port {
                Some(port) => net::validate_port(port)?,
                None => server.effective_port()?,
            };
            let response = runa_core::server::prepare_server_network(&server, network, port)?;
            if json {
                print_json(&serde_json::to_value(&response)?)?;
            } else {
                print_helper_message(
                    &response,
                    &tf("Preparing Runa firewall for TCP {0}", &[&display_port]),
                );
            }
        }
        ServerAction::Start {
            name,
            memory,
            detach,
            net,
        } => {
            let mut server = Server::load(&paths, &name)?;
            if let Some(memory) = memory {
                server.memory_mb = memory;
                server.save()?;
            }
            if server.reconcile_hosted_resource_pack()?.is_some() {
                eprintln!(
                    "{}",
                    tf(
                        "Resource pack host is not running; resource pack disabled on server {0}",
                        &[&server.name]
                    )
                );
            }
            let port = server.effective_port()?;
            let mut cfg = Config::load();
            if net {
                prepare_net_for_port(&server, port)?;
                cfg.zerotier_port = port;
                cfg.save()?;
            } else if cfg.zerotier_port != port {
                eprintln!(
                    "{}",
                    tf(
                        "warning: server port {0} differs from Runa network port {1}; use `runa server start {2} --net` or update the rule",
                        &[&port, &cfg.zerotier_port, &name]
                    )
                );
            }

            let client = http::client()?;
            let command = server.prepare(&client, &paths, cfg.jobs).await?;
            if detach {
                let log_path = server.log_path()?;
                let start_offset = std::fs::metadata(&log_path)
                    .map(|metadata| metadata.len())
                    .unwrap_or(0);
                let pid = server.spawn_detached(&command)?;
                if let Err(error) = spawn_port_watcher(&server, pid, start_offset) {
                    eprintln!(
                        "{}",
                        tf(
                            "warning: failed to start server port watcher: {0}",
                            &[&format!("{error:#}")]
                        )
                    );
                }
                println!(
                    "{}",
                    tf(
                        "started server {0} in background (pid {1})",
                        &[&server.name, &pid]
                    )
                );
                println!("{}", tf("log: {0}", &[&server.log_path()?.display()]));
                println!("{}", tf("stop with: runa server stop {0}", &[&server.name]));
            } else {
                println!(
                    "{}",
                    tf(
                        "starting server {0} on port {1} (Ctrl+C or `stop` in console to stop)",
                        &[&server.name, &port]
                    )
                );
                let code = server.run_foreground(&command).await?;
                if code != 0 {
                    anyhow::bail!(
                        "{}",
                        tf("server {0} exited with code {1}", &[&server.name, &code])
                    );
                }
                println!("{}", tf("server {0} stopped", &[&server.name]));
            }
        }
        ServerAction::Stop { name } => {
            let server = Server::load(&paths, &name)?;
            let result = server.stop(DEFAULT_STOP_TIMEOUT).await?;
            if result.forced {
                eprintln!(
                    "{}",
                    tf(
                        "warning: server {0} did not stop within {1}s and was killed (pid {2})",
                        &[&server.name, &DEFAULT_STOP_TIMEOUT.as_secs(), &result.pid]
                    )
                );
            }
            println!(
                "{}",
                tf("stopped server {0} (pid {1})", &[&server.name, &result.pid])
            );
        }
        ServerAction::Status { name, json } => {
            let server = Server::load(&paths, &name)?;
            if json {
                print_json(&server_json(&server)?)?;
            } else {
                let status = server.status()?;
                let port = server.effective_port()?;
                println!("{}", tf("server: {0}", &[&server.name]));
                let state = if status.running { "running" } else { "stopped" };
                println!("{}", tf("state:  {0}", &[&state]));
                if let Some(pid) = status.pid {
                    println!("{}", tf("pid:    {0}", &[&pid]));
                }
                if status.stale_pid {
                    println!("{}", tr("stale PID file (process is gone)"));
                }
                println!("{}", tf("port:   {0}", &[&port]));
                println!("{}", tf("folder: {0}", &[&server.folder()?.display()]));
            }
        }
        ServerAction::Mods { name, action } => {
            let server = Server::load(&paths, &name)?;
            server_mods(&paths, &server, action).await?;
        }
        ServerAction::Resourcepacks { name, action } => {
            let mut server = Server::load(&paths, &name)?;
            server_resourcepacks(&mut server, action).await?;
        }
        ServerAction::Watch { name, pid, offset } => {
            let server = Server::load(&paths, &name)?;
            server.watch_runtime_port(pid, offset).await?;
        }
    }
    Ok(())
}

fn spawn_port_watcher(server: &Server, pid: u32, offset: u64) -> Result<()> {
    let exe = std::env::current_exe().context("locate runa executable")?;
    let log_path = server.folder()?.join("logs").join("runa-port-watch.log");
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .with_context(|| format!("open {}", log_path.display()))?;
    let log_err = log
        .try_clone()
        .with_context(|| format!("clone {}", log_path.display()))?;
    std::process::Command::new(exe)
        .arg("server")
        .arg("watch")
        .arg(&server.name)
        .arg("--pid")
        .arg(pid.to_string())
        .arg("--offset")
        .arg(offset.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::from(log))
        .stderr(std::process::Stdio::from(log_err))
        .spawn()
        .context("spawn server port watcher")?;
    Ok(())
}

fn ask_accept_eula() -> bool {
    print!("{}", tr("You accept Minecraft EULA? [y/n]: "));
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes" | "д" | "да"
    )
}

async fn content_cmd(
    kind: ContentKind,
    build: &Instance,
    root: &RootPaths,
    action: ContentAction,
) -> Result<()> {
    let dir = build.dir(root).join(kind.folder());
    content_action(
        kind,
        &build.name,
        &build.version,
        build.loader,
        &dir,
        action,
    )
    .await
}

fn report_folder_import(
    kind: ContentKind,
    dir: &Path,
    source: &Path,
    import: &content::FolderImport,
) {
    println!(
        "{}",
        tf(
            "added {0} {1} from {2} -> {3}",
            &[
                &import.added().to_string(),
                &kind.label(),
                &source.display(),
                &dir.display()
            ]
        )
    );
    for (from, to) in &import.renamed {
        println!(
            "{}",
            tf("renamed {0} -> {1} (name already taken)", &[from, to])
        );
    }
    if !import.duplicates.is_empty() {
        println!(
            "{}",
            tf(
                "skipped {0} duplicate(s): {1}",
                &[
                    &import.duplicates.len().to_string(),
                    &import.duplicates.join(", ")
                ]
            )
        );
    }
    if !import.ignored.is_empty() {
        println!(
            "{}",
            tf(
                "ignored {0} file(s) that are not {1}",
                &[&import.ignored.len().to_string(), &kind.label()]
            )
        );
    }
}

async fn content_action(
    kind: ContentKind,
    owner: &str,
    version: &str,
    loader: Loader,
    dir: &Path,
    action: ContentAction,
) -> Result<()> {
    let client = http::client()?;
    match action {
        ContentAction::List => {
            let files = content::list(kind, dir)?;
            if files.is_empty() {
                println!("{}", tf("no {0} in {1}", &[&kind.label(), &owner]));
            } else {
                for file in files {
                    println!("{file}");
                }
            }
        }
        ContentAction::Search { query, limit } => {
            let hits = content::search(kind, &client, &query, version, loader, limit).await?;
            if hits.is_empty() {
                println!("{}", tf("nothing found for \"{0}\"", &[&query]));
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
        ContentAction::Add { project } => {
            let installed = content::install(kind, &client, version, loader, dir, &project).await?;
            println!(
                "{}",
                tf(
                    "added {0} {1} -> {2}",
                    &[
                        &installed.name,
                        &installed.version,
                        &installed.path.display()
                    ]
                )
            );
        }
        ContentAction::AddFile { path } => {
            let file = content::install_file(kind, loader, dir, &path)?;
            println!(
                "{}",
                tf(
                    "added {0} -> {1}",
                    &[&path.display(), &dir.join(&file).display()]
                )
            );
        }
        ContentAction::AddFolder { path } => {
            let import = content::install_folder(kind, loader, dir, &path)?;
            report_folder_import(kind, dir, &path, &import);
        }
        ContentAction::Remove { file } => {
            content::remove(dir, &file)?;
            println!("{}", tf("removed {0}", &[&file]));
        }
        ContentAction::Dir => {
            println!("{}", dir.display());
        }
    }
    Ok(())
}

async fn server_mods(_paths: &RootPaths, server: &Server, action: ContentAction) -> Result<()> {
    let dir = server.mods_dir()?;
    content_action(
        ContentKind::Mod,
        &server.name,
        &server.version,
        server.loader,
        &dir,
        action,
    )
    .await
}

async fn server_resourcepacks(server: &mut Server, action: ResourcePackAction) -> Result<()> {
    let dir = server.resourcepacks_dir()?;
    let client = http::client()?;
    match action {
        ResourcePackAction::List => {
            let files = content::list(ContentKind::ResourcePack, &dir)?;
            if files.is_empty() {
                println!(
                    "{}",
                    tf(
                        "no {0} in {1}",
                        &[&ContentKind::ResourcePack.label(), &server.name]
                    )
                );
            } else {
                for file in files {
                    println!("{file}");
                }
            }
        }
        ResourcePackAction::Search { query, limit } => {
            let hits = content::search(
                ContentKind::ResourcePack,
                &client,
                &query,
                &server.version,
                server.loader,
                limit,
            )
            .await?;
            if hits.is_empty() {
                println!("{}", tf("nothing found for \"{0}\"", &[&query]));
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
        ResourcePackAction::Add { project } => {
            let installed = content::install(
                ContentKind::ResourcePack,
                &client,
                &server.version,
                server.loader,
                &dir,
                &project,
            )
            .await?;
            println!(
                "{}",
                tf(
                    "added {0} {1} -> {2}",
                    &[
                        &installed.name,
                        &installed.version,
                        &installed.path.display()
                    ]
                )
            );
        }
        ResourcePackAction::AddFile { path } => {
            let file =
                content::install_file(ContentKind::ResourcePack, server.loader, &dir, &path)?;
            println!(
                "{}",
                tf(
                    "added {0} -> {1}",
                    &[&path.display(), &dir.join(&file).display()]
                )
            );
        }
        ResourcePackAction::AddFolder { path } => {
            let import =
                content::install_folder(ContentKind::ResourcePack, server.loader, &dir, &path)?;
            report_folder_import(ContentKind::ResourcePack, &dir, &path, &import);
        }
        ResourcePackAction::Remove { file } => {
            content::remove(&dir, &file)?;
            println!("{}", tf("removed {0}", &[&file]));
        }
        ResourcePackAction::Dir => {
            println!("{}", dir.display());
        }
        ResourcePackAction::Use { file, url, require } => {
            let status = server.set_resource_pack(&file, &url, require)?;
            println!(
                "{}",
                tf(
                    "serving resource pack {0} to players: {1}",
                    &[&file, &status.url.as_deref().unwrap_or("")]
                )
            );
            println!(
                "{}",
                tf("sha1:     {0}", &[&status.sha1.as_deref().unwrap_or("")])
            );
            println!(
                "{}",
                tf(
                    "required: {0}",
                    &[&if status.required { "yes" } else { "no" }]
                )
            );
        }
        ResourcePackAction::Serve {
            file,
            port,
            host,
            require,
        } => {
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
            let host = match host {
                Some(host) => host,
                None => {
                    let resolved =
                        runa_core::packhost::default_host(config.zerotier_network.as_deref());
                    if resolved == "127.0.0.1" {
                        eprintln!(
                            "{}",
                            tr(
                                "warning: no ZeroTier or LAN address found; friends cannot reach 127.0.0.1"
                            )
                        );
                    }
                    resolved
                }
            };
            let helper_applied = net::fetch_helper_report()
                .response
                .and_then(|response| response.state)
                .is_some_and(|state| state.applied);
            let host_handle = PackHost::start(path, host, port).await?;
            let mut pack_port_open = false;
            if helper_applied {
                if let Err(error) = net::invoke_net_helper(&[
                    "pack-port",
                    "--port",
                    &host_handle.addr.port().to_string(),
                ]) {
                    host_handle.stop();
                    return Err(anyhow::anyhow!(
                        "{}",
                        tf(
                            "Resource pack was not offered: the firewall port could not be opened: {0}",
                            &[&format!("{error:#}")]
                        )
                    ));
                }
                pack_port_open = true;
            }
            let status = match server.set_hosted_resource_pack(&file, &host_handle.url, require) {
                Ok(status) => status,
                Err(error) => {
                    if pack_port_open {
                        let _ = net::invoke_net_helper(&["pack-port", "--port", "0"]);
                    }
                    host_handle.stop();
                    return Err(error);
                }
            };
            println!(
                "{}",
                tf(
                    "serving {0} at {1}; press Ctrl+C to stop",
                    &[&file, &status.url.as_deref().unwrap_or("")]
                )
            );
            tokio::signal::ctrl_c().await?;
            if server.resource_pack_status().ok().and_then(|s| s.url) == status.url {
                server.clear_resource_pack()?;
            }
            host_handle.stop();
            if pack_port_open
                && let Err(error) = net::invoke_net_helper(&["pack-port", "--port", "0"])
            {
                eprintln!(
                    "{}",
                    tf(
                        "warning: could not close the pack host firewall port: {0}",
                        &[&format!("{error:#}")]
                    )
                );
            }
            println!(
                "{}",
                tr("resource pack host stopped; pack is no longer offered")
            );
        }
        ResourcePackAction::Off => {
            server.clear_resource_pack()?;
            println!(
                "{}",
                tr("resource pack disabled; players use their own packs")
            );
        }
        ResourcePackAction::Status { json } => {
            let status = server.resource_pack_status()?;
            if json {
                print_json(&serde_json::json!(status))?;
            } else if let Some(url) = status.url.as_deref() {
                println!("{}", tf("resource pack: {0}", &[&url]));
                println!(
                    "{}",
                    tf(
                        "sha1:          {0}",
                        &[&status.sha1.as_deref().unwrap_or("")]
                    )
                );
                println!(
                    "{}",
                    tf(
                        "required:      {0}",
                        &[&if status.required { "yes" } else { "no" }]
                    )
                );
            } else {
                println!("{}", tr("no resource pack configured"));
            }
        }
    }
    Ok(())
}

fn net_cmd(action: NetAction) -> Result<()> {
    match action {
        NetAction::Status { json } => net_status_cmd(json),
        NetAction::Join { network } => {
            let network = net::normalize_network_id(&network)?;
            let response = invoke_net_helper(&["join", "--network", &network])?;
            let mut config = Config::load();
            config.zerotier_network = Some(network.clone());
            config.save()?;
            print_helper_message(&response, &tf("Connecting to network {0}", &[&network]));
            Ok(())
        }
        NetAction::Prepare { network, port } => {
            let config = Config::load();
            let network = match network {
                Some(value) => net::normalize_network_id(&value)?,
                None => config.zerotier_network.ok_or_else(|| {
                    anyhow::anyhow!(
                        "{}",
                        tr("network not selected: pass --network or `runa config set zerotierNetwork <id>`")
                    )
                })?,
            };
            let port = match port {
                Some(value) => net::parse_port(&value)?.to_string(),
                None => config.zerotier_port.to_string(),
            };
            let response = invoke_net_helper(&["prepare", "--network", &network, "--port", &port])?;
            let mut config = Config::load();
            config.zerotier_network = Some(network);
            config.save()?;
            print_helper_message(&response, tr("Preparing network"));
            Ok(())
        }
        NetAction::UpdatePort { port } => {
            let port = net::parse_port(&port)?.to_string();
            let response = invoke_net_helper(&["update-port", "--port", &port])?;
            print_helper_message(&response, tr("Updating port"));
            Ok(())
        }
        NetAction::Unprepare => {
            let response = invoke_net_helper(&["unprepare"])?;
            print_helper_message(&response, tr("Removing Runa firewall rules"));
            Ok(())
        }
        NetAction::Reset => {
            let response = invoke_net_helper(&["reset"])?;
            print_helper_message(&response, tr("Resetting Runa settings"));
            Ok(())
        }
        NetAction::Access => {
            let response = invoke_net_helper(&["grant-access"])?;
            print_helper_message(&response, tr("Granting ZeroTier access"));
            Ok(())
        }
    }
}

fn net_status_cmd(json: bool) -> Result<()> {
    let config = Config::load();
    let paths = RootPaths::new(config.data_root());
    let zt = net::fetch_status();
    let mut helper = net::fetch_helper_report();
    let mut elevation_error = None;
    let needs_root = helper
        .response
        .as_ref()
        .and_then(|response| response.nft.as_ref())
        .is_some_and(|nft| nft.available && !nft.accessible);
    if !json && needs_root {
        let elevated = net::fetch_helper_report_elevated();
        if elevated.response.is_some() {
            helper = elevated;
        } else {
            elevation_error = elevated.error;
        }
    }
    let servers = net::load_servers(&paths).unwrap_or_default();
    let selected = zt.selected(config.zerotier_network.as_deref());
    let connection = selected
        .and_then(|network| network.primary_address())
        .map(|address| net::connection_address(&address, config.zerotier_port));

    if json {
        print_json(&serde_json::json!({
            "zeroTier": zt,
            "helper": helper,
            "selectedNetwork": config.zerotier_network,
            "port": config.zerotier_port,
            "autoPrepare": config.zerotier_auto_prepare,
            "connectionAddress": connection,
            "servers": servers,
        }))?;
        return Ok(());
    }

    let mut lines = Vec::new();
    if let Some(node) = &zt.node {
        lines.push(format!(
            "ZeroTier: node {} · {} · {}",
            node.node_id,
            if node.online { "ONLINE" } else { "OFFLINE" },
            if node.version.is_empty() {
                "?"
            } else {
                &node.version
            }
        ));
    } else if let Some(error) = &zt.error {
        lines.push(format!("ZeroTier: {error}"));
    }
    if zt.needs_root {
        lines.push(
            tr(
                "Root access is required for ZeroTier: run `runa net access` (polkit) to grant it once.",
            )
            .to_string(),
        );
    }
    if let Some(warning) = &zt.warning {
        lines.push(tf("warning: {0}", &[warning]));
    }
    if zt.networks.is_empty() {
        lines.push(tr("Networks: no data").to_string());
    } else {
        lines.push(tr("Networks:").to_string());
        for network in &zt.networks {
            let selected_mark = config
                .zerotier_network
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(&network.id));
            let address = network.primary_address().unwrap_or_else(|| "-".to_string());
            lines.push(format!(
                "  {} {} {:<20} {:<11} {:<7} {} {}",
                if selected_mark { "*" } else { " " },
                network.id,
                if network.name.is_empty() {
                    "-"
                } else {
                    &network.name
                },
                network.status,
                network.kind,
                address,
                network.interface.as_deref().unwrap_or("-")
            ));
            lines.push(tf(
                "      flags: allowDefault={0} allowGlobal={1} allowManaged={2}",
                &[
                    &network.allow_default,
                    &network.allow_global,
                    &network.allow_managed,
                ],
            ));
            if network.is_public() {
                lines.push(tf(
                    "      warning: PUBLIC network — setup is forbidden; Central: {0}",
                    &[&net::CENTRAL_URL],
                ));
            }
            if network.is_access_denied() {
                lines.push(
                    tr("      warning: ACCESS_DENIED — the network owner must authorise the node ID in Central")
                        .to_string(),
                );
            }
            if !network.home_lan_routes.is_empty() {
                lines.push(tf(
                    "      warning: managed routes into LAN: {0}",
                    &[&network.home_lan_routes.join(", ")],
                ));
            }
        }
    }
    lines.push(tf(
        "Selected: {0}",
        &[&config.zerotier_network.as_deref().unwrap_or("-")],
    ));
    lines.push(tf(
        "Minecraft port: {0} (autoPrepare={1})",
        &[&config.zerotier_port, &config.zerotier_auto_prepare],
    ));
    if let Some(address) = connection {
        lines.push(tf("Connection address: {0}", &[&address]));
    }
    if helper.installed {
        if let Some(response) = &helper.response {
            if let Some(state) = &response.state {
                lines.push(tf(
                    "Runa helper: network {0}, {1} TCP {2}, applied={3}",
                    &[
                        &state.network,
                        &state.interface,
                        &state.port,
                        &state.applied,
                    ],
                ));
            } else {
                lines.push(tr("Runa helper: no rules").to_string());
            }
            if let Some(nft) = &response.nft {
                if nft.available && nft.accessible {
                    lines.push(match nft.table_present {
                        Some(true) => tf(
                            "nft: table inet runa_net present, port {0}",
                            &[&nft
                                .port
                                .map(|port| port.to_string())
                                .unwrap_or_else(|| tr("unknown").to_string())],
                        ),
                        Some(false) => tr("nft: table inet runa_net absent").to_string(),
                        None => tr("nft: table state unknown").to_string(),
                    });
                } else if nft.available {
                    let reason = elevation_error
                        .as_deref()
                        .and_then(|error| error.lines().next())
                        .unwrap_or(tr("root is required to read nftables"));
                    lines.push(tf("nft: table state unavailable ({0})", &[&reason]));
                } else {
                    lines.push(tr("nft: nft not found").to_string());
                }
            }
            for firewall in &response.firewalls {
                let state_text = if firewall.active {
                    tr("active")
                } else {
                    tr("inactive")
                };
                let rule_text = match firewall.rule_present {
                    Some(true) => tr("present").to_string(),
                    Some(false) => tr("absent").to_string(),
                    None => tr("unknown").to_string(),
                };
                lines.push(tf(
                    "firewall {0}: {1}, Runa rule: {2}",
                    &[&firewall.name, &state_text, &rule_text],
                ));
            }
            if let Some(message) = &response.message {
                lines.push(format!("helper: {message}"));
            }
        } else if let Some(error) = &helper.error {
            lines.push(format!("Runa helper: {error}"));
        }
    } else {
        lines.push(format!(
            "Runa helper: {}",
            helper
                .error
                .as_deref()
                .unwrap_or_else(|| tr("not installed"))
        ));
    }
    Ok(print_lines(lines)?)
}

fn invoke_net_helper(args: &[&str]) -> Result<net::HelperResponse> {
    net::invoke_net_helper(args)
}

fn print_helper_message(response: &net::HelperResponse, fallback: &str) {
    println!(
        "{}",
        response
            .message
            .as_deref()
            .filter(|message| !message.is_empty())
            .unwrap_or(fallback)
    );
}
