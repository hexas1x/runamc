//! Runa privileged network helper (invoked through pkexec, never setuid).
//!
//! Fixed subcommands only: status, join, prepare, update-port, unprepare, reset,
//! grant-access. All external commands are executed without a shell and every
//! argument is validated; nftables changes live in a dedicated `inet runa_net`
//! table and host firewall rules are scoped to the ZeroTier interface.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use runa_core::i18n::{self, Language, tf, tr};
use runa_core::net::{
    AuthtokenStatus, CENTRAL_URL, FIREWALLD_ZONE, FirewallStatus, HelperResponse, HelperState,
    NET_STATE_PATH, NetworkInfo, NftStatus, ZEROTIER_AUTHTOKEN_PATH, find_executable,
    find_zerotier_cli, normalize_network_id, parse_networks, parse_port, validate_interface,
};

const HELPER_VERSION: &str = env!("CARGO_PKG_VERSION");
const NFT_TABLE: &str = "inet runa_net";

#[derive(Parser, Debug)]
#[command(
    name = "runa-net-helper",
    version,
    about = "Privileged network helper for Runa (ZeroTier + firewalls)"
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
    /// Open or close the extra TCP port used by Runa's resource pack host (0 = close)
    PackPort {
        #[arg(long)]
        port: String,
    },
    /// Remove Runa's firewall rules (nftables + host firewall) without touching ZeroTier flags
    Unprepare,
    /// Remove Runa's firewall rules and restore only ZeroTier settings Runa changed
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

#[derive(Default)]
struct FirewallTools {
    firewalld: Option<PathBuf>,
    ufw: Option<PathBuf>,
    iptables: Option<PathBuf>,
    ip6tables: Option<PathBuf>,
}

struct Tools {
    cli: Option<PathBuf>,
    nft: Option<PathBuf>,
    firewalls: FirewallTools,
}

fn discover_tools() -> Tools {
    Tools {
        cli: find_zerotier_cli(),
        nft: find_executable("nft"),
        firewalls: FirewallTools {
            firewalld: find_executable("firewall-cmd"),
            ufw: find_executable("ufw"),
            iptables: find_executable("iptables"),
            ip6tables: find_executable("ip6tables"),
        },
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
        CommandArg::PackPort { port } => pack_port_impl(&tools, state_path, &port),
        CommandArg::Unprepare => unprepare_impl(&tools, state_path),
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

/// TCP ports Runa opens on its ZeroTier interface.
fn open_ports(port: u16, pack_port: Option<u16>) -> Vec<u16> {
    let mut ports = vec![port];
    if let Some(pack) = pack_port
        && pack != port
    {
        ports.push(pack);
    }
    ports
}

fn state_ports(state: &HelperState) -> Vec<u16> {
    open_ports(state.port, state.pack_port)
}

/// Generate an atomic replacement of only `inet runa_net`.
fn nft_script(iface: &str, port: u16, pack_port: Option<u16>) -> String {
    let pack_rule = pack_port
        .filter(|pack| *pack != port)
        .map(|pack| format!("                 iifname \"{iface}\" tcp dport {pack} accept\n"))
        .unwrap_or_default();
    format!(
        "add table {table}\n\
         delete table {table}\n\
         table {table} {{\n\
             chain input {{\n\
                 type filter hook input priority filter; policy accept;\n\
                 iifname \"{iface}\" ct state established,related accept\n\
                 iifname \"{iface}\" meta l4proto {{ icmp, ipv6-icmp }} accept\n\
                 iifname \"{iface}\" tcp dport {port} accept\n\
{pack_rule}\
                 iifname \"{iface}\" drop\n\
             }}\n\
         }}\n",
        table = NFT_TABLE,
        iface = iface,
        port = port,
        pack_rule = pack_rule
    )
}

fn manual_instructions(iface: &str, port: u16, pack_port: Option<u16>) -> String {
    format!(
        "{}\nsudo nft -f - <<'EOF'\n{}EOF",
        tr("Install the nftables package and apply the rules manually:"),
        nft_script(iface, port, pack_port)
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

fn parse_nft_table_interface(table: &str) -> Option<String> {
    for line in table.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        for pair in tokens.windows(2) {
            if pair[0] == "iifname" {
                let name = pair[1].trim_matches('"');
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Host firewalls: firewalld, ufw, iptables/ip6tables
// ---------------------------------------------------------------------------
//
// The `inet runa_net` table protects the ZeroTier interface, but host
// firewalls running their own chains can still drop packets before or after
// it. We detect an active firewall and add a rule scoped strictly to the
// ZeroTier interface. Every add is preceded by a query/check so repeated
// `prepare`/`update-port` calls never duplicate rules.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FirewallKind {
    Firewalld,
    Ufw,
    Iptables,
    Ip6tables,
}

impl FirewallKind {
    fn name(self) -> &'static str {
        match self {
            Self::Firewalld => "firewalld",
            Self::Ufw => "ufw",
            Self::Iptables => "iptables",
            Self::Ip6tables => "ip6tables",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        match name {
            "firewalld" => Some(Self::Firewalld),
            "ufw" => Some(Self::Ufw),
            "iptables" => Some(Self::Iptables),
            "ip6tables" => Some(Self::Ip6tables),
            _ => None,
        }
    }
}

fn output_text(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    } else {
        stderr
    }
}

fn firewalld_active(cmd: &Path) -> (bool, Option<String>) {
    match Command::new(cmd).arg("--state").output() {
        Ok(output) => {
            let text = output_text(&output);
            let lower = text.to_ascii_lowercase();
            if output.status.success() {
                (
                    lower.contains("running") && !lower.contains("not running"),
                    None,
                )
            } else if lower.contains("not running") || lower.contains("inactive") {
                (false, None)
            } else if systemd_unit_active("firewalld") {
                (true, None)
            } else {
                (false, Some(text))
            }
        }
        Err(error) => (false, Some(format!("{error}"))),
    }
}

fn systemd_unit_active(unit: &str) -> bool {
    find_executable("systemctl")
        .and_then(|cmd| {
            Command::new(cmd)
                .args(["is-active", "--quiet", unit])
                .status()
                .ok()
        })
        .is_some_and(|status| status.success())
}

fn ufw_conf_enabled() -> bool {
    let Ok(text) = std::fs::read_to_string("/etc/ufw/ufw.conf") else {
        return false;
    };
    text.lines().any(|line| {
        let line = line.trim();
        line.starts_with("ENABLED=") && line.to_ascii_lowercase().contains("yes")
    })
}

fn ufw_active(cmd: &Path) -> (bool, Option<String>) {
    match Command::new(cmd).arg("status").output() {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
            (text.contains("status: active"), None)
        }
        Ok(output) => {
            let text = output_text(&output);
            if text.to_ascii_lowercase().contains("need to be root") {
                (ufw_conf_enabled(), None)
            } else {
                (false, Some(text))
            }
        }
        Err(error) => (false, Some(format!("{error}"))),
    }
}

fn iptables_chain_active(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        line.starts_with("-A INPUT")
            || line.starts_with("-P INPUT DROP")
            || line.starts_with("-P INPUT REJECT")
    })
}

fn iptables_active(cmd: &Path) -> (bool, Option<String>) {
    match Command::new(cmd).args(["-S", "INPUT"]).output() {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            (iptables_chain_active(&text), None)
        }
        Ok(output) => (false, Some(output_text(&output))),
        Err(error) => (false, Some(format!("{error}"))),
    }
}

/// Installed host firewalls with their detected state. iptables/ip6tables are
/// only considered when neither firewalld nor ufw is active, because those
/// managers own the iptables ruleset.
fn detected_firewalls(tools: &FirewallTools) -> Vec<(FirewallKind, bool, Option<String>)> {
    let mut detected = Vec::new();
    if let Some(cmd) = tools.firewalld.as_deref() {
        let (active, error) = firewalld_active(cmd);
        detected.push((FirewallKind::Firewalld, active, error));
    }
    if let Some(cmd) = tools.ufw.as_deref() {
        let (active, error) = ufw_active(cmd);
        detected.push((FirewallKind::Ufw, active, error));
    }
    let managed = detected.iter().any(|(_, active, _)| *active);
    if !managed {
        if let Some(cmd) = tools.iptables.as_deref() {
            let (active, error) = iptables_active(cmd);
            detected.push((FirewallKind::Iptables, active, error));
        }
        if let Some(cmd) = tools.ip6tables.as_deref() {
            let (active, error) = iptables_active(cmd);
            detected.push((FirewallKind::Ip6tables, active, error));
        }
    }
    detected
}

fn active_firewalls(tools: &FirewallTools) -> Vec<FirewallKind> {
    detected_firewalls(tools)
        .into_iter()
        .filter(|(_, active, _)| *active)
        .map(|(kind, _, _)| kind)
        .collect()
}

fn firewall_statuses(tools: &FirewallTools, state: Option<&HelperState>) -> Vec<FirewallStatus> {
    detected_firewalls(tools)
        .into_iter()
        .map(|(kind, active, error)| {
            let rule_present = match (active, state) {
                (true, Some(state)) => {
                    firewall_rule_present(kind, tools, &state.interface, state.port).ok()
                }
                _ => None,
            };
            FirewallStatus {
                name: kind.name().to_string(),
                available: true,
                active,
                rule_present,
                port: state.map(|state| state.port),
                interface: state.map(|state| state.interface.clone()),
                error,
            }
        })
        .collect()
}

fn firewalld_run(cmd: &Path, args: &[&str]) -> std::result::Result<String, Failure> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run firewall-cmd: {0}", &[&error])))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let text = output_text(&output);
        Err(Failure::new(tf(
            "firewall-cmd failed: {0}",
            &[&if text.is_empty() {
                output.status.to_string()
            } else {
                text
            }],
        )))
    }
}

