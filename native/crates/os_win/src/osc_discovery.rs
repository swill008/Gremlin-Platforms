// SPDX-License-Identifier: GPL-3.0-only

//! Finding OSC devices on the network and being found by them: port of
//! `gremlin/osc_discovery.py` (D-09-OSC-DISCOVERY).
//!
//! Two switches in OSC's server settings, both off by default: "announce" advertises this
//! PC as an `_osc._udp` service on the listening port; "find_devices" browses for
//! `_osc._udp` services and keeps the list [`Discovery::found`] returns (the `changed`
//! callback says it changed). Nothing here touches the network while both switches are off.
//! The calls only record what is wanted; one worker thread (`gremlin_core::threads`) does
//! the network work, so the UI thread never waits on it.
//!
//! The network is a [`Transport`] (python-zeroconf there, `mdns-sd` in [`mdns`] here) so
//! tests drive the same logic through a fake and never send a packet. The OS facts (PC name,
//! this PC's IPv4 addresses) are a [`HostInfo`].
//!
//! What Python does around this and the J1 wiring leave to the caller: `start()` connects
//! `oscServerSettingsChanged` to [`Discovery::apply_settings`] and makes the main-thread relay
//! (the `changed` callback must already run on the main thread); the test-mode switch is the
//! `test_mode` argument of [`Discovery::start`].

pub mod mdns;
#[cfg(test)]
mod tests;

use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::pytext;
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, ThreadHandle};

/// `SERVICE_TYPE`.
pub const SERVICE_TYPE: &str = "_osc._udp.local.";
/// `SHUTDOWN_WAIT`: how long [`Discovery::shutdown`] waits for the worker.
pub const SHUTDOWN_WAIT: Duration = Duration::from_secs(2);
/// The thread name (`threads.start("OSC discovery", ...)`).
pub const THREAD_NAME: &str = "OSC discovery";
/// The log target (`LOG = "system"`).
const LOG: &str = "system";

/// One OSC device found: `{name, host, port}` (`found()` rows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// What this PC announces (the `ServiceInfo` of `_service_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    pub service_type: String,
    /// The full service name, "Gremlin-Platforms on <PC>._osc._udp.local.".
    pub name: String,
    pub addresses: Vec<Ipv4Addr>,
    pub port: u16,
    /// "<PC>.local."
    pub server: String,
}

/// What the browser tells (python-zeroconf's handler calls, after `get_service_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A service was added or updated and resolved: its full name (instance name plus
    /// type, unescaped), type, port and addresses in the order the transport gives them.
    Resolved {
        name: String,
        service_type: String,
        port: u16,
        addresses: Vec<IpAddr>,
    },
    /// The service went away.
    Removed { name: String },
    /// The transport renamed this PC's own announcement after a name conflict
    /// (`allow_name_change=True`): the new full name.
    Renamed { from: String, to: String },
}

/// Where a [`Browser`] reports to; called on the transport's thread.
pub type Sink = Arc<dyn Fn(Change) + Send + Sync>;

/// A running browse (`ServiceBrowser`).
pub trait Browser: Send {
    /// Stops browsing (`ServiceBrowser.cancel`).
    fn cancel(&mut self) -> Result<(), String>;
}

/// One open network session (`zeroconf.Zeroconf()`).
pub trait Session: Send {
    /// Announces; returns the full name announced (`register_service(..,
    /// allow_name_change=True)`).
    fn register(&mut self, announcement: &Announcement) -> Result<String, String>;
    /// Stops announcing `name`.
    fn unregister(&mut self, name: &str) -> Result<(), String>;
    /// Starts browsing for `service_type`; changes go to `sink`.
    fn browse(&mut self, service_type: &str, sink: Sink) -> Result<Box<dyn Browser>, String>;
    /// Closes the session (`Zeroconf.close`).
    fn close(&mut self) -> Result<(), String>;
}

/// Opens sessions (`_lib.Zeroconf()`).
pub trait Transport: Send + Sync {
    fn open(&self) -> Result<Box<dyn Session>, String>;
}

/// The OS facts discovery needs.
pub trait HostInfo: Send + Sync {
    /// `_pc_name()`: the host name, or "this PC".
    fn pc_name(&self) -> String;
    /// `gremlin.osc.local_ipv4_addresses()`: this PC's IPv4 addresses as text, the address of
    /// the route out first, then the host name's addresses, then "127.0.0.1" and "0.0.0.0".
    fn local_ipv4_addresses(&self) -> Vec<String>;
}

