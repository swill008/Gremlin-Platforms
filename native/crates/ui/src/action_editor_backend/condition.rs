// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's own backend calls (ACT-HOSTS part 2, family 2), typed, over the
//! box draft's settings. No live data objects are kept: the
//! conditions are the settings' `<condition>` children, read as `from_xml` reads them and
//! written as `to_xml` writes them.
//!
//! The editor's side (`action_editor_models/condition_model.rs`) reaches the calls through
//! [`RustEditorBackend::condition`] and names a condition by a key and a comparator by a
//! key. The keys are numbers this owner hands out
//! (1, 2, 3 ..., conditions and comparators alike, in the order they first appear in an
//! answer), kept per editor in [`HState`]: the list's conditions by position, a removed
//! condition's last state (its editor keeps working on it), and each comparator's last
//! state (its editor keeps reading the one it was made for, also after the condition got
//! another kind of test).
//!
//! What lies outside the profile is the [`ConditionEnv`] the app gives (sticks, OSC rows,
//! the Logical Device, vJoy modules, key names; the Qt objects of the editors): the same
//! questions the editor's environment hook answers.
//!
//! Inside this module a condition is kept as JSON (`{"kind", "comparator", "states"}`, the
//! shape [`cond_element`] writes, which the Sensitivity window's writer also uses); the
//! calls take and answer the rules' types ([`Cond`], [`Comparator`], [`State`]). In that
//! JSON a float that is not finite is the text `"inf"`, `"-inf"` or `"nan"` (a
//! `serde_json::Value` cannot hold it; a profile's range may have an infinite limit).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_actions::condition::mode_test::{modes_of, CURRENT_MODE};
use gremlin_core::action_write::{
    all_properties, property_node, py_uuid, read_bool, read_float, read_int, read_string,
    read_string_or, read_text_of,
};
use gremlin_core::event::InputType;
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_xml::{py_bool, Element, Node};
use gremlin_core::py_repr::float_repr;

pub use crate::action_editors::condition::{Comparator, Cond, It, Kind, OscRow, State};

use crate::action_editor_host::Handle;
use crate::editor_error::EditorError;

use super::{CallCx, Record, RustEditorBackend, TagCalls};

#[cfg(test)]
pub(crate) mod tests;

/// The kinds of condition (`ConditionType.to_string`).
const KINDS: [&str; 6] = [
    "joystick",
    "keyboard",
    "current_input",
    "vjoy",
    "logical_device",
    CURRENT_MODE,
];

/// `HatDirection` member names and their profile names (`HatDirection.to_string`).
const DIRECTIONS: [(&str, &str); 9] = [
    ("Center", "center"),
    ("North", "north"),
    ("NorthEast", "north-east"),
    ("East", "east"),
    ("SouthEast", "south-east"),
    ("South", "south"),
    ("SouthWest", "south-west"),
    ("West", "west"),
    ("NorthWest", "north-west"),
];

/// What a comparator's `test` may be (`PRESSED_TESTS`).
const PRESSED_TESTS: [&str; 2] = ["pressed", "switched"];

/// What a resolver answers (`resolve_logical_reference`, `resolve_osc_reference`): the
/// control the reference names now, and its uid.
pub type Resolved = (Option<(It, i64)>, Option<String>);

/// What the Condition editor asks of the program around the profile (the `cond_env`
/// hook and the Qt objects of the editors). Each question
/// may fail.
pub trait ConditionEnv: Send + Sync {
    /// `logical_controls`: (type, number) of every Logical Device control.
    fn logical_controls(&self) -> Result<Vec<(It, i64)>, EditorError>;
    /// `logical_resolve`: a saved Logical Device reference (a uid wins, else type and
    /// number).
    fn logical_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, EditorError>;
    /// `logical_label`: the control's label; None when there is no such control.
    fn logical_label(&self, it: It, id: i64) -> Result<Option<String>, EditorError>;
    /// `logical_guid`: the Logical Device's device id.
    fn logical_guid(&self) -> Result<String, EditorError>;
    /// `first_claimed_output`: (vJoy number, type, input number) of the first claimed
    /// output a new vJoy condition looks at.
    fn first_claimed_output(&self) -> Result<Option<(i64, It, i64)>, EditorError>;
    /// `vjoy_module_name`: None when the vJoy has no module.
    fn vjoy_module_name(&self, id: i64) -> Result<Option<String>, EditorError>;
    /// `key_name`: `key_from_code(scan, extended).name`.
    fn key_name(&self, scan: i64, ext: bool) -> Result<String, EditorError>;
    /// `joystick_present`: the stick is in the device list.
    fn joystick_present(&self, guid: &str) -> Result<bool, EditorError>;
    /// `has_mapping`: the device has a mapping in the device database.
    fn has_mapping(&self, guid: &str) -> Result<bool, EditorError>;
    /// `input_name`: the input's name from the device's mapping; None without one.
    fn input_name(&self, guid: &str, it: It, id: i64) -> Result<Option<String>, EditorError>;
    /// `ui_string`: `common.input_to_ui_string(type, id)`.
    fn ui_string(&self, it: It, id: i64) -> Result<Option<String>, EditorError>;
    /// `shown_name`: the device's name from the one naming rule.
    fn shown_name(&self, guid: &str) -> Result<String, EditorError>;
    /// `osc_resolve`: a saved OSC reference (a uid wins, else type and number).
    fn osc_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, EditorError>;
    /// `osc_identifier`: (type, number) of the OSC row with the uid.
    fn osc_identifier(&self, uid: &str) -> Result<Option<(It, i64)>, EditorError>;
    /// `osc_label`: the label of the OSC row with the uid.
    fn osc_label(&self, uid: &str) -> Result<Option<String>, EditorError>;
    /// `osc_rows`: every OSC row.
    fn osc_rows(&self) -> Result<Vec<OscRow>, EditorError>;
    /// A new identifier object of the Logical Device's control, owned by the `QObject`
    /// at `parent`: its address.
    fn identifier_made(&self, parent: u64, it: It, number: i64) -> u64;
    /// The type and number of an identifier object;
    /// (`Invalid`, 0) for an address that holds none.
    fn identifier_read(&self, address: u64) -> (It, i64);
    /// The Joystick condition's editor at `address` follows the device names (`followNames`).
    fn follow_names(&self, address: u64);
}

