// SPDX-License-Identifier: GPL-3.0-only

//! The Scripts window's rules against `testdata/golden.json`, made by `testdata/gen_golden.py`
//! from the real Python models (`gremlin/ui/script.py`) over real variables and the real
//! `ScriptManager` with the Logical Device, OSC rows and modes faked. Each step of each
//! scenario is replayed here through the rules over a fake backend that keeps the same state
//! the Python variables keep; the result (or error), the signals with the variable's state
//! at each one, and the state after must equal what the Python models gave.

use super::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("golden.json")
}

// ---- the fake variables -----------------------------------------------------------------------

const AXIS: &str = "axis";
const BUTTON: &str = "button";
const HAT: &str = "hat";

/// The Logical Device's controls by permanent id (the generator's `FakeLD`).
fn ld_controls() -> Vec<(&'static str, (&'static str, i64))> {
    vec![
        ("u-axis3", (AXIS, 3)),
        ("u-btn2", (BUTTON, 2)),
        ("u-axis7", (AXIS, 7)),
    ]
}

/// The OSC rows (uid, label, type).
fn osc_rows() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("o1", "/fader/2", AXIS),
        ("o2", "/Fader/1", AXIS),
        ("o3", "/push/1", BUTTON),
        ("o4", "/knob/hat", HAT),
    ]
}

#[derive(Debug, Clone)]
enum State {
    Bool(bool),
    Float {
        v: f64,
        lo: f64,
        hi: f64,
    },
    Int {
        v: i64,
        lo: i64,
        hi: i64,
    },
    Keyboard(Option<String>),
    Logical {
        ty: String,
        id: i64,
        uid: Option<String>,
        valid: Vec<&'static str>,
    },
    Osc {
        uid: Option<String>,
        valid: Vec<&'static str>,
    },
    Mode(String),
    Selection {
        options: Vec<String>,
        index: usize,
    },
    Text(String),
    Physical {
        guid: Option<String>,
        ty: String,
        id: i64,
        valid: Vec<&'static str>,
    },
    Virtual {
        vjoy: i64,
        ty: String,
        id: i64,
        valid: Vec<&'static str>,
    },
}

struct Var {
    name: &'static str,
    description: &'static str,
    tag: &'static str,
    optional: bool,
    state: State,
}

fn s(x: &str) -> String {
    x.to_owned()
}

/// The generator's `make_variables`, by key.
fn make_var(key: &str) -> Var {
    let both = vec![AXIS, BUTTON];
    let ld = |uid: &str| {
        let (ty, id) = ld_controls()
            .into_iter()
            .find(|c| c.0 == uid)
            .map_or((AXIS, 9), |c| c.1);
        State::Logical {
            ty: s(ty),
            id,
            uid: Some(s(uid)),
            valid: vec![AXIS, BUTTON],
        }
    };
    let (name, description, tag, optional, state) = match key {
        "bool" => ("Flag", "A flag", "bool", true, State::Bool(false)),
        "float" => (
            "Gain",
            "How much",
            "float",
            false,
            State::Float {
                v: 0.5,
                lo: 0.0,
                hi: 2.0,
            },
        ),
        "int" => (
            "Count",
            "",
            "int",
            true,
            State::Int {
                v: 3,
                lo: 1,
                hi: 10,
            },
        ),
        "keyboard_unset" => (
            "Key",
            "pick a key",
            "keyboard",
            false,
            State::Keyboard(None),
        ),
        "keyboard_set" => ("Key2", "", "keyboard", true, State::Keyboard(Some(s("A")))),
        "logical" => (
            "LD",
            "a logical control",
            "logical-device",
            false,
            ld("u-axis3"),
        ),
        "logical_missing" => (
            "LD",
            "a logical control",
            "logical-device",
            false,
            ld("u-gone"),
        ),
        "osc_unset" => (
            "OSC",
            "an osc input",
            "osc-input",
            true,
            State::Osc {
                uid: None,
                valid: both,
            },
        ),
        "osc_chosen" => (
            "OSC",
            "an osc input",
            "osc-input",
            true,
            State::Osc {
                uid: Some(s("o3")),
                valid: both,
            },
        ),
        "osc_missing" => (
            "OSC",
            "an osc input",
            "osc-input",
            true,
            State::Osc {
                uid: Some(s("o9")),
                valid: both,
            },
        ),
        "mode" => (
            "Mode",
            "which mode",
            "mode",
            true,
            State::Mode(s("Default")),
        ),
        "selection" => (
            "Choice",
            "pick one",
            "selection",
            true,
            State::Selection {
                options: vec![s("a"), s("b"), s("c")],
                index: 1,
            },
        ),
        "string" => ("Text", "some text", "string", false, State::Text(s(""))),
        "physical" => (
            "Pad",
            "a control",
            "physical-input",
            false,
            State::Physical {
                guid: None,
                ty: s(AXIS),
                id: 1,
                valid: both,
            },
        ),
        "virtual" => (
            "Out",
            "an output",
            "vjoy",
            false,
            State::Virtual {
                vjoy: 1,
                ty: s(AXIS),
                id: 1,
                valid: both,
            },
        ),
        other => panic!("no variable {other}"),
    };
    Var {
        name,
        description,
        tag,
        optional,
        state,
    }
}

