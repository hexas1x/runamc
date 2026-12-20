//! ZeroTier integration: read-only diagnostics, helper response types,
//! saved servers and Open-to-LAN log parsing.
//!
//! Runa never bundles ZeroTier; it only talks to an already installed
//! `zerotier-cli`. Privileged changes are done by `runa-net-helper`.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

use crate::i18n::{tf, tr};
use crate::paths::RootPaths;

/// Installed location of the privileged helper (no setuid; invoked via pkexec).
pub const NET_HELPER_PATH: &str = "/usr/local/libexec/runa/runa-net-helper";
/// ZeroTier's local API token. Readable only by root by default, so the helper
/// can grant the user read access with a file ACL when asked.
pub const ZEROTIER_AUTHTOKEN_PATH: &str = "/var/lib/zerotier-one/authtoken.secret";
/// State written by the helper so `reset` restores only what Runa changed.
pub const NET_STATE_PATH: &str = "/var/lib/runa/net-state.json";
pub const CENTRAL_URL: &str = "https://my.zerotier.com/";
pub const DEFAULT_MINECRAFT_PORT: u16 = 25565;
/// Dedicated firewalld zone Runa binds to the ZeroTier interface.
pub const FIREWALLD_ZONE: &str = "runa";

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NodeInfo {
    pub node_id: String,
    pub online: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RouteInfo {
    pub target: String,
    pub via: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    pub id: String,
    pub name: String,
    pub status: String,
    /// `PRIVATE` or `PUBLIC` as reported by ZeroTier.
    pub kind: String,
    pub assigned_addresses: Vec<String>,
    pub interface: Option<String>,
    pub allow_default: bool,
    pub allow_global: bool,
    pub allow_managed: bool,
    pub routes: Vec<RouteInfo>,
    /// Managed routes that point into a LAN other than this ZeroTier subnet.
    pub home_lan_routes: Vec<String>,
}

impl NetworkInfo {
    pub fn is_public(&self) -> bool {
        self.kind.eq_ignore_ascii_case("PUBLIC")
    }

    pub fn is_private(&self) -> bool {
        self.kind.eq_ignore_ascii_case("PRIVATE")
    }

    pub fn is_access_denied(&self) -> bool {
        self.status.eq_ignore_ascii_case("ACCESS_DENIED")
    }

    pub fn is_ok(&self) -> bool {
        self.status.eq_ignore_ascii_case("OK")
    }

    /// Best address to show to a friend (IPv4 preferred, CIDR stripped).
    pub fn primary_address(&self) -> Option<String> {
        self.assigned_addresses
            .iter()
            .find(|addr| !addr.contains(':'))
            .or_else(|| self.assigned_addresses.first())
            .map(|addr| addr.split('/').next().unwrap_or(addr).to_string())
            .filter(|addr| !addr.is_empty())
    }

    /// Whether ZeroTier is ready, private and has an IP plus a `zt*` iface.
    pub fn is_ready(&self) -> bool {
        self.is_ok()
            && self.is_private()
            && self.primary_address().is_some()
            && self
                .interface
                .as_deref()
                .is_some_and(|iface| validate_interface(iface).is_ok())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HelperState {
    pub network: String,
    pub interface: String,
    pub port: u16,
    /// Extra TCP port opened on the ZeroTier interface (pack host while sharing).
    #[serde(default)]
    pub pack_port: Option<u16>,
    #[serde(default)]
    pub applied: bool,
    #[serde(default)]
    pub allow_default_before: Option<bool>,
    #[serde(default)]
    pub allow_global_before: Option<bool>,
    #[serde(default)]
    pub changed_allow_default: bool,
    #[serde(default)]
    pub changed_allow_global: bool,
    /// Host firewalls (firewalld, ufw, iptables, ip6tables) configured by Runa.
    #[serde(default)]
    pub firewalls: Vec<String>,
    /// firewalld zone the ZeroTier interface was in before Runa moved it.
    #[serde(default)]
    pub firewalld_previous_zone: Option<String>,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NftStatus {
    pub available: bool,
    #[serde(default)]
    pub accessible: bool,
    #[serde(default)]
    pub table_present: Option<bool>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Whether the calling user can read ZeroTier's local API token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuthtokenStatus {
    pub path: String,
    pub readable: bool,
}

/// Host firewall detected by the helper (`firewalld`, `ufw`, `iptables`…).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatus {
    pub name: String,
    pub available: bool,
    pub active: bool,
    #[serde(default)]
    pub rule_present: Option<bool>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub interface: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HelperResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub helper_version: Option<String>,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub manual: Option<String>,
    #[serde(default)]
    pub state: Option<HelperState>,
    #[serde(default)]
    pub nft: Option<NftStatus>,
    #[serde(default)]
    pub firewalls: Vec<FirewallStatus>,
    #[serde(default)]
    pub authtoken: Option<AuthtokenStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HelperReport {
    pub installed: bool,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub response: Option<HelperResponse>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetStatus {
    /// `zerotier-cli` was found and `info` succeeded.
    pub available: bool,
    pub access_denied: bool,
    /// ZeroTier's `authtoken.secret` is not readable by the current user.
    #[serde(default)]
    pub needs_root: bool,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub node: Option<NodeInfo>,
    pub networks: Vec<NetworkInfo>,
}

impl Default for NetStatus {
    fn default() -> Self {
        Self::unavailable(tr("ZeroTier check has not run yet"))
    }
}

impl NetStatus {
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self {
            available: false,
            access_denied: false,
            needs_root: false,
            error: Some(message.into()),
            warning: None,
            node: None,
            networks: Vec::new(),
        }
    }

    pub fn selected(&self, id: Option<&str>) -> Option<&NetworkInfo> {
        let id = id?;
        self.networks
            .iter()
            .find(|network| network.id.eq_ignore_ascii_case(id))
    }
}

/// IPv4 address of the selected (or first ready) ZeroTier network.
pub fn zerotier_ipv4(selected: Option<&str>) -> Option<String> {
    let status = fetch_status();
    let network = selected
        .and_then(|id| status.selected(Some(id)))
        .filter(|network| network.is_ready())
        .or_else(|| status.networks.iter().find(|network| network.is_ready()))?;
    network
        .primary_address()
        .filter(|address| !address.contains(':'))
}

/// Find an executable by PATH and common system directories.
pub fn find_executable(name: &str) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    for dir in ["/usr/bin", "/usr/local/bin", "/usr/sbin", "/bin", "/sbin"] {
        let candidate = Path::new(dir).join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub fn find_zerotier_cli() -> Option<PathBuf> {
    find_executable("zerotier-cli")
}

fn helper_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(bin_dir) = exe.parent()
    {
        if let Some(prefix) = bin_dir.parent() {
            candidates.push(prefix.join("libexec/runa/runa-net-helper"));
        }
        candidates.push(bin_dir.join("runa-net-helper"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".local/libexec/runa/runa-net-helper"));
    }
    candidates.push(PathBuf::from(NET_HELPER_PATH));
    candidates
}

pub fn find_net_helper() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RUNA_NET_HELPER") {
        let path = PathBuf::from(path);
        if is_executable(&path) {
            return Some(path);
        }
    }
    helper_candidates()
        .into_iter()
        .find(|candidate| is_executable(candidate))
}

/// 16 hex characters; normalised to lowercase.
pub fn normalize_network_id(raw: &str) -> Result<String> {
    let value = raw.trim();
    if value.len() != 16 || !value.chars().all(|ch| ch.is_ascii_hexdigit()) {
        bail!("network ID must be exactly 16 hex characters");
    }
    Ok(value.to_ascii_lowercase())
}

/// Parse a decimal port and enforce `1..=65535`.
pub fn parse_port(raw: &str) -> Result<u16> {
    let value = raw.trim();
    if value.is_empty() || !value.chars().all(|ch| ch.is_ascii_digit()) {
        bail!("port must be a decimal number 1..65535");
    }
    let port: u32 = value
        .parse()
        .map_err(|_| anyhow!("port must be a decimal number 1..65535"))?;
    u16::try_from(port)
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| anyhow!("port must be in 1..65535"))
}

pub fn validate_port(port: u16) -> Result<u16> {
    if port == 0 {
        bail!("port must be in 1..65535");
    }
    Ok(port)
}

/// Interface names come only from `zerotier-cli`; still reject anything that
/// could not be a safe Linux `zt*` interface name.
pub fn validate_interface(iface: &str) -> Result<()> {
    if iface.is_empty() || iface.len() > 15 {
        bail!("invalid ZeroTier interface name");
    }
    if !iface.starts_with("zt") {
        bail!("ZeroTier interface must start with zt");
    }
    if !iface
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | ':' | '-'))
    {
        bail!("invalid characters in ZeroTier interface name");
    }
    Ok(())
}

