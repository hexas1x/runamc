//! Runa privileged network helper (invoked through pkexec, never setuid).
//!
//! Fixed subcommands only: status, join, prepare, update-port, reset.
//! All external commands are executed without a shell and every argument is
//! validated; firewall changes live in a dedicated `inet runa_net` table.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use runa_core::i18n::{self, Language, tf, tr};
use runa_core::net::{
    AuthtokenStatus, CENTRAL_URL, HelperResponse, HelperState, NET_STATE_PATH, NetworkInfo,
    NftStatus, ZEROTIER_AUTHTOKEN_PATH, find_executable, find_zerotier_cli, normalize_network_id,
    parse_networks, parse_port, validate_interface,
};

const HELPER_VERSION: &str = env!("CARGO_PKG_VERSION");
const NFT_TABLE: &str = "inet runa_net";

#[derive(Parser, Debug)]
#[command(
    name = "runa-net-helper",
    version,
    about = "Privileged network helper for Runa (ZeroTier + nftables)"
)]
struct Cli {
    /// UI language for helper messages (auto|en|ru)
    #[arg(long, global = true, value_name = "LANG")]
    lang: Option<String>,
    #[command(subcommand)]
    command: CommandArg,
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum CommandArg {
    /// Read Runa's firewall state without changing anything
    Status,
    /// Join a ZeroTier network (16 hex chars)
    Join {
        #[arg(long)]
        network: String,
    },
    /// Prepare a PRIVATE network and Runa's nftables table
    Prepare {
        #[arg(long)]
        network: String,
        #[arg(long)]
        port: String,
    },
    /// Change the open Minecraft TCP port without recreating the network
    UpdatePort {
        #[arg(long)]
        port: String,
    },
    /// Remove Runa's nftables table and restore only ZeroTier settings Runa changed
    Reset,
    /// Grant the invoking user read access to ZeroTier's authtoken.secret via ACL
    GrantAccess {
        /// Target user id (defaults to PKEXEC_UID / SUDO_UID)
        #[arg(long)]
        uid: Option<u32>,
    },
}

#[derive(Debug)]
struct Failure {
    code: Option<&'static str>,
    message: String,
    manual: Option<String>,
}

impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
            manual: None,
        }
    }

    fn code(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code: Some(code),
            message: message.into(),
            manual: None,
        }
    }

    fn with_manual(mut self, manual: impl Into<String>) -> Self {
        self.manual = Some(manual.into());
        self
    }
}

impl From<anyhow::Error> for Failure {
    fn from(error: anyhow::Error) -> Self {
        Self::new(format!("{error:#}"))
    }
}

struct Tools {
    cli: Option<PathBuf>,
    nft: Option<PathBuf>,
}

fn discover_tools() -> Tools {
    Tools {
        cli: find_zerotier_cli(),
        nft: find_executable("nft"),
    }
}

fn zerotier_missing() -> Failure {
    Failure::code(
        "zerotier_missing",
        tr("ZeroTier is not installed: `zerotier-cli` not found in PATH"),
    )
}

fn log(message: &str) {
    eprintln!("[runa-net-helper] {message}");
}

fn main() {
    let cli = Cli::parse();
    let language = cli
        .lang
        .as_deref()
        .and_then(Language::parse)
        .unwrap_or(Language::Auto);
    i18n::init(language);
    let state_path = PathBuf::from(NET_STATE_PATH);
    let response = match dispatch(cli.command, &state_path) {
        Ok(response) => response,
        Err(failure) => {
            log(&format!("error: {}", failure.message));
            HelperResponse {
                ok: false,
                helper_version: Some(HELPER_VERSION.to_string()),
                error: Some(failure.message),
                code: failure.code.map(str::to_string),
                manual: failure.manual,
                ..Default::default()
            }
        }
    };
    let text = serde_json::to_string(&response).unwrap_or_else(|_| {
        "{\"ok\":false,\"error\":\"failed to serialize helper response\"}".to_string()
    });
    println!("{text}");
    if !response.ok {
        std::process::exit(1);
    }
}

fn dispatch(
    command: CommandArg,
    state_path: &Path,
) -> std::result::Result<HelperResponse, Failure> {
    let tools = discover_tools();
    match command {
        CommandArg::Status => status_impl(&tools, state_path),
        CommandArg::Join { network } => join_impl(&tools, &network),
        CommandArg::Prepare { network, port } => prepare_impl(&tools, state_path, &network, &port),
        CommandArg::UpdatePort { port } => update_port_impl(&tools, state_path, &port),
        CommandArg::Reset => reset_impl(&tools, state_path),
        CommandArg::GrantAccess { uid } => grant_access_impl(uid),
    }
}

// ---------------------------------------------------------------------------
// External command wrappers (no shell, strict argument lists)
// ---------------------------------------------------------------------------