/// The rules' input type of the program's (the same names).
pub fn it_of(kind: InputType) -> It {
    match kind {
        InputType::JoystickAxis => It::Axis,
        InputType::JoystickButton => It::Button,
        InputType::JoystickHat => It::Hat,
        InputType::Keyboard => It::Key,
        InputType::Mouse => It::Mouse,
        InputType::VirtualButton => It::VirtualButton,
        InputType::Invalid => It::Invalid,
    }
}

/// The program's input type of the rules' (the same names).
pub fn input_type_of(it: It) -> InputType {
    match it {
        It::Axis => InputType::JoystickAxis,
        It::Button => InputType::JoystickButton,
        It::Hat => InputType::JoystickHat,
        It::Key => InputType::Keyboard,
        It::Mouse => InputType::Mouse,
        It::VirtualButton => InputType::VirtualButton,
        It::Invalid => InputType::Invalid,
    }
}

/// A condition as its editor reads it: its key, its comparator's key (0: none) and the
/// condition.
#[derive(Clone, Debug, PartialEq)]
pub struct CondView {
    pub key: i64,
    pub comparator_key: i64,
    pub cond: Cond,
}

/// The list as the editor reads it: the logical operator (1 any, 2 all), the input's
/// type and the conditions in order.
#[derive(Clone, Debug, PartialEq)]
pub struct CondList {
    pub op: i64,
    pub behavior: It,
    pub conds: Vec<CondView>,
}

/// Follows the device names for one Joystick condition's editor (by its address).
struct Watcher {
    address: u64,
    /// Connected to the device-name notice (a Joystick condition's, until disposed).
    connected: bool,
}

/// A comparator an editor was made for: what the editor reads.
struct CmpRef {
    /// The condition key that has it now (None: the condition got another test or went).
    owner: Option<i64>,
    json: Value,
}

/// What one editor keeps: the conditions' and comparators' keys, their last states and watchers.
#[derive(Default)]
struct HState {
    next: i64,
    /// The list's conditions' keys by position.
    order: Vec<i64>,
    /// A removed (or registered) condition: its last state, without keys.
    detached: HashMap<i64, Value>,
    /// A condition's comparator: (key, kind of test).
    cmp_of: HashMap<i64, (i64, String)>,
    cmps: HashMap<i64, CmpRef>,
    watchers: HashMap<i64, Watcher>,
}

impl HState {
    fn alloc(&mut self) -> i64 {
        self.next += 1;
        self.next
    }

    fn known(&self, key: i64) -> bool {
        self.order.contains(&key) || self.detached.contains_key(&key)
    }
}

/// The Condition action's calls.
pub struct ConditionCalls {
    env: Arc<dyn ConditionEnv>,
    state: Mutex<HashMap<Handle, HState>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn missing(name: &str) -> EditorError {
    EditorError::ProfileData(format!("A property named '{name}' is missing."))
}

fn int_key(key: i64) -> EditorError {
    EditorError::NotFound(key.to_string())
}

/// A number of the JSON form: a float, or the text of one that is not finite.
fn as_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => match s.as_str() {
            "inf" => Some(f64::INFINITY),
            "-inf" => Some(f64::NEG_INFINITY),
            "nan" => Some(f64::NAN),
            _ => None,
        },
        _ => None,
    }
}

/// A float in the JSON form.
fn num(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else if v.is_nan() {
        json!("nan")
    } else if v > 0.0 {
        json!("inf")
    } else {
        json!("-inf")
    }
}

// ---- the JSON form and the rules' types --------------------------------------------

/// An input type by its name; an unknown name is `Invalid`.
fn it_named(v: &Value) -> It {
    It::from_name(v.as_str().unwrap_or_default()).unwrap_or(It::Invalid)
}

fn state_of(v: &Value) -> Option<State> {
    Some(match v.get("k")?.as_str()? {
        "vjoy" => State::VJoy {
            id: v.get("id")?.as_i64()?,
            it: it_named(v.get("t")?),
            input: v.get("input")?.as_i64()?,
        },
        "key" => State::Key {
            scan: v.get("scan")?.as_i64()?,
            ext: v.get("ext")?.as_bool()?,
            name: v.get("name")?.as_str()?.to_owned(),
        },
        "joy" => State::Joy {
            guid: v.get("guid")?.as_str()?.to_owned(),
            it: it_named(v.get("t")?),
            input: v.get("input")?.as_i64()?,
            osc_uid: v.get("osc_uid").and_then(Value::as_str).map(str::to_owned),
            joystick: v.get("joystick")?.as_bool()?,
            lookup: v.get("lookup")?.as_bool()?,
        },
        "logical" => State::Logical {
            it: it_named(v.get("t")?),
            input: v.get("input")?.as_i64()?,
            uid: v.get("uid").and_then(Value::as_str).map(str::to_owned),
            present: v.get("present")?.as_bool()?,
        },
        _ => State::Current,
    })
}

