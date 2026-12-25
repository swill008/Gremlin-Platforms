// SPDX-License-Identifier: GPL-3.0-only

//! Import refusals, mode handling and put-back after a failed picture.

use super::*;
use crate::profile_model::LoadContext;
use std::fs;

// ---- apply_zip's refusals and failures ---------------

#[test]
fn the_refusals_say_what_is_wrong() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = NoWorld;
    let imp = PackImport::new(&store, &world);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let go = |name: &str, items: &[&str], bytes: &[u8]| {
        imp.apply_zip(bytes, name, &selection(items), None, false, "")
    };
    assert_eq!(
        go("", &["in.checks"], &pack).error,
        "Choose the device this file is for."
    );
    assert_eq!(
        go("Right stick", &[], &pack).error,
        "Select at least one piece to import."
    );
    assert_eq!(
        go("Right stick", &["in.checks"], b"junk").error,
        "This isn't a device file."
    );
    // A stick file onto a vJoy and back (08 S72).
    assert_eq!(
        go("vJoy 1", &["in.checks"], &pack).error,
        "This file is for a stick, so it can't be imported onto a vJoy."
    );
    let dest = SIMPLE_MODULE.replace("\"kind\"", "\"direction\":\"dest\",\"kind\"");
    assert_eq!(
        go("Right stick", &["in.checks"], &simple_pack(&dest, "{}")).error,
        "This file is for a vJoy, so it can't be imported onto a stick."
    );
    // Nothing the ticks name is in the pack.
    assert_eq!(
        go("Right stick", &["wire:Nowhere"], &pack).error,
        "Nothing in the file matches the pieces you selected. Select other pieces, then try again."
    );
    // The named device has no name in the file.
    let unnamed = pack_bytes(&[
        ("gmap.json", &LABEL.replace("Left stick", "")),
        ("module.json", "{}"),
    ]);
    assert_eq!(
        go("Right stick", &["in.checks"], &unnamed).error,
        "This file has no device name, so it can't be imported."
    );
}

#[test]
fn an_import_onto_a_damaged_module_file_is_refused() {
    // test_an_import_onto_a_damaged_module_file_is_refused.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("Right stick", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{ half").unwrap();
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "wire:Default"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "Nothing was imported because the module file Right stick\\module.json is damaged. \
         To go on, choose Start Fresh on the device's card. The program keeps the damaged file."
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ half");
}

#[test]
fn wires_without_a_profile_are_reported_not_written() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["wire:Default"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(out.error, "The actions weren't imported because no profile is open. Open a profile first if you want them.");
    // And with no device id at all.
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Nobody",
        &selection(&["wire:Default"]),
        None,
        false,
        "",
    );
    assert_eq!(
        out.error,
        "The actions weren't imported because this device has no device id."
    );
}

#[test]
fn a_ticked_mode_replaces_only_that_devices_wires() {
    // test_other_devices_keep_their_actions, test_a_ticked_mode_is_replaced_and_others_stay.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let other = "11111111-2222-3333-4444-555555555555";
    profile
        .add_inputs(
            other,
            &[input_block("button", 5, "Default", other)],
            &[WIRE_ACTION.into(), WIRE_CHILD.into()],
            &HashSet::new(),
        )
        .unwrap();
    profile
        .add_inputs(
            mine,
            &[input_block("button", 3, "Default", mine)],
            &[
                WIRE_ACTION
                    .replace("1111", "3333")
                    .replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
                WIRE_CHILD.replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
            ],
            // Its input links to the box the other device's has, as it is.
            &HashSet::from(["11111111-1111-4111-8111-111111111111".to_owned()]),
        )
        .unwrap();
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.report.starts_with(
        "Replaced the actions of Right stick in Default. 1 control had actions there before. Save the profile to keep the new ones.\nDefault: 1 action from the file."
    ), "{}", out.report);
    // The stick has 4 buttons: Button 99 is left out; the other device keeps its input.
    assert!(out
        .report
        .contains("Left out actions for controls that Right stick doesn't have: Button 99."));
    let mine_inputs: Vec<i64> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(|i| i.input_id.parse().unwrap())
        .collect();
    assert_eq!(mine_inputs, [1]);
    assert_eq!(profile.inputs().filter(|i| i.device_id == other).count(), 1);
    assert!(profile
        .document()
        .devices
        .iter()
        .any(|d| d.device_id == mine));
    // The replaced input's action left with it; the pack's came (new ids: the other
    // device holds the same ones).
    let undo = out.wires.unwrap();
    assert_eq!(undo.restore.len(), 1);
    assert_eq!(undo.added.len(), 1);
    assert!(undo.modes.is_empty());
    // Undo Import's wires half puts the replaced input back.
    put_inputs_back(&mut profile, &undo.uid, &undo.restore, &undo.added);
    let back: Vec<i64> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(|i| i.input_id.parse().unwrap())
        .collect();
    assert_eq!(back, [3]);
}