fn kind_of(key: &str) -> Option<Kind> {
    Some(match key.split('_').next()? {
        "bool" => Kind::Bool,
        "float" => Kind::Float,
        "int" => Kind::Int,
        "keyboard" => Kind::Keyboard,
        "logical" => Kind::LogicalDevice,
        "osc" => Kind::OscInput,
        "mode" => Kind::Mode,
        "selection" => Kind::Selection,
        "string" => Kind::String,
        "physical" => Kind::PhysicalInput,
        "virtual" => Kind::VirtualInput,
        _ => return None,
    })
}

fn py_err(kind: &str, msg: &str) -> PyError {
    PyError::new(kind, msg)
}

fn find_control(uid: &str) -> Option<(&'static str, i64)> {
    ld_controls().into_iter().find(|c| c.0 == uid).map(|c| c.1)
}

/// The scripts of the list scenario: (path, name, variable keys, load error, starting).
type FakeScript = (String, String, Vec<String>, String, bool);

#[derive(Default)]
struct Fake {
    /// Variables by handle; the handle is the index in `keys`.
    vars: Mutex<Vec<Var>>,
    keys: Mutex<Vec<String>>,
    key_names: HashMap<String, String>,
    scripts: Mutex<Vec<FakeScript>>,
}

impl Fake {
    fn new(key_names: HashMap<String, String>) -> Fake {
        Fake {
            key_names,
            ..Fake::default()
        }
    }

    /// A variable by key; the same key gives the same handle.
    fn handle(&self, key: &str) -> Handle {
        let mut keys = self.keys.lock().unwrap();
        if let Some(i) = keys.iter().position(|k| k == key) {
            return i as Handle;
        }
        keys.push(key.to_owned());
        if key != "alien" {
            self.vars.lock().unwrap().push(make_var(key));
        } else {
            self.vars.lock().unwrap().push(Var {
                name: "Alien",
                description: "",
                tag: "alien",
                optional: true,
                state: State::Bool(false),
            });
        }
        (keys.len() - 1) as Handle
    }

    fn with<T>(&self, h: Handle, f: impl FnOnce(&mut Var) -> T) -> T {
        f(&mut self.vars.lock().unwrap()[h as usize])
    }

    /// The state the generator's `snap` records.
    fn snapshot(&self, h: Handle) -> Value {
        self.with(h, |v| match &v.state {
            State::Bool(b) => json!({"value": b}),
            State::Float { v, .. } => json!({"value": v}),
            State::Int { v, .. } => json!({"value": v}),
            State::Text(t) => json!({"value": t}),
            State::Mode(m) => json!({"value": m}),
            State::Selection { options, index } => json!({"value": options[*index]}),
            State::Keyboard(k) => json!({"key": k}),
            State::Logical { ty, id, uid, .. } => json!({"type": ty, "id": id, "uid": uid}),
            State::Osc { uid, .. } => json!({"uid": uid}),
            State::Physical { guid, ty, id, .. } => json!({"guid": guid, "type": ty, "id": id}),
            State::Virtual { vjoy, ty, id, .. } => json!({"vjoy": vjoy, "type": ty, "id": id}),
        })
    }

    fn norm_path(p: &str) -> String {
        p.replace('/', "\\")
    }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    let (lo, hi) = if lo > hi { (hi, lo) } else { (lo, hi) };
    hi.min(lo.max(v))
}