/// OSC's server settings as discovery reads them (`apply_settings`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub announce: bool,
    pub port: i64,
    pub host: String,
    pub find_devices: bool,
}

/// Reads OSC's server settings (`osc_device_file.read_server`); an Err is logged.
pub type ReadSettings = Arc<dyn Fn() -> Result<Settings, String> + Send + Sync>;

/// What the switches ask for; the worker makes it so.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Want {
    announce: bool,
    port: i64,
    host: String,
    find: bool,
}

#[derive(Default)]
struct State {
    want: Want,
    worker: Option<ThreadHandle>,
    stopping: bool,
    /// A session is open (`_zc is not None`).
    has_session: bool,
    /// Browsing (`_browser is not None`).
    browsing: bool,
    /// The announced full name (`_info.name`), while announcing.
    own_name: Option<String>,
    /// In insertion order (a Python dict).
    found: Vec<(String, Row)>,
    /// The `log_once` keys already logged.
    logged: Vec<&'static str>,
}

/// Worker-owned network objects (`_zc`, `_info_key`, `_browser`).
#[derive(Default)]
struct Net {
    session: Option<Box<dyn Session>>,
    browser: Option<Box<dyn Browser>>,
    info_key: Option<(i64, String)>,
}

struct Inner {
    transport: Arc<dyn Transport>,
    host: Arc<dyn HostInfo>,
    read_settings: ReadSettings,
    /// `signal.oscDevicesFound.emit()` on the main thread (`_emit`).
    changed: Arc<dyn Fn() + Send + Sync>,
    state: Mutex<State>,
    net: Mutex<Net>,
}

/// The discovery state (the module globals of `osc_discovery.py`). Cheap to clone.
#[derive(Clone)]
pub struct Discovery {
    inner: Arc<Inner>,
}

