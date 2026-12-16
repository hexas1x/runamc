//! Shared settings for the CLI and the GUI, stored in `~/.config/runa`.

use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::i18n::Language;
use crate::paths;

/// Default offline username when nothing is configured.
pub const DEFAULT_USER: &str = "Player";

/// How the GUI window is framed. `Auto` resolves from the desktop: Runa's
/// frameless title bar on Qt (or unknown/wlroots) desktops and the native
/// window frame on GTK desktops, unless the user picks a mode explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowFrame {
    #[default]
    Auto,
    /// Frameless window; Runa draws its own Qt title bar.
    #[serde(
        alias = "none",
        alias = "frameless",
        alias = "borderless",
        alias = "off"
    )]
    Qt,
    /// Native window frame and title bar drawn by the desktop.
    #[serde(alias = "system", alias = "native", alias = "frame", alias = "on")]
    Gtk,
}

impl WindowFrame {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "qt" | "none" | "off" | "false" | "frameless" | "borderless" => Some(Self::Qt),
            "gtk" | "system" | "on" | "true" | "native" | "frame" => Some(Self::Gtk),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Qt => "qt",
            Self::Gtk => "gtk",
        }
    }

    /// True when the window should be created without a Qt frame.
    pub fn frameless(self) -> bool {
        match self {
            Self::Qt => true,
            Self::Gtk => false,
            Self::Auto => {
                // Only the desktop environment decides. QT_QPA_PLATFORMTHEME is
                // ignored on purpose: on Hyprland/sway it is often `gtk3` just
                // to theme Qt widgets, which says nothing about window frames.
                if std::env::var_os("KDE_FULL_SESSION").is_some()
                    || std::env::var_os("KDE_SESSION_VERSION").is_some()
                {
                    return true;
                }
                if std::env::var_os("GNOME_DESKTOP_SESSION_ID").is_some() {
                    return false;
                }
                let current = std::env::var("XDG_CURRENT_DESKTOP").ok();
                let session = std::env::var("XDG_SESSION_DESKTOP").ok();
                let fallback = std::env::var("DESKTOP_SESSION").ok();
                let names: Vec<&str> =
                    [current.as_deref(), session.as_deref(), fallback.as_deref()]
                        .into_iter()
                        .flatten()
                        .collect();
                // Only a confirmed GTK desktop asks for the native frame;
                // Qt desktops and neutral ones (wlroots, tiling WMs) stay frameless.
                detect_qt_desktop(&names) != Some(false)
            }
        }
    }
}

/// Classify the desktop (`XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP`,
/// `DESKTOP_SESSION`): `Some(true)` = Qt desktop, `Some(false)` = GTK desktop,
/// `None` = neutral (Hyprland, sway, tiling WMs, anything unknown).
fn detect_qt_desktop(names: &[&str]) -> Option<bool> {
    for name in names {
        for token in name.to_ascii_lowercase().split([':', ';', ',', ' ', '\t']) {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            match token {
                "kde" | "plasma" | "lxqt" | "deepin" | "dde" | "ukui" | "cutefish" | "rainbow"
                | "trinity" => return Some(true),
                "gnome" | "gnome-classic" | "gnome-flashback" | "ubuntu" | "unity" | "xfce"
                | "xfce4" | "cinnamon" | "x-cinnamon" | "mate" | "pantheon" | "budgie"
                | "elementary" | "lxde" | "pop" | "cosmic" => return Some(false),
                _ => {}
            }
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Data root (libraries, assets, versions, instances).
    pub root: Option<String>,
    pub user: String,
    /// `-Xmx` in MiB; `0` keeps the JVM default.
    pub memory_mb: u32,
    pub width: u32,
    pub height: u32,
    pub jobs: usize,
    pub with_assets: bool,
    pub snapshots: bool,
    /// UI accent colour as `#rrggbb`; `None` keeps the built-in default.
    pub accent: Option<String>,
    /// UI language: `auto` follows the system locale, or `en` / `ru`.
    pub language: Language,
    /// Play the short boot animation when the GUI starts.
    pub splash: bool,
    /// Window frame mode: `auto`, `none` (frameless) or `system`.
    pub window_frame: WindowFrame,
    /// Selected ZeroTier network ID (16 hex chars).
    pub zerotier_network: Option<String>,
    /// Default Minecraft TCP port for Runa's firewall rule.
    pub zerotier_port: u16,
    /// Apply firewall updates during a game session after one confirmation.
    pub zerotier_auto_prepare: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: None,
            user: DEFAULT_USER.to_string(),
            memory_mb: 4096,
            width: 854,
            height: 480,
            jobs: 8,
            with_assets: true,
            snapshots: false,
            accent: None,
            language: Language::Auto,
            splash: true,
            window_frame: WindowFrame::Auto,
            zerotier_network: None,
            zerotier_port: crate::net::DEFAULT_MINECRAFT_PORT,
            zerotier_auto_prepare: false,
        }
    }
}

