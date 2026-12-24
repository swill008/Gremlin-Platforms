// SPDX-License-Identifier: GPL-3.0-only

//! Opening a version 17 profile (BINDING-FLOW stage 1, LOAD): starts, boxes and connections come
//! in as written, a connection to a missing box is left out and told once, a loop with no Wait box
//! opens, the old layout is refused, and a mode rename or delete reaches the mode tests and lanes.
//! Every test fails on the code before stage 1: it reads no `<binding>` and no `<connect>`.

use super::*;
use crate::event::UUID_KEYBOARD;
use crate::flow::xml::lane_of;
use crate::flow::FlowGraph;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

const SETTINGS: &str = "<settings><startup-mode>Last Active</startup-mode>\
                        <macro-default-delay>0.05</macro-default-delay></settings>";

/// A version 17 profile with the modes Default and Combat.
fn profile(inputs: &str, library: &str) -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs>{SETTINGS}\
         <library>{library}</library><modes><mode>Default</mode><mode>Combat</mode></modes>\
         <scripts/><devices/></profile>"
    )
}

/// A button input in `mode` with one start, `s<n>`, holding these connections.
fn button(n: u32, mode: &str, connects: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id><binding id=\"s{n}\"><behavior>button</behavior>{connects}\
         </binding></input>"
    )
}

fn a_box(id: &str, kind: &str, children: &str) -> String {
    format!("<action id=\"{id}\" type=\"{kind}\">{children}</action>")
}

fn load(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &LoadContext::default()).unwrap()
}

/// The modes of a Condition's mode test, as the saved text holds them.
fn test_modes(model: &ProfileModel, id: &str) -> Vec<String> {
    let root = parse_element(&model.xml_text()).unwrap();
    let action = root
        .child("library")
        .unwrap()
        .elements()
        .find(|a| a.attribute("id") == Some(id))
        .unwrap();
    action
        .child("condition")
        .and_then(|c| c.child("modes"))
        .map(|m| m.elements().filter_map(Element::text).collect())
        .unwrap_or_default()
}

fn mode_test(modes: &[&str]) -> String {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    format!(
        "<condition><property type=\"string\"><name>condition-type</name>\
         <value>current_mode</value></property><modes>{modes}</modes></condition>"
    )
}

/// 16 S3, S27: starts, connections, boxes, places and lanes arrive as written, and the saved text
/// is the same text again.
#[test]
fn a_version_17_profile_opens_with_its_starts_and_boxes() {
    let library = [
        a_box(
            "b1",
            "test-holder",
            "<place x=\"40\" y=\"120\"/><connect id=\"c3\" point=\"out\" to=\"b2\"/>",
        ),
        a_box("b2", "test-holder", ""),
        a_box("b3", "test-holder", "<lane mode=\"Combat\"/>"),
    ]
    .concat();
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"b1\"/>"),
        &library,
    );
    let mut model = load(&text);
    let start = &model.document().inputs[0].bindings[0];
    assert_eq!(start.id, "s3");
    assert_eq!(start.connections.len(), 1);
    assert_eq!(start.connections[0].to, "b1");
    assert_eq!(model.document().library.len(), 3);
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.reach(&["s3"]), ["b1", "b2"]);
    assert!(graph.ins("b3").is_empty());
    assert_eq!(
        lane_of(&model.document().library[2]).map(|l| l.mode),
        Some("Combat".to_owned())
    );
    let again = model.xml_text();
    assert_eq!(load(&again).xml_text(), again);
    assert!(!model.has_unsaved_changes());
}

/// 16 S27, 04 S105: a loop with no Wait box opens and never hangs; the graph lists it, so Health
/// can name its boxes and a Run leaves them out. Before stage 1 a loop failed the whole build.
#[test]
fn a_loop_without_a_wait_box_opens_and_the_graph_lists_it() {
    let library = [
        a_box(
            "a",
            "test-holder",
            "<connect id=\"c2\" point=\"out\" to=\"b\"/>",
        ),
        a_box(
            "b",
            "test-holder",
            "<connect id=\"c3\" point=\"out\" to=\"a\"/>",
        ),
        // A box nothing reaches, with its lane (a loaded box with neither is kept and named,
        // F4).
        a_box("tail", "test-holder", "<lane mode=\"Default\"/>"),
    ]
    .concat();
    let text = profile(
        &button(1, "Default", "<connect id=\"c1\" to=\"a\"/>"),
        &library,
    );
    let model = load(&text);
    assert!(
        model.load_warnings().is_empty(),
        "{:?}",
        model.load_warnings()
    );
    let graph = FlowGraph::of(model.document());
    let loops = graph.loops_without_wait();
    assert_eq!(loops.len(), 1);
    let mut boxes = loops[0].clone();
    boxes.sort();
    assert_eq!(boxes, ["a", "b"]);
}

/// 05 S67, 04 S26: a connection to a box the file doesn't have is left out in memory and told
/// once, naming the control; the profile counts as saved (the file changes only at Save).
#[test]
fn a_connection_to_a_missing_box_is_left_out_and_told_once() {
    let library = a_box("b1", "test-holder", "");
    let text = profile(
        &button(
            3,
            "Default",
            "<connect id=\"c1\" to=\"b1\"/><connect id=\"c2\" to=\"gone\"/>",
        ),
        &library,
    );
    let mut model = load(&text);
    assert_eq!(
        model.load_warnings(),
        ["1 connection to a box this profile doesn't have was left out: Button 3 (Default)."]
    );
    let connections = &model.document().inputs[0].bindings[0].connections;
    assert_eq!(connections.len(), 1);
    assert_eq!(
        (connections[0].to.as_str(), connections[0].order),
        ("b1", 1)
    );
    assert!(!model.xml_text().contains("gone"));
    assert!(!model.has_unsaved_changes());
}

