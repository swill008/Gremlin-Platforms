// SPDX-License-Identifier: GPL-3.0-only

//! Macro's own calls of the action editors' backend (ED-MACRO; Python
//! `action_plugins/macro/model.py`'s `register_tag("macro", ...)`): the macro's settings, its
//! steps and the recorder's plumbing, over the macro action's XML in the open profile.
//! The editor reaches them as typed methods of [`MacroTag`] ([`RustEditorBackend::macro_tag`];
//! each method's doc names the call Python's backend had).
//!
//! What Python kept in objects is the XML here. A step is a `<macro-action>` child of the
//! action; [`step_fields`] reads it as the Python step object's attributes (`_fields`), and
//! a write turns the changed attributes back into the element. A step the editor made but
//! the user has not filled in yet (a key with no key, a joystick on no device, an OSC step
//! with no input, a Logical Device step with no control) is kept as an element with the
//! attribute `unfinished="true"` and the properties it has (Python kept it as an object and
//! left it out of the saved file, `_never_filled_in`).
//!
//! The editor's key for a step (Python `rec.extra["steps"]`), its new steps not yet in the
//! list (`pending`) and the recorder's queued events are per editor, in [`EditorState`];
//! the state is made when the editor opens ([`TagCalls::opened`]) and goes when it is
//! closed, unless it was deleted while recording ([`TagCalls::closed`]).
//!
//! Everything outside the profile is the [`MacroWorld`]: the Logical Device and OSC lists,
//! the key tables, the clocks, the record settings, the input listeners and the highlight
//! hold. Recording reads input only through the world's listeners: [`MacroTag::queue_event`]
//! and [`MacroTag::queue_osc`] are what a listener calls from any thread; the event is
//! posted to the Qt thread (`QTimer.singleShot(0)`) and handed to the editor there.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{first_property, py_uuid};
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::{py_bool, py_float, Element, Node};

use super::fields::set_property;
use super::{gremlin_py_error, key_error, py_error, CallCx, Record, RustEditorBackend, TagCalls};
use crate::action_editor_host::{Handle, PyError};

#[cfg(test)]
mod tests;

/// The input types by `InputType.to_string`.
const INPUT_TYPES: [&str; 7] = [
    "axis",
    "button",
    "hat",
    "key",
    "mouse",
    "virtual-button",
    "invalid",
];
const HAT_DIRECTIONS: [&str; 9] = [
    "center",
    "north",
    "north-east",
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
];
const MOUSE_BUTTONS: [&str; 7] = [
    "Left",
    "Right",
    "Middle",
    "Forward",
    "Back",
    "Wheel Up",
    "Wheel Down",
];
const ZERO_UUID: &str = "00000000-0000-0000-0000-000000000000";
const KNOWN_STEPS: [&str; 8] = [
    "joystick",
    "key",
    "logical-device",
    "mouse-button",
    "mouse-motion",
    "osc",
    "pause",
    "vjoy",
];
/// `EventListener`'s signals the recorder connects (`<kind>_event`).
const LISTENER_KINDS: [&str; 4] = ["joystick", "keyboard", "mouse", "virtual"];

/// What the macro's editor needs from outside the profile (Python read these from the
/// Logical Device, the OSC device, the output modules, the keyboard tables, `Configuration`,
/// the input listeners and `shared_state`). Input types and enums are named as Python's
/// `to_string` gives them.
pub trait MacroWorld: Send + Sync {
    /// `common.joystick_label(guid, input_type, input_id)`.
    fn joystick_label(&self, guid: &str, input_type: &str, input_id: i64) -> String;
    /// `LogicalDevice().uid_of(type, id)`.
    fn logical_uid(&self, input_type: &str, input_id: i64) -> Option<String>;
    /// `LogicalDevice().identifier_of_uid(uid)`: (type, id).
    fn logical_ident(&self, uid: &str) -> Option<(String, i64)>;
    /// The Logical Device's first control: (type, id, its value as the step holds it).
    fn logical_first(&self) -> Option<(String, i64, Value)>;
    /// `OscDevice().rows.rows()`: (uid, label, input type).
    fn osc_rows(&self) -> Vec<(String, String, String)>;
    /// `output.first_claimed_output(button, axis, hat)`: (vJoy id, type, id).
    fn first_claimed(&self) -> Option<(i64, String, i64)>;
    /// `keyboard.key_from_code(scan, extended)`: the key's name, or the `KeyboardError` text.
    fn key(&self, scan: u32, extended: bool) -> Result<String, String>;
    /// `gremlin.clock.monotonic()`.
    fn clock_monotonic(&self) -> f64;
    /// The recorder's `time.monotonic_ns()`.
    fn clock_monotonic_ns(&self) -> i64;
    /// The macro's "axis-minimum-change-amount" and "axis-minimum-time-interval" settings.
    fn record_settings(&self) -> (f64, f64);
    /// The "record-event-types" and "record-timings" settings (read when an editor opens).
    fn record_defaults(&self) -> (Vec<String>, bool);
    /// A new recorder's highlight holder name (`record-<n>`).
    fn new_holder(&self) -> String;
    /// `Configuration().set("action", "macro", name, value)`: a list of type names for
    /// "record-event-types", else a bool.
    fn config_set(&self, name: &str, value: Value);
    /// `shared_state.hold_input_highlighting` / `release_input_highlighting`.
    fn highlight(&self, hold: bool, holder: &str);
    /// Connects or disconnects the editor's listener to the input events of `kind`
    /// (`joystick`, `keyboard`, `mouse`, `virtual`); the world calls
    /// [`MacroTag::queue_event`] for each, from its own thread.
    fn listener(&self, connect: bool, kind: &str, handle: Handle);
    /// `MouseHook().acquire()` / `release()`.
    fn mouse_hook(&self, acquire: bool);
    /// `OscRuntime().add_recorder` / `remove_recorder`: the world calls
    /// [`MacroTag::queue_osc`] for each OSC message.
    fn osc_recorder(&self, add: bool, handle: Handle);
    /// A Logical Device `InputIdentifier` made as a child of the step model at `parent`:
    /// its address.
    fn identifier_make(&self, parent: u64, input_type: &str, input_id: Option<i64>) -> u64;
    /// The (type, id) of the `InputIdentifier` at `address`.
    fn identifier_fields(&self, address: u64) -> Option<(String, i64)>;
    /// Runs `job` on the Qt thread once the current slot has returned
    /// (`QTimer.singleShot(0)`).
    fn post(&self, job: Box<dyn FnOnce() + Send>);
    /// Calls the editor's slot (`recordEvent`, `recordOsc`) on the Qt thread; false when
    /// the editor object is gone.
    fn invoke_editor(&self, handle: Handle, slot: &str, args: Vec<Value>) -> bool;
    /// An event queued to an editor deleted while recording (`kind` "event": the event as
    /// `recordEvent` takes it; "osc": `[uid, kind, value]`).
    fn orphan_record(&self, handle: Handle, kind: &str, args: Value);
}

/// What a listener queued: the recorded step's source (Python `rec.extra["events"]`).
#[derive(Debug, Clone)]
enum Entry {
    /// The event as `recordEvent` takes it (`kind`, `guid`, `synthetic`, the kind's fields).
    Event(Value),
    /// `uid`, `kind` ("axis" or a button), `value`.
    Osc(String, String, Value),
}

/// The record settings an editor was made with (Python `extra["config"]`).
#[derive(Debug, Clone, Default)]
struct RecordDefaults {
    events: Vec<String>,
    timings: bool,
    holder: String,
}

/// The macro's recording thresholds ("axis-minimum-change-amount" and
/// "axis-minimum-time-interval").
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RecordSettings {
    pub min_change: f64,
    pub min_interval: f64,
}

