// SPDX-License-Identifier: GPL-3.0-only

//! The OSC checks (09 S194): why a game may not hear OSC. One owner reads the facts, changing
//! nothing: whether OSC is on and its port, whether the listener opened the port and, if not,
//! which program holds it, the PC's addresses and the one the listener uses, whether Windows
//! Firewall has a rule for the program, the allowed senders against the senders seen (with
//! their counts of good, bad and blocked messages), and the send targets. Two readers use it:
//! the control call `osc.diagnose` (`shell/osc_diag_calls.rs`, 13 S151) and the Doctor's `osc`
//! checks (01 S236, [`checks`]).
//!
//! The facts come through [`OscDiagSource`], so tests use a fake; [`ProgramOscDiag`] is the
//! real one. [`probe_udp`] is the test send: one OSC message to a target on this PC and a wait
//! of at most [`REPLY_WAIT`] for any reply.
//!
//! The Doctor's rows that name the listen address or a sender's address give counts only while
//! the settings part is not selected (01 S236, `doctor::counts_only`), so a Save Diagnostics zip
//! without the settings holds no network address.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::doctor::{counts_only, CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::osc;
use gremlin_core::sync::lock;
use gremlin_os_win::net_facts;
use gremlin_os_win::osc_manager::{ListenInfo, ListenState, OscManager};
use gremlin_os_win::osc_net::{is_loopback_host, OscRoutes, OscServerSettings, OscTarget};
use gremlin_os_win::osc_traffic::SenderCount;

/// How long the test send waits for a reply (09 S194: [2] s).
pub(crate) const REPLY_WAIT: Duration = Duration::from_secs(2);
/// The address of the test message.
pub(crate) const TEST_ADDRESS: &str = "/gremlin/diagnose";
/// The Doctor's page and area for these checks.
const AREA: &str = "osc";
/// The Save Diagnostics part the addresses belong to (`Scope::settings`).
const PART: &str = "settings";

/// What the test send found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Probe {
    pub replied: bool,
    pub ms: u64,
}

/// Where the facts come from.
pub(crate) trait OscDiagSource: Send + Sync {
    /// OSC's saved server settings (on, port, allowed senders).
    fn settings(&self) -> OscServerSettings;
    /// The listener's state now.
    fn info(&self) -> ListenInfo;
    /// Who has sent, newest first.
    fn senders(&self) -> Vec<SenderCount>;
    /// OSC's send targets.
    fn targets(&self) -> Vec<OscTarget>;
    /// The program holding a UDP port.
    fn port_owner(&self, port: u16) -> Option<String>;
    /// This PC's addresses.
    fn addresses(&self) -> Vec<String>;
    /// Whether Windows Firewall has an allow rule for this program; None when unreadable.
    fn firewall_rule(&self) -> Option<bool>;
    /// The test send; blocks up to [`REPLY_WAIT`].
    fn probe(&self, target: SocketAddr) -> Probe;
}

/// What the checks found, as `osc.diagnose` answers it.
#[derive(Clone, Debug)]
pub(crate) struct Facts {
    pub on: bool,
    pub port: u16,
    pub listening: bool,
    /// Why the port is not open, in a few words ("" when it is, or OSC is off).
    pub reason: String,
    /// The program holding the port, when OSC is on and the listener did not open it.
    pub held_by: Option<String>,
    pub addresses: Vec<String>,
    /// "host:port" the listener uses (or was asked to use).
    pub listener_address: String,
    pub firewall_rule: Option<bool>,
    pub allowed_senders: Vec<String>,
    pub senders_seen: Vec<SenderCount>,
    pub send_targets: Vec<OscTarget>,
}

/// Reads every fact once.
pub(crate) fn read(source: &dyn OscDiagSource) -> Facts {
    let settings = source.settings();
    let info = source.info();
    let listening = info.state == ListenState::Listening;
    let held_by = if settings.enabled && !listening {
        source.port_owner(info.port)
    } else {
        None
    };
    Facts {
        on: settings.enabled,
        port: info.port,
        listening,
        reason: if listening {
            String::new()
        } else {
            info.reason.clone()
        },
        held_by,
        addresses: source.addresses(),
        listener_address: format!("{}:{}", info.host, info.port),
        firewall_rule: source.firewall_rule(),
        allowed_senders: settings.allow_senders,
        senders_seen: source.senders(),
        send_targets: source.targets(),
    }
}

/// The IP of a host text: a numeric address, or `localhost`.
fn host_ip(host: &str) -> Option<IpAddr> {
    let host = host.trim();
    if host.eq_ignore_ascii_case("localhost") {
        return Some(IpAddr::from([127, 0, 0, 1]));
    }
    host.parse().ok()
}

/// Whether `ip` is this PC: loopback or one of its addresses.
fn on_this_pc(ip: IpAddr, addresses: &[String]) -> bool {
    ip.is_loopback() || addresses.iter().any(|a| *a == ip.to_string())
}

