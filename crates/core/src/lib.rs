//! Runa core — the launcher engine.
//!
//! This crate holds all platform-independent logic: version metadata,
//! downloads, Java runtime management, command building and process launch.

pub mod assets;
pub mod download;
pub mod http;
pub mod install;
pub mod meta;
pub mod paths;

/// Launcher engine version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