#[test]
fn modes_are_made_under_their_parent_and_look_alikes_are_matched() {
    // test_modes_keep_their_parent; 04 S40 (capitals and spacing don't count).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let wires = serde_json::json!({
        "modes": [
            {"name": "test mode", "inputs": [input_block("button", 1, "test mode", "97b77b40-07d8-11f0-8028-444553540000")]},
            {"name": "Landing", "inputs": [input_block("button", 2, "Landing", "97b77b40-07d8-11f0-8028-444553540000")]},
        ],
        "actions": [WIRE_ACTION, WIRE_CHILD],
        "tree": {"test mode": "Default", "Landing": "Gear"},
    })
    .to_string();
    let mut profile = ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode><mode parent=\"Default\">Test Mode</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &wires),
        "Right stick",
        &selection(&["wire:test mode", "wire:Landing"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The look-alike took the wires; Landing was made, and "Gear" isn't here, so it went
    // under Default.
    let modes: Vec<(String, i64)> = profile
        .inputs()
        .map(|i| (i.mode.clone(), i.input_id.parse().unwrap()))
        .collect();
    assert_eq!(
        modes,
        [("Test Mode".to_owned(), 1), ("Landing".to_owned(), 2)]
    );
    assert!(out
        .report
        .contains("Gear isn't in this profile, so Landing was added under Default."));
    assert!(out
        .report
        .contains("Added these modes to the profile: Landing."));
    let landing = profile
        .mode_list()
        .iter()
        .find(|m| m.name == "Landing")
        .unwrap();
    assert_eq!(landing.parent.as_deref(), Some("Default"));
    assert_eq!(out.wires.unwrap().modes, ["Landing"]);
}

#[test]
fn a_picture_that_cannot_be_written_puts_everything_back() {
    // test_a_picture_that_cannot_be_written_puts_everything_back: the module file and
    // pictures written before it go back, and the answer says nothing was replaced.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("Right stick", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(
        &path,
        r#"{"kind":"control.hardware","device":"Right stick","nodes":[]}"#,
    )
    .unwrap();
    let before = tree_files(&dir.0);
    *lock(&store.fail_pictures) = vec!["pic.png".into()];
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "in.layout", "pic:pic.png"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "The module file or its images couldn't be written, so nothing was replaced. Check that no other program has them open, then try again."
    );
    assert_eq!(tree_files(&dir.0), before);
}

#[test]
fn a_module_file_that_cannot_be_written_puts_the_pictures_back() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    *lock(&store.fail_replace) = vec!["Right stick/module.json".into()];
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Right stick",
        &selection(&["in.checks", "in.layout", "pic:pic.png"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert!(out
        .error
        .starts_with("The module file or its images couldn't be written"));
    // The picture it had written is gone again (History records the removal).
    assert!(!tree_files(&dir.0).contains_key("Right stick/pictures/pic.png"));
    assert!(lock(&store.history).contains(&"delete Right stick/pictures/pic.png".to_owned()));
}

#[test]
fn an_output_that_cannot_be_written_is_reported_and_the_rest_stays() {
    // test_an_output_picture_that_cannot_be_written_is_reported.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    *lock(&store.fail_replace) = vec!["vJoy 1/module.json".into()];
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks", "out:vJoy 1.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out
        .report
        .contains("The file or images for vJoy 1 couldn't be written, so vJoy 1 wasn't changed."));
    assert!(tree_files(&dir.0).contains_key("Right stick/module.json"));
    assert!(!tree_files(&dir.0).contains_key("vJoy 1/module.json"));
}

