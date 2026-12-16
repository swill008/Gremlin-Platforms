// SPDX-License-Identifier: GPL-3.0-only

//! J3 (feature `qt`): the live presses Home's cards and Configure Module's list show
//! (03 S41). Python: `rust_install._home_joy`, `_joy_spec`, `_input_joy`, `_input_key` and
//! `_ModulesFeed`. Home hears the input module feed (`InputModuleRuntime().event`, after the
//! modules' gate); Configure Module's list hears the raw joystick and keyboard streams
//! (`EventListener().joystick_event` / `keyboard_event`, before the gate). Both are handed to
//! the models queued to their thread: the models keep the newest press per device and drain it
//! once per loop turn (Home's `"joy"` notice).

use std::sync::Arc;

use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::modules;
use serde_json::{json, Value};

use crate::program_bus::{Guard, Kind, ProgramBus};
use crate::test_mode::{Engine, ModuleEventListener};

/// Where a notice goes: (class, kind, a, b, n). Class 0 is Home's cards, 1 Configure Module's
/// list; the program passes `module_model::notice(.., queued = true)`.
pub(crate) type Deliver = Arc<dyn Fn(i32, &str, &str, &str, f64) + Send + Sync>;

/// `_home_joy`: the (guid, kind, hardware id) Home's card shows. The kind is the event type's
/// ("button" when it has none); the id is `int(identifier)`, NaN where Python's `int` raised.
pub(crate) fn home_joy(event: &Event) -> (String, &'static str, f64) {
    let kind = modules::kind_of(event.event_type).map_or("button", modules::Kind::name);
    let hid = match event.identifier {
        InputId::Index(id) => f64::from(id),
        InputId::Key { .. } => f64::NAN,
    };
    (event.device_guid.clone(), kind, hid)
}

/// `_joy_spec`: a joystick event as `DriverInputModel` reads it (JSON text).
pub(crate) fn joy_spec(event: &Event) -> String {
    let kind = match event.event_type {
        InputType::JoystickAxis => "axis",
        InputType::JoystickHat => "hat",
        InputType::JoystickButton => "button",
        _ => "other",
    };
    // A button's value is None in Python (its state is `is_pressed`).
    let value = match event.value {
        InputValue::Axis(v) => json!(v),
        InputValue::Hat(h) => {
            let (x, y) = h.xy();
            json!([x, y])
        }
        InputValue::Button(_) => Value::Null,
    };
    let identifier = match event.identifier {
        InputId::Index(id) => json!(id),
        InputId::Key { .. } => Value::Null,
    };
    json!({
        "synthetic": event.synthetic,
        "type": kind,
        "value": value,
        "is_pressed": released(event),
        "identifier": identifier,
        "device_guid": event.device_guid,
    })
    .to_string()
}

/// `_input_key`: a keyboard event as `DriverInputModel` reads it (JSON text).
pub(crate) fn key_spec(event: &Event) -> String {
    let identifier = match event.identifier {
        InputId::Key {
            scan_code,
            extended,
        } => json!([scan_code, extended]),
        InputId::Index(_) => Value::Null,
    };
    json!({
        "synthetic": event.synthetic,
        "is_pressed": released(event),
        "identifier": identifier,
    })
    .to_string()
}

/// `False if event.is_pressed is False else None`: only a release is told apart.
fn released(event: &Event) -> Value {
    if event.is_pressed() == Some(false) {
        Value::Bool(false)
    } else {
        Value::Null
    }
}

/// `install_modules`' feed connections: Home from the module feed, Configure Module's list from
/// the program bus's joystick and keyboard streams. The returned guards keep the bus
/// connections; the module feed's listener lives as long as the engine.
pub(crate) fn follow(engine: &Engine, bus: &Arc<ProgramBus>, deliver: &Deliver) -> Vec<Guard> {
    let home = Arc::clone(deliver);
    let card: ModuleEventListener = Arc::new(move |event: &Event| {
        let (guid, kind, hid) = home_joy(event);
        home(0, "joy", &guid, kind, hid);
    });
    engine.follow_module_events(Arc::clone(&card));
    // OSC's inputs reach Home's OSC card only (not the other screens of the feed).
    engine.follow_osc_events(card);
    let joy = Arc::clone(deliver);
    let keys = Arc::clone(deliver);
    vec![
        bus.connect_kind(
            Kind::Joystick,
            Arc::new(move |event| joy(1, "joy", &joy_spec(event), "", 0.0)),
        ),
        bus.connect_kind(
            Kind::Keyboard,
            Arc::new(move |event| keys(1, "key", &key_spec(event), "", 0.0)),
        ),
    ]
}

#[cfg(test)]
mod tests;