fn state_json(s: &State) -> Value {
    match s {
        State::VJoy { id, it, input } => {
            json!({"k": "vjoy", "id": id, "t": it.name(), "input": input})
        }
        State::Key { scan, ext, name } => {
            json!({"k": "key", "scan": scan, "ext": ext, "name": name})
        }
        State::Joy {
            guid,
            it,
            input,
            osc_uid,
            joystick,
            lookup,
        } => json!({
            "k": "joy", "guid": guid, "t": it.name(), "input": input,
            "osc_uid": osc_uid, "joystick": joystick, "lookup": lookup,
        }),
        State::Current => json!({"k": "current"}),
        State::Logical {
            it,
            input,
            uid,
            present,
        } => json!({
            "k": "logical", "t": it.name(), "input": input, "uid": uid, "present": present,
        }),
    }
}

fn cmp_of(v: &Value) -> Option<Comparator> {
    Some(match v.get("type")?.as_str()? {
        "range" => Comparator::Range {
            lower: as_num(v.get("lower")?)?,
            upper: as_num(v.get("upper")?)?,
        },
        "pressed" => Comparator::Pressed {
            is_pressed: v.get("is_pressed")?.as_bool()?,
            test: v.get("test")?.as_str()?.to_owned(),
        },
        _ => Comparator::Direction(
            v.get("directions")?
                .as_array()?
                .iter()
                .filter_map(|d| d.as_str().map(str::to_owned))
                .collect(),
        ),
    })
}

fn cmp_json(c: &Comparator) -> Value {
    match c {
        Comparator::Range { lower, upper } => {
            json!({"type": "range", "lower": num(*lower), "upper": num(*upper)})
        }
        Comparator::Pressed { is_pressed, test } => {
            json!({"type": "pressed", "is_pressed": is_pressed, "test": test})
        }
        Comparator::Direction(d) => json!({"type": "direction", "directions": d}),
    }
}