fn firewalld_query(cmd: &Path, args: &[&str]) -> std::result::Result<bool, Failure> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run firewall-cmd: {0}", &[&error])))?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => {
            let text = output_text(&output);
            Err(Failure::new(tf(
                "firewall-cmd failed: {0}",
                &[&if text.is_empty() {
                    output.status.to_string()
                } else {
                    text
                }],
            )))
        }
    }
}

fn firewalld_has_zone(zones: &str, zone: &str) -> bool {
    zones.split_whitespace().any(|item| item == zone)
}

fn firewalld_zone_arg() -> String {
    format!("--zone={FIREWALLD_ZONE}")
}

fn firewalld_ensure_zone(cmd: &Path) -> std::result::Result<(), Failure> {
    let zones = firewalld_run(cmd, &["--permanent", "--get-zones"])?;
    if !firewalld_has_zone(&zones, FIREWALLD_ZONE) {
        firewalld_run(
            cmd,
            &["--permanent", &format!("--new-zone={FIREWALLD_ZONE}")],
        )?;
    }
    Ok(())
}

fn firewalld_apply(cmd: &Path, iface: &str, port: u16) -> std::result::Result<(), Failure> {
    firewalld_ensure_zone(cmd)?;
    let zone = firewalld_zone_arg();
    if !firewalld_query(cmd, &["--permanent", &zone, "--query-interface", iface])? {
        firewalld_run(cmd, &["--permanent", &zone, "--add-interface", iface])?;
    }
    let port_spec = format!("{port}/tcp");
    if !firewalld_query(cmd, &["--permanent", &zone, "--query-port", &port_spec])? {
        firewalld_run(cmd, &["--permanent", &zone, "--add-port", &port_spec])?;
    }
    firewalld_run(cmd, &["--reload"])?;
    Ok(())
}

