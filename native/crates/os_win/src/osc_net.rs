// SPDX-License-Identifier: GPL-3.0-only

//! The OSC sockets (Python `gremlin/osc.py` `OscListener` and `gremlin/osc_output.py`).
//!
//! [`OscListener`] binds a UDP port and reads on one thread started through
//! `gremlin_core::threads`. Every read has a short timeout, so a stop request ends the
//! thread within [`RECEIVE_POLL`]. Decoded messages wait in a bounded queue; datagrams that
//! are not OSC are counted and reported to the logs at most [`REPEAT_LIMIT`] times per
//! sender per Run (`osc.report_malformed`).
//!
//! [`UdpOscSender`] is core's `OscSender`: it sends to a target from the held settings, or
//! back to the last sender ("reply"). The listener and the sender share one [`OscShared`]
//! (the last sender and the value types last received per address).
//!
//! Trace taps (Python `trace.osc` calls in `osc.py` and `osc_output.py`): the listener
//! writes the keep-alive, malformed and blocked-sender lines, the sender the output lines;
//! both write through `gremlin_core::trace`, to the tracer given with `start_traced` /
//! [`UdpOscSender::with_tracer`] or else the program's own. The per-message "in" line is the
//! consumer's ([`trace_received`]): it runs where the message is dispatched, to keep the
//! order receive, match, event, output.

use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::library::winerror_text;
use gremlin_core::osc::{self, Value};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::trace::{self, OscArea, OscOpts, Tracer};

use crate::osc_traffic::{self, Direction, OscTraffic};

mod net_rules;
mod sender;
mod settings;

pub use net_rules::{
    allow_entry_warning, bind_error_detail, bind_error_reason, clean_senders, format_bind_detail,
    port_holder, sender_entry, AllowList, Network,
};
pub use sender::UdpOscSender;
pub use settings::{
    OscRoutes, OscServerSettings, OscTarget, DEFAULT_FEEDBACK_RATE, DEFAULT_PORT,
    DEFAULT_SYNC_ADDRESS, DEFAULT_TARGET_PORT,
};

/// How often the listener thread checks for a stop request while idle (`RECEIVE_POLL_S`).
pub const RECEIVE_POLL: Duration = Duration::from_millis(50);
/// Log lines per key per Run before the "not logged" note (`trace.REPEAT_LIMIT`).
pub const REPEAT_LIMIT: u32 = 10;
/// The note on the last line of a capped key (`trace.LOG_REPEAT_NOTE`).
pub const REPEAT_NOTE: &str = "(further lines like this not logged until the next Run)";
/// Most messages the queue holds; a flood past this drops the newest and counts them.
pub const QUEUE_LIMIT: usize = 4096;
/// Most keys a [`LimitedLog`] counts at once.
const MAX_KEYS: usize = 1000;
const DATAGRAM_MAX: usize = 65_535;

/// The listener's address when a blank host is saved (`osc.bind_address`).
pub fn bind_address(host: &str) -> String {
    let host = host.trim();
    if host.is_empty() { "0.0.0.0" } else { host }.to_owned()
}

/// True for a host that only this PC can reach: `localhost` or a loopback address.
pub fn is_loopback_host(host: &str) -> bool {
    let host = host.trim();
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Logs a line at most [`REPEAT_LIMIT`] times per key, then one note line (`trace.log_limited`).
#[derive(Debug, Default)]
pub struct LimitedLog {
    counts: Mutex<HashMap<String, u32>>,
}

impl LimitedLog {
    /// True when the line (or the note line) was logged.
    pub fn log(&self, target: &str, key: &str, level: log::Level, text: &str) -> bool {
        let count = {
            let mut counts = lock(&self.counts);
            if counts.len() >= MAX_KEYS && !counts.contains_key(key) {
                counts.clear();
            }
            let entry = counts.entry(format!("{target}\u{0}{key}")).or_insert(0);
            if *entry > REPEAT_LIMIT {
                return false;
            }
            *entry += 1;
            *entry
        };
        if count > REPEAT_LIMIT {
            log::log!(target: target, level, "{text}  {REPEAT_NOTE}");
        } else {
            log::log!(target: target, level, "{text}");
        }
        true
    }

    /// Forgets the counts (a new Run).
    pub fn reset(&self) {
        lock(&self.counts).clear();
    }
}

/// A value's type as `osc_output` keeps it for "Auto".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Int,
    Float,
    Bool,
    Text,
}