/// The same for a box's own connections, and the plural; the box is named by the control that
/// reaches it.
#[test]
fn several_missing_connections_are_counted_in_the_plural() {
    let library = a_box(
        "b1",
        "test-holder",
        "<connect id=\"c2\" point=\"out\" to=\"gone1\"/><connect id=\"c3\" point=\"out\" to=\"gone2\"/>",
    );
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"b1\"/>"),
        &library,
    );
    let model = load(&text);
    assert_eq!(
        model.load_warnings(),
        ["2 connections to boxes this profile doesn't have were left out: Button 3 (Default)."]
    );
    let graph = FlowGraph::of(model.document());
    assert!(graph.outs("b1").is_empty());
}

/// RF-5 (job 61 item 1): the ids of a file are made canonical once, as it is read, so ids that
/// differ only in braces or case are one id for LOAD, the graph and Undo: the connections are
/// kept (none is "to a box this profile doesn't have"), and a step that deletes the box undoes
/// with its connections. Fails on the old code: LOAD compared raw and left both connections
/// out.
#[test]
fn ids_that_differ_only_in_braces_or_case_are_one_id() {
    const BOX: &str = "aaaaaaaa-0000-4111-8222-333344445555";
    const LANED: &str = "bbbbbbbb-0000-4111-8222-333344445555";
    const START: &str = "cccccccc-0000-4111-8222-333344445555";
    let library = [
        a_box(&BOX.to_uppercase(), "test-holder", ""),
        a_box(
            &format!("{{{LANED}}}"),
            "test-holder",
            &format!(
                "<connect id=\"c2\" point=\"out\" to=\"{{{}}}\"/>\
                 <lane mode=\"Default\" binding=\"urn:uuid:{}\"/>",
                BOX.to_uppercase(),
                START.to_uppercase()
            ),
        ),
    ]
    .concat();
    let input = button(
        3,
        "Default",
        &format!("<connect id=\"c1\" to=\"{{{BOX}}}\"/>"),
    )
    .replace(
        "binding id=\"s3\"",
        &format!("binding id=\"{{{}}}\"", START.to_uppercase()),
    );
    let mut model = load(&profile(&input, &library));
    assert!(
        model.load_warnings().is_empty(),
        "{:?}",
        model.load_warnings()
    );
    assert_eq!(ids_of(&model), [BOX, LANED]);
    let start = &model.document().inputs[0].bindings[0];
    assert_eq!(start.id, START);
    let to: Vec<&str> = start.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(to, [BOX]);
    let laned = model.document().action(LANED).unwrap();
    let lane = lane_of(laned).unwrap();
    assert_eq!(lane.binding.as_deref(), Some(START));
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.reach(&[START]), [BOX]);
    assert_eq!(graph.covered_by(&[START]), [BOX, LANED]);
    model
        .record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete", |m| {
            m.delete_action(BOX);
            Ok(())
        })
        .unwrap();
    assert!(model.document().action(BOX).is_none());
    assert!(model.document().inputs[0].bindings[0]
        .connections
        .is_empty());
    assert_eq!(model.binding_undo(), Ok(Some(UndoOutcome::Model)));
    let start = &model.document().inputs[0].bindings[0];
    assert_eq!(start.connections.len(), 1, "the start's connection is back");
    let back = crate::flow::xml::connections_of(model.document().action(LANED).unwrap());
    assert_eq!(back.len(), 1, "the lane box's connection is back");
    let opened = load(&model.xml_text());
    assert!(
        opened.load_warnings().is_empty(),
        "{:?}",
        opened.load_warnings()
    );
}

fn ids_of(model: &ProfileModel) -> Vec<&str> {
    model
        .document()
        .library
        .iter()
        .filter_map(|a| a.attribute("id"))
        .collect()
}

/// 16 S5: a box of a kind this program doesn't know is read and written back with every child, its
/// connections and place included, and the load says so once.
#[test]
fn an_unknown_box_is_kept_as_read() {
    let library = [
        a_box(
            "g",
            "gizmo",
            "<property type=\"int\"><name>x</name><value>1</value></property>\
             <place x=\"5\" y=\"6\"/><connect id=\"c2\" point=\"left\" to=\"b1\"/>",
        ),
        a_box("b1", "test-holder", ""),
    ]
    .concat();
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"g\"/>"),
        &library,
    );
    let ctx = LoadContext {
        known_action_types: Some(vec!["test-holder".into()]),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&text, None, &ctx).unwrap();
    assert_eq!(model.unknown_types(), ["gizmo"]);
    let saved = model.xml_text();
    assert_eq!(load(&saved).xml_text(), saved);
    let root = parse_element(&saved).unwrap();
    let gizmo = root
        .child("library")
        .unwrap()
        .elements()
        .find(|a| a.attribute("id") == Some("g"))
        .unwrap();
    assert!(gizmo.child("place").is_some());
    assert_eq!(
        gizmo.child("connect").and_then(|c| c.attribute("point")),
        Some("left")
    );
}

/// 16 S6, 05 S164: the load gives each box the input type the first binding that reaches it
/// brings, by the Run's own rule; a box bindings of two types reach keeps the first and the load
/// names it once for the person, with both types; a box of a kind this program doesn't have
/// passes no type on (16 S5), as in the Run. Fails on 463e249a6: the load bound no types at all
/// (`bind_behavior` had no caller), so there was no warning and no box had a type.
#[test]
fn a_box_two_input_types_reach_is_named_in_a_load_warning_and_keeps_the_first() {
    let axis = format!(
        "<input><device-id>{STICK}</device-id><input-type>axis</input-type><mode>Default</mode>\
         <input-id>1</input-id><binding id=\"s9\"><behavior>axis</behavior>\
         <connect id=\"c9\" to=\"x\"/></binding></input>"
    );
    let inputs = format!(
        "{}{axis}",
        button(
            3,
            "Default",
            "<connect id=\"c1\" to=\"x\"/><connect id=\"c2\" to=\"g\"/>"
        )
    );
    let library = [
        a_box(
            "x",
            "test-holder",
            "<property type=\"string\"><name>action-label</name><value>Fire</value></property>",
        ),
        a_box(
            "g",
            "gizmo",
            "<connect id=\"c3\" point=\"out\" to=\"past\"/>",
        ),
        a_box("past", "test-holder", ""),
    ]
    .concat();
    let ctx = LoadContext {
        known_action_types: Some(vec!["test-holder".into()]),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&profile(&inputs, &library), None, &ctx).unwrap();
    let clashes: Vec<&String> = model
        .load_warnings()
        .iter()
        .filter(|w| w.contains("is used by inputs of different types"))
        .collect();
    assert_eq!(clashes.len(), 1, "{:?}", model.load_warnings());
    assert!(
        clashes[0]
            .starts_with("Action 'Fire' is used by inputs of different types (button and axis)")
            && clashes[0].contains("axis 1")
            && clashes[0].ends_with("it keeps working as button."),
        "{}",
        clashes[0]
    );
    assert_eq!(model.behavior_of("x"), Some(InputType::JoystickButton));
    assert_eq!(model.behavior_of("s9"), Some(InputType::JoystickAxis));
    assert_eq!(model.behavior_of("g"), Some(InputType::JoystickButton));
    assert_eq!(
        model.behavior_of("past"),
        None,
        "nothing passes the unknown box"
    );
}