fn firewalld_rule_present(
    cmd: &Path,
    iface: &str,
    port: u16,
) -> std::result::Result<bool, Failure> {
    let zones = firewalld_run(cmd, &["--permanent", "--get-zones"])?;
    if !firewalld_has_zone(&zones, FIREWALLD_ZONE) {
        return Ok(false);
    }
    let zone = firewalld_zone_arg();
    let interface_ok = firewalld_query(cmd, &["--permanent", &zone, "--query-interface", iface])?;
    let port_spec = format!("{port}/tcp");
    let port_ok = firewalld_query(cmd, &["--permanent", &zone, "--query-port", &port_spec])?;
    Ok(interface_ok && port_ok)
}

/// Find which explicit firewalld zone the interface is bound to before Runa
/// moves it to its own zone. `None` means no explicit binding.
fn detect_previous_firewalld_zone(tools: &FirewallTools, iface: &str) -> Option<String> {
    let cmd = tools.firewalld.as_deref()?;
    let (active, _) = firewalld_active(cmd);
    if !active {
        return None;
    }
    let zones = firewalld_run(cmd, &["--permanent", "--get-zones"]).ok()?;
    for zone in zones.split_whitespace() {
        if zone == FIREWALLD_ZONE {
            continue;
        }
        let zone_arg = format!("--zone={zone}");
        if firewalld_query(cmd, &["--permanent", &zone_arg, "--query-interface", iface]).ok()? {
            return Some(zone.to_string());
        }
    }
    None
}

fn firewalld_remove(
    cmd: &Path,
    iface: &str,
    port: u16,
    previous_zone: Option<&str>,
) -> std::result::Result<(), Failure> {
    let (active, _) = firewalld_active(cmd);
    if !active {
        // firewalld is not running, so nothing is being blocked right now.
        return Ok(());
    }
    let zones = firewalld_run(cmd, &["--permanent", "--get-zones"])?;
    if !firewalld_has_zone(&zones, FIREWALLD_ZONE) {
        return Ok(());
    }
    let zone = firewalld_zone_arg();
    if firewalld_query(cmd, &["--permanent", &zone, "--query-interface", iface])? {
        firewalld_run(cmd, &["--permanent", &zone, "--remove-interface", iface])?;
    }
    let port_spec = format!("{port}/tcp");
    if firewalld_query(cmd, &["--permanent", &zone, "--query-port", &port_spec])? {
        firewalld_run(cmd, &["--permanent", &zone, "--remove-port", &port_spec])?;
    }
    if let Some(previous) = previous_zone.filter(|zone| *zone != FIREWALLD_ZONE) {
        let previous_arg = format!("--zone={previous}");
        if !firewalld_query(
            cmd,
            &["--permanent", &previous_arg, "--query-interface", iface],
        )? {
            let _ = firewalld_run(
                cmd,
                &["--permanent", &previous_arg, "--add-interface", iface],
            );
        }
    }
    // Delete the zone only when it is empty; ignore failures if someone else
    // added entries to it.
    let _ = firewalld_run(
        cmd,
        &["--permanent", &format!("--delete-zone={FIREWALLD_ZONE}")],
    );
    firewalld_run(cmd, &["--reload"])?;
    Ok(())
}

/// Remove one port from Runa's firewalld zone without touching the interface.
fn firewalld_remove_port(cmd: &Path, port: u16) -> std::result::Result<(), Failure> {
    let (active, _) = firewalld_active(cmd);
    if !active {
        return Ok(());
    }
    let zones = firewalld_run(cmd, &["--permanent", "--get-zones"])?;
    if !firewalld_has_zone(&zones, FIREWALLD_ZONE) {
        return Ok(());
    }
    let zone = firewalld_zone_arg();
    let port_spec = format!("{port}/tcp");
    if firewalld_query(cmd, &["--permanent", &zone, "--query-port", &port_spec])? {
        firewalld_run(cmd, &["--permanent", &zone, "--remove-port", &port_spec])?;
        firewalld_run(cmd, &["--reload"])?;
    }
    Ok(())
}

fn ufw_rule_line(iface: &str, port: u16) -> String {
    format!("allow in on {iface} to any port {port} proto tcp")
}

fn normalize_rule_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ufw_added_has_rule(text: &str, iface: &str, port: u16) -> bool {
    let needle = normalize_rule_line(&ufw_rule_line(iface, port));
    text.lines().any(|line| {
        let line = normalize_rule_line(line);
        line == needle || line == format!("ufw {needle}")
    })
}

fn ufw_run(cmd: &Path, args: &[String]) -> std::result::Result<String, Failure> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run ufw: {0}", &[&error])))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let text = output_text(&output);
        Err(Failure::new(tf(
            "ufw failed: {0}",
            &[&if text.is_empty() {
                output.status.to_string()
            } else {
                text
            }],
        )))
    }
}

fn ufw_rule_present(cmd: &Path, iface: &str, port: u16) -> std::result::Result<bool, Failure> {
    let shown = ufw_run(cmd, &["show".to_string(), "added".to_string()])?;
    Ok(ufw_added_has_rule(&shown, iface, port))
}

fn ufw_rule_args(iface: &str, port: u16) -> Vec<String> {
    vec![
        "allow".to_string(),
        "in".to_string(),
        "on".to_string(),
        iface.to_string(),
        "to".to_string(),
        "any".to_string(),
        "port".to_string(),
        port.to_string(),
        "proto".to_string(),
        "tcp".to_string(),
    ]
}

fn ufw_apply(cmd: &Path, iface: &str, port: u16) -> std::result::Result<(), Failure> {
    if !ufw_rule_present(cmd, iface, port)? {
        ufw_run(cmd, &ufw_rule_args(iface, port))?;
    }
    Ok(())
}