fn kind_of(value: &Value) -> Kind {
    match value {
        Value::True | Value::False => Kind::Bool,
        Value::Int(_) | Value::Int64(_) | Value::Rgba(_) => Kind::Int,
        Value::Str(_) => Kind::Text,
        _ => Kind::Float,
    }
}

/// What the listener learns and the sender uses: who sent last, and the value types last
/// received at each address (casefolded). Clones share it.
#[derive(Clone, Debug, Default)]
pub struct OscShared {
    last_sender: Arc<Mutex<Option<SocketAddr>>>,
    received: Arc<Mutex<HashMap<String, Vec<Kind>>>>,
    /// The Monitor's traffic log (`osc_traffic`): in, blocked and out.
    traffic: OscTraffic,
    /// The runtime's signals the Home OSC card follows (`incoming`, `listenChanged`).
    signals: OscSignals,
}

impl OscShared {
    pub fn new() -> Self {
        Self::default()
    }

    /// The last message came from `peer`: where "reply" sends.
    pub fn note_sender(&self, peer: SocketAddr) {
        *lock(&self.last_sender) = Some(peer);
    }

    pub fn last_sender(&self) -> Option<SocketAddr> {
        *lock(&self.last_sender)
    }

    /// The Monitor's traffic log, shared by the listener, the manager and the sender.
    pub fn traffic(&self) -> &OscTraffic {
        &self.traffic
    }

    /// The runtime's signals (J2-W2A: the OSC card's `incoming` and `listenChanged`).
    pub fn signals(&self) -> &OscSignals {
        &self.signals
    }

    fn note_received(&self, address: &str, args: &[Value]) {
        let mut received = lock(&self.received);
        if received.len() >= MAX_KEYS && !received.contains_key(address) {
            received.clear();
        }
        received.insert(address.to_owned(), args.iter().map(kind_of).collect());
    }

    /// The type last received at `address` for value `index` (the last value's type past
    /// the end); None when nothing came there.
    fn received_kind(&self, address: &str, index: usize) -> Option<Kind> {
        let received = lock(&self.received);
        let kinds = received.get(&gremlin_core::pytext::casefold(address.trim()))?;
        kinds.get(index).or_else(|| kinds.last()).copied()
    }

    /// Forgets the sender and the types (quit, tests).
    pub fn reset(&self) {
        *lock(&self.last_sender) = None;
        lock(&self.received).clear();
    }
}

/// Hears every message the listener receives, before the sender allow-list and the inputs
/// (`OscRuntime.incoming`, emitted from `_from_thread`): address (casefolded), values, sender.
pub type IncomingListener = Arc<dyn Fn(&str, &[Value], SocketAddr) + Send + Sync>;
/// Hears that the port's state changed (`OscRuntime.listenChanged`).
pub type ListenListener = Arc<dyn Fn() + Send + Sync>;
/// Hears a message a Listen captured (`OscRuntime.learned`): address, values and the owner
/// that started the Listen (`None`: nobody in particular).
pub type LearnedListener = Arc<dyn Fn(&str, &[Value], Option<u64>) + Send + Sync>;

#[derive(Default)]
struct SignalLists {
    next: u64,
    incoming: Vec<(u64, IncomingListener)>,
    listen: Vec<(u64, ListenListener)>,
    learned: Vec<(u64, LearnedListener)>,
}

/// The OSC runtime's two Qt signals as listener lists (Python `OscRuntime.incoming` and
/// `.listenChanged`). Listeners run on the emitting thread (the listener's thread for
/// `incoming`, the thread that changed the port for `listen_changed`), never under the
/// lock; one that panics is logged and the rest still hear. Clones share the lists.
#[derive(Clone, Default)]
pub struct OscSignals {
    lists: Arc<Mutex<SignalLists>>,
}

impl std::fmt::Debug for OscSignals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OscSignals")
    }
}

impl OscSignals {
    /// Adds an `incoming` listener; the id is for [`remove`](Self::remove).
    pub fn on_incoming(&self, listener: IncomingListener) -> u64 {
        let mut lists = lock(&self.lists);
        lists.next += 1;
        let id = lists.next;
        lists.incoming.push((id, listener));
        id
    }

    /// Adds a `listenChanged` listener.
    pub fn on_listen_changed(&self, listener: ListenListener) -> u64 {
        let mut lists = lock(&self.lists);
        lists.next += 1;
        let id = lists.next;
        lists.listen.push((id, listener));
        id
    }

