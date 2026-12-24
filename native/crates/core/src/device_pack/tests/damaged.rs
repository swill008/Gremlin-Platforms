// SPDX-License-Identifier: GPL-3.0-only

//! The damaged-file study's device file faults (findings/q3b-damaged-files.md P1, the JSON
//! nesting limit, the picture's reason, `btn:N` names), each from its smallest file
//! (testdata/q3b_p*.gmap).
use super::*;

const P0: &[u8] = include_bytes!("../testdata/q3b_p0_one_box_control.gmap");
const P1: &[u8] = include_bytes!("../testdata/q3b_p1_two_boxes_one_id.gmap");

/// The study's file imported as Right stick, its Default mode, into an empty profile.
fn import(file: &[u8], profile: &mut ProfileModel) -> ApplyOutcome {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    imp.apply_zip(
        file,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(profile),
        false,
        RIGHT,
    )
}

/// The vJoy numbers of the profile's Map to vJoy boxes, in library order, with whether a lane
/// holds each (a box nothing reaches).
fn vjoy_boxes(profile: &ProfileModel) -> Vec<(String, bool)> {
    profile
        .library()
        .iter()
        .filter(|a| a.attribute("type") == Some("map-to-vjoy"))
        .map(|a| {
            let number = a
                .elements()
                .find(|p| {
                    p.child("name").and_then(Element::text).as_deref() == Some("vjoy-device-id")
                })
                .and_then(|p| p.child("value"))
                .and_then(Element::text)
                .unwrap_or_default();
            (number, a.child("lane").is_some())
        })
        .collect()
}

/// P1 (the lead: "the same fresh-id rule as W1, and the import report names the box it kept
/// ('2 actions from the file; 1 had the same id as another and was given a new one:
/// <name>')"): two boxes with one id in the file are both imported; the first keeps the id (the
/// binding reaches it), the second gets a new one and is kept as a box nothing reaches, in the
/// mode's lane, and the report names it. Old code: the second replaced the first and nothing
/// said so.
#[test]
fn two_boxes_with_one_id_are_both_imported_and_the_report_names_the_one_given_a_new_id() {
    let mut profile = empty_profile();
    let out = import(P1, &mut profile);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report.contains(
            "1 of the 2 actions from the file had the same id as another, so it was given a new \
             one: Map to vJoy."
        ),
        "{}",
        out.report
    );
    assert_eq!(
        vjoy_boxes(&profile),
        [("2".to_owned(), false), ("3".to_owned(), true)]
    );
    // The box with no lane of its own is kept by the load's one rule (W1's F4), in its words.
    assert!(
        out.report
            .contains("1 box that nothing reaches was kept: Map to vJoy."),
        "{}",
        out.report
    );
    let start = &profile.inputs().next().unwrap().bindings[0];
    let reached = crate::flow::FlowGraph::of(profile.document()).reach(&[start.id.as_str()]);
    assert_eq!(reached.len(), 1);
    let first = profile
        .library()
        .iter()
        .find(|a| a.child("lane").is_none())
        .unwrap();
    assert_eq!(first.attribute("id"), Some(reached[0].as_str()));
    // A Save keeps both, and the file opens again with no warning.
    let saved = String::from_utf8(saved_bytes(&mut profile)).unwrap();
    let again = load_profile(saved.as_bytes(), counter().1);
    assert_eq!(vjoy_boxes(&again).len(), 2);
    assert!(
        again.load_warnings().is_empty(),
        "{:?}",
        again.load_warnings()
    );
    // The control: one box, no such line.
    let mut profile = empty_profile();
    let out = import(P0, &mut profile);
    assert!(out.ok, "{}", out.error);
    assert!(!out.report.contains("had the same id"), "{}", out.report);
    assert_eq!(vjoy_boxes(&profile).len(), 1);
}

const P2: &[u8] = include_bytes!("../testdata/q3b_p2_module_nested_2990.gmap");

