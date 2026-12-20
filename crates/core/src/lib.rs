//! Runa core — the launcher engine.
//!
//! This crate holds all platform-independent logic: version metadata,
//! downloads, Java runtime management, command building and process launch.

pub mod assets;
pub mod auth;
pub mod command;
pub mod config;
pub mod content;
pub mod download;
pub mod http;
pub mod i18n;
pub mod install;
pub mod instance;
pub mod java;
pub mod launch;
pub mod launcher;
pub mod loader;
pub mod meta;
pub mod mods;
pub mod net;
pub mod packhost;
pub mod paths;
pub mod server;

/// Launcher engine version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
