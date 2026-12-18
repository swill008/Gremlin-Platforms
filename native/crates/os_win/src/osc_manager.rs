// SPDX-License-Identifier: GPL-3.0-only

//! The OSC manager above the sockets (Python `gremlin/osc.py` `OscRuntime`).
//!
//! It decides when the port is open: the program is open ([`OscManager::open_always`] until
//! [`OscManager::close_always`]), a Run whose profile uses OSC inputs, a Listen, or a holder
//! such as the Monitor ([`OscManager::hold_open`]); [`OscManager::needs_port`] is `_needs_port`.
//! It binds an [`OscListener`] from the module file's server settings, names who needs the
//! port in the trace ([`OscManager::who`]), reports a bind failure with
//! `bind_error_detail`, and turns each received message into input rows: Listen capture,
//! then the rows the host matches, then [`OscHost::apply`] for each (the host turns a row's
//! value into a button or axis event; that is the app's side). Every host call is made with no
//! manager lock held, so a host may call back into the manager.
//!
//! Threads, as Python's: one pump thread ([`OscManager::start_pump`], started through
//! `gremlin_core::threads`) or the caller's [`OscManager::poll`] drains the listener's queue
//! in order and plays Python's main thread (sync answer, Listen, live values, the Monitor).
//! While a Run started on the input thread ([`OscHost::on_input_thread`]), each message's
//! inputs part is queued there first ([`OscHost::post_inputs`], `_on_input`), so it is
//! serialized with the Run's start and stop and Trace reads receive, match, event. Python's
//! main thread is a Qt thread; here it is the pump. The sender allow-list is applied by the listener itself. Python's
//! `_note_live`, recorders and `osc_traffic` taps are the host's, through [`OscHost`].

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock;
use gremlin_core::osc::{self, Value};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::trace::{self, OscArea, OscOpts, Tracer};

use crate::osc_net::{
    args_text, bind_address, bind_error_detail, bind_error_reason, trace_received, LimitedLog,
    OscListener, OscRoutes, OscServerSettings, OscShared, Received,
};
use crate::osc_traffic::{self, Direction};

/// The hold token recorders keep the port open with (`RECORDER_TOKEN`).
pub const RECORDER_TOKEN: &str = "osc-recorder";
/// Longest wait of one pump turn; a stop request ends the thread within this.
pub const PUMP_POLL: Duration = Duration::from_millis(20);
/// How long a listener may take to end (and so free its port).
const STOP_WAIT: Duration = Duration::from_secs(2);
/// OSC test mode's test message address (09 S180): under the reserved `/gremlin/` prefix next
/// to Feedback's sync address, never an input's. The receive path shows it in the Monitor and
/// the trace, and it reaches no input, Listen or Learn.
pub const TEST_ADDRESS: &str = "/gremlin/osc-test-mode";
/// How long Send test message waits for its own message (09 S180), on the program clock.
pub const TEST_WAIT: Duration = Duration::from_secs(2);

/// OSC test mode's status line (09 S179, D-OSC-TEST-MODE-WORDING), shown while it is on.
pub fn test_status_line(port: u16) -> String {
    format!(
        "OSC test mode: listening on 127.0.0.1:{port} only. Your OSC settings are paused \
         until you switch it off."
    )
}

/// The result line of Send test message (09 S180, D-OSC-TEST-MODE-WORDING).
pub fn test_outcome_text(outcome: &TestOutcome) -> String {
    match outcome {
        TestOutcome::Received { ms } => format!("Test message received in {ms} ms."),
        TestOutcome::NotReceived | TestOutcome::Off | TestOutcome::SendFailed => {
            "Test message not received within 2 s.".to_owned()
        }
    }
}

/// What Send test message found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestOutcome {
    /// The message came back through the receive path after `ms` milliseconds.
    Received { ms: u64 },
    /// Nothing came back within [`TEST_WAIT`].
    NotReceived,
    /// OSC test mode is off (or its port is not open): nothing was sent.
    Off,
    /// The datagram could not be sent.
    SendFailed,
}

/// One OSC input row, as the manager and its trace lines need it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OscRow {
    pub uid: String,
    /// `osc.input_name`, e.g. "OSC Axis 3".
    pub name: String,
    pub is_axis: bool,
    pub is_encoder: bool,
    pub is_pattern: bool,
    /// The row's address or pattern.
    pub label: String,
    /// What the row's data wants, shown when data does not match (`' '.join(row.data)`).
    pub wants: String,
}

impl OscRow {
    /// The Monitor's name for a match (`osc.match_name`): a pattern input names its pattern.
    pub fn match_name(&self) -> String {
        if self.is_pattern {
            format!("{} ({})", self.name, self.label)
        } else {
            self.name.clone()
        }
    }
}

/// The app's side: OSC's rows, the profile and the window. Every method may be called from
/// the pump thread or the caller's; none is called with a manager lock held.
pub trait OscHost: Send + Sync {
    /// OSC's server settings now (`osc.server_settings`).
    fn settings(&self) -> OscServerSettings;
    /// The open profile has a binding or Assign Hardware link on an OSC input
    /// (`osc.profile_uses_osc`).
    fn profile_uses_osc(&self) -> bool;
    /// The inputs whose address (and data) a message reaches (`OscRows.matches`).
    fn matches(&self, address: &str, args: &[Value]) -> Vec<OscRow>;
    /// The inputs that answer an address whatever the data (`OscRows.answered_by`).
    fn answered_by(&self, address: &str) -> Vec<OscRow>;
    /// The current mode's name (`ModeManager().current.name`).
    fn current_mode(&self) -> String;
    /// One matched row: make its event (`OscRuntime._apply`).
    fn apply(&self, row: &OscRow, args: &[Value], mode: &str, address: &str);
    /// A row was matched by `address`: live value and last address (`_note_live`).
    fn note_matched(&self, _row: &OscRow, _args: &[Value], _address: &str) {}
    /// Feedback's sync address: answered there, true when it was one
    /// (`osc_feedback.handle_incoming`); `peer` is who sent it.
    fn handle_sync(&self, _address: &str, _args: &[Value], _peer: SocketAddr) -> bool {
        false
    }
    /// A macro recording or similar wants every event even with no Run.
    fn recording(&self) -> bool {
        false
    }
    /// Held buttons now (the Stop line counts them).
    fn held_count(&self) -> usize {
        0
    }
    /// Stop: every held button gets its release (`release_held`).
    fn release_held(&self) {}
    /// Stop: the Run's last values are dropped (`_osc_state("clear")`).
    fn run_stopped(&self) {}
    /// Every packet, once, before it is routed (`OscRuntime().incoming`, `osc.py:1180`):
    /// its address, data and who sent it. Search's Listen hears OSC here.
    fn incoming(&self, _address: &str, _args: &[Value], _peer: SocketAddr) {}
    /// A Listen captured a message (`learned` signal).
    fn learned(&self, _address: &str, _args: &[Value]) {}
    /// `listenChanged`.
    fn listen_changed(&self) {}
    /// The port's state changed (the Home OSC card).
    fn port_changed(&self, _info: &ListenInfo) {}
    /// An error to show (`showError`).
    fn show_error(&self, _title: &str, _detail: &str) {}
    /// True when called on the Run's thread (the input thread, not inline): `start` asks it
    /// (`input_thread.is_input_thread()`), and a Run started there gets each message's inputs
    /// on that thread ([`post_inputs`](Self::post_inputs)).
    fn on_input_thread(&self) -> bool {
        false
    }
    /// Runs a message's inputs part on the Run's thread, after what is queued there; dropped
    /// when that thread has ended (`input_thread.call(self._on_input, ...)`).
    fn post_inputs(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
    /// Feedback's sync address, with no side effects (`osc_feedback.is_sync_address`).
    fn is_sync_address(&self, _address: &str) -> bool {
        false
    }
}

/// The port's state for the Home OSC card (`listenInfo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenState {
    Listening,
    Failed,
    Closed,
}

/// `listenInfo()`: state, host, port and why ("off" when OSC is Off; for a failure, the reason).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListenInfo {
    pub state: ListenState,
    pub host: String,
    pub port: u16,
    pub reason: String,
}

/// The listener with the host and port it was asked for (the port may be 0: the OS picks).
struct Bound {
    listener: OscListener,
    host: String,
    port: u16,
}

enum Note {
    ListenChanged,
    PortChanged(ListenInfo),
    ShowError(String, String),
    /// A listener opened: its messages need the pump (Python's `OscListener(host, port,
    /// self._from_thread)` hands every packet on from the moment it binds).
    Bound,
}

