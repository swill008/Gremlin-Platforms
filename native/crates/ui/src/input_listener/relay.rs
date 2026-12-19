// SPDX-License-Identifier: GPL-3.0-only

//! The input listener over the program's events (screen 25; Python
//! `rust_install._ListenerRelay` with `InputListenerModel`): the rules of
//! [`super::ListenerRules`] plus the stateful input-thread filters, the Esc hold timer and
//! the connections to the program's event streams. No Qt, no Python: the Record Inputs
//! model (`input_listener_model.rs`) and Search's Listen share it.
//!
//! The program gives [`ListenerSource`]: its event streams, input highlighting, the shared
//! mouse hook and "is this device one of the program's own outputs". Events arrive on the
//! program's input threads; each is handled under the listener's own lock and what it ends
//! with is handed to `done` after the lock is let go, so `done` may post to the Qt thread.
//!
//! Differences from the Python relay: events are handled on the thread the program
//! delivers them on (Python queued them to the Qt thread); the Esc timer runs on the
//! program clock's timer thread (Python's was a main-thread timer).

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, UUID_LOGICAL_DEVICE, UUID_VIRTUAL,
};
use gremlin_core::output::MouseButton;
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;

use super::significance::{self, Significance};
use super::{Effect, Heard, ListenerRules};

/// How long input highlighting stays held after listening ends (`util.LISTEN_RELEASE_DELAY`).
pub const RELEASE_DELAY: Duration = Duration::from_secs(2);
/// How long Esc must be held to cancel listening.
pub const ABORT_AFTER: Duration = Duration::from_secs(1);
/// The abort timer's name (`threads.main_timer("input listening abort", ...)`).
pub const ABORT_TIMER: &str = "input listening abort";
/// Esc: scan code 1, not extended (`keyboard.key_from_name("esc")`).
const ESC_SCAN_CODE: u32 = 1;

/// Which streams a listener asks for; the keyboard is always listened to (Esc aborts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wants {
    pub joystick: bool,
    pub mouse: bool,
}

/// What a connected listener hears (the program's streams call these, on its threads).
pub trait Hear: Send + Sync {
    fn joystick(&self, event: &Event);
    fn keyboard(&self, event: &Event);
    fn mouse(&self, event: &Event);
}

/// What the program gives the listener.
pub trait ListenerSource: Send + Sync {
    /// Connects `sink` to the wanted streams (the keyboard always). Dropping the returned
    /// guard disconnects. Called with the listener's lock held, so a stream must not call
    /// `sink` while it is being connected.
    fn connect(&self, wants: Wants, sink: Arc<dyn Hear>) -> Box<dyn Send>;
    /// `windows_event_hook.MouseHook().acquire()` / `.release()` (called around the
    /// connection when the mouse is listened to).
    fn mouse_hook_acquire(&self);
    fn mouse_hook_release(&self);
    /// While `on`, no mouse event reaches any listener or the Macro recorder (counted: one
    /// call with `true` per call with `false`). A click on a listener's own Cancel button is
    /// itself a mouse event, and the hook hears its press before the button does.
    fn mute_mouse(&self, on: bool);
    /// `shared_state.hold_input_highlighting(holder)`.
    fn hold_highlight(&self, holder: &str);
    /// `shared_state.release_input_highlighting(holder, delay)`.
    fn release_highlight(&self, holder: &str, delay: Duration);
    /// `util._is_output_device(guid)`: a vJoy device the profile writes to, or one of the
    /// program's own Xbox pads.
    fn is_output_device(&self, guid: &str) -> bool;
}

/// What the program installs for every listener it makes: its streams and its clock.
type Installed = (Arc<dyn ListenerSource>, Arc<dyn Clock>);
static PROGRAM: std::sync::RwLock<Option<Installed>> = std::sync::RwLock::new(None);

/// Installs the program's side of the listeners (before any QML loads); replaces an earlier
/// one.
pub fn install(source: Arc<dyn ListenerSource>, clock: Arc<dyn Clock>) {
    *PROGRAM
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((source, clock));
}