fn ufw_remove(cmd: &Path, iface: &str, port: u16) -> std::result::Result<(), Failure> {
    let (active, _) = ufw_active(cmd);
    if !active {
        return Ok(());
    }
    if ufw_rule_present(cmd, iface, port)? {
        let mut args = vec!["--force".to_string(), "delete".to_string()];
        args.extend(ufw_rule_args(iface, port));
        ufw_run(cmd, &args)?;
    }
    Ok(())
}

fn iptables_rule_tail(iface: &str, port: u16) -> Vec<String> {
    vec![
        "-i".to_string(),
        iface.to_string(),
        "-p".to_string(),
        "tcp".to_string(),
        "--dport".to_string(),
        port.to_string(),
        "-j".to_string(),
        "ACCEPT".to_string(),
    ]
}

fn iptables_run(cmd: &Path, args: &[String]) -> std::result::Result<String, Failure> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run {0}: {1}", &[&cmd.display(), &error])))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let text = output_text(&output);
        Err(Failure::new(tf(
            "{0} failed: {1}",
            &[
                &cmd.display(),
                &if text.is_empty() {
                    output.status.to_string()
                } else {
                    text
                },
            ],
        )))
    }
}

fn iptables_check(cmd: &Path, iface: &str, port: u16) -> std::result::Result<bool, Failure> {
    let mut args = vec!["-C".to_string(), "INPUT".to_string()];
    args.extend(iptables_rule_tail(iface, port));
    let output = Command::new(cmd)
        .args(&args)
        .output()
        .map_err(|error| Failure::new(tf("failed to run {0}: {1}", &[&cmd.display(), &error])))?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => {
            let text = output_text(&output);
            Err(Failure::new(tf(
                "{0} failed: {1}",
                &[
                    &cmd.display(),
                    &if text.is_empty() {
                        output.status.to_string()
                    } else {
                        text
                    },
                ],
            )))
        }
    }
}

fn iptables_apply(cmd: &Path, iface: &str, port: u16) -> std::result::Result<(), Failure> {
    if !iptables_check(cmd, iface, port)? {
        let mut args = vec!["-I".to_string(), "INPUT".to_string(), "1".to_string()];
        args.extend(iptables_rule_tail(iface, port));
        iptables_run(cmd, &args)?;
    }
    Ok(())
}

fn iptables_remove(cmd: &Path, iface: &str, port: u16) -> std::result::Result<(), Failure> {
    for _ in 0..8 {
        if !iptables_check(cmd, iface, port)? {
            return Ok(());
        }
        let mut args = vec!["-D".to_string(), "INPUT".to_string()];
        args.extend(iptables_rule_tail(iface, port));
        iptables_run(cmd, &args)?;
    }
    Ok(())
}

fn apply_firewall(
    kind: FirewallKind,
    tools: &FirewallTools,
    iface: &str,
    port: u16,
) -> std::result::Result<(), Failure> {
    match kind {
        FirewallKind::Firewalld => match tools.firewalld.as_deref() {
            Some(cmd) => firewalld_apply(cmd, iface, port),
            None => Ok(()),
        },
        FirewallKind::Ufw => match tools.ufw.as_deref() {
            Some(cmd) => ufw_apply(cmd, iface, port),
            None => Ok(()),
        },
        FirewallKind::Iptables => match tools.iptables.as_deref() {
            Some(cmd) => iptables_apply(cmd, iface, port),
            None => Ok(()),
        },
        FirewallKind::Ip6tables => match tools.ip6tables.as_deref() {
            Some(cmd) => iptables_apply(cmd, iface, port),
            None => Ok(()),
        },
    }
}

fn remove_firewall(
    kind: FirewallKind,
    tools: &FirewallTools,
    iface: &str,
    port: u16,
    previous_zone: Option<&str>,
) -> std::result::Result<(), Failure> {
    match kind {
        FirewallKind::Firewalld => match tools.firewalld.as_deref() {
            Some(cmd) => firewalld_remove(cmd, iface, port, previous_zone),
            None => Ok(()),
        },
        FirewallKind::Ufw => match tools.ufw.as_deref() {
            Some(cmd) => ufw_remove(cmd, iface, port),
            None => Ok(()),
        },
        FirewallKind::Iptables => match tools.iptables.as_deref() {
            Some(cmd) => iptables_remove(cmd, iface, port),
            None => Ok(()),
        },
        FirewallKind::Ip6tables => match tools.ip6tables.as_deref() {
            Some(cmd) => iptables_remove(cmd, iface, port),
            None => Ok(()),
        },
    }
}

fn firewall_rule_present(
    kind: FirewallKind,
    tools: &FirewallTools,
    iface: &str,
    port: u16,
) -> std::result::Result<bool, Failure> {
    match kind {
        FirewallKind::Firewalld => match tools.firewalld.as_deref() {
            Some(cmd) => firewalld_rule_present(cmd, iface, port),
            None => Ok(false),
        },
        FirewallKind::Ufw => match tools.ufw.as_deref() {
            Some(cmd) => ufw_rule_present(cmd, iface, port),
            None => Ok(false),
        },
        FirewallKind::Iptables => match tools.iptables.as_deref() {
            Some(cmd) => iptables_check(cmd, iface, port),
            None => Ok(false),
        },
        FirewallKind::Ip6tables => match tools.ip6tables.as_deref() {
            Some(cmd) => iptables_check(cmd, iface, port),
            None => Ok(false),
        },
    }
}

fn firewall_manual(kind: FirewallKind, iface: &str, port: u16) -> String {
    let commands = match kind {
        FirewallKind::Firewalld => format!(
            "sudo firewall-cmd --permanent --new-zone={zone}\n\
             sudo firewall-cmd --permanent --zone={zone} --add-interface={iface}\n\
             sudo firewall-cmd --permanent --zone={zone} --add-port={port}/tcp\n\
             sudo firewall-cmd --reload",
            zone = FIREWALLD_ZONE,
            iface = iface,
            port = port,
        ),
        FirewallKind::Ufw => {
            format!("sudo ufw allow in on {iface} to any port {port} proto tcp")
        }
        FirewallKind::Iptables => {
            format!("sudo iptables -I INPUT 1 -i {iface} -p tcp --dport {port} -j ACCEPT")
        }
        FirewallKind::Ip6tables => {
            format!("sudo ip6tables -I INPUT 1 -i {iface} -p tcp --dport {port} -j ACCEPT")
        }
    };
    format!("{}\n{commands}", tr("Apply the firewall rule manually:"))
}