/// 16 S6; 05 S164 (N1): the load warning names the other input's device by the name the profile
/// keeps for it, with the input and its mode, as the Run's log does; never by its GUID. Fails on
/// the old code: the place was "11111111-...: axis 1".
#[test]
fn the_type_warning_names_the_device_by_its_name() {
    let axis = format!(
        "<input><device-id>{STICK}</device-id><input-type>axis</input-type><mode>Default</mode>\
         <input-id>1</input-id><binding id=\"s9\"><behavior>axis</behavior>\
         <connect id=\"c9\" to=\"x\"/></binding></input>"
    );
    let inputs = format!(
        "{}{axis}",
        button(3, "Default", "<connect id=\"c1\" to=\"x\"/>")
    );
    let devices = format!(
        "<devices><device><device-id>{STICK}</device-id><device-name>T.16000M</device-name>\
         </device></devices>"
    );
    let text = profile(&inputs, &a_box("x", "test-holder", "")).replace("<devices/>", &devices);
    let model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    let clash = model
        .load_warnings()
        .iter()
        .find(|w| w.contains("is used by inputs of different types"))
        .unwrap_or_else(|| panic!("{:?}", model.load_warnings()));
    assert!(
        clash.contains("at T.16000M axis 1 (Default) it keeps working as button."),
        "{clash}"
    );
    assert!(!clash.contains(STICK), "{clash}");
}

/// 16 S6; 05 S164 (CHECK-B2-MODEL should-fix 1): the load warning names an input in the Run's
/// own words (`wiring::describe_input`): a key as `(scan, extended)`, and a device the profile
/// keeps no name for by its GUID as the Run writes it (lower case, no braces). Fails on the old
/// code: the load had a format of its own, "Keyboard key 284 (Default)" and the GUID as stored.
#[test]
fn the_type_warning_names_an_input_as_the_runs_line_does() {
    let axis = |device: &str, n: u32, start: &str, to: &str| {
        format!(
            "<input><device-id>{device}</device-id><input-type>axis</input-type>\
             <mode>Default</mode><input-id>{n}</input-id><binding id=\"{start}\">\
             <behavior>axis</behavior><connect id=\"c{start}\" to=\"{to}\"/></binding></input>"
        )
    };
    // An extended key (stored 284) after an axis into x; an axis of a device with no name,
    // stored in braces and upper case, after a button into y.
    let key = format!(
        "<input><device-id>{UUID_KEYBOARD}</device-id><input-type>key</input-type>\
         <mode>Default</mode><input-id>284</input-id><binding id=\"k1\">\
         <behavior>button</behavior><connect id=\"ck1\" to=\"x\"/></binding></input>"
    );
    let unnamed = "{AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA}";
    let inputs = format!(
        "{}{key}{}{}",
        axis(STICK, 1, "a1", "x"),
        button(3, "Default", "<connect id=\"c3\" to=\"y\"/>"),
        axis(unnamed, 2, "a2", "y"),
    );
    let devices = format!(
        "<devices><device><device-id>{UUID_KEYBOARD}</device-id><device-name>Keyboard\
         </device-name></device></devices>"
    );
    let library = format!(
        "{}{}",
        a_box("x", "test-holder", ""),
        a_box("y", "test-holder", "")
    );
    let text = profile(&inputs, &library).replace("<devices/>", &devices);
    let model = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    let clashes: Vec<&String> = model
        .load_warnings()
        .iter()
        .filter(|w| w.contains("is used by inputs of different types"))
        .collect();
    assert_eq!(clashes.len(), 2, "{:?}", model.load_warnings());
    assert!(
        clashes
            .iter()
            .any(|w| w.contains("at Keyboard key (28, True) (Default) it keeps working as axis.")),
        "{clashes:?}"
    );
    assert!(
        clashes.iter().any(|w| w.contains(
            "at aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa axis 2 (Default) it keeps working as button."
        )),
        "{clashes:?}"
    );
}

/// 04 S14, S68: Save writes the boxes a start or a lane reaches; a box the file holds that nothing
/// reaches and no lane holds is kept too, in the first mode's lane, and the load names it (F4,
/// post-C batch 1: was left out of the save with no word).
#[test]
fn the_file_gets_the_boxes_a_start_or_a_lane_reaches() {
    let library = [
        a_box("b1", "test-holder", ""),
        a_box("held", "test-holder", "<lane mode=\"Default\"/>"),
        a_box("loose", "test-holder", ""),
    ]
    .concat();
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"b1\"/>"),
        &library,
    );
    let model = load(&text);
    let saved = model.xml_text();
    assert!(saved.contains("id=\"b1\"") && saved.contains("id=\"held\""));
    assert!(saved.contains("id=\"loose\""), "{saved}");
    assert_eq!(
        lane_of(model.document().action("loose").unwrap())
            .unwrap()
            .mode,
        "Default"
    );
    assert_eq!(
        model.load_warnings(),
        ["1 box that nothing reaches was kept: test-holder."]
    );
}

