// SPDX-License-Identifier: GPL-3.0-only

//! The input listener's program side (LISTEN-TRAY; screen 25, Python
//! `rust_install._ListenerRelay` and `_SearchBackend.listen_start`): what the Record Inputs
//! prompt, the Keyboard page's Add Key and Search's Listen ask of the program.
//!
//! - [`ListenBus`]: the engine's event streams for listeners (`EventListener().joystick_event`
//!   and `keyboard_event`), emitted by the engine's pump and key path before any input
//!   module's gate;
//! - [`HighlightHolds`] (`shared_state.hold_input_highlighting` / `release_input_highlighting`):
//!   the named holds that keep input highlighting off, with the delayed release;
//! - [`ProgramSource`]: the listeners' [`ListenerSource`] over the bus, the holds and the
//!   engine's own-output check; [`install`] gives it to `gremlin_ui` before any QML loads;
//! - [`ProgramListen`]: Search's Listen (axis, button, hat and key, one input) as its
//!   [`ListenPort`].
//!
//! Search's Listen also hears OSC: while the OSC port is listening, `start` hooks the OSC
//! host's `incoming` stream ([`OscSource`]) and the first message's address goes to the
//! window (`search_model._on_osc`); RUST-LISTEN-OSC is closed.
//!
//! Open gap (page 14, section 10): RUST-LISTEN-MOUSE (the program has no mouse hook feed
//! yet: a listener for the mouse hears nothing).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::modules::UUID_OSC;
use gremlin_core::references::IdKey;
use gremlin_core::search_query::Labels;
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use gremlin_ui::backends::search::ListenPort;
use gremlin_ui::input_listener::relay::{self, Hear, InputListener, ListenerSource, Wants};
use gremlin_ui::input_listener::Heard;
use gremlin_ui::search_window::Heard as SearchHeard;

// ---- the streams ---------------------------------------------------------------------------

struct Connection {
    id: u64,
    wants: Wants,
    sink: Arc<dyn Hear>,
}

/// The engine's event streams as listeners see them. Emitting hands each connected sink the
/// event on the emitting thread; a sink may connect or disconnect while it is called.
#[derive(Default)]
pub(crate) struct ListenBus {
    next: AtomicU64,
    connections: Mutex<Vec<Connection>>,
}

/// Dropping it disconnects.
struct Guard {
    bus: Arc<ListenBus>,
    id: u64,
}

impl Drop for Guard {
    fn drop(&mut self) {
        lock(&self.bus.connections).retain(|c| c.id != self.id);
    }
}

impl ListenBus {
    /// Connects `sink` to the wanted streams (the keyboard always).
    pub(crate) fn connect(self: &Arc<Self>, wants: Wants, sink: Arc<dyn Hear>) -> Box<dyn Send> {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.connections).push(Connection { id, wants, sink });
        Box::new(Guard {
            bus: Arc::clone(self),
            id,
        })
    }

    fn sinks(&self, wanted: impl Fn(&Wants) -> bool) -> Vec<Arc<dyn Hear>> {
        lock(&self.connections)
            .iter()
            .filter(|c| wanted(&c.wants))
            .map(|c| Arc::clone(&c.sink))
            .collect()
    }

    /// `joystick_event.emit`.
    pub(crate) fn joystick(&self, event: &Event) {
        for sink in self.sinks(|w| w.joystick) {
            sink.joystick(event);
        }
    }

    /// `keyboard_event.emit`.
    pub(crate) fn keyboard(&self, event: &Event) {
        for sink in self.sinks(|_| true) {
            sink.keyboard(event);
        }
    }

    /// `mouse_event.emit`.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "no mouse hook feed yet (RUST-LISTEN-MOUSE)")
    )]
    pub(crate) fn mouse(&self, event: &Event) {
        for sink in self.sinks(|w| w.mouse) {
            sink.mouse(event);
        }
    }
}

// ---- input highlighting -------------------------------------------------------------------