fn remove_state_firewalls(tools: &FirewallTools, state: &HelperState) -> Vec<String> {
    let mut errors = Vec::new();
    for name in &state.firewalls {
        let Some(kind) = FirewallKind::from_name(name) else {
            continue;
        };
        for port in state_ports(state) {
            if let Err(error) = remove_firewall(
                kind,
                tools,
                &state.interface,
                port,
                state.firewalld_previous_zone.as_deref(),
            ) {
                errors.push(tf(
                    "Failed to remove firewall {0}: {1}",
                    &[&kind.name(), &error.message],
                ));
            }
        }
    }
    errors
}

fn restore_state_firewalls(tools: &FirewallTools, state: &HelperState) {
    for name in &state.firewalls {
        if let Some(kind) = FirewallKind::from_name(name) {
            for port in state_ports(state) {
                let _ = apply_firewall(kind, tools, &state.interface, port);
            }
        }
    }
}

fn apply_firewall_ports(
    kind: FirewallKind,
    tools: &FirewallTools,
    iface: &str,
    ports: &[u16],
) -> std::result::Result<(), Failure> {
    for port in ports {
        apply_firewall(kind, tools, iface, *port)?;
    }
    Ok(())
}

fn remove_firewall_ports(
    kind: FirewallKind,
    tools: &FirewallTools,
    iface: &str,
    ports: &[u16],
    previous_zone: Option<&str>,
) {
    for port in ports {
        let _ = remove_firewall(kind, tools, iface, *port, previous_zone);
    }
}