/// 04 S25, 16 S303: the old layout is refused with its own error, by number and by shape, and
/// what is open stays as it was.
#[test]
fn an_old_layout_file_is_refused_and_the_open_profile_stays() {
    let open = load(&profile(&button(3, "Default", ""), ""));
    let before = open.xml_text();
    let old_16 = "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode>\
                  <macro-default-delay>0.05</macro-default-delay></settings><modes>\
                  <mode>Default</mode></modes></profile>";
    // A version 17 file that still holds an old list is the old layout too (by shape).
    let shaped = profile(
        "<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>1</input-id><action-configuration><root-action>r</root-action>\
         <behavior>button</behavior></action-configuration></input>",
        "",
    );
    for text in [old_16.to_owned(), shaped] {
        let error = ProfileModel::load(&text, None, &LoadContext::default()).unwrap_err();
        assert!(error.is_old_layout(), "{error:?}");
        assert_eq!(
            error.to_string(),
            "This file uses the old layout. Update it to open it."
        );
        let failed = ProfileModel::load_python(&text, None, &LoadContext::default()).unwrap_err();
        assert!(failed.is_old_layout(), "{failed:?}");
    }
    let other = old_16.replace("version=\"16\"", "version=\"18\"");
    let error = ProfileModel::load(&other, None, &LoadContext::default()).unwrap_err();
    assert!(!error.is_old_layout());
    assert_eq!(
        error.to_string(),
        "This profile is of version 18; only version 17 can be read."
    );
    assert_eq!(open.xml_text(), before);
}

/// A kept copy (an Undo step's snapshot) in the old layout is named by its shape, never read as a
/// copy with no bindings; one that names a box it doesn't hold can't be read.
#[test]
fn a_kept_copy_in_the_old_layout_or_with_a_missing_box_is_refused() {
    let old = InputSnapshot {
        input: format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default\
             </mode><input-id>1</input-id><action-configuration><root-action>r</root-action>\
             <behavior>button</behavior></action-configuration></input>"
        ),
        actions: vec!["<action id=\"r\" type=\"root\"/>".into()],
    };
    assert!(check_snapshot(&old).unwrap_err().is_old_layout());
    let dangling = InputSnapshot {
        input: button(1, "Default", "<connect id=\"c1\" to=\"nobody\"/>"),
        actions: Vec::new(),
    };
    let message = check_snapshot(&dangling).unwrap_err().to_string();
    assert!(
        message.contains("links to an invalid library item nobody"),
        "{message}"
    );
    let whole = InputSnapshot {
        input: button(1, "Default", "<connect id=\"c1\" to=\"b1\"/>"),
        actions: vec![a_box("b1", "test-holder", "")],
    };
    let (library, input) = check_snapshot(&whole).unwrap();
    assert_eq!(library.len(), 1);
    assert_eq!(input.bindings[0].connections[0].to, "b1");
}

/// 16 S293, 04 S25: opening a version 17 profile doesn't mark it changed, not even one that holds
/// places and a lane.
#[test]
fn opening_a_version_17_profile_does_not_mark_it_changed() {
    let library = [
        a_box("b1", "test-holder", "<place x=\"1\" y=\"2\"/>"),
        a_box("held", "test-holder", "<lane mode=\"Default\"/>"),
    ]
    .concat();
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"b1\"/>"),
        &library,
    );
    let mut model = load(&text);
    assert_eq!(model.own_edit_count(), 0);
    assert!(!model.has_unsaved_changes());
    assert!(!model.looks_unsaved());
}

/// 04 S44, 16 S44: a mode rename reaches the Condition's mode test and the lane, and a delete
/// takes the mode out of the test, takes the boxes of its lane, and Undo Delete brings them back.
#[test]
fn a_mode_rename_and_delete_reach_the_mode_tests_and_lanes() {
    let library = [
        a_box("cond", "condition", &mode_test(&["Default", "Combat"])),
        a_box("held", "test-holder", "<lane mode=\"Combat\"/>"),
    ]
    .concat();
    let text = profile(
        &button(3, "Default", "<connect id=\"c1\" to=\"cond\"/>"),
        &library,
    );
    let mut model = load(&text);
    model.rename_mode("Combat", "Air").unwrap();
    assert_eq!(test_modes(&model, "cond"), ["Default", "Air"]);
    let held = model.document().action("held").unwrap();
    assert_eq!(lane_of(held).map(|l| l.mode), Some("Air".to_owned()));

    let memo = model.delete_mode("Air").unwrap();
    assert_eq!(test_modes(&model, "cond"), ["Default"]);
    assert!(
        model.document().action("held").is_none(),
        "the lane's box goes with its mode"
    );
    model.restore_mode(&memo).unwrap();
    assert_eq!(test_modes(&model, "cond"), ["Default", "Air"]);
    assert!(model.document().action("held").is_some());
}

/// 04 S46, GL-027: Undo of Delete Mode puts back every box the delete took, each box as it was
/// and in its place, with the mode's lane box first in the library, a box reached only from that
/// lane box, and a box of one of the mode's inputs.
#[test]
fn undo_of_delete_mode_puts_back_every_box_it_took_in_its_place() {
    let library = [
        a_box(
            "held",
            "test-holder",
            "<lane mode=\"Combat\"/><connect id=\"k1\" point=\"out\" to=\"after\"/>",
        ),
        a_box("cond", "condition", &mode_test(&["Default", "Combat"])),
        a_box("own", "test-holder", ""),
        a_box("after", "test-holder", ""),
    ]
    .concat();
    let inputs = [
        button(3, "Default", "<connect id=\"c1\" to=\"cond\"/>"),
        button(4, "Combat", "<connect id=\"c2\" to=\"own\"/>"),
    ]
    .concat();
    let mut model = load(&profile(&inputs, &library));
    let before = model.document().library.clone();

    let memo = model.delete_mode("Combat").unwrap();
    let left: Vec<&str> = model
        .document()
        .library
        .iter()
        .filter_map(|a| a.attribute("id"))
        .collect();
    assert_eq!(left, ["cond"], "the lane's boxes and the input's box go");
    assert_eq!(test_modes(&model, "cond"), ["Default"]);

    model.restore_mode(&memo).unwrap();
    assert_eq!(
        model.document().library,
        before,
        "each box once, as it was, in its place"
    );
    assert_eq!(test_modes(&model, "cond"), ["Default", "Combat"]);
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.reach(&["held"]), ["held", "after"]);
    assert_eq!(graph.reach(&["s4"]), ["own"]);
}