/// What a Macro editor reads when it is made: the types recorded, whether timings are
/// recorded, its highlight holder name and the recording thresholds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MacroInit {
    pub events: Vec<String>,
    pub timings: bool,
    pub holder: String,
    pub settings: RecordSettings,
}

/// The macro's own settings and its number of steps. `repeat_mode` is the member name
/// (`Single`, `Count`, `Toggle`, `Hold`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacroSettings {
    pub repeat_mode: &'static str,
    pub count: i64,
    pub delay: f64,
    pub exclusive: bool,
    pub preemptive: bool,
    pub steps: usize,
}

/// A step's fields under the Python attribute names (`device_guid`, `input_type`, ...).
pub type StepFields = Map<String, Value>;

/// A new step the editor asks for (Python `_new_step`'s spec).
#[derive(Debug, Clone)]
pub enum NewStep {
    /// `create()` of the kind `tag`, then the fields that differ from it assigned.
    Create { tag: String, fields: StepFields },
    /// A recorded pause.
    Pause { duration: f64 },
    /// The recorder's step from the queued event `token`.
    Recorded { token: u64 },
}

/// One editor's state (Python `rec.extra`).
#[derive(Default)]
struct EditorState {
    /// Python `extra["config"]`: the record settings when the editor was made.
    config: RecordDefaults,
    /// The keys of the step models by place in the list: one place may have several.
    slots: Vec<Vec<u64>>,
    /// The steps taken out of the list (their models still read and write).
    gone: HashMap<u64, Element>,
    /// New steps made by `macro_write`, not yet in the list (None: never asked).
    pending: Option<VecDeque<Element>>,
    /// Queued events by token.
    events: HashMap<u64, Entry>,
    /// Deleted while recording: its listeners still run.
    orphan: bool,
}