/// A new listener over what [`install`] gave; `None` before it.
pub fn make(done: Done) -> Option<Arc<InputListener>> {
    let (source, clock) = PROGRAM
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()?;
    Some(InputListener::with_significance(
        source,
        clock,
        significance::program(),
        done,
    ))
}

/// What listening ended with (`listeningTerminated`): each input once, or none after Esc held.
pub type Done = Arc<dyn Fn(Vec<Heard>) + Send + Sync>;

#[derive(Default)]
struct State {
    rules: ListenerRules,
    /// The listened types as `set_event_types` kept them.
    types: Vec<InputType>,
    listening: bool,
    mouse_hooked: bool,
    /// This listener holds [`ListenerSource::mute_mouse`] (the pointer is on its Cancel button).
    mouse_muted: bool,
    connection: Option<Box<dyn Send>>,
    abort: Option<TimerHandle>,
}

/// One input listener.
pub struct InputListener {
    me: Weak<InputListener>,
    source: Arc<dyn ListenerSource>,
    clock: Arc<dyn Clock>,
    /// `JoystickInputSignificant` (the program's one, shared with the main window's highlight).
    significance: Arc<Significance>,
    done: Done,
    /// The name of its hold on input highlighting (`listen-N`).
    holder: String,
    state: Mutex<State>,
}

/// `listen-N` for the Nth listener of the program (`util._holder_ids`).
fn next_holder() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("listen-{}", NEXT.fetch_add(1, Ordering::SeqCst))
}

impl Drop for InputListener {
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        Self::mute(&*self.source, &mut state, false);
    }
}

/// What the rules are told of one event.
enum Kind {
    Button { pressed: bool },
    Single,
    Key { pressed: bool, esc: bool },
}

impl InputListener {
    /// A listener with its own significance record (tests, standalone use); the program's
    /// listeners come from [`make`] and share the program's one.
    pub fn new(source: Arc<dyn ListenerSource>, clock: Arc<dyn Clock>, done: Done) -> Arc<Self> {
        Self::with_significance(source, clock, Arc::default(), done)
    }

