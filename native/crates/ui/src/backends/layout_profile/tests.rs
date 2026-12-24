// SPDX-License-Identifier: GPL-3.0-only

//! `RustLayoutProfile` against the saved answers of the layout profile backend it replaces:
//! `testdata/expected.json` holds saved answers, kept by hand; first recorded over the profile
//! fixtures and the usages generator's faked program states. Each run replays a script of calls and
//! compares, after every call, the answer (or the exception's class and `str(exc)`) and the
//! profile's XML text. The calls the pages no longer make (the pane's draft, the kept copy for
//! Undo, `remove_binding`, `sequences`, `sequence_count`) are out of the saved runs (16 S88-S91);
//! the edits are tested as steps of the one Undo list in `tests/steps.rs`.

use gremlin_core::event::InputType;
use serde_json::{json, Value};

use super::test_world::{repo_file, ScenarioFacts, TestWorld};
use super::*;

mod graph_builds;
mod scan_count;
mod steps;
mod walk;

/// The scan of one input as a build of the rows asks it (`details_of` of that row alone), over
/// `facts` (`None`: the program's own).
pub(super) fn scan_of_row(
    layout: &RustLayoutProfile,
    real: Option<&InputKey>,
    facts: Option<&dyn UsageFacts>,
) -> InputScan {
    let Some(key) = real else {
        return InputScan::default();
    };
    let found = layout.details_of(&key.device, &[(key.kind, key.id)], &key.mode, facts);
    found
        .into_iter()
        .next()
        .map(|(scan, _)| scan)
        .unwrap_or_default()
}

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

/// An edit of the page as one step of the one list.
fn step(
    layout: &mut RustLayoutProfile,
    label: &str,
    edit: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
) -> Result<(), PageError> {
    layout.edit_step(
        StepPlace::DeviceBindings,
        StepKind::Wiring,
        label,
        None,
        edit,
    )
}

/// One call of a script, answered by the Rust implementation: `Ok(answer)` or the raise.
fn call(layout: &mut RustLayoutProfile, name: &str, args: &[Value]) -> Result<Value, PageError> {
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
                let mut made = None;
                step(layout, "Create input", &mut |edits| {
                    made = Some(edits.create_input(guid, kind, id, mode)?);
                    Ok(())
                })?;
                made
            };
            found.map_or(Value::Null, |k| key_json(&k))
        }
        "leaves" => json!(layout.leaves(opt_key(&args[0]).as_ref())),
        "scan" => {
            let scan = scan_of_row(layout, opt_key(&args[0]).as_ref(), None);
            let cant: serde_json::Map<String, Value> = scan
                .cant
                .iter()
                .map(|(i, text)| (i.to_string(), json!(text)))
                .collect();
            json!([cant, scan.not_found, scan.devices, scan.condition])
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
            step(layout, "Delete", &mut |edits| edits.drop_inputs(&keys))?;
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
        other => panic!("unknown call {other}"),
    })
}

#[test]
fn every_call_gives_the_saved_answer_and_profile() {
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
        for (n, step) in run["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n}: {} {}", step["call"], step["args"]);
            let args = step["args"].as_array().unwrap();
            let got = call(&mut layout, step["call"].as_str().unwrap(), args);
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
            if let Some(xml) = step.get("xml") {
                assert_eq!(&world.xml(), xml.as_str().unwrap(), "{at}: profile text");
            }
            calls += 1;
        }
    }
    assert!(calls > 150, "{calls} calls");
}

/// A run that only reads (no create, drop or other edit call) saved, after every call, the
/// profile as it was opened: a read changes nothing, and opening changes nothing the file holds
/// (04 S25). Each saved text of the "reads" run is compared with the file opened again here, so a
/// golden with a text left over from an older capture (the Python program's counted
/// `<connect>` ids at steps 27 and 28) is found by name.
#[test]
fn a_run_that_only_reads_saved_the_profile_as_opened_at_every_step() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let run = golden["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|run| run["name"] == "reads")
        .expect("the reads run");
    let opened = TestWorld::from_xml(&repo_file(run["profile"].as_str().unwrap())).xml();
    let mut texts = 0;
    for (n, step) in run["steps"].as_array().unwrap().iter().enumerate() {
        assert!(
            !matches!(step["call"].as_str(), Some("create_input" | "drop_inputs")),
            "reads step {n} edits"
        );
        if let Some(xml) = step.get("xml") {
            assert_eq!(
                xml.as_str().unwrap(),
                opened,
                "reads step {n}: saved profile text"
            );
            texts += 1;
        }
    }
    assert!(texts > 20, "{texts} texts");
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

#[test]
fn notifications_reach_the_program() {
    let world = TestWorld::empty();
    let layout = world.profile(STICK);
    layout.notify("Title", "Text");
    assert_eq!(world.notes(), vec!["notify Title|Text"]);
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
fn a_keyboard_key_crosses_as_the_pages_key_id_and_is_held_as_the_profile_holds_it() {
    let world = TestWorld::empty();
    let mut layout = world.profile("6f1d2b61-d5a0-11cf-bfc7-444553540000");
    let page_id = 42 | 0x10000;
    let make = |layout: &mut RustLayoutProfile, id: i64| {
        let mut made = None;
        step(layout, "Create input", &mut |edits| {
            made = Some(edits.create_input(
                "6f1d2b61-d5a0-11cf-bfc7-444553540000",
                InputType::Keyboard,
                id,
                "Default",
            )?);
            Ok(())
        })
        .unwrap();
        made.unwrap()
    };
    let made = make(&mut layout, page_id);
    assert_eq!(made.id, page_id);
    let held = |world: &TestWorld| {
        world
            .run_model(|m| m.inputs().map(|i| i.input_id.clone()).collect::<Vec<_>>())
            .unwrap()
    };
    assert_eq!(held(&world), vec!["298"], "extended << 8 | scan code");
    assert_eq!(layout.device_inputs(), vec![made]);
    let plain = make(&mut layout, 42);
    assert_eq!(plain.id, 42);
    assert_eq!(held(&world), vec!["298", "42"]);
}

#[test]
fn without_the_program_s_facts_an_input_reads_as_having_no_actions() {
    let world = TestWorld::from_xml(&repo_file(MIXED));
    let layout = world.profile(STICK);
    let key = stick_key(1);
    assert_eq!(layout.start_count(&key), 1);
    assert!(layout.leaves(Some(&key)).is_empty());
    assert_eq!(scan_of_row(&layout, Some(&key), None), InputScan::default());
}