/// Macro's calls.
pub struct MacroTag {
    world: Arc<dyn MacroWorld>,
    states: Mutex<HashMap<Handle, EditorState>>,
    keys: AtomicU64,
    tokens: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn num(f: f64) -> Value {
    serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

#[cfg(test)]
fn arg_i64(args: &[Value], i: usize) -> Result<i64, PyError> {
    args.get(i)
        .and_then(Value::as_i64)
        .ok_or_else(|| py_error("TypeError", format!("argument {i} must be int")))
}

#[cfg(test)]
fn arg_str(args: &[Value], i: usize) -> Result<&str, PyError> {
    args.get(i)
        .and_then(Value::as_str)
        .ok_or_else(|| py_error("TypeError", format!("argument {i} must be str")))
}

/// `GremlinError(text)`: Python logs the text at ERROR when it is made, and this raise stands
/// for it (D-14-ERRORS-LOG-WHEN-MADE), so it is made once here and never logged again.
fn gremlin_error(text: &str) -> PyError {
    let made = gremlin_core::error::GremlinError::gremlin(text);
    gremlin_py_error("GremlinError", &made.to_string())
}

/// Python equality of two JSON values (`1 == 1.0 == True`).
fn py_eq(a: &Value, b: &Value) -> bool {
    let number = |v: &Value| match v {
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// Python `bool(value)`.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

// ---- the steps' XML ------------------------------------------------------------------------

/// A step read from its element: Python's step object (its tag and `_fields`), or the
/// step kept as saved (tag "unreadable", the problem).
fn is_step(e: &Element) -> bool {
    e.tag == "macro-action"
}

fn step_positions(action: &Element) -> Vec<usize> {
    action
        .children
        .iter()
        .enumerate()
        .filter(|(_, n)| matches!(n, Node::Element(e) if is_step(e)))
        .map(|(i, _)| i)
        .collect()
}

fn step_at(action: &Element, place: usize) -> Option<&Element> {
    let at = *step_positions(action).get(place)?;
    match &action.children[at] {
        Node::Element(e) => Some(e),
        Node::Text(_) => None,
    }
}

/// Python's `str(GremlinError)` of an error of `util.read_property`: the message's `repr`.
fn py_text(e: gremlin_core::error::GremlinError) -> String {
    gremlin_core::py_repr::str_repr(&e.to_string())
}

/// `util.read_property` (the shared reader, with its texts).
fn text_prop(e: &Element, name: &str, kind: &str) -> Result<String, String> {
    gremlin_actions::props::read_named(e, name, kind).map_err(py_text)
}

fn int_prop(e: &Element, name: &str) -> Result<i64, String> {
    gremlin_actions::props::read_int(e, name).map_err(py_text)
}

fn float_prop(e: &Element, name: &str) -> Result<f64, String> {
    gremlin_actions::props::read_float(e, name).map_err(py_text)
}

fn bool_prop(e: &Element, name: &str) -> Result<bool, String> {
    gremlin_actions::props::read_bool(e, name).map_err(py_text)
}

fn enum_prop(e: &Element, name: &str, kind: &str, table: &[&str]) -> Result<String, String> {
    let text = gremlin_core::pytext::lower(&text_prop(e, name, kind)?);
    if table.contains(&text.as_str()) {
        Ok(text)
    } else {
        Err(gremlin_core::py_repr::str_repr("Invalid type in lookup"))
    }
}

/// The `value` (and `axis-mode`) of a step by its input type, as Python's `from_xml` reads
/// them: a type with no value keeps `create()`'s `True`; the axis mode of a button or hat
/// step is the one the editor last set (kept in the element, Python kept it in the object).
fn read_value(e: &Element, input_type: &str, f: &mut StepFields) -> Result<(), String> {
    let mode_name = |e: &Element| enum_prop(e, "axis-mode", "axis_mode", &["absolute", "relative"]);
    // A step that isn't an axis step has an axis mode only when the editor set one
    // (`value_props`): it is read only then, since the shared reader logs a missing property
    // (FC-ACTIONS F4: a vJoy button step logged "A property named 'axis-mode' is missing.").
    let kept_mode = |e: &Element| match first_property(e, "axis-mode") {
        Some(_) => mode_name(e).unwrap_or_else(|_| "absolute".to_owned()),
        None => "absolute".to_owned(),
    };
    let (value, mode) = match input_type {
        "axis" => (num(float_prop(e, "value")?), mode_name(e)?),
        "button" => (json!(bool_prop(e, "value")?), kept_mode(e)),
        "hat" => (
            json!({ "hat": enum_prop(e, "value", "hat_direction", &HAT_DIRECTIONS)? }),
            kept_mode(e),
        ),
        _ => (json!(true), kept_mode(e)),
    };
    f.insert("value".into(), value);
    f.insert("axis_mode".into(), json!(mode));
    Ok(())
}

/// A step's Python attributes (`_fields`) from its element; Err: Python could not read it
/// (the error text).
fn read_known(e: &Element, tag: &str, world: &dyn MacroWorld) -> Result<StepFields, String> {
    let unfinished = e.attribute("unfinished") == Some("true");
    let mut f = StepFields::new();
    match tag {
        "joystick" => {
            let guid = text_prop(e, "device-guid", "uuid")?;
            let guid = py_uuid(&guid).ok_or("badly formed hexadecimal UUID string")?;
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            f.insert("device_guid".into(), json!(guid));
            f.insert("input_type".into(), json!(t));
            f.insert("input_id".into(), json!(int_prop(e, "input-id")?));
            read_value(e, &t, &mut f)?;
        }
        "key" => {
            let key = if unfinished && first_property(e, "scan-code").is_none() {
                Value::Null
            } else {
                let scan = int_prop(e, "scan-code")?;
                let ext = bool_prop(e, "is-extended")?;
                let scan = u32::try_from(scan).map_err(|_| "Invalid scan code".to_owned())?;
                let name = world.key(scan, ext)?;
                json!([name, scan, ext])
            };
            f.insert("key".into(), key);
            f.insert("is_pressed".into(), json!(bool_prop(e, "is-pressed")?));
        }
        "logical-device" => {
            let mut t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            let mut id = if unfinished && first_property(e, "input-id").is_none() {
                None
            } else {
                Some(int_prop(e, "input-id")?)
            };
            let saved = e.attribute("uid").filter(|u| !u.is_empty());
            let uid = match saved {
                Some(uid) => {
                    if let Some((nt, ni)) = world.logical_ident(uid) {
                        t = nt;
                        id = Some(ni);
                    }
                    Some(uid.to_owned())
                }
                None => id.and_then(|n| world.logical_uid(&t, n)),
            };
            f.insert("_input_type".into(), json!(t));
            f.insert("_input_id".into(), id.map_or(Value::Null, |i| json!(i)));
            f.insert("_uid".into(), uid.map_or(Value::Null, |u| json!(u)));
            read_value(e, &t, &mut f)?;
        }
        "osc" => {
            let uid = e.attribute("uid").filter(|u| !u.is_empty());
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            let value = if t == "axis" {
                num(float_prop(e, "value")?)
            } else {
                json!(bool_prop(e, "value")?)
            };
            f.insert("uid".into(), uid.map_or(Value::Null, |u| json!(u)));
            f.insert("input_type".into(), json!(t));
            f.insert("value".into(), value);
        }
        "mouse-button" => {
            let button = text_prop(e, "button", "string")?;
            if !MOUSE_BUTTONS.contains(&button.as_str()) {
                return Err(gremlin_core::py_repr::str_repr("Invalid type in lookup"));
            }
            f.insert("button".into(), json!(button));
            f.insert("is_pressed".into(), json!(bool_prop(e, "is-pressed")?));
        }
        "mouse-motion" => {
            f.insert("dx".into(), json!(int_prop(e, "dx")?));
            f.insert("dy".into(), json!(int_prop(e, "dy")?));
        }
        "pause" => {
            f.insert("duration".into(), num(float_prop(e, "duration")?));
        }
        "vjoy" => {
            let vjoy = int_prop(e, "vjoy-id")?;
            let t = enum_prop(e, "input-type", "input_type", &INPUT_TYPES)?;
            f.insert("vjoy_id".into(), json!(vjoy));
            f.insert("input_type".into(), json!(t));
            f.insert("input_id".into(), json!(int_prop(e, "input-id")?));
            read_value(e, &t, &mut f)?;
        }
        _ => return Err(format!("no step type {tag}")),
    }
    Ok(f)
}

/// The step as the editor reads it: (tag, fields).
fn step_fields(e: &Element, world: &dyn MacroWorld) -> (String, StepFields) {
    let tag = e.attribute("type").unwrap_or_default();
    let problem = if KNOWN_STEPS.contains(&tag) {
        match read_known(e, tag, world) {
            Ok(f) => return (tag.to_owned(), f),
            Err(err) => {
                format!("This {tag} step can't be read ({err}). The program kept it as it was, and it does nothing.")
            }
        }
    } else {
        format!("Unknown step type '{tag}'. The program kept it as it was, and it does nothing.")
    };
    let mut f = StepFields::new();
    f.insert("problem".into(), json!(problem));
    ("unreadable".to_owned(), f)
}

fn property(kind: &str, name: &str, text: &str) -> Element {
    gremlin_core::action_write::property_node(kind, name, text)
}

fn float_text(v: &Value) -> String {
    match v {
        Value::Number(n) => py_float(n.as_f64().unwrap_or(0.0)),
        Value::Bool(b) => py_float(f64::from(u8::from(*b))),
        _ => py_float(0.0),
    }
}

fn int_text(v: &Value) -> String {
    match v {
        Value::Number(n) => n
            .as_i64()
            .map_or_else(|| py_float(n.as_f64().unwrap_or(0.0)), |i| i.to_string()),
        Value::Bool(b) => i64::from(*b).to_string(),
        _ => "0".to_owned(),
    }
}

fn bool_text(v: &Value) -> &'static str {
    py_bool(truthy(v))
}

fn hat_text(v: &Value) -> String {
    v.get("hat")
        .and_then(Value::as_str)
        .unwrap_or("center")
        .to_owned()
}

/// The value properties of a step by its input type (Python `to_xml`), plus the axis mode
/// of a step that isn't an axis step when it isn't the default.
fn value_props(f: &StepFields, input_type: &str, out: &mut Vec<Element>) {
    let null = Value::Null;
    let value = f.get("value").unwrap_or(&null);
    let mode = f
        .get("axis_mode")
        .and_then(Value::as_str)
        .unwrap_or("absolute");
    match input_type {
        "axis" => {
            out.push(property("float", "value", &float_text(value)));
            out.push(property("axis_mode", "axis-mode", mode));
        }
        "button" => out.push(property("bool", "value", bool_text(value))),
        "hat" => out.push(property("hat_direction", "value", &hat_text(value))),
        _ => {}
    }
    if input_type != "axis" && mode != "absolute" {
        out.push(property("axis_mode", "axis-mode", mode));
    }
}

fn text_field(f: &StepFields, name: &str) -> String {
    f.get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The element of a step from its Python attributes (`to_xml`); `unfinished` steps are
/// marked.
fn step_element(tag: &str, f: &StepFields) -> Element {
    let null = Value::Null;
    let get = |n: &str| f.get(n).unwrap_or(&null);
    let mut e = Element::new("macro-action");
    e.set_attribute("type", tag);
    let mut props = Vec::new();
    let mut unfinished = false;
    match tag {
        "joystick" => {
            let guid = text_field(f, "device_guid");
            unfinished = guid == ZERO_UUID;
            let t = text_field(f, "input_type");
            props.push(property("uuid", "device-guid", &guid));
            props.push(property("input_type", "input-type", &t));
            props.push(property("int", "input-id", &int_text(get("input_id"))));
            value_props(f, &t, &mut props);
        }
        "key" => {
            if let Some(key) = get("key").as_array() {
                props.push(property("int", "scan-code", &int_text(&key[1])));
                props.push(property("bool", "is-extended", bool_text(&key[2])));
            } else {
                unfinished = true;
            }
            props.push(property("bool", "is-pressed", bool_text(get("is_pressed"))));
        }
        "logical-device" => {
            let t = text_field(f, "_input_type");
            props.push(property("input_type", "input-type", &t));
            if get("_input_id").is_null() {
                unfinished = true;
            } else {
                props.push(property("int", "input-id", &int_text(get("_input_id"))));
            }
            if let Some(uid) = get("_uid").as_str().filter(|u| !u.is_empty()) {
                e.set_attribute("uid", uid);
            }
            value_props(f, &t, &mut props);
        }
        "osc" => {
            let t = text_field(f, "input_type");
            match get("uid").as_str().filter(|u| !u.is_empty()) {
                Some(uid) => e.set_attribute("uid", uid),
                None => unfinished = true,
            }
            props.push(property("input_type", "input-type", &t));
            props.push(if t == "axis" {
                property("float", "value", &float_text(get("value")))
            } else {
                property("bool", "value", bool_text(get("value")))
            });
        }
        "mouse-button" => {
            props.push(property("string", "button", &text_field(f, "button")));
            props.push(property("bool", "is-pressed", bool_text(get("is_pressed"))));
        }
        "mouse-motion" => {
            props.push(property("int", "dx", &int_text(get("dx"))));
            props.push(property("int", "dy", &int_text(get("dy"))));
        }
        "pause" => props.push(property("float", "duration", &float_text(get("duration")))),
        "vjoy" => {
            let t = text_field(f, "input_type");
            props.push(property("int", "vjoy-id", &int_text(get("vjoy_id"))));
            props.push(property("input_type", "input-type", &t));
            props.push(property("int", "input-id", &int_text(get("input_id"))));
            value_props(f, &t, &mut props);
        }
        _ => {}
    }
    if unfinished {
        e.set_attribute("unfinished", "true");
    }
    e.children = props.into_iter().map(Node::Element).collect();
    e
}

/// A new step as its kind's `create()` makes it (the world only for the two kinds that
/// start on an existing control).
fn created(tag: &str, world: &dyn MacroWorld) -> Result<(StepFields, usize), PyError> {
    // The edits the constructor itself noted (a Logical Device step on a control sets its
    // number and uid after the first values: Python's `EditNoted` counted both).
    let mut noted = 0;
    let mut f = StepFields::new();
    let mut put = |k: &str, v: Value| {
        f.insert(k.to_owned(), v);
    };
    match tag {
        "joystick" => {
            put("device_guid", json!(ZERO_UUID));
            put("input_type", json!("button"));
            put("input_id", json!(0));
            put("value", json!(true));
            put("axis_mode", json!("absolute"));
        }
        "key" => {
            put("key", Value::Null);
            put("is_pressed", json!(true));
        }
        "logical-device" => match world.logical_first() {
            None => {
                put("_input_type", json!("button"));
                put("_input_id", Value::Null);
                put("_uid", Value::Null);
                put("value", json!(true));
                put("axis_mode", json!("absolute"));
            }
            Some((t, id, value)) => {
                let uid = world.logical_uid(&t, id);
                noted = 1 + usize::from(uid.is_some());
                put("_uid", uid.map_or(Value::Null, |u| json!(u)));
                put("_input_type", json!(t));
                put("_input_id", json!(id));
                put("value", value);
                put("axis_mode", json!("absolute"));
            }
        },
        "osc" => match world.osc_rows().into_iter().next() {
            None => {
                put("uid", Value::Null);
                put("input_type", json!("button"));
                put("value", json!(true));
            }
            Some((uid, _, t)) => {
                put("uid", json!(uid));
                if t == "axis" {
                    put("input_type", json!("axis"));
                    put("value", num(0.0));
                } else {
                    put("input_type", json!("button"));
                    put("value", json!(true));
                }
            }
        },
        "mouse-button" => {
            put("button", json!("Left"));
            put("is_pressed", json!(true));
        }
        "mouse-motion" => {
            put("dx", json!(0));
            put("dy", json!(0));
        }
        "pause" => put("duration", num(0.0)),
        "vjoy" => {
            put("vjoy_id", json!(1));
            put("input_type", json!("button"));
            put("input_id", json!(1));
            put("value", json!(true));
            put("axis_mode", json!("absolute"));
        }
        other => return Err(key_error(other)),
    }
    Ok((f, noted))
}

/// A field the editor sends back, as the step holds it (Python `_py_value`).
fn py_value(name: &str, value: &Value, world: &dyn MacroWorld) -> Result<Value, PyError> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    let lower = |what: &str| -> Result<String, PyError> {
        value
            .as_str()
            .map(gremlin_core::pytext::lower)
            .ok_or_else(|| {
                py_error(
                    "AttributeError",
                    format!("'{}' object has no attribute '{what}'", type_name(value)),
                )
            })
    };
    Ok(match name {
        "device_guid" => {
            let text = value.as_str().ok_or_else(|| {
                py_error(
                    "AttributeError",
                    format!("'{}' object has no attribute 'replace'", type_name(value)),
                )
            })?;
            json!(py_uuid(text)
                .ok_or_else(|| py_error("ValueError", "badly formed hexadecimal UUID string"))?)
        }
        "input_type" | "_input_type" => {
            let text = lower("lower")?;
            if !INPUT_TYPES.contains(&text.as_str()) {
                return Err(gremlin_error("Invalid type in lookup"));
            }
            json!(text)
        }
        "value" => match value.as_object() {
            Some(o) => {
                let hat = o.get("hat").ok_or_else(|| key_error("hat"))?;
                let text = hat
                    .as_str()
                    .map(gremlin_core::pytext::lower)
                    .filter(|t| HAT_DIRECTIONS.contains(&t.as_str()))
                    .ok_or_else(|| gremlin_error("Invalid HatDirection in lookup"))?;
                json!({ "hat": text })
            }
            None => value.clone(),
        },
        "axis_mode" => {
            let text = lower("lower")?;
            if text != "absolute" && text != "relative" {
                return Err(gremlin_error("Invalid AxisMode in lookup"));
            }
            json!(text)
        }
        "button" => {
            let ok = value.as_str().filter(|t| MOUSE_BUTTONS.contains(t));
            json!(ok.ok_or_else(|| gremlin_error("Invalid type in lookup"))?)
        }
        "key" => {
            let a = value.as_array();
            let scan = a
                .and_then(|a| a.get(1))
                .and_then(Value::as_i64)
                .ok_or_else(|| py_error("TypeError", "int() argument must be a number"))?;
            let ext = a.and_then(|a| a.get(2)).is_some_and(truthy);
            let scan = u32::try_from(scan)
                .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
            let name = world
                .key(scan, ext)
                .map_err(|text| gremlin_py_error("KeyboardError", &text))?;
            json!([name, scan, ext])
        }
        _ => value.clone(),
    })
}

/// Sets the fields in order, as `_set_fields` does; how many changed a value (the edits
/// Python's `EditNoted` assignments noted), and the error that stopped it.
fn set_fields(
    f: &mut StepFields,
    new: &StepFields,
    world: &dyn MacroWorld,
) -> (usize, Option<PyError>) {
    let mut noted = 0;
    for (name, value) in new {
        let value = match py_value(name, value, world) {
            Ok(v) => v,
            Err(e) => return (noted, Some(e)),
        };
        // The first set of an attribute the step doesn't have notes no edit.
        if f.get(name).is_some_and(|old| !py_eq(old, &value)) {
            noted += 1;
        }
        f.insert(name.clone(), value);
    }
    (noted, None)
}

// ---- the macro's own settings ----------------------------------------------------------------

struct MacroData {
    repeat_mode: &'static str,
    count: i64,
    delay: f64,
    exclusive: bool,
    preemptive: bool,
}

fn profile_error(text: String) -> PyError {
    gremlin_py_error("ProfileError", &text)
}

fn read_macro(action: &Element) -> Result<MacroData, PyError> {
    let exclusive = bool_prop(action, "is-exclusive").map_err(profile_error)?;
    let preemptive = match first_property(action, "is-preemptive") {
        None => false,
        Some(_) => bool_prop(action, "is-preemptive").map_err(profile_error)?,
    };
    let text = text_prop(action, "repeat-mode", "string").map_err(profile_error)?;
    let repeat_mode = match gremlin_core::pytext::lower(&text).as_str() {
        "single" => "Single",
        "count" => "Count",
        "toggle" => "Toggle",
        "hold" => "Hold",
        _ => return Err(gremlin_error(&format!("Invalid macro repeat mode: {text}"))),
    };
    Ok(MacroData {
        repeat_mode,
        count: int_prop(action, "repeat-count").map_err(profile_error)?,
        delay: float_prop(action, "repeat-delay").map_err(profile_error)?,
        exclusive,
        preemptive,
    })
}

/// Python `list.insert(row, x)`'s place.
fn insert_place(row: i64, len: usize) -> usize {
    let len = i64::try_from(len).unwrap_or(i64::MAX);
    let at = if row < 0 {
        (len + row).max(0)
    } else {
        row.min(len)
    };
    usize::try_from(at).unwrap_or(0)
}

/// Python's list index (negative from the end); None when out of range.
fn index_of(row: i64, len: usize) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let at = if row < 0 { len + row } else { row };
    (0..len)
        .contains(&at)
        .then(|| usize::try_from(at).unwrap_or(0))
}

/// Applies the edits: the change to the element (counted once by the profile) and the
/// rest of the count (`_pad`: at least `total` edits).
fn commit(m: &mut ProfileModel, id: &str, total: usize, change: Option<Change<'_>>) {
    let mut left = total;
    if let Some(change) = change {
        m.edit_action(id, change);
        left = left.saturating_sub(1);
    }
    for _ in 0..left {
        m.note_edit();
    }
}

/// A change to the macro's element.
type Change<'a> = Box<dyn FnOnce(&mut Element) + 'a>;

/// The step the key names: its place in the list or a step taken out.
enum Place {
    At(usize),
    Gone,
}

/// Registers Macro's calls with the backend: its typed calls, and its hooks for the
/// editor's opening and closing. The calls, for the program's recorder (`queue_event`,
/// `queue_osc`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn MacroWorld>) -> Arc<MacroTag> {
    let tag = Arc::new(MacroTag::new(world));
    backend.set_family(Arc::clone(&tag));
    backend.register_tag("macro", tag.clone());
    tag
}

impl RustEditorBackend {
    /// Macro's calls ([`register`]).
    pub fn macro_tag(&self) -> Result<Arc<MacroTag>, PyError> {
        self.family()
    }
}

impl MacroTag {
    pub fn new(world: Arc<dyn MacroWorld>) -> Self {
        Self {
            world,
            states: Mutex::new(HashMap::new()),
            keys: AtomicU64::new(1),
            tokens: AtomicU64::new(1),
        }
    }