fn rollback_applied_firewalls(
    tools: &FirewallTools,
    applied: &[FirewallKind],
    iface: &str,
    ports: &[u16],
    previous_zone: Option<&str>,
) {
    for kind in applied.iter().rev() {
        remove_firewall_ports(*kind, tools, iface, ports, previous_zone);
    }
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
    let firewalls = firewall_statuses(&tools.firewalls, state.as_ref());
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("status".to_string()),
        message,
        state,
        nft: Some(nft),
        firewalls,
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
    let old_applied = old_state.as_ref().filter(|state| state.applied);
    let same_network = old_state
        .as_ref()
        .filter(|state| state.applied && state.network.eq_ignore_ascii_case(&network));
    // Re-preparing resets any pack host port so a stale rule never survives.
    let pack_port = None;
    let ports = open_ports(port, pack_port);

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

    let script = nft_script(&iface, port, pack_port);
    let Some(nft) = tools.nft.as_deref() else {
        rollback_new_flags();
        return Err(Failure::code(
            "nft_missing",
            tr("nftables (nft) is not installed — Runa rules were not applied"),
        )
        .with_manual(manual_instructions(&iface, port, pack_port)));
    };

    // Remove old host firewall rules for the previous interface/port before
    // installing the new ones (each add is preceded by a query, so no duplicates).
    if let Some(old) = old_applied {
        for warning in remove_state_firewalls(&tools.firewalls, old) {
            log(&format!("warning: {warning}"));
        }
    }

    let restore_old_rules = || {
        if let Some(old) = old_applied {
            let _ = nft_apply(nft, &nft_script(&old.interface, old.port, old.pack_port));
            restore_state_firewalls(&tools.firewalls, old);
        } else {
            let _ = nft_delete_table(nft);
        }
    };

    if let Err(error) = nft_apply(nft, &script) {
        restore_old_rules();
        rollback_new_flags();
        return Err(Failure::code(
            "nft_failed",
            tf("Failed to apply nftables rules: {0}", &[&error.message]),
        )
        .with_manual(manual_instructions(&iface, port, pack_port)));
    }

    let active = active_firewalls(&tools.firewalls);
    let mut previous_zone: Option<String> = None;
    let mut applied: Vec<FirewallKind> = Vec::new();
    for kind in &active {
        if *kind == FirewallKind::Firewalld && previous_zone.is_none() {
            previous_zone = detect_previous_firewalld_zone(&tools.firewalls, &iface);
        }
        if let Err(error) = apply_firewall_ports(*kind, &tools.firewalls, &iface, &ports) {
            rollback_applied_firewalls(
                &tools.firewalls,
                &applied,
                &iface,
                &ports,
                previous_zone.as_deref(),
            );
            restore_old_rules();
            rollback_new_flags();
            return Err(Failure::code(
                "firewall_failed",
                tf(
                    "Failed to configure firewall {0}: {1}",
                    &[&kind.name(), &error.message],
                ),
            )
            .with_manual(firewall_manual(*kind, &iface, port)));
        }
        applied.push(*kind);
    }

    let firewalls: Vec<String> = applied.iter().map(|kind| kind.name().to_string()).collect();
    let state = HelperState {
        network: network.clone(),
        interface: iface.clone(),
        port,
        pack_port,
        applied: true,
        allow_default_before: before_default,
        allow_global_before: before_global,
        changed_allow_default: changed_default,
        changed_allow_global: changed_global,
        firewalls: firewalls.clone(),
        firewalld_previous_zone: if applied.contains(&FirewallKind::Firewalld) {
            previous_zone.clone()
        } else {
            None
        },
        updated_at: unix_now(),
    };
    if let Err(error) = save_state(state_path, &state) {
        rollback_applied_firewalls(
            &tools.firewalls,
            &applied,
            &iface,
            &ports,
            previous_zone.as_deref(),
        );
        restore_old_rules();
        rollback_new_flags();
        return Err(Failure::new(tf(
            "Failed to save helper state: {0}",
            &[&format!("{error:#}")],
        )));
    }

    let firewall_list = firewalls.join(", ");
    log(&format!(
        "prepared network {network} on {iface}, TCP {port} allowed{}",
        if firewalls.is_empty() {
            String::new()
        } else {
            format!(" ({firewall_list})")
        }
    ));
    let message = if firewalls.is_empty() {
        tf(
            "Network {0} is prepared: TCP {1} is open only on {2}",
            &[&network, &port, &iface],
        )
    } else {
        tf(
            "Network {0} is prepared: TCP {1} is open only on {2} ({3})",
            &[&network, &port, &iface, &firewall_list],
        )
    };
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("prepare".to_string()),
        message: Some(message),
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

    let pack_port = state.pack_port;
    let nft = tools.nft.as_deref().ok_or_else(|| {
        Failure::code("nft_missing", tr("nftables (nft) is not installed"))
            .with_manual(manual_instructions(&iface, port, pack_port))
    })?;
    let old_port = state.port;
    let old_pack = state.pack_port;
    let old_iface = state.interface.clone();
    let old_firewalls = state.firewalls.clone();
    let old_previous_zone = state.firewalld_previous_zone.clone();
    let ports = open_ports(port, pack_port);
    let old_ports = open_ports(old_port, old_pack);

    let script = nft_script(&iface, port, pack_port);
    if let Err(error) = nft_apply(nft, &script) {
        return Err(Failure::code(
            "nft_failed",
            tf("Failed to update the nftables port: {0}", &[&error.message]),
        )
        .with_manual(manual_instructions(&iface, port, pack_port)));
    }

    for name in &old_firewalls {
        if let Some(kind) = FirewallKind::from_name(name) {
            for old_port in &old_ports {
                if let Err(error) = remove_firewall(
                    kind,
                    &tools.firewalls,
                    &old_iface,
                    *old_port,
                    old_previous_zone.as_deref(),
                ) {
                    log(&format!(
                        "warning: failed to remove previous {} rule: {}",
                        kind.name(),
                        error.message
                    ));
                }
            }
        }
    }

    let active = active_firewalls(&tools.firewalls);
    let mut previous_zone = old_previous_zone;
    if active.contains(&FirewallKind::Firewalld) && previous_zone.is_none() {
        previous_zone = detect_previous_firewalld_zone(&tools.firewalls, &iface);
    }
    let restore_old_firewalls = || {
        for name in &old_firewalls {
            if let Some(kind) = FirewallKind::from_name(name) {
                let _ = apply_firewall_ports(kind, &tools.firewalls, &old_iface, &old_ports);
            }
        }
    };
    let mut applied: Vec<FirewallKind> = Vec::new();
    for kind in &active {
        if let Err(error) = apply_firewall_ports(*kind, &tools.firewalls, &iface, &ports) {
            rollback_applied_firewalls(
                &tools.firewalls,
                &applied,
                &iface,
                &ports,
                previous_zone.as_deref(),
            );
            let _ = nft_apply(nft, &nft_script(&old_iface, old_port, old_pack));
            restore_old_firewalls();
            return Err(Failure::code(
                "firewall_failed",
                tf(
                    "Failed to configure firewall {0}: {1}",
                    &[&kind.name(), &error.message],
                ),
            )
            .with_manual(firewall_manual(*kind, &iface, port)));
        }
        applied.push(*kind);
    }

    state.interface = iface;
    state.port = port;
    state.firewalls = applied.iter().map(|kind| kind.name().to_string()).collect();
    state.firewalld_previous_zone = if applied.contains(&FirewallKind::Firewalld) {
        previous_zone
    } else {
        None
    };
    state.updated_at = unix_now();
    if let Err(error) = save_state(state_path, &state) {
        rollback_applied_firewalls(
            &tools.firewalls,
            &applied,
            &state.interface,
            &ports,
            state.firewalld_previous_zone.as_deref(),
        );
        let _ = nft_apply(nft, &nft_script(&old_iface, old_port, old_pack));
        restore_old_firewalls();
        return Err(Failure::new(tf(
            "Failed to save helper state: {0}",
            &[&format!("{error:#}")],
        )));
    }
    log(&format!(
        "updated firewall port for {} to TCP {port}",
        state.network
    ));
    let message = if state.firewalls.is_empty() {
        tf(
            "Runa rule updated: TCP {0} on {1}",
            &[&port, &state.interface],
        )
    } else {
        let list = state.firewalls.join(", ");
        tf(
            "Runa rule updated: TCP {0} on {1} ({2})",
            &[&port, &state.interface, &list],
        )
    };
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("update-port".to_string()),
        message: Some(message),
        state: Some(state),
        ..Default::default()
    })
}

/// Remove host firewall rules and the `inet runa_net` table. Returns a list of
/// errors instead of aborting so every layer is attempted.
fn remove_pack_firewall_port(
    kind: FirewallKind,
    tools: &Tools,
    iface: &str,
    port: u16,
) -> std::result::Result<(), Failure> {
    match kind {
        FirewallKind::Firewalld => match tools.firewalls.firewalld.as_deref() {
            Some(cmd) => firewalld_remove_port(cmd, port),
            None => Ok(()),
        },
        _ => remove_firewall(kind, &tools.firewalls, iface, port, None),
    }
}

fn pack_port_response(state: &HelperState, new_port: Option<u16>) -> HelperResponse {
    let message = match new_port {
        Some(port) => tf(
            "Resource pack host TCP port {0} is open on {1}",
            &[&port, &state.interface],
        ),
        None => tr("Resource pack host port closed").to_string(),
    };
    HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("pack-port".to_string()),
        message: Some(message),
        state: Some(state.clone()),
        ..Default::default()
    }
}

