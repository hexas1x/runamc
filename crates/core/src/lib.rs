//! Runa core — the launcher engine.
//!
//! This crate holds all platform-independent logic: version metadata,
//! downloads, Java runtime management, command building and process launch.
//!
//! Skeleton only for now; modules are added according to the roadmap in
//! `AGENTS.md` at the repository root.

/// Launcher engine version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