fn classify_cli_error(text: String) -> Failure {
    let lower = text.to_lowercase();
    if lower.contains("authtoken.secret") {
        return Failure::code(
            "needs_root",
            tr(
                "Root access is required to read ZeroTier's authtoken.secret. Grant access once — Runa will request administrator rights via polkit.",
            ),
        );
    }
    if lower.contains("access denied")
        || lower.contains("permission denied")
        || lower.contains("operation not permitted")
    {
        return Failure::code(
            "access_denied",
            tr("ZeroTier CLI: no access to the service (helper/polkit rights required)"),
        );
    }
    Failure::new(if text.is_empty() {
        tr("zerotier-cli exited with an error").to_string()
    } else {
        tf("ZeroTier CLI error: {0}", &[&text])
    })
}

fn run_cli(cli: &Path, args: &[String]) -> std::result::Result<String, Failure> {
    let output = Command::new(cli)
        .args(args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run zerotier-cli: {0}", &[&error])))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let text = if stderr.is_empty() { stdout } else { stderr };
    Err(classify_cli_error(text))
}

fn list_networks(cli: &Path) -> std::result::Result<Vec<NetworkInfo>, Failure> {
    let args = vec!["listnetworks".to_string(), "-j".to_string()];
    let text = run_cli(cli, &args)?;
    parse_networks(&text).map_err(|error| {
        Failure::new(tf(
            "network list parse error: {0}",
            &[&format!("{error:#}")],
        ))
    })
}

fn zt_set_flags(
    cli: &Path,
    network: &str,
    values: &[(&str, bool)],
) -> std::result::Result<(), Failure> {
    if values.is_empty() {
        return Ok(());
    }
    let mut args = vec!["set".to_string(), network.to_string()];
    for (name, value) in values {
        args.push(format!("{name}={}", if *value { "1" } else { "0" }));
    }
    run_cli(cli, &args).map(|_| ())
}

fn validate_ready(network: &NetworkInfo) -> std::result::Result<(), Failure> {
    if network.is_public() {
        return Err(Failure::code(
            "public_network",
            tf(
                "Network {0} is public (PUBLIC). Runa does not configure public networks automatically: make it private in ZeroTier Central ({1}).",
                &[&network.id, &CENTRAL_URL],
            ),
        ));
    }
    if network.is_access_denied() {
        return Err(Failure::code(
            "access_denied",
            tf(
                "Network {0} is waiting for authorisation (ACCESS_DENIED). The network owner must allow this PC's node ID in ZeroTier Central.",
                &[&network.id],
            ),
        ));
    }
    if !network.is_ok() {
        return Err(Failure::code(
            "network_not_ready",
            tf(
                "Network {0} is not ready: status {1}",
                &[&network.id, &network.status],
            ),
        ));
    }
    if !network.is_private() {
        return Err(Failure::code(
            "network_not_private",
            tf(
                "Network {0} is not private (type {1})",
                &[&network.id, &network.kind],
            ),
        ));
    }
    if network.primary_address().is_none() {
        return Err(Failure::code(
            "no_ip",
            tf(
                "Network {0} has no ZeroTier IP assigned yet",
                &[&network.id],
            ),
        ));
    }
    let iface = network
        .interface
        .as_deref()
        .ok_or_else(|| Failure::code("no_interface", tr("The network has no zt* interface")))?;
    validate_interface(iface).map_err(|error| {
        Failure::code(
            "bad_interface",
            tf(
                "Invalid interface name from zerotier-cli: {0}",
                &[&format!("{error:#}")],
            ),
        )
    })
}

fn restore_flags_from_state(
    cli: &Path,
    state: &HelperState,
    networks: &[NetworkInfo],
) -> std::result::Result<(), Failure> {
    if !state.changed_allow_default && !state.changed_allow_global {
        return Ok(());
    }
    if !networks
        .iter()
        .any(|network| network.id.eq_ignore_ascii_case(&state.network))
    {
        // Network was removed from ZeroTier; nothing to restore there.
        return Ok(());
    }
    let mut values = Vec::new();
    if state.changed_allow_default {
        values.push(("allowDefault", state.allow_default_before.unwrap_or(true)));
    }
    if state.changed_allow_global {
        values.push(("allowGlobal", state.allow_global_before.unwrap_or(true)));
    }
    zt_set_flags(cli, &state.network, &values)
}

// ---------------------------------------------------------------------------
// nftables
// ---------------------------------------------------------------------------

/// Generate an atomic replacement of only `inet runa_net`.
fn nft_script(iface: &str, port: u16) -> String {
    format!(
        "add table {table}\n\
         delete table {table}\n\
         table {table} {{\n\
             chain input {{\n\
                 type filter hook input priority filter; policy accept;\n\
                 iifname \"{iface}\" ct state established,related accept\n\
                 iifname \"{iface}\" meta l4proto {{ icmp, ipv6-icmp }} accept\n\
                 iifname \"{iface}\" tcp dport {port} accept\n\
                 iifname \"{iface}\" drop\n\
             }}\n\
         }}\n",
        table = NFT_TABLE,
        iface = iface,
        port = port
    )
}

fn manual_instructions(iface: &str, port: u16) -> String {
    format!(
        "{}\nsudo nft -f - <<'EOF'\n{}EOF",
        tr("Install the nftables package and apply the rules manually:"),
        nft_script(iface, port)
    )
}

fn nft_apply(nft: &Path, script: &str) -> std::result::Result<(), Failure> {
    let mut child = Command::new(nft)
        .args(["-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| Failure::new(tf("failed to run nft: {0}", &[&error])))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(script.as_bytes())
            .map_err(|error| Failure::new(tf("failed to pass nft rules: {0}", &[&error])))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| Failure::new(tf("error waiting for nft: {0}", &[&error])))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(Failure::new(if stderr.is_empty() {
        tf("nft exited with {0}", &[&output.status])
    } else {
        format!("nft: {stderr}")
    }))
}

enum TableCheck {
    Present(String),
    Absent,
    Denied(String),
    Error(String),
}

fn nft_table_check(nft: &Path) -> TableCheck {
    match Command::new(nft)
        .args(["list", "table", "inet", "runa_net"])
        .output()
    {
        Ok(output) if output.status.success() => {
            TableCheck::Present(String::from_utf8_lossy(&output.stdout).into_owned())
        }
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let lower = text.to_lowercase();
            if lower.contains("no such file") || lower.contains("does not exist") {
                TableCheck::Absent
            } else if lower.contains("operation not permitted")
                || lower.contains("permission denied")
            {
                TableCheck::Denied(text)
            } else {
                TableCheck::Error(text)
            }
        }
        Err(error) => TableCheck::Error(tf("failed to run nft: {0}", &[&error])),
    }
}

fn nft_delete_table(nft: &Path) -> std::result::Result<(), Failure> {
    match nft_table_check(nft) {
        TableCheck::Absent => Ok(()),
        TableCheck::Present(_) => {
            let output = Command::new(nft)
                .args(["delete", "table", "inet", "runa_net"])
                .output()
                .map_err(|error| Failure::new(tf("failed to run nft: {0}", &[&error])))?;
            if output.status.success() {
                Ok(())
            } else {
                Err(Failure::new(tf(
                    "nft delete table: {0}",
                    &[&String::from_utf8_lossy(&output.stderr).trim()],
                )))
            }
        }
        TableCheck::Denied(text) | TableCheck::Error(text) => Err(Failure::new(tf(
            "failed to check the runa_net table: {0}",
            &[&text],
        ))),
    }
}

fn parse_nft_table_port(table: &str) -> Option<u16> {
    for line in table.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for pair in tokens.windows(3) {
            if pair[0] == "tcp"
                && pair[1] == "dport"
                && let Ok(port) = parse_port(pair[2])
            {
                return Some(port);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// State persistence
// ---------------------------------------------------------------------------

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn load_state(path: &Path) -> Result<Option<HelperState>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    let state = serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    Ok(Some(state))
}

fn load_state_checked(path: &Path) -> std::result::Result<Option<HelperState>, Failure> {
    load_state(path).map_err(|error| {
        Failure::new(tf(
            "helper state file is corrupted ({0}); run reset or delete {1}",
            &[&format!("{error:#}"), &path.display()],
        ))
    })
}

fn save_state(path: &Path, state: &HelperState) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(state).context("serialize helper state")?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644));
    }
    std::fs::rename(&tmp, path).with_context(|| format!("rename {}", path.display()))
}