/// Format `address:port` (brackets for IPv6).
pub fn connection_address(address: &str, port: u16) -> String {
    let address = address.split('/').next().unwrap_or(address);
    if address.contains(':') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    }
}

/// Parse `zerotier-cli info -j`.
pub fn parse_info(json: &str) -> Result<NodeInfo> {
    let value: serde_json::Value =
        serde_json::from_str(json).context("parse zerotier info JSON")?;
    let node_id = string_field(&value, &["address", "nodeId", "node_id"])
        .ok_or_else(|| anyhow!("zerotier info has no node address"))?;
    if node_id.is_empty() {
        bail!("zerotier info has an empty node address");
    }
    let online = bool_field(&value, "online").unwrap_or(false);
    let version = string_field(&value, &["version"]).unwrap_or_default();
    Ok(NodeInfo {
        node_id,
        online,
        version,
    })
}

/// Parse `zerotier-cli listnetworks -j`.
pub fn parse_networks(json: &str) -> Result<Vec<NetworkInfo>> {
    let value: serde_json::Value =
        serde_json::from_str(json).context("parse zerotier networks JSON")?;
    let items: Vec<serde_json::Value> = match value {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(mut map) => map
            .remove("networks")
            .and_then(|nets| nets.as_array().cloned())
            .ok_or_else(|| anyhow!("zerotier networks JSON is not an array"))?,
        _ => bail!("zerotier networks JSON is not an array"),
    };

    let mut networks = Vec::with_capacity(items.len());
    for item in items {
        let id = string_field(&item, &["id", "nwid"])
            .filter(|id| !id.is_empty())
            .ok_or_else(|| anyhow!("network entry has no id"))?;
        let kind = string_field(&item, &["type"])
            .unwrap_or_else(|| "UNKNOWN".to_string())
            .to_ascii_uppercase();
        let assigned_addresses = item
            .get("assignedAddresses")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let interface = string_field(&item, &["portDeviceName"]).filter(|name| !name.is_empty());
        let routes = item
            .get("routes")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|route| {
                        let target = route.get("target")?.as_str()?.to_string();
                        let via = route
                            .get("via")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .filter(|v| !v.is_empty());
                        Some(RouteInfo { target, via })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let own_subnets = assigned_addresses
            .iter()
            .filter_map(|addr| parse_cidr_v4(addr).map(|(_, prefix)| (addr_network(addr), prefix)))
            .collect::<Vec<_>>();
        let home_lan_routes = routes
            .iter()
            .filter(|route| is_home_lan_route(&route.target, &own_subnets))
            .map(|route| route.target.clone())
            .collect();

        networks.push(NetworkInfo {
            id,
            name: string_field(&item, &["name"]).unwrap_or_default(),
            status: string_field(&item, &["status"])
                .unwrap_or_else(|| "UNKNOWN".to_string())
                .to_ascii_uppercase(),
            kind,
            assigned_addresses,
            interface,
            allow_default: bool_field(&item, "allowDefault").unwrap_or(false),
            allow_global: bool_field(&item, "allowGlobal").unwrap_or(false),
            allow_managed: bool_field(&item, "allowManaged").unwrap_or(false),
            routes,
            home_lan_routes,
        });
    }
    networks.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(networks)
}

fn string_field(value: &serde_json::Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| value.get(*name).and_then(|v| v.as_str()))
        .map(str::to_string)
}

