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

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::library::{getaddrinfo_text, winerror_strerror, winerror_text};
use gremlin_core::osc::{self, Message, Value};
use gremlin_core::output::{OscArg, OscRequest, OscSender, OscType, OscValue};
use gremlin_core::stores::ModuleFile;
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_core::trace::{self, OscArea, OscOpts, Tracer};

use crate::osc_traffic::{self, Direction, OscTraffic};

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

// -- allowed senders (S160) ----------------------------------------------------------

/// One allow-list entry: an address or a CIDR range (`ipaddress.ip_network(strict=False)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    addr: IpAddr,
    prefix: u8,
}

fn mask_v4(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0)
}

/// The prefix length of a dotted mask: a netmask (`255.255.255.0`), else a hostmask
/// (`0.0.0.255`), as Python's `ip_network` reads them; None for anything else.
fn dotted_prefix(text: &str) -> Option<u8> {
    let bits = u32::from(text.parse::<Ipv4Addr>().ok()?);
    if bits.leading_ones() + bits.trailing_zeros() == 32 {
        return u8::try_from(bits.leading_ones()).ok();
    }
    let host = !bits;
    if host.leading_ones() + host.trailing_zeros() == 32 {
        return u8::try_from(host.leading_ones()).ok();
    }
    None
}

fn mask_v6(prefix: u8) -> u128 {
    u128::MAX.checked_shl(128 - u32::from(prefix)).unwrap_or(0)
}

impl Network {
    /// "192.168.1.5" or "192.168.1.0/24"; host bits of a range are dropped. None when it is
    /// neither an address nor a range.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (host, prefix) = match text.split_once('/') {
            Some((host, prefix)) => (host, Some(prefix)),
            None => (text, None),
        };
        let addr: IpAddr = host.parse().ok()?;
        let width = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => width,
            // "10.0.0.0/255.255.255.0" and "10.0.0.0/0.0.0.255" (IPv4 only).
            Some(p) if addr.is_ipv4() && p.contains('.') => dotted_prefix(p)?,
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
                p.parse::<u8>().ok().filter(|p| *p <= width)?
            }
            Some(_) => return None,
        };
        let addr = match addr {
            IpAddr::V4(a) => IpAddr::V4(Ipv4Addr::from(u32::from(a) & mask_v4(prefix))),
            IpAddr::V6(a) => IpAddr::V6(Ipv6Addr::from(u128::from(a) & mask_v6(prefix))),
        };
        Some(Self { addr, prefix })
    }

    /// Same address family and inside the range.
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.addr, ip) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                u32::from(ip) & mask_v4(self.prefix) == u32::from(net)
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                u128::from(ip) & mask_v6(self.prefix) == u128::from(net)
            }
            _ => false,
        }
    }
}

/// The normal form of one entry, or None (`osc_device_file.sender_entry`). A typed "/32" is
/// kept as "/32".
pub fn sender_entry(text: &str) -> Option<String> {
    let net = Network::parse(text)?;
    Some(if text.contains('/') {
        format!("{}/{}", net.addr, net.prefix)
    } else {
        net.addr.to_string()
    })
}

/// The allow-list cleaned: normal form, bad entries and repeats dropped, order kept
/// (`osc_device_file.clean_senders`).
pub fn clean_senders(entries: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in entries {
        if let Some(text) = sender_entry(entry) {
            if !out.contains(&text) {
                out.push(text);
            }
        }
    }
    out
}

/// The warning for an entry that is no address or range (Python `%r` shows the text).
pub fn allow_entry_warning(entry: &str) -> String {
    format!(
        "OSC: allow-list entry {} is not an IP or range",
        py_repr(entry)
    )
}

/// Who may send (`osc.sender_allowed`): an empty list lets everyone in; otherwise the
/// address, or its IPv4 form when it is an IPv4-mapped IPv6 address, must be inside an entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AllowList {
    configured: bool,
    nets: Vec<Network>,
}

impl AllowList {
    /// A bad entry is warned about (once per start) and ignored; a list that holds only bad
    /// entries still refuses everybody, as Python does.
    pub fn parse(entries: &[String]) -> Self {
        let mut nets = Vec::new();
        for entry in entries {
            match Network::parse(entry) {
                Some(net) => nets.push(net),
                None => log::warn!(target: "system", "{}", allow_entry_warning(entry)),
            }
        }
        Self {
            configured: !entries.is_empty(),
            nets,
        }
    }

    pub fn allows(&self, ip: IpAddr) -> bool {
        if !self.configured {
            return true;
        }
        let mapped = match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4),
            IpAddr::V4(_) => None,
        };
        self.nets
            .iter()
            .any(|net| net.contains(ip) || mapped.is_some_and(|m| net.contains(m)))
    }

    /// For a host as text: a "%scope" suffix is cut; text that is no address is refused when a
    /// list is set.
    pub fn allows_host(&self, host: &str) -> bool {
        if !self.configured {
            return true;
        }
        host.split('%')
            .next()
            .and_then(|h| h.trim().parse::<IpAddr>().ok())
            .is_some_and(|ip| self.allows(ip))
    }
}

// -- bind errors (OX2) ---------------------------------------------------------------

const ADDR_IN_USE: i32 = 10048;
const ADDR_NOT_AVAIL: i32 = 10049;
const ACCESS: i32 = 10013;

/// The text under "The program couldn't use host:port for OSC." (`osc.bind_error_detail`): the OS text
/// and, for a port in use, the program holding it. Looks the holder up on Windows.
pub fn bind_error_detail(port: u16, error: &io::Error) -> String {
    let holder = if is_in_use(error) {
        port_holder(port)
    } else {
        None
    };
    format_bind_detail(
        &winerror_text(error),
        is_in_use(error),
        port,
        holder.as_ref(),
    )
}

fn is_in_use(error: &io::Error) -> bool {
    error.kind() == ErrorKind::AddrInUse || error.raw_os_error() == Some(ADDR_IN_USE)
}

/// The pure formatter behind [`bind_error_detail`]: `holder` is (program name, PID).
pub fn format_bind_detail(
    os_text: &str,
    in_use: bool,
    port: u16,
    holder: Option<&(String, u32)>,
) -> String {
    let mut detail = os_text.trim_end().to_owned();
    if !detail.is_empty() && !detail.ends_with('.') {
        detail.push('.');
    }
    if in_use {
        match holder {
            None => detail.push_str(&format!(" Port {port} is in use by another program.")),
            Some((name, pid)) => {
                detail.push_str(&format!(" Port {port} is in use by {name} (PID {pid})."));
            }
        }
    }
    detail
}

/// Why the port did not open, in a few words (`osc.bind_error_reason`, the Home OSC card).
pub fn bind_error_reason(host: &str, port: u16, error: &io::Error) -> String {
    let code = error.raw_os_error();
    if is_in_use(error) {
        format!("port {port} is in use")
    } else if code == Some(ADDR_NOT_AVAIL) || error.kind() == ErrorKind::AddrNotAvailable {
        format!("{host} is not an address of this PC")
    } else if code == Some(ACCESS) {
        format!("Windows refused port {port}")
    } else {
        winerror_strerror(error)
            .trim()
            .trim_end_matches('.')
            .to_owned()
    }
}

/// (program name, PID) of a program with a UDP socket on `port`, from the OS's UDP owner
/// table; None when nobody is found or the lookup fails (`osc.port_holder`).
pub fn port_holder(port: u16) -> Option<(String, u32)> {
    let pid = udp_owner_pids(port).into_iter().next()?;
    Some((
        process_name(pid).unwrap_or_else(|| "a program".to_owned()),
        pid,
    ))
}

/// Words per row of the owner table: IPv4 address, port, PID; IPv6 address (4), scope, port, PID.
fn table_pids(words: &[u32], row_words: usize, port: u16) -> Vec<u32> {
    let Some((&count, rows)) = words.split_first() else {
        return Vec::new();
    };
    rows.chunks_exact(row_words)
        .take(count as usize)
        .filter(|row| u16::from_be((row[row_words - 2] & 0xFFFF) as u16) == port)
        .map(|row| row[row_words - 1])
        .collect()
}