fn cond_of(v: &Value) -> Option<Cond> {
    Some(Cond {
        kind: Kind::from_name(v.get("kind")?.as_str()?)?,
        comparator: v.get("comparator").and_then(cmp_of),
        states: v
            .get("states")?
            .as_array()?
            .iter()
            .filter_map(state_of)
            .collect(),
        modes: v
            .get("modes")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter_map(|m| m.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// A comparator and states in the JSON form (`_write_cond`'s input; no kind).
fn written_json(comparator: Option<&Comparator>, states: &[State]) -> Value {
    json!({
        "comparator": comparator.map(cmp_json),
        "states": states.iter().map(state_json).collect::<Vec<_>>(),
    })
}

fn input_type_name(text: &str) -> Result<&'static str, EditorError> {
    InputType::from_name(text)
        .map(InputType::name)
        .map_err(|e| super::gremlin_err(&e))
}

// ---- reading the XML as `from_xml` does -------------------------------------------

fn read_comparator(c: &Element) -> Result<Value, EditorError> {
    let kind = read_string(c, "comparator-type").ok_or_else(|| missing("comparator-type"))?;
    Ok(match kind.as_str() {
        "range" => json!({
            "type": "range",
            "lower": num(read_float(c, "lower-limit").ok_or_else(|| missing("lower-limit"))?),
            "upper": num(read_float(c, "upper-limit").ok_or_else(|| missing("upper-limit"))?),
        }),
        "pressed" => {
            let test = read_string_or(c, "test", "pressed").unwrap_or_default();
            json!({
                "type": "pressed",
                "is_pressed": read_bool(c, "is-pressed").ok_or_else(|| missing("is-pressed"))?,
                "test": if PRESSED_TESTS.contains(&test.as_str()) { test } else { "pressed".to_owned() },
            })
        }
        "direction" => {
            let mut names = Vec::new();
            for p in all_properties(c, "direction") {
                let text = gremlin_core::action_write::raw_value(Some(p), &["hat_direction"])
                    .flatten()
                    .unwrap_or_default();
                let member = DIRECTIONS
                    .iter()
                    .find(|(_, n)| *n == text.to_lowercase())
                    .map(|(m, _)| *m)
                    .ok_or_else(|| EditorError::Refused("Invalid HatDirection in lookup".into()))?;
                names.push(member);
            }
            json!({"type": "direction", "directions": names})
        }
        other => {
            return Err(EditorError::ProfileData(format!(
                "ConditionAction: Unable to create comparator of type \"{other}\"."
            )))
        }
    })
}

/// Registers the Condition's calls with the backend: its typed calls
/// ([`RustEditorBackend::condition`]) and its hook for a closed editor. The program keeps
/// the answer for the notices it passes on ([`ConditionCalls::device_names_changed`]).
pub fn register(backend: &RustEditorBackend, env: Arc<dyn ConditionEnv>) -> Arc<ConditionCalls> {
    let calls = Arc::new(ConditionCalls::new(env));
    backend.set_family(Arc::clone(&calls));
    backend.register_tag("condition", calls.clone());
    calls
}

impl RustEditorBackend {
    /// The Condition's calls ([`register`]).
    pub fn condition(&self) -> Result<Arc<ConditionCalls>, EditorError> {
        self.family()
    }
}

impl ConditionCalls {
    fn new(env: Arc<dyn ConditionEnv>) -> Self {
        Self {
            env,
            state: Mutex::new(HashMap::new()),
        }
    }

    /// The program around the profile, as the rules ask it (`cond_env`).
    pub fn env(&self) -> &dyn ConditionEnv {
        &*self.env
    }

    fn st<R>(&self, handle: Handle, f: impl FnOnce(&mut HState) -> R) -> R {
        f(lock(&self.state).entry(handle).or_default())
    }

    fn joy_state(
        &self,
        guid: &str,
        kind: &str,
        number: i64,
        osc_uid: Option<String>,
    ) -> Result<Value, EditorError> {
        let (mut kind, mut number, mut uid) = (kind.to_owned(), number, None);
        if guid_key(guid) == guid_key(UUID_OSC) {
            let it = It::from_name(&kind).unwrap_or(It::Invalid);
            let (pair, found) = self.env.osc_resolve(osc_uid.as_deref(), it, number)?;
            if let Some((it, n)) = pair {
                kind = it.name().to_owned();
                number = n;
            }
            uid = found;
        }
        let joystick = self.env.joystick_present(guid)?;
        let lookup = self.env.has_mapping(guid)?;
        Ok(json!({
            "k": "joy", "guid": guid, "t": kind, "input": number, "osc_uid": uid,
            "joystick": joystick, "lookup": lookup,
        }))
    }

    fn logical_state(
        &self,
        kind: &str,
        number: i64,
        uid: Option<&str>,
    ) -> Result<Value, EditorError> {
        let it = It::from_name(kind).unwrap_or(It::Invalid);
        let (pair, found) = self.env.logical_resolve(uid, it, number)?;
        let (kind, number) = match pair {
            Some((it, n)) => (it.name().to_owned(), n),
            None => (kind.to_owned(), number),
        };
        Ok(json!({
            "k": "logical", "t": kind, "input": number, "uid": found,
            "present": pair.is_some(),
        }))
    }

    fn key_state(&self, scan: i64, ext: bool) -> Result<Value, EditorError> {
        let name = self.env.key_name(scan, ext)?;
        Ok(json!({"k": "key", "scan": scan, "ext": ext, "name": name}))
    }

    /// One `<condition>` as `from_xml` reads it (without keys).
    fn read_cond(&self, el: &Element) -> Result<Value, EditorError> {
        let kind = read_string(el, "condition-type").ok_or_else(|| missing("condition-type"))?;
        if !KINDS.contains(&kind.as_str()) {
            return Err(EditorError::Refused(format!(
                "Unknown condition type {kind} encountered during XML parsing."
            )));
        }
        let comparator = match el.child("comparator") {
            Some(c) => read_comparator(c)?,
            None => Value::Null,
        };
        let mut states = Vec::new();
        let int_of = |e: &Element, name: &str| {
            read_int(e, name)
                .and_then(|i| i.as_i64())
                .ok_or_else(|| missing(name))
        };
        let type_of = |e: &Element| {
            let text = read_text_of(e, "input-type", &["input_type"])
                .ok_or_else(|| missing("input-type"))?;
            input_type_name(&text)
        };
        match kind.as_str() {
            "joystick" => {
                for input in el.elements().filter(|e| e.tag == "input") {
                    let guid = read_text_of(input, "device-guid", &["uuid"])
                        .and_then(|t| py_uuid(&t))
                        .ok_or_else(|| missing("device-guid"))?;
                    let osc = read_string_or(input, "osc-uid", "").unwrap_or_default();
                    states.push(self.joy_state(
                        &guid,
                        type_of(input)?,
                        int_of(input, "input-id")?,
                        (!osc.is_empty()).then_some(osc),
                    )?);
                }
            }
            "keyboard" => {
                for input in el.elements().filter(|e| e.tag == "input") {
                    let ext =
                        read_bool(input, "is-extended").ok_or_else(|| missing("is-extended"))?;
                    states.push(self.key_state(int_of(input, "scan-code")?, ext)?);
                }
            }
            "current_input" => states.push(json!({"k": "current"})),
            CURRENT_MODE => {}
            "vjoy" => {
                if let (Ok(id), Ok(t), Ok(input)) =
                    (int_of(el, "vjoy-id"), type_of(el), int_of(el, "input-id"))
                {
                    states.push(json!({"k": "vjoy", "id": id, "t": t, "input": input}));
                }
            }
            _ => {
                if let (Ok(t), Ok(input)) = (type_of(el), int_of(el, "input-id")) {
                    let uid = read_string_or(el, "uid", "").unwrap_or_default();
                    states.push(self.logical_state(t, input, Some(uid.as_str()))?);
                }
            }
        }
        let modes = if kind == CURRENT_MODE {
            modes_of(el)
        } else {
            Vec::new()
        };
        Ok(json!({"kind": kind, "comparator": comparator, "states": states, "modes": modes}))
    }

    /// A state as `_make_state` builds it (the old one stays when it is the same).
    fn make_state(&self, old: Option<&Value>, sj: &Value) -> Result<Value, EditorError> {
        if old == Some(sj) {
            return Ok(sj.clone());
        }
        let text = |k: &str| sj.get(k).and_then(Value::as_str).unwrap_or_default();
        let int = |k: &str| sj.get(k).and_then(Value::as_i64).unwrap_or(0);
        match text("k") {
            "key" => self.key_state(int("scan"), sj["ext"].as_bool().unwrap_or(false)),
            "logical" => self.logical_state(
                input_type_name(text("t"))?,
                int("input"),
                sj.get("uid").and_then(Value::as_str),
            ),
            _ => Ok(sj.clone()),
        }
    }

    /// `_write_cond` on the condition `current` (kind, comparator, states): what it
    /// holds afterwards.
    fn written(&self, current: &Value, cj: &Value) -> Result<Value, EditorError> {
        let new = cj.get("comparator").cloned().unwrap_or(Value::Null);
        let held = &current["comparator"];
        let comparator = if new.is_null() {
            Value::Null
        } else if held.is_null() || held["type"] != new["type"] {
            made_comparator(&new)?
        } else {
            new
        };
        let old: Vec<Value> = current["states"].as_array().cloned().unwrap_or_default();
        let mut states = Vec::new();
        for (n, sj) in cj["states"].as_array().into_iter().flatten().enumerate() {
            states.push(self.make_state(old.get(n), sj)?);
        }
        Ok(json!({
            "kind": current["kind"],
            "comparator": comparator,
            "states": states,
            "modes": current["modes"],
        }))
    }

    /// The conditions' keys, one for each `<condition>` of the action (made as needed).
    fn sync_order(&self, handle: Handle, count: usize) {
        self.st(handle, |st| {
            while st.order.len() < count {
                let key = st.alloc();
                st.order.push(key);
            }
        });
    }

    /// The condition `key` as the editor reads it: from the list's XML or what a removed
    /// condition last was.
    fn cond_by_key(
        &self,
        cx: &CallCx<'_>,
        key: i64,
    ) -> Result<Option<(Option<usize>, Value)>, EditorError> {
        let (at, detached) = self.st(cx.record.handle, |st| {
            (
                st.order.iter().position(|k| *k == key),
                st.detached.get(&key).cloned(),
            )
        });
        if let Some(p) = at {
            let action = cx.settings()?;
            let Some(el) = conditions(&action).get(p).copied() else {
                return Ok(None);
            };
            return Ok(Some((Some(p), self.read_cond(el)?)));
        }
        Ok(detached.map(|d| (None, d)))
    }

    /// A condition with its keys, the comparator registered for its editor (None: the
    /// JSON form is not a condition).
    fn view(&self, handle: Handle, key: i64, cond: &Value) -> Option<CondView> {
        let ckey = self.st(handle, |st| match cond.get("comparator") {
            Some(c) if !c.is_null() => {
                let kind = c["type"].as_str().unwrap_or_default().to_owned();
                let ckey = match st.cmp_of.get(&key) {
                    Some((k, t)) if *t == kind => *k,
                    _ => {
                        let k = st.alloc();
                        st.cmp_of.insert(key, (k, kind));
                        k
                    }
                };
                st.cmps.insert(
                    ckey,
                    CmpRef {
                        owner: Some(key),
                        json: c.clone(),
                    },
                );
                ckey
            }
            _ => 0,
        });
        cond_of(cond).map(|cond| CondView {
            key,
            comparator_key: ckey,
            cond,
        })
    }

    /// A condition took another comparator (or none): the old one is only its editor's.
    fn rekey(&self, handle: Handle, key: i64, before: &Value, after: &Value) {
        self.st(handle, |st| {
            let same = !before.is_null() && !after.is_null() && before["type"] == after["type"];
            if let Some((ckey, _)) = st.cmp_of.get(&key).cloned() {
                if same {
                    if let Some(r) = st.cmps.get_mut(&ckey) {
                        r.json = after.clone();
                    }
                } else {
                    st.cmp_of.remove(&key);
                    if let Some(r) = st.cmps.get_mut(&ckey) {
                        r.owner = None;
                    }
                }
            }
        });
    }

    // ---- the calls ------------------------------------------------------------------

    /// `conditions`: the list as the editor reads it.
    pub fn list(&self, cx: &CallCx<'_>) -> Result<CondList, EditorError> {
        let handle = cx.record.handle;
        let action = cx.settings()?;
        let op = operator_of(&action)?;
        let behavior = cx.behavior()?;
        let mut found = Vec::new();
        let mut count = 0;
        for (i, el) in conditions(&action).into_iter().enumerate() {
            let cond = self.read_cond(el)?;
            let key = self.st(handle, |st| {
                while st.order.len() <= i {
                    let k = st.alloc();
                    st.order.push(k);
                }
                st.order[i]
            });
            found.extend(self.view(handle, key, &cond));
            count += 1;
        }
        self.st(handle, |st| st.order.truncate(count));
        Ok(CondList {
            op,
            behavior: It::from_name(&behavior).unwrap_or(It::Invalid),
            conds: found,
        })
    }

    /// One condition (`cond_one`): the input's type and the condition; None when the key
    /// names none.
    pub fn one(&self, cx: &CallCx<'_>, key: i64) -> Result<Option<(It, CondView)>, EditorError> {
        let Some((_, cond)) = self.cond_by_key(cx, key)? else {
            return Ok(None);
        };
        let Some(view) = self.view(cx.record.handle, key, &cond) else {
            return Ok(None);
        };
        let behavior = cx.behavior()?;
        Ok(Some((
            It::from_name(&behavior).unwrap_or(It::Invalid),
            view,
        )))
    }

    /// The comparator `ckey` (`cond_cmp`): the one its condition has now while it is still
    /// that kind of test, else the one its editor was made for; None for an unknown key.
    pub fn comparator(
        &self,
        cx: &CallCx<'_>,
        ckey: i64,
    ) -> Result<Option<Comparator>, EditorError> {
        let handle = cx.record.handle;
        let Some((owner, held)) = self.st(handle, |st| {
            st.cmps.get(&ckey).map(|r| (r.owner, r.json.clone()))
        }) else {
            return Ok(None);
        };
        let mut json = held;
        if let Some(owner) = owner {
            if let Some((_, cond)) = self.cond_by_key(cx, owner)? {
                let live = &cond["comparator"];
                if !live.is_null() && live["type"] == json["type"] {
                    json = live.clone();
                }
            }
        }
        self.st(handle, |st| {
            if let Some(r) = st.cmps.get_mut(&ckey) {
                r.json = json.clone();
            }
        });
        Ok(cmp_of(&json))
    }

    /// Writes a condition's new state: onto its `<condition>` in the draft's settings or, for
    /// a removed condition, what the editor keeps. Nothing counts as an edit here: the
    /// dialog's OK is the one step (05 S21, S24).
    fn store(
        &self,
        cx: &CallCx<'_>,
        key: i64,
        at: Option<usize>,
        current: &Value,
        new: Value,
    ) -> Result<(), EditorError> {
        let handle = cx.record.handle;
        self.rekey(handle, key, &current["comparator"], &new["comparator"]);
        match at {
            Some(p) => {
                if new != *current {
                    let el = cond_element(&new)?;
                    cx.write_settings(|_, a| {
                        replace_nth(a, p, el);
                        Ok(())
                    })?;
                }
            }
            None => {
                self.st(handle, |st| st.detached.insert(key, new));
            }
        }
        Ok(())
    }

    /// `cond_apply`: the condition `key` takes the comparator and states the rule left
    /// (its kind and its modes stay).
    pub fn apply(
        &self,
        cx: &CallCx<'_>,
        key: i64,
        comparator: Option<&Comparator>,
        states: &[State],
    ) -> Result<(), EditorError> {
        let Some((at, current)) = self.cond_by_key(cx, key)? else {
            return Err(int_key(key));
        };
        let new = self.written(&current, &written_json(comparator, states))?;
        self.store(cx, key, at, &current, new)
    }

    /// `cond_apply_modes`: the mode test `key` takes the modes the rule left (16 S45).
    pub fn apply_modes(
        &self,
        cx: &CallCx<'_>,
        key: i64,
        modes: &[String],
    ) -> Result<(), EditorError> {
        let Some((at, current)) = self.cond_by_key(cx, key)? else {
            return Err(int_key(key));
        };
        let mut new = current.clone();
        new["modes"] = json!(modes);
        self.store(cx, key, at, &current, new)
    }

    /// The mode a new mode test starts on when the form names none (16 S45): the mode of the
    /// input of the first start that reaches the box, else the box's own `<lane mode>`, else the
    /// profile's first mode; never empty.
    pub fn default_mode(&self, cx: &CallCx<'_>) -> Result<String, EditorError> {
        cx.with_settings(|m, _| {
            if let Some(input) = m.item_input(&cx.record.item) {
                if !input.mode.is_empty() {
                    return Ok(input.mode.clone());
                }
            }
            let lane = m
                .action(&cx.record.action)
                .and_then(gremlin_core::flow::lane_of)
                .map(|l| l.mode)
                .filter(|mode| !mode.is_empty());
            Ok(lane.unwrap_or_else(|| m.first_mode()))
        })
    }

    /// Every mode of the profile, in Manage Modes' order: the check boxes of a mode test.
    pub fn all_modes(&self, cx: &CallCx<'_>) -> Result<Vec<String>, EditorError> {
        cx.with_settings(|m, _| Ok(m.mode_names()))
    }

    /// `cond_apply_cmp`: the comparator `ckey` takes the values the rule left.
    pub fn apply_comparator(
        &self,
        cx: &CallCx<'_>,
        ckey: i64,
        comparator: &Comparator,
    ) -> Result<(), EditorError> {
        let cj = cmp_json(comparator);
        let handle = cx.record.handle;
        let Some((owner, held)) = self.st(handle, |st| {
            st.cmps.get(&ckey).map(|r| (r.owner, r.json.clone()))
        }) else {
            return Err(int_key(ckey));
        };
        // `_write_comparator` reads the held object's fields: another kind has none.
        if held["type"] != cj["type"] {
            match comparator {
                Comparator::Range { .. } => return Err(EditorError::NotFound("'lower'".into())),
                Comparator::Direction(_) => {
                    return Err(EditorError::NotFound("'directions'".into()))
                }
                Comparator::Pressed { .. } => {}
            }
        }
        let live = match owner {
            Some(o) => self.cond_by_key(cx, o)?.map(|(at, c)| (o, at, c)),
            None => None,
        };
        match live {
            Some((o, at, current)) if current["comparator"]["type"] == held["type"] => {
                let mut new = current.clone();
                new["comparator"] = cj;
                self.store(cx, o, at, &current, new)?;
            }
            _ => {
                self.st(handle, |st| {
                    if let Some(r) = st.cmps.get_mut(&ckey) {
                        r.json = cj;
                    }
                });
            }
        }
        Ok(())
    }

    /// `cond_set_operator`: 1 any, 2 all.
    pub fn set_operator(&self, cx: &CallCx<'_>, value: i64) -> Result<(), EditorError> {
        let text = match value {
            1 => "any",
            2 => "all",
            other => {
                return Err(EditorError::BadValue(format!(
                    "{other} is not a valid logical operator"
                )))
            }
        };
        cx.write_settings(|_, a| {
            super::fields::set_property(a, "logical-operator", "string", text);
            Ok(())
        })
    }

    /// `cond_append`: the rule's new condition goes after the last one; its key.
    pub fn append(&self, cx: &CallCx<'_>, cond: &Cond) -> Result<i64, EditorError> {
        let handle = cx.record.handle;
        let blank =
            json!({"kind": cond.kind.name(), "comparator": null, "states": [], "modes": []});
        let mut new = self.written(
            &blank,
            &written_json(cond.comparator.as_ref(), &cond.states),
        )?;
        new["modes"] = json!(cond.modes);
        let el = cond_element(&new)?;
        let count = conditions(&cx.settings()?).len();
        self.sync_order(handle, count);
        cx.write_settings(|_, a| {
            insert_condition(a, el);
            Ok(())
        })?;
        Ok(self.st(handle, |st| {
            let key = st.alloc();
            st.order.push(key);
            key
        }))
    }

    /// `cond_remove`: the condition at `index` (negative: from the end) leaves the list;
    /// its key (its editor keeps what it last was).
    pub fn remove(&self, cx: &CallCx<'_>, index: i64) -> Result<i64, EditorError> {
        let handle = cx.record.handle;
        let action = cx.settings()?;
        let list = conditions(&action);
        let count = list.len() as i64;
        let at = if index < 0 { index + count } else { index };
        if at < 0 || at >= count {
            return Err(EditorError::OutOfRange("index out of range".into()));
        }
        let at = at as usize;
        let removed = self.read_cond(list[at])?;
        self.sync_order(handle, list.len());
        cx.write_settings(|_, a| {
            remove_nth(a, at);
            Ok(())
        })?;
        Ok(self.st(handle, |st| {
            let key = st.order.remove(at);
            st.detached.insert(key, removed);
            key
        }))
    }

    /// `cond_created`: the condition `key` has its editor at `address`; a Joystick
    /// condition's follows the device names.
    pub fn created(
        &self,
        cx: &CallCx<'_>,
        key: i64,
        address: u64,
        joystick: bool,
    ) -> Result<(), EditorError> {
        self.st(cx.record.handle, |st| {
            if !st.known(key) {
                return Err(int_key(key));
            }
            st.watchers.insert(
                key,
                Watcher {
                    address,
                    connected: joystick,
                },
            );
            Ok(())
        })
    }

    /// `cond_dispose`: the condition's editor no longer follows the device names.
    pub fn dispose(&self, cx: &CallCx<'_>, key: i64) {
        self.st(cx.record.handle, |st| {
            if let Some(w) = st.watchers.get_mut(&key) {
                w.connected = false;
            }
        });
    }

    /// `cond_identifier`: a new identifier object of the Logical Device's control, owned
    /// by the editor at `parent`; its address.
    pub fn identifier(&self, parent: u64, it: It, number: i64) -> u64 {
        self.env.identifier_made(parent, it, number)
    }

    /// `cond_identifier_read`: the type and number an identifier object holds.
    pub fn identifier_read(&self, address: u64) -> (It, i64) {
        self.env.identifier_read(address)
    }

    /// The rules' program line (`Effect::Program`): a notice by its signal name,
    /// or `showNotification:<title>:<text>`.
    pub fn program(&self, cx: &CallCx<'_>, name: &str) -> Result<(), EditorError> {
        if let Some(rest) = name.strip_prefix("showNotification:") {
            let mut parts = rest.splitn(2, ':');
            let (title, text) = (parts.next().unwrap_or_default(), parts.next());
            let text =
                text.ok_or_else(|| EditorError::BadValue("expected 3 values, got 2".into()))?;
            cx.port().send(Notice::ShowNotification {
                title: title.to_owned(),
                text: text.to_owned(),
            });
            return Ok(());
        }
        let topic = Topic::from_name(name)
            .ok_or_else(|| EditorError::NoSuchPart(format!("no signal named '{name}'")))?;
        cx.port().send(Notice::Plain(topic));
        Ok(())
    }

    /// The device names changed: each open Joystick
    /// condition's editor follows them; a watcher whose editor is gone lets go.
    pub fn device_names_changed(&self, backend: &RustEditorBackend) {
        let mut open = Vec::new();
        {
            let mut all = lock(&self.state);
            for (handle, st) in all.iter_mut() {
                for w in st.watchers.values_mut().filter(|w| w.connected) {
                    if backend.record(*handle).is_some() {
                        open.push(w.address);
                    } else {
                        w.connected = false;
                    }
                }
            }
        }
        for address in open {
            self.env.follow_names(address);
        }
    }
}

/// `_make_comparator`: a new comparator object (a range puts its limits in order, a
/// pressed one keeps only the tests there are).
fn made_comparator(cj: &Value) -> Result<Value, EditorError> {
    Ok(match cj["type"].as_str().unwrap_or_default() {
        "range" => {
            let lower =
                as_num(&cj["lower"]).ok_or_else(|| EditorError::NotFound("'lower'".into()))?;
            let upper =
                as_num(&cj["upper"]).ok_or_else(|| EditorError::NotFound("'upper'".into()))?;
            let (lower, upper) = if lower > upper {
                (upper, lower)
            } else {
                (lower, upper)
            };
            json!({"type": "range", "lower": num(lower), "upper": num(upper)})
        }
        "pressed" => {
            let test = cj["test"].as_str().unwrap_or_default();
            json!({
                "type": "pressed",
                "is_pressed": cj["is_pressed"],
                "test": if PRESSED_TESTS.contains(&test) { test } else { "pressed" },
            })
        }
        _ => {
            for d in cj["directions"].as_array().into_iter().flatten() {
                let name = d.as_str().unwrap_or_default();
                if !DIRECTIONS.iter().any(|(m, _)| *m == name) {
                    return Err(EditorError::NotFound(format!("'{name}'")));
                }
            }
            json!({"type": "direction", "directions": cj["directions"]})
        }
    })
}

/// The action's `<condition>` children, in order.
fn conditions(action: &Element) -> Vec<&Element> {
    action.elements().filter(|e| e.tag == "condition").collect()
}

fn operator_of(action: &Element) -> Result<i64, EditorError> {
    match read_string(action, "logical-operator").as_deref() {
        Some("any") => Ok(1),
        Some("all") => Ok(2),
        Some(other) => Err(EditorError::Refused(format!(
            "Invalid logical operator type: {other}"
        ))),
        None => Err(missing("logical-operator")),
    }
}

fn replace_nth(action: &mut Element, n: usize, el: Element) {
    let mut seen = 0;
    for node in &mut action.children {
        if let Node::Element(e) = node {
            if e.tag == "condition" {
                if seen == n {
                    *e = el;
                    return;
                }
                seen += 1;
            }
        }
    }
}

fn remove_nth(action: &mut Element, n: usize) {
    let mut seen = 0;
    action.children.retain(|node| match node {
        Node::Element(e) if e.tag == "condition" => {
            seen += 1;
            seen - 1 != n
        }
        _ => true,
    });
}

/// A new condition goes after the last one (as `to_xml` orders them: the operator, the
/// conditions, then the true and false lists).
pub(crate) fn insert_condition(action: &mut Element, el: Element) {
    let after_last = action
        .children
        .iter()
        .rposition(|n| matches!(n, Node::Element(e) if e.tag == "condition"));
    let at = after_last.map_or_else(
        || {
            action
                .children
                .iter()
                .position(|n| matches!(n, Node::Element(e) if e.tag == "true-actions"))
                .unwrap_or(action.children.len())
        },
        |i| i + 1,
    );
    action.children.insert(at, Node::Element(el));
}

// ---- writing the XML as `to_xml` does ---------------------------------------------

fn comparator_element(c: &Value) -> Result<Element, EditorError> {
    let mut node = Element::new("comparator");
    let kind = c["type"].as_str().unwrap_or_default();
    let mut push = |kind: &str, name: &str, value: &str| {
        node.children
            .push(Node::Element(property_node(kind, name, value)));
    };
    push("string", "comparator-type", kind);
    match kind {
        "range" => {
            for (field, name) in [("lower", "lower-limit"), ("upper", "upper-limit")] {
                let v =
                    as_num(&c[field]).ok_or_else(|| EditorError::NotFound(format!("'{field}'")))?;
                push("float", name, &float_repr(v));
            }
        }
        "pressed" => {
            push(
                "bool",
                "is-pressed",
                py_bool(c["is_pressed"].as_bool().unwrap_or(false)),
            );
            push("string", "test", c["test"].as_str().unwrap_or("pressed"));
        }
        _ => {
            for d in c["directions"].as_array().into_iter().flatten() {
                let member = d.as_str().unwrap_or_default();
                let name = DIRECTIONS
                    .iter()
                    .find(|(m, _)| *m == member)
                    .map(|(_, n)| *n)
                    .ok_or_else(|| EditorError::NotFound(format!("'{member}'")))?;
                push("hat_direction", "direction", name);
            }
        }
    }
    Ok(node)
}

/// One condition as `to_xml` writes it (a condition with no comparator is a draft: its
/// `<comparator>` is left out; saving drops it as `is_valid` does).
pub(crate) fn cond_element(cond: &Value) -> Result<Element, EditorError> {
    let kind = cond["kind"].as_str().unwrap_or_default();
    let mut node = Element::new("condition");
    node.children.push(Node::Element(property_node(
        "string",
        "condition-type",
        kind,
    )));
    if !cond["comparator"].is_null() {
        node.children
            .push(Node::Element(comparator_element(&cond["comparator"])?));
    }
    if kind == CURRENT_MODE {
        let mut modes = Element::new("modes");
        for name in cond["modes"].as_array().into_iter().flatten() {
            let mut mode = Element::new("mode");
            mode.children
                .push(Node::Text(name.as_str().unwrap_or_default().to_owned()));
            modes.children.push(Node::Element(mode));
        }
        node.children.push(Node::Element(modes));
    }
    let states: &[Value] = cond["states"].as_array().map_or(&[], Vec::as_slice);
    let text = |s: &Value, k: &str| {
        s.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let int = |s: &Value, k: &str| s.get(k).and_then(Value::as_i64).unwrap_or(0).to_string();
    let mismatch = |s: &Value, k: &str| {
        if s["k"].as_str() == Some(k) {
            Ok(())
        } else {
            Err(EditorError::NoSuchPart(format!(
                "a {} state in a {kind} condition",
                s["k"]
            )))
        }
    };
    match kind {
        "joystick" => {
            for s in states {
                mismatch(s, "joy")?;
                let mut input = Element::new("input");
                let mut push = |kind: &str, name: &str, value: &str| {
                    input
                        .children
                        .push(Node::Element(property_node(kind, name, value)));
                };
                push("uuid", "device-guid", &text(s, "guid"));
                push("input_type", "input-type", &text(s, "t"));
                push("int", "input-id", &int(s, "input"));
                let osc = text(s, "osc_uid");
                if !osc.is_empty() {
                    push("string", "osc-uid", &osc);
                }
                node.children.push(Node::Element(input));
            }
        }
        "keyboard" => {
            for s in states {
                mismatch(s, "key")?;
                let mut input = Element::new("input");
                input.children.push(Node::Element(property_node(
                    "int",
                    "scan-code",
                    &int(s, "scan"),
                )));
                input.children.push(Node::Element(property_node(
                    "bool",
                    "is-extended",
                    py_bool(s["ext"].as_bool().unwrap_or(false)),
                )));
                node.children.push(Node::Element(input));
            }
        }
        "vjoy" => {
            if let Some(s) = states.first() {
                mismatch(s, "vjoy")?;
                for (kind, name, value) in [
                    ("int", "vjoy-id", int(s, "id")),
                    ("input_type", "input-type", text(s, "t")),
                    ("int", "input-id", int(s, "input")),
                ] {
                    node.children
                        .push(Node::Element(property_node(kind, name, &value)));
                }
            }
        }
        "logical_device" => {
            if let Some(s) = states.first() {
                mismatch(s, "logical")?;
                node.children.push(Node::Element(property_node(
                    "input_type",
                    "input-type",
                    &text(s, "t"),
                )));
                node.children.push(Node::Element(property_node(
                    "int",
                    "input-id",
                    &int(s, "input"),
                )));
                let uid = text(s, "uid");
                if !uid.is_empty() {
                    node.children
                        .push(Node::Element(property_node("string", "uid", &uid)));
                }
            }
        }
        _ => {}
    }
    Ok(node)
}

/// Only the hook for a closed editor: the calls are typed ([`RustEditorBackend::condition`]).
impl TagCalls for ConditionCalls {
    fn closed(&self, record: &Record) -> bool {
        lock(&self.state).remove(&record.handle);
        false
    }
}
