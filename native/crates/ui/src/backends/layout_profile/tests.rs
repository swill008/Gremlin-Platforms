// SPDX-License-Identifier: GPL-3.0-only

//! `RustLayoutProfile` against the answers of the layout profile backend it replaces:
//! `testdata/expected.json` holds saved answers, kept by hand; first recorded over the profile
//! fixtures and the usages generator's faked program states. Each run replays a script of calls and
//! compares, after every call, the answer (or the exception's class and `str(exc)`), the pane's
//! mode and the profile's XML text.

use std::collections::BTreeMap;

use gremlin_core::event::InputType;
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::test_world::{repo_file, ScenarioFacts, TestWorld};
use super::*;
use crate::binding_pages::control_layout::PageError;
use gremlin_core::profile_model::DraftId;

mod scan_count;
mod walk;

const GOLDEN: &str = include_str!("testdata/expected.json");

fn key_of(value: &Value) -> InputKey {
    InputKey {
        device: value[0].as_str().unwrap().to_owned(),
        kind: InputType::from_name(value[1].as_str().unwrap()).unwrap(),
        id: value[2].as_i64().unwrap(),
        mode: value[3].as_str().unwrap().to_owned(),
    }
}

fn key_json(key: &InputKey) -> Value {
    json!([key.device, key.kind.name(), key.id, key.mode])
}

fn opt_key(value: &Value) -> Option<InputKey> {
    (!value.is_null()).then(|| key_of(value))
}

fn raised(error: &PageError) -> Value {
    json!(error.to_string())
}

fn info_json(info: &DraftInfo) -> Value {
    json!([info.whole, info.sequences, info.fingerprint, info.mode])
}

/// One call of a script, answered by the Rust implementation: `Ok(answer)` or the raise.
fn call(
    layout: &mut RustLayoutProfile,
    held: &mut BTreeMap<String, Value>,
    name: &str,
    args: &[Value],
) -> Result<Value, PageError> {
    let guid_arg = |layout: &RustLayoutProfile| layout.set_guid(args[0].as_str().unwrap());
    Ok(match name {
        "has_profile" => json!(layout.has_profile()),
        "editing_locked" => json!(layout.editing_locked()),
        "mode_names" => json!(layout.mode_names()),
        "device_bound_modes" => {
            guid_arg(layout);
            json!(layout.device_bound_modes())
        }
        "find_input" | "create_input" => {
            let kind = InputType::from_name(args[1].as_str().unwrap()).unwrap();
            let (guid, id, mode) = (
                args[0].as_str().unwrap(),
                args[2].as_i64().unwrap(),
                args[3].as_str().unwrap(),
            );
            let found = if name == "find_input" {
                layout.find_input(guid, kind, id, mode)
            } else {
                layout.create_input(guid, kind, id, mode)
            };
            found.map_or(Value::Null, |k| key_json(&k))
        }
        "sequences" => json!(layout.sequences(opt_key(&args[0]).as_ref())),
        "leaves" => json!(layout.leaves(opt_key(&args[0]).as_ref())),
        "scan" => {
            let scan = layout.scan(opt_key(&args[0]).as_ref());
            let cant: serde_json::Map<String, Value> = scan
                .cant
                .iter()
                .map(|(i, text)| (i.to_string(), json!(text)))
                .collect();
            json!([cant, scan.not_found, scan.devices, scan.condition])
        }
        "sequence_count" => json!(layout.sequence_count(&key_of(&args[0]))),
        "snapshot" => layout.snapshot(&key_of(&args[0])).unwrap_or(Value::Null),
        "$snapshot_as" => {
            let kept = layout.snapshot(&key_of(&args[1])).unwrap_or(Value::Null);
            held.insert(args[0].as_str().unwrap().to_owned(), kept);
            Value::Null
        }
        "restore_input" => {
            let side = (!args[1].is_null()).then(|| args[1].clone());
            layout.restore_input(&key_of(&args[0]), &side, args[2].as_bool().unwrap())?;
            Value::Null
        }
        "remove_binding" => {
            layout.remove_binding(
                &key_of(&args[0]),
                usize::try_from(args[1].as_i64().unwrap()).unwrap(),
            )?;
            Value::Null
        }
        "device_inputs" => {
            guid_arg(layout);
            json!(layout
                .device_inputs()
                .iter()
                .map(key_json)
                .collect::<Vec<_>>())
        }
        "drop_inputs" => {
            guid_arg(layout);
            let keys: Vec<InputKey> = args[1].as_array().unwrap().iter().map(key_of).collect();
            layout.drop_inputs(&keys);
            Value::Null
        }
        "draft_open" => info_json(&layout.draft_open(
            opt_key(&args[0]).as_ref(),
            args[1].as_u64().map(|n| usize::try_from(n).unwrap()),
            &key_of(&args[2]),
            args[3].as_bool().unwrap(),
        )?),
        "draft_reopen" => info_json(&layout.draft_reopen(
            &key_of(&args[0]),
            args[1].as_u64().map(|n| usize::try_from(n).unwrap()),
        )?),
        "draft_state" => layout
            .draft_state()
            .map_or(Value::Null, |(n, fingerprint)| json!([n, fingerprint])),
        "draft_commit" => json!(layout.draft_commit(&key_of(&args[0]), args[1].as_i64())?),
        "draft_discard" => {
            layout.draft_discard();
            Value::Null
        }
        "item_note" => {
            let indices: Option<Vec<usize>> = args[1].as_array().map(|a| {
                a.iter()
                    .map(|n| usize::try_from(n.as_u64().unwrap()).unwrap())
                    .collect()
            });
            json!(layout.item_note(opt_key(&args[0]).as_ref(), indices.as_deref()))
        }
        "sequence_leaves" => json!(layout.sequence_leaves(
            &key_of(&args[0]),
            usize::try_from(args[1].as_u64().unwrap()).unwrap()
        )),
        "$mode_renamed" => {
            layout.mode_renamed(args[0].as_str().unwrap(), args[1].as_str().unwrap());
            Value::Null
        }
        other => panic!("unknown call {other}"),
    })
}