fn udp_owner_pids(port: u16) -> Vec<u32> {
    use windows::Win32::NetworkManagement::IpHelper::{GetExtendedUdpTable, UDP_TABLE_OWNER_PID};
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    let mut found = Vec::new();
    for (family, row_words) in [(u32::from(AF_INET.0), 3_usize), (u32::from(AF_INET6.0), 7)] {
        let mut size = 0_u32;
        // SAFETY: a null table with a size pointer only asks for the size needed.
        unsafe {
            GetExtendedUdpTable(None, &raw mut size, false, family, UDP_TABLE_OWNER_PID, 0);
        }
        if size == 0 {
            continue;
        }
        // The table can grow between the two calls: leave room and let the call refuse.
        let mut buffer = vec![0_u32; (size as usize).div_ceil(4) + 64];
        let mut bytes = u32::try_from(buffer.len() * 4).unwrap_or(size);
        // SAFETY: `buffer` is writable for `bytes` bytes and outlives the call.
        let status = unsafe {
            GetExtendedUdpTable(
                Some(buffer.as_mut_ptr().cast()),
                &raw mut bytes,
                false,
                family,
                UDP_TABLE_OWNER_PID,
                0,
            )
        };
        if status != 0 {
            continue;
        }
        found.extend(table_pids(&buffer, row_words, port));
    }
    found
}

fn process_name(pid: u32) -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    // SAFETY: OpenProcess takes plain values; a failure comes back as Err.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = vec![0_u16; 1024];
    let mut size = 1024_u32;
    // SAFETY: `buffer` holds `size` UTF-16 units and outlives the call; the handle is open.
    let queried = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buffer.as_mut_ptr()),
            &raw mut size,
        )
    };
    // SAFETY: `handle` came from OpenProcess above and is closed once.
    unsafe {
        let _ = CloseHandle(handle);
    }
    queried.ok()?;
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    let name = path.rsplit(['\\', '/']).next().unwrap_or("").to_owned();
    (!name.is_empty()).then_some(name)
}

// -- settings from OSC's module file -------------------------------------------------

/// The server part of OSC's module file, every key filled and cleaned as
/// `osc_device_file.clean_server` does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscServerSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub autorelease_no_arg: bool,
    pub autorelease_delay_ms: u32,
    pub pad_args: bool,
    pub output_enabled: bool,
    pub reply_to_sender: bool,
    pub allow_senders: Vec<String>,
    /// Feedback's switches (D-09-OSC-FEEDBACK, S102-S106).
    pub feedback_enabled: bool,
    pub resend_run: bool,
    pub resend_mode: bool,
    pub resend_profile: bool,
    pub sync_enabled: bool,
    /// Always starts with "/" (a bad one is the default).
    pub sync_address: String,
    /// Most messages a second per address; at least 1.
    pub feedback_rate: u32,
}

/// Feedback's sync address by default (`SERVER_DEFAULTS["sync_address"]`).
pub const DEFAULT_SYNC_ADDRESS: &str = "/gremlin/sync";
/// Feedback's rate by default (`SERVER_DEFAULTS["feedback_rate"]`).
pub const DEFAULT_FEEDBACK_RATE: u32 = 50;

/// Default listening port (`osc_device_file.SERVER_DEFAULTS`).
pub const DEFAULT_PORT: u16 = 8001;
/// The "Default" target (`osc_device_file.default_target`).
pub const DEFAULT_TARGET_PORT: u16 = 8000;
const DEFAULT_TARGET_ID: &str = "296f02b125fa584ea2f77f94cd8de38d";

impl Default for OscServerSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            host: String::new(),
            port: DEFAULT_PORT,
            autorelease_no_arg: true,
            autorelease_delay_ms: 250,
            pad_args: false,
            output_enabled: true,
            reply_to_sender: true,
            allow_senders: Vec::new(),
            feedback_enabled: true,
            resend_run: true,
            resend_mode: true,
            resend_profile: true,
            sync_enabled: true,
            sync_address: DEFAULT_SYNC_ADDRESS.to_owned(),
            feedback_rate: DEFAULT_FEEDBACK_RATE,
        }
    }
}

type Json = serde_json::Value;

/// Python's `str(value or "")`, trimmed: null, false, 0 and "" are empty.
fn py_text(value: Option<&Json>) -> String {
    match value {
        Some(Json::String(s)) => s.trim().to_owned(),
        Some(Json::Number(n)) if n.as_f64() != Some(0.0) => n.to_string(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(other @ (Json::Array(_) | Json::Object(_))) => other.to_string(),
        _ => String::new(),
    }
}

/// `_flag`: bool, "true/1/yes/on", "false/0/no/off/", numbers; anything else the default.
fn flag(value: Option<&Json>, default: bool) -> bool {
    match value {
        Some(Json::Bool(b)) => *b,
        Some(Json::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" | "" => false,
            _ => default,
        },
        Some(Json::Number(n)) => n.as_f64() != Some(0.0),
        _ => default,
    }
}

/// `_port`: whole number text 1..=65535 (commas dropped); else the default.
fn port(value: Option<&Json>, default: u16) -> u16 {
    gremlin_core::pyfloat::python_int(&py_text(value).replace(',', ""))
        .and_then(|n| u16::try_from(n).ok())
        .filter(|n| *n >= 1)
        .unwrap_or(default)
}

/// `_rate`: a whole number of at least 1 (a decimal is cut, commas dropped); else the default.
fn rate(value: Option<&Json>, default: u32) -> u32 {
    let text = py_text(value).replace(',', "");
    match gremlin_core::pyfloat::python_float(&text) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(n) if n.is_finite() && n.trunc() >= 1.0 => n.trunc().min(f64::from(u32::MAX)) as u32,
        _ => default,
    }
}

/// `_delay`: milliseconds 0..=10000, a decimal is cut; else the default.
fn delay(value: Option<&Json>, default: u32) -> u32 {
    let text = py_text(value).replace(',', "");
    match gremlin_core::pyfloat::python_float(&text) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(n) if n.is_finite() => n.trunc().clamp(0.0, 10000.0) as u32,
        _ => default,
    }
}

impl OscServerSettings {
    /// The file's `server` block over the defaults (all defaults when it has none).
    pub fn from_module(module: &ModuleFile) -> Self {
        let defaults = Self::default();
        let Some(server) = module.server() else {
            return defaults;
        };
        let senders: Vec<String> = server
            .get("allow_senders")
            .and_then(Json::as_array)
            .map(|list| list.iter().map(|v| py_text(Some(v))).collect())
            .unwrap_or_default();
        Self {
            enabled: flag(server.get("enabled"), defaults.enabled),
            host: py_text(server.get("host")),
            port: port(server.get("port"), defaults.port),
            autorelease_no_arg: flag(
                server.get("autorelease_no_arg"),
                defaults.autorelease_no_arg,
            ),
            autorelease_delay_ms: delay(
                server.get("autorelease_delay_ms"),
                defaults.autorelease_delay_ms,
            ),
            pad_args: flag(server.get("pad_args"), defaults.pad_args),
            output_enabled: flag(server.get("output_enabled"), defaults.output_enabled),
            reply_to_sender: flag(server.get("reply_to_sender"), defaults.reply_to_sender),
            allow_senders: clean_senders(&senders),
            feedback_enabled: flag(server.get("feedback_enabled"), defaults.feedback_enabled),
            resend_run: flag(server.get("resend_run"), defaults.resend_run),
            resend_mode: flag(server.get("resend_mode"), defaults.resend_mode),
            resend_profile: flag(server.get("resend_profile"), defaults.resend_profile),
            sync_enabled: flag(server.get("sync_enabled"), defaults.sync_enabled),
            sync_address: {
                let address = py_text(server.get("sync_address"));
                if address.starts_with('/') {
                    address
                } else {
                    defaults.sync_address
                }
            },
            feedback_rate: rate(server.get("feedback_rate"), defaults.feedback_rate),
        }
    }
}

fn new_target_id() -> String {
    let mut raw = [0_u8; 16];
    if getrandom::fill(&mut raw).is_err() {
        raw = [0xA5; 16];
    }
    raw.iter().map(|b| format!("{b:02x}")).collect()
}