fn bool_field(value: &serde_json::Value, name: &str) -> Option<bool> {
    let field = value.get(name)?;
    if let Some(flag) = field.as_bool() {
        return Some(flag);
    }
    field.as_i64().map(|number| number != 0)
}

fn addr_network(addr: &str) -> u32 {
    let ip = addr
        .split('/')
        .next()
        .and_then(|ip| ip.parse::<Ipv4Addr>().ok())
        .map(u32::from)
        .unwrap_or(0);
    let prefix = addr
        .split('/')
        .nth(1)
        .and_then(|p| p.parse::<u8>().ok())
        .unwrap_or(0);
    mask_v4(prefix) & ip
}

fn parse_cidr_v4(cidr: &str) -> Option<(u32, u8)> {
    let (ip, prefix) = cidr.split_once('/')?;
    let ip: Ipv4Addr = ip.parse().ok()?;
    let prefix: u8 = prefix.parse().ok()?;
    if prefix > 32 {
        return None;
    }
    Some((u32::from(ip), prefix))
}

fn mask_v4(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - u32::from(prefix))
    }
}

fn is_rfc1918(ip: u32) -> bool {
    let ip = Ipv4Addr::from(ip);
    ip.is_private()
}

fn is_home_lan_route(target: &str, own_subnets: &[(u32, u8)]) -> bool {
    if let Some((raw_ip, prefix)) = parse_cidr_v4(target) {
        if prefix == 0 {
            return false;
        }
        let network = mask_v4(prefix) & raw_ip;
        if own_subnets
            .iter()
            .any(|(own, own_prefix)| overlaps(network, prefix, *own, *own_prefix))
        {
            return false;
        }
        return is_rfc1918(network);
    }
    // IPv6 ULA (fc00::/7) — flag conservatively unless it is a /0 default.
    let lower = target.to_ascii_lowercase();
    lower.starts_with("fc") || lower.starts_with("fd")
}