/// The mode of the pane's open draft (`backend.pane_shadow.mode`).
fn pane_mode(world: &TestWorld, layout: &RustLayoutProfile) -> Value {
    let open = *lock(&layout.draft);
    open.and_then(|open| world.run_model(|m| m.draft(open.id).map(|d| d.item().mode.clone())))
        .flatten()
        .map_or(Value::Null, Value::from)
}

#[test]
fn every_call_gives_python_s_answer_pane_and_profile() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut calls = 0;
    for run in golden["runs"].as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let world = match run["profile"].as_str() {
            Some(path) => TestWorld::from_xml(&repo_file(path)),
            None => TestWorld::closed(),
        };
        let scenario = &golden["scenarios"][run["scenario"].as_str().unwrap()];
        world.set_facts(ScenarioFacts::from_spec(scenario, &golden["key_names"]));
        let mut layout = world.profile("");
        let mut held: BTreeMap<String, Value> = BTreeMap::new();
        let mut committed = false;
        for (n, step) in run["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n}: {} {}", step["call"], step["args"]);
            let args: Vec<Value> = step["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| match a.as_str().and_then(|s| s.strip_prefix('$')) {
                    Some(held_name) if held.contains_key(held_name) => held[held_name].clone(),
                    _ => a.clone(),
                })
                .collect();
            let got = call(
                &mut layout,
                &mut held,
                step["call"].as_str().unwrap(),
                &args,
            );
            match (&got, step.get("raise")) {
                (Ok(answer), None) => assert_eq!(answer, &step["result"], "{at}: answer"),
                (Err(e), Some(want)) => assert_eq!(&raised(e), want, "{at}: raise"),
                // The Device Bindings page's `sequence_leaves` has no way to raise: the
                // out-of-range place reads as no leaves (and is logged).
                (Ok(answer), Some(want))
                    if step["call"] == "sequence_leaves"
                        && want == "out of range: no binding at that place" =>
                {
                    assert_eq!(answer, &json!([]), "{at}");
                }
                (Ok(answer), Some(want)) => panic!("{at}: answered {answer}, Python raised {want}"),
                (Err(e), None) => panic!("{at}: raised {e:?}, Python answered {}", step["result"]),
            }
            if step["call"] == "draft_commit" && got.is_ok() {
                committed = true;
            } else if matches!(
                step["call"].as_str(),
                Some("draft_open" | "draft_reopen" | "draft_discard")
            ) {
                committed = false;
            }
            // The saved answer has the pane's emptied shadow kept after OK until Cancel; the Rust
            // pane has no draft then, so `make_pane_model` gives 0 (accepted: nothing makes a
            // pane model between OK and the page's next `draft_reopen`).
            let mode = pane_mode(&world, &layout);
            let after_ok = mode.is_null() && step["call"] != "draft_discard" && committed;
            if !after_ok {
                assert_eq!(mode, step["pane_mode"], "{at}: pane mode");
            }
            if let Some(xml) = step.get("xml") {
                assert_eq!(&world.xml(), xml.as_str().unwrap(), "{at}: profile text");
            }
            calls += 1;
        }
    }
    assert!(calls > 200, "{calls} calls");
}

