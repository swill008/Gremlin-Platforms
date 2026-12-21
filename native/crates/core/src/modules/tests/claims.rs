// SPDX-License-Identifier: GPL-3.0-only

//! Claim reading: clean ids, kinds, keyboard claims and name comparison.

use std::collections::BTreeSet;
use std::fs;

use serde_json::json;

use super::{doc, stick, temp_folder, write_module, STICK};
use crate::event::{InputId, InputType, UUID_LOGICAL_DEVICE};
use crate::modules::{
    claim_allows_key, guid_key, is_gremlin_xbox_name, is_output_name, key_id, kind_of,
    module_direction, read_modules, stored_guid_key, vjoy_id_from_name, xbox_pad_of, Claim,
    Direction, GateSources, InputGate, Kind, UUID_OSC,
};

// test_module_claim.py::test_read_claim_gives_clean_ids
#[test]
fn read_claim_gives_clean_ids() {
    let claim = Claim::read(&doc(json!({"claim": {
        "buttons": [3, "1", 3, -2, "x", 0],
        "axes": [2.0, 1],
        "hats": [],
        "keys": [30, 30, 65566],
        "friendly": {"button:3": " Fire "}
    }})));
    assert_eq!(claim.buttons, BTreeSet::from([1, 3]));
    assert_eq!(claim.axes, BTreeSet::from([1, 2]));
    assert_eq!(claim.keys, vec![30, 30, 65566]);
    assert_eq!(claim.friendly(Kind::Button, 3), "Fire");
    assert_eq!(claim.friendly(Kind::Button, 4), "");
}

// test_module_claim.py::test_missing_claim_reads_as_empty, test_keys_alone_are_not_empty
#[test]
fn missing_claim_reads_as_empty_and_keys_count() {
    assert!(Claim::read(&doc(json!({}))).is_empty());
    assert!(Claim::read(&doc(json!({"claim": "bad"}))).is_empty());
    assert!(!Claim::read(&doc(json!({"claim": {"keys": [30]}}))).is_empty());
}

// test_module_claim.py::test_allows_and_ids_by_kind, test_kind_of_input_types_and_names
#[test]
fn allows_and_kinds() {
    let claim = Claim::read(&doc(
        json!({"claim": {"buttons": [1], "axes": [2], "hats": [3]}}),
    ));
    assert!(claim.allows(Kind::Button, 1));
    assert!(!claim.allows(Kind::Button, 2));
    assert!(claim.allows(Kind::Axis, 2));
    assert!(claim.allows(Kind::Hat, 3));
    assert_eq!(claim.ids(Kind::Axis), BTreeSet::from([2]));
    assert_eq!(kind_of(InputType::JoystickHat), Some(Kind::Hat));
    assert_eq!(kind_of(InputType::Keyboard), Some(Kind::Key));
    assert_eq!(kind_of(InputType::Mouse), None);
}

// test_keyboard_gate.py (key id, claimed / unclaimed, no saved claim, bare scan codes)
#[test]
fn keyboard_claims() {
    assert_eq!(key_id(0x1D, true), 0x1001D);
    let claim = Claim::read(&doc(json!({"claim": {"keys": [key_id(30, false)]}})));
    assert!(claim_allows_key(Some(&claim), 30, false));
    assert!(!claim_allows_key(Some(&claim), 31, false));
    let none = Claim::read(&doc(json!({"claim": {"keys": []}})));
    assert!(claim_allows_key(Some(&none), 31, false));
    let chosen = Claim::read(&doc(json!({"claim": {"keys": [], "keysChosen": true}})));
    assert!(!claim_allows_key(Some(&chosen), 31, false));
    let bare = Claim::read(&doc(json!({"claim": {"keys": [30]}})));
    assert!(claim_allows_key(Some(&bare), 30, true));
}

#[test]
fn guid_keys_compare_any_spelling() {
    assert_eq!(
        guid_key("{7E570001-0001-7E57-7E57-000000000001}"),
        guid_key(STICK)
    );
    assert_eq!(stored_guid_key(STICK), "7E57000100017E577E57000000000001");
}

#[test]
fn names_and_directions() {
    assert!(is_gremlin_xbox_name("Xbox 360 Controller"));
    assert!(is_gremlin_xbox_name("Xbox 360 2"));
    assert!(is_gremlin_xbox_name("xbox"));
    assert!(!is_gremlin_xbox_name("Xbox Wireless Controller"));
    assert!(is_output_name("vJoy 1"));
    assert_eq!(xbox_pad_of("Xbox 360 Controller"), 1);
    assert_eq!(xbox_pad_of("Xbox 360 3"), 3);
    assert_eq!(xbox_pad_of("Xbox pad 9"), 1);
    assert_eq!(vjoy_id_from_name("vJoy 1 (2)"), 1);
    assert_eq!(
        module_direction(&doc(json!({"direction": "Target"})), "x", "x"),
        Direction::Dest
    );
    assert_eq!(
        module_direction(&doc(json!({"device": "vJoy 2"})), "x", "x"),
        Direction::Dest
    );
    assert_eq!(
        module_direction(&doc(json!({})), "test_stick", "Test Stick"),
        Direction::Source
    );
}

// test_input_module_gate.py: claimed axis passes, unclaimed button dropped, dest vJoy
// never enters, OSC passes, unknown device dropped; test_logical_events_pass_gate.py.
#[test]
fn the_gate_passes_only_what_input_modules_claim() {
    let folder = temp_folder("gate");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "direction": "source",
               "boundGuidLocal": stored_guid_key(STICK),
               "claim": {"buttons": [1], "axes": [1]}}),
        Some(&stored_guid_key(STICK)),
    );
    write_module(
        &folder,
        "vJoy 1",
        json!({"device": "vJoy 1", "direction": "dest",
               "boundGuidLocal": "7E570101-0101-7E57-7E57-010000000001",
               "claim": {"buttons": [1]}}),
        Some("name:vjoy_1"),
    );
    write_module(&folder, "cache", json!({"device": "Nope"}), None);
    let modules = read_modules(&folder);
    assert_eq!(modules.len(), 2);
    let sources = GateSources {
        sticks: vec![stick()],
        ..GateSources::default()
    };
    let gate = InputGate::build(&modules, &sources);
    let b = |n| InputId::Index(n);
    assert!(gate.allows(STICK, InputType::JoystickAxis, &b(1)));
    assert!(gate.allows(STICK, InputType::JoystickButton, &b(1)));
    assert!(!gate.allows(STICK, InputType::JoystickButton, &b(2)));
    assert!(!gate.allows(STICK, InputType::JoystickHat, &b(1)));
    let vjoy = "7e570101-0101-7e57-7e57-010000000001";
    assert!(!gate.allows(vjoy, InputType::JoystickButton, &b(1)));
    assert!(gate.allows(UUID_OSC, InputType::JoystickButton, &b(9)));
    assert!(gate.allows(UUID_LOGICAL_DEVICE, InputType::JoystickAxis, &b(4)));
    assert!(!gate.allows(
        "12345678-0000-0000-0000-000000000000",
        InputType::JoystickButton,
        &b(1)
    ));
    assert!(!gate.allows("", InputType::JoystickButton, &b(1)));
    // A vJoy read back as an input passes unfiltered.
    let read_back = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![stick()],
            vjoys: vec![(1, vjoy.to_owned())],
            vjoy_as_input: BTreeSet::from([1]),
            ..GateSources::default()
        },
    );
    assert!(read_back.allows(vjoy, InputType::JoystickButton, &b(7)));
    let _ = fs::remove_dir_all(&folder);
}