#[test]
fn a_damaged_output_module_file_is_left_alone() {
    // test_a_damaged_output_module_file_is_left_alone.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let path = store.module_file("vJoy 1", "");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "}{").unwrap();
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["out:vJoy 1.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert!(out.error.contains(
        "vJoy 1 was skipped because its module file vJoy 1\\module.json is damaged. Choose Start Fresh… on its card first."
    ), "{}", out.error);
    assert_eq!(fs::read_to_string(&path).unwrap(), "}{");
}

#[test]
fn missing_logical_inputs_are_named_or_created() {
    // test_missing_logical_inputs_can_be_created (08 S64).
    let logical_child = WIRE_CHILD
        .replace("map-to-vjoy", "map-to-logical-device")
        .replace(
            "<property type=\"int\"><name>vjoy-device-id</name><value>2</value></property>",
            "<property type=\"string\"><name>logical-input-type</name><value>Button</value></property><property type=\"int\"><name>logical-input-id</name><value>7</value></property>",
        );
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input_block("button", 1, "Default", "97b77b40-07d8-11f0-8028-444553540000")]}],
        "actions": [WIRE_ACTION, logical_child],
        "tree": {},
    })
    .to_string();
    let pack = simple_pack(SIMPLE_MODULE, &wires);
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let loaded = read_zip(&pack).unwrap();
    let plan = imp.plan_wires(&loaded, &HashSet::from(["wire:Default".to_owned()]), None);
    assert_eq!(
        plan.missing_logical,
        [("button".to_owned(), 7, String::new())]
    );
    // Not created: the notes name them.
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.report.contains(
        "These actions send to Logical Device inputs that aren't here yet, so they do nothing until you add those inputs: Button 7."
    ));
    // Created when asked.
    let mut profile = empty_profile();
    let mut sel = selection(&["wire:Default"]);
    sel.create_logical = true;
    let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report
            .contains("Added to the Logical Device: Button 7."),
        "{}",
        out.report
    );
    assert_eq!(
        lock(&world.made).as_slice(),
        [("button".to_owned(), 7, None)]
    );
    assert_eq!(out.wires.unwrap().logical, ["uid-7"]);
}

/// C3 (the lead: "the report says 'Added' only when it really is"): when the Logical Device's
/// file isn't saved (a damaged file refused, a write error), nothing was added: no "Added"
/// line, the save's sentence, the existing "aren't here yet" line, and the inputs made are taken
/// back out. FAILS on ea1c74c7f: the report said "Added to the Logical Device: Button 7." and
/// the input stayed.
#[test]
fn logical_inputs_are_not_said_added_when_their_file_isnt_saved() {
    let logical_child = WIRE_CHILD
        .replace("map-to-vjoy", "map-to-logical-device")
        .replace(
            "<property type=\"int\"><name>vjoy-device-id</name><value>2</value></property>",
            "<property type=\"string\"><name>logical-input-type</name><value>Button</value></property><property type=\"int\"><name>logical-input-id</name><value>7</value></property>",
        );
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": [input_block("button", 1, "Default", "97b77b40-07d8-11f0-8028-444553540000")]}],
        "actions": [WIRE_ACTION, logical_child],
        "tree": {},
    })
    .to_string();
    let pack = simple_pack(SIMPLE_MODULE, &wires);
    let refused =
        crate::logical_device::damaged_file_sentence(std::path::Path::new("C:\\m\\module.json"));
    let write_error = crate::stores::last_write_failure_notice_closed();
    for said in [refused, write_error] {
        let dir = Dir::new();
        let store = FakeStore::new(&dir.0);
        let world = FakeWorld {
            logical_save_fails: Some(said.clone()),
            ..FakeWorld::default()
        };
        let imp = PackImport::new(&store, &world);
        let mut profile = empty_profile();
        let mut sel = selection(&["wire:Default"]);
        sel.create_logical = true;
        let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
        assert!(out.ok, "{}", out.error);
        assert!(
            !out.report.contains("Added to the Logical Device"),
            "{}",
            out.report
        );
        assert!(out.report.contains(&said), "{}", out.report);
        assert!(out.report.contains(
            "These actions send to Logical Device inputs that aren't here yet, so they do nothing until you add those inputs: Button 7."
        ), "{}", out.report);
        assert_eq!(lock(&world.made).len(), 1);
        assert_eq!(lock(&world.removed).as_slice(), ["uid-7"], "taken back out");
        assert!(
            out.wires.unwrap().logical.is_empty(),
            "nothing for Restore Import to save"
        );
    }
}