impl ScriptsBackend for Fake {
    fn script_count(&self) -> usize {
        self.scripts.lock().unwrap().len()
    }
    fn script_text(&self, row: usize, field: Field) -> Res<String> {
        let all = self.scripts.lock().unwrap();
        let sc = all
            .get(row)
            .ok_or_else(|| py_err("IndexError", "list index out of range"))?;
        Ok(match field {
            Field::Path => sc.0.clone(),
            Field::Name => sc.1.clone(),
            Field::LoadError => sc.3.clone(),
        })
    }
    fn script_starting(&self, row: usize) -> Res<bool> {
        let all = self.scripts.lock().unwrap();
        Ok(all
            .get(row)
            .ok_or_else(|| py_err("IndexError", "list index out of range"))?
            .4)
    }
    fn script_variables(&self, row: usize) -> Res<Vec<Handle>> {
        let keys = self
            .scripts
            .lock()
            .unwrap()
            .get(row)
            .ok_or_else(|| py_err("IndexError", "list index out of range"))?
            .2
            .clone();
        Ok(keys.iter().map(|k| self.handle(k)).collect())
    }
    fn kind(&self, var: Handle) -> Res<Kind> {
        let key = self.keys.lock().unwrap()[var as usize].clone();
        kind_of(&key).ok_or_else(|| py_err("KeyError", ""))
    }
    fn add_script(&self, qml_url: &str) -> Res<()> {
        let path = Fake::norm_path(qml_url.strip_prefix("file:///").unwrap_or(qml_url));
        let mut all = self.scripts.lock().unwrap();
        let names: Vec<&String> = all.iter().filter(|x| x.0 == path).map(|x| &x.1).collect();
        let name = (0..=names.len())
            .map(|i| format!("Instance {}", i + 1))
            .find(|c| !names.contains(&c))
            .ok_or_else(|| py_err("GremlinError", "default name"))?;
        all.push((path, name, vec![], String::new(), false));
        all.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        Ok(())
    }
    fn index_of(&self, path: &str, name: &str) -> Res<i32> {
        let path = Fake::norm_path(path);
        self.scripts
            .lock()
            .unwrap()
            .iter()
            .position(|x| x.0 == path && x.1 == name)
            .map(|i| i as i32)
            .ok_or_else(|| {
                py_err(
                    "GremlinError",
                    &format!("Unable to find script {path} with name '{name}'"),
                )
            })
    }
    fn remove_script(&self, path: &str, name: &str) -> Res<()> {
        let path = Fake::norm_path(path);
        let mut all = self.scripts.lock().unwrap();
        if let Some(i) = all.iter().position(|x| x.0 == path && x.1 == name) {
            all.remove(i);
        }
        Ok(())
    }
    fn rename_script(&self, path: &str, old: &str, new: &str) -> Res<()> {
        let path = Fake::norm_path(path);
        let mut all = self.scripts.lock().unwrap();
        let taken = all.iter().any(|x| x.0 == path && x.1 == new);
        if !taken {
            let Some(found) = all.iter_mut().find(|x| x.0 == path && x.1 == old) else {
                return Err(py_err(
                    "AttributeError",
                    "'NoneType' object has no attribute 'name' and no __dict__ for setting new attributes",
                ));
            };
            found.1 = new.to_owned();
            all.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        }
        Ok(())
    }