impl OscRoutes {
    /// The output switches and targets from the module file (`osc_device_file.read_server`
    /// and `read_targets`): a file without `targets` has the one "Default" target, 127.0.0.1:8000;
    /// rows that are not objects are dropped; a missing, repeated or "reply" id gets a new one;
    /// a bad port becomes 8000.
    pub fn from_module(module: &ModuleFile) -> Self {
        let settings = OscServerSettings::from_module(module);
        let targets = match module.doc.get("targets") {
            None => vec![OscTarget {
                id: DEFAULT_TARGET_ID.to_owned(),
                name: "Default".to_owned(),
                host: "127.0.0.1".to_owned(),
                port: DEFAULT_TARGET_PORT,
            }],
            Some(Json::Array(rows)) => clean_targets(rows),
            Some(_) => Vec::new(),
        };
        Self {
            output_enabled: settings.output_enabled,
            reply_to_sender: settings.reply_to_sender,
            targets,
        }
    }
}

fn clean_targets(rows: &[Json]) -> Vec<OscTarget> {
    let mut out: Vec<OscTarget> = Vec::new();
    for row in rows {
        let Some(row) = row.as_object() else {
            continue;
        };
        let mut id = py_text(row.get("id"));
        if id.is_empty() || id == "reply" || out.iter().any(|t| t.id == id) {
            id = new_target_id();
        }
        out.push(OscTarget {
            id,
            name: py_text(row.get("name")),
            host: py_text(row.get("host")),
            port: port(row.get("port"), DEFAULT_TARGET_PORT),
        });
    }
    out
}

// -- sending -------------------------------------------------------------------------

/// A fixed target from OSC's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
}

/// The output settings the sender holds (`osc_device_file` server and targets).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OscRoutes {
    pub output_enabled: bool,
    pub reply_to_sender: bool,
    pub targets: Vec<OscTarget>,
}

impl Default for OscRoutes {
    fn default() -> Self {
        Self {
            output_enabled: true,
            reply_to_sender: true,
            targets: Vec::new(),
        }
    }
}

/// Core's OSC output over UDP. One socket per destination, kept until [`Self::close_all`].
#[derive(Debug)]
pub struct UdpOscSender {
    shared: OscShared,
    routes: OscRoutes,
    running: Arc<AtomicBool>,
    clients: HashMap<SocketAddr, UdpSocket>,
    log: LimitedLog,
    last_refusal: Option<String>,
    tracer: Taps,
    /// Test mode only (13 S56): refuse any host but 127.0.0.1 and ::1.
    loopback_only: bool,
}

impl UdpOscSender {
    pub fn new(shared: OscShared, routes: OscRoutes) -> Self {
        Self {
            shared,
            routes,
            running: Arc::new(AtomicBool::new(false)),
            clients: HashMap::new(),
            log: LimitedLog::default(),
            last_refusal: None,
            tracer: Taps(None),
            loopback_only: false,
        }
    }

    /// Test mode (13 S56): while on, a send to a host other than the literal 127.0.0.1 or ::1
    /// is refused and traced.
    pub fn set_loopback_only(&mut self, on: bool) {
        self.loopback_only = on;
    }

    /// Traces through `tracer` instead of the program's own.
    pub fn with_tracer(mut self, tracer: Tracer) -> Self {
        self.tracer = Taps(Some(tracer));
        self
    }

    fn output_on(&self) -> bool {
        tracer_of(&self.tracer.0).osc_on(OscArea::Output)
    }

    /// Nothing is sent while no profile runs.
    pub fn set_running(&mut self, running: bool) {
        self.running.store(running, Ordering::Relaxed);
        if !running {
            self.close_all();
        } else {
            self.log.reset();
        }
    }

    pub fn set_routes(&mut self, routes: OscRoutes) {
        self.routes = routes;
    }

    /// Why the last `send` refused; None when it went or failed on the wire.
    pub fn last_refusal(&self) -> Option<&str> {
        self.last_refusal.as_deref()
    }

    /// Closes every UDP socket (Stop).
    pub fn close_all(&mut self) {
        let closed = self.clients.len();
        self.clients.clear();
        if closed > 0 && self.output_on() {
            tracer_of(&self.tracer.0).osc(
                OscArea::Output,
                &format!("clients closed ({closed})"),
                OscOpts::default(),
            );
        }
    }

    /// Where the target goes: (host as typed, port, name), or why not. The host is looked up
    /// on the send path, as Python's socket does (`osc_output._resolve`).
    fn resolve(&self, target: &str) -> Result<(String, u16, String), String> {
        if target == "reply" {
            if !self.routes.reply_to_sender {
                return Err("Reply to sender is Off".to_owned());
            }
            return self
                .shared
                .last_sender()
                .map(|peer| (peer.ip().to_string(), peer.port(), "reply".to_owned()))
                .ok_or_else(|| "no reply address yet".to_owned());
        }
        let Some(found) = self.routes.targets.iter().find(|t| t.id == target) else {
            return Err(format!("no target named {target}"));
        };
        let name = if found.name.is_empty() {
            &found.id
        } else {
            &found.name
        };
        let host = found.host.trim();
        if host.is_empty() || found.port == 0 {
            return Err(format!("target {name} has no host or port"));
        }
        Ok((host.to_owned(), found.port, name.clone()))
    }

    /// The socket for `to`, and whether this call opened it.
    fn client(&mut self, to: SocketAddr) -> io::Result<(&UdpSocket, bool)> {
        match self.clients.entry(to) {
            Entry::Occupied(held) => Ok((held.into_mut(), false)),
            Entry::Vacant(slot) => {
                let any = if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
                Ok((slot.insert(UdpSocket::bind(any)?), true))
            }
        }
    }

    fn refuse(&mut self, target: &str, address: &str, reason: String) -> bool {
        if self.output_on() {
            // A refusal: never capped, limited per target and address.
            tracer_of(&self.tracer.0).osc(
                OscArea::Output,
                &format!("send refused: {reason}"),
                OscOpts {
                    blocked: true,
                    key: Some(&format!("{target} {address}")),
                    ..OscOpts::default()
                },
            );
        }
        self.last_refusal = Some(reason);
        false
    }
}

impl OscSender for UdpOscSender {
    fn refusal(&self) -> Option<String> {
        self.last_refusal.clone()
    }

    fn send(&mut self, request: OscRequest) -> bool {
        self.last_refusal = None;
        let address = request.address.trim().to_owned();
        let target = request.target.clone();
        if !address.starts_with('/') {
            return self.refuse(
                &target,
                &address,
                format!("{address} is not an OSC address"),
            );
        }
        if !self.routes.output_enabled {
            return self.refuse(&target, &address, "OSC output is Off".to_owned());
        }
        if !self.running.load(Ordering::Relaxed) {
            return self.refuse(&target, &address, "the profile isn't running".to_owned());
        }
        let (host, port, name) = match self.resolve(&target) {
            Ok(found) => found,
            Err(reason) => return self.refuse(&target, &address, reason),
        };
        if self.loopback_only && !matches!(host.as_str(), "127.0.0.1" | "::1") {
            return self.refuse(
                &target,
                &address,
                "test mode sends only to this PC".to_owned(),
            );
        }
        let traced = self.output_on().then(|| tracer_of(&self.tracer.0).clone());
        let wire = build_datagram(&self.shared, &address, &request.args, traced.as_ref());
        let mut opened = false;
        let sent = wire.map_err(|e| e.to_string()).and_then(|datagram| {
            let to = (host.as_str(), port)
                .to_socket_addrs()
                .map_err(|e| getaddrinfo_text(&e))?
                .next()
                .ok_or_else(|| getaddrinfo_text(&io::Error::from_raw_os_error(11001)))?;
            let (socket, new) = self.client(to).map_err(|e| winerror_text(&e))?;
            opened = new;
            socket
                .send_to(&datagram.bytes, to)
                .map_err(|e| winerror_text(&e))?;
            Ok(datagram)
        });
        let sent = sent.map(|datagram| {
            // The Monitor shows what went (`_note_out`).
            self.shared.traffic().note(
                Direction::Out,
                &address,
                &datagram.values,
                &format!("{host}:{port}"),
                &[],
            );
            datagram.shown
        });
        if let (true, Some(tracer)) = (opened, &traced) {
            tracer.osc(
                OscArea::Output,
                &format!("client {host}:{port} open"),
                OscOpts::default(),
            );
        }
        match sent {
            Ok((tags, shown)) => {
                if let Some(tracer) = &traced {
                    let source = if request.source.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", request.source)
                    };
                    tracer.osc(
                        OscArea::Output,
                        &format!("out {name} {host}:{port} {address} {tags} {shown}{source}"),
                        OscOpts {
                            rate: true,
                            key: Some(&format!("{target} {address}")),
                            ..OscOpts::default()
                        },
                    );
                }
                true
            }
            Err(error) => {
                let text = format!("OSC: could not send {address} to {host}:{port}: {error}");
                let key = format!("osc-send {target}");
                self.log.log("system", &key, log::Level::Warn, &text);
                self.log.log("user", &key, log::Level::Warn, &text);
                if let Some(tracer) = &traced {
                    tracer.osc(
                        OscArea::Output,
                        &format!("send error {name} {host}:{port}: {error}"),
                        OscOpts {
                            warning: true,
                            key: Some(&target),
                            ..OscOpts::default()
                        },
                    );
                }
                false
            }
        }
    }
}

