// SPDX-License-Identifier: GPL-3.0-only

//! The engine against saved answers of the old Python `ControlLayoutModel` (golden.json, saved answers, kept by hand): every scripted step must give the same return value or raise,
//! the same signals, notifications, log lines and backend calls in the same order, and the
//! same properties and rows.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::testkit::*;
use gremlin_core::event::InputType;
use std::collections::BTreeMap;

mod walk;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn run_op(m: &mut ControlLayout<FakePage>, op: &Value) -> Result<Value, Raise> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    match name {
        "repeat" => {
            for n in 0..op["n"].as_u64().unwrap() {
                let sub_args: Vec<Value> = args
                    .iter()
                    .map(|v| match v.as_str() {
                        Some(t) => json!(t.replace("{i}", &n.to_string())),
                        None => v.clone(),
                    })
                    .collect();
                let sub = json!({"op": op["call"], "args": sub_args});
                run_op(m, &sub)?;
            }
            Ok(Value::Null)
        }
        "set_state" => {
            let st = &op["state"];
            if let Some(v) = st.get("locked").and_then(Value::as_bool) {
                m.page.state.locked = v;
            }
            if let Some(v) = st.get("waits").and_then(Value::as_bool) {
                m.page.state.waits = v;
            }
            if let Some(v) = st.get("outdated").and_then(Value::as_bool) {
                m.page.state.outdated = v;
            }
            Ok(Value::Null)
        }
        "draft_append" => {
            m.page.draft.as_mut().unwrap().seqs.push(op["seq"].clone());
            Ok(Value::Null)
        }
        "draft_clear" => {
            m.page.draft.as_mut().unwrap().seqs.clear();
            Ok(Value::Null)
        }
        "set_input" => {
            let key = InputKey {
                device: GUID.into(),
                kind: kind_of(op["kind"].as_str().unwrap()),
                id: op["id"].as_i64().unwrap(),
                mode: op["mode"].as_str().unwrap().into(),
            };
            let at = m.page.input_pos(&key).unwrap();
            m.page.inputs[at].seqs.push(op["seq"].clone());
            Ok(Value::Null)
        }
        "poke_store" => {
            m.page.items.push(op["item"].clone());
            m.on_external();
            Ok(Value::Null)
        }
        "profile_changed" => {
            m.on_profile();
            Ok(Value::Null)
        }
        "mode_renamed" => {
            m.on_mode_renamed(&a(0), &a(1));
            Ok(Value::Null)
        }
        "mode_deleted" => {
            m.on_mode_deleted(&a(0));
            Ok(Value::Null)
        }
        "cant_send" => {
            m.on_cant_send();
            Ok(Value::Null)
        }
        "external" => {
            m.on_external();
            Ok(Value::Null)
        }
        "reloaded" => {
            m.on_reloaded();
            Ok(Value::Null)
        }
        "drop_steps" => {
            m.drop_steps();
            Ok(Value::Null)
        }
        "writing_external" => {
            m.writing = true;
            m.on_external();
            m.writing = false;
            Ok(Value::Null)
        }
        other => run_engine_op(m, other, &args).unwrap_or_else(|| panic!("unknown op {other}")),
    }
}

fn props(m: &ControlLayout<FakePage>) -> Value {
    let keys: Vec<String> = (-1..=m.row_count() as i64).map(|i| m.key_at(i)).collect();
    json!({
        "canUndo": m.can_undo(),
        "canRedo": m.can_redo(),
        "lastChange": m.last_change(),
        "undone": m.undone(),
        "undoTip": m.undo_tip(),
        "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(),
        "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(),
        "groups": m.groups(),
        "mode": m.mode(),
        "selected": m.selected(),
        "paneDirty": m.pane_dirty(),
        "keys": keys,
        "rowCount": m.row_count(),
    })
}

fn row_json(m: &ControlLayout<FakePage>, row: &Row) -> Value {
    let mut map = serde_json::Map::new();
    for name in m.role_names() {
        if let Some(v) = row.get(&name) {
            map.insert(name.clone(), v);
        }
    }
    Value::Object(map)
}

#[test]
fn matches_the_python_model_step_by_step() {
    let g = golden();
    let mut steps_run = 0;
    for sc in g["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(FakePage::new(&sc["setup"], log.clone()));
        m.rebuild();
        log.borrow_mut().clear();
        let mut last = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
        for (n, step) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} {}", step["op"]);
            log.borrow_mut().clear();
            let result = run_op(&mut m, &step["op"]);
            match (&result, step.get("raised")) {
                (Ok(v), None) => assert_eq!(*v, step["ret"], "{at}: return"),
                (Err(e), Some(r)) => {
                    assert_eq!(
                        format!("{}: {}", e.kind, e.message),
                        r.as_str().unwrap(),
                        "{at}"
                    )
                }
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
        // data() for every row and role, including the ones that don't exist.
        let mut data = Vec::new();
        let names = m.role_names();
        for r in -1..=m.row_count() as i64 {
            for i in -1..=names.len() as i32 {
                data.push(m.data(r, USER_ROLE + 1 + i).unwrap_or(Value::Null));
            }
        }
        assert_eq!(Value::Array(data), sc["data"], "{name}: data()");
    }
    assert!(
        steps_run > 200,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn text_helpers() {
    assert_eq!(count_text(0, 0, 0), "Empty");
    assert_eq!(count_text(1, 2, 3), "1 button · 2 axes · 3 hats");
    assert_eq!(
        parse_parent("parent:hat:3"),
        Some((InputType::JoystickHat, 3))
    );
    assert_eq!(parse_parent("hat:3:4"), None);
    assert_eq!(py_int(" +1_0 "), Some(10));
    assert_eq!(py_int("1__0"), None);
    assert_eq!(py_int("\u{0663}"), Some(3));
    assert_eq!(py_int(""), None);
    assert_eq!(py_int("-"), None);
    let mut cant = BTreeMap::new();
    cant.insert(1, "a\nb".to_owned());
    cant.insert(0, "b\nc".to_owned());
    assert_eq!(parent_cant_text(&cant), "b\nc\na");
}

/// Tags in the Find bar (01 S141): "Button 5" is not 15; every tag must match.
#[test]
fn find_takes_tags() {
    let item = |n: i64| Item {
        kind: InputType::JoystickButton,
        id: n,
        identifier: String::new(),
        group: Some("Trigger".into()),
        system_name: format!("Button {n}"),
        second_name: String::new(),
        label: String::new(),
        row_title: String::new(),
        choice_label: String::new(),
        hide_system: None,
        code: None,
    };
    assert!(default_matches(&item(15), "utton 1", "all"));
    assert!(default_matches(&item(5), "Button 5\u{1}", "all"));
    assert!(!default_matches(&item(15), "Button 5\u{1}", "all"));
    assert!(default_matches(
        &item(5),
        "Button 5\u{1}Trigger\u{1}",
        "all"
    ));
    assert!(!default_matches(&item(5), "Button 5\u{1}Hat\u{1}", "all"));
}