#[derive(Default)]
struct State {
    bound: Option<Bound>,
    always: bool,
    /// OSC test mode (09 S178; the control API's `test.osc_loopback`, 13 S55): 127.0.0.1 on an
    /// OS-picked port, whatever OSC's saved settings say. Never saved: off at every start.
    loopback: bool,
    running: bool,
    uses_osc: bool,
    learn: bool,
    hold_learn: bool,
    learn_owner: Option<u64>,
    settings: OscServerSettings,
    bind_failure: Option<(String, u16, String)>,
    info_sent: Option<ListenInfo>,
    holders: BTreeSet<String>,
    notes: Vec<Note>,
    /// The Run runs on the input thread: each message's inputs go there (`_input_here`).
    input_here: bool,
}

struct Inner {
    host: Arc<dyn OscHost>,
    tracer: Tracer,
    shared: OscShared,
    test_mode: bool,
    limiter: LimitedLog,
    state: Mutex<State>,
    stop: Arc<Event>,
    pump: Mutex<Option<ThreadHandle>>,
    /// Send test message: when its message came back (program clock), and the wake.
    test_seen: Mutex<Option<Duration>>,
    test_event: Event,
}

/// The OSC runtime singleton's logic; clones share one state.
#[derive(Clone)]
pub struct OscManager {
    inner: Arc<Inner>,
}

/// A hold token as the trace names it (`_holder_name`).
fn holder_name(token: &str) -> &'static str {
    if token == RECORDER_TOKEN {
        "recording"
    } else {
        "Monitor"
    }
}

fn peer_host(received: &Received) -> String {
    received.peer.ip().to_string()
}

impl OscManager {
    /// `test_mode`: nothing listens on the network (13 S32). `tracer`: where the lines go.
    pub fn new(host: Arc<dyn OscHost>, tracer: Tracer, test_mode: bool) -> Self {
        let settings = host.settings();
        Self {
            inner: Arc::new(Inner {
                host,
                tracer,
                shared: OscShared::new(),
                test_mode,
                limiter: LimitedLog::default(),
                state: Mutex::new(State {
                    settings,
                    ..State::default()
                }),
                stop: Arc::new(Event::new()),
                pump: Mutex::new(None),
                test_seen: Mutex::new(None),
                test_event: Event::new(),
            }),
        }
    }

    /// What the listener and a sender share (the last sender, the types received).
    pub fn shared(&self) -> &OscShared {
        &self.inner.shared
    }

    /// The output routes from the settings now.
    pub fn routes_of(module: &gremlin_core::stores::ModuleFile) -> OscRoutes {
        OscRoutes::from_module(module)
    }

    fn osc(&self, area: OscArea, text: &str, opts: OscOpts<'_>) {
        self.inner.tracer.osc(area, text, opts);
    }

    fn on(&self, area: OscArea) -> bool {
        self.inner.tracer.osc_on(area)
    }

    /// Hands the queued notifications to the host, with no lock held.
    fn flush(&self) {
        let notes = std::mem::take(&mut lock(&self.inner.state).notes);
        for note in notes {
            match note {
                Note::ListenChanged => {
                    self.inner.host.listen_changed();
                    self.inner.shared.signals().emit_listen_changed();
                }
                Note::PortChanged(info) => {
                    self.inner.host.port_changed(&info);
                    // Python's `_port_changed` emits `listenChanged` too.
                    self.inner.shared.signals().emit_listen_changed();
                }
                Note::ShowError(title, detail) => self.inner.host.show_error(&title, &detail),
                Note::Bound => {
                    if let Err(error) = self.start_pump() {
                        log::error!(target: "system",
                            "OSC: the receive pump could not start; messages are not read ({error})");
                    }
                }
            }
        }
    }

    // -- state ------------------------------------------------------------------------

    pub fn is_listening(&self) -> bool {
        lock(&self.inner.state).learn
    }

    /// True when `owner` started the current Listen (or nobody did).
    pub fn listens_for(&self, owner: u64) -> bool {
        lock(&self.inner.state)
            .learn_owner
            .is_none_or(|held| held == owner)
    }

    pub fn is_open(&self) -> bool {
        lock(&self.inner.state).bound.is_some()
    }

    /// The port the OS gave the open listener (tests bind port 0).
    pub fn bound_addr(&self) -> Option<std::net::SocketAddr> {
        lock(&self.inner.state)
            .bound
            .as_ref()
            .map(|b| b.listener.local_addr())
    }

    pub fn is_running(&self) -> bool {
        lock(&self.inner.state).running
    }

    /// `_needs_port`: with `always`, `bind` itself closes the port when OSC is Off.
    fn needs_port(s: &State) -> bool {
        s.always || s.loopback || s.learn || !s.holders.is_empty() || (s.running && s.uses_osc)
    }

    /// `_who`: who needs the port now.
    pub fn who(&self) -> String {
        Self::who_of(&lock(&self.inner.state))
    }

    fn who_of(s: &State) -> String {
        let mut who: Vec<String> = Vec::new();
        if s.running && s.uses_osc {
            who.push("Run".to_owned());
        }
        if s.learn {
            who.push("Listen".to_owned());
        }
        let names: BTreeSet<&str> = s.holders.iter().map(|t| holder_name(t)).collect();
        who.extend(names.into_iter().map(str::to_owned));
        if s.always {
            who.push("always listening".to_owned());
        }
        if s.loopback {
            who.push("OSC test mode".to_owned());
        }
        if who.is_empty() {
            "nobody".to_owned()
        } else {
            who.join(", ")
        }
    }

    /// `listenInfo()`.
    pub fn listen_info(&self) -> ListenInfo {
        let settings = self.inner.host.settings();
        Self::info_of(&lock(&self.inner.state), &settings)
    }

    fn info_of(s: &State, saved: &OscServerSettings) -> ListenInfo {
        if let Some(b) = &s.bound {
            return ListenInfo {
                state: ListenState::Listening,
                host: b.host.clone(),
                port: b.listener.local_addr().port(),
                reason: String::new(),
            };
        }
        if let Some((host, port, reason)) = &s.bind_failure {
            return ListenInfo {
                state: ListenState::Failed,
                host: host.clone(),
                port: *port,
                reason: reason.clone(),
            };
        }
        ListenInfo {
            state: ListenState::Closed,
            host: bind_address(&saved.host),
            port: saved.port,
            reason: if saved.enabled { "" } else { "off" }.to_owned(),
        }
    }

    /// `_port_changed`: tells the host only when `listenInfo` differs from what it was told.
    fn port_changed(&self, s: &mut State) {
        let saved = self.inner.host.settings();
        let info = Self::info_of(s, &saved);
        if s.info_sent.as_ref() != Some(&info) {
            s.info_sent = Some(info.clone());
            s.notes.push(Note::PortChanged(info));
        }
    }

    // -- the port -------------------------------------------------------------------

    /// Program start-up: listen while "Listen for OSC messages" is on, Run or not.
    pub fn open_always(&self) {
        {
            let mut s = lock(&self.inner.state);
            s.always = true;
            self.bind(&mut s, true);
        }
        self.flush();
    }

    /// Quit: the port closes unless something else still holds it.
    pub fn close_always(&self) {
        {
            let mut s = lock(&self.inner.state);
            if self.on(OscArea::Setup) {
                self.osc(
                    OscArea::Setup,
                    "Quit: always listening ended",
                    OscOpts::default(),
                );
            }
            s.always = false;
            self.close_if_idle(&mut s);
        }
        self.flush();
    }

    /// OSC test mode on (09 S178-S179; the control API's `test.osc_loopback`, 13 S55): the
    /// real listener opens on 127.0.0.1 with an OS-picked port, whatever OSC's saved settings
    /// say, in the program and in the test mode alike. The bound port; none when the bind
    /// failed. Turning it on again changes nothing.
    pub fn open_loopback(&self) -> Option<u16> {
        let (port, was_on) = {
            let mut s = lock(&self.inner.state);
            let was_on = s.loopback;
            s.loopback = true;
            self.bind(&mut s, false);
            (
                s.bound.as_ref().map(|b| b.listener.local_addr().port()),
                was_on,
            )
        };
        if !was_on {
            match port {
                Some(port) => self.setup_line(&format!("OSC test mode on (127.0.0.1:{port})")),
                None => {
                    // The port did not open: test mode is not on (the saved settings return).
                    lock(&self.inner.state).loopback = false;
                    self.sync_bind();
                }
            }
        }
        self.flush();
        port
    }

    /// OSC test mode off: the port goes back to OSC's saved settings (as [`sync_bind`] does),
    /// or closes when nothing needs it (the test mode keeps OSC off).
    pub fn close_loopback(&self) {
        {
            let mut s = lock(&self.inner.state);
            if !s.loopback {
                return;
            }
            s.loopback = false;
            if self.inner.test_mode || Self::needs_port(&s) {
                self.bind(&mut s, true);
            } else {
                self.close_if_idle(&mut s);
            }
        }
        self.setup_line("OSC test mode off");
        self.flush();
    }

    /// OSC test mode is on (the switch), whether or not its port is open.
    pub fn loopback_on(&self) -> bool {
        lock(&self.inner.state).loopback
    }

