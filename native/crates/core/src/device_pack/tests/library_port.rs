// SPDX-License-Identifier: GPL-3.0-only

//! The Library's pack port: reading a pack file, calibration, pictures and hardware ids.

use super::*;
use crate::library_copy::{Choices, Onto, PackPort};
use std::fs;

// ---- the Library's port -------------------------------------------------------------

#[test]
fn the_library_port_reads_a_pack_file() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = NoWorld;
    let imp = PackImport::new(&store, &world);
    let port: &dyn PackPort = &imp;
    let file = dir.0.join("pack.gmap");
    fs::write(&file, simple_pack(SIMPLE_MODULE, &simple_wires())).unwrap();
    let pack = file.to_string_lossy().into_owned();
    assert!(port.readable(&pack).is_ok());
    let ids = port.item_ids(&pack).unwrap();
    assert_eq!(
        ids.input,
        ["in.checks", "in.names", "in.layout", "pic:pic.png"]
    );
    assert_eq!(ids.modes, ["Default"]);
    let checked = port.checked_ids(&pack).unwrap();
    assert_eq!(checked["button"], HashSet::from([1, 2]));
    assert!(checked["axis"].is_empty());
    let limits = port.device_limits(RIGHT).unwrap();
    assert_eq!(limits["button"], HashSet::from([1, 2, 3, 4]));
    let choices = Choices::default();
    let onto = Onto {
        guid: RIGHT,
        choices: &choices,
        keep_links: true,
        keep_places: false,
    };
    let plan = port
        .plan_wires(
            &pack,
            &["wire:Default".to_owned()],
            Some(&limits),
            &onto,
            None,
        )
        .unwrap();
    assert_eq!(plan.modes, ["Default"]);
    assert_eq!(plan.counts["Default"], 1);
    assert_eq!(plan.left_out, ["Button 99"]);
    let missing = dir.0.join("none.gmap").to_string_lossy().into_owned();
    assert_eq!(
        port.readable(&missing).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    let applied = port.apply(
        &pack,
        "Right stick",
        &["in.checks".to_owned()],
        None,
        false,
        &onto,
    );
    assert!(applied.ok, "{}", applied.error);
    assert!(applied
        .report
        .starts_with("Saved Right stick\\module.json for Right stick."));
    let doc: Value =
        serde_json::from_str(&fs::read_to_string(store.module_file("Right stick", "")).unwrap())
            .unwrap();
    assert_eq!(doc["claim"]["buttons"], serde_json::json!([1, 2]));
    assert_eq!(doc["boundGuidLocal"], RIGHT);
}

#[test]
fn a_calibration_that_cannot_be_used_is_left_out() {
    // device_pack._merge_module: a curve loading would throw away doesn't replace a good one.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let incoming = serde_json::json!({
        "device": "Left stick",
        "pack": {"exportedName": "Left stick"},
        "claim": {"buttons": [], "axes": [1, 2], "hats": [], "friendly": {}},
        "calibration": {"1": [10, 5, 5, 5, true], "2": [-5, 0, 0, 5, true], "9": [0, 0, 0, 1, true]},
        "view": {"padAX": 2, "padAY": 7, "meters": [1, 8]},
    });
    let chosen: HashSet<String> = ["in.checks", "in.calibration", "in.view"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let (merged, notes) = imp
        .merge_module(
            None,
            incoming.as_object().unwrap(),
            &chosen,
            "in.",
            "Right stick",
            "",
            None,
        )
        .unwrap();
    assert_eq!(
        merged["calibration"],
        serde_json::json!({"2": [-5, 0, 0, 5, true]})
    );
    assert_eq!(
        notes,
        [
            "Calibration for axes you didn't select was left out: Axis 9.",
            "Calibration that can't be used was left out: X Axis.",
            "The Output View Appearance uses Slider 1, Slider 2, but you didn't select those axes.",
        ]
    );
    assert!(merged.get("pack").is_none());
}

#[test]
fn pictures_keep_the_zip_order() {
    // The old program's dicts keep the zip's order: the pictures, then each output's, and the
    // output modules themselves (so the recorded file list is the same).
    let out = |n: &str| format!(r#"{{"device":"{n}","direction":"dest","nodes":[]}}"#);
    let (b, a) = (out("vJoy 2"), out("vJoy 1"));
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", "{}"),
        ("pictures/z.png", "Z1"),
        ("bindings/outputs/vJoy 2.json", &b),
        ("bindings/outputs/vJoy 2/pictures/m.png", "M"),
        ("pictures/b.png", "B"),
        ("bindings/outputs/vJoy 1.json", &a),
        ("bindings/outputs/vJoy 1/pictures/c.png", "C"),
        ("bindings/outputs/vJoy 1/pictures/z.png", "Z2"),
    ]))
    .unwrap();
    let names: Vec<&String> = loaded.files.keys().collect();
    assert_eq!(names, ["z.png", "b.png", "m.png", "c.png"]);
    // An output's picture of a name the pack has never replaces the pack's (setdefault).
    assert_eq!(loaded.files.get("z.png").unwrap(), b"Z1");
    let devices: Vec<&str> = loaded
        .outputs
        .iter()
        .map(|o| o["device"].as_str().unwrap())
        .collect();
    assert_eq!(devices, ["vJoy 2", "vJoy 1"]);
}

#[test]
fn a_hwid_that_is_not_a_number_fails_the_import_as_python_raises() {
    // device_pack._copy_names_onto_nodes: int(node["hwId"]) raises ValueError, which
    // apply_zip doesn't catch, so nothing is imported.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"device":"Left stick","claim":{"buttons":[1],"friendly":{"button:1":"Fire"}},"nodes":[{"kind":"btn","hwId":"x1"}]}"#;
    let out = imp.apply_zip(
        &simple_pack(module, "{}"),
        "Right stick",
        &selection(&["in.checks", "in.names", "in.layout"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "the number 'x1' in the file isn't a whole number"
    );
    assert!(tree_files(&dir.0).is_empty());
    // A member's hwId raises the same; a missing or null one is skipped.
    let member = module.replace(
        r#"{"kind":"btn","hwId":"x1"}"#,
        r#"{"kind":"btn","hwId":null},{"kind":"stack","members":[{"kind":"btn","hwId":"7z"}]}"#,
    );
    let out = imp.apply_zip(
        &simple_pack(&member, "{}"),
        "Right stick",
        &selection(&["in.checks", "in.names", "in.layout"]),
        None,
        false,
        RIGHT,
    );
    assert_eq!(
        out.error,
        "the number '7z' in the file isn't a whole number"
    );
}