    fn state_made(&self, handle: Handle) {
        if lock(&self.states).contains_key(&handle) {
            return;
        }
        // Read outside the lock: the world may be slow.
        let (events, timings) = self.world.record_defaults();
        let holder = self.world.new_holder();
        let config = RecordDefaults {
            events,
            timings,
            holder,
        };
        lock(&self.states)
            .entry(handle)
            .or_insert_with(|| EditorState {
                config,
                ..EditorState::default()
            });
    }

    fn with_state<T>(&self, handle: Handle, f: impl FnOnce(&mut EditorState) -> T) -> T {
        self.state_made(handle);
        let mut states = lock(&self.states);
        f(states.entry(handle).or_default())
    }

    fn next_key(&self) -> u64 {
        self.keys.fetch_add(1, Ordering::Relaxed)
    }

    /// What the outside world gives the editor (lists, key names, clocks, the Logical
    /// Device identifiers, highlighting and the mouse hook).
    pub fn world(&self) -> &dyn MacroWorld {
        &*self.world
    }

    /// `macro_config`: the recording thresholds as they are now.
    pub fn record_settings(&self) -> RecordSettings {
        let (min_change, min_interval) = self.world.record_settings();
        RecordSettings {
            min_change,
            min_interval,
        }
    }

    /// `macro_init`: the record settings the editor was made with, and the thresholds now.
    pub fn init(&self, cx: &CallCx<'_>) -> MacroInit {
        let config = self.with_state(cx.record.handle, |s| s.config.clone());
        MacroInit {
            events: config.events,
            timings: config.timings,
            holder: config.holder,
            settings: self.record_settings(),
        }
    }