    /// The port OSC test mode listens on while it is on and open.
    pub fn loopback_port(&self) -> Option<u16> {
        let s = lock(&self.inner.state);
        if !s.loopback {
            return None;
        }
        s.bound.as_ref().map(|b| b.listener.local_addr().port())
    }

    /// Send test message (09 S180): one real OSC message over UDP to 127.0.0.1 and the port of
    /// OSC test mode, then a wait of up to [`TEST_WAIT`] on the program clock for the same
    /// message to come out of the receive path. Blocks: call it off the Qt thread.
    pub fn send_test_message(&self) -> TestOutcome {
        let Some(port) = self.loopback_port() else {
            return TestOutcome::Off;
        };
        let Ok(bytes) = osc::encode_message(&osc::Message {
            address: TEST_ADDRESS.to_owned(),
            args: Vec::new(),
        }) else {
            return TestOutcome::SendFailed;
        };
        let clock = clock::program();
        *lock(&self.inner.test_seen) = None;
        self.inner.test_event.clear();
        let started = clock.monotonic();
        let sent = std::net::UdpSocket::bind("127.0.0.1:0")
            .and_then(|socket| socket.send_to(&bytes, ("127.0.0.1", port)));
        if sent.is_err() {
            return TestOutcome::SendFailed;
        }
        if !clock.wait_timeout(&self.inner.test_event, TEST_WAIT) {
            return TestOutcome::NotReceived;
        }
        let seen = lock(&self.inner.test_seen).unwrap_or(started);
        let ms = seen.saturating_sub(started).as_millis();
        TestOutcome::Received {
            ms: u64::try_from(ms).unwrap_or(u64::MAX),
        }
    }

    /// The test message came out of the receive path.
    fn test_received(&self, received: &Received) {
        trace_received(&self.inner.tracer, received);
        *lock(&self.inner.test_seen) = Some(clock::program().monotonic());
        self.inner.test_event.set();
    }

    fn setup_line(&self, text: &str) {
        if self.on(OscArea::Setup) {
            self.osc(OscArea::Setup, text, OscOpts::default());
        }
    }

    fn close_if_idle(&self, s: &mut State) {
        if !Self::needs_port(s) {
            s.bind_failure = None;
            self.unbind(s, true);
            self.port_changed(s);
        }
    }

    /// Keeps the port open for `token` (the Monitor) until [`release_open`](Self::release_open);
    /// false when it can't bind.
    pub fn hold_open(&self, token: &str) -> bool {
        let open = {
            let mut s = lock(&self.inner.state);
            s.holders.insert(token.to_owned());
            self.bind(&mut s, true);
            if self.on(OscArea::Setup) {
                if s.bound.is_some() {
                    self.osc(
                        OscArea::Setup,
                        &format!("{} holds the port", holder_name(token)),
                        OscOpts::default(),
                    );
                } else {
                    self.osc(
                        OscArea::Setup,
                        &format!("{} could not open the port", holder_name(token)),
                        OscOpts {
                            blocked: true,
                            warning: true,
                            key: Some(&format!("hold {token}")),
                            ..OscOpts::default()
                        },
                    );
                }
            }
            s.bound.is_some()
        };
        self.flush();
        open
    }

    /// `token` no longer needs the port; it closes when nothing else does.
    pub fn release_open(&self, token: &str) {
        {
            let mut s = lock(&self.inner.state);
            if s.holders.contains(token) && self.on(OscArea::Setup) {
                self.osc(
                    OscArea::Setup,
                    &format!("{} released the port", holder_name(token)),
                    OscOpts::default(),
                );
            }
            s.holders.remove(token);
            self.close_if_idle(&mut s);
        }
        self.flush();
    }

    /// Listen for the next message (every message with `hold`). `owner` is the page asking.
    /// False when the port can't open (the host is shown the error).
    pub fn listen_once(&self, hold: bool, owner: Option<u64>) -> bool {
        let ok = {
            let mut s = lock(&self.inner.state);
            s.hold_learn = hold;
            s.learn_owner = owner;
            let failure = self.bind(&mut s, false);
            if s.bound.is_none() {
                s.learn = false;
                s.hold_learn = false;
                s.learn_owner = None;
                s.notes.push(Note::ListenChanged);
                let detail = match failure {
                    Some((title, detail)) => format!("{title} {detail}"),
                    None => "Turn OSC on and check its host and port in OSC \u{203a} Module Setup."
                        .to_owned(),
                };
                s.notes.push(Note::ShowError(
                    "The program couldn't start the OSC listener.".to_owned(),
                    detail,
                ));
                false
            } else {
                s.learn = true;
                s.notes.push(Note::ListenChanged);
                log::info!(target: "system", "OSC listen-once waiting for next packet hold={}",
                    if hold { "True" } else { "False" });
                if self.on(OscArea::Setup) {
                    let what = if hold { "Bulk capture" } else { "one message" };
                    self.osc(
                        OscArea::Setup,
                        &format!("Listen started ({what})"),
                        OscOpts::default(),
                    );
                }
                true
            }
        };
        self.flush();
        ok
    }

    pub fn listen_bulk(&self, owner: Option<u64>) -> bool {
        self.listen_once(true, owner)
    }

    /// Stop listening. With `owner`, only a Listen it started (or one nobody owns) stops.
    pub fn cancel_listen(&self, owner: Option<u64>) {
        {
            let mut s = lock(&self.inner.state);
            if let Some(owner) = owner {
                if s.learn_owner.is_some_and(|held| held != owner) {
                    if self.on(OscArea::Setup) {
                        self.osc(
                            OscArea::Setup,
                            "Listen Cancel from another window ignored (it didn't start it)",
                            OscOpts {
                                blocked: true,
                                key: Some("listen-cancel"),
                                ..OscOpts::default()
                            },
                        );
                    }
                    return;
                }
            }
            s.learn_owner = None;
            s.hold_learn = false;
            let was = s.learn;
            s.learn = false;
            self.close_if_idle(&mut s);
            if was {
                s.notes.push(Note::ListenChanged);
                log::info!(target: "system", "OSC listen-once cancelled");
                if self.on(OscArea::Setup) {
                    self.osc(OscArea::Setup, "Listen cancelled", OscOpts::default());
                }
            }
        }
        self.flush();
    }

    /// `_bind`: opens the port with the current settings (rebinds when they differ). A failure
    /// is logged and returned as (title, detail), and shown only with `report`.
    fn bind(&self, s: &mut State, report: bool) -> Option<(String, String)> {
        if self.inner.test_mode && !s.loopback {
            s.bind_failure = None;
            self.unbind(s, true);
            self.port_changed(s);
            log::info!(target: "system",
                "OSC listener off in test mode (nothing listens on the network)");
            return None;
        }
        let mut settings = self.inner.host.settings();
        if s.loopback {
            // OSC test mode (09 S178): the saved settings are paused.
            settings = OscServerSettings {
                host: "127.0.0.1".to_owned(),
                port: 0,
                enabled: true,
                allow_senders: Vec::new(),
                ..settings
            };
        }
        s.settings = settings.clone();
        let host = bind_address(&settings.host);
        let port = settings.port;
        if !settings.enabled {
            s.bind_failure = None;
            self.unbind(s, true);
            self.port_changed(s);
            log::info!(target: "system", "OSC listener off in OSC's settings");
            if self.on(OscArea::Receive) {
                self.osc(
                    OscArea::Receive,
                    &format!(
                        "port not opened: OSC is Off in OSC Setup ({})",
                        Self::who_of(s)
                    ),
                    OscOpts {
                        blocked: true,
                        key: Some("off"),
                        ..OscOpts::default()
                    },
                );
            }
            return None;
        }
        if let Some(b) = &s.bound {
            if b.host == host && b.port == port {
                b.listener.set_allow_senders(&settings.allow_senders);
                return None;
            }
        }
        self.unbind(s, false); // a rebind isn't a "closed" in between
        match OscListener::start_traced(
            &host,
            port,
            self.inner.shared.clone(),
            &settings.allow_senders,
            self.inner.tracer.clone(),
        ) {
            Ok(listener) => {
                let bound_port = listener.local_addr().port();
                s.bound = Some(Bound {
                    listener,
                    host: host.clone(),
                    port,
                });
                s.bind_failure = None;
                self.port_changed(s);
                s.notes.push(Note::Bound);
                if self.on(OscArea::Receive) {
                    self.osc(
                        OscArea::Receive,
                        &format!("port {host}:{bound_port} open ({})", Self::who_of(s)),
                        OscOpts::default(),
                    );
                }
                None
            }
            Err(error) => {
                let failure = (
                    format!("The program couldn't use {host}:{port} for OSC."),
                    bind_error_detail(port, &error),
                );
                s.bind_failure = Some((host.clone(), port, bind_error_reason(&host, port, &error)));
                // Logged as well as shown (OX3): the user log and the program log.
                log::error!(target: "user", "OSC: {} {}", failure.0, failure.1);
                log::error!(target: "system", "OSC: {} {}", failure.0, failure.1);
                if self.on(OscArea::Receive) {
                    self.osc(
                        OscArea::Receive,
                        &format!("{} {} ({})", failure.0, failure.1, Self::who_of(s)),
                        OscOpts {
                            warning: true,
                            key: Some(&format!("bind {host}:{port}")),
                            ..OscOpts::default()
                        },
                    );
                }
                self.port_changed(s);
                if report {
                    s.notes
                        .push(Note::ShowError(failure.0.clone(), failure.1.clone()));
                }
                Some(failure)
            }
        }
    }