/// What the listeners ask of input highlighting.
pub(crate) trait Highlight: Send + Sync {
    /// `shared_state.hold_input_highlighting(holder)`.
    fn hold(&self, holder: &str);
    /// `shared_state.release_input_highlighting(holder, delay)`.
    fn release(&self, holder: &str, delay: Duration);
}

/// The named holds on input highlighting (`shared_state`): highlighting returns only when no
/// one holds it.
pub(crate) struct HighlightHolds {
    clock: Arc<dyn Clock>,
    state: Arc<Mutex<Holds>>,
}

#[derive(Default)]
struct Holds {
    holders: Vec<String>,
    /// The pending delayed release of each holder.
    timers: HashMap<String, TimerHandle>,
}

impl HighlightHolds {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            state: Arc::default(),
        }
    }

    /// `suspend_input_highlighting()`: whether anyone holds it now.
    pub(crate) fn suspended(&self) -> bool {
        !lock(&self.state).holders.is_empty()
    }
}

impl Highlight for HighlightHolds {
    fn hold(&self, holder: &str) {
        let mut state = lock(&self.state);
        if let Some(timer) = state.timers.remove(holder) {
            timer.cancel();
        }
        if !state.holders.iter().any(|h| h == holder) {
            state.holders.push(holder.to_owned());
        }
    }

    fn release(&self, holder: &str, delay: Duration) {
        let mut state = lock(&self.state);
        if let Some(timer) = state.timers.remove(holder) {
            timer.cancel();
        }
        if delay.is_zero() || !state.holders.iter().any(|h| h == holder) {
            state.holders.retain(|h| h != holder);
            return;
        }
        let (shared, name) = (Arc::clone(&self.state), holder.to_owned());
        let timer = self.clock.call_after(
            "input highlighting",
            delay,
            Box::new(move || {
                let mut state = lock(&shared);
                // Not if a newer hold or release replaced this one.
                if state.timers.remove(&name).is_some() {
                    state.holders.retain(|h| *h != name);
                }
            }),
        );
        state.timers.insert(holder.to_owned(), timer);
    }
}

// ---- the source ----------------------------------------------------------------------------

/// What the listeners read of the program, for [`ProgramSource`].
pub(crate) trait Program: Send + Sync {
    /// `util._is_output_device(guid)`.
    fn is_output_device(&self, guid: &str) -> bool;
}

impl Program for crate::test_mode::Engine {
    fn is_output_device(&self, guid: &str) -> bool {
        crate::test_mode::Engine::is_output_device(self, guid)
    }
}

/// The listeners' [`ListenerSource`] over the engine's streams.
pub(crate) struct ProgramSource {
    bus: Arc<ListenBus>,
    highlight: Arc<dyn Highlight>,
    program: Arc<dyn Program>,
}

impl ProgramSource {
    pub(crate) fn new(
        bus: Arc<ListenBus>,
        highlight: Arc<dyn Highlight>,
        program: Arc<dyn Program>,
    ) -> Self {
        Self {
            bus,
            highlight,
            program,
        }
    }
}

impl ListenerSource for ProgramSource {
    fn connect(&self, wants: Wants, sink: Arc<dyn Hear>) -> Box<dyn Send> {
        self.bus.connect(wants, sink)
    }

    fn mouse_hook_acquire(&self) {
        // RUST-LISTEN-MOUSE: the program has no shared mouse hook feed yet.
        log::debug!(target: "system", "input listener: no mouse hook in the Rust program yet");
    }

    fn mouse_hook_release(&self) {}

    fn hold_highlight(&self, holder: &str) {
        self.highlight.hold(holder);
    }

    fn release_highlight(&self, holder: &str, delay: Duration) {
        self.highlight.release(holder, delay);
    }

    fn is_output_device(&self, guid: &str) -> bool {
        self.program.is_output_device(guid)
    }
}

