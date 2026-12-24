// SPDX-License-Identifier: GPL-3.0-only

//! C1 (Q3c): importing onto a module file with no `claim` object keeps every checked control
//! and name the import brings. OSC's and the Logical Device's own files are such files. The
//! old program threw the merged claim away there (a silent loss); this one doesn't. Q3c's
//! smallest files are in `testdata/q3c/`.

use super::*;
use crate::device_class::UUID_OSC;
use crate::event::UUID_LOGICAL_DEVICE;
use std::fs;

const ONE_NAMED_BUTTON: &[u8] = include_bytes!("../testdata/q3c/M1-pack-one-named-button.gmap");
const HERE_NO_CLAIM: &str = include_str!("../testdata/q3c/M1-module-here-no-claim.json");
const HERE_EMPTY_CLAIM: &str = include_str!("../testdata/q3c/M0-module-here-empty-claim.json");
const OSC_HERE: &str = include_str!("../testdata/q3c/M2-osc-here.json");
const OSC_PACK_MODULE: &str = include_str!("../testdata/q3c/M2-pack-osc-module.json");
const LOGICAL_HERE: &str = include_str!("../testdata/q3c/L-logical-here.json");

/// The module file written for `name` after importing `pack` (checks and names) onto a file
/// that holds `here`.
fn imported_onto(store: &FakeStore, name: &str, guid: &str, here: &str, pack: &[u8]) -> Value {
    let path = store.module_file(name, guid);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, here).unwrap();
    let out = PackImport::new(store, &NoWorld).apply_zip(
        pack,
        name,
        &selection(&["in.checks", "in.names"]),
        None,
        false,
        guid,
    );
    assert!(out.ok, "{}", out.error);
    assert!(
        out.report.contains("The previous file was kept as"),
        "{}",
        out.report
    );
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Fails on the old code: the written file had no `claim`, so Button 1 and "Fire" were gone.
#[test]
fn a_file_here_with_no_claim_keeps_the_checked_control_and_name_it_brings() {
    for here in [HERE_NO_CLAIM, HERE_EMPTY_CLAIM] {
        let dir = Dir::new();
        let store = FakeStore::new(&dir.0);
        let doc = imported_onto(&store, "Right stick", RIGHT, here, ONE_NAMED_BUTTON);
        assert_eq!(doc["claim"]["buttons"], serde_json::json!([1]), "{here}");
        assert_eq!(doc["claim"]["friendly"]["button:1"], "Fire", "{here}");
    }
}

/// Fails on the old code: a `claim` that is a list is not the file's dict, so the merged one
/// was thrown away the same way.
#[test]
fn a_file_here_whose_claim_is_a_list_keeps_what_the_import_brings() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let here = HERE_NO_CLAIM.replace("\"nodes\"", "\"claim\": [], \"nodes\"");
    let doc = imported_onto(&store, "Right stick", RIGHT, &here, ONE_NAMED_BUTTON);
    assert_eq!(doc["claim"]["buttons"], serde_json::json!([1]));
    assert_eq!(doc["claim"]["friendly"]["button:1"], "Fire");
}

/// Fails on the old code: OSC's own file (as OSC writes it, no `claim`) lost Button 1 and both
/// names.
#[test]
fn importing_onto_osc_keeps_the_checked_control_and_names() {
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    store.kinds = [(UUID_OSC.to_owned(), "osc".to_owned())].into();
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", OSC_PACK_MODULE)]);
    let doc = imported_onto(&store, "OSC", UUID_OSC, OSC_HERE, &pack);
    assert_eq!(doc["claim"]["buttons"], serde_json::json!([1]), "{doc}");
    let names = &doc["claim"]["friendly"];
    assert_eq!(
        names["osc:aaaa0000000000000000000000000001"], "Lamp",
        "{doc}"
    );
    assert_eq!(names["button:1"], "Lamp button", "{doc}");
}

/// Fails on the old code: the Logical Device's own file never holds a `claim`, so the import's
/// checked control and name were lost.
#[test]
fn importing_onto_the_logical_device_keeps_the_checked_control_and_name() {
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    store.kinds = [(UUID_LOGICAL_DEVICE.to_owned(), "logical_device".to_owned())].into();
    let module = r#"{"kind": "control.hardware", "device": "Logical Device", "direction": "source", "claim": {"buttons": [1], "axes": [], "hats": [], "keys": [], "friendly": {"button:1": "Gear"}}}"#;
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let doc = imported_onto(
        &store,
        "Logical Device",
        UUID_LOGICAL_DEVICE,
        LOGICAL_HERE,
        &pack,
    );
    assert_eq!(doc["claim"]["buttons"], serde_json::json!([1]), "{doc}");
    assert_eq!(doc["claim"]["friendly"]["button:1"], "Gear", "{doc}");
    assert_eq!(
        doc["logical-device"]["controls"][0]["uid"], "cccc0000000000000000000000000001",
        "{doc}"
    );
}

/// An import that brings no checked control and no name adds no `claim` to a file that has
/// none (OSC's owner removes an empty one, `osc_files.rs`).
#[test]
fn an_import_that_brings_nothing_for_the_claim_adds_none() {
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    store.kinds = [(UUID_OSC.to_owned(), "osc".to_owned())].into();
    let module = r#"{"kind": "control.hardware", "device": "OSC", "claim": {"buttons": [], "axes": [], "hats": [], "keys": [], "friendly": {}}, "inputs": []}"#;
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let doc = imported_onto(&store, "OSC", UUID_OSC, OSC_HERE, &pack);
    assert!(doc.get("claim").is_none(), "{doc}");
}