    fn unbind(&self, s: &mut State, notify: bool) {
        let Some(bound) = s.bound.take() else {
            return;
        };
        bound.listener.stop(STOP_WAIT);
        if self.on(OscArea::Receive) {
            self.osc(OscArea::Receive, "port closed", OscOpts::default());
        }
        if notify {
            self.port_changed(s);
        }
    }

    /// Settings changed: apply them at once while a profile runs or a Listen is open (turning
    /// OSC on binds; a failed bind tries again).
    pub fn sync_bind(&self) {
        {
            let mut s = lock(&self.inner.state);
            if !Self::needs_port(&s) {
                s.settings = self.inner.host.settings();
                self.port_changed(&mut s);
            } else {
                self.bind(&mut s, true);
                if s.bound.is_none() && s.learn {
                    s.learn = false;
                    s.hold_learn = false;
                    s.notes.push(Note::ListenChanged);
                }
            }
        }
        self.flush();
    }

    // -- Run ------------------------------------------------------------------------

    /// A profile starts running: listen until [`stop`](Self::stop) when it uses OSC inputs
    /// (`start` and `_start_here`).
    pub fn start(&self) {
        let uses = self.inner.host.profile_uses_osc();
        let here = self.inner.host.on_input_thread();
        self.inner.limiter.reset();
        {
            let mut s = lock(&self.inner.state);
            s.running = true;
            s.input_here = here;
            s.uses_osc = uses;
            if let Some(b) = &s.bound {
                b.listener.new_run();
            }
            if self.on(OscArea::Setup) {
                let text = if uses {
                    "Run: the profile uses OSC inputs"
                } else if s.always {
                    "Run: the profile has no OSC inputs"
                } else {
                    "Run: the profile has no OSC inputs (port not opened for it)"
                };
                self.osc(OscArea::Setup, text, OscOpts::default());
            }
            if Self::needs_port(&s) {
                let before = s.bound.as_ref().map(|b| (b.host.clone(), b.port));
                let was_open = s.bound.is_some();
                // Always listening: a port that couldn't open showed its error at start-up;
                // a Run shows it again only when it uses OSC inputs.
                let report = uses || !s.always;
                self.bind(&mut s, report);
                if uses && was_open && self.on(OscArea::Receive) {
                    let same = s.bound.as_ref().map(|b| (b.host.clone(), b.port)) == before;
                    if let (true, Some(b)) = (same, &s.bound) {
                        let text = format!(
                            "port {}:{} already open; now used by {}",
                            b.host,
                            b.listener.local_addr().port(),
                            Self::who_of(&s)
                        );
                        self.osc(OscArea::Receive, &text, OscOpts::default());
                    }
                }
            } else {
                s.settings = self.inner.host.settings();
                log::info!(target: "system", "OSC port not opened: the profile has no OSC inputs");
            }
        }
        self.flush();
    }

    /// The profile stopped: held buttons released, port closed.
    pub fn stop(&self) {
        if self.on(OscArea::Setup) {
            let held = self.inner.host.held_count();
            self.osc(
                OscArea::Setup,
                &format!("Stop: {held} held inputs released"),
                OscOpts::default(),
            );
        }
        // Released while still running: the host's events only reach the profile then.
        self.inner.host.release_held();
        {
            let mut s = lock(&self.inner.state);
            s.running = false;
            s.input_here = false;
        }
        self.inner.host.run_stopped();
        {
            let mut s = lock(&self.inner.state);
            s.uses_osc = false;
            s.hold_learn = false;
            s.learn = false;
            s.notes.push(Note::ListenChanged);
            self.close_if_idle(&mut s);
        }
        self.flush();
    }

    // -- receiving ------------------------------------------------------------------

    /// Dispatches every message waiting; returns how many. Bounded by the queue's size.
    pub fn poll(&self) -> usize {
        let mut count = 0;
        loop {
            let next = {
                let s = lock(&self.inner.state);
                s.bound.as_ref().and_then(|b| b.listener.try_recv())
            };
            let Some(received) = next else {
                return count;
            };
            self.dispatch(&received);
            count += 1;
        }
    }