    fn info(&self, var: Handle) -> Res<VarInfo> {
        Ok(self.with(var, |v| VarInfo {
            description: v.description.to_owned(),
            name: v.name.to_owned(),
            tag: v.tag.to_owned(),
            is_optional: v.optional,
        }))
    }
    fn is_valid(&self, var: Handle) -> Res<bool> {
        Ok(self.with(var, |v| match &v.state {
            State::Bool(_) | State::Float { .. } | State::Int { .. } | State::Selection { .. } => {
                true
            }
            State::Text(t) => !t.is_empty(),
            State::Mode(m) => m == "Default" || m == "Combat",
            State::Keyboard(k) => k.is_some(),
            State::Logical { ty, id, uid, valid } => {
                let missing = uid.as_deref().is_some_and(|u| find_control(u).is_none());
                let current = uid
                    .as_deref()
                    .and_then(find_control)
                    .unwrap_or((ty.as_str(), *id));
                let _ = valid;
                !missing && ld_controls().iter().any(|c| c.1 == current)
            }
            State::Osc { uid, valid } => uid
                .as_deref()
                .and_then(|u| osc_rows().into_iter().find(|r| r.0 == u))
                .is_some_and(|r| valid.contains(&r.2)),
            State::Physical {
                guid, ty, valid, ..
            } => guid.is_some() && valid.contains(&ty.as_str()),
            State::Virtual { ty, valid, .. } => valid.contains(&ty.as_str()),
        }))
    }
    fn value(&self, var: Handle) -> Res<Val> {
        self.with(var, |v| match &v.state {
            State::Bool(b) => Ok(Val::Bool(*b)),
            State::Float { v, .. } => Ok(Val::Float(*v)),
            State::Int { v, .. } => Ok(Val::Int(*v)),
            State::Text(t) => Ok(Val::Text(t.clone())),
            State::Mode(m) => Ok(Val::Text(m.clone())),
            State::Selection { options, index } => Ok(Val::Text(options[*index].clone())),
            _ => Err(py_err("AttributeError", "value")),
        })
    }
    fn set_value(&self, var: Handle, value: Val) -> Res<()> {
        self.with(var, |v| match (&mut v.state, value) {
            (State::Bool(b), Val::Bool(n)) => {
                *b = n;
                Ok(())
            }
            (State::Float { v, lo, hi }, Val::Float(n)) => {
                *v = clamp(n, *lo, *hi);
                Ok(())
            }
            (State::Int { v, lo, hi }, Val::Int(n)) => {
                *v = clamp(n as f64, *lo as f64, *hi as f64) as i64;
                Ok(())
            }
            (State::Text(t), Val::Text(n)) | (State::Mode(t), Val::Text(n)) => {
                *t = n;
                Ok(())
            }
            (State::Selection { options, index }, Val::Text(n)) => {
                *index = options
                    .iter()
                    .position(|o| *o == n)
                    .ok_or_else(|| py_err("ValueError", &format!("'{n}' is not in list")))?;
                Ok(())
            }
            _ => Err(py_err("TypeError", "value")),
        })
    }
    fn range(&self, var: Handle) -> Res<(f64, f64)> {
        self.with(var, |v| match &v.state {
            State::Float { lo, hi, .. } => Ok((*lo, *hi)),
            State::Int { lo, hi, .. } => Ok((*lo as f64, *hi as f64)),
            _ => Err(py_err("AttributeError", "min_value")),
        })
    }
    fn options(&self, var: Handle) -> Res<Vec<String>> {
        self.with(var, |v| match &v.state {
            State::Selection { options, .. } => Ok(options.clone()),
            _ => Err(py_err("AttributeError", "options")),
        })
    }
    fn valid_types(&self, var: Handle) -> Res<Vec<String>> {
        self.with(var, |v| match &v.state {
            State::Logical { valid, .. }
            | State::Physical { valid, .. }
            | State::Virtual { valid, .. }
            | State::Osc { valid, .. } => Ok(valid.iter().map(|t| (*t).to_owned()).collect()),
            _ => Err(py_err("AttributeError", "valid_types")),
        })
    }

    fn key_name(&self, var: Handle) -> Res<Option<String>> {
        self.with(var, |v| match &v.state {
            State::Keyboard(k) => Ok(k.clone()),
            _ => Err(py_err("AttributeError", "value")),
        })
    }
    fn set_key(&self, var: Handle, identifier: &[i64]) -> Res<()> {
        let key = format!("{},{}", identifier[0], identifier[1]);
        let name = self
            .key_names
            .get(&key)
            .cloned()
            .ok_or_else(|| py_err("KeyError", &key))?;
        self.with(var, |v| {
            v.state = State::Keyboard(Some(name));
            Ok(())
        })
    }

    fn ld_label(&self, var: Handle) -> Res<String> {
        self.with(var, |v| match &v.state {
            State::Logical { ty, id, uid, .. } => {
                let (t, i) = uid
                    .as_deref()
                    .and_then(find_control)
                    .unwrap_or((ty.as_str(), *id));
                Ok(format!("LD {t} {i}"))
            }
            _ => Err(py_err("AttributeError", "value")),
        })
    }
    fn ld_shown(&self, var: Handle) -> Res<(String, i64)> {
        self.with(var, |v| match &v.state {
            State::Logical { ty, id, uid, .. } => Ok(uid
                .as_deref()
                .and_then(find_control)
                .map_or((ty.clone(), *id), |c| (c.0.to_owned(), c.1))),
            _ => Err(py_err("AttributeError", "_identifier")),
        })
    }
    fn ld_choose(&self, var: Handle, input_type: &str, input_id: i64) -> Res<bool> {
        self.with(var, |v| match &mut v.state {
            State::Logical { ty, id, uid, valid } => {
                if !valid.contains(&input_type) {
                    return Ok(false);
                }
                *ty = input_type.to_owned();
                *id = input_id;
                *uid = ld_controls()
                    .into_iter()
                    .find(|c| c.1 == (input_type, input_id))
                    .map(|c| c.0.to_owned());
                Ok(true)
            }
            _ => Err(py_err("AttributeError", "_identifier")),
        })
    }