// ---- what the golden cannot show: the program's side, the pane's port, a replaced profile ----

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const MIXED: &str = "test/golden_files/profile/devices_mixed.xml";

fn stick_key(id: i64) -> InputKey {
    InputKey {
        device: STICK.to_owned(),
        kind: InputType::JoystickButton,
        id,
        mode: "Default".to_owned(),
    }
}

/// A pane model port that counts what the pages ask of it.
#[derive(Default)]
struct CountingPanes {
    made: std::sync::Mutex<Vec<(usize, DraftId)>>,
    dropped: std::sync::Mutex<Vec<usize>>,
}

impl PaneModels for CountingPanes {
    fn make(&self, page_model: usize, draft: DraftId) -> usize {
        lock(&self.made).push((page_model, draft));
        0x1000 + lock(&self.made).len()
    }
    fn drop_model(&self, pane: usize) {
        lock(&self.dropped).push(pane);
    }
}

#[test]
fn the_pane_model_is_made_over_the_open_draft_and_dropped_with_it() {
    let world = TestWorld::from_xml(&repo_file(MIXED));
    let panes = Arc::new(CountingPanes::default());
    let mut layout = world.profile_with(STICK, panes.clone());
    assert_eq!(layout.make_pane_model(7), 0, "no draft, no pane model");
    let key = stick_key(1);
    layout.draft_open(Some(&key), None, &key, false).unwrap();
    let pane = layout.make_pane_model(7);
    assert_eq!(pane, 0x1001);
    let (page_model, draft) = lock(&panes.made)[0];
    assert_eq!(page_model, 7);
    assert_eq!(world.run_model(|m| m.draft(draft).is_some()), Some(true));
    layout.drop_pane_model(pane);
    assert_eq!(*lock(&panes.dropped), vec![pane]);
    layout.draft_discard();
    assert_eq!(layout.make_pane_model(7), 0, "the draft is gone");
    assert_eq!(world.run_model(|m| m.drafts().len()), Some(0));
}

#[test]
fn a_renamed_mode_reaches_the_open_pane_only_when_it_is_that_mode() {
    let world = TestWorld::from_xml(&repo_file(MIXED));
    let layout = {
        let mut layout = world.profile(STICK);
        let key = stick_key(1);
        layout.draft_open(Some(&key), None, &key, false).unwrap();
        layout
    };
    let pane_mode = |layout: &RustLayoutProfile| pane_mode(&world, layout);
    layout.mode_renamed("Alt", "Other");
    assert_eq!(pane_mode(&layout), json!("Default"));
    layout.mode_renamed("Default", "Main");
    assert_eq!(pane_mode(&layout), json!("Main"));
}

#[test]
fn notifications_and_actions_changed_reach_the_program() {
    let world = TestWorld::empty();
    let layout = world.profile(STICK);
    layout.notify("Title", "Text");
    layout.actions_changed();
    assert_eq!(world.notes(), vec!["notify Title|Text", "actionsChanged"]);
}