    pub fn with_significance(
        source: Arc<dyn ListenerSource>,
        clock: Arc<dyn Clock>,
        significance: Arc<Significance>,
        done: Done,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            source,
            clock,
            significance,
            done,
            holder: next_holder(),
            state: Mutex::new(State::default()),
        })
    }

    /// The name of this listener's hold on input highlighting.
    pub fn holder(&self) -> &str {
        &self.holder
    }

    /// The listened types, sorted by name.
    pub fn event_types(&self) -> Vec<String> {
        lock(&self.state).rules.event_types().to_vec()
    }

    /// `eventTypes = names`: `Err` is Python's error text for a name it does not know;
    /// `Ok(changed)`.
    pub fn set_event_types(&self, names: &[String]) -> Result<bool, String> {
        let mut state = lock(&self.state);
        let changed = state.rules.set_event_types(names)?;
        if changed {
            state.types = state
                .rules
                .event_types()
                .iter()
                .filter_map(|n| InputType::from_name(n).ok())
                .collect();
        }
        Ok(changed)
    }

    pub fn multiple_inputs(&self) -> bool {
        lock(&self.state).rules.multiple_inputs()
    }

    /// True when it changed.
    pub fn set_multiple_inputs(&self, value: bool) -> bool {
        lock(&self.state).rules.set_multiple_inputs(value)
    }

    pub fn enabled(&self) -> bool {
        lock(&self.state).rules.enabled()
    }

    /// How many inputs were received (what `currentInput` counts).
    pub fn input_count(&self) -> usize {
        lock(&self.state).rules.inputs().len()
    }

    /// `enabled = on`: true when it changed.
    pub fn set_enabled(&self, on: bool) -> bool {
        let (changed, done) = {
            let mut state = lock(&self.state);
            let outcome = state.rules.set_enabled(on);
            if !outcome.changed {
                return false;
            }
            (true, self.run(&mut state, outcome.effects))
        };
        self.finish(done);
        changed
    }

    /// The pointer came onto or left the listener's Cancel button: while it is on, the program's
    /// mouse stream is held back, so that button's press and release are never recorded.
    pub fn set_pointer_on_cancel(&self, on: bool) {
        let mut state = lock(&self.state);
        Self::mute(&*self.source, &mut state, on);
    }

    fn mute(source: &dyn ListenerSource, state: &mut State, on: bool) {
        if state.mouse_muted != on {
            state.mouse_muted = on;
            source.mute_mouse(on);
        }
    }

    /// Carries out the rules' effects in order; the inputs of a `Terminated` come back for
    /// [`Self::finish`] (called once the lock is let go).
    fn run(&self, state: &mut State, effects: Vec<Effect>) -> Option<Vec<Heard>> {
        let mut terminated = None;
        for effect in effects {
            match effect {
                Effect::Hold => self.source.hold_highlight(&self.holder),
                Effect::Connect => self.connect(state),
                Effect::CancelAbort => Self::cancel_abort(state),
                Effect::Disconnect => self.disconnect(state),
                Effect::Release => self.source.release_highlight(&self.holder, RELEASE_DELAY),
                Effect::Terminated(inputs) => terminated = Some(inputs),
            }
        }
        terminated
    }

    fn finish(&self, terminated: Option<Vec<Heard>>) {
        if let Some(inputs) = terminated {
            (self.done)(inputs);
        }
    }

    fn cancel_abort(state: &mut State) {
        if let Some(timer) = state.abort.take() {
            timer.cancel();
        }
    }

    /// `connect_listeners`.
    fn connect(&self, state: &mut State) {
        state.listening = true;
        let wants = Wants {
            joystick: state.types.iter().any(|t| {
                matches!(
                    t,
                    InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
                )
            }),
            mouse: state.types.contains(&InputType::Mouse),
        };
        if wants.mouse {
            self.source.mouse_hook_acquire();
            state.mouse_hooked = true;
        }
        let sink: Arc<dyn Hear> = Arc::new(Sink(self.me.clone()));
        state.connection = Some(self.source.connect(wants, sink));
    }

    /// `disconnect_listeners`: nothing when not listening.
    fn disconnect(&self, state: &mut State) {
        if !state.listening {
            return;
        }
        state.listening = false;
        state.connection = None;
        // Never leave the mouse held back once listening is over.
        Self::mute(&*self.source, state, false);
        // Let go of the shared mouse hook; macro Record may still use it.
        if state.mouse_hooked {
            state.mouse_hooked = false;
            self.source.mouse_hook_release();
        }
    }

    /// The Esc timer ran out: stops all listening, no inputs.
    fn abort(&self) {
        let done = {
            let mut state = lock(&self.state);
            state.abort = None;
            self.disconnect(&mut state);
            let effects = state.rules.aborted();
            self.run(&mut state, effects)
        };
        self.finish(done);
    }

    /// Passes one event that got through the filters to the rules.
    fn send(&self, event: &Event, kind: &Kind) {
        let heard = heard_of(event);
        let done = {
            let mut state = lock(&self.state);
            // A late event after the connection went (Python's queued ones got through).
            if !state.listening {
                return;
            }
            let effects = match *kind {
                Kind::Button { pressed } => state.rules.button(heard, pressed),
                Kind::Single => state.rules.single(heard),
                Kind::Key { pressed, esc } => state.rules.key(heard, pressed, esc),
            };
            self.run(&mut state, effects)
        };
        self.finish(done);
    }

    fn on_joystick(&self, event: &Event) {
        // Ignore events from non-physical devices and ones the program made (macro steps,
        // refresh axes, Hat as Buttons: GL-244).
        if event.synthetic
            || event.device_guid == UUID_LOGICAL_DEVICE
            || event.device_guid == UUID_VIRTUAL
        {
            return;
        }
        {
            let state = lock(&self.state);
            if !state.listening || !state.types.contains(&event.event_type) {
                return;
            }
        }
        // Nor the program's own outputs: while a profile runs, a press comes back from vJoy
        // or the Xbox pad too (02 S63, G22).
        if self.source.is_output_device(&event.device_guid) {
            return;
        }
        // Ensure input highlighting is turned off, even if input request dialogs are
        // spawned in quick succession.
        self.source.hold_highlight(&self.holder);
        match (event.event_type, event.value) {
            (InputType::JoystickButton, InputValue::Button(pressed)) => {
                self.send(event, &Kind::Button { pressed });
            }
            (InputType::JoystickAxis, _) => {
                if self
                    .significance
                    .should_process(event, self.clock.monotonic())
                {
                    self.send(event, &Kind::Single);
                }
            }
            (InputType::JoystickHat, InputValue::Hat(direction))
                if direction != HatDirection::Center =>
            {
                self.send(event, &Kind::Single);
            }
            _ => {}
        }
    }

    fn on_keyboard(&self, event: &Event) {
        let pressed = event.is_pressed().unwrap_or(false);
        let esc = matches!(
            event.identifier,
            InputId::Key { scan_code, extended: false } if scan_code == ESC_SCAN_CODE
        );
        if esc {
            // Only a 1 s hold cancels; letting go sooner is no cancel, also when keys are not
            // being listened for (decision D-02-Q9).
            let mut state = lock(&self.state);
            if pressed {
                if !state.abort.as_ref().is_some_and(TimerHandle::is_alive) {
                    let me = self.me.clone();
                    state.abort = Some(self.clock.call_after(
                        ABORT_TIMER,
                        ABORT_AFTER,
                        Box::new(move || {
                            if let Some(listener) = me.upgrade() {
                                listener.abort();
                            }
                        }),
                    ));
                }
            } else {
                Self::cancel_abort(&mut state);
            }
        }
        self.send(event, &Kind::Key { pressed, esc });
    }

    fn on_mouse(&self, event: &Event) {
        {
            let state = lock(&self.state);
            if !state.listening || !state.types.contains(&event.event_type) {
                return;
            }
        }
        let wheel = matches!(
            event.identifier,
            InputId::Index(n) if n == MouseButton::WheelUp as u32 || n == MouseButton::WheelDown as u32
        );
        if wheel {
            self.send(event, &Kind::Single);
        } else {
            self.send(
                event,
                &Kind::Button {
                    pressed: event.is_pressed().unwrap_or(false),
                },
            );
        }
    }
}