    fn identifier_object(&self, _parent: usize, _input_type: &str, _input_id: i64) -> Res<usize> {
        Err(py_err("NotImplementedError", "the fake makes no QObjects"))
    }
    fn identifier_fields(&self, _address: usize) -> Res<(String, i64)> {
        Err(py_err("NotImplementedError", "the fake reads no QObjects"))
    }

    fn osc_choices(&self, var: Handle) -> Res<Vec<(String, String)>> {
        self.with(var, |v| match &v.state {
            State::Osc { valid, .. } => {
                let mut rows: Vec<_> = osc_rows()
                    .into_iter()
                    .filter(|r| valid.contains(&r.2))
                    .collect();
                rows.sort_by_key(|r| r.1.to_lowercase());
                Ok(rows
                    .into_iter()
                    .map(|r| (r.0.to_owned(), r.1.to_owned()))
                    .collect())
            }
            _ => Err(py_err("AttributeError", "choices")),
        })
    }
    fn osc_is_missing(&self, var: Handle) -> Res<bool> {
        self.with(var, |v| match &v.state {
            State::Osc { uid, .. } => Ok(uid
                .as_deref()
                .is_some_and(|u| !osc_rows().iter().any(|r| r.0 == u))),
            _ => Err(py_err("AttributeError", "is_missing")),
        })
    }
    fn osc_uid(&self, var: Handle) -> Res<Option<String>> {
        self.with(var, |v| match &v.state {
            State::Osc { uid, .. } => Ok(uid.clone()),
            _ => Err(py_err("AttributeError", "uid")),
        })
    }
    fn set_osc_uid(&self, var: Handle, new: &str) -> Res<()> {
        self.with(var, |v| match &mut v.state {
            State::Osc { uid, .. } => {
                *uid = Some(new.to_owned()).filter(|u| !u.is_empty());
                Ok(())
            }
            _ => Err(py_err("AttributeError", "uid")),
        })
    }

    fn physical_label(&self, var: Handle) -> Res<String> {
        self.with(var, |v| match &v.state {
            State::Physical { guid, ty, id, .. } => Ok(format!(
                "IDENT {} {ty} {id}",
                guid.as_deref().unwrap_or("None")
            )),
            _ => Err(py_err("AttributeError", "value")),
        })
    }
    fn set_physical(&self, var: Handle, event: &JoystickEvent) -> Res<()> {
        self.with(var, |v| match &mut v.state {
            State::Physical { guid, ty, id, .. } => {
                *guid = Some(event.device_guid.clone());
                *ty = event.event_type.clone();
                *id = event.identifier;
                Ok(())
            }
            _ => Err(py_err("AttributeError", "value")),
        })
    }

    fn canonical_input_type(&self, text: &str) -> Res<String> {
        match text.to_lowercase().as_str() {
            "axis" => Ok(s(AXIS)),
            "button" => Ok(s(BUTTON)),
            "hat" => Ok(s(HAT)),
            _ => Err(py_err("GremlinError", "Invalid type in lookup")),
        }
    }
    fn virtual_type(&self, var: Handle) -> Res<String> {
        self.with(var, |v| match &v.state {
            State::Virtual { ty, .. } => Ok(ty.clone()),
            _ => Err(py_err("AttributeError", "_input_type")),
        })
    }
    fn set_virtual_type(&self, var: Handle, input_type: &str) -> Res<()> {
        self.with(var, |v| match &mut v.state {
            State::Virtual { ty, .. } => {
                *ty = input_type.to_owned();
                Ok(())
            }
            _ => Err(py_err("AttributeError", "_input_type")),
        })
    }
    fn virtual_input_id(&self, var: Handle) -> Res<i64> {
        self.with(var, |v| match &v.state {
            State::Virtual { id, .. } => Ok(*id),
            _ => Err(py_err("AttributeError", "input_id")),
        })
    }
    fn set_virtual_input_id(&self, var: Handle, new: i64) -> Res<()> {
        self.with(var, |v| match &mut v.state {
            State::Virtual { id, .. } => {
                *id = new;
                Ok(())
            }
            _ => Err(py_err("AttributeError", "input_id")),
        })
    }
    fn vjoy_id(&self, var: Handle) -> Res<i64> {
        self.with(var, |v| match &v.state {
            State::Virtual { vjoy, .. } => Ok(*vjoy),
            _ => Err(py_err("AttributeError", "vjoy_id")),
        })
    }
    fn set_vjoy_id(&self, var: Handle, new: i64) -> Res<()> {
        self.with(var, |v| match &mut v.state {
            State::Virtual { vjoy, .. } => {
                *vjoy = new;
                Ok(())
            }
            _ => Err(py_err("AttributeError", "vjoy_id")),
        })
    }
}

