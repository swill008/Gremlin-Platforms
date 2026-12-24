// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: `testdata/golden.json` is what the old `OscFeedbackModel` said and asked of OSC's
//! file and its other owners for the same steps (saved answers, kept by hand). The backend here
//! replays the recorded answers and fails when a call comes in another order or with other
//! arguments.

use super::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};

fn golden() -> Value {
    // The saved JSON: ints past 64 bits and `Infinity` are held the way the core holds them.
    gremlin_core::pyjson::parse(include_str!("testdata/golden.json")).unwrap()
}

fn map_of(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn maps_of(v: &Value) -> Vec<Map<String, Value>> {
    v.as_array().unwrap().iter().map(map_of).collect()
}

struct Replay {
    calls: Mutex<VecDeque<Value>>,
    muted: AtomicBool,
    choices: Value,
    vjoy: Vec<i64>,
}

impl Replay {
    fn next(&self, name: &str, args: Value) -> Value {
        let call = self
            .calls
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected call {name} {args}"));
        assert_eq!(call["m"].as_str().unwrap(), name, "call order, got {args}");
        assert_eq!(call["a"], args, "arguments of {name}");
        call["r"].clone()
    }
    fn left(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
    fn set(&self, calls: &Value) {
        *self.calls.lock().unwrap() = calls.as_array().unwrap().iter().cloned().collect();
    }
}

impl FeedbackBackend for Replay {
    fn take_notices(&self) -> Vec<Notice> {
        self.next("take_notices", json!([]))
            .as_array()
            .unwrap()
            .iter()
            .map(|_| Notice::Reload)
            .collect()
    }
    fn read_server(&self) -> Map<String, Value> {
        map_of(&self.next("read_server", json!([])))
    }
    fn read_feedback(&self) -> Vec<Map<String, Value>> {
        maps_of(&self.next("read_feedback", json!([])))
    }
    fn read_targets(&self) -> Vec<Map<String, Value>> {
        maps_of(&self.next("read_targets", json!([])))
    }
    fn write_server(&self, settings: &Map<String, Value>) -> bool {
        self.next("write_server", json!([settings]))
            .as_bool()
            .unwrap()
    }
    fn write_feedback(&self, rows: &[Map<String, Value>]) -> bool {
        self.next("write_feedback", json!([rows]))
            .as_bool()
            .unwrap()
    }
    fn new_row(&self) -> Map<String, Value> {
        map_of(&self.next("new_row", json!([])))
    }
    fn check_pattern(&self, address: &str) -> String {
        self.next("check_pattern", json!([address]))
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn vjoy_ids(&self) -> Vec<i64> {
        if self.muted.load(Ordering::SeqCst) {
            return self.vjoy.clone();
        }
        self.next("vjoy_ids", json!([]))
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect()
    }
    fn companion_target(&self, targets: &[Map<String, Value>]) -> Option<String> {
        self.next("companion_target", json!([targets]))
            .as_str()
            .map(str::to_owned)
    }
    fn logical_choices(&self) -> Vec<Value> {
        self.choices["logical"].as_array().unwrap().clone()
    }
    fn osc_choices(&self) -> Vec<Value> {
        self.choices["osc"].as_array().unwrap().clone()
    }
    fn action_choices(&self) -> Vec<Value> {
        self.choices["action"].as_array().unwrap().clone()
    }
}

#[test]
fn numbers_are_read_like_python() {
    let g = golden();
    for case in g["numbers"].as_array().unwrap() {
        let text = case["in"].as_str().unwrap();
        let n = number(text);
        let want = &case["number"];
        match (n, want) {
            (None, Value::Null) => {}
            (Some(n), Value::String(s)) => {
                let shown = if n.is_nan() {
                    "nan".to_owned()
                } else {
                    float_repr(n)
                };
                assert_eq!(&shown, s, "number {text:?}");
            }
            other => panic!("number {text:?}: {other:?}"),
        }
        let got = match whole(text) {
            Ok(Some(n)) => n.value(),
            Ok(None) => Value::Null,
            Err(r) => json!({"raises": r.to_string()}),
        };
        assert_eq!(got, case["whole"], "whole {text:?}");
        if let (Some(n), Value::String(s)) = (n, &case["show"]) {
            assert_eq!(&show(n), s, "show {text:?}");
        }
        let got = off_on(text).unwrap_or(Value::Null);
        assert!(
            py_eq(&got, &case["off_on"]),
            "off_on {text:?}: {got} vs {}",
            case["off_on"]
        );
    }
}

fn arg_of(v: &Value) -> Arg {
    match v {
        Value::Bool(b) => Arg::flag(*b),
        Value::String(s) => Arg::text(s),
        Value::Number(n) => Arg {
            text: n
                .as_i64()
                .map_or_else(|| float_repr(n.as_f64().unwrap()), |i| i.to_string()),
            truthy: n.as_f64() != Some(0.0),
        },
        _ => Arg {
            text: String::new(),
            truthy: false,
        },
    }
}

fn names(events: &[Event]) -> Vec<&'static str> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Changed => Some("Changed"),
            Event::Message => Some("Message"),
            // Not signals.
            Event::NoticeStart | Event::NoticeDone => None,
        })
        .collect()
}

