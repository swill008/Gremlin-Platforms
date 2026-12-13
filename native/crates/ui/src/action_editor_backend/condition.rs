// SPDX-License-Identifier: GPL-3.0-only

//! The Condition editor's own backend calls (ACT-HOSTS part 2, family 2): what
//! `action_plugins/condition/model.py` registered with `register_tag("condition", ...)`,
//! over the action's XML. Python read and wrote the live data objects (a `Condition`'s
//! `conditions` list of condition objects, each with its comparator and states); here the
//! conditions are the action's `<condition>` children, read as `from_xml` reads them and
//! written as `to_xml` writes them (`condition.py`, `comparator.py`).
//!
//! The editor's side of the calls (`action_editor_models/condition_model.rs`) names a
//! condition by a key and a comparator by a key. In Python the keys were `id(object)` of
//! the live objects, kept in the record's `extra` for as long as the editor lived. Here
//! the keys are numbers this owner hands out (1, 2, 3 ..., conditions and comparators
//! alike, in the order they first appear in an answer), kept per editor in [`HState`]:
//! the list's conditions by position, a removed condition's last state (its editor keeps
//! working on it), and each comparator's last state (its editor keeps reading the one it
//! was made for, also after the condition got another kind of test).
//!
//! What lies outside the profile is the [`ConditionEnv`] the app gives (sticks, OSC rows,
//! the Logical Device, vJoy modules, key names; the Qt objects of the editors): the same
//! questions Python's `cond_env` answered.
//!
//! Numbers: a float that is not finite travels as the text `"inf"`, `"-inf"` or `"nan"`
//! (a `serde_json::Value` cannot hold it; a profile's range may have an infinite limit).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_write::{
    all_properties, property_node, py_uuid, read_bool, read_float, read_int, read_string,
    read_string_or, read_text_of,
};
use gremlin_core::event::InputType;
use gremlin_core::modules::{guid_key, UUID_OSC};
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_xml::{py_bool, py_float, Element, Node};

use crate::action_editor_host::{Handle, PyError};

use super::{
    arg_i64, arg_str, gremlin_py_error, key_error, py_error, CallCx, Record, RustEditorBackend,
    TagCalls,
};

#[cfg(test)]
mod tests;

/// The kinds of condition (`ConditionType.to_string`).
const KINDS: [&str; 5] = [
    "joystick",
    "keyboard",
    "current_input",
    "vjoy",
    "logical_device",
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

/// What the Condition editor asks of the program around the profile (Python `cond_env`
/// and the Qt objects of the editors).
pub trait ConditionEnv: Send + Sync {
    /// Python `_env(rec, name, *args)`: `logical_controls`, `logical_resolve`,
    /// `logical_label`, `logical_guid`, `first_claimed_output`, `vjoy_module_name`,
    /// `key_name`, `joystick_present`, `has_mapping`, `input_name`, `ui_string`,
    /// `shown_name`, `osc_resolve`, `osc_identifier`, `osc_label`, `osc_rows`; an unknown
    /// name is a `KeyError`.
    fn ask(&self, name: &str, args: &[Value]) -> Result<Value, PyError>;
    /// A new identifier object of the Logical Device's control, owned by the `QObject`
    /// at `parent`: its address (Python `input_identifier.make`).
    fn identifier_made(&self, parent: u64, kind: &str, number: i64) -> u64;
    /// The kind name and number of an identifier object (Python `input_identifier.fields`).
    fn identifier_read(&self, address: u64) -> (String, i64);
    /// The editor object at `address` is told about a change made on its condition
    /// (`conditionChanged(what)`: "comparator", "states" or "logical-input").
    fn condition_changed(&self, address: u64, what: &str);
    /// The Joystick condition's editor at `address` follows the device names (`followNames`).
    fn follow_names(&self, address: u64);
}

/// One condition editor's watcher (Python `_Watcher`).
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

/// What one editor keeps (Python `rec.extra`).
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

fn missing(name: &str) -> PyError {
    gremlin_py_error(
        "ProfileError",
        &format!("A property named '{name}' is missing."),
    )
}

fn type_error(what: &str) -> PyError {
    py_error("TypeError", what)
}

fn int_key(key: i64) -> PyError {
    py_error("KeyError", key.to_string())
}

fn arg(args: &[Value], i: usize) -> Result<&Value, PyError> {
    args.get(i)
        .ok_or_else(|| type_error(&format!("missing argument {i}")))
}

/// A number the editor sent: a float, or the text of one that is not finite.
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

/// A float as the editor gets it.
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

fn input_type_name(text: &str) -> Result<&'static str, PyError> {
    InputType::from_name(text)
        .map(InputType::name)
        .map_err(|e| super::gremlin_err(&e))
}

