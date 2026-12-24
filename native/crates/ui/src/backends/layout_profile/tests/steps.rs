// SPDX-License-Identifier: GPL-3.0-only

//! The pages' edits as steps of the one Undo list (16 S88-S91, S134): `edit_step`, `remove_starts`,
//! `insert_item`, the undo calls, page steps and the rows' paths for a batch. Every test here
//! fails on the code before wave 2: the page backend had its own draft, snapshot and
//! `remove_binding` calls and no `edit_step`, `ProfileEdits` or `paths_of`.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use gremlin_core::profile_model::{CreateEnv, PagePart, StepKind, StepPlace, UndoOutcome};
use serde_json::json;

use super::super::test_world::{ScenarioFacts, TestWorld};
use super::super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// An id the profile reader accepts, apart from the ones the test world makes (from 1).
fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{:012}", n + 5000)
}

/// A button `<input>` in `mode` with `boxes` starts, each connected to its own Map to vJoy box.
fn input_text(id: i64, mode: &str, first: usize, boxes: usize) -> (String, String) {
    let (mut inputs, mut library) = (String::new(), String::new());
    for n in first..first + boxes {
        let (start, connection, target) = (uid(n), uid(n + 200), uid(n + 100));
        inputs.push_str(&format!(
            "<binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"{connection}\" to=\"{target}\"/></binding>"
        ));
        library.push_str(&format!(
            "<action id=\"{target}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{n}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action>"
        ));
    }
    let input = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{id}</input-id>{inputs}</input>"
    );
    (input, library)
}

fn profile_text(inputs: &[(i64, &str, usize)]) -> String {
    let (mut all_inputs, mut all_library, mut next) = (String::new(), String::new(), 1);
    for (id, mode, boxes) in inputs {
        let (input, library) = input_text(*id, mode, next, *boxes);
        next += boxes;
        all_inputs.push_str(&input);
        all_library.push_str(&library);
    }
    format!(
        "<profile version=\"17\"><inputs>{all_inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings>\
         <library>{all_library}</library><modes><mode>Default</mode><mode>Alt</mode></modes></profile>"
    )
}

fn open(inputs: &[(i64, &str, usize)]) -> (Arc<TestWorld>, RustLayoutProfile) {
    gremlin_actions::registry::install();
    let world = TestWorld::from_xml(&profile_text(inputs));
    let layout = world.profile(STICK);
    (world, layout)
}

fn button(id: i64, mode: &str) -> InputKey {
    InputKey {
        device: STICK.to_owned(),
        kind: InputType::JoystickButton,
        id,
        mode: mode.to_owned(),
    }
}

fn count(world: &TestWorld) -> (usize, usize) {
    world
        .run_model(|m| {
            (
                m.inputs().map(|i| i.bindings.len()).sum(),
                m.document().library.len(),
            )
        })
        .unwrap()
}

#[test]
fn remove_starts_removes_every_start_of_the_input_in_the_mode() {
    let (world, mut layout) = open(&[(1, "Default", 2), (1, "Alt", 1), (2, "Default", 1)]);
    assert_eq!(layout.start_count(&button(1, "Default")), 2);
    let mut removed = 0;
    layout
        .edit_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete actions",
            None,
            &mut |edits| {
                removed = edits.remove_starts(&button(1, "Default"))?;
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(removed, 2);
    assert_eq!(layout.start_count(&button(1, "Default")), 0);
    assert_eq!(
        layout.start_count(&button(1, "Alt")),
        1,
        "another mode is not touched"
    );
    assert_eq!(
        layout.start_count(&button(2, "Default")),
        1,
        "another control is not touched"
    );
    assert_eq!(
        count(&world),
        (2, 2),
        "the boxes only those starts reached went with them"
    );
    // One step: one Undo brings both starts back.
    assert_eq!(layout.undo().unwrap(), Some(UndoOutcome::Model));
    assert_eq!(layout.start_count(&button(1, "Default")), 2);
    assert_eq!(count(&world), (4, 4));
}

#[test]
fn insert_item_makes_a_start_then_the_box_in_one_step() {
    let (world, mut layout) = open(&[(2, "Default", 1)]);
    let env = CreateEnv {
        vjoy_first: Some((1, Some(1))),
        ..CreateEnv::default()
    };
    let mut made = String::new();
    layout
        .edit_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Insert Map to vJoy",
            None,
            &mut |edits| {
                made = edits.insert_item(
                    STICK,
                    InputType::JoystickButton,
                    7,
                    "Default",
                    "map-to-vjoy",
                    &env,
                )?;
                Ok(())
            },
        )
        .unwrap();
    let key = button(7, "Default");
    assert_eq!(layout.start_count(&key), 1, "the binding was made");
    let reached = world
        .run_model(|m| {
            let start = m.starts_of(&to_core(&key))[0].clone();
            gremlin_core::flow::FlowGraph::of(m.document()).reach(&[start.as_str()])
        })
        .unwrap();
    assert_eq!(
        reached,
        vec![made],
        "the new box is connected from the start"
    );
    let state = layout.undo_state(StepPlace::DeviceBindings);
    assert_eq!(state.undo_label.as_deref(), Some("Insert Map to vJoy"));
    layout.undo().unwrap();
    assert_eq!(
        layout.start_count(&key),
        0,
        "the binding and the box are one step"
    );
    assert_eq!(count(&world), (1, 1));
}

