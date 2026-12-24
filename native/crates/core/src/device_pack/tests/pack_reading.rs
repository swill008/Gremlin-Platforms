// SPDX-License-Identifier: GPL-3.0-only

//! Reading a pack file: what is refused and how the label and pictures come.

use super::*;

// ---- reading a pack -------------

#[test]
fn a_file_that_is_not_a_pack_is_refused() {
    assert_eq!(
        read_zip(b"not a zip").unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("x.txt", "1")])).unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", "{\"format\":\"other\"}")])).unwrap_err(),
        "This isn't a device file."
    );
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", LABEL)])).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    let newer = LABEL.replace("\"version\":1", "\"version\":9,\"app\":\"2.0\"");
    assert_eq!(
        read_zip(&pack_bytes(&[("gmap.json", &newer), ("module.json", "{}")])).unwrap_err(),
        "This file was made by a newer Gremlin-Platforms (version 2.0). Update the program to import it."
    );
}

#[test]
fn bad_wires_are_named_with_their_path() {
    let bad = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", "{}"),
        (
            "bindings/wires.json",
            r#"{"modes":[{"name":"A","inputs":["<x"]}]}"#,
        ),
    ]);
    assert_eq!(
        read_zip(&bad).unwrap_err(),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"modes": 3})),
        "Its wires.json has modes that aren't a list."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"tree": {"A": 1}})),
        "Its wires.json has a mode tree that isn't a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!([])),
        "Its wires.json isn't a document."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"osc": {}})),
        "Its wires.json has OSC rows that aren't a list."
    );
    assert_eq!(
        wires_problem(&serde_json::json!({"modes": [{"name": "A"}], "actions": []})),
        ""
    );
}

#[test]
fn a_damaged_module_file_still_brings_its_bindings() {
    // 10 S20a: the module part is never read as a document.
    let label = LABEL.replace("\"parts\"", "\"damaged\":\"cut off\",\"parts\"");
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", "{ not json"),
        (
            "bindings/wires.json",
            r#"{"modes":[{"name":"Default","inputs":[]}]}"#,
        ),
    ]))
    .unwrap();
    assert_eq!(loaded.doc["damaged"]["reason"], "cut off");
    assert_eq!(loaded.doc["device"], "Left stick");
    assert_eq!(
        loaded.doc["pack"]["exportedGuid"],
        "{97B77B40-07D8-11F0-8028-444553540000}"
    );
    assert_eq!(loaded.doc["pack"]["exportedName"], "Left stick");
}

#[test]
fn the_label_and_pictures_come_by_plain_name() {
    let module = r#"{"device":"Left stick","nodes":[{"kind":"image","src":"pictures/a.png"},{"kind":"btn","hwId":1}],"deviceImage":"pictures/d.png"}"#;
    let label = LABEL.replace("\"parts\"", "\"madeBy\":\" Sam   S \",\"note\":\" hi \",\"exportedAt\":\"2026-01-02T03:04:05\",\"app\":\"1.2\",\"parts\"");
    let out = r#"{"device":"vJoy 1","direction":"dest","nodes":[{"kind":"image","src":"pictures/o.png"}]}"#;
    let loaded = read_zip(&pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", module),
        ("pictures/a.png", "A"),
        ("pictures/d.png", "D"),
        ("bindings/outputs/vJoy 1.json", out),
        ("bindings/outputs/vJoy 1/pictures/o.png", "O"),
        ("bindings/outputs/ghost/pictures/g.png", "G"),
    ]))
    .unwrap();
    assert_eq!(loaded.doc["nodes"][0]["src"], "a.png");
    assert_eq!(loaded.doc["deviceImage"], "d.png");
    let pack = &loaded.doc["pack"];
    assert_eq!(pack["author"], "Sam S");
    assert_eq!(pack["note"], "hi");
    assert_eq!(pack["exportedOn"], "2026-01-02");
    assert_eq!(pack["program"], "1.2");
    assert_eq!(pack["format"], 1);
    assert_eq!(loaded.outputs.len(), 1);
    assert_eq!(loaded.outputs[0]["nodes"][0]["src"], "o.png");
    assert_eq!(loaded.outputs[0]["pack"]["slug"], "vJoy 1");
    let files: Vec<&String> = loaded.files.keys().collect();
    assert_eq!(files, ["a.png", "d.png", "o.png"]);
}

/// 08 S60: a label above 3 is a newer program's; 3, this program's number since the Binding Flow
/// Editor, reads (old code: 3 was refused as newer).
#[test]
fn a_newer_pack_label_is_refused() {
    // test_a_newer_pack_is_refused.
    let doc = serde_json::json!({"pack": {"format": 4, "program": "9.0"}});
    assert_eq!(
        too_new(doc.as_object().unwrap()),
        "This file was made by a newer Gremlin-Platforms (version 9.0). Update the program to import it."
    );
    let doc = serde_json::json!({"pack": {"format": 4}});
    assert_eq!(
        too_new(doc.as_object().unwrap()),
        "This file was made by a newer Gremlin-Platforms. Update the program to import it."
    );
    assert_eq!(
        too_new(
            serde_json::json!({"pack": {"format": 3}})
                .as_object()
                .unwrap()
        ),
        ""
    );
    assert_eq!(too_new(&Doc::new()), "");
}