// ---- reading the XML as `from_xml` does -------------------------------------------

fn read_comparator(c: &Element) -> Result<Value, PyError> {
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
                    .ok_or_else(|| {
                        gremlin_py_error("GremlinError", "Invalid HatDirection in lookup")
                    })?;
                names.push(member);
            }
            json!({"type": "direction", "directions": names})
        }
        other => {
            return Err(gremlin_py_error(
                "ProfileError",
                &format!("ConditionAction: Unable to create comparator of type \"{other}\"."),
            ))
        }
    })
}

impl ConditionCalls {
    pub fn new(env: Arc<dyn ConditionEnv>) -> Self {
        Self {
            env,
            state: Mutex::new(HashMap::new()),
        }
    }

    fn st<R>(&self, handle: Handle, f: impl FnOnce(&mut HState) -> R) -> R {
        f(lock(&self.state).entry(handle).or_default())
    }

    fn ask(&self, name: &str, args: &[Value]) -> Result<Value, PyError> {
        self.env.ask(name, args)
    }

    fn joy_state(
        &self,
        guid: &str,
        kind: &str,
        number: i64,
        osc_uid: Option<String>,
    ) -> Result<Value, PyError> {
        let (mut kind, mut number, mut uid) = (kind.to_owned(), number, None);
        if guid_key(guid) == guid_key(UUID_OSC) {
            let found = self.ask("osc_resolve", &[json!(osc_uid), json!(kind), json!(number)])?;
            if let Some(pair) = found.get(0).filter(|p| !p.is_null()) {
                kind = pair[0].as_str().unwrap_or_default().to_owned();
                number = pair[1].as_i64().unwrap_or(number);
            }
            uid = found.get(1).and_then(Value::as_str).map(str::to_owned);
        }
        let joystick = self.ask("joystick_present", &[json!(guid)])?;
        let lookup = self.ask("has_mapping", &[json!(guid)])?;
        Ok(json!({
            "k": "joy", "guid": guid, "t": kind, "input": number, "osc_uid": uid,
            "joystick": joystick, "lookup": lookup,
        }))
    }

    fn logical_state(&self, kind: &str, number: i64, uid: &Value) -> Result<Value, PyError> {
        let found = self.ask(
            "logical_resolve",
            &[uid.clone(), json!(kind), json!(number)],
        )?;
        let pair = found.get(0).filter(|p| !p.is_null());
        let (kind, number) = match pair {
            Some(p) => (
                p[0].as_str().unwrap_or_default().to_owned(),
                p[1].as_i64().unwrap_or(number),
            ),
            None => (kind.to_owned(), number),
        };
        Ok(json!({
            "k": "logical", "t": kind, "input": number,
            "uid": found.get(1).cloned().unwrap_or(Value::Null),
            "present": pair.is_some(),
        }))
    }

    fn key_state(&self, scan: i64, ext: bool) -> Result<Value, PyError> {
        let name = self.ask("key_name", &[json!(scan), json!(ext)])?;
        Ok(json!({"k": "key", "scan": scan, "ext": ext, "name": name}))
    }