/// The target of the test send: `asked` is a send target's name or id, or "host:port"; with
/// none, the first send target on this PC. Only a target on this PC is allowed.
pub(crate) fn resolve_target(
    asked: Option<&str>,
    targets: &[OscTarget],
    addresses: &[String],
) -> Result<SocketAddr, String> {
    let address = match asked.map(str::trim) {
        Some(text) => targets
            .iter()
            .find(|t| t.id == text || t.name.eq_ignore_ascii_case(text))
            .and_then(|t| host_ip(&t.host).map(|ip| SocketAddr::new(ip, t.port)))
            .or_else(|| {
                let (host, port) = text.rsplit_once(':')?;
                Some(SocketAddr::new(host_ip(host)?, port.parse().ok()?))
            })
            .ok_or_else(|| {
                format!("'{text}' is neither a send target of OSC nor a host:port (an IP address).")
            })?,
        None => targets
            .iter()
            .filter_map(|t| host_ip(&t.host).map(|ip| SocketAddr::new(ip, t.port)))
            .find(|a| on_this_pc(a.ip(), addresses))
            .ok_or_else(|| {
                "No send target of OSC is on this PC; give target as host:port.".to_owned()
            })?,
    };
    if on_this_pc(address.ip(), addresses) {
        Ok(address)
    } else {
        Err(format!(
            "{address} is not on this PC; the test send only goes to this PC."
        ))
    }
}

/// The test send: one OSC message to `target`, then a wait of at most `wait` for any packet
/// back from that address. A real network wait, not the program clock (a test may have
/// swapped that for a stepped one). Blocks: call it off the Qt thread.
pub(crate) fn probe_udp(target: SocketAddr, wait: Duration) -> Probe {
    let none = Probe {
        replied: false,
        ms: 0,
    };
    let local: SocketAddr = match (target.ip().is_loopback(), target.is_ipv4()) {
        (true, true) => SocketAddr::from(([127, 0, 0, 1], 0)),
        (true, false) => SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 0)),
        (false, true) => SocketAddr::from(([0, 0, 0, 0], 0)),
        (false, false) => SocketAddr::from((std::net::Ipv6Addr::UNSPECIFIED, 0)),
    };
    let Ok(bytes) = osc::encode_message(&osc::Message {
        address: TEST_ADDRESS.to_owned(),
        args: Vec::new(),
    }) else {
        return none;
    };
    let Ok(socket) = UdpSocket::bind(local) else {
        return none;
    };
    let clock = SystemClock;
    let started = clock.monotonic();
    if socket.send_to(&bytes, target).is_err() {
        return none;
    }
    let mut buffer = [0_u8; 2048];
    loop {
        let spent = clock.monotonic().saturating_sub(started);
        let Some(left) = wait.checked_sub(spent).filter(|d| !d.is_zero()) else {
            return none;
        };
        if socket.set_read_timeout(Some(left)).is_err() {
            return none;
        }
        match socket.recv_from(&mut buffer) {
            Ok((_, from)) if from.ip() == target.ip() => {
                let ms = clock.monotonic().saturating_sub(started).as_millis();
                return Probe {
                    replied: true,
                    ms: u64::try_from(ms).unwrap_or(u64::MAX),
                };
            }
            Ok(_) => {}
            Err(_) => return none,
        }
    }
}

/// The real source: the program's OSC manager and settings, and this PC's network.
pub(crate) struct ProgramOscDiag {
    manager: OscManager,
    settings: Arc<dyn Fn() -> OscServerSettings + Send + Sync>,
    routes: Arc<dyn Fn() -> OscRoutes + Send + Sync>,
}

impl ProgramOscDiag {
    /// `settings` and `routes` read OSC's module file now (server block and targets).
    pub(crate) fn new(
        manager: OscManager,
        settings: Arc<dyn Fn() -> OscServerSettings + Send + Sync>,
        routes: Arc<dyn Fn() -> OscRoutes + Send + Sync>,
    ) -> Self {
        Self {
            manager,
            settings,
            routes,
        }
    }
}

impl OscDiagSource for ProgramOscDiag {
    fn settings(&self) -> OscServerSettings {
        (self.settings)()
    }

    fn info(&self) -> ListenInfo {
        self.manager.listen_info()
    }

    fn senders(&self) -> Vec<SenderCount> {
        self.manager.shared().traffic().senders()
    }

    fn targets(&self) -> Vec<OscTarget> {
        (self.routes)().targets
    }

    fn port_owner(&self, port: u16) -> Option<String> {
        net_facts::port_owner(port)
    }

    fn addresses(&self) -> Vec<String> {
        net_facts::addresses()
    }