/// 04 S44: a mode renamed while a box's settings dialog is open: the dialog's settings follow the
/// new name, and its OK goes through and writes the new name; Undo of the rename does the same
/// the other way. (16 S87 refuses OK after an edit from Manage Modes; a rename is the exception,
/// which S87 doesn't say yet.)
#[test]
fn an_open_settings_dialog_follows_a_mode_rename_and_its_ok_goes_through() {
    let library = a_box("cond", "condition", &mode_test(&["Default", "Combat"]));
    let text = profile(
        &button(3, "Combat", "<connect id=\"c1\" to=\"cond\"/>"),
        &library,
    );
    let mut model = load(&text);
    let shown = |model: &ProfileModel, draft| {
        actions::et_tostring(model.draft_settings(draft).expect("the dialog is open"))
    };
    let labelled = |model: &ProfileModel, draft, label: &str| {
        let mut settings = model.draft_settings(draft).unwrap().clone();
        settings.children.push(Node::Element(actions::property(
            "string",
            "action-label",
            label,
        )));
        settings
    };

    let draft = model.open_box_draft("cond").unwrap();
    let memo = model.rename_mode("Combat", "Air").unwrap();
    let settings = shown(&model, draft);
    assert!(
        settings.contains("<mode>Air</mode>") && !settings.contains("Combat"),
        "{settings}"
    );
    let edited = labelled(&model, draft, "Fire");
    model.set_draft_settings(draft, edited);
    assert_eq!(model.commit_box_draft(draft), Ok(true));
    assert_eq!(test_modes(&model, "cond"), ["Default", "Air"]);

    let again = model.open_box_draft("cond").unwrap();
    model.undo_rename(&memo).unwrap();
    let settings = shown(&model, again);
    assert!(
        settings.contains("<mode>Combat</mode>") && !settings.contains("Air"),
        "{settings}"
    );
    let edited = labelled(&model, again, "Fire again");
    model.set_draft_settings(again, edited);
    assert_eq!(model.commit_box_draft(again), Ok(true));
    assert_eq!(test_modes(&model, "cond"), ["Default", "Combat"]);
}

/// 04 S44: an open settings dialog follows the Undo of a mode rename as its box does: a Change
/// Mode target that named the old name gets it back, one that already named the new name before
/// the rename keeps it, and OK then writes what the box holds. Fails on 463e249a6: the Undo
/// renamed the new name back in every open dialog, so `cm2`'s dialog said Combat while its box
/// was put back to Air, and OK wrote Combat over it.
#[test]
fn an_open_settings_dialog_follows_the_undo_of_a_mode_rename() {
    let change = |id: &str, target: &str| {
        a_box(
            id,
            "change-mode",
            &format!(
                "<property type=\"string\"><name>change-type</name><value>Switch</value>\
                 </property><target-mode><property type=\"string\"><name>name</name>\
                 <value>{target}</value></property></target-mode>"
            ),
        )
    };
    let library = [change("cm1", "Combat"), change("cm2", "Air")].concat();
    // Two controls, so OK in one dialog leaves the other's inputs as they were (16 S87).
    let inputs = [
        button(3, "Default", "<connect id=\"c1\" to=\"cm1\"/>"),
        button(4, "Default", "<connect id=\"c2\" to=\"cm2\"/>"),
    ]
    .concat();
    let mut model = load(&profile(&inputs, &library));
    let names = |text: &str| -> (bool, bool) {
        (
            text.contains("<value>Combat</value>"),
            text.contains("<value>Air</value>"),
        )
    };
    let shown = |model: &ProfileModel, draft| {
        names(&actions::et_tostring(
            model.draft_settings(draft).expect("the dialog is open"),
        ))
    };
    let saved = |model: &ProfileModel, id: &str| {
        names(&actions::et_tostring(model.document().action(id).unwrap()))
    };
    let (combat, air) = ((true, false), (false, true));

    let d1 = model.open_box_draft("cm1").unwrap();
    let d2 = model.open_box_draft("cm2").unwrap();
    let memo = model.rename_mode("Combat", "Air").unwrap();
    assert_eq!((shown(&model, d1), shown(&model, d2)), (air, air));
    model.undo_rename(&memo).unwrap();
    assert_eq!(saved(&model, "cm2"), air, "the box is put back as it was");
    assert_eq!(shown(&model, d1), combat);
    assert_eq!(shown(&model, d2), air, "the dialog follows its box");
    for (draft, label) in [(d1, "One"), (d2, "Two")] {
        let mut settings = model.draft_settings(draft).unwrap().clone();
        settings.children.push(Node::Element(actions::property(
            "string",
            "action-label",
            label,
        )));
        model.set_draft_settings(draft, settings);
        assert_eq!(model.commit_box_draft(draft), Ok(true), "{label}");
    }
    assert_eq!(saved(&model, "cm1"), combat);
    assert_eq!(saved(&model, "cm2"), air);
}