/// Open (or close with `0`) the extra TCP port of Runa's resource pack host
/// without touching the Minecraft port, interface or ZeroTier flags.
fn pack_port_impl(
    tools: &Tools,
    state_path: &Path,
    port_raw: &str,
) -> std::result::Result<HelperResponse, Failure> {
    let new_port = match port_raw.trim() {
        "0" | "" => None,
        value => Some(
            parse_port(value)
                .map_err(|error| Failure::code("invalid_port", format!("{error:#}")))?,
        ),
    };
    let mut state = load_state_checked(state_path)?
        .filter(|state| state.applied)
        .ok_or_else(|| {
            Failure::code(
                "not_prepared",
                tr("The network is not prepared yet — run prepare first"),
            )
        })?;
    let old_port = state.pack_port;
    if old_port == new_port {
        return Ok(pack_port_response(&state, new_port));
    }
    let iface = state.interface.clone();
    let nft = tools
        .nft
        .as_deref()
        .ok_or_else(|| Failure::code("nft_missing", tr("nftables (nft) is not installed")))?;
    let old_script = nft_script(&iface, state.port, old_port);
    let new_script = nft_script(&iface, state.port, new_port);
    nft_apply(nft, &new_script).map_err(|error| {
        Failure::code(
            "nft_failed",
            tf("Failed to update nftables: {0}", &[&error.message]),
        )
    })?;

    let rollback_firewalls =
        |changed: &[FirewallKind], iface: &str, old: Option<u16>, new: Option<u16>| {
            for kind in changed.iter().rev() {
                if let Some(port) = new {
                    let _ = remove_pack_firewall_port(*kind, tools, iface, port);
                }
                if let Some(port) = old {
                    let _ = apply_firewall(*kind, &tools.firewalls, iface, port);
                }
            }
        };
    let mut changed: Vec<FirewallKind> = Vec::new();
    for name in state.firewalls.clone() {
        let Some(kind) = FirewallKind::from_name(&name) else {
            continue;
        };
        if let Some(port) = old_port
            && let Err(error) = remove_pack_firewall_port(kind, tools, &iface, port)
        {
            log(&format!(
                "warning: failed to remove pack host {} rule: {}",
                kind.name(),
                error.message
            ));
        }
        if let Some(port) = new_port
            && let Err(error) = apply_firewall(kind, &tools.firewalls, &iface, port)
        {
            let _ = remove_pack_firewall_port(kind, tools, &iface, port);
            if let Some(old) = old_port {
                let _ = apply_firewall(kind, &tools.firewalls, &iface, old);
            }
            rollback_firewalls(&changed, &iface, old_port, new_port);
            let _ = nft_apply(nft, &old_script);
            return Err(Failure::code(
                "firewall_failed",
                tf(
                    "Failed to configure firewall {0}: {1}",
                    &[&kind.name(), &error.message],
                ),
            )
            .with_manual(firewall_manual(kind, &iface, port)));
        }
        changed.push(kind);
    }

    state.pack_port = new_port;
    state.updated_at = unix_now();
    if let Err(error) = save_state(state_path, &state) {
        rollback_firewalls(&changed, &iface, old_port, new_port);
        let _ = nft_apply(nft, &old_script);
        return Err(Failure::new(tf(
            "Failed to save helper state: {0}",
            &[&format!("{error:#}")],
        )));
    }
    log(&match new_port {
        Some(port) => format!("pack host TCP port {port} opened on {iface}"),
        None => format!("pack host port closed on {iface}"),
    });
    Ok(pack_port_response(&state, new_port))
}

