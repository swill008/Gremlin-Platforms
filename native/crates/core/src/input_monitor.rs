// SPDX-License-Identifier: GPL-3.0-only

//! The Input Monitor capture. Python: `gremlin/input_monitor.py`. While it is on, every input
//! the running profile handles is recorded with the actions it ran (Live Log Reader, Input
//! Monitor tab).
//!
//! The tap sits in the event handler (the wiring layer), which calls [`InputMonitor::record`]
//! for each processed event when [`InputMonitor::enabled`] is true (off, it costs one check
//! per event). It only reads. An axis is recorded at most every [`AXIS_INTERVAL`] seconds; its
//! latest value in between is kept and recorded on the next read.
//!
//! What the names are made from comes through [`MonitorNames`] (the alias owner and the key
//! names); the callbacks an event ran come as [`Callback`]s.
//!
//! Differences from Python: the time of one entry is read once (Python read it twice, so the
//! milliseconds could belong to the next second); an event that cannot be described does not
//! exist in Rust (`record` has no failure path).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use crate::clock::Clock;
use crate::event::{Event, InputId, InputType, InputValue, UUID_KEYBOARD, UUID_VIRTUAL};
use crate::log::time_of_day;
use crate::modules::UUID_OSC;
use crate::py_repr::float_repr;
use crate::references::{axis_long_name, IdKey};
use crate::sync::lock;

/// Most entries kept; older ones drop off the top.
pub const MAX_ENTRIES: usize = 5000;
/// Seconds between two recorded values of one axis.
pub const AXIS_INTERVAL: f64 = 0.1;

/// An entry's kind: an input that ran actions (`RAN`), or one with no bindings (`NONE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ran,
    None,
}

/// One recorded entry.
pub type Entry = (Kind, String);

/// What an event ran: a profile binding with its actions, or a script's callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callback {
    /// `callback_text` is "" for a script callback.
    Script,
    /// A binding's actions, in order.
    Binding(Vec<ActionLabel>),
}

/// One action of a binding: its name and, for Map to vJoy / Map to Xbox, where it sends
/// (`wiring.dest_label(action, short=True)`, "" for other actions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionLabel {
    pub name: String,
    pub dest: String,
}

/// The names an entry shows.
pub trait MonitorNames: Send + Sync {
    /// `device_aliases.shown_name(guid)`: the name every screen shows (alias, twin name,
    /// vJoy number); None when there is none.
    fn shown_name(&self, guid: &str) -> Option<String>;
    /// `key_from_code(scan_code, extended).name` (as it is, even when empty); None when it
    /// raises.
    fn key_name(&self, scan_code: u32, extended: bool) -> Option<String>;
}

type AxisKey = (String, InputId);

#[derive(Default)]
struct State {
    entries: VecDeque<Entry>,
    version: u64,
    /// Axis key -> monotonic seconds when last recorded.
    axis_last: Vec<(AxisKey, f64)>,
    /// The newest unrecorded entry per axis, in the order each key first appeared.
    pending: Vec<(AxisKey, Entry)>,
}

impl State {
    fn last(&self, key: &AxisKey) -> f64 {
        self.axis_last
            .iter()
            .find(|(other, _)| other == key)
            .map_or(0.0, |(_, at)| *at)
    }

    fn set_last(&mut self, key: &AxisKey, at: f64) {
        match self.axis_last.iter_mut().find(|(other, _)| other == key) {
            Some(slot) => slot.1 = at,
            None => self.axis_last.push((key.clone(), at)),
        }
    }

    fn push(&mut self, entry: Entry) {
        if self.entries.len() == MAX_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
    }
}

/// The capture.
pub struct InputMonitor {
    clock: Arc<dyn Clock>,
    names: Arc<dyn MonitorNames>,
    enabled: AtomicBool,
    state: Mutex<State>,
}