// ---- replaying a scenario ---------------------------------------------------------------------

fn error_json(e: &PyError) -> Value {
    json!({"type": e.kind, "msg": e.msg})
}

fn num(v: &Val) -> Value {
    match v {
        Val::Bool(b) => json!(b),
        Val::Int(i) => json!(i),
        Val::Float(f) => json!(f),
        Val::Text(t) => json!(t),
    }
}

/// Numbers compare by value (JSON 2 and 2.0), everything else exactly.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q)))
        }
        _ => a == b,
    }
}

fn val_of(prop: &str, arg: &Value) -> Val {
    match arg {
        Value::Bool(b) => Val::Bool(*b),
        Value::Number(n) if prop == "value" && n.is_i64() => Val::Int(n.as_i64().unwrap()),
        Value::Number(n) => Val::Float(n.as_f64().unwrap()),
        Value::String(t) => Val::Text(t.clone()),
        other => panic!("value {other}"),
    }
}

/// One step on a variable model: (result, error); signals go to `sink`.
fn do_step(
    be: &Fake,
    var: &Variable,
    osc: &mut OscState,
    step: &Value,
    sink: &mut dyn FnMut(VarSignal),
) -> (Value, Option<PyError>) {
    let op = step["op"].as_str().unwrap();
    let ok = |r: Res<Value>| match r {
        Ok(v) => (v, None),
        Err(e) => (Value::Null, Some(e)),
    };
    let nothing = |r: Res<()>| match r {
        Ok(()) => (Value::Null, None),
        Err(e) => (Value::Null, Some(e)),
    };
    match op {
        "get" => {
            let prop = step["prop"].as_str().unwrap();
            ok(match prop {
                "name" => var.name(be).map(|v| json!(v)),
                "description" => var.description(be).map(|v| json!(v)),
                "type" => var.tag(be).map(|v| json!(v)),
                "isOptional" => var.is_optional(be).map(|v| json!(v)),
                "isValid" => var.is_valid(be).map(|v| json!(v)),
                "value" => var.value(be).map(|v| num(&v)),
                "minValue" => var.range(be).map(|r| json!(r.0)),
                "maxValue" => var.range(be).map(|r| json!(r.1)),
                "label" => var.label(be).map(|v| json!(v)),
                "validTypes" => var.valid_types(be).map(|v| json!(v)),
                "options" if var.kind == Kind::OscInput => {
                    osc.options(var.var, be).map(|v| json!(v))
                }
                "options" => var.options(be).map(|v| json!(v)),
                "currentIndex" => osc.current_index(var.var, be).map(|v| json!(v)),
                "logicalInputIdentifier" => var
                    .logical_input(be)
                    .map(|(t, i)| json!({"guid": "LD-GUID", "type": t, "id": i})),
                "inputType" => var.input_type(be).map(|v| json!(v)),
                "inputId" => var.input_id(be).map(|v| json!(v)),
                "vjoyId" => var.vjoy_id(be).map(|v| json!(v)),
                other => panic!("property {other}"),
            })
        }
        "set" => {
            let prop = step["prop"].as_str().unwrap();
            let arg = &step["arg"];
            nothing(match prop {
                "value" => var.set_value(be, val_of("value", arg), sink),
                "logicalInputIdentifier" => var.set_logical_input(
                    be,
                    arg["type"].as_str().unwrap(),
                    arg["id"].as_i64().unwrap(),
                    sink,
                ),
                "inputType" => var.set_input_type(be, arg.as_str().unwrap(), sink),
                "inputId" => var.set_input_id(be, arg.as_i64().unwrap(), sink),
                "vjoyId" => var.set_vjoy_id(be, arg.as_i64().unwrap(), sink),
                other => panic!("property {other}"),
            })
        }
        "call" => {
            let slot = step["slot"].as_str().unwrap();
            let arg = &step["arg"];
            nothing(match slot {
                "updateKeyboard" => {
                    let events: Vec<KeyEvent> = arg
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| KeyEvent {
                            identifier: vec![
                                e["key"][0].as_i64().unwrap(),
                                i64::from(e["key"][1].as_bool().unwrap()),
                            ],
                        })
                        .collect();
                    var.update_keyboard(be, &events, sink)
                }
                "updateJoystick" => {
                    let events: Vec<JoystickEvent> = arg
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| JoystickEvent {
                            device_guid: e["guid"].as_str().unwrap().to_owned(),
                            event_type: e["type"].as_str().unwrap().to_owned(),
                            identifier: e["id"].as_i64().unwrap(),
                        })
                        .collect();
                    var.update_joystick(be, &events, sink)
                }
                "select" => osc.select(var.var, be, arg.as_i64().unwrap() as i32, sink),
                other => panic!("slot {other}"),
            })
        }
        other => panic!("op {other}"),
    }
}

