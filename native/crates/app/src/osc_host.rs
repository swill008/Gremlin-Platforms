// SPDX-License-Identifier: GPL-3.0-only

//! OSC in the test-mode app: the input rows of OSC's module file and the host the OSC
//! manager (`gremlin_os_win::osc_manager`) calls for each message (Python `gremlin/osc.py`
//! `OscRuntime._apply` and what hangs off it, `gremlin/osc_rows.py` `OscRows`).
//!
//! In test mode nothing listens on the network (13 S32), so no message arrives by itself and
//! the control API has no call that injects one; the host is the same code the real program
//! runs, and the tests drive `OscManager::dispatch` with a fake message. What an OSC input
//! does is all here:
//!
//! - the rows ([`OscRows`]): the file's inputs with their settings, and `matches` /
//!   `answered_by` (`OscRows.matches`, `answered_by`);
//! - `_apply`: button (press, release, auto-release pulse, held per address), Change, data
//!   and trigger inputs, axes (scaled, deadzone, invert), encoders (format, step, clamp,
//!   acceleration, pulses), as events on the input thread;
//! - the OSC state conditions, scripts and macros read (`input_cache.OscState`), the live
//!   values and last addresses (`_note_live`), the recorders (`_record`);
//! - Stop's releases (`release_held`), a macro step's `play` and Send Test (`send_test`).
//!
//! A Run started on the input thread ([`AppOscHost::set_input_thread`]) applies each
//! message there, queued in arrival order (`_on_input`); the live values, last addresses and
//! Listen are noted on the manager's thread (`_on_main`).
//!
//! Differences from Python: events go to the input thread through a sink the engine gives
//! ([`AppOscHost::set_sink`]; on the input thread the engine's sink hands them to the wiring
//! at once, `InputThread::deliver_now`, as Python's emit there does). Recorders are called on
//! the thread that made the event, not carried to a main thread; during Stop the engine collects them instead
//! ([`AppOscHost::collect_begin`]) and runs them through the wiring before it stops. There
//! are no Qt signals: the live value is read with [`AppOscHost::live`]. Feedback's sync
//! address is answered by [`crate::osc_feedback`] ([`AppOscHost::set_feedback`]); the
//! Monitor's traffic is noted by the manager, listener and sender (`osc_traffic`).

mod apply;
mod button;
mod emit;
mod encoder;
mod host_impl;
mod live;
mod play;
mod profile;
mod rows;
mod runtime_impl;

pub use self::profile::{profile_uses_osc, refresh_osc_items};
pub(crate) use self::rows::g;
pub use self::rows::{OscRows, Row};

use self::rows::Key;
use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, InputType, InputValue};
use gremlin_core::input_thread::InputThread;
use gremlin_core::notices::NoticeHub;
use gremlin_core::osc::Value;
use gremlin_core::run_scope::{HostTimer, TimerHost};
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_os_win::osc_manager::OscHost;
use gremlin_os_win::osc_net::OscServerSettings;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

const MAX_ENC_TICKS: i64 = 32;
/// Encoder acceleration window (`ENC_ACCEL_WINDOW_S`) and ceiling (`ENC_ACCEL_MAX`).
const ENC_ACCEL_WINDOW_S: f64 = 0.1;
const ENC_ACCEL_MAX: f64 = 8.0;
/// The longest auto-release delay (`parse_delay_ms`).
const MAX_DELAY_MS: i64 = 10_000;

// ---- The host ----------------------------------------------------------------------------

/// What a recorder hears (`_record`'s kind and value).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recorded {
    Button(bool),
    Axis(f64),
}

/// A recorder: (uid, what happened). Macro Record is the user in Python.
pub type Recorder = Arc<dyn Fn(&str, Recorded) + Send + Sync>;

/// An input's last value (`_note_live`).
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    /// The value at its source; None for no value.
    pub value: Option<String>,
    pub axis: Option<f64>,
    pub pressed: Option<bool>,
    pub last_seen: Duration,
    pub synthetic: bool,
}