/// The JSON nesting limit (the lead: "Align the import window's JSON nesting limit with the
/// Library's 100 levels, refusing with the reason", with question 6 (a)): the window's read
/// (read_zip, as the window opens a file) refuses a part nested over the Library's limit with
/// F7's sentence, and the Library refuses the same file; a part at the limit reads in both.
/// Old code: the window read up to 2,998 levels.
#[test]
fn the_window_and_the_library_refuse_the_same_nesting() {
    let pack_with = |levels: usize| {
        let deep = format!(
            "{{\"kind\":\"control.hardware\",\"device\":\"Left stick\",\"claim\":{{\"buttons\":[1],\"axes\":[],\"hats\":[],\"keys\":[],\"friendly\":{{}}}},\"nodes\":[],\"deep\":{}{}}}",
            "[".repeat(levels - 1),
            "]".repeat(levels - 1)
        );
        PackMembers {
            members: vec![
                ("gmap.json".to_owned(), LABEL.as_bytes().to_vec()),
                ("module.json".to_owned(), deep.into_bytes()),
            ],
        }
        .write()
        .unwrap()
    };
    let sentence = crate::error::NESTED_TOO_DEEPLY_SENTENCE;
    for (name, file) in [("101 levels", pack_with(101)), ("P2", P2.to_vec())] {
        assert_eq!(read_zip(&file).err().as_deref(), Some(sentence), "{name}");
        assert!(crate::stores::read_pack_problem(&file).is_some(), "{name}");
    }
    let at_limit = pack_with(100);
    assert!(read_zip(&at_limit).is_ok());
    assert_eq!(crate::stores::read_pack_problem(&at_limit), None);
}

/// The one owner's line in the import's report (main: W1's AddedInputs::fresh_line, "the
/// import report names it once"): a device file whose input has two starts with one id imports
/// both, the later with a new id, and the report says so in W1's words, once. Old code: the
/// second start replaced the first, whose box was left out, and nothing said so.
#[test]
fn two_starts_with_one_id_in_a_device_file_are_said_once_in_the_report() {
    let input = "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000001\" to=\"22222222-2222-4222-8222-222222222222\"/></binding><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000002\" to=\"33333333-3333-4333-8333-333333333333\"/></binding></input>";
    let vjoy = |id: &str, n: u8| {
        format!("<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{n}</value></property></action>")
    };
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input]}],
        "actions": [vjoy("22222222-2222-4222-8222-222222222222", 2), vjoy("33333333-3333-4333-8333-333333333333", 3)],
        "tree": {"Default": ""},
    })
    .to_string();
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
    let file = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("bindings/wires.json", &wires),
    ]);
    let mut profile = empty_profile();
    let out = import(&file, &mut profile);
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.report
            .matches("had the same id as another; it was given a new id and kept:")
            .count(),
        1,
        "{}",
        out.report
    );
    assert_eq!(vjoy_boxes(&profile).len(), 2);
    assert_eq!(profile.inputs().next().unwrap().bindings.len(), 2);
}

const P3: &[u8] = include_bytes!("../testdata/q3b_p3_picture_name_the_reader_refuses.gmap");

/// The picture's reason (the lead: "a picture under a name the reader refuses gets the true
/// reason", with question 7 (a)): the map's picture is in the file as "pictures/map.png " (a
/// trailing space), a name the reader refuses, so it was never offered; the report says why.
/// Old code: "The map uses an image you didn't select, so the image was left out."
#[test]
fn a_picture_under_a_name_the_reader_refuses_gets_the_true_reason() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        P3,
        "Right stick",
        &selection(&["in.checks", "in.layout", "in.image", "wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report.contains(
            "The map uses an image whose name in the file can't be used, so the image was left \
             out."
        ),
        "{}",
        out.report
    );
    assert!(!out.report.contains("you didn't select"), "{}", out.report);
}

