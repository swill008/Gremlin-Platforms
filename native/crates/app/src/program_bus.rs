// SPDX-License-Identifier: GPL-3.0-only

//! The program's one bus for the four `EventListener` signals (HOOKS, page 14; Python
//! `event_handler.EventListener.joystick_event / keyboard_event / mouse_event /
//! virtual_event`). Python has one emitter for all four; this is its one fan-out, so the
//! input listener (Record Inputs, Search's Listen), the Macro recorder, Response Curve's live
//! dot and the highlight feed all connect here and cannot drift apart.
//!
//! - The engine emits `joystick` for every hardware event BEFORE any input module's gate
//!   (the driver callback did in Python) and `keyboard` for every key before the gate.
//! - `mouse` is emitted by the mouse hook's pump (HOOK-B) through
//!   [`ProgramBus::emit_mouse_hook`]: an event whose button Python does not name is dropped.
//! - `virtual` is reserved for Run's virtual buttons: nothing emits it yet and no editor
//!   connects to it (the recorder does not listen to virtual buttons).
//!
//! Emitting hands each connected sink the event on the emitting thread, none of the bus's
//! locks held, so a sink may connect or disconnect while it is called. Dropping a [`Guard`]
//! disconnects (a disconnect that finds nothing is ignored, as Python ignores it).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::event::{Event, InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::sync::lock;
use gremlin_os_win::event_hook::MouseEvent;
use gremlin_ui::input_listener::relay::{Hear, Wants};

/// The four signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Joystick,
    Keyboard,
    Mouse,
    Virtual,
}

impl Kind {
    /// The signal's name as the editors ask for it (`<kind>_event`); None for an unknown one.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Macro recorder asks by name (feature qt)")
    )]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "joystick" => Some(Self::Joystick),
            "keyboard" => Some(Self::Keyboard),
            "mouse" => Some(Self::Mouse),
            "virtual" => Some(Self::Virtual),
            _ => None,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Takes each event of one stream (any thread).
pub(crate) type EventSink = Arc<dyn Fn(&Event) + Send + Sync>;

/// What a connection hears: the stream the event came on, and the event.
type Tap = Arc<dyn Fn(Kind, &Event) + Send + Sync>;

struct Connection {
    id: u64,
    /// The streams heard, by [`Kind`] index.
    kinds: [bool; 4],
    tap: Tap,
}

/// The bus.
#[derive(Default)]
pub(crate) struct ProgramBus {
    next: AtomicU64,
    connections: Mutex<Vec<Connection>>,
}

/// Dropping it disconnects.
pub(crate) struct Guard {
    bus: Arc<ProgramBus>,
    id: u64,
}

impl Drop for Guard {
    fn drop(&mut self) {
        lock(&self.bus.connections).retain(|c| c.id != self.id);
    }
}

impl ProgramBus {
    pub(crate) fn new() -> Arc<Self> {
        Arc::default()
    }

    fn add(self: &Arc<Self>, kinds: [bool; 4], tap: Tap) -> Guard {
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.connections).push(Connection { id, kinds, tap });
        Guard {
            bus: Arc::clone(self),
            id,
        }
    }

    /// A listener's connection (`InputListenerModel._connect_listeners`): the wanted streams
    /// (the keyboard always), each to its method of `sink`. Virtual buttons are never heard.
    pub(crate) fn connect(self: &Arc<Self>, wants: Wants, sink: Arc<dyn Hear>) -> Guard {
        let kinds = [wants.joystick, true, wants.mouse, false];
        self.add(
            kinds,
            Arc::new(move |kind, event| match kind {
                Kind::Joystick => sink.joystick(event),
                Kind::Keyboard => sink.keyboard(event),
                Kind::Mouse => sink.mouse(event),
                Kind::Virtual => {}
            }),
        )
    }

    /// One stream to one sink (`EventListener().<kind>_event.connect(sink)`).
    pub(crate) fn connect_kind(self: &Arc<Self>, kind: Kind, sink: EventSink) -> Guard {
        let mut kinds = [false; 4];
        kinds[kind.index()] = true;
        self.add(kinds, Arc::new(move |_, event| sink(event)))
    }

    fn emit(&self, kind: Kind, event: &Event) {
        let taps: Vec<Tap> = lock(&self.connections)
            .iter()
            .filter(|c| c.kinds[kind.index()])
            .map(|c| Arc::clone(&c.tap))
            .collect();
        for tap in taps {
            tap(kind, event);
        }
    }

    /// `joystick_event.emit`.
    pub(crate) fn emit_joystick(&self, event: &Event) {
        self.emit(Kind::Joystick, event);
    }

    /// `keyboard_event.emit`.
    pub(crate) fn emit_keyboard(&self, event: &Event) {
        self.emit(Kind::Keyboard, event);
    }

    /// `mouse_event.emit`.
    // TEMP (TMP-921): removed at the hook feeds' `HookHost` (HOOK-B), which emits the mouse
    // hook's events here.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "no mouse hook pump yet (TMP-921)")
    )]
    pub(crate) fn emit_mouse(&self, event: &Event) {
        self.emit(Kind::Mouse, event);
    }

    /// `virtual_event.emit`.
    // TEMP (TMP-922): removed at J3, when Run's virtual buttons emit here.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "nothing emits virtual buttons yet (TMP-922)")
    )]
    pub(crate) fn emit_virtual(&self, event: &Event) {
        self.emit(Kind::Virtual, event);
    }

    /// One mouse hook event as `EventListener._mouse_handler` emits it; a button Python does
    /// not name (an extra button, a wheel step it has no name for) is dropped.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "no mouse hook pump yet (TMP-921)")
    )]
    pub(crate) fn emit_mouse_hook(&self, hook: &MouseEvent) {
        if let Some(event) = mouse_event(hook) {
            self.emit_mouse(&event);
        }
    }
}

/// `_mouse_handler`'s event: the keyboard's device id, the button as identifier. None for an
/// unknown button.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "no mouse hook pump yet (TMP-921)")
)]
pub(crate) fn mouse_event(hook: &MouseEvent) -> Option<Event> {
    let button = hook.button?;
    Some(Event::new(
        InputType::Mouse,
        InputId::Index(button as u32),
        UUID_KEYBOARD,
        InputValue::Button(hook.is_pressed),
    ))
}

static PROGRAM: OnceLock<Arc<ProgramBus>> = OnceLock::new();

/// Keeps the program's bus (once): the shell gives the engine's.
// TEMP (TMP-923): removed at J3, when the shell calls it (HOOK-B and later read it).
#[cfg_attr(not(test), allow(dead_code, reason = "the shell's call (J3, TMP-923)"))]
pub(crate) fn set_program_bus(bus: Arc<ProgramBus>) {
    // A test's bus is never the process's: other tests read `program_bus()` for none.
    #[cfg(not(test))]
    let _ = PROGRAM.set(bus);
    #[cfg(test)]
    drop(bus);
}

/// The program's bus; `None` before the shell kept it.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "read by the hook feeds (TMP-923)")
)]
pub(crate) fn program_bus() -> Option<Arc<ProgramBus>> {
    PROGRAM.get().cloned()
}

#[cfg(test)]
mod tests;