/// What a state key last held for Change (`_last`).
#[derive(Clone, Debug, PartialEq)]
enum Last {
    Num(f64),
    Text(String),
}

struct Timer {
    generation: u64,
    handle: Box<dyn HostTimer>,
}

#[derive(Default)]
struct State {
    running: bool,
    timers: BTreeMap<Key, Timer>,
    next_generation: u64,
    last: BTreeMap<Key, Last>,
    /// Buttons pressed and not yet released: state key -> the mode pressed in.
    held: BTreeMap<Key, String>,
    last_address: BTreeMap<String, String>,
    enc_format: BTreeMap<Key, String>,
    enc_value: BTreeMap<Key, f64>,
    enc_pending: BTreeMap<Key, i64>,
    enc_ticks: BTreeMap<String, VecDeque<(f64, f64)>>,
    live: BTreeMap<String, Live>,
    pressed_since: BTreeSet<String>,
    /// `input_cache.OscState`: the last value of each input by uid.
    buttons: BTreeMap<String, bool>,
    axes: BTreeMap<String, f64>,
    recorders: Vec<(u64, Recorder)>,
    next_recorder: u64,
}

impl State {
    /// `_reset_state`: Run-time input state dropped without any event.
    fn reset(&mut self) {
        self.enc_pending.clear();
        for (_, timer) in std::mem::take(&mut self.timers) {
            timer.handle.cancel();
        }
        self.held.clear();
        self.last.clear();
        self.enc_format.clear();
        self.enc_value.clear();
        self.enc_ticks.clear();
    }
}

struct Inner {
    rows: OscRows,
    settings: OscServerSettings,
    uses_osc: bool,
    state: State,
}

/// Events made, and what the recorders are told, collected under the lock and sent after it.
#[derive(Default)]
struct Out {
    events: Vec<Event>,
    records: Vec<(String, Recorded)>,
    /// Made on the Run's thread by a message or an auto-release (`_on_input`, a timer there):
    /// to the wiring at once, as Python's emit there is direct. A macro's play and Send Test
    /// are queued (`_playRequested`).
    now: bool,
}

/// Hands one event on.
type Deliver = Arc<dyn Fn(Event) + Send + Sync>;

/// Where events go.
enum Sink {
    None,
    Deliver(Arc<dyn Fn(Event) + Send + Sync>),
    Collect(Vec<Event>),
}

/// Where the host reads OSC's module file (None: no readable file).
pub type DocSource = Arc<dyn Fn() -> Option<Json> + Send + Sync>;

/// Hears every packet (`OscRuntime().incoming`): address, data, sender.
pub type Incoming = Arc<dyn Fn(&str, &[Value], SocketAddr) + Send + Sync>;

/// Dropping it ends the subscription ([`AppOscHost::subscribe_incoming`]).
#[must_use = "dropping the guard unsubscribes"]
pub struct IncomingGuard {
    host: Weak<AppOscHost>,
    id: u64,
}

impl Drop for IncomingGuard {
    fn drop(&mut self) {
        if let Some(host) = self.host.upgrade() {
            lock(&host.incoming).retain(|(id, _)| *id != self.id);
        }
    }
}

