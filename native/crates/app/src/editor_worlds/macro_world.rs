// SPDX-License-Identifier: GPL-3.0-only

//! Macro's world (Python `action_plugins/macro/model.py`: `_world`, `_clock`, `_record_config`,
//! `_listener`, `_osc_recorder`, `_config_set`, the highlight and mouse-hook hooks): what the
//! step rules and the recorder read from the program, and the recorder's input: hardware
//! events from the engine's input path, OSC messages from OSC's recorders, the keyboard,
//! mouse and virtual-button events from the hooks the program passes ([`RecorderHooks`]).
//! Events reach the editor through the [`MacroTag`] [`Registered`] returns ([`AppMacroWorld::bind`]).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use serde_json::{json, Value};

use gremlin_core::clock::Clock;
use gremlin_core::config::Value as ConfigValue;
use gremlin_core::event::{normalize_guid, Event, HatDirection, InputId, InputType, InputValue};
use gremlin_core::health;
use gremlin_core::keys::{KeyLayout, KeyTables};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_rows::Ref;
use gremlin_core::osc_device::OscDevice;
use gremlin_core::owners::ConfigOwner;
use gremlin_core::references::{axis_long_name, IdKey};
use gremlin_ui::action_editor_backend::macro_tag::{MacroTag, MacroWorld};
use gremlin_ui::action_editor_backend::rest_world::IdFields;
use gremlin_ui::action_editor_host::Handle;

use super::feed::{EventFeed, EventSink};
use super::objects::EditorObjects;
use crate::editor_world::OutputClaims;

/// Takes an OSC message the recorder hears: (uid, "button" or "axis", the value).
pub(crate) type OscSink = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;

/// OSC's recorders (`OscRuntime().add_recorder` / `remove_recorder`).
pub(crate) trait OscRecording: Send + Sync {
    fn add(&self, sink: OscSink) -> u64;
    fn remove(&self, id: u64);
}

/// What the recorder needs that has no owner in the app yet (the switch passes it): the
/// keyboard, mouse and virtual-button event feeds, the shared mouse hook and the input
/// highlighting.
pub(crate) trait RecorderHooks: Send + Sync {
    /// Starts feeding the `kind` events ("keyboard", "mouse", "virtual") to `sink`; None:
    /// this program has no such feed.
    fn listen(&self, kind: &str, sink: EventSink) -> Option<u64>;
    /// Ends a feed started by [`listen`](Self::listen).
    fn stop(&self, kind: &str, id: u64);
    /// `MouseHook().acquire()` / `release()`.
    fn mouse_hook(&self, acquire: bool);
    /// `shared_state.hold_input_highlighting` / `release_input_highlighting`.
    fn highlight(&self, hold: bool, holder: &str);
}

/// What the world reads.
pub(crate) struct MacroSources {
    pub(crate) logical: Arc<LogicalDeviceRows>,
    pub(crate) osc: Arc<OscDevice>,
    pub(crate) claims: Arc<dyn OutputClaims>,
    pub(crate) facts: Arc<dyn health::Facts + Send + Sync>,
    pub(crate) keys: Arc<Mutex<KeyTables>>,
    pub(crate) layout: Arc<dyn KeyLayout + Send + Sync>,
    pub(crate) config: Arc<dyn ConfigOwner>,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) objects: Arc<dyn EditorObjects>,
    pub(crate) feed: Arc<EventFeed>,
    pub(crate) osc_recording: Arc<dyn OscRecording>,
    pub(crate) hooks: Arc<dyn RecorderHooks>,
}

/// Where an editor's listeners are, to take them out again.
#[derive(Clone, Copy)]
enum Listening {
    /// The engine's feed.
    Feed(u64),
    /// The program's hook feed.
    Hook(u64),
}

/// Macro's world over the program.
pub(crate) struct AppMacroWorld {
    src: MacroSources,
    tag: OnceLock<Weak<MacroTag>>,
    holders: AtomicU64,
    listening: Mutex<HashMap<(Handle, String), Listening>>,
    osc_ids: Mutex<HashMap<Handle, u64>>,
}