#[test]
fn every_variable_model_gives_what_python_gave() {
    let g = golden();
    let key_names: HashMap<String, String> = g["key_names"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    let mut steps_checked = 0;
    for scenario in g["variables"].as_array().unwrap() {
        let key = scenario["key"].as_str().unwrap();
        let be = Fake::new(key_names.clone());
        let h = be.handle(key);
        assert!(
            same(&be.snapshot(h), &scenario["init"]),
            "{key}: starts as {} not {}",
            be.snapshot(h),
            scenario["init"]
        );
        let var = Variable::new(be.kind(h).unwrap(), h);
        let mut osc = OscState::default();
        for (n, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            let log = RefCell::new(Vec::<Value>::new());
            let (result, error) = {
                let mut sink = |sig: VarSignal| {
                    let name = match sig {
                        VarSignal::Changed => "changed",
                        VarSignal::ValidityChanged => "validityChanged",
                    };
                    log.borrow_mut().push(json!([name, be.snapshot(h)]));
                };
                do_step(&be, &var, &mut osc, &step["step"], &mut sink)
            };
            let want = &step["error"];
            match (&error, want) {
                (None, Value::Null) => {
                    assert!(
                        same(&result, &step["result"]),
                        "{key} step {n} {}: got {result}, Python {}",
                        step["step"],
                        step["result"]
                    );
                }
                (Some(e), w) if !w.is_null() => assert!(
                    same(&error_json(e), w),
                    "{key} step {n} {}: error {e}, Python {w}",
                    step["step"]
                ),
                (got, w) => panic!("{key} step {n} {}: error {got:?}, Python {w}", step["step"]),
            }
            assert!(
                same(&Value::Array(log.into_inner()), &step["signals"]),
                "{key} step {n} {}: signals differ",
                step["step"]
            );
            assert!(
                same(&be.snapshot(h), &step["state"]),
                "{key} step {n} {}: state {} not {}",
                step["step"],
                be.snapshot(h),
                step["state"]
            );
            steps_checked += 1;
        }
    }
    assert!(steps_checked > 150, "{steps_checked} steps");
}

// ---- the list ---------------------------------------------------------------------------------

fn list_signal(sig: &ListSignal, be: &Fake) -> Value {
    let count = be.script_count();
    match sig {
        ListSignal::LayoutAboutToChange => json!(["layoutAboutToBeChanged"]),
        ListSignal::LayoutChanged => json!(["layoutChanged"]),
        ListSignal::RemoveBegin(a, b) => json!(["rowsAboutToBeRemoved", a, b, count]),
        ListSignal::RemoveEnd(a, b) => json!(["rowsRemoved", a, b, count]),
        ListSignal::DataChanged(a, b) => json!(["dataChanged", a, b]),
    }
}

fn script_rows(be: &Fake) -> Value {
    Value::Array(
        be.scripts
            .lock()
            .unwrap()
            .iter()
            .map(|x| json!([x.0, x.1]))
            .collect(),
    )
}

fn cell_json(be: &Fake, cell: Cell) -> Value {
    match cell {
        Cell::Text(t) => json!(t),
        Cell::Bool(b) => json!(b),
        Cell::Variables(vars) => Value::Array(
            vars.into_iter()
                .map(|(kind, h)| {
                    json!([kind.model_name(), Variable::new(kind, h).name(be).unwrap()])
                })
                .collect(),
        ),
    }
}

#[test]
fn the_list_model_gives_what_python_gave() {
    let g = golden();
    let be = Fake::new(HashMap::new());
    *be.scripts.lock().unwrap() = vec![
        (
            s("C:\\s\\a.py"),
            s("Instance 1"),
            vec![s("bool"), s("float")],
            s(""),
            false,
        ),
        (s("C:\\s\\a.py"), s("Instance 2"), vec![], s("boom"), false),
        (s("C:\\s\\b.py"), s("Main"), vec![s("string")], s(""), true),
    ];
    let mut checked = 0;
    for entry in g["list"].as_array().unwrap() {
        let label = entry["step"].as_str().unwrap();
        let log = RefCell::new(Vec::<Value>::new());
        let mut sink = |sig: ListSignal| {
            log.borrow_mut().push(list_signal(&sig, &be));
        };
        let outcome: Res<Value> = if label == "rowCount" || label == "empty rowCount" {
            if label.starts_with("empty") {
                be.scripts.lock().unwrap().clear();
            }
            Ok(json!(row_count(&be)))
        } else if let Some(rest) = label.strip_prefix("data ") {
            let mut it = rest.split(' ');
            let first = it.next().unwrap();
            if first == "display" {
                data(&be, 0, 0).map(|_| Value::Null)
            } else if first == "unknown" {
                data(&be, 0, 999).map(|_| Value::Null)
            } else {
                let row: usize = first.parse().unwrap();
                let role = it.next().unwrap();
                data(&be, row, role_id(role).unwrap()).map(|c| cell_json(&be, c.expect("a cell")))
            }
        } else if label == "roleNames" {
            Ok(json!(ROLES))
        } else if label == "started" || label == "started after" || label == "empty started" {
            script_started(&be, &mut sink);
            Ok(Value::Null)
        } else if label == "add c.py" {
            add_script(&be, "file:///C:/s/c.py", &mut sink).map(|()| Value::Null)
        } else if label == "add a.py again" {
            add_script(&be, "file:///C:/s/a.py", &mut sink).map(|()| Value::Null)
        } else if label == "add plain path" {
            add_script(&be, "C:/s/0first.py", &mut sink).map(|()| Value::Null)
        } else if label.starts_with("rename") || label == "empty rename" {
            let (old, new) = match label {
                "rename a.py Instance 1 -> Zed" => ("Instance 1", "Zed"),
                "rename a.py Instance 2 -> Zed (taken)" => ("Instance 2", "Zed"),
                _ => ("Nope", "Q"),
            };
            rename_script(&be, "C:/s/a.py", old, new, &mut sink).map(|()| Value::Null)
        } else if label.starts_with("remove") {
            let (path, name) = match label {
                "remove first" => ("C:/s/0first.py", "Instance 1"),
                _ => ("C:/s/b.py", "Main"),
            };
            remove_script(&be, path, name, &mut sink).map(|()| Value::Null)
        } else if label == "alien variables" {
            *be.scripts.lock().unwrap() =
                vec![(s("C:\\s\\x.py"), s("X"), vec![s("alien")], s(""), false)];
            data(&be, 0, role_id("variables").unwrap()).map(|_| Value::Null)
        } else {
            panic!("step {label}");
        };
        match (&outcome, &entry["error"]) {
            (Ok(v), Value::Null) => {
                assert!(
                    same(v, &entry["result"]),
                    "{label}: got {v}, Python {}",
                    entry["result"]
                );
            }
            (Err(e), w) if !w.is_null() => {
                assert!(same(&error_json(e), w), "{label}: error {e}, Python {w}");
            }
            (got, w) => panic!("{label}: got {got:?}, Python error {w}"),
        }
        assert!(
            same(&Value::Array(log.into_inner()), &entry["signals"]),
            "{label}: signals differ"
        );
        assert!(
            same(&script_rows(&be), &entry["list"]),
            "{label}: list {} not {}",
            script_rows(&be),
            entry["list"]
        );
        checked += 1;
    }
    assert!(checked > 30, "{checked} steps");
}

#[test]
fn role_ids_follow_the_python_roles() {
    assert_eq!(role_id("path"), Some(0x101));
    assert_eq!(role_id("starting"), Some(0x105));
    assert_eq!(role_id("display"), None);
}

/// 04 S49: a script variable edit refused during a Run writes no ERROR line (the owner's INFO
/// line is the only record); any other raise still logs once as `<what> raised: ...`. Fails on
/// the old code, where `logged` wrote `ERROR: set value raised: GremlinError: Edit refused...`.
#[test]
fn a_refused_edit_during_a_run_is_not_logged_as_an_error() {
    crate::test_log::capture_logs();
    let refused = PyError::new(
        "GremlinError",
        gremlin_core::profile_model::EDIT_REFUSED_TEXT,
    );
    assert!(refused.is_edit_refusal());
    log_raise("errg5 refused edit", &refused);
    log_raise(
        "errg5 other raise",
        &PyError::new("GremlinError", "errg5 boom"),
    );
    let lines = crate::test_log::lines();
    assert!(
        !lines.iter().any(|l| l.contains("errg5 refused edit")),
        "{lines:?}"
    );
    assert_eq!(
        lines
            .iter()
            .filter(|l| *l == "ERROR: errg5 other raise raised: GremlinError: errg5 boom")
            .count(),
        1
    );
}