// ---------------------------------------------------------------------------
// Subcommands
// ---------------------------------------------------------------------------

fn authtoken_status() -> Option<AuthtokenStatus> {
    let path = Path::new(ZEROTIER_AUTHTOKEN_PATH);
    if !path.exists() {
        return None;
    }
    let readable = std::fs::File::open(path).is_ok();
    Some(AuthtokenStatus {
        path: ZEROTIER_AUTHTOKEN_PATH.to_string(),
        readable,
    })
}

fn status_impl(tools: &Tools, state_path: &Path) -> std::result::Result<HelperResponse, Failure> {
    let (state, message) = match load_state(state_path) {
        Ok(state) => (state, None),
        Err(error) => (
            None,
            Some(tf(
                "Failed to read helper state: {0}",
                &[&format!("{error:#}")],
            )),
        ),
    };
    let nft = match tools.nft.as_deref() {
        None => NftStatus {
            available: false,
            accessible: false,
            table_present: None,
            port: None,
            error: Some(tr("nft not found").to_string()),
        },
        Some(nft) => match nft_table_check(nft) {
            TableCheck::Present(text) => NftStatus {
                available: true,
                accessible: true,
                table_present: Some(true),
                port: parse_nft_table_port(&text),
                error: None,
            },
            TableCheck::Absent => NftStatus {
                available: true,
                accessible: true,
                table_present: Some(false),
                port: None,
                error: None,
            },
            TableCheck::Denied(text) => NftStatus {
                available: true,
                accessible: false,
                table_present: None,
                port: None,
                error: Some(text),
            },
            TableCheck::Error(text) => NftStatus {
                available: true,
                accessible: false,
                table_present: None,
                port: None,
                error: Some(text),
            },
        },
    };
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("status".to_string()),
        message,
        state,
        nft: Some(nft),
        authtoken: authtoken_status(),
        ..Default::default()
    })
}

