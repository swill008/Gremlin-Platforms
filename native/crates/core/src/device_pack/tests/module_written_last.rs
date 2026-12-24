// SPDX-License-Identifier: GPL-3.0-only

//! The device's own module file is written last, once the wires have their ids (09 S158): its
//! Feedback rows follow a box the import gave a new id, and a failed write takes back the wires
//! and every file written before it (08 S79). A child of `tests`, for its rig.

use super::*;
use crate::device_class::UUID_OSC;
use crate::flow::connections_of;
use crate::profile_model::LoadContext;
use std::fs;

const MINE: &str = "12345678-1234-1234-1234-1234567890ab";
const OTHER: &str = "11111111-2222-3333-4444-555555555555";
/// [`WIRE_ACTION`]'s id: the box every `input_block` start connects to.
const TOGGLE: &str = "11111111-1111-4111-8111-111111111111";
/// [`WIRE_CHILD`]'s id: the box after it.
const CHILD: &str = "22222222-2222-4222-8222-222222222222";

/// A profile with these inputs and the two wire boxes, and no device in its device list.
fn profile_with(inputs: &[String]) -> ProfileModel {
    let text = format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library>{WIRE_ACTION}{WIRE_CHILD}</library><inputs>{}</inputs></profile>",
        inputs.concat()
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap_or_else(|e| panic!("{e}"))
}

/// 08 S79: the module file is written after the outputs and the wires, so when it can't be
/// written the wires go back (the pack's inputs and boxes, the replaced input, and the device the
/// import put in the device list) and so do the output's files. The profile reads as it did and
/// has no unsaved change, every file is as it was, and the answer has no wires. Another device's
/// input reaches the boxes the pack has, so the pack's boxes get new ids and the module file is
/// merged a second time first. Fails without `take_wires_back` (the profile has the pack's
/// input), without `undo_writes` (vJoy 1's file has the pack's button), and on 5cebfc36c (the
/// device stayed in the device list).
#[test]
fn a_module_file_that_cannot_be_written_takes_the_wires_and_the_outputs_back() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let write = |name: &str, text: &str| {
        let path = store.module_file(name, "");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
    };
    write(
        "Right stick",
        r#"{"kind":"control.hardware","device":"Right stick","nodes":[]}"#,
    );
    write(
        "vJoy 1",
        r#"{"kind":"control.hardware","device":"vJoy 1","direction":"dest","claim":{"buttons":[],"axes":[],"hats":[]},"nodes":[]}"#,
    );
    let before = tree_files(&dir.0);
    *lock(&store.fail_replace) = vec!["Right stick/module.json".into()];
    let mut profile = profile_with(&[
        input_block("button", 3, "Default", MINE),
        input_block("button", 5, "Default", OTHER),
    ]);
    profile.mark_clean();
    let text = profile.xml_text();
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/wires.json", &simple_wires()),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let out = PackImport::new(&store, &NoWorld).apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Default", "in.checks", "out:vJoy 1.checks"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "The module file or its images couldn't be written, so nothing was replaced. Check that no other program has them open, then try again."
    );
    assert!(out.wires.is_none());
    assert_eq!(profile.xml_text(), text);
    assert!(!profile.has_unsaved_changes());
    // Every file is as it was; only the copies of the previous files stay, in `imported`.
    let after = tree_files(&dir.0);
    for (name, bytes) in &before {
        assert_eq!(
            after.get(name).map(|b| String::from_utf8_lossy(b)),
            Some(String::from_utf8_lossy(bytes)),
            "{name}"
        );
    }
    for name in after.keys().filter(|n| !before.contains_key(*n)) {
        assert!(name.contains("/imported/"), "{name} was left behind");
    }
}

/// 09 S158: the pack's boxes have ids kept boxes have (another device's input reaches them, so
/// they aren't shared): they get new ids, and the Feedback rows of the OSC module file the import
/// writes name the new ones, a row naming one box (`action`) and a row naming several
/// (`actions`, in another case) alike; a row naming a box the import didn't move keeps it. Read
/// back from the file written. A guard of the order: the module file is written after the wires,
/// from the moves `add_inputs` made.
#[test]
fn the_written_feedback_rows_name_the_new_ids_of_moved_boxes() {
    const ELSEWHERE: &str = "99999999-0000-4000-8000-000000000009";
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    store.kinds = [(UUID_OSC.to_owned(), "osc".to_owned())].into();
    let mut profile = profile_with(&[input_block("button", 5, "Default", OTHER)]);
    let module = serde_json::json!({
        "kind": "control.hardware",
        "device": "OSC",
        "feedback": [
            {"id": "f1", "source": {"kind": "action_state", "action": TOGGLE}},
            {"id": "f2", "source": {"kind": "action_state", "actions": [TOGGLE.to_uppercase(), CHILD]}},
            {"id": "f3", "source": {"kind": "action_state", "action": ELSEWHERE}},
        ],
    })
    .to_string();
    let out = PackImport::new(&store, &NoWorld).apply_zip(
        &simple_pack(&module, &simple_wires()),
        "OSC",
        &selection(&["wire:Default", "in.osc"]),
        Some(&mut profile),
        false,
        UUID_OSC,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.wires.is_some(), "{}", out.report);
    let osc = parse_guid(UUID_OSC).unwrap();
    let toggle = profile
        .inputs()
        .find(|i| i.device_id == osc && i.input_id == "1")
        .map(|i| i.bindings[0].connections[0].to.clone())
        .expect("the pack's input");
    assert_ne!(
        toggle.to_lowercase(),
        TOGGLE,
        "the pack's box kept a taken id"
    );
    let child = connections_of(profile.action(&toggle).expect("the pack's box"))[0]
        .to
        .clone();
    assert_ne!(
        child.to_lowercase(),
        CHILD,
        "the pack's box kept a taken id"
    );
    let path = store.module_file("OSC", UUID_OSC);
    let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let rows = &written["feedback"];
    assert_eq!(rows[0]["source"]["action"], toggle.as_str(), "{rows}");
    assert_eq!(
        rows[1]["source"]["actions"],
        serde_json::json!([toggle, child]),
        "{rows}"
    );
    assert_eq!(rows[2]["source"]["action"], ELSEWHERE, "{rows}");
}
