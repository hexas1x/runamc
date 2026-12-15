use std::io::{self, Write};

use anyhow::Result;
use clap::{Parser, Subcommand};
use runa_core::http;
use runa_core::meta::library::Library;
use runa_core::meta::manifest::VersionManifest;
use runa_core::meta::rules::{Env, Features};
use runa_core::meta::version::VersionJson;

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
    },
    /// Inspect a Minecraft version: resolver result for this platform
    Inspect {
        /// Minecraft version id (e.g. 1.21.4)
        version: String,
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
        } => versions(snapshots, old, latest).await?,
        Command::Inspect { version } => inspect(&version).await?,
    }

    Ok(())
}

fn info() -> Result<()> {
    print_lines([
        format!("Runa {} — offline Minecraft launcher", runa_core::VERSION),
        "status: scaffold — no game logic yet".to_string(),
    ])?;
    Ok(())
}

async fn versions(snapshots: bool, old: bool, latest: bool) -> Result<()> {
    let client = http::client()?;
    let manifest = VersionManifest::fetch(&client).await?;

    if latest {
        print_lines([
            format!("latest release:  {}", manifest.latest.release),
            format!("latest snapshot: {}", manifest.latest.snapshot),
        ])?;
        return Ok(());
    }

    let ids = manifest
        .versions
        .iter()
        .filter(|version| {
            let kind = version.kind.as_str();
            kind == "release"
                || (snapshots && kind == "snapshot")
                || (old && matches!(kind, "old_alpha" | "old_beta"))
        })
        .map(|version| version.id.as_str());

    print_lines(ids)?;
    Ok(())
}

async fn inspect(version_id: &str) -> Result<()> {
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

fn short_sha(sha1: &str) -> &str {
    &sha1[..sha1.len().min(8)]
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