/// What [`install`] gave the program: the one set of input highlighting holds and the engine
/// (MAIN-RUN: the main window's Run and highlight read them, so the shell passes nothing more).
struct Kept {
    holds: Arc<HighlightHolds>,
    engine: std::sync::Weak<crate::test_mode::Engine>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

/// The program's one set of input highlighting holds (`shared_state`), once [`install`] ran.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "read by the main window (feature qt)")
)]
pub(crate) fn program_holds() -> Option<Arc<HighlightHolds>> {
    lock(&KEPT).as_ref().map(|k| Arc::clone(&k.holds))
}

/// The engine [`install`] made the listeners over, while it lives.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "read by the main window (feature qt)")
)]
pub(crate) fn program_engine() -> Option<Arc<crate::test_mode::Engine>> {
    lock(&KEPT).as_ref().and_then(|k| k.engine.upgrade())
}

/// Gives every listener the program's streams (before any QML loads); replaces an earlier one.
pub(crate) fn install(
    engine: &Arc<crate::test_mode::Engine>,
    highlight: Arc<HighlightHolds>,
    clock: Arc<dyn Clock>,
) {
    *lock(&KEPT) = Some(Kept {
        holds: Arc::clone(&highlight),
        engine: Arc::downgrade(engine),
    });
    let source = ProgramSource::new(
        engine.listen_bus(),
        highlight,
        Arc::clone(engine) as Arc<dyn Program>,
    );
    relay::install(Arc::new(source), clock);
}

// ---- Search's Listen -----------------------------------------------------------------------

/// Where Search's Listen reports what it heard.
pub(crate) type Heard1 = Arc<dyn Fn(Vec<SearchHeard>) + Send + Sync>;

/// The program's words for a heard input: `common.input_to_ui_string` (the key's name needs the
/// layout) and `pairing.device_label`.
pub(crate) trait Words: Send + Sync {
    fn input_label(&self, input_type: InputType, id: &IdKey) -> Option<String>;
    fn device_label(&self, guid: &str) -> String;
}

/// Where Search's Listen reports an OSC message's address.
pub(crate) type HeardOsc = Arc<dyn Fn(&str) + Send + Sync>;

/// OSC as Search's Listen sees it (`OscRuntime().listenInfo()` and `.incoming`).
pub(crate) trait OscSource: Send + Sync {
    /// The OSC port is listening (`listenInfo().state == "listening"`).
    fn listening(&self) -> bool;
    /// Hears every packet's address until the returned guard is dropped
    /// (`incoming.connect` / `disconnect`).
    fn hook(&self, heard: HeardOsc) -> Box<dyn Send>;
}

/// The program's OSC: the manager's port state and the host's `incoming` stream.
pub(crate) struct ProgramOsc {
    pub(crate) host: Arc<crate::osc_host::AppOscHost>,
    pub(crate) manager: gremlin_os_win::osc_manager::OscManager,
}

impl OscSource for ProgramOsc {
    fn listening(&self) -> bool {
        self.manager.listen_info().state == gremlin_os_win::osc_manager::ListenState::Listening
    }

    fn hook(&self, heard: HeardOsc) -> Box<dyn Send> {
        Box::new(
            self.host
                .subscribe_incoming(Arc::new(move |address, _args, _peer| heard(address))),
        )
    }
}

/// Search's Listen (`_SearchBackend.listen_start` / `listen_stop`): a listener for sticks'
/// axes, buttons and hats and keys, one input, and OSC while its port listens; what it hears
/// goes to the window as (is a key, the input's text, the device's label) or an address.
pub(crate) struct ProgramListen {
    words: Arc<dyn Words>,
    report: Heard1,
    osc: Arc<dyn OscSource>,
    osc_report: HeardOsc,
    listener: Mutex<Option<Arc<InputListener>>>,
    /// The `incoming` hook while Listen is open (`_osc_hooked`).
    osc_hook: Mutex<Option<Box<dyn Send>>>,
}