fn join_impl(tools: &Tools, network_raw: &str) -> std::result::Result<HelperResponse, Failure> {
    let network = normalize_network_id(network_raw)
        .map_err(|error| Failure::code("invalid_network", format!("{error:#}")))?;
    let cli = tools.cli.as_deref().ok_or_else(zerotier_missing)?;
    let args = vec!["join".to_string(), network.clone()];
    let output = run_cli(cli, &args)?;
    log(&format!("joined network {network}"));
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("join".to_string()),
        message: Some(if output.trim().is_empty() {
            tf("Join request for network {0} sent", &[&network])
        } else {
            output.trim().to_string()
        }),
        ..Default::default()
    })
}

fn prepare_impl(
    tools: &Tools,
    state_path: &Path,
    network_raw: &str,
    port_raw: &str,
) -> std::result::Result<HelperResponse, Failure> {
    let network = normalize_network_id(network_raw)
        .map_err(|error| Failure::code("invalid_network", format!("{error:#}")))?;
    let port = parse_port(port_raw)
        .map_err(|error| Failure::code("invalid_port", format!("{error:#}")))?;
    let cli = tools.cli.as_deref().ok_or_else(zerotier_missing)?;

    let networks = list_networks(cli)?;
    let info = networks
        .iter()
        .find(|entry| entry.id.eq_ignore_ascii_case(&network))
        .ok_or_else(|| {
            Failure::code(
                "network_not_joined",
                tf(
                    "Network {0} not found in ZeroTier — join it first",
                    &[&network],
                ),
            )
        })?;
    validate_ready(info)?;
    let iface = info
        .interface
        .clone()
        .ok_or_else(|| Failure::code("no_interface", tr("The network has no zt* interface")))?;

    let old_state = load_state_checked(state_path)?;
    let same_network = old_state
        .as_ref()
        .filter(|state| state.applied && state.network.eq_ignore_ascii_case(&network));

    // Switching networks: restore flags of the previous network first.
    if let Some(old) = old_state
        .as_ref()
        .filter(|state| state.applied && !state.network.eq_ignore_ascii_case(&network))
    {
        restore_flags_from_state(cli, old, &networks)?;
    }

    let (changed_default, before_default) = match same_network {
        Some(state) if state.changed_allow_default => {
            (true, state.allow_default_before.or(Some(true)))
        }
        _ => (info.allow_default, info.allow_default.then_some(true)),
    };
    let (changed_global, before_global) = match same_network {
        Some(state) if state.changed_allow_global => {
            (true, state.allow_global_before.or(Some(true)))
        }
        _ => (info.allow_global, info.allow_global.then_some(true)),
    };

    // Values that were live right before this invocation (for rollback).
    let pre_default = info.allow_default;
    let pre_global = info.allow_global;
    let mut disable = Vec::new();
    if pre_default {
        disable.push(("allowDefault", false));
    }
    if pre_global {
        disable.push(("allowGlobal", false));
    }

    let rollback_new_flags = || {
        let mut rollback = Vec::new();
        if pre_default {
            rollback.push(("allowDefault", true));
        }
        if pre_global {
            rollback.push(("allowGlobal", true));
        }
        let _ = zt_set_flags(cli, &network, &rollback);
    };

    if let Err(error) = zt_set_flags(cli, &network, &disable) {
        let _ = zt_set_flags(
            cli,
            &network,
            &disable
                .iter()
                .map(|(name, _)| (*name, true))
                .collect::<Vec<_>>(),
        );
        return Err(error);
    }
    if !disable.is_empty() {
        match list_networks(cli) {
            Ok(updated) => {
                let ok = updated
                    .iter()
                    .find(|entry| entry.id.eq_ignore_ascii_case(&network))
                    .is_some_and(|entry| !entry.allow_default && !entry.allow_global);
                if !ok {
                    let _ = zt_set_flags(
                        cli,
                        &network,
                        &disable
                            .iter()
                            .map(|(name, _)| (*name, true))
                            .collect::<Vec<_>>(),
                    );
                    return Err(Failure::code(
                        "zerotier_set_failed",
                        tr("ZeroTier did not apply allowDefault=0/allowGlobal=0"),
                    ));
                }
            }
            Err(error) => {
                let _ = zt_set_flags(
                    cli,
                    &network,
                    &disable
                        .iter()
                        .map(|(name, _)| (*name, true))
                        .collect::<Vec<_>>(),
                );
                return Err(error);
            }
        }
    }

    let script = nft_script(&iface, port);
    let Some(nft) = tools.nft.as_deref() else {
        rollback_new_flags();
        return Err(Failure::code(
            "nft_missing",
            tr("nftables (nft) is not installed — Runa rules were not applied"),
        )
        .with_manual(manual_instructions(&iface, port)));
    };
    if let Err(error) = nft_apply(nft, &script) {
        rollback_new_flags();
        return Err(Failure::code(
            "nft_failed",
            tf("Failed to apply nftables rules: {0}", &[&error.message]),
        )
        .with_manual(manual_instructions(&iface, port)));
    }

    let state = HelperState {
        network: network.clone(),
        interface: iface.clone(),
        port,
        applied: true,
        allow_default_before: before_default,
        allow_global_before: before_global,
        changed_allow_default: changed_default,
        changed_allow_global: changed_global,
        updated_at: unix_now(),
    };
    if let Err(error) = save_state(state_path, &state) {
        if let Some(old) = old_state.as_ref().filter(|old| old.applied) {
            let old_script = nft_script(&old.interface, old.port);
            let _ = nft_apply(nft, &old_script);
        } else {
            let _ = nft_delete_table(nft);
        }
        rollback_new_flags();
        return Err(Failure::new(tf(
            "Failed to save helper state: {0}",
            &[&format!("{error:#}")],
        )));
    }

    log(&format!(
        "prepared network {network} on {iface}, TCP {port} allowed"
    ));
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("prepare".to_string()),
        message: Some(tf(
            "Network {0} is prepared: TCP {1} is open only on {2}",
            &[&network, &port, &iface],
        )),
        state: Some(state),
        ..Default::default()
    })
}