impl Config {
    /// Read the config, falling back to defaults when the file is absent.
    pub fn load() -> Self {
        std::fs::read_to_string(paths::config_file())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = paths::config_file();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create {}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self).context("serialize config")?;
        std::fs::write(&path, text).with_context(|| format!("write {}", path.display()))
    }

    /// Data root: config override or the XDG default.
    pub fn data_root(&self) -> PathBuf {
        self.root
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(paths::data_root)
    }

    /// `key=value` setter used by `runa config set`.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        match key {
            "root" => {
                self.root = if value.is_empty() {
                    None
                } else {
                    Some(value.into())
                }
            }
            "user" => {
                if value.trim().is_empty() {
                    anyhow::bail!("user must not be empty");
                }
                self.user = value.trim().to_string();
            }
            "memory" | "memory_mb" | "memoryMb" => {
                self.memory_mb = parse::<u32>(value, "memory")?.min(65536)
            }
            "width" => self.width = parse::<u32>(value, "width")?.clamp(1, 16384),
            "height" => self.height = parse::<u32>(value, "height")?.clamp(1, 16384),
            "jobs" => self.jobs = parse::<usize>(value, "jobs")?.max(1),
            "assets" | "with_assets" | "withAssets" => self.with_assets = parse_bool(value)?,
            "snapshots" => self.snapshots = parse_bool(value)?,
            "accent" => {
                self.accent = if value.trim().is_empty() {
                    None
                } else {
                    Some(normalize_accent(value)?)
                }
            }
            "language" | "lang" | "locale" => {
                self.language = Language::parse(value)
                    .ok_or_else(|| anyhow::anyhow!("language must be auto, en or ru"))?;
            }
            "splash" | "bootAnimation" | "boot_animation" => self.splash = parse_bool(value)?,
            "windowFrame" | "window_frame" | "frame" => {
                self.window_frame = WindowFrame::parse(value)
                    .ok_or_else(|| anyhow::anyhow!("windowFrame must be auto, qt or gtk"))?;
            }
            "zerotierNetwork" | "zerotier_network" => {
                self.zerotier_network = if value.trim().is_empty() {
                    None
                } else {
                    Some(crate::net::normalize_network_id(value)?)
                }
            }
            "zerotierPort" | "zerotier_port" => self.zerotier_port = crate::net::parse_port(value)?,
            "zerotierAutoPrepare" | "zerotier_auto_prepare" => {
                self.zerotier_auto_prepare = parse_bool(value)?
            }
            other => anyhow::bail!("unknown setting: {other}"),
        }
        Ok(())
    }

    /// Effective UI language (manual choice or system locale).
    pub fn resolved_language(&self) -> crate::i18n::Resolved {
        self.language.resolve()
    }

    /// Per-launch knobs derived from the saved settings.
    pub fn launch_settings(&self) -> crate::launcher::LaunchSettings {
        crate::launcher::LaunchSettings {
            memory_mb: self.memory_mb,
            resolution: Some((self.width, self.height)),
            extra_jvm_args: Vec::new(),
        }
    }

    /// Human-readable `key = value` pairs for `runa config`.
    pub fn rows(&self) -> Vec<(String, String)> {
        vec![
            ("root".into(), self.data_root().display().to_string()),
            ("user".into(), self.user.clone()),
            ("memoryMb".into(), self.memory_mb.to_string()),
            ("width".into(), self.width.to_string()),
            ("height".into(), self.height.to_string()),
            ("jobs".into(), self.jobs.to_string()),
            ("withAssets".into(), self.with_assets.to_string()),
            ("snapshots".into(), self.snapshots.to_string()),
            ("accent".into(), self.accent.clone().unwrap_or_default()),
            ("language".into(), self.language.as_str().to_string()),
            ("splash".into(), self.splash.to_string()),
            ("windowFrame".into(), self.window_frame.as_str().to_string()),
            (
                "zerotierNetwork".into(),
                self.zerotier_network.clone().unwrap_or_default(),
            ),
            ("zerotierPort".into(), self.zerotier_port.to_string()),
            (
                "zerotierAutoPrepare".into(),
                self.zerotier_auto_prepare.to_string(),
            ),
        ]
    }
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T>
where
    T::Err: std::fmt::Display,
{
    value
        .trim()
        .parse()
        .map_err(|error| anyhow::anyhow!("invalid {name}: {error}"))
}