impl ProgramListen {
    pub(crate) fn new(
        words: Arc<dyn Words>,
        report: Heard1,
        osc: Arc<dyn OscSource>,
        osc_report: HeardOsc,
    ) -> Self {
        Self {
            words,
            report,
            osc,
            osc_report,
            listener: Mutex::new(None),
            osc_hook: Mutex::new(None),
        }
    }

    /// `_on_listened`: the first input only.
    fn heard(words: &dyn Words, inputs: &[Heard]) -> Vec<SearchHeard> {
        inputs
            .iter()
            .take(1)
            .map(|input| {
                let kind = InputType::from_name(&input.event_type).unwrap_or(InputType::Invalid);
                let id = match (kind, input.identifier.as_slice()) {
                    (InputType::Keyboard, [scan, extended, ..]) => {
                        IdKey::Key(*scan, *extended != 0)
                    }
                    (_, [n, ..]) => IdKey::Num(*n),
                    _ => IdKey::Text(String::new()),
                };
                let label = words
                    .input_label(kind, &id)
                    .unwrap_or_else(|| id.to_string());
                let is_key = kind == InputType::Keyboard;
                SearchHeard {
                    is_key,
                    label,
                    device: if is_key {
                        String::new()
                    } else {
                        words.device_label(&input.guid)
                    },
                }
            })
            .collect()
    }

    fn listener(&self) -> Option<Arc<InputListener>> {
        let mut slot = lock(&self.listener);
        if slot.is_none() {
            let (words, report) = (Arc::clone(&self.words), Arc::clone(&self.report));
            let made = relay::make(Arc::new(move |inputs: Vec<Heard>| {
                report(Self::heard(words.as_ref(), &inputs));
            }))?;
            let types = ["axis", "button", "hat", "key"].map(str::to_owned);
            let _ = made.set_event_types(&types);
            made.set_multiple_inputs(false);
            *slot = Some(made);
        }
        slot.clone()
    }
}

impl ListenPort for ProgramListen {
    fn start(&self) -> bool {
        match self.listener() {
            Some(listener) => {
                listener.set_enabled(true);
            }
            None => log::error!(target: "system", "Search: no input listener installed"),
        }
        // `runtime.incoming.connect(self._on_osc)`, only while OSC is listening.
        if !self.osc.listening() {
            return false;
        }
        let report = Arc::clone(&self.osc_report);
        let hook = self.osc.hook(Arc::new(move |address| {
            // `if self._listening and address`.
            if !address.is_empty() {
                report(address);
            }
        }));
        *lock(&self.osc_hook) = Some(hook);
        true
    }

    fn stop(&self, unhook_osc: bool) {
        if let Some(listener) = lock(&self.listener).clone() {
            listener.set_enabled(false);
        }
        if unhook_osc {
            // `incoming.disconnect(self._on_osc)`.
            lock(&self.osc_hook).take();
        }
    }
}

/// The words over the program's facts and labels (Search's labels already know the devices).
pub(crate) struct ProgramWords<F, L> {
    pub(crate) facts: Arc<F>,
    pub(crate) labels: Arc<L>,
}

impl<F, L> Words for ProgramWords<F, L>
where
    F: gremlin_core::health::Facts + Send + Sync,
    L: Labels + Send + Sync,
{
    fn input_label(&self, input_type: InputType, id: &IdKey) -> Option<String> {
        gremlin_core::references::input_to_ui_string(self.facts.as_ref(), input_type, id)
    }

    fn device_label(&self, guid: &str) -> String {
        // `pairing.device_label`: a built-in's own name, else the shown name, else the id.
        for (id, name) in [
            (UUID_KEYBOARD, "Keyboard"),
            (UUID_OSC, "OSC"),
            (UUID_LOGICAL_DEVICE, "Logical Device"),
        ] {
            if gremlin_core::event::normalize_guid(id) == gremlin_core::event::normalize_guid(guid)
            {
                return name.to_owned();
            }
        }
        self.labels
            .device_name(&serde_json::Value::String(guid.to_owned()))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| guid.to_owned())
    }
}

#[cfg(test)]
mod tests;
