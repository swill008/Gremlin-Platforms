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
use crate::binding_pages::page_restore::RedrawNotice;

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

/// The controls of a test profile: `(control number, mode, bindings)`.
type Inputs<'a> = &'a [(i64, &'a str, usize)];

/// What a restore was given.
type Seen = Arc<Mutex<Vec<serde_json::Value>>>;

fn profile_text(inputs: Inputs<'_>) -> String {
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

fn open(inputs: Inputs<'_>) -> (Arc<TestWorld>, RustLayoutProfile) {
    crate::binding_pages::testkit::ensure_registry();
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

/// 05 S36, 16 S84: while a box's settings dialog is OPEN (a draft with nothing changed in it
/// yet) the page's Undo is greyed and its state says a settings dialog is open (the bar's
/// reason); the dialog closed, Undo works again and says nothing. Fails on the old code: the
/// page's state had no `settings_open` (the bar could not say why Undo was greyed).
#[test]
fn a_settings_dialog_open_with_no_edits_greys_undo_and_says_so() {
    let (world, mut layout) = open(&[(1, "Default", 1), (2, "Default", 1)]);
    layout
        .edit_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete",
            None,
            &mut |edits| edits.remove_starts(&button(1, "Default")).map(|_| ()),
        )
        .unwrap();
    let state = layout.undo_state(StepPlace::DeviceBindings);
    assert!(state.can_undo && !state.settings_open);
    let draft = world
        .run_model(|m| {
            let id = m
                .library()
                .last()
                .unwrap()
                .attribute("id")
                .unwrap()
                .to_owned();
            m.open_box_draft(&id).unwrap()
        })
        .unwrap();
    assert_eq!(world.run_model(|m| m.settings_have_edits()), Some(false));
    let state = layout.undo_state(StepPlace::DeviceBindings);
    assert!(!state.can_undo, "Undo waits while a dialog is open");
    assert!(state.settings_open, "the reason: a settings dialog is open");
    world.run_model(|m| m.discard_box_draft(draft));
    let state = layout.undo_state(StepPlace::DeviceBindings);
    assert!(state.can_undo && !state.settings_open);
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

/// B1: the restore belongs to the backend, not to a page that may be unloaded. Fails on the code
/// before the follow-up: the page registered its restore only when it pushed a step, so a step
/// whose page was gone was put back by nobody (16 S88, answer 8 a).
#[test]
fn a_page_step_is_put_back_by_the_backend_when_its_page_is_gone() {
    let (world, layout) = open(&[(1, "Default", 1)]);
    let seen: Seen = Arc::default();
    let notice = RedrawNotice::new();
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&told);
    notice.listen(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let (sink, again) = (Arc::clone(&seen), notice.clone());
    layout.keep_restore(
        StepPlace::Osc,
        notice.clone(),
        Arc::new(move || {
            let (sink, again) = (Arc::clone(&sink), again.clone());
            Box::new(move |value| {
                sink.lock().unwrap().push(value.clone());
                again.notify();
            })
        }),
    );
    let mut layout = layout;
    layout.push_page_step(
        StepPlace::Osc,
        "Rename Group",
        PagePart {
            modes: Vec::new(),
            device: None,
            before: json!({"name": "A"}),
            after: json!({"name": "B"}),
        },
        false,
    );
    assert_eq!(
        layout.undo_state(StepPlace::Osc).undo_label.as_deref(),
        Some("Rename Group")
    );
    assert!(
        layout.redraw_notice().is_some(),
        "the backend owns the notice"
    );
    // The page that made the step goes; a new page (no registration of its own) undoes it.
    drop(layout);
    let mut next = world.profile(STICK);
    assert_eq!(
        next.undo().unwrap(),
        Some(UndoOutcome::Page {
            place: StepPlace::Osc
        })
    );
    assert_eq!(*seen.lock().unwrap(), vec![json!({"name": "A"})]);
    assert_eq!(
        told.load(Ordering::SeqCst),
        1,
        "the redraw notice went out once"
    );
    next.redo().unwrap();
    assert_eq!(seen.lock().unwrap()[1], json!({"name": "B"}));
    next.forget_page_steps(StepPlace::Osc, None);
    assert!(!next.undo_state(StepPlace::Osc).can_undo);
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
    assert!(!pictures[0].paths["paths"].as_array().unwrap().is_empty());
}

/// Fails on the old code (no `details_of` or `leaves_of`): a build of the rows asked each row's
/// `scan_in` and `leaves` alone, each under its own lock and each over a walk of the whole profile
/// (`FlowGraph::of` in `item_usages_for`, `SummaryView::of` in `item_leaves`), so N rows took 2N
/// locks and made 2N graphs, 3N on Device Bindings with its Output choices (the 500-binding
/// Device Bindings page spent 264 ms of its 386 ms open in those walks, ROWS-PERF 2026-12-24).
/// Now one lock for every row of the build, with the answers each row gets alone.
#[test]
fn a_build_asks_every_row_s_scan_and_leaves_under_one_lock() {
    let (world, layout) = open(&[(1, "Default", 2), (2, "Default", 1), (3, "Default", 3)]);
    world.set_facts(ScenarioFacts::from_spec(&json!({}), &json!({})));
    let rows = [
        (InputType::JoystickButton, 1),
        (InputType::JoystickButton, 2),
        (InputType::JoystickButton, 3),
        (InputType::JoystickButton, 9),
    ];
    let source = layout.build_facts().expect("the world has facts");
    let once = gremlin_core::usages::AskOnce::new(source.as_ref());
    let locks = || world.with_calls.load(Ordering::SeqCst);
    let before = locks();
    let found = layout.details_of(STICK, &rows, "Default", Some(&once));
    assert_eq!(
        locks() - before,
        1,
        "one lock for the build's scans and leaves"
    );
    let reals: Vec<Option<InputKey>> = rows
        .iter()
        .map(|(kind, id)| layout.find_input(STICK, *kind, *id, "Default"))
        .collect();
    let before = locks();
    let leaves = layout.leaves_of(&reals, Some(&once));
    assert_eq!(locks() - before, 1, "one lock for the build's leaves");
    assert_eq!(found.len(), rows.len(), "in the rows' order");
    assert_eq!(leaves.len(), rows.len());
    for (n, real) in reals.iter().enumerate() {
        assert_eq!(
            found[n].0,
            super::scan_of_row(&layout, real.as_ref(), Some(&once)),
            "row {n}'s scan"
        );
        assert_eq!(found[n].1, layout.leaves(real.as_ref()), "row {n}'s leaves");
        assert_eq!(leaves[n], found[n].1, "row {n}'s leaves alone");
    }
    assert_eq!(found[2].1.len(), 3, "three bindings, three leaves");
    assert_eq!(
        found[3],
        (InputScan::default(), Vec::new()),
        "no input, nothing"
    );
}

/// The Map to Logical Device boxes of a test profile: `(id, saved control number, uid)`.
type Links<'a> = &'a [(&'a str, i64, &'a str)];

/// A button start of `STICK` button 1 with a connection to each Map to Logical Device box:
/// `(id, saved control number, uid it names)`.
fn linked_profile(links: Links<'_>) -> String {
    let mut start = String::new();
    let mut library = String::new();
    for (n, (id, saved, uid)) in links.iter().enumerate() {
        start.push_str(&format!(
            "<connect id=\"{}\" to=\"{id}\"/>",
            uid_n(8000 + n)
        ));
        library.push_str(&format!(
            "<action id=\"{id}\" type=\"map-to-logical-device\">\
             <property type=\"int\"><name>logical-input-id</name><value>{saved}</value></property>\
             <property type=\"input_type\"><name>logical-input-type</name><value>button</value></property>\
             <property type=\"string\"><name>logical-input-uid</name><value>{uid}</value></property>\
             <property type=\"bool\"><name>button-inverted</name><value>False</value></property>\
             </action>"
        ));
    }
    format!(
        "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"{}\"><behavior>button</behavior>{start}</binding></input></inputs>\
         <settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings>\
         <library>{library}</library><modes><mode>Default</mode></modes></profile>",
        uid_n(7000)
    )
}

fn uid_n(n: usize) -> String {
    format!("00000000-0000-4000-8000-{:012}", n + 5000)
}

fn link_ids(world: &TestWorld) -> Vec<String> {
    world
        .run_model(|m| {
            m.document()
                .library
                .iter()
                .filter(|a| a.attribute("type") == Some("map-to-logical-device"))
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .collect()
        })
        .unwrap()
}

/// Assign Hardware through the page's step writes the control's own uid (16 S4, S134). Fails on
/// the code before the follow-up: `ModelEdits` looked the uid up in the inputs' `osc_uid`, which
/// a Logical Device control never has, so the box was written with no `logical-input-uid`.
#[test]
fn assign_hardware_through_the_page_step_writes_the_controls_uid() {
    crate::binding_pages::testkit::ensure_registry();
    let world = TestWorld::from_xml(&profile_text(&[(2, "Default", 1)]));
    *world.logical_uids.lock().unwrap() =
        vec![(InputType::JoystickButton, 2, "uid-of-logical-2".to_owned())];
    let mut layout = world.profile(STICK);
    let record = json!({
        "guid": STICK, "src_type": 3, "src_id": 5, "mode": "Default",
        "logical_type": 3, "logical_id": 2, "axis_mode": "absolute", "scale": 1.0,
        "invert": false, "op": "add",
    });
    layout
        .edit_step(
            StepPlace::LogicalDevice,
            StepKind::Wiring,
            "Assign Hardware to Button 2",
            None,
            &mut |edits| {
                edits.add_logical_link(std::slice::from_ref(&record), &CreateEnv::default())
            },
        )
        .unwrap();
    let uids: Vec<String> = world
        .run_model(|m| {
            m.document()
                .library
                .iter()
                .filter(|a| a.attribute("type") == Some("map-to-logical-device"))
                .filter_map(|a| gremlin_core::wiring::property_text(a, "logical-input-uid"))
                .collect()
        })
        .unwrap();
    assert_eq!(uids, ["uid-of-logical-2"]);
    assert_eq!(
        layout.start_count(&button(5, "Default")),
        1,
        "the start was made"
    );
    layout.undo().unwrap();
    assert!(link_ids(&world).is_empty(), "one Undo takes the link back");
}

/// Delete of a Logical Device control removes the writer boxes its uid names, and no other
/// control's, even where saved numbers disagree (the box that names uid-b2 says number 7; the
/// one that says number 2 names uid-b3). Fails before the follow-up: the match was by saved
/// type and number, so it deleted the wrong box.
#[test]
fn delete_through_the_page_step_removes_only_that_controls_writers() {
    crate::binding_pages::testkit::ensure_registry();
    let (a, b) = (uid_n(9001), uid_n(9002));
    let world = TestWorld::from_xml(&linked_profile(&[
        (a.as_str(), 7, "uid-b2"),
        (b.as_str(), 2, "uid-b3"),
    ]));
    *world.logical_uids.lock().unwrap() = vec![
        (InputType::JoystickButton, 2, "uid-b2".to_owned()),
        (InputType::JoystickButton, 3, "uid-b3".to_owned()),
    ];
    let mut layout = world.profile(STICK);
    layout
        .edit_step(
            StepPlace::LogicalDevice,
            StepKind::Wiring,
            "Delete Button 2",
            None,
            &mut |edits| edits.detach_logical_links(InputType::JoystickButton, 2),
        )
        .unwrap();
    assert_eq!(link_ids(&world), [b], "only the box naming uid-b2 went");
    // Removing one link through the page's step takes the box its uid names too.
    let record = json!({
        "guid": STICK, "src_type": 3, "src_id": 1, "mode": "Default",
        "logical_type": 3, "logical_id": 3, "op": "remove",
    });
    layout
        .edit_step(
            StepPlace::LogicalDevice,
            StepKind::Wiring,
            "Assign Hardware to Button 3",
            None,
            &mut |edits| {
                edits.remove_logical_link(std::slice::from_ref(&record), &CreateEnv::default())
            },
        )
        .unwrap();
    assert!(link_ids(&world).is_empty());
}