fn parse_bool(value: &str) -> Result<bool> {
    match value.trim() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        other => anyhow::bail!("invalid boolean: {other}"),
    }
}

/// Accept `#rgb` / `#rrggbb` and store it lower-case with a leading `#`.
fn normalize_accent(value: &str) -> Result<String> {
    let raw = value.trim().trim_start_matches('#');
    let expanded = match raw.len() {
        3 => raw.chars().flat_map(|ch| [ch, ch]).collect::<String>(),
        6 => raw.to_string(),
        _ => anyhow::bail!("accent must be #rgb or #rrggbb, got {value}"),
    };
    if !expanded.chars().all(|ch| ch.is_ascii_hexdigit()) {
        anyhow::bail!("accent must be a hex colour, got {value}");
    }
    Ok(format!("#{}", expanded.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_known_keys() {
        let mut config = Config::default();
        config.set("user", "Steve").unwrap();
        config.set("memory", "8192").unwrap();
        config.set("assets", "false").unwrap();
        config.set("zerotierNetwork", "8056C2E21C000001").unwrap();
        config.set("zerotierPort", "25566").unwrap();
        config.set("zerotierAutoPrepare", "true").unwrap();
        config.set("accent", "#ABC").unwrap();
        config.set("language", "ru").unwrap();
        config.set("splash", "false").unwrap();
        config.set("windowFrame", "none").unwrap();
        assert_eq!(config.window_frame, WindowFrame::Qt);
        assert!(config.set("windowFrame", "bogus").is_err());
        assert_eq!(config.user, "Steve");
        assert_eq!(config.language, Language::Ru);
        assert!(!config.splash);
        assert_eq!(config.memory_mb, 8192);
        assert!(!config.with_assets);
        assert_eq!(config.zerotier_network.as_deref(), Some("8056c2e21c000001"));
        assert_eq!(config.zerotier_port, 25566);
        assert!(config.zerotier_auto_prepare);
        assert_eq!(config.accent.as_deref(), Some("#aabbcc"));
        assert!(config.set("zerotierNetwork", "bad").is_err());
        assert!(config.set("zerotierPort", "0").is_err());
        assert!(config.set("accent", "mint").is_err());
        assert!(config.set("nope", "1").is_err());
    }

    #[test]
    fn splash_defaults_on_and_round_trips() {
        let legacy: Config = serde_json::from_str(r#"{"user":"Alex"}"#).unwrap();
        assert!(legacy.splash);
        let config = Config {
            splash: false,
            ..Config::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("\"splash\":false"));
        let parsed: Config = serde_json::from_str(&json).unwrap();
        assert!(!parsed.splash);
    }

    #[test]
    fn window_frame_resolves_from_desktop() {
        assert_eq!(detect_qt_desktop(&["KDE"]), Some(true));
        assert_eq!(detect_qt_desktop(&["ubuntu:GNOME"]), Some(false));
        assert_eq!(
            detect_qt_desktop(&["Hyprland", "Hyprland", "hyprland-uwsm"]),
            None
        );
        assert_eq!(detect_qt_desktop(&[]), None);
        assert_eq!(detect_qt_desktop(&["X-Cinnamon"]), Some(false));
        assert_eq!(detect_qt_desktop(&["LXQt"]), Some(true));
        assert_eq!(detect_qt_desktop(&["Hyprland", "GNOME"]), Some(false));
        assert!(WindowFrame::Qt.frameless());
        assert!(!WindowFrame::Gtk.frameless());
        let config: Config = serde_json::from_str(r#"{"windowFrame":"gtk"}"#).unwrap();
        assert_eq!(config.window_frame, WindowFrame::Gtk);
        // Old keys from earlier builds still load.
        let old: Config = serde_json::from_str(r#"{"windowFrame":"system"}"#).unwrap();
        assert_eq!(old.window_frame, WindowFrame::Gtk);
        assert_eq!(WindowFrame::parse("qt"), Some(WindowFrame::Qt));
        assert_eq!(WindowFrame::parse("none"), Some(WindowFrame::Qt));
        let legacy: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.window_frame, WindowFrame::Auto);
    }

    #[test]
    fn default_is_sane() {
        let config = Config::default();
        assert_eq!(config.user, DEFAULT_USER);
        assert!(config.with_assets);
        assert_eq!(config.zerotier_port, 25565);
        assert!(!config.zerotier_auto_prepare);
        assert!(config.zerotier_network.is_none());
        assert!(config.splash);
        assert!(config.data_root().ends_with("runa"));
        assert!(crate::paths::config_file().ends_with("runa/config.json"));
    }
}
