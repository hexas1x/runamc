use std::io::{self, Write};

use anyhow::Result;
use clap::{Parser, Subcommand};
use runa_core::http;
use runa_core::meta::manifest::VersionManifest;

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