fn update_port_impl(
    tools: &Tools,
    state_path: &Path,
    port_raw: &str,
) -> std::result::Result<HelperResponse, Failure> {
    let port = parse_port(port_raw)
        .map_err(|error| Failure::code("invalid_port", format!("{error:#}")))?;
    let cli = tools.cli.as_deref().ok_or_else(zerotier_missing)?;
    let mut state = load_state_checked(state_path)?
        .filter(|state| state.applied)
        .ok_or_else(|| {
            Failure::code(
                "not_prepared",
                tr("The network is not prepared yet — run prepare first"),
            )
        })?;
    let networks = list_networks(cli)?;
    let info = networks
        .iter()
        .find(|entry| entry.id.eq_ignore_ascii_case(&state.network))
        .ok_or_else(|| {
            Failure::code(
                "network_not_joined",
                tf("Network {0} is no longer joined", &[&state.network]),
            )
        })?;
    validate_ready(info)?;
    let iface = info
        .interface
        .clone()
        .ok_or_else(|| Failure::code("no_interface", tr("The network has no zt* interface")))?;

    let nft = tools.nft.as_deref().ok_or_else(|| {
        Failure::code("nft_missing", tr("nftables (nft) is not installed"))
            .with_manual(manual_instructions(&iface, port))
    })?;
    let old_port = state.port;
    let script = nft_script(&iface, port);
    if let Err(error) = nft_apply(nft, &script) {
        return Err(Failure::code(
            "nft_failed",
            tf("Failed to update the nftables port: {0}", &[&error.message]),
        )
        .with_manual(manual_instructions(&iface, port)));
    }
    state.interface = iface;
    state.port = port;
    state.updated_at = unix_now();
    if let Err(error) = save_state(state_path, &state) {
        let _ = nft_apply(nft, &nft_script(&state.interface, old_port));
        return Err(Failure::new(tf(
            "Failed to save helper state: {0}",
            &[&format!("{error:#}")],
        )));
    }
    log(&format!(
        "updated firewall port for {} to TCP {port}",
        state.network
    ));
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("update-port".to_string()),
        message: Some(tf(
            "Runa rule updated: TCP {0} on {1}",
            &[&port, &state.interface],
        )),
        state: Some(state),
        ..Default::default()
    })
}