fn overlaps(a: u32, a_prefix: u8, b: u32, b_prefix: u8) -> bool {
    let min = a_prefix.min(b_prefix);
    let mask = mask_v4(min);
    (a & mask) == (b & mask)
}

/// Read-only ZeroTier diagnostics. Never mutates anything and never panics
/// when ZeroTier is missing or the CLI needs root.
pub fn fetch_status() -> NetStatus {
    let Some(cli) = find_zerotier_cli() else {
        return NetStatus::unavailable(tr(
            "ZeroTier is not installed: `zerotier-cli` not found in PATH",
        ));
    };
    fetch_status_with(&cli)
}

/// Same as [`fetch_status`] with an explicit CLI path (used by tests).
pub fn fetch_status_with(cli: &Path) -> NetStatus {
    let info_out = match Command::new(cli).args(["info", "-j"]).output() {
        Ok(output) => output,
        Err(error) => {
            return NetStatus::unavailable(tf("Failed to run {0}: {1}", &[&cli.display(), &error]));
        }
    };
    if !info_out.status.success() {
        let text = process_text(&info_out.stdout, &info_out.stderr);
        let lower = text.to_lowercase();
        // ZeroTier stores its API token in a root-only file. This is not a
        // failure: the helper can grant read access once (polkit).
        let needs_root = lower.contains("authtoken.secret");
        let access_denied = needs_root
            || lower.contains("access denied")
            || lower.contains("permission denied")
            || lower.contains("operation not permitted");
        let message = if needs_root {
            tr(
                "Root access is required to read ZeroTier's authtoken.secret. Grant access once — Runa will request administrator rights via polkit.",
            )
            .to_string()
        } else if access_denied {
            tr(
                "No access to ZeroTier CLI. Run as a user with access to zerotier-one (zerotier group) or use the helper.",
            )
            .to_string()
        } else if lower.contains("cannot connect")
            || lower.contains("connection refused")
            || lower.contains("not running")
        {
            tr("ZeroTier service is not running or unavailable (zerotier-one).").to_string()
        } else if text.is_empty() {
            tf("zerotier-cli info exited with {0}", &[&info_out.status])
        } else {
            tf("ZeroTier CLI error: {0}", &[&text])
        };
        return NetStatus {
            available: false,
            access_denied,
            needs_root,
            error: Some(message),
            warning: None,
            node: None,
            networks: Vec::new(),
        };
    }

    let info_text = String::from_utf8_lossy(&info_out.stdout);
    let node = match parse_info(&info_text) {
        Ok(node) => node,
        Err(error) => {
            return NetStatus {
                available: true,
                access_denied: false,
                needs_root: false,
                error: Some(tf(
                    "Failed to parse ZeroTier response: {0}",
                    &[&format!("{error:#}")],
                )),
                warning: None,
                node: None,
                networks: Vec::new(),
            };
        }
    };

    let mut status = NetStatus {
        available: true,
        access_denied: false,
        needs_root: false,
        error: None,
        warning: None,
        node: Some(node),
        networks: Vec::new(),
    };

    match Command::new(cli).args(["listnetworks", "-j"]).output() {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            match parse_networks(&text) {
                Ok(networks) => status.networks = networks,
                Err(error) => {
                    status.warning = Some(tf(
                        "Failed to parse the ZeroTier network list: {0}",
                        &[&format!("{error:#}")],
                    ));
                }
            }
        }
        Ok(output) => {
            let text = process_text(&output.stdout, &output.stderr);
            let lower = text.to_lowercase();
            if lower.contains("access denied") || lower.contains("permission denied") {
                status.access_denied = true;
                status.error = Some(
                    tr(
                        "No access to the ZeroTier network list (zerotier group or rights required).",
                    )
                    .to_string(),
                );
            } else {
                status.warning = Some(tf("ZeroTier network list error: {0}", &[&text]));
            }
        }
        Err(error) => {
            status.warning = Some(tf("Failed to run listnetworks: {0}", &[&error]));
        }
    }

    status
}