    /// Adds a `learned` listener (a Listen captured a message).
    pub fn on_learned(&self, listener: LearnedListener) -> u64 {
        let mut lists = lock(&self.lists);
        lists.next += 1;
        let id = lists.next;
        lists.learned.push((id, listener));
        id
    }

    /// Removes a listener of any kind; an unknown id is ignored.
    pub fn remove(&self, id: u64) {
        let mut lists = lock(&self.lists);
        lists.learned.retain(|(i, _)| *i != id);
        lists.incoming.retain(|(i, _)| *i != id);
        lists.listen.retain(|(i, _)| *i != id);
    }

    pub(crate) fn emit_incoming(&self, address: &str, args: &[Value], peer: SocketAddr) {
        let listeners: Vec<IncomingListener> = lock(&self.lists)
            .incoming
            .iter()
            .map(|(_, l)| Arc::clone(l))
            .collect();
        for listener in listeners {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                listener(address, args, peer);
            }))
            .is_err()
            {
                log::error!("OSC incoming listener failed");
            }
        }
    }

    pub(crate) fn emit_learned(&self, address: &str, args: &[Value], owner: Option<u64>) {
        let listeners: Vec<LearnedListener> = lock(&self.lists)
            .learned
            .iter()
            .map(|(_, l)| Arc::clone(l))
            .collect();
        for listener in listeners {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                listener(address, args, owner);
            }))
            .is_err()
            {
                log::error!("OSC learned listener failed");
            }
        }
    }

    pub(crate) fn emit_listen_changed(&self) {
        let listeners: Vec<ListenListener> = lock(&self.lists)
            .listen
            .iter()
            .map(|(_, l)| Arc::clone(l))
            .collect();
        for listener in listeners {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| listener())).is_err() {
                log::error!("OSC listenChanged listener failed");
            }
        }
    }
}

/// A held tracer, for the derived `Debug` of the sender.
struct Taps(Option<Tracer>);

impl std::fmt::Debug for Taps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Tracer"
        } else {
            "global tracer"
        })
    }
}

fn tracer_of(held: &Option<Tracer>) -> &Tracer {
    held.as_ref().unwrap_or_else(|| trace::global())
}

/// host:port of a sender (`osc.peer_text`).
pub fn peer_text(peer: SocketAddr) -> String {
    format!("{}:{}", peer.ip(), peer.port())
}

use gremlin_core::py_repr::str_repr as py_repr;

/// Python's `format(value, "g")`: six significant digits, no trailing zeros.
fn g_format(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return if value.is_nan() {
            "nan".to_owned()
        } else if value.is_infinite() {
            if value < 0.0 { "-inf" } else { "inf" }.to_owned()
        } else {
            "0".to_owned()
        };
    }
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..6).contains(&exp) {
        let places = usize::try_from(5 - exp).unwrap_or(0);
        let fixed = format!("{value:.places$}");
        if fixed.contains('.') {
            fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            fixed
        }
    } else {
        let mantissa = if mantissa.contains('.') {
            mantissa.trim_end_matches('0').trim_end_matches('.')
        } else {
            mantissa
        };
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exp.abs())
    }
}

/// Python's `str(float)` for a number that was a float.
fn py_float(number: f64) -> String {
    if !number.is_finite() {
        non_finite(number)
    } else if number.is_finite() && number.fract() == 0.0 && number.abs() < 1e16 {
        format!("{number:.1}")
    } else {
        format!("{number}")
    }
}

/// `str(float('nan'))`, `str(float('inf'))`, `str(-float('inf'))`.
fn non_finite(number: f64) -> String {
    if number.is_nan() {
        "nan"
    } else if number < 0.0 {
        "-inf"
    } else {
        "inf"
    }
    .to_owned()
}

fn tag_of(value: &Value) -> char {
    match value {
        Value::True => 'T',
        Value::False => 'F',
        Value::Nil => 'N',
        Value::Int(_) | Value::Int64(_) | Value::Rgba(_) => 'i',
        Value::Float(_) | Value::Double(_) => 'f',
        Value::Str(_) => 's',
        Value::Blob(_) => 'b',
        _ => '?',
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Int64(n) => n.to_string(),
        Value::Rgba(n) => n.to_string(),
        Value::Float(n) => g_format(f64::from(*n)),
        Value::Double(n) => g_format(*n),
        Value::Blob(bytes) => format!("<{} bytes>", bytes.len()),
        Value::Str(text) if text.chars().count() <= 40 => py_repr(text),
        Value::Str(text) => py_repr(&format!(
            "{}\u{2026}",
            text.chars().take(40).collect::<String>()
        )),
        other => format!("{other:?}"),
    }
}