impl InputMonitor {
    pub fn new(clock: Arc<dyn Clock>, names: Arc<dyn MonitorNames>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            names,
            enabled: AtomicBool::new(false),
            state: Mutex::new(State::default()),
        })
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::SeqCst);
    }

    pub fn clear(&self) {
        let mut state = lock(&self.state);
        state.entries.clear();
        state.axis_last.clear();
        state.pending.clear();
        state.version += 1;
    }

    /// Changes whenever an entry is added or the capture is cleared.
    pub fn version(&self) -> u64 {
        let state = lock(&self.state);
        state.version + state.pending.len() as u64
    }

    /// `(kind, text)` oldest first; pending axis values are recorded first.
    pub fn entries(&self) -> Vec<Entry> {
        let mut state = lock(&self.state);
        if !state.pending.is_empty() {
            let pending = std::mem::take(&mut state.pending);
            for (key, entry) in pending {
                state.push(entry);
                let now = self.clock.monotonic().as_secs_f64();
                state.set_last(&key, now);
            }
            state.version += 1;
        }
        state.entries.iter().cloned().collect()
    }

    /// Records one processed event and the callbacks that handled it.
    pub fn record(&self, event: &Event, callbacks: &[Callback], paused: bool) {
        let entry = self.entry(event, callbacks, paused);
        let now = self.clock.monotonic().as_secs_f64();
        let mut state = lock(&self.state);
        if event.event_type == InputType::JoystickAxis {
            let key: AxisKey = (event.device_guid.clone(), event.identifier);
            if now - state.last(&key) < AXIS_INTERVAL {
                match state.pending.iter_mut().find(|(other, _)| *other == key) {
                    Some(slot) => slot.1 = entry,
                    None => state.pending.push((key, entry)),
                }
                return;
            }
            state.pending.retain(|(other, _)| *other != key);
            state.set_last(&key, now);
        }
        state.push(entry);
        state.version += 1;
    }

    fn entry(&self, event: &Event, callbacks: &[Callback], paused: bool) -> Entry {
        let now = self.clock.now();
        let millis = now
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() % 1000);
        let stamp = format!("{}.{millis:03}", time_of_day(now));
        let mut head = format!(
            "{stamp}  {} \u{b7} {}",
            self.device_name(&event.device_guid),
            self.input_name(event)
        );
        head.push_str(&format!("  {}  [{}]", value_text(event), event.mode));
        let ran: Vec<String> = callbacks
            .iter()
            .map(callback_text)
            .filter(|text| !text.is_empty())
            .collect();
        if !ran.is_empty() {
            return (Kind::Ran, format!("{head}  \u{2192}  {}", ran.join("; ")));
        }
        if !callbacks.is_empty() {
            return (Kind::Ran, format!("{head}  \u{2192}  script"));
        }
        let tail = if paused { "paused" } else { "no bindings" };
        (Kind::None, format!("{head}  \u{2192}  {tail}"))
    }

    /// `device_name`: Keyboard, Virtual button, OSC, else the name every screen shows.
    pub fn device_name(&self, guid: &str) -> String {
        if guid == UUID_KEYBOARD {
            return "Keyboard".to_owned();
        }
        if guid == UUID_VIRTUAL {
            return "Virtual button".to_owned();
        }
        if guid == UUID_OSC {
            return "OSC".to_owned();
        }
        self.names
            .shown_name(guid)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Unknown device".to_owned())
    }

    /// `input_name`: `common.input_to_ui_string`, or the identifier as text when that fails.
    pub fn input_name(&self, event: &Event) -> String {
        let id = match event.identifier {
            InputId::Index(n) => IdKey::Num(i64::from(n)),
            InputId::Key {
                scan_code,
                extended,
            } => IdKey::Key(i64::from(scan_code), extended),
        };
        let shown = match event.event_type {
            InputType::JoystickAxis => Some(axis_long_name(&id)),
            InputType::Keyboard => match event.identifier {
                InputId::Key {
                    scan_code,
                    extended,
                } => self.names.key_name(scan_code, extended),
                InputId::Index(_) => None,
            },
            other => Some(format!("{} {id}", capitalize(other.name()))),
        };
        shown.unwrap_or_else(|| id.to_string())
    }
}

/// Python `str.capitalize`.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect()
    })
}

/// `value_text`: an axis as a signed number, a button or key as pressed or released, any
/// other value as Python's `str` (a hat is `HatDirection.North`; a mouse or virtual button
/// has no value: `None`).
pub fn value_text(event: &Event) -> String {
    match (event.event_type, event.value) {
        (InputType::JoystickAxis, InputValue::Axis(value)) => signed_3(value),
        (InputType::JoystickButton | InputType::Keyboard, InputValue::Button(pressed)) => {
            if pressed { "pressed" } else { "released" }.to_owned()
        }
        (_, InputValue::Axis(value)) => float_repr(value),
        // Mouse and virtual-button events carry only is_pressed; their value is None.
        (_, InputValue::Button(_)) => "None".to_owned(),
        // `str()` of the HatDirection enum member.
        (_, InputValue::Hat(hat)) => format!("HatDirection.{hat:?}"),
    }
}

/// Python's `f"{value:+.3f}"`.
fn signed_3(value: f64) -> String {
    if value.is_nan() {
        return "+nan".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "+inf" } else { "-inf" }.to_owned();
    }
    format!("{value:+.3}")
}

/// The actions a profile binding ran, with where Map to vJoy / Xbox send it; "" for a
/// script callback.
pub fn callback_text(callback: &Callback) -> String {
    match callback {
        Callback::Script => String::new(),
        Callback::Binding(actions) => {
            let names: Vec<String> = actions
                .iter()
                .map(|action| {
                    if action.dest.is_empty() {
                        action.name.clone()
                    } else {
                        format!("{} ({})", action.name, action.dest)
                    }
                })
                .collect();
            if names.is_empty() {
                "no actions".to_owned()
            } else {
                names.join(", ")
            }
        }
    }
}

#[cfg(test)]
mod tests;
