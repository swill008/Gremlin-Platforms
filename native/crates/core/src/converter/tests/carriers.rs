// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the other carriers of bindings (16 S279, S302, S306, S311-S313): Device Packs
//! and Library configurations found by their shape whatever their number, recovery copies, History
//! entries in memory, and OSC's Feedback rows.

use serde_json::{json, Value};

use super::*;
use crate::converter::check::same_meaning_roots;
use crate::converter::convert::{convert_osc, wires_root};
use crate::converter::{
    convert_pack, convert_recovery, convert_snapshot, is_old_layout_pack, is_old_layout_recovery,
    same_meaning, ConvertError,
};
use crate::device_zip::{GMAP_JSON, WIRES_ENTRY};
use crate::profile_model::InputSnapshot;
use crate::stores::{PackMembers, RecoveryCopy, GMAP_VERSION};

fn old_blocks() -> (String, Vec<String>) {
    (
        input("button", "1", "Default", &["r1"]),
        vec![
            root("r1", "Fire", &["t1"]),
            tempo("t1", &["v1"], &["v2"]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    )
}

/// A pack of `number` (None: no number) holding `inputs` and `actions` blocks.
fn pack(number: Option<i64>, inputs: &[String], actions: &[String]) -> Vec<u8> {
    let mut label = json!({"format": "gremlin-device", "device": "Left stick"});
    if let Some(number) = number {
        label["version"] = json!(number);
    }
    let wires = json!({
        "modes": [{"name": "Default", "lines": ["Button 1"], "inputs": inputs}],
        "actions": actions,
        "tree": {},
    });
    PackMembers {
        members: vec![
            (GMAP_JSON.to_owned(), label.to_string().into_bytes()),
            ("module.json".to_owned(), b"{}".to_vec()),
            (WIRES_ENTRY.to_owned(), wires.to_string().into_bytes()),
        ],
    }
    .write()
    .expect("a zip")
}

fn member(bytes: &[u8], name: &str) -> Value {
    let pack = PackMembers::read(bytes).expect("a pack");
    let (_, data) = pack
        .members
        .iter()
        .find(|(n, _)| n == name)
        .expect("the member");
    serde_json::from_slice(data).expect("JSON")
}

/// 16 S279, 08 S55: a pack is the old layout by its shape, with no number or number 2, and is
/// written with the new pack number; a pack of number 2 with no bindings is read as it is.
#[test]
fn a_pack_is_found_by_its_shape_and_written_with_the_new_number() {
    let (input, actions) = old_blocks();
    for number in [None, Some(2)] {
        let old = pack(number, std::slice::from_ref(&input), &actions);
        assert!(is_old_layout_pack(&old), "found with number {number:?}");
        let (new, kept) = convert_pack(&old, &mut counter()).expect("converts");
        assert!(kept.is_empty());
        assert!(!is_old_layout_pack(&new), "not found again");
        assert_eq!(member(&new, GMAP_JSON)["version"], json!(GMAP_VERSION));
        let old_root = wires_root(&member(&old, WIRES_ENTRY)).expect("old blocks");
        let new_wires = member(&new, WIRES_ENTRY);
        let new_root = wires_root(&new_wires).expect("new blocks");
        same_meaning_roots(&old_root, &new_root).expect("same meaning");
        assert_eq!(
            new_wires["modes"][0]["lines"],
            json!(["Button 1"]),
            "the rest stays"
        );
        assert!(new_wires["modes"][0]["inputs"][0]
            .as_str()
            .is_some_and(|b| b.contains("<binding id=\"r1\"")));
    }
    let empty = pack(Some(2), &[], &[]);
    assert!(!is_old_layout_pack(&empty), "no bindings: read as it is");
    assert_eq!(
        convert_pack(&empty, &mut counter()),
        Err(ConvertError::NotOldLayout)
    );
}

/// 16 S279: the old pack kept for the converter (number 1) converts.
#[test]
fn the_old_pack_fixture_converts() {
    let old = fixture("imp1_pack_v1.gmap");
    assert!(is_old_layout_pack(&old));
    let (new, _) = convert_pack(&old, &mut counter()).expect("converts");
    assert!(!is_old_layout_pack(&new));
    let old_root = wires_root(&member(&old, WIRES_ENTRY)).expect("old blocks");
    let new_root = wires_root(&member(&new, WIRES_ENTRY)).expect("new blocks");
    same_meaning_roots(&old_root, &new_root).expect("same meaning");
    let names = |bytes: &[u8]| -> Vec<String> {
        PackMembers::read(bytes)
            .expect("a pack")
            .members
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    };
    assert_eq!(names(&new), names(&old), "every part is kept");
}

/// 16 S306, 04 S94: a recovery copy in the old layout is found by its inner profile and
/// converted; its path and time stay.
#[test]
fn a_recovery_copy_is_converted_inside() {
    let (input, actions) = old_blocks();
    let copy = RecoveryCopy {
        path: "C:/Profiles/Flight.xml".to_owned(),
        saved_at: "2026-12-23T10:00:00".to_owned(),
        xml: profile(16, &[input], &actions),
    };
    let old = copy.write();
    assert!(is_old_layout_recovery(&old));
    let (new, _) = convert_recovery(&old, &mut counter()).expect("converts");
    assert!(!is_old_layout_recovery(&new));
    let back = RecoveryCopy::read(&new).expect("a recovery copy");
    assert_eq!(back.path, copy.path);
    assert_eq!(back.saved_at, copy.saved_at);
    same_meaning(&copy.xml, &back.xml).expect("same meaning");
}

/// 16 S302: an old History entry's input is converted in memory: the input with its start, and
/// every box it reaches, each once, in reach order.
#[test]
fn a_history_entry_is_converted_in_memory() {
    let (input, actions) = old_blocks();
    let old = InputSnapshot { input, actions };
    let new = convert_snapshot(&old, &mut counter()).expect("converts");
    assert!(new.input.contains("<binding id=\"r1\""), "{}", new.input);
    assert!(!new.input.contains("action-configuration"));
    let kinds: Vec<String> = new
        .actions
        .iter()
        .map(|a| {
            profile_xml::parse_element(a)
                .expect("XML")
                .attribute("type")
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    assert_eq!(kinds, ["tempo", "map-to-vjoy", "map-to-vjoy"]);
    assert_eq!(
        convert_snapshot(&new, &mut counter()),
        Err(ConvertError::NotOldLayout),
        "a new entry is left alone"
    );
}

/// 16 S311-S313: a Feedback row naming a split Tempo names every copy (`actions`); the other
/// rows and settings stay; no split, no change.
#[test]
fn an_osc_row_naming_a_split_action_names_every_copy() {
    let file = json!({
        "server": {"port": 9000},
        "feedback": [
            {"name": "Tempo light", "source": {"kind": "action_state", "device": "d", "input": "i", "action": "t1"}},
            {"name": "Mode", "source": {"kind": "mode"}},
        ],
    })
    .to_string();
    let copies = HashMap::from([("t1".to_owned(), vec!["t1".to_owned(), "n5".to_owned()])]);
    let new = convert_osc(&file, &copies)
        .expect("reads")
        .expect("a row changes");
    let new: Value = serde_json::from_str(&new).expect("JSON");
    let source = &new["feedback"][0]["source"];
    assert_eq!(source["actions"], json!(["t1", "n5"]));
    assert!(source.get("action").is_none(), "never both");
    assert_eq!(new["feedback"][1]["source"], json!({"kind": "mode"}));
    assert_eq!(new["server"], json!({"port": 9000}));
    assert_eq!(convert_osc(&file, &HashMap::new()), Ok(None));
}
