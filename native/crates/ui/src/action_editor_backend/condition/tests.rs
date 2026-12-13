// SPDX-License-Identifier: GPL-3.0-only

//! Golden test of the Condition editor's calls (`testdata/condition.json`, written by
//! `test/golden_files/make_editor_backend_condition_expected.py` from today's Python over
//! the Condition action of `actions_all.xml`), replayed over the Rust backend, and the
//! parts the golden cannot reach (the editors' watchers, the Qt objects, a condition with
//! no list).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_core::profile_xml::Element;

use super::*;
use crate::action_editor_backend::tests::{replay, FakeWorld};
use crate::action_editor_host::EditorBackend;
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::fake::{self, FakePort};
use crate::profile_qml::with_open;

/// The program around the editor, as the generator's Python saw it: every answer the
/// golden recorded for a `cond_env` call, by the call's name and arguments.
struct FakeEnv {
    answers: HashMap<String, Result<Value, PyError>>,
    seen: Mutex<Vec<String>>,
}

impl FakeEnv {
    fn from_golden(golden: &Value) -> Self {
        let mut answers = HashMap::new();
        for binding in golden["bindings"].as_array().unwrap() {
            for step in binding["steps"].as_array().unwrap() {
                if step["name"] != "cond_env" {
                    continue;
                }
                let answer = match step.get("error") {
                    Some(e) => {
                        let text = e.as_str().unwrap();
                        let (class, text) = text.split_once(": ").unwrap();
                        Err(py_error(class, text))
                    }
                    None => Ok(step["answer"].clone()),
                };
                answers.insert(step["args"].to_string(), answer);
            }
        }
        Self {
            answers,
            seen: Mutex::new(Vec::new()),
        }
    }