/// Names under old `btn:N` keys (the lead: "names under old btn:N keys are named in the import
/// report ('N buttons named in an older way weren't brought in')"): the store sample whose
/// friendly names are `btn:1` and `btn:2` imports, and the report says the 2 names weren't
/// brought in. Old code: "Friendly names" was never offered and nothing said so.
#[test]
fn names_under_old_btn_keys_are_said_in_the_report() {
    let file =
        include_bytes!("../../../../../../test/golden_files/stores/samples/library/setup1.gmap");
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        file,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.report
            .matches("2 buttons named in an older way weren't brought in.")
            .count(),
        1,
        "{}",
        out.report
    );
    // A file with none: no such line.
    let out = imp.apply_zip(
        P0,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(
        !out.report.contains("named in an older way"),
        "{}",
        out.report
    );
}

/// P1 with three boxes of one id (the lead's plural, word for word: "M of the N actions from the
/// file had the same id as others, so they were given new ones: A, B."): all three are imported,
/// the first keeps the id, the two others are named. Old code: one box was imported, and the
/// plural said "3 actions from the file; 2 had the same id ...".
#[test]
fn three_boxes_with_one_id_are_named_in_the_plural() {
    let wires = |boxes: &[u8]| {
        let block = |n: u8| {
            format!("<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{n}</value></property></action>")
        };
        let input = "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000001\" to=\"22222222-2222-4222-8222-222222222222\"/></binding></input>";
        serde_json::json!({
            "modes": [{"name": "Default", "inputs": [input]}],
            "actions": boxes.iter().map(|n| block(*n)).collect::<Vec<_>>(),
            "tree": {"Default": ""},
        })
        .to_string()
    };
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
    let file = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("bindings/wires.json", &wires(&[2, 3, 4])),
    ]);
    let mut profile = empty_profile();
    let out = import(&file, &mut profile);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report.contains(
            "2 of the 3 actions from the file had the same id as others, so they were given new \
             ones: Map to vJoy, Map to vJoy."
        ),
        "{}",
        out.report
    );
    assert_eq!(
        vjoy_boxes(&profile),
        [
            ("2".to_owned(), false),
            ("3".to_owned(), true),
            ("4".to_owned(), true)
        ]
    );
}

/// P1's new id is the one owner's (`flow::xml::repaired_id`, the lead's follow-up): the same file
/// gives the box the same new id on every import. Old code: a random id each time.
#[test]
fn the_same_file_gives_the_same_new_id_on_two_imports() {
    let new_ids = || {
        let mut profile = empty_profile();
        assert!(import(P1, &mut profile).ok);
        profile
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let (first, second) = (new_ids(), new_ids());
    assert_eq!(first.len(), 2);
    assert_eq!(first, second);
    assert_ne!(first[0], first[1]);
}

/// P1's count (the lead's W3c: "N actions from the file" counts only what the import brings):
/// a box in the file that no imported control reaches is not counted. Old code: every box in
/// the file was, "1 of the 3 actions ...".
#[test]
fn p1s_count_is_only_what_the_import_brings() {
    let input = "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000001\" to=\"22222222-2222-4222-8222-222222222222\"/></binding></input>";
    let vjoy = |id: &str, n: u8| {
        format!("<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{n}</value></property></action>")
    };
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input]}],
        "actions": [
            vjoy("22222222-2222-4222-8222-222222222222", 2),
            vjoy("22222222-2222-4222-8222-222222222222", 3),
            vjoy("44444444-4444-4444-8444-444444444444", 4),
        ],
        "tree": {"Default": ""},
    })
    .to_string();
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
    let file = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("bindings/wires.json", &wires),
    ]);
    let mut profile = empty_profile();
    let out = import(&file, &mut profile);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report
            .contains("1 of the 2 actions from the file had the same id as another"),
        "{}",
        out.report
    );
    assert!(!vjoy_boxes(&profile).iter().any(|(n, _)| n == "4"));
}