#[test]
fn the_edit_lock_is_the_programs() {
    let world = TestWorld::empty();
    let layout = world.profile(STICK);
    assert!(!layout.editing_locked());
    world
        .locked
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(layout.editing_locked());
}

#[test]
fn a_draft_of_a_profile_that_was_replaced_is_closed_and_cannot_touch_the_new_one() {
    let world = TestWorld::from_xml(&repo_file(MIXED));
    let mut layout = world.profile(STICK);
    let key = stick_key(1);
    layout.draft_open(Some(&key), None, &key, false).unwrap();
    // A load makes a new model; its first draft would have the same number.
    world.replace(Some(
        ProfileModel::load(&repo_file(MIXED), None, &test_world::load_context()).unwrap(),
    ));
    let mut other = world.profile(STICK);
    other.draft_open(Some(&key), None, &key, false).unwrap();
    assert_eq!(
        layout.draft_state(),
        None,
        "the pane's draft is not the new profile's"
    );
    let err = layout.draft_commit(&key, None).unwrap_err();
    assert_eq!(
        err,
        PageError::Refused("'That action editor copy is closed.'".into())
    );
    layout.draft_discard();
    assert_eq!(
        world.run_model(|m| m.drafts().len()),
        Some(1),
        "the new profile's draft stays"
    );
    assert!(other.draft_state().is_some());
}

#[test]
fn a_keyboard_key_crosses_as_the_pages_key_id_and_is_held_as_the_profile_holds_it() {
    let world = TestWorld::empty();
    let mut layout = world.profile("6f1d2b61-d5a0-11cf-bfc7-444553540000");
    let page_id = 42 | 0x10000;
    let made = layout
        .create_input(
            "6f1d2b61-d5a0-11cf-bfc7-444553540000",
            InputType::Keyboard,
            page_id,
            "Default",
        )
        .unwrap();
    assert_eq!(made.id, page_id);
    let held = |world: &TestWorld| {
        world
            .run_model(|m| m.inputs().map(|i| i.input_id.clone()).collect::<Vec<_>>())
            .unwrap()
    };
    assert_eq!(held(&world), vec!["298"], "extended << 8 | scan code");
    assert_eq!(layout.device_inputs(), vec![made]);
    let plain = layout
        .create_input(
            "6f1d2b61-d5a0-11cf-bfc7-444553540000",
            InputType::Keyboard,
            42,
            "Default",
        )
        .unwrap();
    assert_eq!(plain.id, 42);
    assert_eq!(held(&world), vec!["298", "42"]);
}

#[test]
fn without_the_program_s_facts_an_input_reads_as_having_no_actions() {
    let world = TestWorld::from_xml(&repo_file(MIXED));
    let layout = world.profile(STICK);
    let key = stick_key(1);
    assert_eq!(layout.sequence_count(&key), 1);
    assert!(layout.sequences(Some(&key)).is_empty());
    assert!(layout.leaves(Some(&key)).is_empty());
    assert_eq!(layout.scan(Some(&key)), InputScan::default());
}

/// A keyboard, mouse, vJoy or plug-in error is a failed step (logged, never shown: Rename
/// Group's notification is for a refused name only); the plain program error stays refused.
#[test]
fn own_code_errors_are_failed_steps_not_refusals() {
    use gremlin_core::error::ErrorText;
    let text = || ErrorText::unlogged("x"); // UNLOGGED: a test value
    for error in [
        GremlinError::Keyboard(text()),
        GremlinError::Mouse(text()),
        GremlinError::MissingImplementation(text()),
        GremlinError::VJoy(text()),
        GremlinError::VJoyBusy("x".into()),
        GremlinError::VJoyConcurrency(text()),
        GremlinError::Plugin(text()),
    ] {
        assert!(matches!(raise(&error), PageError::Failed(_)), "{error:?}");
    }
    assert!(matches!(
        raise(&GremlinError::Gremlin(text())),
        PageError::Refused(_)
    ));
}