impl Discovery {
    pub fn new(
        transport: Arc<dyn Transport>,
        host: Arc<dyn HostInfo>,
        read_settings: ReadSettings,
        changed: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                transport,
                host,
                read_settings,
                changed,
                state: Mutex::default(),
                net: Mutex::default(),
            }),
        }
    }

    /// `service_name()`: "Gremlin-Platforms on <PC name>".
    pub fn service_name(&self) -> String {
        format!("Gremlin-Platforms on {}", self.inner.host.pc_name())
    }

    /// Announce this PC (on its addresses, or on `host` when one is set) on `port`, or stop
    /// announcing. Returns at once.
    pub fn set_announce(&self, on: bool, port: i64, host: &str) {
        {
            let mut s = lock(&self.inner.state);
            s.want.announce = on;
            s.want.port = port;
            s.want.host = host.to_owned();
        }
        self.kick(false);
    }

    /// Browse for OSC devices, or stop and forget them. Returns at once.
    pub fn set_find(&self, on: bool) {
        lock(&self.inner.state).want.find = on;
        self.kick(false);
    }

    /// The OSC devices found, sorted by name (case-insensitive, stable).
    pub fn found(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = lock(&self.inner.state)
            .found
            .iter()
            .map(|(_, row)| row.clone())
            .collect();
        rows.sort_by_key(|r| pytext::lower(&r.name));
        rows
    }

    /// `start()`: follows OSC's server settings from now on (and applies them now). Off in
    /// test mode. The caller connects `oscServerSettingsChanged` to [`Self::apply_settings`].
    pub fn start(&self, test_mode: bool) {
        if test_mode {
            log::info!(target: LOG, "OSC discovery off in test mode");
            return;
        }
        self.apply_settings();
    }

    /// Reads the switches and port from OSC's file and applies them.
    pub fn apply_settings(&self) {
        match (self.inner.read_settings)() {
            Ok(s) => {
                self.set_announce(s.announce, s.port, &s.host);
                self.set_find(s.find_devices);
            }
            Err(why) => log::error!(target: LOG, "OSC discovery: reading settings: {why}"),
        }
    }

    /// Stops announcing and browsing and closes the session (at quit). Waits up to `timeout`;
    /// does nothing when discovery never ran.
    pub fn shutdown(&self, timeout: Duration) {
        let idle = {
            let mut s = lock(&self.inner.state);
            s.stopping = true;
            s.want.announce = false;
            s.want.find = false;
            !s.has_session && s.worker.is_none()
        };
        if idle {
            return;
        }
        if let Some(worker) = self.kick(true) {
            if !worker.wait(timeout) {
                self.log_once(
                    "osc-discovery-quit",
                    log::Level::Warn,
                    "OSC discovery: still stopping at quit",
                );
            }
        }
    }

    /// True while the worker runs.
    pub fn is_busy(&self) -> bool {
        lock(&self.inner.state).worker.is_some()
    }

    /// Waits up to `timeout` for the worker to finish what is wanted; true when idle.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let clock = SystemClock;
        let deadline = clock.monotonic() + timeout;
        loop {
            let worker = lock(&self.inner.state).worker.clone();
            let Some(worker) = worker else {
                return true;
            };
            let now = clock.monotonic();
            if now >= deadline || !worker.wait(deadline - now) {
                return false;
            }
        }
    }

    /// `log_once(LOG, key, level, message)`: the first time for this key.
    fn log_once(&self, key: &'static str, level: log::Level, message: &str) {
        {
            let mut s = lock(&self.inner.state);
            if s.logged.contains(&key) {
                return;
            }
            s.logged.push(key);
        }
        log::log!(target: LOG, level, "{message} (shown once; it may keep happening)");
    }

    /// `log_once.reset()`: every problem may be logged again (a Run starts).
    pub fn reset_logged(&self) {
        lock(&self.inner.state).logged.clear();
    }

    /// Starts the worker unless it is running (it re-reads the wants each pass).
    fn kick(&self, at_quit: bool) -> Option<ThreadHandle> {
        let mut s = lock(&self.inner.state);
        if s.stopping && !at_quit {
            return None;
        }
        let nothing = !(s.want.announce || s.want.find) && !s.has_session;
        if nothing {
            return None;
        }
        if let Some(worker) = &s.worker {
            return Some(worker.clone());
        }
        let me = self.clone();
        match threads::start(THREAD_NAME, move || me.work(), None) {
            Ok(handle) => {
                s.worker = Some(handle.clone());
                Some(handle)
            }
            Err(why) => {
                log::error!(target: LOG, "OSC discovery: could not start its thread: {why}");
                None
            }
        }
    }

    fn work(&self) {
        loop {
            let want = lock(&self.inner.state).want.clone();
            if let Err(why) = self.apply(&want) {
                self.log_once(
                    "osc-discovery-apply",
                    log::Level::Error,
                    "OSC discovery: could not apply the switches",
                );
                log::debug!(target: LOG, "OSC discovery: {why}");
            }
            let mut s = lock(&self.inner.state);
            if s.want == want {
                s.worker = None;
                return;
            }
        }
    }

    fn apply(&self, want: &Want) -> Result<(), String> {
        let Want {
            announce,
            port,
            host,
            find,
        } = want;
        let (announce, port, find) = (*announce, *port, *find);
        let mut net = lock(&self.inner.net);
        if (announce || find) && net.session.is_none() {
            net.session = Some(self.inner.transport.open()?);
            lock(&self.inner.state).has_session = true;
        }
        let key = (port, host.clone());
        let announced = lock(&self.inner.state).own_name.clone();
        if let Some(name) = announced {
            if !announce || net.info_key.as_ref() != Some(&key) {
                {
                    let mut s = lock(&self.inner.state);
                    s.own_name = None;
                }
                net.info_key = None;
                if let Some(session) = net.session.as_mut() {
                    quietly(session.unregister(&name), "unannounce");
                }
            }
        }
        if announce && lock(&self.inner.state).own_name.is_none() && port > 0 {
            let announcement = self.announcement(port, host)?;
            let session = net.session.as_mut().ok_or("no session")?;
            let name = session.register(&announcement)?;
            lock(&self.inner.state).own_name = Some(name);
            net.info_key = Some(key);
        }
        if find && net.browser.is_none() {
            // Set before the browse starts: its first change must not be dropped.
            lock(&self.inner.state).browsing = true;
            let sink = self.sink();
            let started = net
                .session
                .as_mut()
                .ok_or_else(|| "no session".to_owned())
                .and_then(|session| session.browse(SERVICE_TYPE, sink));
            match started {
                Ok(browser) => net.browser = Some(browser),
                Err(why) => {
                    lock(&self.inner.state).browsing = false;
                    return Err(why);
                }
            }
        }
        if !find {
            if let Some(mut browser) = net.browser.take() {
                lock(&self.inner.state).browsing = false;
                quietly(browser.cancel(), "stop finding");
                let had = {
                    let mut s = lock(&self.inner.state);
                    let had = !s.found.is_empty();
                    s.found.clear();
                    had
                };
                if had {
                    (self.inner.changed)();
                }
            }
        }
        if !(announce || find) {
            if let Some(mut session) = net.session.take() {
                lock(&self.inner.state).has_session = false;
                quietly(session.close(), "close");
            }
        }
        Ok(())
    }

    /// `_service_info`; Err when the port cannot be announced.
    fn announcement(&self, port: i64, host: &str) -> Result<Announcement, String> {
        let port = u16::try_from(port).map_err(|_| format!("port {port} is not a port"))?;
        let pc = self.inner.host.pc_name();
        // `ServiceInfo(...)` refuses an instance name over 63 UTF-8 bytes or with an ASCII
        // control character (`BadTypeInNameException`): an apply error there, so here.
        let instance = self.service_name();
        if instance.len() > 63 {
            return Err(format!("Too long: '{instance}'"));
        }
        if instance.chars().any(|c| c.is_ascii_control()) {
            return Err(format!(
                "Ascii control character 0x00-0x1F and 0x7F illegal in '{instance}'"
            ));
        }
        Ok(Announcement {
            service_type: SERVICE_TYPE.to_owned(),
            name: format!("{instance}.{SERVICE_TYPE}"),
            addresses: self.addresses(host),
            port,
            server: format!("{pc}.local."),
        })
    }

    /// `_addresses`: the host given, or this PC's addresses less 0.0.0.0 and 127.0.0.1
    /// (127.0.0.1 when none are left); text that is no IPv4 address is skipped.
    fn addresses(&self, host: &str) -> Vec<Ipv4Addr> {
        let hosts: Vec<String> = if !host.is_empty() && host != "0.0.0.0" {
            vec![host.to_owned()]
        } else {
            let own: Vec<String> = self
                .inner
                .host
                .local_ipv4_addresses()
                .into_iter()
                .filter(|ip| ip != "0.0.0.0" && ip != "127.0.0.1")
                .collect();
            if own.is_empty() {
                vec!["127.0.0.1".to_owned()]
            } else {
                own
            }
        };
        hosts.iter().filter_map(|ip| ip.parse().ok()).collect()
    }

    fn sink(&self) -> Sink {
        let me = self.clone();
        Arc::new(move |change| me.on_change(change))
    }

    /// The browser handler (the transport's thread): keeps the found list current.
    pub fn on_change(&self, change: Change) {
        let changed = match change {
            Change::Renamed { from, to } => {
                let mut s = lock(&self.inner.state);
                if s.own_name.as_deref() == Some(from.as_str()) {
                    s.own_name = Some(to);
                }
                return;
            }
            Change::Removed { name } => {
                let mut s = lock(&self.inner.state);
                remove_found(&mut s, &name)
            }
            Change::Resolved {
                name,
                service_type,
                port,
                addresses,
            } => {
                let own = lock(&self.inner.state).own_name.as_deref() == Some(name.as_str());
                if own {
                    let mut s = lock(&self.inner.state);
                    remove_found(&mut s, &name)
                } else {
                    let Some(row) = lookup(&service_type, &name, port, &addresses) else {
                        return;
                    };
                    let mut s = lock(&self.inner.state);
                    if !s.browsing {
                        return;
                    }
                    match s.found.iter_mut().find(|(n, _)| *n == name) {
                        Some((_, old)) if *old == row => false,
                        Some((_, old)) => {
                            *old = row;
                            true
                        }
                        None => {
                            s.found.push((name, row));
                            true
                        }
                    }
                }
            }
        };
        if changed {
            (self.inner.changed)();
        }
    }
}

fn remove_found(s: &mut State, name: &str) -> bool {
    let before = s.found.len();
    s.found.retain(|(n, _)| n != name);
    s.found.len() != before
}

/// `_lookup` after the transport resolved the service: None without a port or an IPv4
/// address; the row's host is the first IPv4 address, its name the label before the type.
fn lookup(service_type: &str, name: &str, port: u16, addresses: &[IpAddr]) -> Option<Row> {
    if port == 0 {
        return None;
    }
    let host = addresses.iter().find(|a| a.is_ipv4())?.to_string();
    let suffix = format!(".{service_type}");
    let label = name.strip_suffix(&suffix).unwrap_or(name);
    Some(Row {
        name: label.to_owned(),
        host,
        port,
    })
}

fn quietly(result: Result<(), String>, what: &str) {
    if let Err(why) = result {
        log::debug!(target: LOG, "OSC discovery: {what}: {why}");
    }
}