/// 16 S91, 04 S44: the steps of the one Undo list follow a renamed mode and go with a deleted one.
/// After the rename the step still plays: a step that was not renamed would find its box changed
/// since and be refused.
#[test]
fn the_binding_steps_follow_a_mode_rename_and_go_with_a_delete() {
    let library = a_box("b1", "test-holder", "<lane mode=\"Combat\"/>");
    let mut model = load(&profile(&button(3, "Combat", ""), &library));
    model
        .record_step(StepPlace::FlowEditor, StepKind::Wiring, "Edit", |m| {
            m.doc.library[0].set_attribute("gain", "2");
            Ok(())
        })
        .unwrap();
    assert!(model.can_binding_undo());
    model.rename_mode("Combat", "Air").unwrap();
    assert_eq!(model.binding_undo(), Ok(Some(UndoOutcome::Model)));
    let b1 = model.document().action("b1").unwrap();
    assert_eq!(b1.attribute("gain"), None, "the edit is taken back");
    assert_eq!(
        lane_of(b1).map(|l| l.mode),
        Some("Air".to_owned()),
        "under the new name"
    );
    assert_eq!(model.binding_redo(), Ok(Some(UndoOutcome::Model)));
    let b1 = model.document().action("b1").unwrap();
    assert_eq!(b1.attribute("gain"), Some("2"));
    assert_eq!(lane_of(b1).map(|l| l.mode), Some("Air".to_owned()));
    model.delete_mode("Air").unwrap();
    assert!(!model.can_binding_undo(), "the step named the deleted mode");
    assert!(!model.can_binding_redo());
}

/// 16 S16: the shown name of a kind comes from the registry, not from a rule's own registration.
#[test]
fn a_kind_s_name_comes_from_the_registry() {
    let rules = ActionRules::new();
    assert_eq!(rules.name_of("tempo"), Some("Tempo"));
    assert_eq!(rules.name_of("not-a-kind"), None);
}

/// 16 S3, 05 S64: connections with their numbered order, places and settings survive a save and a
/// load for every input type, and the order of the connections on one point stays the file's.
#[test]
fn connections_places_and_order_survive_save_and_load_for_every_input_type() {
    let input = |kind: &str, n: u32, behavior: &str, extra: &str| {
        format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{n}</input-id><binding id=\"s{n}\">\
             <behavior>{behavior}</behavior>{extra}<place x=\"{n}\" y=\"{n}\"/>\
             <connect id=\"k{n}a\" to=\"b3\"/><connect id=\"k{n}b\" to=\"b1\"/>\
             <connect id=\"k{n}c\" to=\"b2\"/></binding></input>"
        )
    };
    let inputs = [
        input("button", 1, "button", ""),
        input("key", 2, "button", ""),
        input(
            "axis",
            3,
            "button",
            "<virtual-button><lower-limit>-0.1</lower-limit><upper-limit>0.1</upper-limit>\
             <axis-button-direction>anywhere</axis-button-direction></virtual-button>",
        ),
        input("hat", 4, "button", "<virtual-button/>"),
    ]
    .concat();
    let library = [
        a_box("b1", "test-holder", "<place x=\"220\" y=\"120\"/>"),
        a_box("b2", "test-holder", ""),
        a_box("b3", "test-holder", ""),
    ]
    .concat();
    let first = load(&profile(&inputs, &library));
    let again = load(&first.xml_text());
    assert_eq!(again.document().inputs, first.document().inputs);
    assert_eq!(again.document().library, first.document().library);
    for input in &first.document().inputs {
        let order: Vec<&str> = input.bindings[0]
            .connections
            .iter()
            .map(|c| c.to.as_str())
            .collect();
        assert_eq!(order, ["b3", "b1", "b2"], "{}", input.input_type);
        assert!(input.bindings[0].place.is_some());
    }
}

const SPELLED_BOX: &str = "aaaaaaaa-0000-4111-8222-333344445555";
const SPELLED_START: &str = "cccccccc-0000-4111-8222-333344445555";

/// A kept copy or Device Pack snapshot of Button 7 whose ids are written three ways: the start's id
/// in braces and upper case, the connection's `to` as `urn:uuid:`, the box's id in braces.
fn spelled_snapshot() -> InputSnapshot {
    let input = button(
        7,
        "Default",
        &format!(
            "<connect id=\"c7\" to=\"urn:uuid:{}\"/>",
            SPELLED_BOX.to_uppercase()
        ),
    )
    .replace(
        "binding id=\"s7\"",
        &format!("binding id=\"{{{}}}\"", SPELLED_START.to_uppercase()),
    );
    let input = input
        .split_once("<input>")
        .map(|(_, rest)| {
            format!(
                "<input>{}",
                rest.split_once("</inputs>").map_or(rest, |p| p.0)
            )
        })
        .unwrap();
    InputSnapshot {
        input,
        actions: vec![a_box(&format!("{{{SPELLED_BOX}}}"), "test-holder", "")],
    }
}

fn assert_spelled_ids_are_one(model: &ProfileModel) {
    assert_eq!(ids_of(model), [SPELLED_BOX]);
    let key = InputKey::new(STICK, InputType::JoystickButton, 7, "Default");
    let start = &model.input(&key).unwrap().bindings[0];
    assert_eq!(start.id, SPELLED_START);
    let to: Vec<&str> = start.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(to, [SPELLED_BOX]);
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.reach(&[SPELLED_START]), [SPELLED_BOX]);
}

/// RF-5 on a kept copy (job 61 follow-up): `put_input` reads the copy through `parse_input`, which
/// takes ids as written, so a copy with braced, upper-case or `urn:uuid:` ids put back is one id
/// with the box it names. Fails on the old code: the box kept its braces, the start its upper case.
#[test]
fn a_kept_copy_with_braced_upper_case_or_urn_ids_loads_as_one_id() {
    let mut model = load(&profile("", ""));
    let key = InputKey::new(STICK, InputType::JoystickButton, 7, "Default");
    model
        .put_input(&key, Some(&spelled_snapshot()), false)
        .unwrap();
    assert_spelled_ids_are_one(&model);
}

/// RF-5 on a Device Pack snapshot: `add_inputs` takes the blocks as written. Fails on the old
/// code the same way.
#[test]
fn a_device_pack_snapshot_with_braced_upper_case_or_urn_ids_loads_as_one_id() {
    let mut model = load(&profile("", ""));
    let snap = spelled_snapshot();
    model
        .add_inputs(STICK, &[snap.input], &snap.actions, &HashSet::new())
        .unwrap();
    assert_spelled_ids_are_one(&model);
}