/// A message's values as sent: type tags, then the values, e.g. ",fi 0.5 3"; "(no values)"
/// for none (`osc.args_text`).
pub fn args_text(args: &[Value]) -> String {
    if args.is_empty() {
        return "(no values)".to_owned();
    }
    let tags: String = args.iter().map(tag_of).collect();
    let mut parts = vec![format!(",{tags}")];
    parts.extend(
        args.iter()
            .filter(|v| !matches!(tag_of(v), 'T' | 'F' | 'N'))
            .map(value_text),
    );
    parts.join(" ")
}

/// The Receive line for one message, written where it is dispatched (`osc._on_main`).
pub fn trace_received(tracer: &Tracer, received: &Received) {
    if tracer.osc_on(OscArea::Receive) {
        tracer.osc(
            OscArea::Receive,
            &format!(
                "in {} {} {}",
                peer_text(received.peer),
                received.address,
                args_text(&received.args)
            ),
            OscOpts {
                rate: true,
                key: Some(&received.address),
                ..OscOpts::default()
            },
        );
    }
}

/// The Setup line when the settings were read (`osc_output._settings`), written by whoever
/// reads the module file at a Run's start.
pub fn trace_settings_read(tracer: &Tracer, routes: &OscRoutes) {
    if tracer.osc_on(OscArea::Setup) {
        tracer.osc(
            OscArea::Setup,
            &format!(
                "settings read from OSC/module.json ({} targets)",
                routes.targets.len()
            ),
            OscOpts::default(),
        );
    }
}

/// One message the listener received.
#[derive(Clone, Debug, PartialEq)]
pub struct Received {
    /// Casefolded, as `OscListener._on_message` hands it on.
    pub address: String,
    pub args: Vec<Value>,
    pub peer: SocketAddr,
    /// When it is due, in seconds since 1970 (a bundle's time tag; otherwise its arrival).
    pub time: f64,
}

#[derive(Debug, Default)]
struct Queue {
    items: Mutex<VecDeque<Received>>,
    ready: Condvar,
}

impl Queue {
    /// False when the queue is full and the message was dropped.
    fn push(&self, item: Received) -> bool {
        let mut items = lock(&self.items);
        if items.len() >= QUEUE_LIMIT {
            return false;
        }
        items.push_back(item);
        self.ready.notify_one();
        true
    }
}

/// The UDP listener.
#[derive(Debug)]
pub struct OscListener {
    local: SocketAddr,
    stop: Arc<Event>,
    handle: ThreadHandle,
    queue: Arc<Queue>,
    log: Arc<LimitedLog>,
    malformed: Arc<AtomicU64>,
    dropped: Arc<AtomicU64>,
    blocked: Arc<AtomicU64>,
    allow: Arc<Mutex<AllowList>>,
    shared: OscShared,
}

impl OscListener {
    /// Like [`start`](Self::start) with allowed senders, tracing through `tracer`.
    pub fn start_traced(
        host: &str,
        port: u16,
        shared: OscShared,
        allow_senders: &[String],
        tracer: Tracer,
    ) -> io::Result<Self> {
        let allow = AllowList::parse(allow_senders);
        Self::start_inner(host, port, shared, allow, Some(tracer))
    }

    /// Binds `host:port` (port 0: the OS picks) and starts the receive thread.
    pub fn start(host: &str, port: u16, shared: OscShared) -> io::Result<Self> {
        Self::start_inner(host, port, shared, AllowList::default(), None)
    }

    /// Starts from the module file's server settings (host, port, allowed senders).
    pub fn start_with(settings: &OscServerSettings, shared: OscShared) -> io::Result<Self> {
        let allow = AllowList::parse(&settings.allow_senders);
        Self::start_inner(&settings.host, settings.port, shared, allow, None)
    }