fn reset_impl(tools: &Tools, state_path: &Path) -> std::result::Result<HelperResponse, Failure> {
    let state = match load_state(state_path) {
        Ok(state) => state,
        Err(error) => {
            log(&format!("state file unreadable during reset: {error:#}"));
            None
        }
    };
    let mut errors = Vec::new();

    if let Some(nft) = tools.nft.as_deref() {
        if let Err(error) = nft_delete_table(nft) {
            errors.push(error.message);
        }
    } else if let Some(state) = state.as_ref().filter(|state| state.applied)
        && state.interface.starts_with("zt")
    {
        errors.push(tr("nft not found — delete the inet runa_net table manually").to_string());
    }

    if let Some(state) = state.as_ref() {
        match tools.cli.as_deref() {
            None => {
                if state.changed_allow_default || state.changed_allow_global {
                    errors.push(
                        tr("zerotier-cli not found — failed to restore allowDefault/allowGlobal")
                            .to_string(),
                    );
                }
            }
            Some(cli) => match list_networks(cli) {
                Ok(networks) => {
                    if let Err(error) = restore_flags_from_state(cli, state, &networks) {
                        errors.push(error.message);
                    }
                }
                Err(error) => errors.push(error.message),
            },
        }
    }

    if !errors.is_empty() {
        return Err(Failure::new(tf(
            "Reset was incomplete: {0}",
            &[&errors.join("; ")],
        )));
    }

    match std::fs::remove_file(state_path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(Failure::new(tf(
                "failed to delete {0}: {1}",
                &[&state_path.display(), &error],
            )));
        }
    }
    log("reset complete: runa_net removed, ZeroTier flags restored");
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("reset".to_string()),
        message: Some(
            tr(
                "Runa settings reset: the inet runa_net table is removed and ZeroTier flags are restored",
            )
            .to_string(),
        ),
        state: None,
        ..Default::default()
    })
}

#[cfg(unix)]
fn effective_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self")
        .map(|meta| meta.uid())
        .unwrap_or(u32::MAX)
}

#[cfg(not(unix))]
fn effective_uid() -> u32 {
    0
}

fn invoking_uid() -> Option<u32> {
    for key in ["PKEXEC_UID", "SUDO_UID"] {
        if let Ok(value) = std::env::var(key)
            && let Ok(uid) = value.trim().parse::<u32>()
        {
            return Some(uid);
        }
    }
    None
}

/// Grant the invoking user read access to ZeroTier's authtoken.secret with a
/// persistent file ACL, so `zerotier-cli` works without root from now on.
fn grant_access_impl(uid_arg: Option<u32>) -> std::result::Result<HelperResponse, Failure> {
    if effective_uid() != 0 {
        return Err(Failure::code(
            "needs_root",
            tr("Root privileges are required to grant ZeroTier access"),
        ));
    }
    let uid = uid_arg.or_else(invoking_uid).ok_or_else(|| {
        Failure::code(
            "unknown_user",
            tr("Cannot determine which user to grant access to (PKEXEC_UID/SUDO_UID missing)"),
        )
    })?;
    if uid == 0 {
        return Err(Failure::code(
            "invalid_user",
            tr("Refusing to grant ZeroTier access to root"),
        ));
    }
    let path = Path::new(ZEROTIER_AUTHTOKEN_PATH);
    if !path.is_file() {
        return Err(Failure::code(
            "authtoken_missing",
            tf(
                "ZeroTier authtoken not found: {0}",
                &[&ZEROTIER_AUTHTOKEN_PATH],
            ),
        ));
    }
    let Some(setfacl) = find_executable("setfacl") else {
        return Err(Failure::code(
            "setfacl_missing",
            tr("setfacl (acl package) is not installed"),
        )
        .with_manual(tr(
            "Install the acl package, then run: sudo setfacl -m u:<uid>:r /var/lib/zerotier-one/authtoken.secret",
        )));
    };
    set_acl_user(&setfacl, path, uid, "r")?;
    // The parent directory must be traversable for the user as well.
    if let Some(dir) = path.parent() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let others_exec = std::fs::metadata(dir)
                .map(|meta| meta.permissions().mode() & 0o001 != 0)
                .unwrap_or(false);
            if !others_exec {
                set_acl_user(&setfacl, dir, uid, "x")?;
            }
        }
    }
    log(&format!(
        "granted user {uid} read access to {ZEROTIER_AUTHTOKEN_PATH}"
    ));
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("grant-access".to_string()),
        message: Some(tf(
            "Read access to {0} granted for user {1}. zerotier-cli now works without root.",
            &[&ZEROTIER_AUTHTOKEN_PATH, &uid],
        )),
        ..Default::default()
    })
}