    /// The pump: a thread that calls [`poll`](Self::poll) until [`shutdown`](Self::shutdown)
    /// or the last clone of the manager is gone. Started by the first port that opens, so
    /// every bound listener's messages are read; calling it again does nothing.
    pub fn start_pump(&self) -> std::io::Result<()> {
        let mut pump = lock(&self.inner.pump);
        if pump.is_some() {
            return Ok(());
        }
        // Weak: the pump doesn't keep the manager (and its port) alive.
        let me = Arc::downgrade(&self.inner);
        let stop = Arc::clone(&self.inner.stop);
        stop.clear();
        let handle = threads::start(
            "OSC manager",
            move || {
                while !stop.is_set() {
                    let Some(inner) = me.upgrade() else {
                        return;
                    };
                    let polled = OscManager { inner }.poll();
                    if polled == 0 {
                        stop.wait_timeout(PUMP_POLL);
                    }
                }
            },
            Some(threads::stop_on(&self.inner.stop)),
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
        *pump = Some(handle);
        Ok(())
    }

    /// Ends the pump and closes the port; waits at most `timeout` for the pump.
    pub fn shutdown(&self, timeout: Duration) -> bool {
        self.inner.stop.set();
        let handle = lock(&self.inner.pump).take();
        let ended = handle.is_none_or(|h| h.wait(timeout));
        {
            let mut s = lock(&self.inner.state);
            s.always = false;
            s.holders.clear();
            s.learn = false;
            s.running = false;
            self.close_if_idle(&mut s);
        }
        self.flush();
        ended
    }

    /// One received message to its rows (`_on_main`, `_handle` and `_on_input`, in that order
    /// of checks). The sender allow-list was applied by the listener. Every message is noted
    /// in the Monitor's traffic log with what it matched (`osc_traffic.note`).
    pub fn dispatch(&self, received: &Received) {
        let traffic = self.inner.shared.traffic();
        let peer = crate::osc_net::peer_text(received.peer);
        match self.handle(received) {
            // The Monitor still shows it (all incoming messages, D-09-OSC-MONITOR).
            None => traffic.note(
                Direction::In,
                &received.address,
                &received.args,
                &peer,
                &[osc_traffic::SYNC.to_owned()],
            ),
            Some(rows) => {
                let matched: Vec<String> = rows.iter().map(OscRow::match_name).collect();
                traffic.note(
                    Direction::In,
                    &received.address,
                    &received.args,
                    &peer,
                    &matched,
                );
            }
        }
    }

    /// `dispatch` without the traffic note: the rows matched, None for a sync message.
    ///
    /// While a Run runs on the input thread (`_route`, read once per message), the message is
    /// split as Python splits it (`_from_thread`): its inputs part is queued to that thread
    /// first ([`inputs_part`](Self::inputs_part), `_on_input`), so it is serialized with the
    /// Run's start and stop there; the window's part (sync answer, Listen, live values, the
    /// Monitor) runs here ([`window_part`](Self::window_part), `_on_main` when routed).
    /// Otherwise the whole message is handled here (`_on_main`, `_handle`).
    fn handle(&self, received: &Received) -> Option<Vec<OscRow>> {
        // `self.incoming.emit(address, args, peer)`: every packet, before the route.
        self.inner
            .host
            .incoming(&received.address, &received.args, received.peer);
        // Send test message's own message (09 S180): shown in the Monitor and the trace, and
        // it reaches no input, Listen or Learn.
        if received.address == TEST_ADDRESS {
            self.test_received(received);
            return Some(Vec::new());
        }
        let (running, routed) = {
            let s = lock(&self.inner.state);
            (s.running, s.running && s.input_here)
        };
        if routed {
            let me = self.clone();
            let message = received.clone();
            self.inner
                .host
                .post_inputs(Box::new(move || me.inputs_part(&message)));
            return self.window_part(received);
        }
        let host = &self.inner.host;
        let address = received.address.as_str();
        let args = received.args.as_slice();
        let peer = peer_host(received);
        trace_received(&self.inner.tracer, received);
        // Feedback's sync address is answered there and reaches no input.
        if host.handle_sync(address, args, received.peer) {
            self.sync_line(address, running);
            return None;
        }
        self.listen_capture(address, args);
        if osc::is_pattern(address) {
            let why = osc::check(address, true);
            if !why.is_empty() {
                self.bad_pattern(address, &why, &peer);
                return Some(Vec::new());
            }
        }
        let rows = host.matches(address, args);
        for row in &rows {
            host.note_matched(row, args, address);
        }
        let mut refused = false;
        if rows.is_empty() && osc::is_pattern(address) && self.on(OscArea::Receive) {
            refused = true;
            self.wildcard_refused(address, &peer);
        }
        if !refused && self.on(OscArea::Inputs) {
            self.trace_match(address, &rows);
        }
        if !running && !host.recording() {
            for row in &rows {
                self.refused_inputs(&format!("{}: not running (no event)", row.name), &row.uid);
            }
            return Some(rows);
        }
        if rows.is_empty() {
            return Some(rows);
        }
        self.apply_rows(&rows, address, args);
        Some(rows)
    }

    /// A routed message's window part (`_on_main` and `_handle` with `to_input` true): the
    /// sync answer, Listen, then the rows matched with their live values, for the Monitor.
    /// Its Receive and match lines are the inputs part's.
    fn window_part(&self, received: &Received) -> Option<Vec<OscRow>> {
        let host = &self.inner.host;
        let address = received.address.as_str();
        let args = received.args.as_slice();
        if host.handle_sync(address, args, received.peer) {
            return None;
        }
        self.listen_capture(address, args);
        if osc::is_pattern(address) && !osc::check(address, true).is_empty() {
            // Written on the input thread (the inputs part).
            return Some(Vec::new());
        }
        let rows = host.matches(address, args);
        for row in &rows {
            host.note_matched(row, args, address);
        }
        Some(rows)
    }

    /// A routed message's inputs part, on the Run's thread (`_on_input`): the same checks as
    /// the window part in the same order (sync, bad pattern), its Receive and match lines
    /// before the event, so Trace reads receive, match, event, output. No running check: the
    /// host refuses a button when the Run stopped meanwhile.
    fn inputs_part(&self, received: &Received) {
        let host = &self.inner.host;
        let address = received.address.as_str();
        let args = received.args.as_slice();
        let peer = peer_host(received);
        trace_received(&self.inner.tracer, received);
        if host.is_sync_address(address) {
            self.sync_line(address, true);
            return;
        }
        if osc::is_pattern(address) {
            let why = osc::check(address, true);
            if !why.is_empty() {
                self.bad_pattern(address, &why, &peer);
                return;
            }
        }
        let rows = host.matches(address, args);
        if rows.is_empty() && osc::is_pattern(address) {
            if self.on(OscArea::Receive) {
                self.wildcard_refused(address, &peer);
            }
        } else if self.on(OscArea::Inputs) {
            self.trace_match(address, &rows);
        }
        if rows.is_empty() {
            return;
        }
        self.apply_rows(&rows, address, args);
    }

    /// The Receive line for Feedback's sync address.
    fn sync_line(&self, address: &str, running: bool) {
        if !self.on(OscArea::Receive) {
            return;
        }
        let text = if running {
            format!("sync {address} \u{2192} resend")
        } else {
            format!("sync {address} (not running: no resend)")
        };
        self.osc(
            OscArea::Receive,
            &text,
            OscOpts {
                rate: true,
                key: Some(&format!("sync {address}")),
                ..OscOpts::default()
            },
        );
    }

    /// A good incoming pattern that no input matches (OSC 1.0 matching, S148).
    fn wildcard_refused(&self, address: &str, peer: &str) {
        self.osc(
            OscArea::Receive,
            &format!("wildcard address {address} from {peer} (no input matches)"),
            OscOpts {
                blocked: true,
                warning: true,
                key: Some(&format!("wildcard {peer}")),
                ..OscOpts::default()
            },
        );
    }

    /// The matched rows' events: Pad arguments, then `apply` for each in the current mode.
    fn apply_rows(&self, rows: &[OscRow], address: &str, args: &[Value]) {
        let pad_args = lock(&self.inner.state).settings.pad_args;
        let padded;
        let payload: &[Value] = if args.is_empty() && pad_args {
            if self.on(OscArea::Inputs) {
                self.osc(
                    OscArea::Inputs,
                    &format!("{address}: no values; Pad arguments adds 1.0"),
                    OscOpts {
                        rate: true,
                        key: Some(&format!("{address} pad")),
                        ..OscOpts::default()
                    },
                );
            }
            padded = [Value::Double(1.0)];
            &padded
        } else {
            args
        };
        let host = &self.inner.host;
        let mode = host.current_mode();
        for row in rows {
            host.apply(row, payload, &mode, address);
        }
    }

    /// `_handle`'s Listen step: the capture, then a single Listen ends and the port closes
    /// when nothing else needs it.
    fn listen_capture(&self, address: &str, args: &[Value]) {
        let (owner, hold) = {
            let mut s = lock(&self.inner.state);
            if !s.learn {
                return;
            }
            let (owner, hold) = (s.learn_owner, s.hold_learn);
            if !hold {
                s.learn = false;
                s.notes.push(Note::ListenChanged);
            }
            (owner, hold)
        };
        self.flush();
        // Trace only (E6): Bulk capture filled the log otherwise.
        if self.on(OscArea::Setup) {
            let suffix = if hold { " (Bulk capture)" } else { "" };
            self.osc(
                OscArea::Setup,
                &format!("Listen captured {address} {}{suffix}", args_text(args)),
                OscOpts {
                    rate: true,
                    key: Some(&format!("listen {address}")),
                    ..OscOpts::default()
                },
            );
        }
        self.inner.host.learned(address, args);
        self.inner
            .shared
            .signals()
            .emit_learned(address, args, owner);
        {
            let mut s = lock(&self.inner.state);
            // A single Listen is over (unless a handler started a new one).
            if !s.learn && s.learn_owner == owner {
                s.learn_owner = None;
            }
            self.close_if_idle(&mut s);
        }
        self.flush();
    }

    /// An incoming address that is a bad pattern reaches nothing, quietly (E3): no error, at
    /// most 10 log lines per sender per Run, one Receive line.
    fn bad_pattern(&self, address: &str, why: &str, peer: &str) {
        self.inner.limiter.log(
            "system",
            &format!("osc-wildcard {peer}"),
            log::Level::Warn,
            &format!("OSC: a message from {peer} with the address {address} was ignored ({why})"),
        );
        if self.on(OscArea::Receive) {
            self.osc(
                OscArea::Receive,
                &format!("wildcard address {address} from {peer} ({why})"),
                OscOpts {
                    blocked: true,
                    warning: true,
                    key: Some(&format!("wildcard {peer}")),
                    ..OscOpts::default()
                },
            );
        }
    }

    fn refused_inputs(&self, text: &str, uid: &str) {
        if self.on(OscArea::Inputs) {
            self.osc(
                OscArea::Inputs,
                text,
                OscOpts {
                    blocked: true,
                    key: Some(uid),
                    ..OscOpts::default()
                },
            );
        }
    }

    /// `_trace_match`: the inputs one message reaches and how, or why none does.
    fn trace_match(&self, address: &str, rows: &[OscRow]) {
        if !rows.is_empty() {
            let incoming_pattern = osc::is_pattern(address);
            for row in rows {
                let mut kind = if row.is_axis { "axis" } else { "button" }.to_owned();
                if row.is_encoder {
                    kind = format!("encoder, {kind}");
                }
                let how = if incoming_pattern {
                    " from an incoming pattern".to_owned()
                } else if row.is_pattern {
                    format!(" by pattern {}", row.label)
                } else {
                    String::new()
                };
                self.osc(
                    OscArea::Inputs,
                    &format!("{address} \u{2192} {} ({kind}){how}", row.name),
                    OscOpts {
                        rate: true,
                        key: Some(&format!("{} {address}", row.uid)),
                        ..OscOpts::default()
                    },
                );
            }
            if !incoming_pattern && !rows[0].is_pattern {
                let hidden: Vec<String> = self
                    .inner
                    .host
                    .answered_by(address)
                    .iter()
                    .filter(|r| r.is_pattern)
                    .map(OscRow::match_name)
                    .collect();
                if !hidden.is_empty() {
                    self.osc(
                        OscArea::Inputs,
                        &format!(
                            "{address}: the exact input wins; not sent to {}",
                            hidden.join(", ")
                        ),
                        OscOpts {
                            rate: true,
                            key: Some(&format!("{address} hidden")),
                            ..OscOpts::default()
                        },
                    );
                }
            }
            return;
        }
        let answering = self.inner.host.answered_by(address);
        let blocked = |text: &str| {
            self.osc(
                OscArea::Inputs,
                text,
                OscOpts {
                    blocked: true,
                    key: Some(address),
                    ..OscOpts::default()
                },
            );
        };
        if answering.is_empty() {
            blocked(&format!("{address}: no input answers"));
        } else {
            let wants: Vec<String> = answering
                .iter()
                .map(|r| format!("{} wants {}", r.name, r.wants))
                .collect();
            blocked(&format!(
                "{address}: data doesn't match ({})",
                wants.join(", ")
            ));
        }
    }

    /// The program's own tracer, for hosts that have none of their own.
    pub fn global_tracer() -> &'static Tracer {
        trace::global()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
    use std::net::UdpSocket;
    use std::time::UNIX_EPOCH;

    const WAIT: Duration = Duration::from_secs(5);

    /// One applied OSC message: (unit id, args, mode, address).
    type Applied = (String, Vec<Value>, String, String);

    #[derive(Default)]
    struct Fake {
        settings: Mutex<OscServerSettings>,
        uses_osc: Mutex<bool>,
        rows: Mutex<Vec<(String, OscRow)>>,
        applied: Mutex<Vec<Applied>>,
        learned: Mutex<Vec<String>>,
        incoming: Mutex<Vec<(String, Vec<Value>, SocketAddr)>>,
        errors: Mutex<Vec<(String, String)>>,
        infos: Mutex<Vec<ListenInfo>>,
        changes: Mutex<u32>,
        held: Mutex<usize>,
        released: Mutex<u32>,
    }

    impl OscHost for Fake {
        fn settings(&self) -> OscServerSettings {
            lock(&self.settings).clone()
        }
        fn profile_uses_osc(&self) -> bool {
            *lock(&self.uses_osc)
        }
        fn matches(&self, address: &str, _args: &[Value]) -> Vec<OscRow> {
            lock(&self.rows)
                .iter()
                .filter(|(a, _)| a == address)
                .map(|(_, r)| r.clone())
                .collect()
        }
        fn answered_by(&self, address: &str) -> Vec<OscRow> {
            self.matches(address, &[])
        }
        fn current_mode(&self) -> String {
            "Default".to_owned()
        }
        fn apply(&self, row: &OscRow, args: &[Value], mode: &str, address: &str) {
            lock(&self.applied).push((
                row.uid.clone(),
                args.to_vec(),
                mode.to_owned(),
                address.to_owned(),
            ));
        }
        fn held_count(&self) -> usize {
            *lock(&self.held)
        }
        fn release_held(&self) {
            *lock(&self.released) += 1;
        }
        fn incoming(&self, address: &str, args: &[Value], peer: SocketAddr) {
            lock(&self.incoming).push((address.to_owned(), args.to_vec(), peer));
        }
        fn learned(&self, address: &str, _args: &[Value]) {
            lock(&self.learned).push(address.to_owned());
        }
        fn listen_changed(&self) {
            *lock(&self.changes) += 1;
        }
        fn port_changed(&self, info: &ListenInfo) {
            lock(&self.infos).push(info.clone());
        }
        fn show_error(&self, title: &str, detail: &str) {
            lock(&self.errors).push((title.to_owned(), detail.to_owned()));
        }
    }

    fn tracer(name: &str) -> Tracer {
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::from_secs(1000),
        );
        let dir =
            std::env::temp_dir().join(format!("gremlin_osc_mgr_{name}_{}", std::process::id()));
        let tracer = Tracer::new(Arc::new(clock), Some(dir));
        tracer.set_enabled(true);
        tracer.set_osc_all(true);
        tracer
    }