    /// `macro_read`: the macro's settings and its number of steps.
    pub fn read(&self, cx: &CallCx<'_>) -> Result<MacroSettings, PyError> {
        cx.with_action(|m, id| {
            let a = m.action(id).ok_or_else(|| key_error(id))?;
            let d = read_macro(a)?;
            Ok(MacroSettings {
                repeat_mode: d.repeat_mode,
                count: d.count,
                delay: d.delay,
                exclusive: d.exclusive,
                preemptive: d.preemptive,
                steps: step_positions(a).len(),
            })
        })
    }

    /// `macro_orphaned`: the editor was deleted while recording (its record stays).
    pub fn orphaned(&self, cx: &CallCx<'_>) {
        self.with_state(cx.record.handle, |s| s.orphan = true);
    }

    /// A step the spec makes (Python `_new_step`): the element and the edits its
    /// assignments noted.
    fn new_step(&self, handle: Handle, spec: &NewStep) -> Result<(Element, usize), PyError> {
        let world = &*self.world;
        match spec {
            NewStep::Create { tag, fields } => {
                let (mut f, made_edits) = created(tag, world)?;
                let changed: StepFields = fields
                    .iter()
                    .filter(|(k, v)| f.get(*k).is_none_or(|now| !py_eq(now, v)))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let (noted, error) = set_fields(&mut f, &changed, world);
                if let Some(e) = error {
                    return Err(e);
                }
                Ok((step_element(tag, &f), noted + made_edits))
            }
            NewStep::Pause { duration } => {
                let mut f = StepFields::new();
                f.insert("duration".into(), num(*duration));
                Ok((step_element("pause", &f), 0))
            }
            NewStep::Recorded { token } => {
                let token = *token;
                let entry = self
                    .with_state(handle, |s| s.events.remove(&token))
                    .ok_or_else(|| py_error("KeyError", token.to_string()))?;
                Ok((self.recorded_step(entry)?, 0))
            }
        }
    }