fn set_acl_user(
    setfacl: &Path,
    target: &Path,
    uid: u32,
    perms: &str,
) -> std::result::Result<(), Failure> {
    let spec = format!("u:{uid}:{perms}");
    let output = Command::new(setfacl)
        .args(["-m", &spec, "--"])
        .arg(target)
        .output()
        .map_err(|error| Failure::new(tf("failed to run setfacl: {0}", &[&error])))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(Failure::code(
        "setfacl_failed",
        tf(
            "setfacl failed: {0}",
            &[&if stderr.is_empty() {
                output.status.to_string()
            } else {
                stderr
            }],
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn write_exec(path: &Path, content: &str) {
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, content).unwrap();
        let mut perms = std::fs::metadata(&tmp).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&tmp, perms).unwrap();
        std::fs::rename(&tmp, path).unwrap();
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("runa-net-helper-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_cli(dir: &Path, network_json: &str) -> PathBuf {
        let script = r#"#!/bin/sh
DIR="$(dirname "$0")"
FLAGS="$DIR/flags"
[ -f "$FLAGS" ] || echo "1 1" > "$FLAGS"
cmd="$1"
case "$cmd" in
  listnetworks)
    if [ -f "$DIR/static-networks" ]; then
      cat "$DIR/static-networks"
      exit 0
    fi
    read d g < "$FLAGS"
    printf '%s\n' "TOKEN"
    ;;
  set)
    shift 2
    read d g < "$FLAGS"
    for arg in "$@"; do
      case "$arg" in
        allowDefault=0) d=0;;
        allowDefault=1) d=1;;
        allowGlobal=0) g=0;;
        allowGlobal=1) g=1;;
      esac
    done
    echo "$d $g" > "$FLAGS"
    echo "200 set OK"
    ;;
  join)
    echo "200 join OK"
    ;;
  *)
    echo "unknown command" >&2
    exit 1
    ;;
esac
"#
        .to_string();
        let script = script.replace(
            "    printf '%s\\n' \"TOKEN\"\n",
            &format!(
                "    printf '{}' | sed \"s/ALLOW_DEFAULT/$d/g; s/ALLOW_GLOBAL/$g/g\"\n",
                network_json.replace('\'', "'\\''")
            ),
        );
        let path = dir.join("zerotier-cli");
        write_exec(&path, &script);
        path
    }

    fn fake_nft(dir: &Path) -> PathBuf {
        let script = r#"#!/bin/sh
DIR="$(dirname "$0")"
if [ "$1" = "-f" ]; then
  cat > "$DIR/nft-script"
  if [ -f "$DIR/nft-fail" ]; then
    echo "nft failure" >&2
    exit 1
  fi
  cp "$DIR/nft-script" "$DIR/table"
  exit 0
fi
case "$1" in
  list)
    if [ -f "$DIR/table" ]; then
      cat "$DIR/table"
      exit 0
    fi
    echo "Error: No such file or directory" >&2
    exit 1
    ;;
  delete)
    rm -f "$DIR/table"
    exit 0
    ;;