/// P1's box with a lane of its own (the lead's W3c: it "keeps its own lane, so nothing is moved
/// silently"): the box given a new id stays in its own mode's lane, not the first mode's, and the
/// load's kept-box line doesn't name it (nothing was done to it). Old code (a0db348e3): it was
/// moved into the first mode's lane.
#[test]
fn a_box_given_a_new_id_keeps_its_own_lane() {
    let input = "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000001\" to=\"22222222-2222-4222-8222-222222222222\"/></binding></input>";
    let vjoy = |n: u8, lane: &str| {
        format!("<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{n}</value></property>{lane}</action>")
    };
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input]}],
        "actions": [vjoy(2, ""), vjoy(3, "<lane mode=\"Second\"/>")],
        "tree": {"Default": ""},
    })
    .to_string();
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
    let file = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("bindings/wires.json", &wires),
    ]);
    let mut profile = ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode><mode>Second</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let out = import(&file, &mut profile);
    assert!(out.ok, "{}", out.error);
    let lanes: Vec<Option<String>> = profile
        .library()
        .iter()
        .map(|a| crate::flow::lane_of(a).map(|l| l.mode))
        .collect();
    assert_eq!(lanes, [None, Some("Second".to_owned())]);
    assert!(
        !out.report.contains("nothing reaches was kept"),
        "{}",
        out.report
    );
    assert!(
        out.report.contains("so it was given a new one"),
        "{}",
        out.report
    );
}

/// Restore Import after an import into an empty profile: the boxes left, and what it says.
fn import_then_restore(file: &[u8]) -> (Vec<(String, bool)>, UndoOutcome) {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    let mut undo = ImportUndo::new();
    let (out, _) = imp.apply_recorded(
        &mut undo,
        "profile-1",
        file,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(!vjoy_boxes(&profile).is_empty());
    let done = undo.undo_import(false, &store, &NoWorld, Some(("profile-1", &mut profile)));
    (vjoy_boxes(&profile), done)
}

/// rv4-S1 (the lead: "the undo record keeps the ids of the boxes the import made, and Restore
/// Import takes them out, so its sentence is true"): after a P1 import (a box given a new id,
/// kept in a lane), Restore Import leaves no box the import made, as for P0 (one box), the
/// control. (The device stays in the profile's device list after either, as before.) Old code (17dbaf1f3): the kept box stayed, and the answer said "Restored the device
/// as it was before the import."
#[test]
fn restore_import_after_p1_takes_the_kept_box_out_too() {
    for (name, file) in [("P0", P0), ("P1", P1)] {
        let (left, done) = import_then_restore(file);
        assert!(done.ok, "{name}: {}", done.error);
        assert_eq!(left, [], "{name}: Restore Import left a box");
    }
}

/// rv4-S2 (the lead: "a lane whose mode isn't in the profile counts as no lane, so W1's
/// first-mode rule keeps the box and names it"): P1's box with a lane of its own in mode
/// "Second", imported (Default chosen) onto a profile that has only Default, is kept in
/// Default's lane and named in the kept-box line. Old code (17dbaf1f3): it stayed in the lane of
/// "Second", a mode the profile doesn't have, and nothing said where it went.
#[test]
fn a_box_whose_own_lane_is_in_a_mode_not_here_is_kept_by_the_first_mode_rule() {
    let input = "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"51111111-1111-4000-8000-000000000001\"><behavior>button</behavior><connect id=\"c1111111-1111-4000-8000-000000000001\" to=\"22222222-2222-4222-8222-222222222222\"/></binding></input>";
    let vjoy = |n: u8, lane: &str| {
        format!("<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{n}</value></property>{lane}</action>")
    };
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input]}],
        "actions": [vjoy(2, ""), vjoy(3, "<lane mode=\"Second\"/>")],
        "tree": {"Default": ""},
    })
    .to_string();
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;
    let file = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("bindings/wires.json", &wires),
    ]);
    let mut profile = empty_profile();
    let out = import(&file, &mut profile);
    assert!(out.ok, "{}", out.error);
    let lanes: Vec<Option<String>> = profile
        .library()
        .iter()
        .map(|a| crate::flow::lane_of(a).map(|l| l.mode))
        .collect();
    assert_eq!(lanes, [None, Some("Default".to_owned())]);
    assert!(
        out.report
            .contains("1 box that nothing reaches was kept: Map to vJoy."),
        "{}",
        out.report
    );
}