fn process_text(stdout: &[u8], stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    if !stderr.is_empty() {
        return stderr;
    }
    String::from_utf8_lossy(stdout).trim().to_string()
}

/// Run the helper directly (read-only status) or through `elevated` (sudo/pkexec).
/// Passes the active UI language; older helpers without `--lang` are retried
/// without the flag so a stale installed helper keeps working.
pub fn run_net_helper(
    helper: &Path,
    elevated: Option<&Path>,
    args: &[&str],
) -> std::io::Result<std::process::Output> {
    let build = |with_lang: bool| {
        let mut command = match elevated {
            Some(tool) => {
                let mut command = Command::new(tool);
                command.arg(helper);
                command
            }
            None => Command::new(helper),
        };
        if with_lang {
            command.arg("--lang").arg(crate::i18n::current().code());
        }
        command.args(args);
        command
    };
    let first = build(true).output()?;
    if !first.status.success()
        && first.stdout.is_empty()
        && is_legacy_helper_cli_error(&first.stderr)
    {
        return build(false).output();
    }
    Ok(first)
}

fn is_legacy_helper_cli_error(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    text.contains("--lang")
        || text.contains("unexpected argument")
        || text.contains("unrecognized")
        || text.contains("found argument")
}

/// Run a privileged helper action through `pkexec` and decode its JSON reply.
pub fn invoke_net_helper(args: &[&str]) -> Result<HelperResponse> {
    let helper = find_net_helper().ok_or_else(|| {
        anyhow!(
            "{}",
            tr("runa-net-helper is not installed — reinstall Runa (./install.sh or the install script)")
        )
    })?;
    let pkexec = find_executable("pkexec")
        .ok_or_else(|| anyhow!("{}", tr("pkexec not found (polkit required)")))?;
    let output = run_net_helper(&helper, Some(&pkexec), args)
        .map_err(|error| anyhow!("{}", tf("failed to run pkexec: {0}", &[&error])))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stdout.trim().is_empty() {
        let detail = stderr.trim();
        bail!(
            "{}",
            if detail.is_empty() {
                tr("Administrator authorisation was cancelled").to_string()
            } else {
                tf(
                    "Administrator authorisation was cancelled or failed: {0}",
                    &[&detail],
                )
            }
        );
    }
    let response: HelperResponse = serde_json::from_str(stdout.trim()).map_err(|error| {
        anyhow!(
            "{}",
            tf(
                "helper returned no JSON (code {0}): {1}; stdout: {2}; stderr: {3}",
                &[&output.status, &error, &stdout.trim(), &stderr.trim()]
            )
        )
    })?;
    if !response.ok {
        let mut message = response
            .error
            .clone()
            .unwrap_or_else(|| tr("helper failed").to_string());
        if let Some(manual) = &response.manual {
            message.push_str("\n\n");
            message.push_str(manual);
        }
        bail!(message);
    }
    Ok(response)
}

/// Run the installed helper's read-only `status` directly (no pkexec).
pub fn fetch_helper_report() -> HelperReport {
    let Some(path) = find_net_helper() else {
        return HelperReport {
            installed: false,
            path: helper_candidates()
                .first()
                .map(|path| path.display().to_string())
                .or_else(|| Some(NET_HELPER_PATH.to_string())),
            response: None,
            error: Some(
                tr(
                    "runa-net-helper is not installed — reinstall Runa (./install.sh or the install script)",
                )
                .to_string(),
            ),
        };
    };
    helper_report_from_output(&path, run_net_helper(&path, None, &["status"]))
}