/// The host the OSC manager calls (see the module docs).
pub struct AppOscHost {
    me: Weak<AppOscHost>,
    source: DocSource,
    /// Where the inputs are read from when the program has OSC's page open on them: what is on
    /// the page, saved or not (09 S141, S172a). None: `source` gives them too.
    rows_source: Mutex<Option<DocSource>>,
    mode: Arc<dyn Fn() -> String + Send + Sync>,
    timers: Arc<dyn TimerHost>,
    clock: Arc<dyn Clock>,
    tracer: Tracer,
    sink: Mutex<Sink>,
    inner: Mutex<Inner>,
    /// OSC Feedback, which answers the sync address (`osc_feedback.handle_incoming`).
    feedback: Mutex<Weak<crate::osc_feedback::OscFeedback>>,
    /// The Run's thread: a Run started there gets each message's inputs part there
    /// (`input_thread.call(self._on_input, ...)`); None: everything on the caller.
    input: Mutex<Option<InputThread<Event>>>,
    /// Where a message's or an auto-release's events go when made (`Out::now`); None: the
    /// sink.
    sink_now: Mutex<Option<Deliver>>,
    /// The `incoming` subscribers (`OscRuntime().incoming.connect`), by id.
    incoming: Mutex<Vec<(u64, Incoming)>>,
    next_incoming: AtomicU64,
    /// Where an error to show goes (`showError`); None until the program sets it.
    notices: Mutex<Option<Arc<dyn NoticeHub>>>,
}

