//! Embedding `runa-core` from a GUI or another program.
//!
//! ```text
//! cargo run -p runa-core --example embed [-- <root>]
//! ```

use std::path::PathBuf;

use runa_core::launcher::Launcher;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".runa"));

    let launcher = Launcher::new(root, 8)?;
    let versions = launcher.list_versions(false, false).await?;

    for version in versions.iter().take(5) {
        println!("{}  ({})", version.id, version.kind);
    }
    println!("total releases: {}", versions.len());

    Ok(())
}