    fn quiet() -> Self {
        Self {
            answers: HashMap::new(),
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl ConditionEnv for FakeEnv {
    fn ask(&self, name: &str, args: &[Value]) -> Result<Value, PyError> {
        let mut all = vec![json!(name)];
        all.extend(args.iter().cloned());
        let key = Value::Array(all).to_string();
        self.answers
            .get(&key)
            .cloned()
            .unwrap_or_else(|| panic!("the golden has no answer for {key}"))
    }

    fn identifier_made(&self, parent: u64, kind: &str, number: i64) -> u64 {
        lock(&self.seen).push(format!("identifier_made:{parent}:{kind}:{number}"));
        9000 + parent
    }

    fn identifier_read(&self, address: u64) -> (String, i64) {
        lock(&self.seen).push(format!("identifier_read:{address}"));
        ("button".to_owned(), 7)
    }

    fn condition_changed(&self, address: u64, what: &str) {
        lock(&self.seen).push(format!("changed:{address}:{what}"));
    }

    fn follow_names(&self, address: u64) {
        lock(&self.seen).push(format!("follow:{address}"));
    }
}

/// An XML element as the generator dumps it (empty parts left out).
fn dump(e: &Element) -> Value {
    let mut out = Map::new();
    out.insert("t".into(), json!(e.tag));
    if !e.attributes.is_empty() {
        let a: Map<String, Value> = e
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        out.insert("a".into(), Value::Object(a));
    }
    if let Some(text) = e.text() {
        if !text.trim().is_empty() {
            out.insert("x".into(), json!(text.trim()));
        }
    }
    let kids: Vec<Value> = e.elements().map(dump).collect();
    if !kids.is_empty() {
        out.insert("c".into(), Value::Array(kids));
    }
    Value::Object(out)
}

/// Each condition as `to_xml` writes it; "invalid" when Python's `to_xml` raises.
fn xml_of(action: &Element) -> Value {
    let found: Vec<Value> = action
        .elements()
        .filter(|e| e.tag == "condition")
        .map(|c| {
            let kind = gremlin_core::action_write::read_string(c, "condition-type");
            let lacks_state = matches!(kind.as_deref(), Some("vjoy" | "logical_device"))
                && gremlin_core::action_write::first_property(c, "input-id").is_none();
            if c.child("comparator").is_none() || lacks_state {
                json!("invalid")
            } else {
                dump(c)
            }
        })
        .collect();
    Value::Array(found)
}

/// Notes, for each call, how far the edit count moved and the XML afterwards.
struct Recording {
    inner: Arc<ConditionCalls>,
    seen: Mutex<Vec<(u64, Value)>>,
}

impl TagCalls for Recording {
    fn call(&self, cx: &CallCx<'_>, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        // The backend's own questions (`behavior`, `detached`) are not golden steps.
        if matches!(name, "behavior" | "detached") {
            return self.inner.call(cx, name, args);
        }
        let count = || with_open(cx.port(), |m| m.own_edit_count()).unwrap();
        let before = count();
        let out = self.inner.call(cx, name, args);
        let moved = count() - before;
        let action = cx
            .with_action(|m, id| Ok(m.action(id).cloned().unwrap()))
            .unwrap();
        lock(&self.seen).push((moved, xml_of(&action)));
        out
    }

    fn closed(&self, record: &Record) -> bool {
        self.inner.closed(record)
    }
}

#[test]
fn the_condition_calls_answer_and_write_as_python() {
    let golden = include_str!("../testdata/condition.json");
    let parsed: Value = serde_json::from_str(golden).unwrap();
    let calls = Arc::new(ConditionCalls::new(Arc::new(FakeEnv::from_golden(&parsed))));
    let recording = Arc::new(Recording {
        inner: calls,
        seen: Mutex::new(Vec::new()),
    });
    let n = replay(golden, |backend| {
        backend.register_tag("condition", recording.clone());
    });
    assert!(n > 150, "only {n} calls compared");
    let seen = lock(&recording.seen);
    let steps: Vec<&Value> = parsed["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|b| b["steps"].as_array().unwrap())
        .collect();
    assert_eq!(seen.len(), steps.len());
    for (i, ((moved, xml), step)) in seen.iter().zip(&steps).enumerate() {
        let what = format!("step {i} {} {}", step["name"], step["args"]);
        assert_eq!(json!(moved), step["edits"], "{what}: edits");
        assert_eq!(xml, &step["xml"], "{what}: xml");
    }
}

/// A backend with the Condition action's editor open and the program's answers faked.
struct Rig {
    backend: RustEditorBackend,
    calls: Arc<ConditionCalls>,
    env: Arc<FakeEnv>,
    port: Arc<FakePort>,
    handle: Handle,
}

fn rig() -> Rig {
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    let env = Arc::new(FakeEnv::quiet());
    let calls = Arc::new(ConditionCalls::new(env.clone()));
    backend.register_tag("condition", calls.clone());
    let golden: Value = serde_json::from_str(include_str!("../testdata/condition.json")).unwrap();
    let root = golden["bindings"][0]["root"].as_str().unwrap().to_owned();
    let at = with_open(&*port, |m: &mut ProfileModel| {
        let input = m
            .inputs()
            .find(|i| i.bindings.iter().any(|b| b.root_action == root))
            .expect("the binding");
        BindingAt {
            item: ItemRef::Input(InputKey::of(input)),
            root: root.clone(),
        }
    })
    .unwrap();
    let mut handle = None;
    for node in 0..20 {
        let Some(h) = backend.open_editor(&at, node, 5) else {
            break;
        };
        if backend.record(h).unwrap().tag == "condition" {
            handle = Some(h);
            break;
        }
    }
    Rig {
        backend,
        calls,
        env,
        port,
        handle: handle.expect("the Condition editor"),
    }
}

#[test]
fn a_range_limit_that_is_not_finite_travels_as_text() {
    assert_eq!(num(f64::INFINITY), json!("inf"));
    assert_eq!(num(f64::NEG_INFINITY), json!("-inf"));
    assert_eq!(num(f64::NAN), json!("nan"));
    assert_eq!(num(0.5), json!(0.5));
    assert_eq!(as_num(&json!("-inf")), Some(f64::NEG_INFINITY));
    assert_eq!(as_num(&json!(2)), Some(2.0));
    assert_eq!(as_num(&json!("x")), None);
}

#[test]
fn the_qt_objects_and_the_notices_go_to_the_program() {
    let r = rig();
    let at = |name: &str, args: Vec<Value>| r.backend.call(r.handle, name, args);
    assert_eq!(
        at("cond_identifier", vec![json!(5), json!("button"), json!(3)]),
        Ok(json!(9005))
    );
    assert_eq!(
        at("cond_identifier_read", vec![json!(9005)]),
        Ok(json!(["button", 7]))
    );
    assert_eq!(
        *r.env.seen.lock().unwrap(),
        vec!["identifier_made:5:button:3", "identifier_read:9005"]
    );
    r.port.take();
    assert_eq!(
        at("program", vec![json!("showNotification:Title:Text: more")]),
        Ok(Value::Null)
    );
    assert_eq!(
        r.port.take(),
        vec![r#"notice:showNotification["Title","Text: more"]"#]
    );
}

#[test]
fn a_condition_with_no_list_is_known_by_its_key() {
    let r = rig();
    let state = json!({"kind": "keyboard", "comparator": null, "states": []});
    let key = r
        .backend
        .call(r.handle, "cond_register", vec![state])
        .unwrap();
    let key = key.as_i64().unwrap();
    assert_eq!(
        r.backend.call(r.handle, "cond_kind", vec![json!(key)]),
        Ok(json!("keyboard"))
    );
    assert_eq!(
        r.backend.call(r.handle, "cond_kind", vec![json!(key + 50)]),
        Err(py_error("KeyError", (key + 50).to_string()))
    );
}

#[test]
fn the_watchers_follow_a_condition_while_its_editor_is_open() {
    let r = rig();
    // A removed condition keeps no editor: the key must be known first.
    assert_eq!(
        r.backend.call(
            r.handle,
            "cond_created",
            vec![json!(1), json!(70), json!(true)]
        ),
        Err(py_error("KeyError", "1"))
    );
    r.calls.st(r.handle, |st| {
        let k = st.alloc();
        st.order.push(k);
    });
    r.backend
        .call(
            r.handle,
            "cond_created",
            vec![json!(1), json!(70), json!(true)],
        )
        .unwrap();
    r.backend
        .call(
            r.handle,
            "cond_created",
            vec![json!(2), json!(71), json!(false)],
        )
        .unwrap_err();
    r.calls.condition_changed(&r.backend, r.handle, 1, "states");
    r.calls.device_names_changed(&r.backend);
    assert_eq!(
        *r.env.seen.lock().unwrap(),
        vec!["changed:70:states", "follow:70"]
    );
    // After `cond_dispose` it no longer follows; a closed editor is not told.
    r.backend
        .call(r.handle, "cond_dispose", vec![json!(1)])
        .unwrap();
    r.env.seen.lock().unwrap().clear();
    r.calls.device_names_changed(&r.backend);
    assert!(r.env.seen.lock().unwrap().is_empty());
    r.backend.close_editor(r.handle);
    r.calls.condition_changed(&r.backend, r.handle, 1, "states");
    assert!(r.env.seen.lock().unwrap().is_empty());
    assert!(lock(&r.calls.state).get(&r.handle).is_none());
}