impl AppOscHost {
    /// `source`: OSC's module file; `mode`: the current mode's name; `timers`: where the
    /// auto-release waits (the input thread).
    pub fn new(
        source: DocSource,
        mode: Arc<dyn Fn() -> String + Send + Sync>,
        timers: Arc<dyn TimerHost>,
        tracer: Tracer,
    ) -> Arc<Self> {
        let clock = timers.clock();
        let host = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            source,
            rows_source: Mutex::new(None),
            mode,
            timers,
            clock,
            tracer,
            sink: Mutex::new(Sink::None),
            feedback: Mutex::new(Weak::new()),
            input: Mutex::new(None),
            sink_now: Mutex::new(None),
            incoming: Mutex::new(Vec::new()),
            next_incoming: AtomicU64::new(0),
            notices: Mutex::new(None),
            inner: Mutex::new(Inner {
                rows: OscRows::default(),
                settings: OscServerSettings::default(),
                uses_osc: false,
                state: State::default(),
            }),
        });
        host.reload();
        host
    }

    /// Reads OSC's module file again: the rows and the server settings.
    pub fn reload(&self) {
        let doc = (self.source)();
        let page = lock(&self.rows_source).clone();
        // The page gone (it can't be read any more): the file's rows.
        let rows = page
            .and_then(|read| read())
            .or_else(|| doc.clone())
            .as_ref()
            .map(OscRows::load)
            .unwrap_or_default();
        let settings = doc
            .as_ref()
            .and_then(|d| d.as_object())
            .map(|doc| {
                OscServerSettings::from_module(&gremlin_core::stores::ModuleFile {
                    doc: doc.clone(),
                })
            })
            .unwrap_or_default();
        let mut inner = lock(&self.inner);
        inner.rows = rows;
        inner.settings = settings;
    }

    /// Reads the inputs from what the OSC page holds from now on, not from the file on disk
    /// (the server settings still come from the file).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the Qt program (feature qt)")
    )]
    pub fn set_rows_source(&self, source: DocSource) {
        *lock(&self.rows_source) = Some(source);
        self.reload();
    }

    /// The hub an error to show goes to (`ui_signal.showError`, osc.py:755, 1026).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the Qt program (feature qt)")
    )]
    pub fn set_notices(&self, notices: Arc<dyn NoticeHub>) {
        *lock(&self.notices) = Some(notices);
    }

    /// The Run's thread, where a Run started on it applies each message's inputs
    /// (`OscRuntime._on_input`, 06 S100).
    pub fn set_input_thread(&self, input: InputThread<Event>) {
        *lock(&self.input) = Some(input);
    }

    /// Where the events a message or an auto-release makes go (the engine: the input
    /// thread's `deliver_now`, to the wiring at once there); unset, they go to the sink.
    /// A macro's play and Send Test always go to the sink (queued, `_playRequested`).
    pub fn set_sink_now(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) {
        *lock(&self.sink_now) = Some(deliver);
    }

    /// Where the events go (the engine's input thread).
    pub fn set_sink(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) {
        *lock(&self.sink) = Sink::Deliver(deliver);
    }

    /// Events are collected, not sent, until [`collect_end`](Self::collect_end): Stop runs
    /// them through the wiring itself.
    pub fn collect_begin(&self) {
        let mut sink = lock(&self.sink);
        if let Sink::Deliver(_) | Sink::None = &*sink {
            // The deliver function is kept by the engine; collecting needs none.
            *sink = Sink::Collect(Vec::new());
        }
    }

    /// The events collected since `collect_begin`; sending resumes through `deliver`.
    pub fn collect_end(&self, deliver: Arc<dyn Fn(Event) + Send + Sync>) -> Vec<Event> {
        let mut sink = lock(&self.sink);
        let events = match std::mem::replace(&mut *sink, Sink::Deliver(deliver)) {
            Sink::Collect(events) => events,
            _ => Vec::new(),
        };
        drop(sink);
        events
    }

    /// Inputs held now (the Stop line counts them).
    #[cfg(test)]
    pub fn held_count_now(&self) -> usize {
        OscHost::held_count(self)
    }

    /// Stop's first stage (`release_held`): every held button gets its release.
    pub fn release_held_events(&self) {
        OscHost::release_held(self);
    }

    /// The profile has a binding or Assign Hardware link on an OSC input
    /// (`osc.profile_uses_osc`), set when a Run starts.
    pub fn set_uses_osc(&self, uses: bool) {
        lock(&self.inner).uses_osc = uses;
    }

    /// Where a sync message goes (`osc_feedback.handle_incoming`).
    pub fn set_feedback(&self, feedback: &Arc<crate::osc_feedback::OscFeedback>) {
        *lock(&self.feedback) = Arc::downgrade(feedback);
    }

    /// A Feedback source's OSC input by uid, else the first row its address reaches
    /// (`osc_feedback._osc_row`): its name and the Run's last value, neutral before any
    /// (`_osc_input`); None when it's gone.
    pub fn feedback_input(&self, key: &str) -> Option<(String, InputValue)> {
        let inner = lock(&self.inner);
        let row = inner
            .rows
            .by_uid(key)
            .or_else(|| inner.rows.matches(key, &[]).into_iter().next())?;
        let value = if row.input_type == InputType::JoystickAxis {
            InputValue::Axis(inner.state.axes.get(&row.uid).copied().unwrap_or(0.0))
        } else {
            InputValue::Button(inner.state.buttons.get(&row.uid).copied().unwrap_or(false))
        };
        Some((row.name(), value))
    }

    /// The rows now.
    pub fn rows(&self) -> OscRows {
        lock(&self.inner).rows.clone()
    }

    /// Run start (`OscRuntime.start`): state a recording made without a Run doesn't carry
    /// into it.
    pub fn run_started(&self) {
        // OSC trace and log limits count anew (D-09-OSC-TRACE; `trace.osc_reset()`).
        self.tracer.osc_reset();
        let mut inner = lock(&self.inner);
        if !inner.state.running {
            inner.state.reset();
        }
        inner.state.running = true;
    }

    /// `OscState.axis(number)`: by the input's number now (a renumbered input keeps its uid).
    pub fn axis_by_number(&self, number: u32) -> f64 {
        let inner = lock(&self.inner);
        inner
            .rows
            .by_number(InputType::JoystickAxis, number)
            .and_then(|row| inner.state.axes.get(&row.uid).copied())
            .unwrap_or(0.0)
    }

    /// `OscState.button(number)`.
    pub fn button_by_number(&self, number: u32) -> bool {
        let inner = lock(&self.inner);
        inner
            .rows
            .by_number(InputType::JoystickButton, number)
            .and_then(|row| inner.state.buttons.get(&row.uid).copied())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use gremlin_core::osc::{norm_text, Norm};

    #[test]
    fn norm_text_reads_python_float() {
        assert_eq!(norm_text("1_0"), Norm::Num(10.0));
        assert_eq!(norm_text("\u{ff11}"), Norm::Num(1.0));
    }
}