    /// The step the recorder made of a queued event (Python `_recorded_step`).
    fn recorded_step(&self, entry: Entry) -> Result<Element, PyError> {
        let mut f = StepFields::new();
        let mut put = |k: &str, v: Value| {
            f.insert(k.to_owned(), v);
        };
        let tag = match entry {
            Entry::Osc(uid, kind, value) => {
                put("uid", json!(uid));
                if kind == "axis" {
                    put("input_type", json!("axis"));
                    put("value", num(value.as_f64().unwrap_or(0.0)));
                } else {
                    put("input_type", json!("button"));
                    put("value", json!(truthy(&value)));
                }
                "osc"
            }
            Entry::Event(event) => {
                let kind = event
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let pressed = event
                    .get("pressed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let guid = event
                    .get("guid")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let id = event.get("id").and_then(Value::as_i64).unwrap_or(0);
                match kind {
                    "key" => {
                        let scan = event.get("scan").and_then(Value::as_i64).unwrap_or(0);
                        let ext = event.get("ext").and_then(Value::as_bool).unwrap_or(false);
                        let scan = u32::try_from(scan)
                            .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
                        let name = self
                            .world
                            .key(scan, ext)
                            .map_err(|text| gremlin_py_error("KeyboardError", &text))?;
                        put("key", json!([name, scan, ext]));
                        put("is_pressed", json!(pressed));
                        "key"
                    }
                    "mouse" => {
                        put(
                            "button",
                            event.get("button").cloned().unwrap_or(Value::Null),
                        );
                        put("is_pressed", json!(pressed));
                        "mouse-button"
                    }
                    other => {
                        put("device_guid", json!(py_uuid(guid).unwrap_or_default()));
                        put("input_type", json!(other));
                        put("input_id", json!(id));
                        put("axis_mode", json!("absolute"));
                        let value = match other {
                            "button" => json!(pressed),
                            _ => event.get("value").cloned().unwrap_or(Value::Null),
                        };
                        let value = if other == "hat" {
                            json!({ "hat": value })
                        } else {
                            value
                        };
                        put("value", value);
                        "joystick"
                    }
                }
            }
        };
        Ok(step_element(tag, &f))
    }

    /// `macro_write`: the macro's settings the editor changed (Python attribute names, in
    /// the order sent), the new steps it made (kept until `insert` puts them in the list),
    /// and the rule's edit count (`_pad`: at least `expected` edits are noted).
    pub fn write(
        &self,
        cx: &CallCx<'_>,
        fields: &StepFields,
        new: &[NewStep],
        expected: usize,
    ) -> Result<(), PyError> {
        let handle = cx.record.handle;
        // The settings, in the order the editor sent them.
        let current =
            cx.with_action(|m, id| read_macro(m.action(id).ok_or_else(|| key_error(id))?))?;
        let mut noted = 0;
        let mut updates: Vec<(&'static str, &'static str, String)> = Vec::new();
        let mut failure: Option<PyError> = None;
        for (name, value) in fields {
            let step = match name.as_str() {
                "repeat_mode" => {
                    let text = value.as_str().unwrap_or_default();
                    match ["Single", "Count", "Toggle", "Hold"]
                        .iter()
                        .find(|m| **m == text)
                    {
                        Some(mode) => {
                            if current.repeat_mode != *mode {
                                noted += 1;
                            }
                            ("repeat-mode", "string", (*mode).to_owned())
                        }
                        None => {
                            failure = Some(key_error(text));
                            break;
                        }
                    }
                }
                "count" => {
                    if value.as_i64() != Some(current.count) {
                        noted += 1;
                    }
                    ("repeat-count", "int", int_text(value))
                }
                "delay" => {
                    if value.as_f64() != Some(current.delay) {
                        noted += 1;
                    }
                    ("repeat-delay", "float", float_text(value))
                }
                "is_exclusive" => {
                    if truthy(value) != current.exclusive {
                        noted += 1;
                    }
                    ("is-exclusive", "bool", bool_text(value).to_owned())
                }
                "is_preemptive" => {
                    if truthy(value) != current.preemptive {
                        noted += 1;
                    }
                    ("is-preemptive", "bool", bool_text(value).to_owned())
                }
                other => {
                    failure = Some(py_error(
                        "AttributeError",
                        format!("no macro setting '{other}'"),
                    ));
                    break;
                }
            };
            updates.push(step);
        }
        let mut made = Vec::new();
        if failure.is_none() {
            for spec in new {
                match self.new_step(handle, spec) {
                    Ok((element, edits)) => {
                        noted += edits;
                        made.push(element);
                    }
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                }
            }
        }
        let total = if failure.is_some() {
            noted
        } else {
            noted.max(expected)
        };
        let changed = !updates.is_empty();
        cx.with_action(|m, id| {
            let change: Option<Change<'_>> = changed.then(|| {
                Box::new(move |a: &mut Element| {
                    for (name, kind, text) in &updates {
                        set_property(a, name, kind, text);
                    }
                }) as Change<'_>
            });
            commit(m, id, total, change);
            Ok(())
        })?;
        self.with_state(handle, |s| {
            let pending = s.pending.get_or_insert_with(VecDeque::new);
            pending.extend(made);
        });
        match failure {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// `macro_steps`: a new key for every step in the list, with its kind's tag (the list
    /// model's step models).
    pub fn steps(&self, cx: &CallCx<'_>) -> Result<Vec<(u64, String)>, PyError> {
        let handle = cx.record.handle;
        let tags: Vec<String> = cx.with_action(|m, id| {
            let a = m.action(id).ok_or_else(|| key_error(id))?;
            Ok(step_positions(a)
                .iter()
                .map(|p| match &a.children[*p] {
                    Node::Element(e) => step_fields(e, &*self.world).0,
                    Node::Text(_) => String::new(),
                })
                .collect())
        })?;
        let made = self.with_state(handle, |s| {
            s.slots.resize_with(tags.len(), Vec::new);
            s.slots.truncate(tags.len());
            let mut out = Vec::new();
            for (place, tag) in tags.iter().enumerate() {
                let key = self.next_key();
                s.slots[place].push(key);
                out.push((key, tag.clone()));
            }
            out
        });
        Ok(made)
    }

    /// `macro_insert`: the next new step `write` made goes into the list at `row` (Python
    /// `list.insert`); its key and tag.
    pub fn insert(&self, cx: &CallCx<'_>, row: i64) -> Result<(u64, String), PyError> {
        let handle = cx.record.handle;
        let step = self.with_state(handle, |s| match s.pending.as_mut() {
            None => Err(key_error("pending")),
            Some(p) => p
                .pop_front()
                .ok_or_else(|| py_error("IndexError", "pop from empty list")),
        })?;
        let tag = step.attribute("type").unwrap_or_default().to_owned();
        let key = self.next_key();
        let at = cx.with_action(|m, id| {
            let mut place = 0;
            m.edit_action_unnoted(id, |a| {
                let positions = step_positions(a);
                place = insert_place(row, positions.len());
                let at = positions.get(place).copied().unwrap_or(a.children.len());
                a.children.insert(at, Node::Element(step));
            })
            .ok_or_else(|| key_error(id))?;
            Ok(place)
        })?;
        self.with_state(handle, |s| {
            let at = at.min(s.slots.len());
            s.slots.insert(at, vec![key]);
        });
        Ok((key, tag))
    }

    /// `macro_remove`: the step at `row` leaves the list (its step models still read and
    /// write it).
    pub fn remove(&self, cx: &CallCx<'_>, row: i64) -> Result<(), PyError> {
        let handle = cx.record.handle;
        let removed = cx.with_action(|m, id| {
            let len = step_positions(m.action(id).ok_or_else(|| key_error(id))?).len();
            let place = index_of(row, len)
                .ok_or_else(|| py_error("IndexError", "list assignment index out of range"))?;
            let mut taken = None;
            m.edit_action_unnoted(id, |a| {
                let at = step_positions(a)[place];
                if let Node::Element(e) = a.children.remove(at) {
                    taken = Some(e);
                }
            });
            Ok((place, taken))
        })?;
        let (place, taken) = removed;
        self.with_state(handle, |s| {
            if place < s.slots.len() {
                let keys = s.slots.remove(place);
                if let Some(e) = taken {
                    for key in keys {
                        s.gone.insert(key, e.clone());
                    }
                }
            }
        });
        Ok(())
    }

    /// `macro_move`: the step at `source` moves to before `destination` (Qt's move rows).
    pub fn move_step(&self, cx: &CallCx<'_>, source: i64, destination: i64) -> Result<(), PyError> {
        let handle = cx.record.handle;
        let (from, to) = cx.with_action(|m, id| {
            let len = step_positions(m.action(id).ok_or_else(|| key_error(id))?).len();
            let from = index_of(source, len)
                .ok_or_else(|| py_error("IndexError", "pop index out of range"))?;
            let target = if destination > source {
                destination - 1
            } else {
                destination
            };
            let to = insert_place(target, len - 1);
            m.edit_action_unnoted(id, |a| {
                let at = step_positions(a)[from];
                let step = a.children.remove(at);
                let positions = step_positions(a);
                let at = positions.get(to).copied().unwrap_or(a.children.len());
                a.children.insert(at, step);
            });
            Ok((from, to))
        })?;
        self.with_state(handle, |s| {
            if from < s.slots.len() {
                let slot = s.slots.remove(from);
                let to = to.min(s.slots.len());
                s.slots.insert(to, slot);
            }
        });
        Ok(())
    }

    /// Where a step key is now.
    fn place_of(&self, handle: Handle, key: u64) -> Result<Place, PyError> {
        self.with_state(handle, |s| {
            if let Some(place) = s.slots.iter().position(|keys| keys.contains(&key)) {
                Ok(Place::At(place))
            } else if s.gone.contains_key(&key) {
                Ok(Place::Gone)
            } else {
                Err(py_error("KeyError", key.to_string()))
            }
        })
    }

    /// `step_read`: the step `key` names, as its tag and fields (a step kept as saved:
    /// "unreadable" and its problem).
    pub fn step_read(&self, cx: &CallCx<'_>, key: u64) -> Result<(String, StepFields), PyError> {
        let handle = cx.record.handle;
        let world = &*self.world;
        let element = match self.place_of(handle, key)? {
            Place::At(place) => cx.with_action(|m, id| {
                let a = m.action(id).ok_or_else(|| key_error(id))?;
                step_at(a, place)
                    .cloned()
                    .ok_or_else(|| py_error("KeyError", key.to_string()))
            })?,
            Place::Gone => self.with_state(handle, |s| s.gone[&key].clone()),
        };
        Ok(step_fields(&element, world))
    }

    /// `step_write`: the fields the editor changed on the step `key`, in order, and the
    /// rule's edit count (at least `expected` edits are noted).
    pub fn step_write(
        &self,
        cx: &CallCx<'_>,
        key: u64,
        new: &StepFields,
        expected: usize,
    ) -> Result<(), PyError> {
        let handle = cx.record.handle;
        let world = &*self.world;
        let place = self.place_of(handle, key)?;
        let element = match &place {
            Place::At(p) => cx.with_action(|m, id| {
                let a = m.action(id).ok_or_else(|| key_error(id))?;
                step_at(a, *p)
                    .cloned()
                    .ok_or_else(|| py_error("KeyError", key.to_string()))
            })?,
            Place::Gone => self.with_state(handle, |s| s.gone[&key].clone()),
        };
        let (tag, mut f) = step_fields(&element, world);
        let (noted, failure) = set_fields(&mut f, new, world);
        // A step kept as saved is held whole: only its tag's fields can be set.
        let written = (tag != "unreadable").then(|| step_element(&tag, &f));
        let total = if failure.is_some() {
            noted
        } else {
            noted.max(expected)
        };
        match (&place, written) {
            (Place::At(p), Some(written)) if noted > 0 => {
                let p = *p;
                cx.with_action(|m, id| {
                    commit(
                        m,
                        id,
                        total,
                        Some(Box::new(move |a: &mut Element| {
                            let at = step_positions(a)[p];
                            a.children[at] = Node::Element(written);
                        })),
                    );
                    Ok(())
                })?;
            }
            (Place::Gone, Some(written)) => {
                self.with_state(handle, |s| {
                    if let Some(e) = s.gone.get_mut(&key) {
                        *e = written;
                    }
                });
                cx.with_action(|m, id| {
                    commit(m, id, total, None);
                    Ok(())
                })?;
            }
            _ => {
                cx.with_action(|m, id| {
                    commit(m, id, total, None);
                    Ok(())
                })?;
            }
        }
        match failure {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// The rules' `config.set` line, `name=value`: a list of type names for
    /// "record-event-types" (`['axis', 'button']`), else `True` / `False`.
    pub fn config_set(&self, text: &str) -> Result<(), PyError> {
        let (name, value) = text.split_once('=').ok_or_else(|| {
            py_error(
                "ValueError",
                "not enough values to unpack (expected 2, got 1)",
            )
        })?;
        let value = if name == "record-event-types" {
            json!(literal_list(value)?)
        } else {
            json!(value == "True")
        };
        self.world.config_set(name, value);
        Ok(())
    }

    /// The rules' `showNotification` line, `title|text`.
    pub fn show_notification(&self, cx: &CallCx<'_>, text: &str) -> Result<(), PyError> {
        let (title, message) = text.split_once('|').ok_or_else(|| {
            py_error(
                "ValueError",
                "not enough values to unpack (expected 2, got 1)",
            )
        })?;
        cx.port()
            .send(gremlin_core::notices::Notice::ShowNotification {
                title: title.to_owned(),
                text: message.to_owned(),
            });
        Ok(())
    }

    /// The rules' `listener.connect` / `listener.disconnect` lines: the editor's listener
    /// to the input events of `kind`.
    pub fn listener(&self, cx: &CallCx<'_>, connect: bool, kind: &str) -> Result<(), PyError> {
        if !LISTENER_KINDS.contains(&kind) {
            return Err(py_error(
                "AttributeError",
                format!("'EventListener' object has no attribute '{kind}_event'"),
            ));
        }
        self.world.listener(connect, kind, cx.record.handle);
        Ok(())
    }

    /// `ident_fields`: the (type, id) of the Logical Device `InputIdentifier` at `address`
    /// (none for no object).
    pub fn ident_fields(&self, address: u64) -> Option<(String, i64)> {
        if address == 0 {
            return None;
        }
        self.world.identifier_fields(address)
    }

    /// The rules' `osc.add_recorder` / `osc.remove_recorder` lines.
    pub fn osc_recorder(&self, cx: &CallCx<'_>, add: bool) {
        self.world.osc_recorder(add, cx.record.handle);
    }

    // ---- the recorder's side ---------------------------------------------------------------

    /// What an input listener calls for an event (any thread): an event the program made
    /// itself (`synthetic`) is not recorded; the rest reaches the editor on the Qt thread
    /// (Python `_queue_event_recording`). `event` is the event as `recordEvent` takes it.
    pub fn queue_event(self: &Arc<Self>, handle: Handle, event: Value) {
        if event
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return;
        }
        let me = Arc::clone(self);
        self.world
            .post(Box::new(move || me.record_event(handle, event)));
    }

    /// What the OSC runtime calls for a message (any thread; Python
    /// `_queue_osc_recording`).
    pub fn queue_osc(self: &Arc<Self>, handle: Handle, uid: &str, kind: &str, value: Value) {
        let me = Arc::clone(self);
        let (uid, kind) = (uid.to_owned(), kind.to_owned());
        self.world
            .post(Box::new(move || me.record_osc(handle, uid, kind, value)));
    }

    fn record_event(&self, handle: Handle, event: Value) {
        self.deliver(
            handle,
            Entry::Event(event.clone()),
            "recordEvent",
            vec![event],
        );
    }

    fn record_osc(&self, handle: Handle, uid: String, kind: String, value: Value) {
        let number = if kind == "axis" {
            value.as_f64().unwrap_or(0.0)
        } else {
            f64::from(u8::from(truthy(&value)))
        };
        let args = vec![json!(uid), json!(kind), num(number)];
        self.deliver(handle, Entry::Osc(uid, kind, value), "recordOsc", args);
    }

    /// A queued event to the editor (Python `_deliver`). An editor deleted while recording
    /// still has its listeners: its rules decide.
    fn deliver(&self, handle: Handle, entry: Entry, slot: &str, args: Vec<Value>) {
        let orphan = {
            let states = lock(&self.states);
            match states.get(&handle) {
                None => return,
                Some(s) => s.orphan,
            }
        };
        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        lock(&self.states)
            .entry(handle)
            .or_default()
            .events
            .insert(token, entry);
        let mut all = vec![json!(token)];
        all.extend(args.iter().cloned());
        let alive = self.world.invoke_editor(handle, slot, all);
        if let Some(s) = lock(&self.states).get_mut(&handle) {
            s.events.remove(&token);
        }
        if !alive && orphan {
            let (kind, payload) = if slot == "recordEvent" {
                ("event", args.first().cloned().unwrap_or(Value::Null))
            } else {
                ("osc", Value::Array(args))
            };
            self.world.orphan_record(handle, kind, payload);
        }
    }

    /// A queued event for the editor, as a test (or a listener that has the token) seeds
    /// it.
    #[cfg(test)]
    fn seed_event(&self, handle: Handle, token: u64, entry: Entry) {
        self.with_state(handle, |s| {
            s.events.insert(token, entry);
        });
    }
}

/// Python `ast.literal_eval` of a list of strings (`['axis', 'button']`).
fn literal_list(text: &str) -> Result<Vec<String>, PyError> {
    let bad = || py_error("ValueError", "malformed node or string");
    let inner = text
        .trim()
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .ok_or_else(bad)?;
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let quoted = ['\'', '"']
            .iter()
            .find_map(|q| item.strip_prefix(*q).and_then(|t| t.strip_suffix(*q)))
            .ok_or_else(bad)?;
        out.push(quoted.to_owned());
    }
    Ok(out)
}

impl TagCalls for MacroTag {
    fn opened(&self, cx: &CallCx<'_>) {
        self.state_made(cx.record.handle);
    }