#[test]
fn a_step_announces_once_and_a_refused_one_not_at_all() {
    let (world, mut layout) = open(&[(1, "Default", 1)]);
    let announced = |w: &TestWorld| *w.announced.lock().unwrap();
    layout
        .edit_step(
            StepPlace::Keyboard,
            StepKind::Wiring,
            "Delete",
            None,
            &mut |edits| edits.remove_starts(&button(1, "Default")).map(|_| ()),
        )
        .unwrap();
    assert_eq!(announced(&world), 1);
    // Tempo takes a button; a control that is an axis can't give it one: refused, put back.
    let before = count(&world);
    let refused = layout.edit_step(
        StepPlace::Keyboard,
        StepKind::Wiring,
        "Insert",
        None,
        &mut |edits| {
            edits
                .insert_item(
                    STICK,
                    InputType::JoystickAxis,
                    1,
                    "Default",
                    "tempo",
                    &CreateEnv::default(),
                )
                .map(|_| ())
        },
    );
    assert!(matches!(refused, Err(PageError::Refused(_))), "{refused:?}");
    assert_eq!(announced(&world), 1, "nothing changed, nothing announced");
    assert_eq!(count(&world), before);
    layout.undo().unwrap();
    assert_eq!(announced(&world), 2, "an Undo is announced too");
}

#[test]
fn a_page_step_is_put_back_through_the_page_s_restore() {
    let (_world, mut layout) = open(&[(1, "Default", 1)]);
    let seen: Arc<Mutex<Vec<serde_json::Value>>> = Arc::default();
    let sink = Arc::clone(&seen);
    layout.set_page_restore(
        StepPlace::Osc,
        Box::new(move |value| sink.lock().unwrap().push(value.clone())),
    );
    layout.push_page_step(
        StepPlace::Osc,
        "Rename Group",
        PagePart {
            modes: Vec::new(),
            before: json!({"name": "A"}),
            after: json!({"name": "B"}),
        },
        false,
    );
    assert_eq!(
        layout.undo_state(StepPlace::Osc).undo_label.as_deref(),
        Some("Rename Group")
    );
    assert_eq!(
        layout.undo().unwrap(),
        Some(UndoOutcome::Page {
            place: StepPlace::Osc
        })
    );
    assert_eq!(*seen.lock().unwrap(), vec![json!({"name": "A"})]);
    layout.redo().unwrap();
    assert_eq!(seen.lock().unwrap()[1], json!({"name": "B"}));
    layout.forget_page_steps(StepPlace::Osc);
    assert!(!layout.undo_state(StepPlace::Osc).can_undo);
}

#[test]
fn drop_control_takes_the_control_in_every_mode() {
    let (_world, mut layout) = open(&[(1, "Default", 1), (1, "Alt", 1), (2, "Default", 1)]);
    layout
        .edit_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete",
            None,
            &mut |edits| edits.drop_control(STICK, InputType::JoystickButton, 1),
        )
        .unwrap();
    assert!(layout
        .find_input(STICK, InputType::JoystickButton, 1, "Default")
        .is_none());
    assert!(layout
        .find_input(STICK, InputType::JoystickButton, 1, "Alt")
        .is_none());
    assert!(layout
        .find_input(STICK, InputType::JoystickButton, 2, "Default")
        .is_some());
}

#[test]
fn the_control_text_is_the_type_name_and_the_profile_s_id() {
    let (_world, layout) = open(&[]);
    assert_eq!(
        layout.control_text(InputType::JoystickButton, 3),
        "button 3"
    );
    // A key's page id has the extended flag in bit 16; the profile holds `extended << 8 | scan`.
    assert_eq!(
        layout.control_text(InputType::Keyboard, 42 | 0x10000),
        "key 298"
    );
}

#[test]
fn paths_of_returns_row_paths_for_a_batch_under_one_lock() {
    let (world, layout) = open(&[(1, "Default", 2), (2, "Default", 1)]);
    world.set_facts(ScenarioFacts::from_spec(&json!({}), &json!({})));
    *world.active_mode.lock().unwrap() = "Default".to_owned();
    let before = world.with_calls.load(Ordering::SeqCst);
    let rows = [
        (InputType::JoystickButton, 1),
        (InputType::JoystickButton, 2),
        (InputType::JoystickButton, 9),
    ];
    let pictures = layout.paths_of(STICK, &rows, "Default");
    assert_eq!(
        world.with_calls.load(Ordering::SeqCst) - before,
        1,
        "one lock for the batch"
    );
    assert_eq!(pictures.len(), 3, "in the rows' order");
    let hover = |n: usize| pictures[n].hover["bindings"].as_array().unwrap().clone();
    assert_eq!(hover(0).len(), 2, "one picture per binding of the control");
    assert_eq!(hover(1).len(), 1);
    assert!(hover(2).is_empty(), "a control with no binding has none");
    let first = &hover(0)[0];
    assert_eq!(first["start"], json!(uid(1)));
    assert_eq!(first["boxes"][0]["id"], json!(uid(101)));
    assert_eq!(first["boxes"][0]["kind"], json!("map-to-vjoy"));
    assert_eq!(first["connections"][0]["from"], json!(uid(1)));
    assert_eq!(first["connections"][0]["to"], json!(uid(101)));
    assert_eq!(first["gates"]["mode"]["state"], json!("active"));
    assert!(pictures[0].paths["paths"].as_array().unwrap().len() >= 1);
}
