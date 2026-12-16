// SPDX-License-Identifier: GPL-3.0-only

//! The program's one bus for the `EventListener` signals (HOOKS, page 14; Python
//! `event_handler.EventListener.joystick_event / keyboard_event / mouse_event /
//! virtual_event`). Python has one emitter for all four; this is its one fan-out, so the
//! input listener (Record Inputs, Search's Listen), the Macro recorder, Response Curve's live
//! dot and the highlight feed all connect here and cannot drift apart.
//!
//! - The engine emits `joystick` for every hardware event BEFORE any input module's gate
//!   (the driver callback did in Python) and `keyboard` for every key before the gate.
//! - `mouse` is emitted by the mouse hook's pump (HOOK-B) through
//!   [`mouse_event`]: an event whose button Python does not name is dropped.
//! - Run's virtual buttons (`virtual_event`) are not on the bus: the engine feeds them back
//!   to itself (`CallbackKind::Virtual`), and Python's one subscriber was Run's own handler.
//!
//! Emitting hands each connected sink the event on the emitting thread, none of the bus's
//! locks held, so a sink may connect or disconnect while it is called. Dropping a [`Guard`]
//! disconnects (a disconnect that finds nothing is ignored, as Python ignores it).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::event::{Event, InputId, InputType, InputValue, UUID_KEYBOARD};
use gremlin_core::sync::lock;
use gremlin_os_win::event_hook::MouseEvent;
use gremlin_ui::input_listener::relay::{Hear, Wants};

/// The three signals the bus carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Joystick,
    Keyboard,
    Mouse,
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
    kinds: [bool; 3],
    tap: Tap,
}

/// The bus.
#[derive(Default)]
pub(crate) struct ProgramBus {
    next: AtomicU64,
    /// How many holders keep the mouse stream back (a click on a listener's Cancel button).
    mouse_muted: AtomicU32,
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

    fn add(self: &Arc<Self>, kinds: [bool; 3], tap: Tap) -> Guard {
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
        let kinds = [wants.joystick, true, wants.mouse];
        self.add(
            kinds,
            Arc::new(move |kind, event| match kind {
                Kind::Joystick => sink.joystick(event),
                Kind::Keyboard => sink.keyboard(event),
                Kind::Mouse => sink.mouse(event),
            }),
        )
    }

    /// One stream to one sink (`EventListener().<kind>_event.connect(sink)`).
    pub(crate) fn connect_kind(self: &Arc<Self>, kind: Kind, sink: EventSink) -> Guard {
        let mut kinds = [false; 3];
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

    /// Holds the mouse stream back (`true`) or lets it go (`false`), counted. The one place that
    /// decides, so a click on a listener's Cancel button reaches no listener and no recorder.
    pub(crate) fn mute_mouse(&self, on: bool) {
        if on {
            self.mouse_muted.fetch_add(1, Ordering::SeqCst);
        } else {
            let _ = self
                .mouse_muted
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
        }
    }

    /// `mouse_event.emit`; nothing while the stream is held back.
    pub(crate) fn emit_mouse(&self, event: &Event) {
        if self.mouse_muted.load(Ordering::SeqCst) > 0 {
            return;
        }
        self.emit(Kind::Mouse, event);
    }
}

/// `_mouse_handler`'s event: the keyboard's device id, the button as identifier. None for an
/// unknown button.
pub(crate) fn mouse_event(hook: &MouseEvent) -> Option<Event> {
    let button = hook.button?;
    Some(Event::new(
        InputType::Mouse,
        InputId::Index(button as u32),
        UUID_KEYBOARD,
        InputValue::Button(hook.is_pressed),
    ))
}

#[cfg(test)]
mod tests;
