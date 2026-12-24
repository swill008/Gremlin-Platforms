// SPDX-License-Identifier: GPL-3.0-only

//! RF-5 on the Device Pack's way in: the pack's ids are found and given new ones through the one
//! list of ids, whatever their form, as every other way in finds them (08 S69, 04 S72, S73).

use super::*;
use crate::flow::connections_of;
use crate::profile_model::actions::et_tostring;

const MINE: &str = "12345678-1234-1234-1234-1234567890ab";
const PACK_DEVICE: &str = "97b77b40-07d8-11f0-8028-444553540000";
/// The box the device's kept input in Combat reaches, the same in the pack: it stays shared.
const SHARED: &str = "11111111-1111-4111-8111-111111111111";
/// A box a kept input reaches; the pack has another box with this id, written without hyphens.
const OTHER_BOX: &str = "44444444-4444-4444-8444-444444444444";
const KEPT_START: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const KEPT_CONNECTION: &str = "cccccccc-0000-4000-8000-000000000001";
/// A kept connection id that is a word with a UUID in it.
const KEPT_COPY: &str = "cccccccc-0000-4000-8000-000000000003-copy";

fn an_input(mode: &str, number: i64, start: &str, connection: &str, to: &str) -> String {
    format!(
        "<input><device-id>{PACK_DEVICE}</device-id><input-type>button</input-type><mode>{mode}</mode><input-id>{number}</input-id><binding id=\"{start}\"><behavior>button</behavior><connect id=\"{connection}\" to=\"{to}\"/></binding></input>"
    )
}

fn a_vjoy_box(id: &str, vjoy: i64) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>{vjoy}</value></property></action>"
    )
}

/// Every start id and every connection id in the profile, each as often as it is there.
fn start_and_connection_ids(profile: &ProfileModel) -> (Vec<String>, Vec<String>) {
    let mut starts = Vec::new();
    let mut connections = Vec::new();
    for binding in profile.inputs().flat_map(|i| &i.bindings) {
        starts.push(binding.id.clone());
        connections.extend(binding.connections.iter().map(|c| c.id.clone()));
    }
    for action in profile.library() {
        connections.extend(connections_of(action).into_iter().map(|c| c.id));
    }
    (starts, connections)
}

fn twice(ids: &[String]) -> Vec<&String> {
    ids.iter()
        .filter(|id| ids.iter().filter(|other| other == id).count() > 1)
        .collect()
}

/// A hand-edited pack writes a start or connection id without hyphens, as a plain word or as a word
/// with a UUID in it, equal to one of a kept input's, and a box id without hyphens equal to a box a
/// kept input reaches; one box is shared, so the import keeps that box's id. After the import no two
/// starts or connections share an id, the kept inputs keep theirs, and the pack's connection names
/// the pack's box, not the one already here. Fails on the old code: the Device Pack found ids by
/// UUID text, so the hyphenless and word ids were added as they were (two starts and two
/// connections with one id) and the hyphenless box was never carried (the connection linked to the
/// profile's box).
#[test]
fn a_pack_id_in_another_form_equal_to_a_kept_one_gets_a_fresh_id() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mut profile = empty_profile();
    profile.add_mode("Combat").unwrap();
    let kept = [
        an_input("Combat", 1, KEPT_START, KEPT_CONNECTION, SHARED),
        an_input("Combat", 2, "s2", "k2", OTHER_BOX),
        an_input("Combat", 3, "fire", KEPT_COPY, SHARED),
    ];
    let boxes = [
        WIRE_ACTION.to_owned(),
        WIRE_CHILD.to_owned(),
        a_vjoy_box(OTHER_BOX, 1),
    ];
    profile
        .add_inputs(MINE, &kept, &boxes, &HashSet::new())
        .unwrap();
    let kept_before: Vec<_> = profile.inputs().cloned().collect();
    let bare = |id: &str| id.replace('-', "");
    let default = serde_json::json!({
        "name": "Default",
        "inputs": [
            an_input("Default", 1, &bare(KEPT_START), &bare(KEPT_CONNECTION), SHARED),
            an_input("Default", 2, "s9", "k9", &bare(OTHER_BOX)),
            an_input("Default", 3, "fire", KEPT_COPY, SHARED),
        ],
    });
    let wires = serde_json::json!({
        "modes": [default],
        "actions": [WIRE_ACTION, WIRE_CHILD, a_vjoy_box(&bare(OTHER_BOX), 3)],
        "tree": {"Default": ""},
    })
    .to_string();
    let out = imp.apply_zip(
        &simple_pack(SIMPLE_MODULE, &wires),
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(out.wires.is_some(), "{}", out.report);
    let (starts, connections) = start_and_connection_ids(&profile);
    assert!(twice(&starts).is_empty(), "starts: {starts:?}");
    assert!(
        twice(&connections).is_empty(),
        "connections: {connections:?}"
    );
    // The kept inputs are as they were.
    for input in &kept_before {
        assert!(profile.inputs().any(|i| i == input), "{input:?}");
    }
    let start_of = |number: &str| {
        profile
            .inputs()
            .find(|i| i.mode == "Default" && i.input_id == number)
            .map(|i| i.bindings[0].clone())
            .unwrap()
    };
    // The shared box keeps its id; the pack's own box is carried under a new one.
    assert_eq!(start_of("1").connections[0].to, SHARED);
    assert_eq!(start_of("3").connections[0].to, SHARED);
    let to = start_of("2").connections[0].to.clone();
    assert_ne!(
        to, OTHER_BOX,
        "the pack's connection names the box already here"
    );
    let carried = profile.action(&to).expect("the pack's box is carried");
    assert!(
        et_tostring(carried).contains("<value>3</value>"),
        "{}",
        et_tostring(carried)
    );
    let here = profile.action(OTHER_BOX).unwrap();
    assert!(et_tostring(here).contains("<value>1</value>"));
}