    /// One `<condition>` as `from_xml` reads it (without keys).
    fn read_cond(&self, el: &Element) -> Result<Value, PyError> {
        let kind = read_string(el, "condition-type").ok_or_else(|| missing("condition-type"))?;
        if !KINDS.contains(&kind.as_str()) {
            return Err(gremlin_py_error(
                "GremlinError",
                &format!("Unknown condition type {kind} encountered during XML parsing."),
            ));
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
                    states.push(self.logical_state(t, input, &json!(uid))?);
                }
            }
        }
        Ok(json!({"kind": kind, "comparator": comparator, "states": states}))
    }

    /// A state as `_make_state` builds it (the old one stays when it is the same).
    fn make_state(&self, old: Option<&Value>, sj: &Value) -> Result<Value, PyError> {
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
                sj.get("uid").unwrap_or(&Value::Null),
            ),
            _ => Ok(sj.clone()),
        }
    }

    /// `_write_cond` on the condition `current` (kind, comparator, states): what it
    /// holds afterwards.
    fn written(&self, current: &Value, cj: &Value) -> Result<Value, PyError> {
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
        Ok(json!({"kind": current["kind"], "comparator": comparator, "states": states}))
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
    ) -> Result<Option<(Option<usize>, Value)>, PyError> {
        let (at, detached) = self.st(cx.record.handle, |st| {
            (
                st.order.iter().position(|k| *k == key),
                st.detached.get(&key).cloned(),
            )
        });
        if let Some(p) = at {
            let action = snapshot(cx)?;
            let Some(el) = conditions(&action).get(p).copied() else {
                return Ok(None);
            };
            return Ok(Some((Some(p), self.read_cond(el)?)));
        }
        Ok(detached.map(|d| (None, d)))
    }

    /// A condition with its keys, the comparator registered for its editor.
    fn view(&self, handle: Handle, key: i64, cond: &Value) -> Value {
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
        json!({
            "key": key,
            "kind": cond["kind"],
            "comparator": cond["comparator"],
            "comparator_key": ckey,
            "states": cond["states"],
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

    fn cond_list(&self, cx: &CallCx<'_>) -> Result<Value, PyError> {
        let handle = cx.record.handle;
        let action = snapshot(cx)?;
        let op = operator_of(&action)?;
        let behavior = cx.behavior()?;
        let mut found = Vec::new();
        for (i, el) in conditions(&action).into_iter().enumerate() {
            let cond = self.read_cond(el)?;
            let key = self.st(handle, |st| {
                while st.order.len() <= i {
                    let k = st.alloc();
                    st.order.push(k);
                }
                st.order[i]
            });
            found.push(self.view(handle, key, &cond));
        }
        let count = found.len();
        self.st(handle, |st| st.order.truncate(count));
        Ok(json!({"op": op, "behavior": behavior, "conds": found}))
    }

    fn cond_one(&self, cx: &CallCx<'_>, key: i64) -> Result<Value, PyError> {
        let Some((_, cond)) = self.cond_by_key(cx, key)? else {
            return Ok(Value::Null);
        };
        let view = self.view(cx.record.handle, key, &cond);
        Ok(json!({"op": 2, "behavior": cx.behavior()?, "cond": view}))
    }

    fn cond_cmp(&self, cx: &CallCx<'_>, ckey: i64) -> Result<Value, PyError> {
        let handle = cx.record.handle;
        let Some((owner, held)) = self.st(handle, |st| {
            st.cmps.get(&ckey).map(|r| (r.owner, r.json.clone()))
        }) else {
            return Ok(Value::Null);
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
        Ok(json!({"cmp": json}))
    }

    /// Notes the counted edits that changed no data (and the base of every rule here).
    fn note_edits(cx: &CallCx<'_>, edits: u64) -> Result<(), PyError> {
        cx.with_action(|m, _| {
            for _ in 0..edits {
                m.note_edit();
            }
            Ok(())
        })
    }

    /// Writes a condition's new state: onto its `<condition>` or, for a removed
    /// condition, what the editor keeps.
    fn store(
        &self,
        cx: &CallCx<'_>,
        key: i64,
        at: Option<usize>,
        current: &Value,
        new: Value,
        edits: u64,
    ) -> Result<(), PyError> {
        let handle = cx.record.handle;
        self.rekey(handle, key, &current["comparator"], &new["comparator"]);
        match at {
            Some(p) => {
                if new != *current {
                    let el = cond_element(&new)?;
                    cx.with_action(|m, id| {
                        m.edit_action_counted(id, edits, |a| replace_nth(a, p, el));
                        Ok(())
                    })?;
                } else {
                    Self::note_edits(cx, edits)?;
                }
            }
            None => {
                self.st(handle, |st| st.detached.insert(key, new));
                Self::note_edits(cx, edits)?;
            }
        }
        Ok(())
    }

    fn cond_apply(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let key = arg_i64(args, 0)?;
        let edits = edits_of(args, 2)?;
        let Some((at, current)) = self.cond_by_key(cx, key)? else {
            return Err(int_key(key));
        };
        let new = self.written(&current, arg(args, 1)?)?;
        self.store(cx, key, at, &current, new, edits)?;
        Ok(Value::Null)
    }

    fn cond_apply_cmp(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let ckey = arg_i64(args, 0)?;
        let cj = arg(args, 1)?;
        let edits = edits_of(args, 2)?;
        let handle = cx.record.handle;
        let Some((owner, held)) = self.st(handle, |st| {
            st.cmps.get(&ckey).map(|r| (r.owner, r.json.clone()))
        }) else {
            return Err(int_key(ckey));
        };
        // `_write_comparator` reads the held object's fields: another kind has none.
        if held["type"] != cj["type"] {
            match cj["type"].as_str() {
                Some("range") => return Err(py_error("KeyError", "'lower'")),
                Some("direction") => return Err(py_error("KeyError", "'directions'")),
                _ => {}
            }
        }
        let live = match owner {
            Some(o) => self.cond_by_key(cx, o)?.map(|(at, c)| (o, at, c)),
            None => None,
        };
        match live {
            Some((o, at, current)) if current["comparator"]["type"] == held["type"] => {
                let mut new = current.clone();
                new["comparator"] = cj.clone();
                self.store(cx, o, at, &current, new, edits)?;
            }
            _ => {
                self.st(handle, |st| {
                    if let Some(r) = st.cmps.get_mut(&ckey) {
                        r.json = cj.clone();
                    }
                });
                Self::note_edits(cx, edits)?;
            }
        }
        Ok(Value::Null)
    }

    fn cond_set_operator(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let value = arg_i64(args, 0)?;
        let edits = edits_of(args, 1)?;
        let text = match value {
            1 => "any",
            2 => "all",
            other => {
                return Err(py_error(
                    "ValueError",
                    format!("{other} is not a valid LogicalOperator"),
                ))
            }
        };
        cx.with_action(|m, id| {
            m.edit_action_counted(id, edits, |a| {
                super::fields::set_property(a, "logical-operator", "string", text);
            });
            Ok(())
        })?;
        Ok(Value::Null)
    }

    fn cond_append(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let handle = cx.record.handle;
        let kind = arg_str(args, 0)?;
        let edits = edits_of(args, 2)?;
        if !KINDS.contains(&kind) {
            return Err(py_error("KeyError", format!("'{kind}'")));
        }
        let blank = json!({"kind": kind, "comparator": null, "states": []});
        let new = self.written(&blank, arg(args, 1)?)?;
        let el = cond_element(&new)?;
        let count = conditions(&snapshot(cx)?).len();
        self.sync_order(handle, count);
        cx.with_action(|m, id| {
            m.edit_action_counted(id, edits, |a| insert_condition(a, el));
            Ok(())
        })?;
        Ok(json!(self.st(handle, |st| {
            let key = st.alloc();
            st.order.push(key);
            key
        })))
    }

    fn cond_remove(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let handle = cx.record.handle;
        let index = arg_i64(args, 0)?;
        let edits = edits_of(args, 1)?;
        let action = snapshot(cx)?;
        let list = conditions(&action);
        let count = list.len() as i64;
        let at = if index < 0 { index + count } else { index };
        if at < 0 || at >= count {
            return Err(py_error("IndexError", "list index out of range"));
        }
        let at = at as usize;
        let removed = self.read_cond(list[at])?;
        self.sync_order(handle, list.len());
        cx.with_action(|m, id| {
            m.edit_action_counted(id, edits, |a| remove_nth(a, at));
            Ok(())
        })?;
        let key = self.st(handle, |st| {
            let key = st.order.remove(at);
            st.detached.insert(key, removed);
            key
        });
        Ok(json!(key))
    }

    fn cond_created(&self, cx: &CallCx<'_>, args: &[Value]) -> Result<Value, PyError> {
        let key = arg_i64(args, 0)?;
        let address = u64::try_from(arg_i64(args, 1)?).unwrap_or(0);
        let joystick = arg(args, 2)?.as_bool().unwrap_or(false);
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
            Ok(Value::Null)
        })
    }

    fn program(cx: &CallCx<'_>, name: &str) -> Result<Value, PyError> {
        if let Some(rest) = name.strip_prefix("showNotification:") {
            let mut parts = rest.splitn(2, ':');
            let (title, text) = (parts.next().unwrap_or_default(), parts.next());
            let text = text.ok_or_else(|| {
                py_error(
                    "ValueError",
                    "not enough values to unpack (expected 3, got 2)",
                )
            })?;
            cx.port().send(Notice::ShowNotification {
                title: title.to_owned(),
                text: text.to_owned(),
            });
            return Ok(Value::Null);
        }
        let topic = Topic::from_python_name(name).ok_or_else(|| {
            py_error(
                "AttributeError",
                format!("'Signal' object has no attribute '{name}'"),
            )
        })?;
        cx.port().send(Notice::Plain(topic));
        Ok(Value::Null)
    }

    /// A condition changed outside the editor (Python `AbstractCondition._changed`): the
    /// condition `key`'s editor of the record `handle` is told, when it is still open.
    pub fn condition_changed(
        &self,
        backend: &RustEditorBackend,
        handle: Handle,
        key: i64,
        what: &str,
    ) {
        if backend.record(handle).is_none() {
            return;
        }
        let address = self.st(handle, |st| st.watchers.get(&key).map(|w| w.address));
        if let Some(address) = address {
            self.env.condition_changed(address, what);
        }
    }

    /// The device names changed (Python `signal.deviceNamesChanged`): each open Joystick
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

fn edits_of(args: &[Value], i: usize) -> Result<u64, PyError> {
    Ok(u64::try_from(arg_i64(args, i)?).unwrap_or(0))
}

/// `_make_comparator`: a new comparator object (a range puts its limits in order, a
/// pressed one keeps only the tests there are).
fn made_comparator(cj: &Value) -> Result<Value, PyError> {
    Ok(match cj["type"].as_str().unwrap_or_default() {
        "range" => {
            let lower = as_num(&cj["lower"]).ok_or_else(|| py_error("KeyError", "'lower'"))?;
            let upper = as_num(&cj["upper"]).ok_or_else(|| py_error("KeyError", "'upper'"))?;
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
                    return Err(py_error("KeyError", format!("'{name}'")));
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

fn snapshot(cx: &CallCx<'_>) -> Result<Element, PyError> {
    cx.with_action(|m, id| m.action(id).cloned().ok_or_else(|| key_error(id)))
}

fn operator_of(action: &Element) -> Result<i64, PyError> {
    match read_string(action, "logical-operator").as_deref() {
        Some("any") => Ok(1),
        Some("all") => Ok(2),
        Some(other) => Err(gremlin_py_error(
            "GremlinError",
            &format!("Invalid logical operator type: {other}"),
        )),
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

fn comparator_element(c: &Value) -> Result<Element, PyError> {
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
                    as_num(&c[field]).ok_or_else(|| py_error("KeyError", format!("'{field}'")))?;
                push("float", name, &py_float(v));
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
                    .ok_or_else(|| py_error("KeyError", format!("'{member}'")))?;
                push("hat_direction", "direction", name);
            }
        }
    }
    Ok(node)
}

/// One condition as `to_xml` writes it (a condition with no comparator is a draft: its
/// `<comparator>` is left out; saving drops it as `is_valid` does).
pub(crate) fn cond_element(cond: &Value) -> Result<Element, PyError> {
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
            Err(py_error(
                "AttributeError",
                format!("a {} state in a {kind} condition", s["k"]),
            ))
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

impl TagCalls for ConditionCalls {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        Some(match name {
            "qml_path" => Ok(json!(format!(
                "file:///{}",
                cx.world().plugin_file("condition/ConditionAction.qml")
            ))),
            "cond_list" => self.cond_list(cx),
            "cond_one" => arg_i64(args, 0).and_then(|k| self.cond_one(cx, k)),
            "cond_cmp" => arg_i64(args, 0).and_then(|k| self.cond_cmp(cx, k)),
            "cond_env" => arg_str(args, 0).and_then(|n| self.env.ask(n, &args[1..])),
            "cond_apply" => self.cond_apply(cx, args),
            "cond_apply_cmp" => self.cond_apply_cmp(cx, args),
            "cond_set_operator" => self.cond_set_operator(cx, args),
            "cond_append" => self.cond_append(cx, args),
            "cond_note" => {
                edits_of(args, 0).and_then(|n| Self::note_edits(cx, n).map(|()| Value::Null))
            }
            "cond_remove" => self.cond_remove(cx, args),
            "cond_register" => arg(args, 0).map(|cond| {
                // A condition with no list (Python took the object; here its state).
                json!(self.st(cx.record.handle, |st| {
                    let key = st.alloc();
                    st.detached.insert(key, cond.clone());
                    key
                }))
            }),
            "cond_kind" => arg_i64(args, 0).and_then(|key| {
                self.cond_by_key(cx, key)?
                    .map(|(_, c)| c["kind"].clone())
                    .ok_or_else(|| int_key(key))
            }),
            "cond_created" => self.cond_created(cx, args),
            "cond_dispose" => arg_i64(args, 0).map(|key| {
                self.st(cx.record.handle, |st| {
                    if let Some(w) = st.watchers.get_mut(&key) {
                        w.connected = false;
                    }
                });
                Value::Null
            }),
            "cond_identifier" => (|| {
                let parent = u64::try_from(arg_i64(args, 0)?).unwrap_or(0);
                Ok(json!(self.env.identifier_made(
                    parent,
                    arg_str(args, 1)?,
                    arg_i64(args, 2)?
                )))
            })(),
            "cond_identifier_read" => arg_i64(args, 0).map(|a| {
                let (kind, number) = self.env.identifier_read(u64::try_from(a).unwrap_or(0));
                json!([kind, number])
            }),
            "program" => arg_str(args, 0).and_then(|n| Self::program(cx, n)),
            _ => return None,
        })
    }

    fn closed(&self, record: &Record) -> bool {
        lock(&self.state).remove(&record.handle);
        false
    }
}