/// One event as the plain map QML gets it: the device's text, the type's name and the
/// identifier (a key's scan code and extended flag, or the input's number).
pub fn heard_of(event: &Event) -> Heard {
    let identifier = match event.identifier {
        InputId::Index(i) => vec![i64::from(i)],
        InputId::Key {
            scan_code,
            extended,
        } => vec![i64::from(scan_code), i64::from(extended)],
    };
    let direction = match event.value {
        InputValue::Hat(d) if d != HatDirection::Center => Some(d.name().to_owned()),
        _ => None,
    };
    Heard {
        guid: event.device_guid.clone(),
        event_type: event.event_type.name().to_owned(),
        identifier,
        direction,
    }
}

/// The connection's sink: weak, so a dropped listener hears nothing.
struct Sink(Weak<InputListener>);

impl Hear for Sink {
    fn joystick(&self, event: &Event) {
        if let Some(listener) = self.0.upgrade() {
            listener.on_joystick(event);
        }
    }

    fn keyboard(&self, event: &Event) {
        if let Some(listener) = self.0.upgrade() {
            listener.on_keyboard(event);
        }
    }

    fn mouse(&self, event: &Event) {
        if let Some(listener) = self.0.upgrade() {
            listener.on_mouse(event);
        }
    }
}

#[cfg(test)]
mod tests;