    fn closed(&self, record: &Record) -> bool {
        let mut states = lock(&self.states);
        if states.get(&record.handle).is_some_and(|s| s.orphan) {
            return true;
        }
        states.remove(&record.handle);
        false
    }

    /// Macro has no string-named calls: the editor uses [`MacroTag`]'s typed methods
    /// ([`RustEditorBackend::macro_tag`]); this tag keeps only its hooks.
    fn call(
        &self,
        _cx: &CallCx<'_>,
        _name: &str,
        _args: &[Value],
    ) -> Option<Result<Value, PyError>> {
        None
    }
}

/// A recorded `macro_world` step (`[what, ...]`) over the world, as Python's backend
/// answered it.
#[cfg(test)]
fn golden_world(w: &dyn MacroWorld, args: &[Value]) -> Result<Value, PyError> {
    let what = arg_str(args, 0)?;
    Ok(match what {
        "label" => {
            json!(w.joystick_label(arg_str(args, 1)?, arg_str(args, 2)?, arg_i64(args, 3)?))
        }
        "logical_uid" => w
            .logical_uid(arg_str(args, 1)?, arg_i64(args, 2)?)
            .map_or(Value::Null, |u| json!(u)),
        "logical_ident" => w
            .logical_ident(arg_str(args, 1)?)
            .map_or(Value::Null, |(t, i)| json!([t, i])),
        "logical_first" => w
            .logical_first()
            .map_or(Value::Null, |(t, i, v)| json!([t, i, v])),
        "osc_rows" => Value::Array(
            w.osc_rows()
                .into_iter()
                .map(|(uid, label, t)| json!([uid, label, t]))
                .collect(),
        ),
        "first_claimed" => w
            .first_claimed()
            .map_or(Value::Null, |(v, t, i)| json!([v, t, i])),
        "key" => {
            let scan = u32::try_from(arg_i64(args, 2)?)
                .map_err(|_| gremlin_py_error("KeyboardError", "Invalid scan code"))?;
            let ext = args.get(3).is_some_and(truthy);
            match w.key(scan, ext) {
                Ok(name) => json!([name, scan, ext]),
                Err(text) => json!({ "error": text }),
            }
        }
        other => return Err(key_error(other)),
    })
}

/// A recorded new-step spec (`{"make": ...}`) as [`NewStep`].
#[cfg(test)]
fn golden_new_step(spec: &Value) -> Result<NewStep, PyError> {
    let make = spec
        .get("make")
        .and_then(Value::as_str)
        .ok_or_else(|| key_error("make"))?;
    Ok(match make {
        "create" => NewStep::Create {
            tag: spec
                .get("tag")
                .and_then(Value::as_str)
                .ok_or_else(|| key_error("tag"))?
                .to_owned(),
            fields: spec
                .get("f")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| key_error("f"))?,
        },
        "pause" => NewStep::Pause {
            duration: spec
                .get("duration")
                .and_then(Value::as_f64)
                .unwrap_or(f64::NAN),
        },
        _ => NewStep::Recorded {
            token: spec
                .get("token")
                .and_then(Value::as_u64)
                .ok_or_else(|| key_error("token"))?,
        },
    })
}

/// Macro's recorded golden steps over its typed calls (`action_editor_backend/tests.rs`
/// `golden_call`); None for a name that isn't Macro's.
#[cfg(test)]
pub(crate) fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, PyError>> {
    let known = matches!(
        name,
        "macro_init"
            | "macro_config"
            | "macro_read"
            | "macro_write"
            | "macro_steps"
            | "macro_insert"
            | "macro_remove"
            | "macro_move"
            | "step_read"
            | "step_write"
            | "macro_world"
            | "macro_clock"
            | "macro_ident"
            | "macro_orphaned"
            | "ident_fields"
            | "config.set"
            | "showNotification"
            | "highlight.hold"
            | "highlight.release"
            | "listener.connect"
            | "listener.disconnect"
            | "mouse_hook.acquire"
            | "mouse_hook.release"
            | "osc.add_recorder"
            | "osc.remove_recorder"
    );
    // Python's backend answered these only for a Macro editor (its `register_tag`).
    let is_macro = backend.record(handle).is_some_and(|r| r.tag == "macro");
    if !known || !is_macro {
        return None;
    }
    let answer = backend.on_editor(handle, |cx| {
        let tag = cx.backend.macro_tag()?;
        let null = |()| Value::Null;
        match name {
            "macro_init" => {
                let init = tag.init(cx);
                Ok(json!({
                    "events": init.events,
                    "timings": init.timings,
                    "holder": init.holder,
                    "min_change": num(init.settings.min_change),
                    "min_interval": num(init.settings.min_interval),
                }))
            }
            "macro_config" => {
                let s = tag.record_settings();
                Ok(json!({ "min_change": num(s.min_change), "min_interval": num(s.min_interval) }))
            }
            "macro_read" => tag.read(cx).map(|d| {
                json!({
                    "repeat_mode": d.repeat_mode,
                    "count": d.count,
                    "delay": num(d.delay),
                    "is_exclusive": d.exclusive,
                    "is_preemptive": d.preemptive,
                    "steps": d.steps,
                })
            }),
            "macro_write" => {
                let fields = args
                    .first()
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let specs = args
                    .get(1)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let expected = usize::try_from(arg_i64(args, 2)?).unwrap_or(0);
                let mut new = Vec::new();
                for spec in &specs {
                    new.push(golden_new_step(spec)?);
                }
                tag.write(cx, &fields, &new, expected).map(null)
            }
            "macro_steps" => tag
                .steps(cx)
                .map(|keys| Value::Array(keys.into_iter().map(|(k, t)| json!([k, t])).collect())),
            "macro_insert" => tag
                .insert(cx, arg_i64(args, 0)?)
                .map(|(k, t)| json!([k, t])),
            "macro_remove" => tag.remove(cx, arg_i64(args, 0)?).map(null),
            "macro_move" => tag
                .move_step(cx, arg_i64(args, 0)?, arg_i64(args, 1)?)
                .map(null),
            "step_read" => {
                let key = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                tag.step_read(cx, key)
                    .map(|(t, f)| json!({ "tag": t, "f": f }))
            }
            "step_write" => {
                let key = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                let new = args
                    .get(1)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let expected = usize::try_from(arg_i64(args, 2)?).unwrap_or(0);
                tag.step_write(cx, key, &new, expected).map(null)
            }
            "macro_world" => golden_world(tag.world(), args),
            "macro_clock" => match arg_str(args, 0)? {
                "monotonic" => Ok(num(tag.world().clock_monotonic())),
                _ => Ok(json!(tag.world().clock_monotonic_ns())),
            },
            "macro_ident" => {
                let parent = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                let kind = arg_str(args, 1)?;
                let id = args.get(2).and_then(Value::as_i64);
                Ok(json!(tag.world().identifier_make(parent, kind, id)))
            }
            "macro_orphaned" => {
                tag.orphaned(cx);
                Ok(Value::Null)
            }
            "ident_fields" => {
                let address = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                Ok(tag
                    .ident_fields(address)
                    .map_or(Value::Null, |(t, i)| json!([t, i])))
            }
            "config.set" => tag.config_set(arg_str(args, 0)?).map(null),
            "showNotification" => tag.show_notification(cx, arg_str(args, 0)?).map(null),
            "highlight.hold" | "highlight.release" => {
                tag.world()
                    .highlight(name == "highlight.hold", arg_str(args, 0)?);
                Ok(Value::Null)
            }
            "listener.connect" | "listener.disconnect" => tag
                .listener(cx, name == "listener.connect", arg_str(args, 0)?)
                .map(null),
            "mouse_hook.acquire" | "mouse_hook.release" => {
                tag.world().mouse_hook(name == "mouse_hook.acquire");
                Ok(Value::Null)
            }
            _ => {
                tag.osc_recorder(cx, name == "osc.add_recorder");
                Ok(Value::Null)
            }
        }
    });
    Some(answer.map(|a| a.unwrap_or(Value::Null)))
}
