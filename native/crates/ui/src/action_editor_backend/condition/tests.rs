// SPDX-License-Identifier: GPL-3.0-only

//! Golden test of the Condition editor's calls (`testdata/condition.json`: saved answers over
//! the Condition action of `actions_all.xml`), replayed over the backend's typed calls,
//! and the parts the golden cannot reach (the editors' watchers, the Qt objects).
//!
//! The golden recorded the old program's string-named calls; [`golden`] gives each recorded name to
//! the typed call that does its job now and turns the answer back into the recorded JSON.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use gremlin_core::profile_model::{DraftId, ProfileModel};
use gremlin_core::profile_xml::Element;

use super::*;
use crate::action_editor_backend::tests::{golden_call, FakeWorld};
use crate::profile_qml::fake::{self, FakePort};
use crate::profile_qml::with_open;

/// The saved answers of the old program's Condition editor over `actions_all.xml`.
pub(crate) const GOLDEN: &str = include_str!("../testdata/condition.json");

// ---- the recorded JSON and the typed answers ----------------------------------------

fn pair_of(v: &Value) -> Option<(It, i64)> {
    Some((it_named(v.get(0)?), v.get(1)?.as_i64()?))
}

fn pair_json(pair: Option<(It, i64)>) -> Value {
    pair.map_or(Value::Null, |(it, n)| json!([it.name(), n]))
}

fn resolved_of(v: &Value) -> Resolved {
    (
        v.get(0).and_then(pair_of),
        v.get(1).and_then(Value::as_str).map(str::to_owned),
    )
}

fn resolved_json(r: Resolved) -> Value {
    json!([pair_json(r.0), r.1])
}

fn output_of(v: &Value) -> Option<(i64, It, i64)> {
    Some((
        v.get(0)?.as_i64()?,
        it_named(v.get(1)?),
        v.get(2)?.as_i64()?,
    ))
}