    fn start_inner(
        host: &str,
        port: u16,
        shared: OscShared,
        allow: AllowList,
        tracer: Option<Tracer>,
    ) -> io::Result<Self> {
        let address = bind_address(host);
        if !is_loopback_host(&address) && gremlin_core::real_mode::refused() {
            // A socket open to the network: real mode only (SAFETY-REAL-MODE). Tests bind
            // 127.0.0.1 with an OS-picked port.
            return Err(io::Error::other(gremlin_core::real_mode::REFUSED_TEXT));
        }
        let socket = UdpSocket::bind((address.as_str(), port))?;
        socket.set_read_timeout(Some(RECEIVE_POLL))?;
        let local = socket.local_addr()?;
        let stop = Arc::new(Event::new());
        let queue = Arc::new(Queue::default());
        let limited = Arc::new(LimitedLog::default());
        let malformed = Arc::new(AtomicU64::new(0));
        let dropped = Arc::new(AtomicU64::new(0));
        let blocked = Arc::new(AtomicU64::new(0));
        let allow = Arc::new(Mutex::new(allow));
        let ctx = ReceiveContext {
            blocked: Arc::clone(&blocked),
            allow: Arc::clone(&allow),
            stop: Arc::clone(&stop),
            queue: Arc::clone(&queue),
            log: Arc::clone(&limited),
            malformed: Arc::clone(&malformed),
            dropped: Arc::clone(&dropped),
            shared: shared.clone(),
            tracer,
        };
        let handle = threads::start(
            "OSC listener",
            move || receive_loop(&socket, &ctx),
            Some(threads::stop_on(&stop)),
        )
        .map_err(|e| io::Error::other(e.to_string()))?;
        log::info!(target: "system", "OSC listening on {host}:{port}");
        Ok(Self {
            local,
            stop,
            handle,
            queue,
            log: limited,
            malformed,
            dropped,
            blocked,
            allow,
            shared,
        })
    }

    /// New allowed senders (read for every packet, so it applies at once).
    pub fn set_allow_senders(&self, entries: &[String]) {
        *lock(&self.allow) = AllowList::parse(entries);
    }

    /// Messages refused because the sender is not on the allowed list.
    pub fn blocked_count(&self) -> u64 {
        self.blocked.load(Ordering::Relaxed)
    }

    /// The address actually open (the port the OS picked for port 0).
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    pub fn shared(&self) -> &OscShared {
        &self.shared
    }

    /// The oldest waiting message, if any.
    pub fn try_recv(&self) -> Option<Received> {
        lock(&self.queue.items).pop_front()
    }

