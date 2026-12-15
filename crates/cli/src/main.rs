use anyhow::Result;
use clap::{Parser, Subcommand};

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command.unwrap_or(Command::Info) {
        Command::Info => {
            println!("Runa {} — offline Minecraft launcher", runa_core::VERSION);
            println!("status: scaffold (no game logic yet)");
        }
    }

    Ok(())
}