/// A message ready to go: its bytes, the Python trace words for it and the values sent.
struct Datagram {
    bytes: Vec<u8>,
    /// (type tags, values shown).
    shown: (String, String),
    values: Vec<Value>,
}

/// The datagram for a request (`osc_output.send`'s conversion).
fn build_datagram(
    shared: &OscShared,
    address: &str,
    args: &[OscArg],
    tracer: Option<&Tracer>,
) -> Result<Datagram, osc::OscError> {
    let mut values = Vec::with_capacity(args.len());
    let mut shown = Vec::with_capacity(args.len());
    for (index, arg) in args.iter().enumerate() {
        let (value, text) = convert(shared, arg, address, index, tracer)?;
        values.push(value);
        shown.push(text);
    }
    let tags = format!(",{}", values.iter().map(tag_of).collect::<String>());
    let bytes = osc::encode_message(&Message {
        address: address.to_owned(),
        args: values.clone(),
    })?;
    Ok(Datagram {
        bytes,
        shown: (tags, shown.join(" ")),
        values,
    })
}

/// The text the short way: 1 rather than 1.0 (`osc_output._text`).
fn short_text(number: f64) -> String {
    if !number.is_finite() {
        non_finite(number)
    } else if number.is_finite() && number.fract() == 0.0 {
        format!("{number:.0}")
    } else {
        format!("{number}")
    }
}

fn text_of(value: &OscValue) -> String {
    match value {
        OscValue::Text(text) => text.clone(),
        OscValue::Number(number) => short_text(*number),
    }
}

/// python-osc's rule (`OscMessageBuilder._get_arg_type`): an int of more than 31 bits goes
/// as a 64-bit `h`, so -2147483648 does too; past 64 bits the build fails.
#[allow(clippy::cast_possible_truncation)]
fn int_value(number: f64) -> Result<Value, osc::OscError> {
    let rounded = number.round_ties_even();
    if rounded.is_nan() {
        return Err(osc::OscError(
            "cannot convert float NaN to integer".to_owned(),
        ));
    }
    if rounded.is_infinite() {
        return Err(osc::OscError(
            "cannot convert float infinity to integer".to_owned(),
        ));
    }
    let two31 = 2_147_483_648.0_f64;
    let two63 = 9_223_372_036_854_775_808.0_f64;
    if rounded > -two31 && rounded < two31 {
        Ok(Value::Int(rounded as i32))
    } else if rounded >= -two63 && rounded < two63 {
        Ok(Value::Int64(rounded as i64))
    } else {
        Err(osc::OscError(
            "Could not build the message: Wrong argument value passed: 'q' format requires              -9223372036854775808 <= number <= 9223372036854775807"
                .to_owned(),
        ))
    }
}