esac
exit 1
"#;
        let path = dir.join("nft");
        write_exec(&path, script);
        path
    }

    const PRIVATE_NETWORK: &str = r#"[{"id":"8056c2e21c000001","name":"net","status":"OK","type":"PRIVATE","allowDefault":ALLOW_DEFAULT,"allowGlobal":ALLOW_GLOBAL,"allowManaged":false,"assignedAddresses":["10.147.20.5/24"],"portDeviceName":"ztabc12345","routes":[]}]"#;

    #[test]
    fn parses_fixed_subcommands_and_rejects_extras() {
        assert_eq!(
            Cli::try_parse_from(["runa-net-helper", "status"])
                .unwrap()
                .command,
            CommandArg::Status
        );
        let parsed = Cli::try_parse_from([
            "runa-net-helper",
            "prepare",
            "--network",
            "8056c2e21c000001",
            "--port",
            "25565",
        ])
        .unwrap();
        assert_eq!(
            parsed.command,
            CommandArg::Prepare {
                network: "8056c2e21c000001".into(),
                port: "25565".into()
            }
        );
        assert!(Cli::try_parse_from(["runa-net-helper", "exec", "rm", "-rf", "/"]).is_err());
        assert_eq!(
            Cli::try_parse_from(["runa-net-helper", "grant-access", "--uid", "1000"])
                .unwrap()
                .command,
            CommandArg::GrantAccess { uid: Some(1000) }
        );
        assert_eq!(
            Cli::try_parse_from(["runa-net-helper", "--lang", "en", "status"])
                .unwrap()
                .lang
                .as_deref(),
            Some("en")
        );
        assert!(
            Cli::try_parse_from([
                "runa-net-helper",
                "prepare",
                "--network",
                "8056c2e21c000001",
                "--port",
                "25565",
                "--interface",
                "eth0"
            ])
            .is_err()
        );
    }

    #[test]
    fn nft_script_only_touches_runa_table() {
        let script = nft_script("ztabc12345", 25565);
        assert!(script.contains("table inet runa_net"));
        assert!(script.contains("delete table inet runa_net"));
        assert!(script.contains("iifname \"ztabc12345\" tcp dport 25565 accept"));
        assert!(script.contains("iifname \"ztabc12345\" drop"));
        assert!(script.contains("ct state established,related accept"));
        assert!(!script.contains("flush ruleset"));
        assert!(!script.contains("policy drop"));
        assert_eq!(
            parse_nft_table_port("iifname \"ztabc12345\" tcp dport 25565 accept"),
            Some(25565)
        );
        assert_eq!(parse_nft_table_port("iifname \"ztabc\" drop"), None);
    }

    #[test]
    fn rejects_public_and_access_denied_networks() {
        let public = NetworkInfo {
            id: "8056c2e21c000001".into(),
            status: "OK".into(),
            kind: "PUBLIC".into(),
            assigned_addresses: vec!["10.0.0.2/24".into()],
            interface: Some("ztabc".into()),
            ..Default::default()
        };
        assert_eq!(
            validate_ready(&public).unwrap_err().code,
            Some("public_network")
        );

        let denied = NetworkInfo {
            id: "8056c2e21c000001".into(),
            status: "ACCESS_DENIED".into(),
            kind: "PRIVATE".into(),
            ..Default::default()
        };
        assert_eq!(
            validate_ready(&denied).unwrap_err().code,
            Some("access_denied")
        );
    }

    #[test]
    fn prepare_update_and_reset_with_fake_tools() {
        let dir = temp_dir("flow");
        let network = "8056c2e21c000001";
        let cli = fake_cli(&dir, PRIVATE_NETWORK);
        let nft = fake_nft(&dir);
        let tools = Tools {
            cli: Some(cli),
            nft: Some(nft),
        };
        let state_path = dir.join("state.json");

        let prepared = prepare_impl(&tools, &state_path, network, "25565").unwrap();
        let state = prepared.state.unwrap();
        assert_eq!(state.network, network);
        assert_eq!(state.interface, "ztabc12345");
        assert_eq!(state.port, 25565);
        assert!(state.changed_allow_default);
        assert!(state.changed_allow_global);
        assert_eq!(state.allow_default_before, Some(true));
        assert_eq!(
            std::fs::read_to_string(dir.join("flags")).unwrap().trim(),
            "0 0"
        );
        let script = std::fs::read_to_string(dir.join("nft-script")).unwrap();
        assert!(script.contains("tcp dport 25565"));

        let updated = update_port_impl(&tools, &state_path, "30000").unwrap();
        assert_eq!(updated.state.unwrap().port, 30000);
        let script = std::fs::read_to_string(dir.join("nft-script")).unwrap();
        assert!(script.contains("tcp dport 30000"));
        assert!(!script.contains("tcp dport 25565"));

        let reset = reset_impl(&tools, &state_path).unwrap();
        assert!(reset.ok);
        assert_eq!(
            std::fs::read_to_string(dir.join("flags")).unwrap().trim(),
            "1 1"
        );
        assert!(!state_path.exists());
        assert!(!dir.join("table").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_rolls_back_when_nft_fails_or_public() {
        let dir = temp_dir("rollback");
        let network = "8056c2e21c000001";
        let cli = fake_cli(&dir, PRIVATE_NETWORK);
        let nft = fake_nft(&dir);
        let tools = Tools {
            cli: Some(cli),
            nft: Some(nft),
        };
        let state_path = dir.join("state.json");

        std::fs::write(dir.join("nft-fail"), "1").unwrap();
        let error = prepare_impl(&tools, &state_path, network, "25565").unwrap_err();
        assert_eq!(error.code, Some("nft_failed"));
        assert!(error.manual.unwrap().contains("nft -f"));
        assert_eq!(
            std::fs::read_to_string(dir.join("flags")).unwrap().trim(),
            "1 1"
        );
        assert!(!state_path.exists());

        std::fs::write(
            dir.join("static-networks"),
            r#"[{"id":"8056c2e21c000001","status":"OK","type":"PUBLIC","assignedAddresses":["10.0.0.2/24"],"portDeviceName":"ztabc12345"}]"#,
        )
        .unwrap();
        let _ = std::fs::remove_file(dir.join("nft-fail"));
        let _ = std::fs::remove_file(dir.join("nft-script"));
        let error = prepare_impl(&tools, &state_path, network, "25565").unwrap_err();
        assert_eq!(error.code, Some("public_network"));
        assert!(!dir.join("nft-script").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn join_validates_network_id() {
        let dir = temp_dir("join");
        let cli = fake_cli(&dir, PRIVATE_NETWORK);
        let tools = Tools {
            cli: Some(cli),
            nft: None,
        };
        assert!(join_impl(&tools, "bad;rm").is_err());
        assert!(join_impl(&tools, "8056c2e21c000001").unwrap().ok);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