/// RF-5 with `remap` (Device Pack apply, Library copy, control API import): the same snapshot added
/// to a profile that has it, written with braces, upper case, `urn:uuid:` or no hyphens, gets new
/// ids for the box, the start and the connection, and the box already there stays. Fails on the
/// old code: a hyphenless id was not remapped, became the existing id, and replaced that box.
fn assert_remap_keeps_existing(box_id: &str, start_id: &str, to: &str) {
    let existing = a_box(SPELLED_BOX, "test-holder", "");
    let first = button(
        7,
        "Default",
        &format!("<connect id=\"c7\" to=\"{SPELLED_BOX}\"/>"),
    )
    .replace(
        "binding id=\"s7\"",
        &format!("binding id=\"{SPELLED_START}\""),
    );
    let mut model = load(&profile(&first, &existing));
    let kept = model.document().library[0].clone();
    let snap = spelled_snapshot();
    let input = snap
        .input
        .replace("<input-id>7</input-id>", "<input-id>8</input-id>")
        .replace(&format!("{{{}}}", SPELLED_START.to_uppercase()), start_id)
        .replace(&format!("urn:uuid:{}", SPELLED_BOX.to_uppercase()), to);
    assert!(input.contains(&format!("binding id=\"{start_id}\"")));
    assert!(input.contains(&format!("to=\"{to}\"")));
    let actions = [a_box(box_id, "test-holder", "")];
    let keys = model
        .add_inputs(STICK, &[input], &actions, &HashSet::new())
        .unwrap()
        .keys;
    assert_eq!(keys.len(), 1);
    assert_eq!(model.document().library.len(), 2, "the existing box stays");
    assert_eq!(model.document().library[0], kept);
    let key = InputKey::new(STICK, InputType::JoystickButton, 8, "Default");
    let start = &model.input(&key).unwrap().bindings[0];
    assert_ne!(start.id, SPELLED_START);
    let new_box = model.document().library[1]
        .attribute("id")
        .unwrap()
        .to_owned();
    assert_ne!(new_box, SPELLED_BOX);
    assert_eq!(start.connections[0].to, new_box);
    // Input 7's connection is `c7` too: input 8's gets its own.
    assert_ne!(start.connections[0].id, "c7");
}

#[test]
fn a_remapped_add_of_hyphenless_ids_leaves_the_existing_box_and_start() {
    let bare = SPELLED_BOX.replace('-', "");
    let start = SPELLED_START.replace('-', "");
    assert_remap_keeps_existing(&bare, &start, &bare);
}

#[test]
fn a_remapped_add_of_braced_and_urn_ids_leaves_the_existing_box_and_start() {
    let braced = format!("{{{}}}", SPELLED_BOX.to_uppercase());
    let start = format!("{{{}}}", SPELLED_START.to_uppercase());
    let urn = format!("urn:uuid:{}", SPELLED_BOX.to_uppercase());
    assert_remap_keeps_existing(&braced, &start, &urn);
}

/// An id that is no UUID and is already taken gets a fresh one too, so the box there is not dropped.
#[test]
fn a_remapped_add_of_a_taken_plain_id_gets_a_fresh_id() {
    assert_taken_id_gets_a_fresh_one("plain", "test-holder");
}

/// `text` written as an XML attribute value.
fn attr(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// RF-5 with `remap`: the box `id` (as read, any form) is in the profile, reached by input 7; the
/// same id added again, on input 8's box of kind `kind` and its connection, gets a fresh one. The
/// box there stays as it was and input 7 still reaches it; only ids change, so the kind stays.
fn assert_taken_id_gets_a_fresh_one(id: &str, kind: &str) {
    let existing = a_box(&attr(id), "test-holder", "");
    let first = button(
        7,
        "Default",
        &format!("<connect id=\"c7\" to=\"{}\"/>", attr(id)),
    );
    let mut model = load(&profile(&first, &existing));
    let kept = model.document().library[0].clone();
    assert_eq!(kept.attribute("id"), Some(id));
    let input = button(
        8,
        "Default",
        &format!("<connect id=\"c8\" to=\"{}\"/>", attr(id)),
    );
    model
        .add_inputs(
            STICK,
            &[input],
            &[a_box(&attr(id), kind, "")],
            &HashSet::new(),
        )
        .unwrap();
    let to_of = |n| {
        let key = InputKey::new(STICK, InputType::JoystickButton, n, "Default");
        model.input(&key).unwrap().bindings[0].connections[0]
            .to
            .clone()
    };
    let library = &model.document().library;
    assert_eq!(library.len(), 2, "the existing box stays");
    assert_eq!(library[0], kept);
    assert_eq!(to_of(7), id);
    let fresh = to_of(8);
    assert_ne!(fresh, id);
    assert_eq!(library[1].attribute("id"), Some(fresh.as_str()));
    assert_eq!(library[1].attribute("type"), Some(kind), "only ids change");
}

/// An id that holds a UUID but is not one is a plain id: taken, it gets a fresh one.
#[test]
fn a_remapped_add_of_a_taken_id_with_a_uuid_in_it_gets_a_fresh_id() {
    assert_taken_id_gets_a_fresh_one(&format!("{SPELLED_BOX}-copy"), "test-holder");
}

/// A taken plain id with characters XML escapes (`&`, `"`, `<`) gets a fresh one too.
#[test]
fn a_remapped_add_of_a_taken_id_with_xml_escaped_characters_gets_a_fresh_id() {
    assert_taken_id_gets_a_fresh_one("fire&\"go\"<1", "test-holder");
}

/// A taken plain id written the same as another attribute (the box's kind) changes only as an id.
#[test]
fn a_remapped_add_of_a_taken_id_leaves_an_attribute_written_the_same() {
    assert_taken_id_gets_a_fresh_one("remap", "remap");
}

/// A taken connection id gets a fresh one: input 8's connection is its own, so disconnecting it
/// leaves input 7's as it was (an edit acts on the first connection with the id).
#[test]
fn a_remapped_add_of_a_taken_connection_id_gets_its_own_id() {
    let first = button(7, "Default", "<connect id=\"c7\" to=\"b7\"/>");
    let mut model = load(&profile(&first, &a_box("b7", "test-holder", "")));
    let input = button(8, "Default", "<connect id=\"c7\" to=\"b8\"/>");
    model
        .add_inputs(
            STICK,
            &[input],
            &[a_box("b8", "test-holder", "")],
            &HashSet::new(),
        )
        .unwrap();
    let key = |n| InputKey::new(STICK, InputType::JoystickButton, n, "Default");
    let added = model.input(&key(8)).unwrap().bindings[0].connections[0].clone();
    assert_ne!(added.id, "c7");
    assert_eq!(added.to, "b8");
    model.disconnect(&added.id).unwrap();
    assert!(model.input(&key(8)).unwrap().bindings[0]
        .connections
        .is_empty());
    let kept = &model.input(&key(7)).unwrap().bindings[0].connections;
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].id.as_str(), kept[0].to.as_str()), ("c7", "b7"));
}

