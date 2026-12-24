// SPDX-License-Identifier: GPL-3.0-only

//! Importing boxes, connections and places (08 S69, S148; 04 S72; 16 S97), and the OSC
//! Feedback rows that name the boxes (09 S158; 16 S311, S312). A child of `tests`, for its rig.

use super::*;
use crate::flow::xml::{connections_of, place_of};
use crate::flow::Place;

const A: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const B: &str = "bbbbbbbb-0000-4000-8000-00000000000b";
const NEW_A: &str = "aaaaaaaa-9999-4999-8999-99999999999a";

/// Every start id, connection id and box id of the profile, each as often as it is there.
fn every_id(profile: &ProfileModel) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for binding in profile.inputs().flat_map(|i| &i.bindings) {
        ids.push(binding.id.clone());
        ids.extend(binding.connections.iter().map(|c| c.id.clone()));
    }
    for action in profile.library() {
        ids.push(action.attribute("id").unwrap_or_default().to_owned());
        ids.extend(connections_of(action).into_iter().map(|c| c.id));
    }
    ids
}

/// 08 S69, 04 S72, 08 S148: a file imported onto a second device whose ids are all taken (the
/// same file is on another device already) gives every box, connection and start a new id, so
/// none clashes, and the boxes keep their shape below what is there; each copy's connections lead to its own
/// copies. Old code: the file's `<connect>`s and `<binding>`s couldn't be read, and only box ids
/// were looked at, so a connection or start id was added twice.
#[test]
fn an_import_gives_taken_boxes_connections_and_starts_new_ids_and_keeps_places() {
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut profile = empty_profile();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    for (name, guid) in [("Third stick", THIRD), ("Right stick", RIGHT)] {
        let out = PackImport::new(&store, &NoWorld).apply_zip(
            &pack,
            name,
            &selection(&["wire:Default"]),
            Some(&mut profile),
            false,
            guid,
        );
        assert!(out.ok, "{}", out.error);
    }
    let ids = every_id(&profile);
    let distinct: HashSet<&String> = ids.iter().collect();
    assert_eq!(distinct.len(), ids.len(), "an id is there twice: {ids:?}");
    // Two copies of each box: the Smart Toggle and the Map to vJoy.
    assert_eq!(profile.library().len(), 4);
    let toggles: Vec<&Element> = profile
        .library()
        .iter()
        .filter(|a| a.attribute("type") == Some("smart-toggle"))
        .collect();
    assert_eq!(toggles.len(), 2);
    // The file's place is its profile's world point (16 S97, D-16-NO-BANDS): each import's block
    // lands below everything from the left edge (the first at the top left), the second below the
    // first.
    let at: Vec<Place> = toggles.iter().map(|t| place_of(t).unwrap()).collect();
    use crate::flow_layout::{BOX, LEFT, TOP, UNDER_ROW};
    assert_eq!(at[0], Place { x: LEFT, y: TOP }, "{at:?}");
    assert_eq!(at[1].x, LEFT, "{at:?}");
    assert!(at[1].y >= TOP + BOX.h + UNDER_ROW, "{at:?}");
    // Each device's starts lead to its own toggle, and each toggle to its own Map to vJoy.
    let right = parse_guid(RIGHT).unwrap();
    let third = parse_guid(THIRD).unwrap();
    let first_of = |device: &str| -> HashSet<String> {
        profile
            .inputs()
            .filter(|i| i.device_id == device)
            .flat_map(|i| &i.bindings)
            .flat_map(|b| b.connections.iter().map(|c| c.to.clone()))
            .collect()
    };
    let (on_right, on_third) = (first_of(&right), first_of(&third));
    assert_eq!(on_right.len(), 1, "{on_right:?}");
    assert_eq!(on_third.len(), 1, "{on_third:?}");
    assert_ne!(on_right, on_third);
    let after: Vec<String> = toggles
        .iter()
        .flat_map(|t| connections_of(t).into_iter().map(|c| c.to))
        .collect();
    assert_eq!(after.len(), 2);
    assert_ne!(after[0], after[1]);
}

/// 09 S158, 16 S311, S312: a Feedback row that names the copies of a split box (`actions`)
/// keeps the list through the cleaner and follows a box that got a new id, as a row naming one
/// box (`action`) does; a row of another kind is left alone. Old code: the cleaner dropped
/// `actions` and the id move read `action` only.
#[test]
fn a_feedback_row_naming_copies_survives_the_cleaner_and_follows_new_ids() {
    let raw = serde_json::json!([
        {"id": "f1", "source": {"kind": "action_state", "actions": [A.to_uppercase(), B]}},
        {"id": "f2", "source": {"kind": "action_state", "action": A}},
        {"id": "f3", "source": {"kind": "mode", "device": "Default"}},
    ]);
    let mut made = 0;
    let rows = crate::osc_files::clean_feedback(Some(&raw), &mut || {
        made += 1;
        Ok(format!("made{made}"))
    })
    .unwrap();
    assert_eq!(
        rows[0]["source"]["actions"],
        serde_json::json!([A.to_uppercase(), B])
    );
    assert!(rows[0]["source"].get("action").is_none());
    let mut doc = Doc::new();
    doc.insert(
        "feedback".into(),
        Value::Array(rows.into_iter().map(Value::Object).collect()),
    );
    let moved = feedback_moved(&doc, &[(A.to_owned(), NEW_A.to_owned())]);
    let rows = moved["feedback"].as_array().unwrap();
    assert_eq!(rows[0]["source"]["actions"], serde_json::json!([NEW_A, B]));
    assert_eq!(rows[1]["source"]["action"], NEW_A);
    assert_eq!(rows[2], doc["feedback"][2]);
}