    fn firewall_rule(&self) -> Option<bool> {
        let exe = std::env::current_exe().ok()?;
        net_facts::firewall_rule_for(&exe)
    }

    fn probe(&self, target: SocketAddr) -> Probe {
        probe_udp(target, REPLY_WAIT)
    }
}

// --- the Doctor's checks -------------------------------------------------------------------------

/// The source the Doctor's check reads; set when the call registers (`osc_diag_calls`).
static SOURCE: Mutex<Option<Arc<dyn OscDiagSource>>> = Mutex::new(None);

/// Hands the Doctor's check its source.
pub(crate) fn wire(source: Arc<dyn OscDiagSource>) {
    *lock(&SOURCE) = Some(source);
}

/// The source `osc.diagnose` registered; none before it did.
pub(crate) fn wired() -> Option<Arc<dyn OscDiagSource>> {
    lock(&SOURCE).clone()
}

/// The Doctor's checks for page 09 (the merge registers them).
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![DoctorCheck {
        page: "09",
        area: AREA,
        name: "osc-network",
        run: Arc::new(|scope: &Scope| {
            wired().map_or_else(Vec::new, |s| results(&read(s.as_ref()), scope))
        }),
    }]
}

fn row(check: &str, result: Outcome, detail: String, fix: &str) -> CheckResult {
    CheckResult {
        area: AREA.to_owned(),
        check: check.to_owned(),
        result,
        detail,
        fix: fix.to_owned(),
        source: "osc.diagnose".to_owned(),
    }
}

/// The Doctor's rows for these facts; with `scope.settings` false the addresses are counted,
/// not named.
pub(crate) fn results(facts: &Facts, scope: &Scope) -> Vec<CheckResult> {
    let full = scope.settings;
    if !facts.on {
        return vec![row(
            "OSC",
            Outcome::Ok,
            "OSC is off: nothing listens, so nothing is checked.".to_owned(),
            "",
        )];
    }
    let host = facts
        .listener_address
        .rsplit_once(':')
        .map_or(facts.listener_address.as_str(), |(host, _)| host);
    let mut rows = Vec::new();
    if facts.listening {
        let detail = if full {
            format!("OSC listens on {}.", facts.listener_address)
        } else {
            counts_only(PART, 1_usize, "listen address")
        };
        rows.push(row("OSC port", Outcome::Ok, detail, ""));
    } else if let Some(program) = &facts.held_by {
        rows.push(row(
            "OSC port",
            Outcome::Problem,
            format!(
                "Port {} is in use by {program}, so OSC could not open it.",
                facts.port
            ),
            "Close that program, or choose another port in OSC's settings.",
        ));
    } else {
        // The reason can name the listen address ("192.168.1.20 isn't an address of this PC").
        let why = if facts.reason.is_empty() {
            String::new()
        } else if !full && !host.is_empty() && facts.reason.contains(host) {
            format!(" ({})", counts_only(PART, 1_usize, "listen address"))
        } else {
            format!(" ({})", facts.reason)
        };
        rows.push(row(
            "OSC port",
            Outcome::Problem,
            format!("OSC is on but port {} is not open{why}.", facts.port),
            "Check the port and the address in OSC's settings.",
        ));
    }
    if facts.listening && !is_loopback_host(host) {
        match facts.firewall_rule {
            Some(true) => rows.push(row(
                "Windows Firewall",
                Outcome::Ok,
                "Windows Firewall has a rule that lets this program receive UDP.".to_owned(),
                "",
            )),
            Some(false) => rows.push(row(
                "Windows Firewall",
                Outcome::Warning,
                "Windows Firewall has no rule for this program, so a game on another PC may not be heard."
                    .to_owned(),
                "Allow this program through Windows Firewall (Allowed apps) on the network the game uses.",
            )),
            None => {}
        }
    }
    for sender in &facts.senders_seen {
        if sender.blocked > 0 {
            let (detail, fix) = if full {
                (
                    format!(
                        "{} message(s) from {} were blocked: it is not on Allowed senders.",
                        sender.blocked, sender.address
                    ),
                    format!(
                        "Add {} to Allowed senders in OSC's settings.",
                        sender.address
                    ),
                )
            } else {
                (
                    counts_only(PART, sender.blocked, "blocked message"),
                    "Add the sender to Allowed senders in OSC's settings.".to_owned(),
                )
            };
            rows.push(row("OSC senders", Outcome::Warning, detail, &fix));
        }
        if sender.bad > 0 {
            let detail = if full {
                format!(
                    "{} packet(s) from {} were not OSC and were ignored.",
                    sender.bad, sender.address
                )
            } else {
                counts_only(PART, sender.bad, "non-OSC packet")
            };
            rows.push(row(
                "OSC senders",
                Outcome::Warning,
                detail,
                "Check what the sending program sends to this port.",
            ));
        }
    }
    rows
}

#[cfg(test)]
mod tests;