fn state(f: &Feedback, be: &Replay) -> Value {
    be.muted.store(true, Ordering::SeqCst);
    let pairs = |p: &[(&str, &str)]| -> Vec<Value> {
        p.iter()
            .map(|(v, t)| json!({"value": v, "text": t}))
            .collect()
    };
    let out = json!({
        "feedbackEnabled": f.flag("feedback_enabled"),
        "resendRun": f.flag("resend_run"),
        "resendMode": f.flag("resend_mode"),
        "resendProfile": f.flag("resend_profile"),
        "syncEnabled": f.flag("sync_enabled"),
        "syncAddress": f.text("sync_address"),
        "feedbackRate": f.text("feedback_rate"),
        "message": f.message(),
        "kindChoices": pairs(&KIND_LABELS),
        "typeChoices": pairs(&TYPE_LABELS),
        "targetChoices": f.target_choices(),
        "rows": f.rows(),
        "vjoyChoices": be.vjoy_ids().iter().map(|i| json!({"value": i, "text": format!("vJoy {i}")})).collect::<Vec<_>>(),
        "logicalChoices": be.logical_choices(),
        "oscChoices": be.osc_choices(),
        "actionChoices": be.action_choices(),
    });
    be.muted.store(false, Ordering::SeqCst);
    out
}

#[test]
fn the_model_follows_the_python_model_step_by_step() {
    let g = golden();
    for scenario in g["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let be = Replay {
            calls: Mutex::new(VecDeque::new()),
            muted: AtomicBool::new(false),
            choices: scenario["choices"].clone(),
            vjoy: scenario["vjoy"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect(),
        };
        be.set(&scenario["init_calls"]);
        let mut f = Feedback::new(&be);
        assert_eq!(be.left(), 0, "{name}: constructor calls");
        for (i, (op, want)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["results"].as_array().unwrap())
            .enumerate()
        {
            let at = format!("{name} step {i}: {op}");
            be.set(&want["calls"]);
            let done: Result<(Value, Vec<Event>), NumberError> = match op["op"].as_str().unwrap() {
                "setting" => f
                    .set_setting(&be, op["key"].as_str().unwrap(), &arg_of(&op["value"]))
                    .map(|(ok, ev)| (json!(ok), ev)),
                "add_row" => {
                    let (ok, ev) = f.add_row(&be);
                    Ok((json!(ok), ev))
                }
                "remove_row" => {
                    let (ok, ev) = f.remove_row(&be, op["index"].as_i64().unwrap());
                    Ok((json!(ok), ev))
                }
                "row" => f
                    .set_row_value(
                        &be,
                        op["index"].as_i64().unwrap(),
                        op["key"].as_str().unwrap(),
                        &arg_of(&op["value"]),
                    )
                    .map(|(ok, ev)| (json!(ok), ev)),
                "template" => f
                    .add_template_row(&be, op["kind"].as_str().unwrap(), &map_of(&op["params"]))
                    .map(|(text, ev)| (json!(text), ev)),
                // The test's own setup: the file got rows and the model reads them.
                "set_rows" => Ok((Value::Null, f.reload(&be))),
                _ => Ok((Value::Null, Vec::new())),
            };
            let (ret, events, raised) = match done {
                Ok((ret, events)) => (ret, events, Value::Null),
                Err(r) => (Value::Null, Vec::new(), json!(r.to_string())),
            };
            assert_eq!(raised, want["raises"], "what Python raised, {at}");
            assert_eq!(json!(names(&events)), want["events"], "events, {at}");
            assert_eq!(ret, want["ret"], "return, {at}");
            assert_eq!(be.left(), 0, "calls not made, {at}");
            assert_eq!(state(&f, &be), want["state"], "state, {at}");
        }
    }
}

#[test]
fn flattening_a_row_matches_python() {
    let row = json!({
        "id": "r", "enabled": true,
        "source": {"kind": "vjoy_button", "device": 2, "input": 5},
        "target": "reply", "address": "/a", "min": 0.0, "max": 1.5, "type": "auto",
        "off_value": "#333333", "on_value": 1
    });
    let e = entry(row.as_object().unwrap());
    assert_eq!(e["min"], "0");
    assert_eq!(e["max"], "1.5");
    assert_eq!(e["offValue"], "#333333");
    assert_eq!(e["onValue"], "1");
    assert_eq!(e["device"], 2);
    assert_eq!(e["showUnder"], "");
}