    /// The oldest message, waiting up to `timeout` for one.
    pub fn recv_timeout(&self, timeout: Duration) -> Option<Received> {
        let guard = lock(&self.queue.items);
        let (mut guard, _) = self
            .queue
            .ready
            .wait_timeout_while(guard, timeout, |items| items.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        guard.pop_front()
    }

    /// Datagrams that were not OSC, since the start.
    pub fn malformed_count(&self) -> u64 {
        self.malformed.load(Ordering::Relaxed)
    }

    /// Messages dropped because the queue was full.
    pub fn dropped_count(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// A new Run: the malformed-packet log counts start again.
    pub fn new_run(&self) {
        self.log.reset();
    }

    /// Asks the thread to end; returns at once.
    pub fn request_stop(&self) {
        self.stop.set();
    }

    /// Stops and waits up to `timeout` for the thread (and so the port) to be gone.
    pub fn stop(&self, timeout: Duration) -> bool {
        self.request_stop();
        let ended = self.handle.wait(timeout);
        if ended {
            log::info!(target: "system", "OSC listener stopped");
        }
        ended
    }

    pub fn is_alive(&self) -> bool {
        self.handle.is_alive()
    }
}

impl Drop for OscListener {
    fn drop(&mut self) {
        self.stop.set();
    }
}

struct ReceiveContext {
    stop: Arc<Event>,
    queue: Arc<Queue>,
    log: Arc<LimitedLog>,
    malformed: Arc<AtomicU64>,
    dropped: Arc<AtomicU64>,
    blocked: Arc<AtomicU64>,
    allow: Arc<Mutex<AllowList>>,
    shared: OscShared,
    tracer: Option<Tracer>,
}

fn receive_loop(socket: &UdpSocket, ctx: &ReceiveContext) {
    let mut buffer = vec![0_u8; DATAGRAM_MAX];
    while !ctx.stop.is_set() {
        match socket.recv_from(&mut buffer) {
            Ok((len, peer)) => handle_datagram(&buffer[..len], peer, ctx),
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock
                        | ErrorKind::TimedOut
                        | ErrorKind::Interrupted
                        | ErrorKind::ConnectionReset
                ) => {}
            Err(e) => {
                if !ctx.stop.is_set() {
                    // Python's `log.exception`: the message, then the exception line of the traceback.
                    log::error!(
                        target: "system",
                        "OSC listener failed; it has stopped
                    OSError: {}",
                        winerror_text(&e)
                    );
                }
                break;
            }
        }
    }
}

fn now_seconds() -> f64 {
    SystemClock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn handle_datagram(data: &[u8], peer: SocketAddr, ctx: &ReceiveContext) {
    match osc::decode_packet(data, now_seconds()) {
        Ok(messages) => {
            if !lock(&ctx.allow).allows(peer.ip()) {
                for timed in &messages {
                    let address = gremlin_core::pytext::casefold(&timed.message.address);
                    if address == "/noop" {
                        trace_noop(tracer_of(&ctx.tracer), peer);
                    } else {
                        trace_blocked_sender(tracer_of(&ctx.tracer), peer.ip());
                        // Python's `incoming` comes before the allow-list (`_from_thread`).
                        ctx.shared
                            .signals()
                            .emit_incoming(&address, &timed.message.args, peer);
                        // The Monitor still shows it, as blocked (S160).
                        ctx.shared.traffic().note(
                            Direction::In,
                            &address,
                            &timed.message.args,
                            &peer_text(peer),
                            &[osc_traffic::BLOCKED.to_owned()],
                        );
                    }
                    // Counted last: a reader that sees the count sees the note too.
                    ctx.blocked.fetch_add(1, Ordering::Relaxed);
                }
                return;
            }
            for timed in messages {
                let address = gremlin_core::pytext::casefold(&timed.message.address);
                ctx.shared.note_sender(peer);
                if address == "/noop" {
                    trace_noop(tracer_of(&ctx.tracer), peer);
                    continue; // keep-alive
                }
                ctx.shared.note_received(&address, &timed.message.args);
                ctx.shared
                    .signals()
                    .emit_incoming(&address, &timed.message.args, peer);
                let item = Received {
                    address,
                    args: timed.message.args,
                    peer,
                    time: timed.time,
                };
                if !ctx.queue.push(item) {
                    ctx.dropped.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        Err(error) => {
            ctx.malformed.fetch_add(1, Ordering::Relaxed);
            let reason = error.to_string();
            report_malformed(&ctx.log, peer, &reason);
            trace_malformed(tracer_of(&ctx.tracer), peer.ip(), &reason);
        }
    }
}

fn trace_noop(tracer: &Tracer, peer: SocketAddr) {
    if tracer.osc_on(OscArea::Receive) {
        tracer.osc(
            OscArea::Receive,
            &format!("/noop from {} (keep-alive, ignored)", peer_text(peer)),
            OscOpts {
                rate: true,
                key: Some("/noop"),
                ..OscOpts::default()
            },
        );
    }
}

fn trace_blocked_sender(tracer: &Tracer, ip: IpAddr) {
    if tracer.osc_on(OscArea::Receive) {
        tracer.osc(
            OscArea::Receive,
            &format!("sender {ip} not on Allowed senders"),
            OscOpts {
                blocked: true,
                key: Some(&format!("sender {ip}")),
                ..OscOpts::default()
            },
        );
    }
}

fn trace_malformed(tracer: &Tracer, ip: IpAddr, reason: &str) {
    if tracer.osc_on(OscArea::Receive) {
        let reason = if reason.is_empty() {
            "cannot be read"
        } else {
            reason
        };
        tracer.osc(
            OscArea::Receive,
            &format!("malformed packet from {ip} ({reason})"),
            OscOpts {
                blocked: true,
                warning: true,
                key: Some(&format!("osc-malformed {ip}")),
                ..OscOpts::default()
            },
        );
    }
}

/// A packet that is not OSC: at most [`REPEAT_LIMIT`] times per sender per Run into the user
/// log and the program log (`osc.report_malformed`). True when a line was written.
pub fn report_malformed(limiter: &LimitedLog, peer: SocketAddr, reason: &str) -> bool {
    let host = peer.ip();
    let reason = if reason.is_empty() {
        "cannot be read"
    } else {
        reason
    };
    let text = format!("OSC: a message from {host} couldn't be read and was ignored.");
    let key = format!("osc-malformed {host}");
    let user = limiter.log("user", &key, log::Level::Warn, &text);
    // The technical reason is for the program log only (D-GG6-WORDS).
    let detail = format!("{text} ({reason})");
    let system = limiter.log("system", &key, log::Level::Warn, &detail);
    user || system
}

#[cfg(test)]
mod tests;