impl AppMacroWorld {
    pub(crate) fn new(src: MacroSources) -> Self {
        Self {
            src,
            tag: OnceLock::new(),
            holders: AtomicU64::new(0),
            listening: Mutex::new(HashMap::new()),
            osc_ids: Mutex::new(HashMap::new()),
        }
    }

    /// The recorder's events go to this editor tag (the `Registered` of `install`).
    pub(crate) fn bind(&self, tag: &Arc<MacroTag>) {
        let _ = self.tag.set(Arc::downgrade(tag));
    }

    fn tag(&self) -> Option<Arc<MacroTag>> {
        self.tag.get().and_then(Weak::upgrade)
    }

    fn number(&self, name: &str) -> f64 {
        match self.src.config.value("action", "macro", name) {
            Ok(ConfigValue::Float(f)) => f,
            Ok(ConfigValue::Int(i)) => i as f64,
            Ok(ConfigValue::Json(Value::Number(n))) => n.as_f64().unwrap_or(0.0),
            _ => 0.0,
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A value as a step holds it (`_value`: a hat as `{"hat": name}`).
fn step_value(value: InputValue) -> Value {
    match value {
        InputValue::Axis(f) => json!(f),
        InputValue::Button(b) => json!(b),
        InputValue::Hat(h) => json!({ "hat": h.name() }),
    }
}

/// The mouse button's name (`MouseButton.to_string`).
fn mouse_name(number: u32) -> &'static str {
    match number {
        1 => "Left",
        2 => "Right",
        3 => "Middle",
        4 => "Forward",
        5 => "Back",
        10 => "Wheel Up",
        11 => "Wheel Down",
        _ => "Left",
    }
}

/// `_plain(event)`: a queued event as the editor reads it.
pub(crate) fn plain_event(event: &Event) -> Value {
    let mut out = json!({
        "kind": event.event_type.name(),
        "guid": normalize_guid(&event.device_guid),
        "synthetic": event.synthetic,
    });
    let pressed = matches!(event.value, InputValue::Button(true));
    let fields = match (event.event_type, event.identifier) {
        (
            InputType::Keyboard,
            InputId::Key {
                scan_code,
                extended,
            },
        ) => {
            json!({ "scan": scan_code, "ext": extended, "pressed": pressed })
        }
        (InputType::Mouse, InputId::Index(n)) => {
            json!({ "button": mouse_name(n), "pressed": pressed })
        }
        (InputType::JoystickButton, InputId::Index(n)) => json!({ "id": n, "pressed": pressed }),
        (InputType::JoystickAxis, InputId::Index(n)) => {
            let value = match event.value {
                InputValue::Axis(f) => f,
                _ => 0.0,
            };
            json!({ "id": n, "value": value })
        }
        (InputType::JoystickHat, InputId::Index(n)) => {
            let value = match event.value {
                InputValue::Hat(h) => h.name(),
                _ => HatDirection::Center.name(),
            };
            json!({ "id": n, "value": value })
        }
        _ => json!({}),
    };
    if let (Some(out), Some(fields)) = (out.as_object_mut(), fields.as_object()) {
        out.extend(fields.clone());
    }
    out
}

impl MacroWorld for AppMacroWorld {
    /// `common.joystick_label`: "<device> - X Axis / Button 3 / Hat 1".
    fn joystick_label(&self, guid: &str, input_type: &str, input_id: i64) -> String {
        let name = self.src.facts.device_name(guid);
        let name = if name.is_empty() {
            guid.to_owned()
        } else {
            name
        };
        match InputType::from_name(input_type) {
            Ok(InputType::JoystickAxis) => {
                format!("{name} - {}", axis_long_name(&IdKey::Num(input_id)))
            }
            Ok(InputType::JoystickButton) => format!("{name} - Button {input_id}"),
            Ok(InputType::JoystickHat) => format!("{name} - Hat {input_id}"),
            _ => name,
        }
    }

    fn logical_uid(&self, input_type: &str, input_id: i64) -> Option<String> {
        self.src
            .logical
            .uid_of(InputType::from_name(input_type).ok()?, input_id)
    }

    fn logical_ident(&self, uid: &str) -> Option<(String, i64)> {
        self.src
            .logical
            .identifier_of_uid(uid)
            .map(|i| (i.kind.name().to_owned(), i.id))
    }

    fn logical_first(&self) -> Option<(String, i64, Value)> {
        let first = self.src.logical.inputs_of_type(&[]).into_iter().next()?;
        let value = if first.kind == InputType::JoystickButton {
            json!(true)
        } else {
            step_value(self.src.logical.value(Ref::Ident(first.ident())).ok()?)
        };
        Some((first.kind.name().to_owned(), first.id, value))
    }

    fn osc_rows(&self) -> Vec<(String, String, String)> {
        self.src
            .osc
            .rows()
            .into_iter()
            .map(|r| {
                (
                    r.uid_text().unwrap_or_default().to_owned(),
                    r.label,
                    r.input_type.name().to_owned(),
                )
            })
            .collect()
    }

    fn first_claimed(&self) -> Option<(i64, String, i64)> {
        let kinds = [
            InputType::JoystickButton,
            InputType::JoystickAxis,
            InputType::JoystickHat,
        ];
        self.src
            .claims
            .first_claimed_output(&kinds, &[])
            .map(|(vjoy, kind, id)| (vjoy, kind.name().to_owned(), id))
    }

    fn key(&self, scan: u32, extended: bool) -> Result<String, String> {
        lock(&self.src.keys)
            .key_from_code(self.src.layout.as_ref(), scan, extended)
            .map(|key| key.name().to_owned())
            .map_err(|e| match e {
                gremlin_core::GremlinError::Keyboard(text) => text,
                other => other.to_string(),
            })
    }

    fn clock_monotonic(&self) -> f64 {
        self.src.clock.monotonic().as_secs_f64()
    }

    fn clock_monotonic_ns(&self) -> i64 {
        i64::try_from(self.src.clock.monotonic().as_nanos()).unwrap_or(i64::MAX)
    }

    fn record_settings(&self) -> (f64, f64) {
        (
            self.number("axis-minimum-change-amount"),
            self.number("axis-minimum-time-interval"),
        )
    }

    fn record_defaults(&self) -> (Vec<String>, bool) {
        let events = match self
            .src
            .config
            .value("action", "macro", "record-event-types")
        {
            Ok(ConfigValue::Json(Value::Array(items))) => items
                .iter()
                .filter_map(Value::as_str)
                .map(|name| {
                    InputType::from_name(name)
                        .map_or_else(|_| name.to_owned(), |k| k.name().to_owned())
                })
                .collect(),
            _ => Vec::new(),
        };
        let timings = matches!(
            self.src.config.value("action", "macro", "record-timings"),
            Ok(ConfigValue::Bool(true))
        );
        (events, timings)
    }

    fn new_holder(&self) -> String {
        format!(
            "record-{}",
            self.holders.fetch_add(1, Ordering::Relaxed) + 1
        )
    }

    fn config_set(&self, name: &str, value: Value) {
        let value = match (name, value) {
            ("record-event-types", list) => ConfigValue::Json(list),
            (_, other) => ConfigValue::Bool(other.as_bool().unwrap_or(false)),
        };
        if let Err(error) = self.src.config.set("action", "macro", name, value) {
            ::log::error!(target: "system", "{error}");
        }
    }

    fn highlight(&self, hold: bool, holder: &str) {
        self.src.hooks.highlight(hold, holder);
    }

    fn listener(&self, connect: bool, kind: &str, handle: Handle) {
        let key = (handle, kind.to_owned());
        if !connect {
            // A disconnect that finds nothing is ignored (Python's `RuntimeError`).
            let found = lock(&self.listening).remove(&key);
            match found {
                Some(Listening::Feed(id)) => self.src.feed.unsubscribe(id),
                Some(Listening::Hook(id)) => self.src.hooks.stop(kind, id),
                None => {}
            }
            return;
        }
        let tag = self.tag.get().cloned();
        let sink: EventSink = Arc::new(move |event: &Event| {
            if let Some(tag) = tag.as_ref().and_then(Weak::upgrade) {
                tag.queue_event(handle, plain_event(event));
            }
        });
        let started = if kind == "joystick" {
            Some(Listening::Feed(self.src.feed.subscribe(sink)))
        } else {
            self.src.hooks.listen(kind, sink).map(Listening::Hook)
        };
        match started {
            Some(listening) => {
                lock(&self.listening).insert(key, listening);
            }
            None => ::log::warn!(target: "system", "Macro Record: no {kind} input feed"),
        }
    }

    fn mouse_hook(&self, acquire: bool) {
        self.src.hooks.mouse_hook(acquire);
    }

    fn osc_recorder(&self, add: bool, handle: Handle) {
        if !add {
            if let Some(id) = lock(&self.osc_ids).remove(&handle) {
                self.src.osc_recording.remove(id);
            }
            return;
        }
        let tag = self.tag.get().cloned();
        let id = self
            .src
            .osc_recording
            .add(Arc::new(move |uid, kind, value| {
                if let Some(tag) = tag.as_ref().and_then(Weak::upgrade) {
                    tag.queue_osc(handle, uid, kind, value);
                }
            }));
        if let Some(old) = lock(&self.osc_ids).insert(handle, id) {
            self.src.osc_recording.remove(old);
        }
    }

    fn identifier_make(&self, parent: u64, input_type: &str, input_id: Option<i64>) -> u64 {
        let objects = &self.src.objects;
        let address = objects.identifier_new(parent);
        objects.identifier_set(
            address,
            &IdFields {
                guid: Some(gremlin_core::event::UUID_LOGICAL_DEVICE.to_owned()),
                kind: InputType::from_name(input_type).ok(),
                id: input_id.map_or(Value::Null, |i| json!(i)),
            },
        );
        address
    }

    fn identifier_fields(&self, address: u64) -> Option<(String, i64)> {
        let fields = self.src.objects.identifier_get(address)?;
        Some((fields.kind?.name().to_owned(), fields.id.as_i64()?))
    }

    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        self.src.objects.post(job);
    }

    fn invoke_editor(&self, handle: Handle, slot: &str, args: Vec<Value>) -> bool {
        match self.src.objects.editor(handle) {
            Some(address) => self.src.objects.invoke(address, slot, args),
            None => false,
        }
    }

    fn orphan_record(&self, handle: Handle, kind: &str, args: Value) {
        self.src.objects.orphan_record(handle, kind, &args);
    }
}

/// OSC's recorders of the program's engine.
pub(crate) struct EngineOscRecording(Weak<crate::test_mode::Engine>);

impl EngineOscRecording {
    pub(crate) fn new(engine: &Arc<crate::test_mode::Engine>) -> Self {
        Self(Arc::downgrade(engine))
    }
}

impl OscRecording for EngineOscRecording {
    fn add(&self, sink: OscSink) -> u64 {
        use crate::osc_host::Recorded;
        let Some(engine) = self.0.upgrade() else {
            return 0;
        };
        engine.add_osc_recorder(Arc::new(move |uid, what| match what {
            Recorded::Button(pressed) => sink(uid, "button", json!(pressed)),
            Recorded::Axis(value) => sink(uid, "axis", json!(value)),
        }))
    }

    fn remove(&self, id: u64) {
        if let Some(engine) = self.0.upgrade() {
            engine.remove_osc_recorder(id);
        }
    }
}

#[cfg(test)]
mod tests;
