// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page against the real Python `KeyboardLayoutModel` and its store (golden.json,
//! made by `testdata/gen_golden.py`): the key list, groups, names, Undo, Add Key, Delete and
//! the live tint, step by step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::testkit::*;

mod walk;

pub(crate) struct KFake {
    pub(crate) base: FakePage,
    sc: Value,
    pub(crate) pending: Option<KeyLayout>,
    pending_names: Option<Vec<(String, String)>>,
    pub(crate) follow: Cell<FollowState>,
    log: Log,
    /// Called inside `set_pending` (a write the page is making).
    pub(crate) on_write: Option<Box<dyn FnMut()>>,
    /// What `layout()` answers instead, when set (another writer's file).
    pub(crate) other_layout: Rc<RefCell<Option<KeyLayout>>>,
    /// A name not held as unsaved is the file's (the real store's `friendly_name_for`; the
    /// golden's fake answers "" instead, and its steps depend on that).
    pub(crate) merge_names: bool,
}

pub(crate) fn read_layout(v: &Value) -> KeyLayout {
    KeyLayout {
        groups: strs(&v["groups"]),
        order: strs(&v["order"]),
        group_of: v["group_of"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, n)| (k.clone(), n.as_str().unwrap().to_owned()))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

impl KFake {
    pub(crate) fn new(sc: &Value, log: Log) -> Self {
        // The profile fake holds keys by their key id.
        let mut fake_sc = sc.clone();
        let inputs: Vec<Value> = sc["inputs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| {
                        let code = d["code"].as_array().unwrap();
                        json!({
                            "kind": "key",
                            "id": key_id(code[0].as_i64().unwrap(), code[1].as_bool().unwrap()),
                            "mode": d["mode"],
                            "sequences": d["sequences"],
                            "scan": d.get("scan").cloned().unwrap_or(json!({})),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        fake_sc["inputs"] = Value::Array(inputs);
        Self {
            base: FakePage::new(&fake_sc, log.clone()),
            sc: sc.clone(),
            pending: None,
            pending_names: None,
            follow: Cell::new(FollowState {
                input_highlighting: true,
                suspended: false,
                runtime_active: false,
            }),
            log,
            on_write: None,
            other_layout: Rc::default(),
            merge_names: false,
        }
    }

    fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }

    fn key(&self, code: Code) -> Option<&Value> {
        self.sc["keys"]
            .as_array()?
            .iter()
            .find(|k| k["scan"].as_i64() == Some(code.0) && k["ext"].as_bool() == Some(code.1))
    }
}

impl KeyboardEnv for KFake {
    fn layout(&self) -> KeyLayout {
        if let Some(other) = self.other_layout.borrow().clone() {
            return other;
        }
        self.pending
            .clone()
            .unwrap_or_else(|| read_layout(&self.sc["layout"]))
    }
    fn friendly_name_for(&self, ident: i64) -> String {
        let key = format!("key:{ident}");
        match &self.pending_names {
            Some(names) => names
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| {
                    if self.merge_names {
                        self.friendly_name(ident)
                    } else {
                        String::new()
                    }
                }),
            None => self.friendly_name(ident),
        }
    }
    fn friendly_name(&self, ident: i64) -> String {
        self.sc["names"][format!("key:{ident}")]
            .as_str()
            .unwrap_or("")
            .to_owned()
    }
    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        self.pending = Some(layout.clone());
        self.pending_names = Some(names.to_vec());
        let pairs = |p: &[(String, String)]| -> Value {
            Value::Array(p.iter().map(|(k, v)| json!([k, v])).collect())
        };
        let doc = json!({
            "groups": layout.groups,
            "order": layout.order,
            "group_of": pairs(&layout.group_of),
            "names": pairs(names),
        });
        self.put(format!("set_pending({doc})"));
        if let Some(hook) = self.on_write.as_mut() {
            hook();
        }
    }
    fn profile_codes(&self) -> Vec<Code> {
        if !self.base.has_profile() {
            return Vec::new();
        }
        self.base
            .device_inputs()
            .into_iter()
            .map(|k| key_code(k.id))
            .collect()
    }
    fn key_name(&self, code: Code) -> String {
        match self.key(code) {
            Some(k) => k["name"].as_str().unwrap().to_owned(),
            None => format!("Key {}", code.0),
        }
    }
    fn virtual_code(&self, code: Code) -> Option<i64> {
        self.key(code).and_then(|k| k["vk"].as_i64())
    }
}

impl ProfileAccess for KFake {
    forward_profile!(base);
}

impl KeyboardBackend for KFake {
    fn event(&self, event: &Event) {
        self.put(event_line(event));
    }
    fn keyboard_event(&self, event: &KeyboardEvent) {
        self.put(match event {
            KeyboardEvent::StampChanged => "stampChanged".into(),
            KeyboardEvent::FollowInput(k) => format!("followInput|{k}"),
        });
    }
    fn guid_text(&self) -> String {
        self.sc["guid"].as_str().unwrap().into()
    }
    fn item_note(&self, real: Option<&InputKey>) -> String {
        let Some(at) = real.and_then(|k| self.base.input_pos(k)) else {
            return String::new();
        };
        let mut notes: Vec<String> = Vec::new();
        for b in &self.base.inputs[at].seqs {
            if let Some(n) = b
                .get("note")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
            {
                if !notes.iter().any(|x| x == n) {
                    notes.push(n.to_owned());
                }
            }
        }
        notes.join(", ")
    }
    fn follow_state(&self) -> FollowState {
        self.follow.get()
    }
}

type Model = ControlLayout<KeyboardPage<KFake>>;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn run_op(m: &mut Model, op: &Value) -> Res<Value> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    match name {
        "set_state" => {
            if let Some(v) = op["state"].get("locked").and_then(Value::as_bool) {
                m.page.b.base.state.locked = v;
            }
            Ok(Value::Null)
        }
        "set_follow" => {
            let st = &op["state"];
            let mut f = m.page.b.follow.get();
            if let Some(v) = st.get("on").and_then(Value::as_bool) {
                f.input_highlighting = v;
            }
            if let Some(v) = st.get("suspended").and_then(Value::as_bool) {
                f.suspended = v;
            }
            if let Some(v) = st.get("runtime").and_then(Value::as_bool) {
                f.runtime_active = v;
            }
            m.page.b.follow.set(f);
            Ok(Value::Null)
        }
        "draft_append" => {
            m.page
                .b
                .base
                .draft
                .as_mut()
                .unwrap()
                .seqs
                .push(op["seq"].clone());
            Ok(Value::Null)
        }
        "draft_clear" => {
            m.page.b.base.draft.as_mut().unwrap().seqs.clear();
            Ok(Value::Null)
        }
        "store_load" => {
            m.page.load();
            m.rebuild();
            Ok(Value::Null)
        }
        "key" => {
            let e = &op["event"];
            let ident = match &e["id"] {
                Value::Array(p) => Some(key_id(p[0].as_i64().unwrap(), p[1].as_bool().unwrap())),
                Value::Number(n) => n.as_i64(),
                _ => None,
            };
            m.page.on_key(
                ident,
                e.get("pressed").and_then(Value::as_bool).unwrap_or(false),
                e.get("synthetic").and_then(Value::as_bool).unwrap_or(false),
            );
            Ok(Value::Null)
        }
        "addKey" => {
            let code: Vec<i64> = args[0]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|x| {
                            x.as_i64()
                                .unwrap_or_else(|| i64::from(x.as_bool().unwrap()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            m.add_key(&code, &a(1)).map(|s| json!(s))
        }
        "canDelete" => Ok(json!(m.can_delete(&a(0)))),
        "mode_renamed" => {
            m.on_mode_renamed(&a(0), &a(1));
            Ok(Value::Null)
        }
        "profile_changed" => {
            m.on_profile();
            Ok(Value::Null)
        }
        other => run_engine_op(m, other, &args).unwrap_or_else(|| panic!("unknown op {other}")),
    }
}

fn row_json(m: &Model, row: &Row) -> Value {
    let mut map = serde_json::Map::new();
    for name in m.role_names() {
        if let Some(v) = row.get(&name) {
            map.insert(name, v);
        }
    }
    Value::Object(map)
}

fn props(m: &Model) -> Value {
    let keys: Vec<String> = (-1..=m.row_count() as i64).map(|i| m.key_at(i)).collect();
    let live: Vec<Value> = (-1..=m.page.live_len() as i64)
        .map(|i| json!([m.page.kind_at(i), m.page.value_at(i)]))
        .collect();
    json!({
        "canUndo": m.can_undo(), "canRedo": m.can_redo(), "lastChange": m.last_change(),
        "undone": m.undone(), "undoTip": m.undo_tip(), "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(), "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(), "groups": m.groups(), "mode": m.mode(),
        "selected": m.selected(), "paneDirty": m.pane_dirty(), "keys": keys,
        "rowCount": m.row_count(), "stamp": m.page.stamp(), "live": live,
    })
}

#[test]
fn matches_the_python_keyboard_page_step_by_step() {
    let g = golden();
    let mut steps_run = 0;
    for sc in g["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(KeyboardPage::new(KFake::new(&sc["setup"], log.clone())));
        m.page.load();
        m.rebuild();
        log.borrow_mut().clear();
        let mut last = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
        for (n, step) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} {}", step["op"]);
            log.borrow_mut().clear();
            let result = run_op(&mut m, &step["op"]);
            match (&result, step.get("raised")) {
                (Ok(v), None) => assert_eq!(*v, step["ret"], "{at}: return"),
                (Err(e), Some(r)) => assert_eq!(
                    format!("{}: {}", e.kind, e.message),
                    r.as_str().unwrap(),
                    "{at}"
                ),
                (a, b) => panic!("{at}: got {a:?}, golden raised {b:?}"),
            }
            let events: Vec<String> = log.borrow().clone();
            assert_events(&at, &events, &step["events"]);
            log.borrow_mut().clear();
            assert_eq!(props(&m), step["props"], "{at}: properties");
            log.borrow_mut().clear();
            let rows = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
            let expected = if step["rows"] == "same" {
                last.clone()
            } else {
                step["rows"].clone()
            };
            assert_eq!(rows, expected, "{at}: rows");
            last = rows;
            steps_run += 1;
        }
    }
    assert!(
        steps_run > 100,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn natural_sort_and_texts() {
    assert_eq!(keys_text(0), "Empty");
    assert_eq!(keys_text(1), "1 key");
    assert_eq!(keys_text(5), "5 keys");
    assert_eq!(key_id(28, true), 65564);
    assert_eq!(key_code(65564), (28, true));
    assert_eq!(natural_cmp("F2", "F10"), Ordering::Less);
    assert_eq!(natural_cmp("f2", "F2"), Ordering::Greater);
    assert_eq!(natural_cmp("a007", "A7"), natural_cmp("a007", "A7"));
    assert_eq!(natural_cmp("x1", "x01"), Ordering::Greater);
    assert_eq!(natural_cmp("", "1"), Ordering::Less);
}