/// G-OSC25 (user 2026-12-21, question 33c): turning a mode-name row numeric, or a numeric
/// row's source to the mode name, is refused with a message and writes nothing. Fails on the
/// old code: the edit was written and the row sent the name as text.
#[test]
fn a_numeric_type_on_the_mode_name_is_refused_with_a_message() {
    let be = Replay {
        calls: Mutex::new(VecDeque::new()),
        muted: AtomicBool::new(false),
        choices: json!({"logical": [], "osc": [], "action": []}),
        vjoy: vec![1],
    };
    let row = json!({"id": "m", "source": {"kind": "mode"}, "address": "/mode", "type": "auto"});
    be.set(&json!([
        {"m": "read_server", "a": [], "r": {}},
        {"m": "read_feedback", "a": [], "r": [row]},
        {"m": "read_targets", "a": [], "r": []}
    ]));
    let mut f = Feedback::new(&be);
    let (ok, events) = f
        .set_row_value(&be, 0, "type", &arg_of(&json!("int")))
        .unwrap();
    assert!(!ok);
    assert_eq!(events, vec![Event::Message]);
    assert_eq!(
        f.message(),
        "A mode name is text. Set Type to Auto or Text, or pick a different source."
    );
    assert_eq!(be.left(), 0, "nothing was written");
}

// ---- Rows that name several boxes (16 S311) ----

fn list_row() -> Value {
    json!({"id": "c", "enabled": true,
           "source": {"kind": "action_state", "actions": ["a", "b", "c"]},
           "target": "reply", "address": "/c", "min": 0.0, "max": 1.0, "type": "auto"})
}

/// Sets the row's Action as the editor does and returns the row the model must write; the
/// replay fails when the write differs.
fn choose_action(row: Value, text: &str) -> Value {
    let be = Replay {
        calls: Mutex::new(VecDeque::new()),
        muted: AtomicBool::new(false),
        choices: json!({"logical": [], "osc": [], "action": []}),
        vjoy: vec![1],
    };
    let reads = |rows: &Value| {
        vec![
            json!({"m": "read_server", "a": [], "r": {}}),
            json!({"m": "read_feedback", "a": [], "r": rows}),
            json!({"m": "read_targets", "a": [], "r": []}),
        ]
    };
    be.set(&Value::Array(reads(&json!([row]))));
    let mut f = Feedback::new(&be);
    // The model's write, which the replay hands back verbatim in the next step.
    let mut calls = vec![json!({"m": "write_feedback", "a": null, "r": true})];
    calls.push(json!({"m": "take_notices", "a": [], "r": []}));
    calls.extend(reads(&json!([row])));
    // The write's argument is checked below by a second, exact replay.
    let mut want = row.clone();
    let source = want["source"].as_object_mut().unwrap();
    source.shift_remove("actions");
    source.shift_remove("action");
    if !text.is_empty() {
        source.insert("action".into(), json!(text));
    }
    calls[0]["a"] = json!([[want.clone()]]);
    be.set(&Value::Array(calls));
    let (ok, _) = f
        .set_row_value(&be, 0, "action", &arg_of(&json!(text)))
        .unwrap();
    assert!(ok);
    assert_eq!(be.left(), 0, "the row was written");
    want
}

/// Fails on today's code: `entry` reads only `action`, so a list row shows no box.
#[test]
fn a_row_with_copies_shows_the_first_boxes_id() {
    let e = entry(list_row().as_object().unwrap());
    assert_eq!(e["action"], "a");
    let plain = json!({"id": "p", "source": {"kind": "action_state", "action": "z"}});
    assert_eq!(entry(plain.as_object().unwrap())["action"], "z");
    let none = json!({"id": "n", "source": {"kind": "mode"}});
    assert_eq!(entry(none.as_object().unwrap())["action"], "");
}

/// Fails on today's code: the old arm kept `actions` next to the new `action`, so the row held
/// both forms and the write argument does not match.
#[test]
fn choosing_another_action_replaces_the_list_with_one_id() {
    let wrote = choose_action(list_row(), "x");
    let source = wrote["source"].as_object().unwrap();
    assert_eq!(source.get("action"), Some(&json!("x")));
    assert!(!source.contains_key("actions"));
}

/// Fails on today's code: `actions` stayed in the row.
#[test]
fn clearing_the_action_removes_both_keys() {
    let wrote = choose_action(list_row(), "");
    let source = wrote["source"].as_object().unwrap();
    assert!(!source.contains_key("action") && !source.contains_key("actions"));
}

/// Fails on today's code: the editor has no copies label.
#[test]
fn the_copies_label_is_in_the_editor_qml() {
    let qml = include_str!("../../../../../qml/OscFeedbackEditor.qml");
    assert!(qml.contains("objectName: \"oscFeedbackCopies\""));
    assert!(qml.contains("_root.draft.copies"));
    assert!(qml.contains("\"(+1 copy)\""));
    assert!(qml.contains("\" copies)\""));
    // The picker still holds the first id.
    assert!(qml.contains("saved: _root.draft.action"));
}