    fn fake_with_port0() -> Arc<Fake> {
        let fake = Arc::new(Fake::default());
        *lock(&fake.settings) = OscServerSettings {
            host: "127.0.0.1".to_owned(),
            port: 0,
            ..OscServerSettings::default()
        };
        fake
    }

    fn manager(name: &str, fake: &Arc<Fake>) -> (OscManager, Tracer) {
        let tr = tracer(name);
        let host: Arc<dyn OscHost> = fake.clone();
        (OscManager::new(host, tr.clone(), false), tr)
    }

    fn details(tracer: &Tracer, area: &str) -> Vec<String> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.control == format!("OSC {area}"))
            .map(|l| l.detail)
            .collect()
    }

    fn send(to: std::net::SocketAddr, address: &str, args: Vec<Value>) {
        let bytes = osc::encode_message(&osc::Message {
            address: address.to_owned(),
            args,
        })
        .expect("encode");
        let socket = UdpSocket::bind("127.0.0.1:0").expect("socket");
        socket.send_to(&bytes, to).expect("send");
    }

    fn wait_until(mut done: impl FnMut() -> bool) -> bool {
        let deadline = SystemClock.monotonic() + WAIT;
        while !done() && SystemClock.monotonic() < deadline {
            SystemClock.sleep(Duration::from_millis(10));
        }
        done()
    }

    /// Waits until the pump (started by the open port) has handled `count` messages in all:
    /// the Monitor's traffic note is the last step of each.
    fn wait_handled(m: &OscManager, count: usize) -> bool {
        wait_until(|| m.shared().traffic().recent().len() >= count)
    }

    fn row(uid: &str, name: &str) -> OscRow {
        OscRow {
            uid: uid.to_owned(),
            name: name.to_owned(),
            label: "/a".to_owned(),
            ..OscRow::default()
        }
    }

    #[test]
    fn hold_and_release_open_and_close_the_port() {
        let fake = fake_with_port0();
        let (m, tr) = manager("hold", &fake);
        assert!(!m.is_open());
        assert!(m.hold_open("monitor"));
        assert!(m.is_open());
        assert_eq!(m.who(), "Monitor");
        assert!(m.hold_open(RECORDER_TOKEN));
        assert_eq!(m.who(), "Monitor, recording");
        m.release_open("monitor");
        assert!(m.is_open(), "the recorder still holds it");
        m.release_open(RECORDER_TOKEN);
        assert!(!m.is_open());
        assert_eq!(m.who(), "nobody");
        let setup = details(&tr, "Setup and files");
        assert!(setup.contains(&"Monitor holds the port".to_owned()));
        assert!(setup.contains(&"recording holds the port".to_owned()));
        assert!(setup.contains(&"Monitor released the port".to_owned()));
        let receive = details(&tr, "Receive");
        assert!(receive
            .iter()
            .any(|d| d.starts_with("port 127.0.0.1:") && d.ends_with(" open (Monitor)")));
        assert!(receive.contains(&"port closed".to_owned()));
    }

    #[test]
    fn open_always_stays_open_until_close_always() {
        let fake = fake_with_port0();
        let (m, tr) = manager("always", &fake);
        m.open_always();
        assert!(m.is_open());
        assert_eq!(m.who(), "always listening");
        assert_eq!(m.listen_info().state, ListenState::Listening);
        m.hold_open("monitor");
        m.release_open("monitor");
        assert!(m.is_open());
        m.close_always();
        assert!(!m.is_open());
        assert!(
            details(&tr, "Setup and files").contains(&"Quit: always listening ended".to_owned())
        );
        let infos = lock(&fake.infos).clone();
        assert_eq!(infos.first().map(|i| i.state), Some(ListenState::Listening));
        assert_eq!(infos.last().map(|i| i.state), Some(ListenState::Closed));
    }

    #[test]
    fn osc_off_does_not_open_the_port() {
        let fake = fake_with_port0();
        lock(&fake.settings).enabled = false;
        let (m, tr) = manager("off", &fake);
        m.open_always();
        assert!(!m.is_open());
        let info = m.listen_info();
        assert_eq!(
            (info.state, info.reason.as_str()),
            (ListenState::Closed, "off")
        );
        assert!(details(&tr, "Receive")
            .contains(&"port not opened: OSC is Off in OSC Setup (always listening)".to_owned()));
    }

    #[test]
    fn test_mode_never_binds() {
        let fake = fake_with_port0();
        let tr = tracer("testmode");
        let host: Arc<dyn OscHost> = fake.clone();
        let m = OscManager::new(host, tr, true);
        m.open_always();
        assert!(!m.is_open());
    }

    /// 13 S55: loopback OSC binds 127.0.0.1 on an OS-picked port in test mode whatever the
    /// saved settings say, a real packet reaches the receive path, and closing frees the port.
    #[test]
    fn loopback_opens_a_real_port_in_test_mode_and_closes_it() {
        let fake = Arc::new(Fake::default());
        *lock(&fake.settings) = OscServerSettings {
            host: "8.8.8.8".to_owned(),
            port: 9,
            enabled: false,
            ..OscServerSettings::default()
        };
        let host: Arc<dyn OscHost> = fake.clone();
        let m = OscManager::new(host, tracer("loopback"), true);
        let port = m.open_loopback().expect("bound");
        assert_ne!(port, 0);
        assert_eq!(m.bound_addr().unwrap().ip().to_string(), "127.0.0.1");
        send(
            std::net::SocketAddr::from(([127, 0, 0, 1], port)),
            "/loop/test",
            vec![],
        );
        assert!(wait_until(|| !m.shared().traffic().recent().is_empty()));
        m.close_loopback();
        assert!(!m.is_open());
    }

    /// A UDP port on 127.0.0.1 the OS had free a moment ago.
    fn free_port() -> u16 {
        UdpSocket::bind("127.0.0.1:0")
            .expect("bind")
            .local_addr()
            .expect("addr")
            .port()
    }

    /// 09 S178, D-OSC-TEST-MODE-WORDING: OSC test mode works in the normal program (it was
    /// refused outside the test mode): it listens on 127.0.0.1 and an OS-picked port whatever
    /// the saved settings say, then switching it off goes back to the saved settings.
    #[test]
    fn osc_test_mode_switches_on_and_off_in_the_normal_program() {
        let saved = free_port();
        let fake = Arc::new(Fake::default());
        *lock(&fake.settings) = OscServerSettings {
            host: "127.0.0.1".to_owned(),
            port: saved,
            enabled: true,
            ..OscServerSettings::default()
        };
        let (m, _) = manager("switch-normal", &fake);
        m.open_always();
        assert_eq!(m.bound_addr().expect("saved port").port(), saved);
        assert!(!m.loopback_on());

        let port = m
            .open_loopback()
            .expect("test mode opens outside the test mode");
        assert!(m.loopback_on());
        assert_eq!(m.loopback_port(), Some(port));
        assert_eq!(m.bound_addr().unwrap().ip().to_string(), "127.0.0.1");
        assert_eq!(m.bound_addr().unwrap().port(), port);

        m.close_loopback();
        assert!(!m.loopback_on());
        assert_eq!(m.loopback_port(), None);
        assert_eq!(
            m.bound_addr()
                .expect("the saved settings listen again")
                .port(),
            saved
        );
    }

    /// 09 S178: with OSC Off in the saved settings, test mode still listens, and switching it
    /// off leaves the port closed (the saved settings say Off).
    #[test]
    fn osc_test_mode_pauses_saved_settings_that_say_off() {
        let fake = Arc::new(Fake::default());
        *lock(&fake.settings) = OscServerSettings {
            host: "8.8.8.8".to_owned(),
            port: 9,
            enabled: false,
            ..OscServerSettings::default()
        };
        let (m, _) = manager("switch-off-saved", &fake);
        m.open_always();
        assert!(!m.is_open());
        assert!(m.open_loopback().is_some());
        assert!(m.is_open());
        m.close_loopback();
        assert!(!m.is_open());
    }

    /// 09 S179: the trace lines in the OSC Setup area; the status line text; the holder name.
    #[test]
    fn osc_test_mode_writes_its_trace_lines() {
        let fake = fake_with_port0();
        let (m, tr) = manager("switch-trace", &fake);
        let port = m.open_loopback().expect("bound");
        assert!(m.who().contains("OSC test mode"));
        m.close_loopback();
        let setup = details(&tr, "Setup and files");
        assert!(
            setup.contains(&format!("OSC test mode on (127.0.0.1:{port})")),
            "{setup:?}"
        );
        assert!(setup.contains(&"OSC test mode off".to_owned()), "{setup:?}");
        assert_eq!(
            test_status_line(port),
            format!(
                "OSC test mode: listening on 127.0.0.1:{port} only. Your OSC settings are \
                 paused until you switch it off."
            )
        );
    }

    /// 09 S180: Send test message goes over UDP through the real receive path (Monitor and
    /// trace), reaches no input, and says how long it took; off, it sends nothing.
    #[test]
    fn send_test_message_round_trips_through_the_receive_path() {
        let fake = fake_with_port0();
        lock(&fake.rows).push((TEST_ADDRESS.to_owned(), row("u1", "OSC Button 1")));
        let (m, tr) = manager("switch-send", &fake);
        assert_eq!(m.send_test_message(), TestOutcome::Off);
        m.open_loopback().expect("bound");
        let outcome = m.send_test_message();
        assert!(
            matches!(outcome, TestOutcome::Received { ms } if ms < 2000),
            "{outcome:?}"
        );
        assert!(test_outcome_text(&outcome).starts_with("Test message received in "));
        assert!(wait_handled(&m, 1));
        let recent = m.shared().traffic().recent();
        assert_eq!(recent[0].address, TEST_ADDRESS);
        assert!(recent[0].matched.is_empty(), "reaches no input");
        assert!(lock(&fake.applied).is_empty(), "reaches no input");
        assert!(
            details(&tr, "Receive")
                .iter()
                .any(|d| d.contains(TEST_ADDRESS)),
            "traced like any message"
        );
        assert!(lock(&fake.incoming)
            .iter()
            .any(|(a, _, _)| a == TEST_ADDRESS));
        m.close_loopback();
        assert_eq!(m.send_test_message(), TestOutcome::Off);
        assert_eq!(
            test_outcome_text(&TestOutcome::NotReceived),
            "Test message not received within 2 s."
        );
    }

    #[test]
    fn run_opens_the_port_only_for_a_profile_with_osc_inputs() {
        let fake = fake_with_port0();
        let (m, tr) = manager("run", &fake);
        m.start();
        assert!(!m.is_open());
        m.stop();
        *lock(&fake.uses_osc) = true;
        *lock(&fake.held) = 2;
        m.start();
        assert!(m.is_open());
        assert_eq!(m.who(), "Run");
        m.stop();
        assert!(!m.is_open());
        assert_eq!(*lock(&fake.released), 2);
        let setup = details(&tr, "Setup and files");
        assert!(setup
            .contains(&"Run: the profile has no OSC inputs (port not opened for it)".to_owned()));
        assert!(setup.contains(&"Run: the profile uses OSC inputs".to_owned()));
        assert!(setup.contains(&"Stop: 2 held inputs released".to_owned()));
        assert!(details(&tr, "Receive")
            .iter()
            .any(|d| d.ends_with(" open (Run)")));
    }

    #[test]
    fn run_with_a_monitor_open_says_it_is_already_open() {
        let fake = fake_with_port0();
        *lock(&fake.uses_osc) = true;
        let (m, tr) = manager("already", &fake);
        m.hold_open("monitor");
        m.start();
        assert_eq!(m.who(), "Run, Monitor");
        assert!(details(&tr, "Receive")
            .iter()
            .any(|d| d.contains("already open; now used by Run, Monitor")));
        m.stop();
        assert!(m.is_open(), "the Monitor still holds it");
        m.release_open("monitor");
        assert!(!m.is_open());
    }

    #[test]
    fn a_message_reaches_its_row_through_the_pump() {
        let fake = fake_with_port0();
        *lock(&fake.uses_osc) = true;
        lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
        lock(&fake.rows).push(("/b".to_owned(), row("u2", "OSC Button 2")));
        let (m, tr) = manager("dispatch", &fake);
        m.start();
        m.start_pump().expect("pump");
        let addr = m.bound_addr().expect("open");
        send(addr, "/A", vec![Value::Int(1)]);
        assert!(wait_until(|| !lock(&fake.applied).is_empty()));
        let applied = lock(&fake.applied).clone();
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].0, "u1");
        assert_eq!(applied[0].1, vec![Value::Int(1)]);
        assert_eq!(applied[0].2, "Default");
        assert_eq!(applied[0].3, "/a");
        assert!(m.shutdown(WAIT));
        let receive = details(&tr, "Receive");
        assert!(receive
            .iter()
            .any(|d| d.starts_with("in 127.0.0.1:") && d.ends_with(" /a ,i 1")));
        let inputs = details(&tr, "Inputs");
        assert!(inputs.contains(&"/a \u{2192} OSC Button 1 (button)".to_owned()));
    }

    #[test]
    fn no_run_means_no_event_and_the_trace_says_so() {
        let fake = fake_with_port0();
        lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
        let (m, tr) = manager("norun", &fake);
        m.hold_open("monitor");
        send(m.bound_addr().expect("open"), "/a", vec![Value::Int(1)]);
        assert!(wait_handled(&m, 1));
        assert!(lock(&fake.applied).is_empty());
        assert!(details(&tr, "Inputs").contains(&"OSC Button 1: not running (no event)".to_owned()));
        m.release_open("monitor");
    }

    #[test]
    fn no_input_and_data_mismatch_lines() {
        let fake = fake_with_port0();
        let (m, tr) = manager("nomatch", &fake);
        m.hold_open("monitor");
        let addr = m.bound_addr().expect("open");
        send(addr, "/zzz", vec![]);
        assert!(wait_handled(&m, 1));
        let inputs = details(&tr, "Inputs");
        assert!(inputs.contains(&"/zzz: no input answers".to_owned()));
        let receive = details(&tr, "Receive");
        assert!(receive.iter().any(|d| d.ends_with(" /zzz (no values)")));
        m.release_open("monitor");
    }

    #[test]
    fn a_monitor_hold_alone_reads_messages_into_the_monitor_and_the_trace() {
        // OSC-RX (finding 9): the program never called `start_pump` or `poll`, so a received
        // message waited in the listener's queue: no Monitor row, no "in" line. Python's
        // listener hands every packet on from the moment it binds (`_from_thread`); here the
        // port that opens starts the pump. Nobody polls in this test.
        let fake = fake_with_port0();
        lock(&fake.rows).push(("/gear_toggle".to_owned(), row("u1", "OSC Button 1")));
        let (m, tr) = manager("holdonly", &fake);
        assert!(m.hold_open("monitor"));
        send(
            m.bound_addr().expect("open"),
            "/gear_toggle",
            vec![Value::Float(1.0)],
        );
        assert!(wait_handled(&m, 1), "the Monitor got the message");
        let entry = m.shared().traffic().recent()[0].clone();
        assert_eq!(entry.address, "/gear_toggle");
        assert_eq!(entry.matched, vec!["OSC Button 1".to_owned()]);
        assert_eq!(lock(&fake.incoming).len(), 1, "incoming heard it once");
        assert!(details(&tr, "Receive")
            .iter()
            .any(|d| d.starts_with("in 127.0.0.1:") && d.contains(" /gear_toggle ,f ")));
        m.release_open("monitor");
        assert!(m.shutdown(WAIT));
    }

    #[test]
    fn listen_changed_reaches_the_host_and_the_signal_listeners_in_that_order() {
        // `OscRuntime.listenChanged` (J2-W2A) comes from Listen and from a port change; the
        // host is told first, then the listeners, once each.
        let fake = fake_with_port0();
        let (m, _tr) = manager("signal", &fake);
        let heard = Arc::new(Mutex::new(Vec::<usize>::new()));
        let (sink, host) = (Arc::clone(&heard), Arc::clone(&fake));
        let id = m.shared().signals().on_listen_changed(Arc::new(move || {
            let told = *lock(&host.changes) as usize + lock(&host.infos).len();
            lock(&sink).push(told);
        }));
        assert!(m.listen_once(false, Some(7)));
        let first = lock(&heard).clone();
        assert!(!first.is_empty(), "Listen and the opening port were heard");
        for (n, told) in first.iter().enumerate() {
            assert!(*told > n, "call {n}: the host was told before the listener");
        }
        m.shared().signals().remove(id);
        let before = lock(&heard).len();
        m.cancel_listen(Some(7));
        assert_eq!(
            lock(&heard).len(),
            before,
            "a removed listener hears nothing"
        );
    }

    #[test]
    fn listen_captures_the_next_message_and_closes_the_port() {
        let fake = fake_with_port0();
        let (m, tr) = manager("listen", &fake);
        // QML-TYPES: the `learned` signal (the OSC models') says the message and the owner.
        type Learned = Arc<Mutex<Vec<(String, Option<u64>)>>>;
        let learned: Learned = Arc::default();
        let id = m.shared().signals().on_learned({
            let learned = Arc::clone(&learned);
            Arc::new(move |address: &str, _args: &[Value], owner: Option<u64>| {
                lock(&learned).push((address.to_owned(), owner));
            })
        });
        assert!(m.listen_once(false, Some(7)));
        assert!(m.is_listening());
        assert!(m.listens_for(7));
        assert!(!m.listens_for(8));
        m.cancel_listen(Some(8));
        assert!(m.is_listening(), "another window's Cancel is ignored");
        send(
            m.bound_addr().expect("open"),
            "/learn",
            vec![Value::Float(0.5)],
        );
        assert!(wait_handled(&m, 1));
        assert_eq!(lock(&fake.learned).clone(), vec!["/learn".to_owned()]);
        assert_eq!(
            lock(&learned).clone(),
            vec![("/learn".to_owned(), Some(7))],
            "the signal hears the message with the owner that started the Listen"
        );
        m.shared().signals().remove(id);
        assert!(!m.is_listening());
        assert!(!m.is_open(), "a single Listen ends and the port closes");
        let setup = details(&tr, "Setup and files");
        assert!(setup.contains(&"Listen started (one message)".to_owned()));
        assert!(setup.contains(&"Listen captured /learn ,f 0.5".to_owned()));
        assert!(setup
            .iter()
            .any(|d| d.starts_with("Listen Cancel from another window ignored")));
    }

    #[test]
    fn bulk_listen_keeps_capturing_until_cancelled() {
        let fake = fake_with_port0();
        let (m, tr) = manager("bulk", &fake);
        assert!(m.listen_bulk(None));
        let addr = m.bound_addr().expect("open");
        send(addr, "/one", vec![]);
        assert!(wait_handled(&m, 1));
        send(addr, "/two", vec![]);
        assert!(wait_handled(&m, 2));
        assert_eq!(lock(&fake.learned).len(), 2);
        assert!(m.is_listening());
        m.cancel_listen(None);
        assert!(!m.is_open());
        let setup = details(&tr, "Setup and files");
        assert!(setup.contains(&"Listen started (Bulk capture)".to_owned()));
        assert!(setup.contains(&"Listen captured /one (no values) (Bulk capture)".to_owned()));
        assert!(setup.contains(&"Listen cancelled".to_owned()));
    }

    #[test]
    fn every_packet_reaches_incoming_once_with_address_data_and_peer() {
        // `OscRuntime().incoming` (osc.py:1180): all packets, matched or not, Listen or not.
        let fake = fake_with_port0();
        let (m, _tr) = manager("incoming", &fake);
        assert!(m.listen_bulk(None));
        let addr = m.bound_addr().expect("open");
        send(addr, "/one", vec![Value::Float(0.5)]);
        assert!(wait_handled(&m, 1));
        send(addr, "/two", vec![]);
        assert!(wait_handled(&m, 2));
        let got = lock(&fake.incoming).clone();
        assert_eq!(got.len(), 2, "once per packet");
        assert_eq!(
            (got[0].0.as_str(), got[0].1.clone()),
            ("/one", vec![Value::Float(0.5)])
        );
        assert_eq!(got[1].0, "/two");
        assert!(got[1].1.is_empty());
        assert!(got[0].2.ip().is_loopback(), "the sender's address");
        m.cancel_listen(None);
    }

    #[test]
    fn listen_with_osc_off_shows_where_to_turn_it_on() {
        let fake = fake_with_port0();
        lock(&fake.settings).enabled = false;
        let (m, _tr) = manager("listenoff", &fake);
        assert!(!m.listen_once(false, None));
        let errors = lock(&fake.errors).clone();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].0, "The program couldn't start the OSC listener.");
        assert!(errors[0]
            .1
            .starts_with("Turn OSC on and check its host and port"));
    }

    #[test]
    fn a_port_already_bound_is_reported_with_its_reason() {
        let taken = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let port = taken.local_addr().expect("addr").port();
        let fake = fake_with_port0();
        lock(&fake.settings).port = port;
        let (m, tr) = manager("inuse", &fake);
        m.open_always();
        assert!(!m.is_open());
        let info = m.listen_info();
        assert_eq!(info.state, ListenState::Failed);
        assert_eq!(info.reason, format!("port {port} is in use"));
        let errors = lock(&fake.errors).clone();
        assert_eq!(
            errors[0].0,
            format!("The program couldn't use 127.0.0.1:{port} for OSC.")
        );
        assert!(errors[0].1.contains(&format!("Port {port} is in use")));
        assert!(details(&tr, "Receive")
            .iter()
            .any(|d| d.starts_with(&format!(
                "The program couldn't use 127.0.0.1:{port} for OSC."
            )) && d.ends_with("(always listening)")));
    }

    #[test]
    fn sync_bind_rebinds_when_the_settings_change() {
        let taken = UdpSocket::bind("127.0.0.1:0").expect("socket");
        let port = taken.local_addr().expect("addr").port();
        let fake = fake_with_port0();
        let (m, _tr) = manager("sync", &fake);
        m.open_always();
        assert!(m.is_open());
        lock(&fake.settings).port = port;
        m.sync_bind();
        assert!(!m.is_open(), "the new port is taken");
        assert_eq!(m.listen_info().state, ListenState::Failed);
        lock(&fake.settings).port = 0;
        m.sync_bind();
        assert!(m.is_open());
    }

    #[test]
    fn pad_args_adds_a_value_to_an_empty_message() {
        let fake = fake_with_port0();
        lock(&fake.settings).pad_args = true;
        *lock(&fake.uses_osc) = true;
        lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
        let (m, tr) = manager("pad", &fake);
        m.start();
        send(m.bound_addr().expect("open"), "/a", vec![]);
        assert!(wait_handled(&m, 1));
        assert_eq!(lock(&fake.applied)[0].1, vec![Value::Double(1.0)]);
        assert!(
            details(&tr, "Inputs").contains(&"/a: no values; Pad arguments adds 1.0".to_owned())
        );
        m.stop();
    }
}