fn helper_report_from_output(
    path: &Path,
    output: std::io::Result<std::process::Output>,
) -> HelperReport {
    match output {
        Ok(output) => {
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return HelperReport {
                    installed: true,
                    path: Some(path.display().to_string()),
                    response: None,
                    error: Some(if stderr.is_empty() {
                        tf("helper exited with {0}", &[&output.status])
                    } else {
                        stderr
                    }),
                };
            }
            let text = String::from_utf8_lossy(&output.stdout);
            match serde_json::from_str::<HelperResponse>(&text) {
                Ok(response) => HelperReport {
                    installed: true,
                    path: Some(path.display().to_string()),
                    response: Some(response),
                    error: None,
                },
                Err(error) => {
                    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    HelperReport {
                        installed: true,
                        path: Some(path.display().to_string()),
                        response: None,
                        error: Some(tf(
                            "Invalid helper response: {0}{1}",
                            &[
                                &error,
                                &if stderr.is_empty() {
                                    String::new()
                                } else {
                                    format!(" ({stderr})")
                                },
                            ],
                        )),
                    }
                }
            }
        }
        Err(error) => HelperReport {
            installed: true,
            path: Some(path.display().to_string()),
            response: None,
            error: Some(tf("Failed to run helper: {0}", &[&error])),
        },
    }
}

/// Run the helper's read-only `status` with root through sudo or pkexec.
pub fn fetch_helper_report_elevated() -> HelperReport {
    let Some(path) = find_net_helper() else {
        return fetch_helper_report();
    };
    let Some(tool) = find_executable("sudo").or_else(|| find_executable("pkexec")) else {
        return HelperReport {
            installed: true,
            path: Some(path.display().to_string()),
            response: None,
            error: Some(tr("sudo/pkexec not found — no way to request root").to_string()),
        };
    };
    helper_report_from_output(&path, run_net_helper(&path, Some(&tool), &["status"]))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedServer {
    pub name: String,
    pub address: String,
    pub port: u16,
}

pub fn servers_path(root: &RootPaths) -> PathBuf {
    root.root().join("servers.json")
}

pub fn load_servers(root: &RootPaths) -> Result<Vec<SavedServer>> {
    let path = servers_path(root);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
    };
    serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))
}

pub fn save_servers(root: &RootPaths, servers: &[SavedServer]) -> Result<()> {
    let path = servers_path(root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(servers).context("serialize saved servers")?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).with_context(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("rename {}", path.display()))
}

pub fn validate_saved_server(name: &str, address: &str, port: u16) -> Result<SavedServer> {
    let name = name.trim();
    let address = address.trim();
    if name.is_empty() {
        bail!("server name must not be empty");
    }
    if name.chars().count() > 64 || name.chars().any(char::is_control) {
        bail!("invalid server name");
    }
    if address.is_empty()
        || address.len() > 255
        || address
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
    {
        bail!("invalid server address");
    }
    let port = validate_port(port)?;
    Ok(SavedServer {
        name: name.to_string(),
        address: address.to_string(),
        port,
    })
}