/// The profile with input 7's start `s7` linked by `c7` to box `b7`, and the start of input 8.
fn seven_and_eight() -> (ProfileModel, String) {
    let one = button(7, "Default", "<connect id=\"c7\" to=\"b7\"/>");
    let model = load(&profile(&one, &a_box("b7", "test-holder", "")));
    let key = InputKey::new(STICK, InputType::JoystickButton, 7, "Default");
    let start = model.input(&key).unwrap().bindings[0].id.clone();
    (model, start)
}

fn key_of_button(n: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, "Default")
}

/// Nit 5 (job 61 follow-up 4): a taken plain start id gets a fresh one, input 7 keeps its own, and
/// the move is returned. Old code: passes (round 2 fixed it); kept as the case's guard.
#[test]
fn a_remapped_add_of_a_taken_plain_start_id_gets_a_fresh_id() {
    let (mut model, kept) = seven_and_eight();
    assert_eq!(kept, "s7");
    let input = button(8, "Default", "<connect id=\"c8\" to=\"b8\"/>")
        .replace("binding id=\"s8\"", "binding id=\"s7\"");
    let added = model
        .add_inputs(
            STICK,
            &[input],
            &[a_box("b8", "test-holder", "")],
            &HashSet::new(),
        )
        .unwrap();
    let eight = &model.input(&key_of_button(8)).unwrap().bindings[0];
    assert_ne!(eight.id, "s7");
    assert_eq!(model.input(&key_of_button(7)).unwrap().bindings[0].id, "s7");
    assert_eq!(added.moved, [("s7".to_owned(), eight.id.clone())]);
}

/// Nit 5: ids that differ only in case are one id (RF-5): the profile's box `fire` stays, the added
/// `FIRE` gets a fresh id and input 8 follows it. Old code: passes (taken was compared without
/// case); kept as the case's guard.
#[test]
fn a_remapped_add_of_an_id_differing_only_in_case_gets_a_fresh_id() {
    let one = button(7, "Default", "<connect id=\"c7\" to=\"fire\"/>");
    let mut model = load(&profile(&one, &a_box("fire", "test-holder", "")));
    let kept = model.document().library[0].clone();
    let input = button(8, "Default", "<connect id=\"c8\" to=\"FIRE\"/>");
    let added = model
        .add_inputs(
            STICK,
            &[input],
            &[a_box("FIRE", "test-holder", "")],
            &HashSet::new(),
        )
        .unwrap();
    let library = &model.document().library;
    assert_eq!(library.len(), 2, "the existing box stays");
    assert_eq!(library[0], kept);
    let to = &model.input(&key_of_button(8)).unwrap().bindings[0].connections[0].to;
    assert!(!to.eq_ignore_ascii_case("fire"), "{to}");
    assert_eq!(library[1].attribute("id"), Some(to.as_str()));
    assert_eq!(added.moved, [("FIRE".to_owned(), to.clone())]);
}

/// Nit 1: a block whose root is not `<action>` is refused, and nothing changes (only an `<action>`
/// has its ids read). Fails on the old code: the `<box>` with the taken id `b7` was added as it
/// was and the box `b7` here was dropped.
#[test]
fn an_added_block_that_is_not_an_action_is_refused() {
    let (mut model, _) = seven_and_eight();
    let before = model.xml_text();
    let input = button(8, "Default", "<connect id=\"c8\" to=\"b7\"/>");
    let bad = model.add_inputs(
        STICK,
        &[input],
        &["<box id=\"b7\" type=\"test-holder\"/>".to_owned()],
        &HashSet::new(),
    );
    assert_eq!(
        bad.unwrap_err().to_string(),
        "Incomplete library action specification"
    );
    assert_eq!(model.xml_text(), before);
}

/// A shared box (a Device Pack's, 08 S69) keeps its id: input 8 links to `b7` as it is, while its
/// connection id, taken by input 7's, gets a fresh one, and the move is returned. A shared id that
/// isn't a box here, or that comes as a block, is refused and nothing changes.
#[test]
fn a_shared_box_keeps_its_id_and_the_other_taken_ids_move() {
    let (mut model, _) = seven_and_eight();
    let shared = HashSet::from(["B7".to_owned()]);
    let input = button(8, "Default", "<connect id=\"c7\" to=\"b7\"/>");
    let before = model.xml_text();
    let missing = HashSet::from(["b9".to_owned()]);
    assert!(model
        .add_inputs(STICK, std::slice::from_ref(&input), &[], &missing)
        .is_err());
    let as_block = [a_box("b7", "test-holder", "")];
    assert!(model
        .add_inputs(STICK, std::slice::from_ref(&input), &as_block, &shared)
        .is_err());
    assert_eq!(model.xml_text(), before);
    let added = model.add_inputs(STICK, &[input], &[], &shared).unwrap();
    assert_eq!(model.document().library.len(), 1);
    let eight = &model.input(&key_of_button(8)).unwrap().bindings[0].connections[0];
    assert_eq!(eight.to, "b7");
    assert_ne!(eight.id, "c7");
    assert_eq!(added.moved, [("c7".to_owned(), eight.id.clone())]);
}
