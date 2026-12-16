use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::Client;
use runa_core::auth::offline::OfflineAccount;
use runa_core::command::{LaunchCommand, LaunchOptions};
use runa_core::config::Config;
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
use runa_core::paths::RootPaths;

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
        action: ModsAction,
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
    /// Prepare a PRIVATE network and Runa's nftables table via the helper
    Prepare {
        /// ZeroTier network ID (default: selected in config)
        #[arg(short = 'n', long)]
        network: Option<String>,
        /// Minecraft TCP port (default: config zerotierPort)
        #[arg(short = 'p', long)]
        port: Option<String>,
    },
    /// Update the open Minecraft port in Runa's firewall table
    UpdatePort {
        /// Minecraft TCP port
        #[arg(short = 'p', long)]
        port: String,
    },
    /// Remove Runa's firewall table and restore ZeroTier flags Runa changed
    Reset,
    /// Grant the user read access to ZeroTier's authtoken.secret (root, polkit)
    Access,
}

#[derive(Subcommand)]
enum ModsAction {
    /// List installed mod jars
    List,
    /// Search Modrinth for this build's version and loader
    Search {
        query: String,
        #[arg(short = 'l', long, default_value_t = 10)]
        limit: usize,
    },
    /// Download a mod by project slug (e.g. `jei`) into mods/
    Add { project: String },
    /// Copy a locally downloaded .jar into mods/
    AddFile { path: PathBuf },
    /// Delete a mod jar by file name
    Remove { file: String },
    /// Print the build's mods folder (drop manual jars here)
    Dir,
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
        about(sub(m, &["remove"]), "Delete a mod jar by file name");
        about(
            sub(m, &["dir"]),
            "Print the build's mods folder (drop manual jars here)",
        );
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
                "Prepare a PRIVATE network and Runa's nftables table via the helper",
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
            about(s, "Update the open Minecraft port in Runa's firewall table");
            arg(s, "port", "Minecraft TCP port");
        }
        about(
            sub(c, &["reset"]),
            "Remove Runa's firewall table and restore ZeroTier flags Runa changed",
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
                "  runa -Bm <name> [l|s <q>|a <slug>|f <path>|r <file>|d]  build mods",
                "  runa -Z[sj]                      net status (s status, j json)",
                "  runa -Zj <network>               net join",
                "  runa -Zp [-n network] [-p port]  net prepare",
                "  runa -Zu -p <port>               net update-port",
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
        && chars.all(|c| c.is_ascii_lowercase())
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
    let Some(first) = args.first() else {
        return Ok(args);
    };
    if !is_short_cluster(first) {
        return Ok(args);
    }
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
        "B" => expand_builds(mods, &mut out)?,
        "Z" => expand_net(mods, &mut out)?,
        _ => anyhow::bail!("{}", tf("unknown short command '-{0}'", &[&primary])),
    }
    out.extend(args.into_iter().skip(1));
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
            let client = http::client()?;
            match action {
                ModsAction::List => {
                    let mods = runa_core::mods::list(&paths, &build)?;
                    if mods.is_empty() {
                        println!("{}", tf("no mods in {0}", &[&name]));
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
                ModsAction::Add { project } => {
                    let installed =
                        runa_core::mods::install(&client, &paths, &build, &project).await?;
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
                ModsAction::AddFile { path } => {
                    let file = runa_core::mods::install_file(&paths, &build, &path)?;
                    println!(
                        "{}",
                        tf(
                            "added {0} -> {1}",
                            &[
                                &path.display(),
                                &build.mods_dir(&paths).join(&file).display()
                            ]
                        )
                    );
                }
                ModsAction::Remove { file } => {
                    runa_core::mods::remove(&paths, &build, &file)?;
                    println!("{}", tf("removed {0}", &[&file]));
                }
                ModsAction::Dir => {
                    println!("{}", build.mods_dir(&paths).display());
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
            let build = Instance::load(&paths, &name)?;
            let user = resolve_user(user);
            let jobs = jobs.unwrap_or(config.jobs);
            let with_assets = !no_assets && config.with_assets;
            launch_build(&paths, build, &user, jobs, with_assets, dry_run).await?;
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
    let helper = net::find_net_helper().ok_or_else(|| {
        anyhow::anyhow!(
            "{}",
            tr("runa-net-helper is not installed — reinstall Runa (./install.sh or the install script)")
        )
    })?;
    let pkexec = net::find_executable("pkexec")
        .ok_or_else(|| anyhow::anyhow!("{}", tr("pkexec not found (polkit required)")))?;
    let output = net::run_net_helper(&helper, Some(&pkexec), args)
        .map_err(|error| anyhow::anyhow!("{}", tf("failed to run pkexec: {0}", &[&error])))?;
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
    let response: net::HelperResponse = serde_json::from_str(stdout.trim()).map_err(|error| {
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
    Ok(response)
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