/// The value as the argument's type; "Auto" is the type last received at the address, else
/// float; text that does not read as a number is sent as text (`osc_output.convert`). With
/// the value as Python shows it (`osc_output._shown`).
fn convert(
    shared: &OscShared,
    arg: &OscArg,
    address: &str,
    index: usize,
    tracer: Option<&Tracer>,
) -> Result<(Value, String), osc::OscError> {
    let kind = match arg.kind {
        OscType::Int => Kind::Int,
        OscType::Float => Kind::Float,
        OscType::Bool => Kind::Bool,
        OscType::Text => Kind::Text,
        OscType::Auto => shared.received_kind(address, index).unwrap_or(Kind::Float),
    };
    let as_text = |text: String| {
        let shown = py_repr(&text);
        Ok((Value::Str(text), shown))
    };
    let bool_value = |on: bool| {
        (
            if on { Value::True } else { Value::False },
            if on { "True" } else { "False" }.to_owned(),
        )
    };
    let number = match (&arg.value, kind) {
        (_, Kind::Text) => return as_text(text_of(&arg.value)),
        (OscValue::Number(n), _) => Some(*n),
        (OscValue::Text(text), Kind::Bool) => match text.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" => return Ok(bool_value(true)),
            "false" | "no" | "off" | "" => return Ok(bool_value(false)),
            other => gremlin_core::pyfloat::python_float(other),
        },
        (OscValue::Text(text), _) => gremlin_core::pyfloat::python_float(text),
    };
    // `int(round(nan))` raises ValueError, so NaN as an int is sent as text, like a word.
    let number = number.filter(|n| !(kind == Kind::Int && n.is_nan()));
    let Some(number) = number else {
        if let Some(tracer) = tracer {
            let name = match kind {
                Kind::Int => "int",
                Kind::Float => "float",
                _ => "bool",
            };
            let value = match &arg.value {
                OscValue::Text(text) => py_repr(text),
                OscValue::Number(n) => py_float(*n),
            };
            tracer.osc(
                OscArea::Output,
                &format!("{address} value {value} is not {name}: sent as text"),
                OscOpts {
                    rate: true,
                    key: Some(&format!("convert {address}")),
                    ..OscOpts::default()
                },
            );
        }
        return as_text(text_of(&arg.value));
    };
    match kind {
        Kind::Int => {
            let value = int_value(number)?;
            let shown = value_text(&value);
            Ok((value, shown))
        }
        Kind::Bool => Ok(bool_value(number != 0.0)),
        #[allow(clippy::cast_possible_truncation)]
        _ => Ok((Value::Float(number as f32), py_float(number))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::osc::Timestamp;

    const WAIT: Duration = Duration::from_secs(3);

    fn listener() -> OscListener {
        OscListener::start("127.0.0.1", 0, OscShared::new()).expect("bind loopback")
    }

    fn client() -> UdpSocket {
        UdpSocket::bind("127.0.0.1:0").expect("client")
    }

    fn message(address: &str, args: Vec<Value>) -> Vec<u8> {
        osc::encode_message(&Message {
            address: address.to_owned(),
            args,
        })
        .expect("encode")
    }

    fn request(target: &str, address: &str, args: Vec<OscArg>) -> OscRequest {
        OscRequest {
            target: target.to_owned(),
            address: address.to_owned(),
            args,
            source: "test".to_owned(),
        }
    }

    fn number(n: f64, kind: OscType) -> OscArg {
        OscArg {
            value: OscValue::Number(n),
            kind,
        }
    }

    #[test]
    fn message_round_trip_and_reply_target() {
        let l = listener();
        let c = client();
        let bytes = message("/Test/Fader", vec![Value::Float(0.5), Value::Int(3)]);
        c.send_to(&bytes, l.local_addr()).expect("send");
        let got = l.recv_timeout(WAIT).expect("message");
        assert_eq!(got.address, "/test/fader");
        assert_eq!(got.args, vec![Value::Float(0.5), Value::Int(3)]);
        assert_eq!(got.peer, c.local_addr().expect("addr"));
        assert_eq!(l.shared().last_sender(), Some(got.peer));

        // Sending to "reply" reaches the client that sent.
        let mut sender = UdpOscSender::new(l.shared().clone(), OscRoutes::default());
        let request = request("reply", "/back", vec![number(2.0, OscType::Int)]);
        assert!(!sender.send(request.clone()), "not running yet");
        assert_eq!(sender.last_refusal(), Some("the profile isn't running"));
        sender.set_running(true);
        assert!(sender.send(request));
        c.set_read_timeout(Some(WAIT)).expect("timeout");
        let mut buf = [0_u8; 512];
        let (len, _) = c.recv_from(&mut buf).expect("reply");
        let decoded = osc::decode_message(&buf[..len]).expect("decode");
        assert_eq!(decoded.address, "/back");
        assert_eq!(decoded.args, vec![Value::Int(2)]);
        // The Monitor shows what went, to whom (`_note_out`); a refusal isn't noted.
        let out = l.shared().traffic().recent();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].direction, crate::osc_traffic::Direction::Out);
        assert_eq!(out[0].address, "/back");
        assert_eq!(out[0].args, vec![Value::Int(2)]);
        assert_eq!(out[0].peer, format!("127.0.0.1:{}", got.peer.port()));
        assert!(l.stop(WAIT));
    }

    #[test]
    fn bundle_arrives_in_order_and_noop_is_dropped() {
        let l = listener();
        let c = client();
        let a = message("/a", vec![Value::Int(1)]);
        let b = message("/b", vec![Value::Int(2)]);
        let bundle = osc::encode_bundle(Timestamp::Immediately, &[a, b]).expect("bundle");
        c.send_to(&message("/noop", vec![]), l.local_addr())
            .expect("send");
        c.send_to(&bundle, l.local_addr()).expect("send");
        assert_eq!(l.recv_timeout(WAIT).expect("a").address, "/a");
        assert_eq!(l.recv_timeout(WAIT).expect("b").address, "/b");
        assert!(l.try_recv().is_none(), "/noop is not queued");
        assert_eq!(l.malformed_count(), 0);
    }

    #[test]
    fn malformed_packets_are_counted_and_logged_at_most_ten_times() {
        let l = listener();
        let c = client();
        for _ in 0..15 {
            c.send_to(b"not osc", l.local_addr()).expect("send");
        }
        c.send_to(&[], l.local_addr()).expect("empty");
        let deadline = SystemClock.monotonic() + WAIT;
        while l.malformed_count() < 16 && SystemClock.monotonic() < deadline {
            let _ = l.recv_timeout(Duration::from_millis(20));
        }
        assert_eq!(l.malformed_count(), 16);
        assert!(l.try_recv().is_none());

        // The limiter itself: 10 lines and the note, then nothing, until the next Run.
        let limiter = LimitedLog::default();
        let peer: SocketAddr = "127.0.0.1:9".parse().expect("addr");
        let written = (0..15)
            .filter(|_| report_malformed(&limiter, peer, "bad"))
            .count();
        assert_eq!(written, 11);
        limiter.reset();
        assert!(report_malformed(&limiter, peer, "bad"));
    }

    #[test]
    fn stop_returns_within_its_bound_and_frees_the_thread() {
        let l = listener();
        let started = SystemClock.monotonic();
        assert!(l.stop(Duration::from_secs(1)));
        assert!((SystemClock.monotonic() - started) < Duration::from_secs(1));
        assert!(!l.is_alive());
    }

    #[test]
    fn fixed_target_conversions_and_refusals() {
        let sink = client();
        sink.set_read_timeout(Some(WAIT)).expect("timeout");
        let port = sink.local_addr().expect("addr").port();
        let routes = OscRoutes {
            output_enabled: true,
            reply_to_sender: false,
            targets: vec![OscTarget {
                id: "t1".to_owned(),
                name: "Sink".to_owned(),
                host: "127.0.0.1".to_owned(),
                port,
            }],
        };
        let shared = OscShared::new();
        shared.note_received("/mix", &[Value::Int(1)]);
        let mut sender = UdpOscSender::new(shared, routes.clone());
        sender.set_running(true);
        let args = vec![
            number(0.5, OscType::Auto),
            OscArg {
                value: OscValue::Text("on".to_owned()),
                kind: OscType::Bool,
            },
            OscArg {
                value: OscValue::Text("abc".to_owned()),
                kind: OscType::Float,
            },
            number(3.0, OscType::Text),
        ];
        assert!(sender.send(request("t1", "/mix", args)));
        let mut buf = [0_u8; 512];
        let (len, _) = sink.recv_from(&mut buf).expect("datagram");
        let got = osc::decode_message(&buf[..len]).expect("decode");
        assert_eq!(
            got.args,
            vec![
                Value::Int(0), // Auto is Int here; 0.5 rounds to even, like Python round
                Value::True,
                Value::Str("abc".to_owned()),
                Value::Str("3".to_owned()),
            ]
        );

        assert!(!sender.send(request("nope", "/x", vec![])));
        assert_eq!(sender.last_refusal(), Some("no target named nope"));
        assert!(!sender.send(request("reply", "/x", vec![])));
        assert_eq!(sender.last_refusal(), Some("Reply to sender is Off"));
        assert!(!sender.send(request("t1", "x", vec![])));
        let mut off = routes;
        off.output_enabled = false;
        sender.set_routes(off);
        assert!(!sender.send(request("t1", "/x", vec![])));
        assert_eq!(sender.last_refusal(), Some("OSC output is Off"));
    }

    #[test]
    fn reply_without_a_sender_is_refused() {
        let mut sender = UdpOscSender::new(OscShared::new(), OscRoutes::default());
        sender.set_running(true);
        assert!(!sender.send(request("reply", "/x", vec![])));
        assert_eq!(sender.last_refusal(), Some("no reply address yet"));
    }
    const MODULE: &str =
        include_str!("../../../../test/golden_files/stores/samples/modules/osc/module.json");

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("ip")
    }

    fn list(entries: &[&str]) -> AllowList {
        AllowList::parse(&entries.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn allow_list_rules_match_python() {
        assert!(list(&[]).allows(ip("8.8.8.8")), "empty list: everyone");
        let a = list(&["10.0.0.0/8", "192.168.1.5", "fe80::/10"]);
        assert!(a.allows(ip("10.2.3.4")));
        assert!(a.allows(ip("192.168.1.5")));
        assert!(!a.allows(ip("192.168.1.6")));
        assert!(a.allows(ip("fe80::1")));
        assert!(!a.allows(ip("2001:db8::1")));
        assert!(a.allows(ip("::ffff:10.1.1.1")), "IPv4-mapped IPv6");
        assert!(!a.allows(ip("::ffff:11.1.1.1")));
        assert!(list(&["0.0.0.0/0"]).allows(ip("1.2.3.4")));
        assert!(!list(&["0.0.0.0/0"]).allows(ip("::1")), "family must match");
        // Only bad entries: a list is set, so nobody is let in.
        assert!(!list(&["nonsense"]).allows(ip("127.0.0.1")));
        assert!(a.allows_host("10.9.9.9"));
        assert!(a.allows_host("fe80::1%12"));
        assert!(!a.allows_host("not-an-address"));
        assert!(list(&[]).allows_host("anything"));
    }

    #[test]
    fn sender_entries_are_normalised() {
        assert_eq!(
            sender_entry("192.168.1.7/24").as_deref(),
            Some("192.168.1.0/24")
        );
        assert_eq!(sender_entry(" 10.0.0.1 ").as_deref(), Some("10.0.0.1"));
        assert_eq!(sender_entry("10.0.0.1/32").as_deref(), Some("10.0.0.1/32"));
        assert_eq!(sender_entry("10.0.0.0/33"), None);
        assert_eq!(sender_entry("10.0.0.0/"), None);
        assert_eq!(sender_entry(""), None);
        assert_eq!(sender_entry("host.example"), None);
        let cleaned = clean_senders(&[
            "10.0.0.5/8".to_owned(),
            "bad".to_owned(),
            "10.0.0.0/8".to_owned(),
            "::1".to_owned(),
        ]);
        assert_eq!(cleaned, vec!["10.0.0.0/8".to_owned(), "::1".to_owned()]);
    }

    #[test]
    fn listener_drops_blocked_senders_and_counts_them() {
        let l = listener();
        l.set_allow_senders(&["10.0.0.0/8".to_owned()]);
        let c = client();
        c.send_to(&message("/a", vec![Value::Int(1)]), l.local_addr())
            .expect("send");
        let deadline = SystemClock.monotonic() + WAIT;
        while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
            let _ = l.recv_timeout(Duration::from_millis(20));
        }
        assert_eq!(l.blocked_count(), 1);
        assert!(l.try_recv().is_none());
        let noted = l.shared().traffic().recent();
        assert_eq!(noted.len(), 1, "the Monitor still shows it");
        assert_eq!(
            (noted[0].address.as_str(), noted[0].matched.clone()),
            ("/a", vec!["blocked".to_owned()])
        );
        assert_eq!(
            l.shared().last_sender(),
            None,
            "a blocked sender is not remembered"
        );

        l.set_allow_senders(&["127.0.0.1".to_owned()]);
        c.send_to(&message("/b", vec![Value::Int(2)]), l.local_addr())
            .expect("send");
        assert_eq!(l.recv_timeout(WAIT).expect("allowed").address, "/b");

        l.set_allow_senders(&[]);
        c.send_to(&message("/c", vec![]), l.local_addr())
            .expect("send");
        assert_eq!(l.recv_timeout(WAIT).expect("everyone").address, "/c");
    }

    #[test]
    fn incoming_signal_comes_for_allowed_and_blocked_senders_but_not_keep_alives() {
        // `OscRuntime.incoming`: every message but /noop, before the allow-list (J2-W2A).
        let l = listener();
        let heard: Arc<Mutex<Vec<(String, usize, IpAddr)>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let id = l
            .shared()
            .signals()
            .on_incoming(Arc::new(move |address, args, peer| {
                lock(&sink).push((address.to_owned(), args.len(), peer.ip()));
            }));
        let c = client();
        c.send_to(&message("/noop", vec![]), l.local_addr())
            .expect("send");
        c.send_to(&message("/A", vec![Value::Int(1)]), l.local_addr())
            .expect("send");
        assert_eq!(l.recv_timeout(WAIT).expect("allowed").address, "/a");
        l.set_allow_senders(&["10.0.0.0/8".to_owned()]);
        c.send_to(
            &message("/b", vec![Value::Int(2), Value::Int(3)]),
            l.local_addr(),
        )
        .expect("send");
        let deadline = SystemClock.monotonic() + WAIT;
        while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
            let _ = l.recv_timeout(Duration::from_millis(20));
        }
        let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert_eq!(
            *lock(&heard),
            vec![
                ("/a".to_owned(), 1, loopback),
                ("/b".to_owned(), 2, loopback)
            ],
            "the blocked one too, the keep-alive not"
        );
        l.shared().signals().remove(id);
        l.set_allow_senders(&[]);
        c.send_to(&message("/c", vec![]), l.local_addr())
            .expect("send");
        assert_eq!(l.recv_timeout(WAIT).expect("everyone").address, "/c");
        assert_eq!(lock(&heard).len(), 2, "a removed listener hears nothing");
    }

    #[test]
    fn bind_error_text() {
        assert_eq!(
            format_bind_detail(
                "Only one usage",
                true,
                8001,
                Some(&("osc.exe".to_owned(), 42))
            ),
            "Only one usage. Port 8001 is in use by osc.exe (PID 42)."
        );
        assert_eq!(
            format_bind_detail("In use.", true, 8001, None),
            "In use. Port 8001 is in use by another program."
        );
        assert_eq!(format_bind_detail("Denied  ", false, 80, None), "Denied.");
        assert_eq!(format_bind_detail("", false, 80, None), "");
    }

    #[test]
    fn real_port_in_use_names_this_program() {
        // Hold a UDP port on loopback, bind it again, and read what the detail says.
        let held = UdpSocket::bind("127.0.0.1:0").expect("hold");
        let port = held.local_addr().expect("addr").port();
        let error = UdpSocket::bind(("127.0.0.1", port)).expect_err("second bind");
        assert!(is_in_use(&error));
        assert_eq!(
            bind_error_reason("127.0.0.1", port, &error),
            format!("port {port} is in use")
        );
        let holder = port_holder(port).expect("holder found");
        assert_eq!(holder.1, std::process::id());
        let detail = bind_error_detail(port, &error);
        assert!(
            detail.contains(&format!("Port {port} is in use by ")),
            "{detail}"
        );
        assert!(
            detail.contains(&format!("(PID {})", std::process::id())),
            "{detail}"
        );
        assert!(port_holder_free().is_none());
    }

    /// A port nobody holds: bind and drop one, then ask.
    fn port_holder_free() -> Option<(String, u32)> {
        let port = UdpSocket::bind("127.0.0.1:0")
            .expect("bind")
            .local_addr()
            .expect("addr")
            .port();
        port_holder(port)
    }

    #[test]
    fn owner_table_rows_are_read_by_port() {
        // Count, then two IPv4 rows (address, port in network order, PID).
        let words = [
            2,
            0,
            u32::from(8001_u16.to_be()),
            111,
            0,
            u32::from(9000_u16.to_be()),
            222,
        ];
        assert_eq!(table_pids(&words, 3, 8001), vec![111]);
        assert_eq!(table_pids(&words, 3, 9000), vec![222]);
        assert!(table_pids(&words, 3, 1).is_empty());
        assert!(table_pids(&[], 3, 1).is_empty());
        assert!(
            table_pids(&[5, 0, 0], 3, 1).is_empty(),
            "a short table reads as empty"
        );
    }

    #[test]
    fn module_file_gives_the_listener_and_routes() {
        let module = ModuleFile::read(MODULE).expect("module");
        let settings = OscServerSettings::from_module(&module);
        assert_eq!(settings.port, 9001);
        assert_eq!(settings.host, "127.0.0.1");
        assert!(settings.enabled && settings.output_enabled && settings.reply_to_sender);
        assert_eq!(settings.autorelease_delay_ms, 250);
        assert_eq!(settings.allow_senders, vec!["10.0.0.0/8".to_owned()]);
        let routes = OscRoutes::from_module(&module);
        assert!(routes.output_enabled && routes.reply_to_sender);
        assert_eq!(
            routes.targets,
            vec![OscTarget {
                id: "t1".to_owned(),
                name: "Default".to_owned(),
                host: "127.0.0.1".to_owned(),
                port: 8000,
            }]
        );
        // Started from the file (port 0 so the OS picks; the sample's 9001 may be held).
        let local = OscServerSettings {
            port: 0,
            ..settings
        };
        let l = OscListener::start_with(&local, OscShared::new()).expect("start");
        let c = client();
        c.send_to(&message("/x", vec![]), l.local_addr())
            .expect("send");
        let deadline = SystemClock.monotonic() + WAIT;
        while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
            let _ = l.recv_timeout(Duration::from_millis(20));
        }
        assert_eq!(l.blocked_count(), 1, "127.0.0.1 is not in 10.0.0.0/8");
    }

    #[test]
    fn module_file_cleaning_matches_python() {
        let module = ModuleFile::read(
            r#"{"server": {"port": "9,001", "host": "  ", "enabled": "off",
                "autorelease_delay_ms": 99999, "output_enabled": "maybe",
                "reply_to_sender": 0, "allow_senders": ["bad", "10.0.0.9/8"]},
               "targets": [{"id": "reply", "name": " A ", "host": "h", "port": 70000},
                           5, {"id": "x"}, {"id": "x", "port": "8100"}]}"#,
        )
        .expect("module");
        let s = OscServerSettings::from_module(&module);
        assert_eq!((s.port, s.host.as_str(), s.enabled), (9001, "", false));
        assert_eq!(s.autorelease_delay_ms, 10000);
        assert!(s.output_enabled, "an unreadable flag keeps its default");
        assert!(!s.reply_to_sender);
        assert_eq!(s.allow_senders, vec!["10.0.0.0/8".to_owned()]);
        let routes = OscRoutes::from_module(&module);
        assert_eq!(routes.targets.len(), 3, "the non-object row is dropped");
        assert_ne!(routes.targets[0].id, "reply");
        assert_eq!(routes.targets[0].name, "A");
        assert_eq!(routes.targets[0].port, 8000, "a bad port becomes 8000");
        assert_eq!(routes.targets[1].id, "x");
        assert_ne!(routes.targets[2].id, "x", "a repeated id is replaced");
        assert_eq!(routes.targets[2].port, 8100);
    }

    #[test]
    fn missing_server_and_targets_give_the_defaults() {
        let module = ModuleFile::read("{}").expect("module");
        assert_eq!(
            OscServerSettings::from_module(&module),
            OscServerSettings::default()
        );
        let routes = OscRoutes::from_module(&module);
        assert_eq!(routes.targets.len(), 1);
        assert_eq!(routes.targets[0].id, "296f02b125fa584ea2f77f94cd8de38d");
        assert_eq!(routes.targets[0].port, 8000);
        let empty = ModuleFile::read(r#"{"targets": []}"#).expect("module");
        assert!(OscRoutes::from_module(&empty).targets.is_empty());
    }

    // --- trace taps (texts from gremlin/osc.py and gremlin/osc_output.py) ---

    fn tracer() -> Tracer {
        use gremlin_core::clock::VirtualClock;
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::from_secs(1000),
        );
        let dir = std::env::temp_dir().join(format!("gremlin_osc_trace_{}", std::process::id()));
        let tracer = Tracer::new(Arc::new(clock), Some(dir));
        tracer.set_enabled(true);
        tracer.set_osc_all(true);
        tracer
    }

    fn osc_lines(tracer: &Tracer) -> Vec<(String, String, String, bool)> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.control.starts_with("OSC "))
            .map(|l| (l.control, l.point, l.detail, l.warning))
            .collect()
    }

    fn wait_for_lines(tracer: &Tracer, count: usize) {
        let deadline = SystemClock.monotonic() + WAIT;
        while osc_lines(tracer).len() < count && SystemClock.monotonic() < deadline {
            SystemClock.sleep(Duration::from_millis(10));
        }
    }

    fn row(
        control: &str,
        point: &str,
        detail: &str,
        warning: bool,
    ) -> (String, String, String, bool) {
        (control.into(), point.into(), detail.into(), warning)
    }

    #[test]
    fn python_value_texts() {
        // Values from gremlin.osc.args_text and osc_output._tags/_shown run in Python.
        assert_eq!(args_text(&[]), "(no values)");
        let args = [
            Value::Double(0.5),
            Value::Int(3),
            Value::True,
            Value::False,
            Value::Nil,
            Value::Str("it's".into()),
            Value::Double(1_234_567.0),
            Value::Float(0.3),
            Value::Str("x".repeat(50)),
        ];
        assert_eq!(
            args_text(&args),
            format!(
                ",fiTFNsffs 0.5 3 \"it's\" 1.23457e+06 0.3 '{}\u{2026}'",
                "x".repeat(40)
            )
        );
        assert_eq!(py_float(1.0), "1.0");
        assert_eq!(py_float(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn listener_writes_the_receive_lines() {
        let tracer = tracer();
        let l = OscListener::start_traced(
            "127.0.0.1",
            0,
            OscShared::new(),
            &["10.0.0.0/8".to_owned()],
            tracer.clone(),
        )
        .expect("bind");
        let c = client();
        let me = c.local_addr().expect("local");
        c.send_to(&message("/A", vec![Value::Int(1)]), l.local_addr())
            .expect("send");
        wait_for_lines(&tracer, 1);
        l.set_allow_senders(&[]);
        c.send_to(&message("/noop", vec![]), l.local_addr())
            .expect("send");
        c.send_to(b"not osc", l.local_addr()).expect("send");
        c.send_to(
            &message("/Test/Fader", vec![Value::Float(0.5), Value::Int(3)]),
            l.local_addr(),
        )
        .expect("send");
        let got = l.recv_timeout(WAIT).expect("message");
        trace_received(&tracer, &got);
        wait_for_lines(&tracer, 4);
        let lines = osc_lines(&tracer);
        assert_eq!(
            lines[0],
            row(
                "OSC Receive",
                "BLOCKED",
                "sender 127.0.0.1 not on Allowed senders",
                false
            )
        );
        assert_eq!(
            lines[1],
            row(
                "OSC Receive",
                "OSC",
                &format!("/noop from 127.0.0.1:{} (keep-alive, ignored)", me.port()),
                false
            )
        );
        assert_eq!(lines[2].1, "BLOCKED");
        assert!(
            lines[2].2.starts_with("malformed packet from 127.0.0.1 ("),
            "{lines:?}"
        );
        assert!(lines[2].3);
        assert_eq!(
            lines[3],
            row(
                "OSC Receive",
                "OSC",
                &format!("in 127.0.0.1:{} /test/fader ,fi 0.5 3", me.port()),
                false
            )
        );
    }

    #[test]
    fn sender_writes_the_output_lines() {
        let tracer = tracer();
        let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
        let port = sink.local_addr().expect("addr").port();
        let routes = OscRoutes {
            output_enabled: true,
            reply_to_sender: false,
            targets: vec![OscTarget {
                id: "t1".to_owned(),
                name: "Sink".to_owned(),
                host: "127.0.0.1".to_owned(),
                port,
            }],
        };
        trace_settings_read(&tracer, &routes);
        let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
        assert!(!sender.send(request("t1", "/x", vec![])), "not running");
        sender.set_running(true);
        let args = vec![
            number(0.5, OscType::Float),
            number(3.0, OscType::Int),
            OscArg {
                value: OscValue::Text("on".to_owned()),
                kind: OscType::Bool,
            },
            OscArg {
                value: OscValue::Text("abc".to_owned()),
                kind: OscType::Float,
            },
        ];
        assert!(sender.send(request("t1", "/mix", args)));
        assert!(!sender.send(request("nope", "/mix", vec![])));
        sender.set_running(false);
        let host = format!("127.0.0.1:{port}");
        assert_eq!(
            osc_lines(&tracer),
            vec![
                row(
                    "OSC Setup and files",
                    "OSC",
                    "settings read from OSC/module.json (1 targets)",
                    false
                ),
                row(
                    "OSC Output",
                    "BLOCKED",
                    "send refused: the profile isn't running",
                    false
                ),
                row(
                    "OSC Output",
                    "OSC",
                    "/mix value 'abc' is not float: sent as text",
                    false
                ),
                row("OSC Output", "OSC", &format!("client {host} open"), false),
                row(
                    "OSC Output",
                    "OSC",
                    &format!("out Sink {host} /mix ,fiTs 0.5 3 True 'abc' (test)"),
                    false
                ),
                row(
                    "OSC Output",
                    "BLOCKED",
                    "send refused: no target named nope",
                    false
                ),
                row("OSC Output", "OSC", "clients closed (1)", false),
            ]
        );
    }

    #[test]
    fn nothing_is_written_with_the_area_off() {
        let tracer = tracer();
        tracer.set_osc(OscArea::Receive, false);
        let l = OscListener::start_traced("127.0.0.1", 0, OscShared::new(), &[], tracer.clone())
            .expect("bind");
        client()
            .send_to(&message("/noop", vec![]), l.local_addr())
            .expect("send");
        client().send_to(b"junk", l.local_addr()).expect("send");
        SystemClock.sleep(Duration::from_millis(200));
        assert!(osc_lines(&tracer).is_empty());
    }

    // --- error texts (golden from Python: gremlin/osc.py, gremlin/osc_output.py) ---

    #[test]
    fn bind_errors_read_as_python_oserror_text() {
        let held = UdpSocket::bind("127.0.0.1:0").expect("hold");
        let port = held.local_addr().expect("addr").port();
        let error = UdpSocket::bind(("127.0.0.1", port)).expect_err("second bind");
        let detail = bind_error_detail(port, &error);
        assert!(
            detail.starts_with(
                "[WinError 10048] Only one usage of each socket address (protocol/network address/port) is normally permitted. "
            ),
            "{detail}"
        );
        let error = UdpSocket::bind("192.0.2.1:0").expect_err("not this PC's address");
        assert_eq!(
            bind_error_detail(0, &error),
            "[WinError 10049] The requested address is not valid in its context."
        );
        assert_eq!(
            bind_error_reason("192.0.2.1", 0, &error),
            "192.0.2.1 is not an address of this PC"
        );
        // Any other code: Python's `strerror`, no code, no final period.
        assert_eq!(
            bind_error_reason("h", 1, &io::Error::from_raw_os_error(10051)),
            "A socket operation was attempted to an unreachable network"
        );
        assert_eq!(
            gremlin_core::library::getaddrinfo_text(&io::Error::from_raw_os_error(11001)),
            "[Errno 11001] getaddrinfo failed"
        );
    }

    #[test]
    fn a_failed_send_reads_as_python_oserror_text() {
        let tracer = tracer();
        let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
        let port = sink.local_addr().expect("addr").port();
        let routes = OscRoutes {
            output_enabled: true,
            reply_to_sender: false,
            targets: vec![OscTarget {
                id: "t1".to_owned(),
                name: "Sink".to_owned(),
                host: "127.0.0.1".to_owned(),
                port,
            }],
        };
        let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
        sender.set_running(true);
        let big = OscArg {
            value: OscValue::Text("x".repeat(70_000)),
            kind: OscType::Text,
        };
        assert!(!sender.send(request("t1", "/big", vec![big])));
        let lines = osc_lines(&tracer);
        let failed = lines
            .iter()
            .find(|l| l.2.starts_with("send error"))
            .expect("a send error line");
        assert_eq!(
            failed.2,
            format!(
                "send error Sink 127.0.0.1:{port}: [WinError 10040] A message sent on a datagram socket was larger than the internal message buffer or some other network limit, or the buffer used to receive a datagram into was smaller than the datagram itself"
            )
        );
        assert!(failed.3, "a warning line");
    }

    #[test]
    fn netmask_entries_and_the_bad_entry_warning_read_as_python() {
        // Golden from `ipaddress.ip_network(text, strict=False)`.
        for (typed, shown) in [
            ("10.1.2.3/255.255.255.0", Some("10.1.2.0/24")),
            ("10.0.0.0/0.0.0.255", Some("10.0.0.0/24")),
            ("10.0.0.0/255.255.255.255", Some("10.0.0.0/32")),
            ("10.0.0.0/0.0.0.0", Some("0.0.0.0/0")),
            ("10.0.0.0/255.0.255.0", None),
            ("10.0.0.0/0.0.255.0", None),
            ("10.0.0.0/255.255.255.0.0", None),
            ("10.0.0.0/255.255.255.256", None),
            ("::1/ffff::", None),
        ] {
            assert_eq!(sender_entry(typed).as_deref(), shown, "{typed}");
        }
        let list = AllowList::parse(&["10.0.0.0/255.255.255.0".to_owned()]);
        assert!(list.allows("10.0.0.9".parse().expect("ip")));
        assert!(!list.allows("10.0.1.9".parse().expect("ip")));
        assert_eq!(
            allow_entry_warning("bad host"),
            "OSC: allow-list entry 'bad host' is not an IP or range"
        );
    }

    #[test]
    fn ints_past_31_bits_go_as_64_bit_h_like_python_osc() {
        // Bytes from python-osc's builder for `int(round(value))` (venv Python, temporary
        // USERPROFILE): the tag is `h` once `bit_length() > 31`, so -2**31 is `h` too.
        let golden: [(f64, &str); 6] = [
            (2_147_483_647.0, "2f6100002c6900007fffffff"),
            (2_147_483_648.0, "2f6100002c6800000000000080000000"),
            (-2_147_483_648.0, "2f6100002c680000ffffffff80000000"),
            (4_294_967_296.0, "2f6100002c6800000000000100000000"),
            (
                4_611_686_018_427_387_904.0,
                "2f6100002c6800004000000000000000",
            ),
            (
                -9_223_372_036_854_775_808.0,
                "2f6100002c6800008000000000000000",
            ),
        ];
        let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
        sink.set_read_timeout(Some(WAIT)).expect("timeout");
        let port = sink.local_addr().expect("addr").port();
        let routes = OscRoutes {
            output_enabled: true,
            reply_to_sender: false,
            targets: vec![OscTarget {
                id: "t1".to_owned(),
                name: "Sink".to_owned(),
                host: "127.0.0.1".to_owned(),
                port,
            }],
        };
        let mut sender = UdpOscSender::new(OscShared::new(), routes);
        sender.set_running(true);
        for (value, hex) in golden {
            assert!(sender.send(request("t1", "/a", vec![number(value, OscType::Int)])));
            let mut buf = [0_u8; 64];
            let (len, _) = sink.recv_from(&mut buf).expect("datagram");
            let got: String = buf[..len].iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(got, hex, "{value}");
        }
        // Past 64 bits python-osc's build fails; nothing is sent.
        assert!(!sender.send(request(
            "t1",
            "/a",
            vec![number(9_223_372_036_854_775_808.0, OscType::Int)]
        )));
        sink.set_read_timeout(Some(Duration::from_millis(200)))
            .expect("timeout");
        assert!(sink.recv_from(&mut [0_u8; 64]).is_err());
    }

    #[test]
    fn nan_and_infinity_go_the_way_python_sends_them() {
        // Python (`osc_output.convert` then python-osc's builder), venv Python, temporary
        // USERPROFILE. Float: the IEEE bytes. Int: NaN falls back to text, infinity raises
        // OverflowError (nothing is sent). Bool: true. Text: `str(value)`.
        let nan = f64::NAN;
        let inf = f64::INFINITY;
        let text = |t: &str| OscArg {
            value: OscValue::Text(t.to_owned()),
            kind: OscType::Int,
        };
        let with_kind = |mut arg: OscArg, kind: OscType| {
            arg.kind = kind;
            arg
        };
        let cases: Vec<(OscArg, Option<&str>)> = vec![
            (
                number(nan, OscType::Float),
                Some("2f6100002c6600007fc00000"),
            ),
            (
                number(inf, OscType::Float),
                Some("2f6100002c6600007f800000"),
            ),
            (
                number(-inf, OscType::Float),
                Some("2f6100002c660000ff800000"),
            ),
            (
                with_kind(text("Infinity"), OscType::Float),
                Some("2f6100002c6600007f800000"),
            ),
            (number(nan, OscType::Bool), Some("2f6100002c540000")),
            (number(-inf, OscType::Bool), Some("2f6100002c540000")),
            (number(nan, OscType::Int), Some("2f6100002c7300006e616e00")),
            (text("nan"), Some("2f6100002c7300006e616e00")),
            (number(inf, OscType::Int), None),
            (number(-inf, OscType::Int), None),
            (text("Infinity"), None),
            (number(inf, OscType::Text), Some("2f6100002c730000696e6600")),
            (
                number(-inf, OscType::Text),
                Some("2f6100002c7300002d696e6600000000"),
            ),
            (number(nan, OscType::Text), Some("2f6100002c7300006e616e00")),
        ];
        let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
        sink.set_read_timeout(Some(Duration::from_millis(300)))
            .expect("timeout");
        let port = sink.local_addr().expect("addr").port();
        let routes = OscRoutes {
            output_enabled: true,
            reply_to_sender: false,
            targets: vec![OscTarget {
                id: "t1".to_owned(),
                name: "Sink".to_owned(),
                host: "127.0.0.1".to_owned(),
                port,
            }],
        };
        let tracer = tracer();
        let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
        sender.set_running(true);
        for (index, (arg, hex)) in cases.into_iter().enumerate() {
            let sent = sender.send(request("t1", "/a", vec![arg]));
            let mut buf = [0_u8; 64];
            match hex {
                Some(hex) => {
                    assert!(sent, "case {index}");
                    let (len, _) = sink.recv_from(&mut buf).expect("datagram");
                    let got: String = buf[..len].iter().map(|b| format!("{b:02x}")).collect();
                    assert_eq!(got, hex, "case {index}");
                }
                None => {
                    assert!(!sent, "case {index}");
                    assert!(
                        sink.recv_from(&mut buf).is_err(),
                        "case {index}: nothing sent"
                    );
                }
            }
        }
        let lines = osc_lines(&tracer);
        let has = |text: &str| lines.iter().any(|l| l.2 == text);
        assert!(has("/a value nan is not int: sent as text"), "{lines:?}");
        // The text 'nan' says the same again at once: rate limited per address, as Python.
        assert!(
            has(&format!(
                "send error Sink 127.0.0.1:{port}: cannot convert float infinity to integer"
            )),
            "{lines:?}"
        );
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn config_numbers_are_read_as_python() {
        assert_eq!(port(Some(&Json::String("\u{ff18}\u{ff10}".into())), 9), 80);
        assert_eq!(port(Some(&Json::String("8_0".into())), 9), 80);
        assert_eq!(rate(Some(&Json::String("1_0.9".into())), 3), 10);
        assert_eq!(delay(Some(&Json::String("\u{ff15}".into())), 3), 5);
    }
}