fn cleanup_rules(tools: &Tools, state: Option<&HelperState>) -> Vec<String> {
    let mut errors = Vec::new();

    let (iface, ports) = if let Some(state) = state {
        (Some(state.interface.clone()), state_ports(state))
    } else {
        match tools.nft.as_deref().map(nft_table_check) {
            Some(TableCheck::Present(text)) => (
                parse_nft_table_interface(&text),
                parse_nft_table_port(&text).into_iter().collect::<Vec<_>>(),
            ),
            _ => (None, Vec::new()),
        }
    };

    if let Some(iface) = iface.as_deref()
        && !ports.is_empty()
    {
        let mut names: Vec<String> = state
            .map(|state| state.firewalls.clone())
            .unwrap_or_default();
        for (kind, _, _) in detected_firewalls(&tools.firewalls) {
            let name = kind.name().to_string();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let previous_zone = state.and_then(|state| state.firewalld_previous_zone.as_deref());
        for name in names {
            let Some(kind) = FirewallKind::from_name(&name) else {
                continue;
            };
            for port in &ports {
                if let Err(error) =
                    remove_firewall(kind, &tools.firewalls, iface, *port, previous_zone)
                {
                    errors.push(tf(
                        "Failed to remove firewall {0}: {1}",
                        &[&kind.name(), &error.message],
                    ));
                }
            }
        }
    }

    if let Some(nft) = tools.nft.as_deref() {
        if let Err(error) = nft_delete_table(nft) {
            errors.push(error.message);
        }
    } else if state.is_some_and(|state| state.applied) {
        errors.push(tr("nft not found — delete the inet runa_net table manually").to_string());
    }

    errors
}

fn unprepare_impl(
    tools: &Tools,
    state_path: &Path,
) -> std::result::Result<HelperResponse, Failure> {
    let state = load_state_checked(state_path)?;
    let errors = cleanup_rules(tools, state.as_ref());
    if !errors.is_empty() {
        return Err(Failure::new(tf(
            "Unprepare was incomplete: {0}",
            &[&errors.join("; ")],
        )));
    }
    let mut updated_state = None;
    if let Some(mut state) = state {
        state.applied = false;
        state.firewalls.clear();
        state.firewalld_previous_zone = None;
        state.updated_at = unix_now();
        save_state(state_path, &state)?;
        updated_state = Some(state);
    }
    log("unprepared: Runa firewall rules removed, ZeroTier flags kept");
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("unprepare".to_string()),
        message: Some(tr("Runa firewall rules removed; ZeroTier settings were kept").to_string()),
        state: updated_state,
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
    let mut errors = cleanup_rules(tools, state.as_ref());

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
    log("reset complete: runa_net and host firewall rules removed, ZeroTier flags restored");
    Ok(HelperResponse {
        ok: true,
        helper_version: Some(HELPER_VERSION.to_string()),
        action: Some("reset".to_string()),
        message: Some(
            tr("Runa settings reset: firewall rules are removed and ZeroTier flags are restored")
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

    fn fake_ufw(dir: &Path) -> PathBuf {
        let script = r#"#!/bin/sh
DIR="$(dirname "$0")"
RULES="$DIR/ufw-rules"
case "$1" in
  status)
    echo "Status: active"
    ;;
  show)
    echo "Added user rules (see 'ufw status' for running rules):"
    if [ -f "$RULES" ]; then cat "$RULES"; fi
    ;;
  --force)
    shift
    if [ "$1" = "delete" ]; then
      shift
      line="ufw $*"
      if [ -f "$RULES" ]; then
        grep -vxF "$line" "$RULES" > "$RULES.tmp" || true
        mv "$RULES.tmp" "$RULES"
      fi
    fi
    ;;
  allow)
    line="ufw $*"
    if ! grep -qxF "$line" "$RULES" 2>/dev/null; then
      echo "$line" >> "$RULES"
    fi
    ;;
esac
exit 0
"#;
        let path = dir.join("ufw");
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
        let script = nft_script("ztabc12345", 25565, None);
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
        assert_eq!(
            parse_nft_table_interface("iifname \"ztabc12345\" tcp dport 25565 accept"),
            Some("ztabc12345".into())
        );
    }

    #[test]
    fn detects_firewall_outputs() {
        assert!(firewalld_has_zone("public runa trusted", "runa"));
        assert!(!firewalld_has_zone("public trusted", "runa"));
        assert!(ufw_added_has_rule(
            "Added user rules (see 'ufw status' for running rules):\nufw allow in on ztabc12345 to any port 25565 proto tcp",
            "ztabc12345",
            25565
        ));
        assert!(!ufw_added_has_rule(
            "ufw allow in on eth0 to any port 25565 proto tcp",
            "ztabc12345",
            25565
        ));
        assert!(iptables_chain_active("-P INPUT DROP\n"));
        assert!(iptables_chain_active(
            "-P INPUT ACCEPT\n-A INPUT -i zt0 -p tcp --dport 1 -j ACCEPT"
        ));
        assert!(!iptables_chain_active("-P INPUT ACCEPT\n"));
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
            firewalls: FirewallTools::default(),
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

        let pack = pack_port_impl(&tools, &state_path, "30001").unwrap();
        assert_eq!(pack.state.unwrap().pack_port, Some(30001));
        let script = std::fs::read_to_string(dir.join("nft-script")).unwrap();
        assert!(script.contains("tcp dport 30000"));
        assert!(script.contains("tcp dport 30001"));

        let closed = pack_port_impl(&tools, &state_path, "0").unwrap();
        assert_eq!(closed.state.unwrap().pack_port, None);
        let script = std::fs::read_to_string(dir.join("nft-script")).unwrap();
        assert!(script.contains("tcp dport 30000"));
        assert!(!script.contains("tcp dport 30001"));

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
            firewalls: FirewallTools::default(),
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
            firewalls: FirewallTools::default(),
        };
        assert!(join_impl(&tools, "bad;rm").is_err());
        assert!(join_impl(&tools, "8056c2e21c000001").unwrap().ok);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn firewall_rules_are_interface_scoped_unique_and_removable() {
        let dir = temp_dir("ufw");
        let network = "8056c2e21c000001";
        let cli = fake_cli(&dir, PRIVATE_NETWORK);
        let nft = fake_nft(&dir);
        let ufw = fake_ufw(&dir);
        let tools = Tools {
            cli: Some(cli),
            nft: Some(nft),
            firewalls: FirewallTools {
                ufw: Some(ufw),
                ..Default::default()
            },
        };
        let state_path = dir.join("state.json");

        let prepared = prepare_impl(&tools, &state_path, network, "25565").unwrap();
        let state = prepared.state.unwrap();
        assert_eq!(state.firewalls, vec!["ufw".to_string()]);
        let rules = std::fs::read_to_string(dir.join("ufw-rules")).unwrap();
        assert_eq!(
            rules.lines().filter(|line| line.contains("25565")).count(),
            1
        );
        assert!(rules.contains("ufw allow in on ztabc12345 to any port 25565 proto tcp"));
        assert!(rules.lines().all(|line| !line.contains("eth0")));

        prepare_impl(&tools, &state_path, network, "25565").unwrap();
        let rules = std::fs::read_to_string(dir.join("ufw-rules")).unwrap();
        assert_eq!(
            rules.lines().filter(|line| line.contains("25565")).count(),
            1
        );

        update_port_impl(&tools, &state_path, "30000").unwrap();
        let rules = std::fs::read_to_string(dir.join("ufw-rules")).unwrap();
        assert!(!rules.contains("25565"));
        assert!(rules.contains("ufw allow in on ztabc12345 to any port 30000 proto tcp"));

        let unprepared = unprepare_impl(&tools, &state_path).unwrap();
        assert!(!unprepared.state.unwrap().applied);
        let rules = std::fs::read_to_string(dir.join("ufw-rules")).unwrap_or_default();
        assert!(!rules.contains("30000"));
        assert_eq!(
            std::fs::read_to_string(dir.join("flags")).unwrap().trim(),
            "0 0"
        );
        assert!(!dir.join("table").exists());

        let reset = reset_impl(&tools, &state_path).unwrap();
        assert!(reset.ok);
        assert_eq!(
            std::fs::read_to_string(dir.join("flags")).unwrap().trim(),
            "1 1"
        );
        assert!(!state_path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