/// Detect Minecraft's Open-to-LAN log line, e.g. `Started serving on 51234`.
pub fn parse_lan_port(line: &str) -> Option<u16> {
    for marker in ["Started serving on ", "Local game hosted on port "] {
        if let Some(index) = line.find(marker) {
            let rest = &line[index + marker.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(port) = parse_port(&digits) {
                return Some(port);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_info_json() {
        let node =
            parse_info(r#"{"address":"abcdef1234","online":true,"version":"1.14.0"}"#).unwrap();
        assert_eq!(node.node_id, "abcdef1234");
        assert!(node.online);
        assert_eq!(node.version, "1.14.0");
        assert!(parse_info("{}").is_err());
        assert!(parse_info("not json").is_err());
    }

    #[test]
    fn detects_authtoken_permission_error_as_needs_root() {
        let dir = std::env::temp_dir().join("runa-net-authtoken-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cli = dir.join("zerotier-cli");
        std::fs::write(
            &cli,
            "#!/bin/sh\necho '/usr/bin/zerotier-cli: authtoken.secret not found or readable in /var/lib/zerotier-one (try again as root)' >&2\nexit 1\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let status = fetch_status_with(&cli);
        assert!(!status.available);
        assert!(status.needs_root);
        assert!(status.access_denied);
        assert!(
            status
                .error
                .unwrap_or_default()
                .contains("authtoken.secret")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_networks_private_public_routes_flags() {
        let json = r#"[
          {
            "id": "8056c2e21c000001",
            "name": "home",
            "status": "OK",
            "type": "PRIVATE",
            "allowDefault": true,
            "allowGlobal": false,
            "allowManaged": true,
            "assignedAddresses": ["10.147.20.5/24"],
            "portDeviceName": "ztabc12345",
            "routes": [
              {"target": "10.147.20.0/24", "via": null},
              {"target": "192.168.1.0/24", "via": "10.147.20.1"},
              {"target": "0.0.0.0/0", "via": null}
            ]
          },
          {
            "id": "8056c2e21c000002",
            "name": "public",
            "status": "ACCESS_DENIED",
            "type": "PUBLIC",
            "allowDefault": false,
            "allowGlobal": true,
            "allowManaged": false,
            "assignedAddresses": [],
            "routes": []
          }
        ]"#;
        let networks = parse_networks(json).unwrap();
        assert_eq!(networks.len(), 2);
        let first = networks
            .iter()
            .find(|n| n.id == "8056c2e21c000001")
            .unwrap();
        assert!(first.is_private());
        assert!(first.is_ok());
        assert!(first.allow_default);
        assert!(!first.allow_global);
        assert!(first.allow_managed);
        assert_eq!(first.primary_address().as_deref(), Some("10.147.20.5"));
        assert_eq!(first.interface.as_deref(), Some("ztabc12345"));
        assert_eq!(first.home_lan_routes, vec!["192.168.1.0/24"]);
        assert!(first.is_ready());

        let second = networks
            .iter()
            .find(|n| n.id == "8056c2e21c000002")
            .unwrap();
        assert!(second.is_public());
        assert!(second.is_access_denied());
        assert!(!second.is_ready());
        assert!(parse_networks("{}").is_err());
        assert!(parse_networks("[]").unwrap().is_empty());
    }

    #[test]
    fn validates_ids_ports_interfaces() {
        assert_eq!(
            normalize_network_id(" 8056C2E21C000001 ").unwrap(),
            "8056c2e21c000001"
        );
        for bad in ["", "1234", "8056c2e21c00000g", "8056c2e21c0000011", "a b"] {
            assert!(normalize_network_id(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_port("25565").unwrap(), 25565);
        for bad in ["", "0", "65536", "-1", "123abc", "1 2"] {
            assert!(parse_port(bad).is_err(), "{bad}");
        }
        assert!(validate_port(0).is_err());
        assert!(validate_interface("ztabc12345").is_ok());
        for bad in ["", "eth0", "ztbad;drop", "zt 123", "zt123456789012345"] {
            assert!(validate_interface(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn formats_addresses_and_parses_lan_port() {
        assert_eq!(
            connection_address("10.147.20.5", 25565),
            "10.147.20.5:25565"
        );
        assert_eq!(connection_address("fd00::1/64", 25565), "[fd00::1]:25565");
        assert_eq!(
            parse_lan_port("[12:00:00] [Server thread/INFO]: Started serving on 51234"),
            Some(51234)
        );
        assert_eq!(parse_lan_port("Started serving on 0"), None);
        assert_eq!(parse_lan_port("nothing here"), None);
    }

    #[test]
    fn saved_servers_roundtrip_and_validation() {
        let root = RootPaths::new(std::env::temp_dir().join("runa-net-servers-test"));
        let _ = std::fs::remove_file(servers_path(&root));
        assert!(load_servers(&root).unwrap().is_empty());
        let server = validate_saved_server(" Friend ", "10.147.20.9", 25565).unwrap();
        save_servers(&root, std::slice::from_ref(&server)).unwrap();
        assert_eq!(load_servers(&root).unwrap(), vec![server]);
        let _ = std::fs::remove_file(servers_path(&root));
        assert!(validate_saved_server("", "1.2.3.4", 25565).is_err());
        assert!(validate_saved_server("x", "bad addr", 25565).is_err());
        assert!(validate_saved_server("x", "1.2.3.4", 0).is_err());
    }

    #[test]
    fn helper_response_serializes_camel_case() {
        let response = HelperResponse {
            ok: true,
            helper_version: Some("0.1.2".into()),
            state: Some(HelperState {
                network: "8056c2e21c000001".into(),
                interface: "ztabc".into(),
                port: 25565,
                applied: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"helperVersion\""));
        assert!(json.contains("\"allowDefaultBefore\""));
        assert!(json.contains("\"applied\":true"));
    }
}