fn text_of(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn view_json(v: &CondView) -> Value {
    json!({
        "key": v.key,
        "kind": v.cond.kind.name(),
        "comparator": v.cond.comparator.as_ref().map(cmp_json),
        "comparator_key": v.comparator_key,
        "states": v.cond.states.iter().map(state_json).collect::<Vec<_>>(),
    })
}

/// The program around the editor, as the generator's the old program saw it: every answer the
/// golden recorded for a `cond_env` call, by the call's name and arguments.
pub(crate) struct FakeEnv {
    answers: HashMap<String, Result<Value, EditorError>>,
    seen: Mutex<Vec<String>>,
}

impl FakeEnv {
    pub(crate) fn from_golden(golden: &Value) -> Self {
        let mut answers = HashMap::new();
        for binding in golden["bindings"].as_array().unwrap() {
            for step in binding["steps"].as_array().unwrap() {
                if step["name"] != "cond_env" {
                    continue;
                }
                let answer = match step.get("error") {
                    Some(e) => Err(EditorError::from_text(e.as_str().unwrap())),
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

    /// The recorded answer to the question `[name, args...]`.
    fn answer(&self, question: Value) -> Result<Value, EditorError> {
        let key = question.to_string();
        self.answers
            .get(&key)
            .cloned()
            .unwrap_or_else(|| panic!("the golden has no answer for {key}"))
    }
}

impl ConditionEnv for FakeEnv {
    fn logical_controls(&self) -> Result<Vec<(It, i64)>, EditorError> {
        let v = self.answer(json!(["logical_controls"]))?;
        Ok(v.as_array()
            .map(|l| l.iter().filter_map(pair_of).collect())
            .unwrap_or_default())
    }
    fn logical_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, EditorError> {
        let v = self.answer(json!(["logical_resolve", uid, it.name(), id]))?;
        Ok(resolved_of(&v))
    }
    fn logical_label(&self, it: It, id: i64) -> Result<Option<String>, EditorError> {
        let v = self.answer(json!(["logical_label", it.name(), id]))?;
        Ok(text_of(&v))
    }
    fn logical_guid(&self) -> Result<String, EditorError> {
        let v = self.answer(json!(["logical_guid"]))?;
        Ok(text_of(&v).unwrap_or_default())
    }
    fn first_claimed_output(&self) -> Result<Option<(i64, It, i64)>, EditorError> {
        let v = self.answer(json!(["first_claimed_output"]))?;
        Ok(output_of(&v))
    }
    fn vjoy_module_name(&self, id: i64) -> Result<Option<String>, EditorError> {
        let v = self.answer(json!(["vjoy_module_name", id]))?;
        Ok(text_of(&v))
    }
    fn key_name(&self, scan: i64, ext: bool) -> Result<String, EditorError> {
        let v = self.answer(json!(["key_name", scan, ext]))?;
        Ok(text_of(&v).unwrap_or_default())
    }
    fn joystick_present(&self, guid: &str) -> Result<bool, EditorError> {
        let v = self.answer(json!(["joystick_present", guid]))?;
        Ok(v.as_bool().unwrap_or(false))
    }
    fn has_mapping(&self, guid: &str) -> Result<bool, EditorError> {
        let v = self.answer(json!(["has_mapping", guid]))?;
        Ok(v.as_bool().unwrap_or(false))
    }
    fn input_name(&self, guid: &str, it: It, id: i64) -> Result<Option<String>, EditorError> {
        let v = self.answer(json!(["input_name", guid, it.name(), id]))?;
        Ok(text_of(&v))
    }
    fn ui_string(&self, it: It, id: i64) -> Result<Option<String>, EditorError> {
        let v = self.answer(json!(["ui_string", it.name(), id]))?;
        Ok(text_of(&v))
    }
    fn shown_name(&self, guid: &str) -> Result<String, EditorError> {
        let v = self.answer(json!(["shown_name", guid]))?;
        Ok(text_of(&v).unwrap_or_default())
    }
    fn osc_resolve(&self, uid: Option<&str>, it: It, id: i64) -> Result<Resolved, EditorError> {
        let v = self.answer(json!(["osc_resolve", uid, it.name(), id]))?;
        Ok(resolved_of(&v))
    }
    fn osc_identifier(&self, uid: &str) -> Result<Option<(It, i64)>, EditorError> {
        let v = self.answer(json!(["osc_identifier", uid]))?;
        Ok(pair_of(&v))
    }
    fn osc_label(&self, uid: &str) -> Result<Option<String>, EditorError> {
        let v = self.answer(json!(["osc_label", uid]))?;
        Ok(text_of(&v))
    }
    fn osc_rows(&self) -> Result<Vec<OscRow>, EditorError> {
        let v = self.answer(json!(["osc_rows"]))?;
        Ok(v.as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        Some(OscRow {
                            uid: r.get(0)?.as_str()?.to_owned(),
                            label: r.get(1)?.as_str()?.to_owned(),
                            it: it_named(r.get(2)?),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn identifier_made(&self, parent: u64, it: It, number: i64) -> u64 {
        lock(&self.seen).push(format!("identifier_made:{parent}:{}:{number}", it.name()));
        9000 + parent
    }

    fn identifier_read(&self, address: u64) -> (It, i64) {
        lock(&self.seen).push(format!("identifier_read:{address}"));
        (It::Button, 7)
    }

    fn follow_names(&self, address: u64) {
        lock(&self.seen).push(format!("follow:{address}"));
    }
}

/// A recorded `cond_env` question asked of the typed world, its answer as recorded; None
/// for a question no typed call can ask (an unknown name).
fn env_question(env: &dyn ConditionEnv, args: &[Value]) -> Option<Result<Value, EditorError>> {
    let name = args.first()?.as_str()?;
    let text = |i: usize| args.get(i).and_then(Value::as_str).unwrap_or_default();
    let int = |i: usize| args.get(i).and_then(Value::as_i64).unwrap_or(0);
    let it = |i: usize| args.get(i).map_or(It::Invalid, it_named);
    let uid = args.get(1).and_then(Value::as_str);
    Some(match name {
        "logical_controls" => env
            .logical_controls()
            .map(|l| Value::Array(l.into_iter().map(|p| pair_json(Some(p))).collect())),
        "logical_resolve" => env.logical_resolve(uid, it(2), int(3)).map(resolved_json),
        "logical_label" => env.logical_label(it(1), int(2)).map(|t| json!(t)),
        "logical_guid" => env.logical_guid().map(|t| json!(t)),
        "first_claimed_output" => env
            .first_claimed_output()
            .map(|o| o.map_or(Value::Null, |(v, it, n)| json!([v, it.name(), n]))),
        "vjoy_module_name" => env.vjoy_module_name(int(1)).map(|t| json!(t)),
        "key_name" => {
            let ext = args.get(2).and_then(Value::as_bool).unwrap_or(false);
            env.key_name(int(1), ext).map(|t| json!(t))
        }
        "joystick_present" => env.joystick_present(text(1)).map(|b| json!(b)),
        "has_mapping" => env.has_mapping(text(1)).map(|b| json!(b)),
        "input_name" => env.input_name(text(1), it(2), int(3)).map(|t| json!(t)),
        "ui_string" => env.ui_string(it(1), int(2)).map(|t| json!(t)),
        "shown_name" => env.shown_name(text(1)).map(|t| json!(t)),
        "osc_resolve" => env.osc_resolve(uid, it(2), int(3)).map(resolved_json),
        "osc_identifier" => env.osc_identifier(text(1)).map(pair_json),
        "osc_label" => env.osc_label(text(1)).map(|t| json!(t)),
        "osc_rows" => env.osc_rows().map(|rows| {
            Value::Array(
                rows.into_iter()
                    .map(|r| json!([r.uid, r.label, r.it.name()]))
                    .collect(),
            )
        }),
        _ => return None,
    })
}

/// A typed call of the editor `handle` as a golden step: an editor whose binding is gone
/// answers null, as the string-named call did.
fn on(
    backend: &RustEditorBackend,
    handle: Handle,
    f: impl FnOnce(&CallCx<'_>, &ConditionCalls) -> Result<Value, EditorError>,
) -> Result<Value, EditorError> {
    backend
        .on_editor(handle, |cx| f(cx, &*cx.backend.condition()?))
        .map(|answer| answer.unwrap_or(Value::Null))
}

/// One recorded call over the typed backend; None for one whose arguments no typed call
/// can be given (a kind or a question that doesn't exist: the old program raised for them).
fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: Vec<Value>,
) -> Option<Result<Value, EditorError>> {
    let int = |i: usize| args.get(i).and_then(Value::as_i64).unwrap_or(0);
    let states = |v: &Value| -> Vec<State> {
        v["states"]
            .as_array()
            .map(|l| l.iter().filter_map(state_of).collect())
            .unwrap_or_default()
    };
    Some(match name {
        "cond_env" => match backend.on_editor(handle, |cx| {
            let calls = cx.backend.condition()?;
            Ok(env_question(calls.env(), &args))
        }) {
            Ok(Some(None)) => return None,
            Ok(Some(Some(answer))) => answer,
            Ok(None) => Ok(Value::Null),
            Err(e) => Err(e),
        },
        "cond_list" => on(backend, handle, |cx, c| {
            let list = c.list(cx)?;
            Ok(json!({
                "op": list.op,
                "behavior": list.behavior.name(),
                "conds": list.conds.iter().map(view_json).collect::<Vec<_>>(),
            }))
        }),
        "cond_one" => on(backend, handle, |cx, c| {
            Ok(c.one(cx, int(0))?.map_or(
                Value::Null,
                |(it, view)| json!({"op": 2, "behavior": it.name(), "cond": view_json(&view)}),
            ))
        }),
        "cond_cmp" => on(backend, handle, |cx, c| {
            Ok(c.comparator(cx, int(0))?
                .map_or(Value::Null, |cmp| json!({ "cmp": cmp_json(&cmp) })))
        }),
        "cond_apply" => {
            let cj = args.get(1).cloned().unwrap_or(Value::Null);
            let comparator = cj.get("comparator").and_then(cmp_of);
            on(backend, handle, |cx, c| {
                c.apply(cx, int(0), comparator.as_ref(), &states(&cj))
                    .map(|()| Value::Null)
            })
        }
        "cond_apply_cmp" => {
            let comparator = cmp_of(args.get(1)?)?;
            on(backend, handle, |cx, c| {
                c.apply_comparator(cx, int(0), &comparator)
                    .map(|()| Value::Null)
            })
        }
        "cond_set_operator" => on(backend, handle, |cx, c| {
            c.set_operator(cx, int(0)).map(|()| Value::Null)
        }),
        "cond_append" => {
            let kind = Kind::from_name(args.first()?.as_str()?)?;
            let cj = args.get(1).cloned().unwrap_or(Value::Null);
            let cond = Cond {
                kind,
                comparator: cj.get("comparator").and_then(cmp_of),
                states: states(&cj),
                modes: Vec::new(),
            };
            on(backend, handle, |cx, c| {
                c.append(cx, &cond).map(|key| json!(key))
            })
        }
        // A draft counts no edits (05 S21): the recorded counted-edit notes do nothing.
        "cond_note" => Ok(Value::Null),
        "cond_remove" => on(backend, handle, |cx, c| {
            c.remove(cx, int(0)).map(|key| json!(key))
        }),
        "cond_created" => {
            let address = u64::try_from(int(1)).unwrap_or(0);
            let joystick = args.get(2).and_then(Value::as_bool).unwrap_or(false);
            on(backend, handle, |cx, c| {
                c.created(cx, int(0), address, joystick)
                    .map(|()| Value::Null)
            })
        }
        "cond_dispose" => on(backend, handle, |cx, c| {
            c.dispose(cx, int(0));
            Ok(Value::Null)
        }),
        "program" => {
            let signal = args.first().and_then(Value::as_str).unwrap_or_default();
            on(backend, handle, |cx, c| {
                c.program(cx, signal).map(|()| Value::Null)
            })
        }
        // The editor's QML file is the shared `qmlPath` now.
        "qml_path" => golden_call(backend, handle, "base_get", vec![json!("qmlPath")]),
        _ => golden_call(backend, handle, name, args),
    })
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

/// Each condition as `to_xml` writes it; "invalid" when the old program's `to_xml` raises.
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

/// Opens the settings draft of the file's one Condition box (the old binding's `condition`
/// node) and the editor of that draft (05 S21): the draft's number and the editor's handle.
pub(crate) fn open_the_condition(
    backend: &RustEditorBackend,
    port: &FakePort,
) -> (DraftId, Handle) {
    let draft = with_open(port, |m: &mut ProfileModel| {
        let id = m
            .library()
            .iter()
            .find(|a| a.attribute("type") == Some("condition"))
            .and_then(|a| a.attribute("id"))
            .expect("the file's Condition box")
            .to_owned();
        m.open_box_draft(&id).expect("the draft opens")
    })
    .expect("the open profile");
    let handle = backend.open_box_editor(draft).expect("the draft's editor");
    (draft, handle)
}

/// Every recorded call answers as the old program's did (or raises the same), notes the same
/// edits, tells the program the same and leaves the conditions' XML as the old program's `to_xml`
/// wrote them.
#[test]
fn the_condition_calls_answer_and_write_as_the_saved_answers_say() {
    let golden_text = GOLDEN;
    let expected: Value = serde_json::from_str(golden_text).unwrap();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: expected["world"].clone(),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    register(&backend, Arc::new(FakeEnv::from_golden(&expected)));
    let (draft, handle) = open_the_condition(&backend, &port);
    let mut calls = 0;
    for binding in expected["bindings"].as_array().unwrap() {
        for (i, step) in binding["steps"].as_array().unwrap().iter().enumerate() {
            let who = step["who"].as_str().unwrap().to_owned();
            let name = step["name"].as_str().unwrap();
            let what = format!("{who} step {i} {name} {}", step["args"]);
            let counts = || with_open(&*port, |m| (m.edit_count(), m.own_edit_count())).unwrap();
            let before = counts();
            let args = step["args"].as_array().unwrap().clone();
            match golden(&backend, handle, name, args) {
                Some(got) => match (&got, step.get("answer"), step.get("error")) {
                    (Ok(v), Some(want), None) => assert_eq!(v, want, "{what}"),
                    (Err(e), None, Some(want)) => assert_eq!(&e.to_string(), want, "{what}"),
                    _ => panic!("{what}: got {got:?}, Python {step}"),
                },
                // Arguments no typed call takes: the old program raised for them.
                None => assert!(step.get("error").is_some(), "{what}: Python answered"),
            }
            // The editor writes the draft's settings: nothing counts as an edit until OK (05 S21,
            // S24), whatever the old program counted for the call.
            assert_eq!(counts(), before, "{what}: edits");
            let log: Vec<String> = port
                .take()
                .into_iter()
                .filter(|l| !l.starts_with("redrawn:"))
                .collect();
            assert_eq!(json!(log), step["log"], "{what}: log");
            let xml = with_open(&*port, |m| xml_of(m.draft_settings(draft).unwrap())).unwrap();
            assert_eq!(xml, step["xml"], "{what}: xml");
            calls += 1;
        }
    }
    assert!(calls > 150, "only {calls} calls compared");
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
    rig_with(FakeEnv::quiet())
}

/// [`rig`] over this program around the editor.
fn rig_with(env: FakeEnv) -> Rig {
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    let env = Arc::new(env);
    let calls = register(&backend, env.clone());
    let (_draft, handle) = open_the_condition(&backend, &port);
    Rig {
        backend,
        calls,
        env,
        port,
        handle,
    }
}

impl Rig {
    /// A typed call of the rig's editor.
    fn on<T>(
        &self,
        f: impl FnOnce(&CallCx<'_>, &ConditionCalls) -> Result<T, EditorError>,
    ) -> Result<T, EditorError> {
        self.backend
            .on_editor(self.handle, |cx| f(cx, &self.calls))
            .map(|answer| answer.expect("the binding is there"))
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
    // The rules' comparator and the JSON form agree, an infinite limit included.
    let range = Comparator::Range {
        lower: f64::NEG_INFINITY,
        upper: 0.5,
    };
    assert_eq!(
        cmp_json(&range),
        json!({"type": "range", "lower": "-inf", "upper": 0.5})
    );
    assert_eq!(cmp_of(&cmp_json(&range)), Some(range));
}

#[test]
fn the_input_types_are_the_programs_by_name() {
    for kind in [
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
        InputType::Keyboard,
        InputType::Mouse,
        InputType::VirtualButton,
        InputType::Invalid,
    ] {
        assert_eq!(it_of(kind).name(), kind.name());
        assert_eq!(input_type_of(it_of(kind)), kind);
    }
}

#[test]
fn the_qt_objects_and_the_notices_go_to_the_program() {
    let r = rig();
    assert_eq!(r.calls.identifier(5, It::Button, 3), 9005);
    assert_eq!(r.calls.identifier_read(9005), (It::Button, 7));
    assert_eq!(
        *r.env.seen.lock().unwrap(),
        vec!["identifier_made:5:button:3", "identifier_read:9005"]
    );
    r.port.take();
    assert_eq!(
        r.on(|cx, c| c.program(cx, "showNotification:Title:Text: more")),
        Ok(())
    );
    assert_eq!(
        r.port.take(),
        vec![r#"notice:showNotification["Title","Text: more"]"#]
    );
    // The registered calls are the ones the editors reach.
    assert!(Arc::ptr_eq(&r.backend.condition().unwrap(), &r.calls));
}

#[test]
fn the_watchers_follow_a_condition_while_its_editor_is_open() {
    let r = rig();
    // A removed condition keeps no editor: the key must be known first.
    assert_eq!(
        r.on(|cx, c| c.created(cx, 1, 70, true)),
        Err(EditorError::NotFound("1".into()))
    );
    r.calls.st(r.handle, |st| {
        let k = st.alloc();
        st.order.push(k);
    });
    r.on(|cx, c| c.created(cx, 1, 70, true)).unwrap();
    r.on(|cx, c| c.created(cx, 2, 71, false)).unwrap_err();
    r.calls.device_names_changed(&r.backend);
    assert_eq!(*r.env.seen.lock().unwrap(), vec!["follow:70"]);
    // After `dispose` it no longer follows; a closed editor is not told.
    r.on(|cx, c| {
        c.dispose(cx, 1);
        Ok(())
    })
    .unwrap();
    r.env.seen.lock().unwrap().clear();
    r.calls.device_names_changed(&r.backend);
    assert!(r.env.seen.lock().unwrap().is_empty());
    r.backend.close_editor(r.handle);
    assert!(r.env.seen.lock().unwrap().is_empty());
    assert!(lock(&r.calls.state).get(&r.handle).is_none());
}

// ---- the mode test (16 S41-S46; 05 S195) -----------------------------------------------

/// The `<condition>` elements of the draft's settings that are mode tests, as their mode lists.
fn mode_tests(port: &FakePort, draft: DraftId) -> Vec<Vec<String>> {
    with_open(port, |m: &mut ProfileModel| {
        m.draft_settings(draft)
            .expect("the draft")
            .elements()
            .filter(|e| gremlin_actions::condition::mode_test::is_mode_test(e))
            .map(gremlin_actions::condition::mode_test::modes_of)
            .collect()
    })
    .expect("the open profile")
}

fn mode_cond(modes: &[&str]) -> Cond {
    Cond {
        kind: Kind::Mode,
        comparator: None,
        states: Vec::new(),
        modes: modes.iter().map(|m| (*m).to_owned()).collect(),
    }
}

/// 16 S45: a new mode test starts on the mode the dialog names, else the mode of the input of
/// the first start that reaches the box, else the box's own lane; it is written with
/// `current_mode` and `<modes>` (3.1). Fails on the old code: no mode kind, no `default_mode`.
#[test]
fn a_new_mode_test_starts_on_the_editors_mode() {
    // A box reached from the file's input starts on that input's mode.
    let r = rig();
    let record = r.backend.record(r.handle).unwrap();
    let want = with_open(&*r.port, |m: &mut ProfileModel| {
        m.item_input(&record.item).map(|i| i.mode.clone())
    })
    .unwrap()
    .expect("a start reaches the box");
    assert_eq!(r.on(|cx, c| c.default_mode(cx)).unwrap(), want);
    let draft = record.draft().expect("a box draft");
    r.on(|cx, c| c.append(cx, &mode_cond(&[want.as_str()])))
        .unwrap();
    assert_eq!(mode_tests(&r.port, draft), vec![vec![want]]);

    // A box alone in the lane of mode Combat starts on Combat.
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let lone = model
        .add_box(
            "condition",
            gremlin_core::event::InputType::JoystickButton,
            gremlin_core::flow::Lane {
                mode: "Combat".to_owned(),
                binding: None,
            },
            None,
            &gremlin_core::profile_model::CreateEnv::default(),
        )
        .expect("a box in the Combat lane");
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    let calls = register(&backend, Arc::new(FakeEnv::quiet()));
    let draft = with_open(&*port, |m: &mut ProfileModel| m.open_box_draft(&lone))
        .unwrap()
        .expect("the draft opens");
    let handle = backend.open_box_editor(draft).expect("the editor");
    let mode = backend
        .on_editor(handle, |cx| calls.default_mode(cx))
        .unwrap()
        .expect("the binding is there");
    assert_eq!(mode, "Combat");
}

/// 05 S195: a mode test is one more `<condition>` after the others, joined by the operator
/// they share; its modes read back as written and changes of the list are written. Fails on the
/// old code (no mode kind).
#[test]
fn a_mode_test_round_trips_and_joins_with_all_and_any() {
    // The list reads each stick test's state (joystick_present, has_mapping): the recorded world's.
    let r = rig_with(FakeEnv::from_golden(&serde_json::from_str(GOLDEN).unwrap()));
    let draft = r
        .backend
        .record(r.handle)
        .unwrap()
        .draft()
        .expect("a draft");
    let before = r.on(|cx, c| c.list(cx)).unwrap();
    let key = r
        .on(|cx, c| c.append(cx, &mode_cond(&["Default", "Combat"])))
        .unwrap();
    let list = r.on(|cx, c| c.list(cx)).unwrap();
    assert_eq!(list.conds.len(), before.conds.len() + 1);
    let last = list.conds.last().unwrap();
    assert_eq!((last.key, last.cond.kind), (key, Kind::Mode));
    assert_eq!(last.cond.modes, ["Default", "Combat"]);
    assert_eq!(last.comparator_key, 0);
    // The operator is the list's: unchanged by the new test, and changed for all tests at once.
    assert_eq!(list.op, before.op);
    r.on(|cx, c| c.set_operator(cx, 2)).unwrap();
    assert_eq!(r.on(|cx, c| c.list(cx)).unwrap().op, 2);
    // A mode taken out and one put in.
    r.on(|cx, c| c.apply_modes(cx, key, &["Combat".to_owned(), "Landing".to_owned()]))
        .unwrap();
    assert_eq!(mode_tests(&r.port, draft), vec![vec!["Combat", "Landing"]]);
    let one = r.on(|cx, c| c.one(cx, key)).unwrap().expect("the test");
    assert_eq!(one.1.cond.modes, ["Combat", "Landing"]);
    // An empty list stays written (the test is unfinished, not gone).
    r.on(|cx, c| c.apply_modes(cx, key, &[])).unwrap();
    assert_eq!(mode_tests(&r.port, draft), vec![Vec::<String>::new()]);
    // The profile's modes are the check boxes of the row, in Manage Modes' order.
    let all = r.on(|cx, c| c.all_modes(cx)).unwrap();
    assert!(all.iter().any(|m| m == "Combat"));
}

/// 16 S129: the Condition's editor holds only its settings: no child list, no root, no tree
/// calls in its replay or in its model's bridge. Fails on the old code (the replay recorded
/// `get_actions`, `compatible_inputs` and the root's calls).
#[test]
fn the_condition_editor_has_no_child_list_calls() {
    let golden = GOLDEN;
    for gone in [
        "get_actions",
        "compatible_inputs",
        "sequenceIndex",
        concat!("root", "ActionId"),
        "lastInContainer",
    ] {
        assert!(!golden.contains(gone), "the replay still has {gone}");
    }
    let bridge = include_str!("../../action_editor_condition_model_bridge.rs");
    for gone in [
        "get_actions",
        "append_action",
        "drop_action",
        "remove_action",
        concat!("root", "_action_id"),
        "compatible_actions",
    ] {
        assert!(!bridge.contains(gone), "the bridge still has {gone}");
    }
}