/// W3f (the lead: "Restore Import removes a profile device entry the import added, when nothing
/// else uses it", 08 S80): an import that added Right stick to the profile's device list, then
/// Restore Import, leaves the device list as it was. Old code (a660fb13c): Right stick stayed in
/// the list.
#[test]
fn restore_import_takes_out_the_device_entry_the_import_added() {
    for (name, file) in [("P0", P0), ("P1", P1)] {
        let dir = Dir::new();
        let store = FakeStore::new(&dir.0);
        let imp = PackImport::new(&store, &NoWorld);
        let mut profile = empty_profile();
        let before = profile.xml_text();
        let mut undo = ImportUndo::new();
        let (out, _) = imp.apply_recorded(
            &mut undo,
            "profile-1",
            file,
            "Right stick",
            &selection(&["wire:Default"]),
            Some(&mut profile),
            false,
            RIGHT,
        );
        assert!(out.ok, "{name}: {}", out.error);
        assert_eq!(profile.document().devices.len(), 1, "{name}");
        let done = undo.undo_import(false, &store, &NoWorld, Some(("profile-1", &mut profile)));
        assert!(done.ok, "{name}: {}", done.error);
        assert!(profile.document().devices.is_empty(), "{name}");
        assert_eq!(profile.xml_text(), before, "{name}");
    }
}

/// W3f, the entry that stays (the lead: "An entry that another binding or start still uses
/// STAYS, and the report names it", draft words for the user's approval): Right stick gets
/// actions after the import (`extra` controls of its own), then Restore Import keeps its entry
/// and names the device and every such control, in the profile's order, joined as the Logical
/// Device's sentence joins its list. Old code (a660fb13c): the entry stayed with no word.
fn restore_import_with_controls_added_after(extra: &[i64]) -> (usize, String) {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    let mut undo = ImportUndo::new();
    let (out, _) = imp.apply_recorded(
        &mut undo,
        "profile-1",
        P0,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    for (n, number) in extra.iter().enumerate() {
        let id = format!("7777777{n}-7777-4777-8777-777777777777");
        let block = WIRE_CHILD.replace("22222222-2222-4222-8222-222222222222", &id);
        let input = input_block("button", *number, "Default", mine)
            .replace("11111111-1111-4111-8111-111111111111", &id);
        profile
            .add_inputs(mine, &[input], &[block], &HashSet::new())
            .unwrap();
    }
    let done = undo.undo_import(false, &store, &NoWorld, Some(("profile-1", &mut profile)));
    assert!(done.ok, "{}", done.error);
    (profile.document().devices.len(), done.report)
}

#[test]
fn a_device_entry_with_actions_added_since_stays_and_is_named() {
    let (devices, report) = restore_import_with_controls_added_after(&[3]);
    assert_eq!(devices, 1);
    assert!(
        report.contains(
            "Right stick stays in the profile because it has actions now: Button 3 (Default)."
        ),
        "{report}"
    );
    // A long list: every control, joined as the Logical Device's sentence joins its list.
    let (devices, report) = restore_import_with_controls_added_after(&[2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(devices, 1);
    assert!(
        report.contains(
            "Right stick stays in the profile because it has actions now: Button 2 (Default), \
             Button 3 (Default), Button 4 (Default), Button 5 (Default), Button 6 (Default), \
             Button 7 (Default), Button 8 (Default)."
        ),
        "{report}"
    );
}
