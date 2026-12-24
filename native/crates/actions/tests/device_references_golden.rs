// SPDX-License-Identifier: GPL-3.0-only

//! `health::device_references` (Swap's reference warnings) against the old program's
//! `swap_devices.device_references` on the unit tests' profile files
//! (`tests/testdata/device_references.json`, kept by hand).
//! Same rows in the same order: what holds the control, the device, the kind, the number.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_core::health::device_references;
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

const EXPECTED: &str = include_str!("testdata/device_references.json");

const PROFILES: [(&str, &str); 14] = [
    (
        "action_axis_delta_simple.xml",
        include_str!("../../../../test/unit/xml/action_axis_delta_simple.xml"),
    ),
    (
        "action_condition_complex.xml",
        include_str!("../../../../test/unit/xml/action_condition_complex.xml"),
    ),
    (
        "action_condition_simple.xml",
        include_str!("../../../../test/unit/xml/action_condition_simple.xml"),
    ),
    (
        "action_dual_axis_deadzone.xml",
        include_str!("../../../../test/unit/xml/action_dual_axis_deadzone.xml"),
    ),
    (
        "action_macro.xml",
        include_str!("../../../../test/unit/xml/action_macro.xml"),
    ),
    (
        "action_merge_axis.xml",
        include_str!("../../../../test/unit/xml/action_merge_axis.xml"),
    ),
    (
        "action_tempo_simple.xml",
        include_str!("../../../../test/unit/xml/action_tempo_simple.xml"),
    ),
    (
        "profile_auto_mapping_tool.xml",
        include_str!("../../../../test/unit/xml/profile_auto_mapping_tool.xml"),
    ),
    (
        "profile_hierarchy.xml",
        include_str!("../../../../test/unit/xml/profile_hierarchy.xml"),
    ),
    (
        "profile_mode_hierarchy.xml",
        include_str!("../../../../test/unit/xml/profile_mode_hierarchy.xml"),
    ),
    (
        "profile_parent_before_child.xml",
        include_str!("../../../../test/unit/xml/profile_parent_before_child.xml"),
    ),
    (
        "profile_realistic.xml",
        include_str!("../../../../test/unit/xml/profile_realistic.xml"),
    ),
    (
        "profile_simple.xml",
        include_str!("../../../../test/unit/xml/profile_simple.xml"),
    ),
    // Script variables bound to sticks (D-10-SWAP-SCRIPT-REFS); the script path is not read.
    (
        "profile_script_variable.xml",
        include_str!("../../../../test/unit/xml/profile_script_variable.xml"),
    ),
];

#[test]
fn the_references_match_what_python_finds() {
    gremlin_actions::registry::install();
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut mismatches = Vec::new();
    for (name, text) in PROFILES {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let model = ProfileModel::load(text, None, &LoadContext::default()).unwrap();
        let rust: Vec<(String, String, String, u128)> = device_references(&model)
            .into_iter()
            .map(|r| (r.label, r.device.to_uppercase(), r.kind, r.number))
            .collect();
        let python: Vec<(String, String, String, u128)> = expected[name]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row[0].as_str().unwrap().to_owned(),
                    row[1].as_str().unwrap().to_owned(),
                    row[2].as_str().unwrap().to_owned(),
                    row[3].as_u64().unwrap().into(),
                )
            })
            .collect();
        if rust != python {
            mismatches.push(format!("{name}:\n  python {python:?}\n  rust   {rust:?}"));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

/// A Merge Axis whose axis id is saved as a UUID: the old program's `int(uuid)` is the number
/// (`int(UUID("12345678-1234-5678-1234-567812345678"))`, run in the old program).
#[test]
fn an_axis_id_saved_as_a_uuid_is_its_128_bit_number() {
    gremlin_actions::registry::install();
    let (_, text) = PROFILES
        .iter()
        .find(|(n, _)| *n == "action_merge_axis.xml")
        .unwrap();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let at = text.find("<name>axis1-axis</name>").unwrap();
    let kind = text[..at].rfind("type=\"int\"").unwrap();
    let value = at + text[at..].find("<value>1</value>").unwrap();
    let mut changed = String::new();
    changed.push_str(&text[..kind]);
    changed.push_str("type=\"uuid\"");
    changed.push_str(&text[kind + "type=\"int\"".len()..value]);
    changed.push_str("<value>12345678-1234-5678-1234-567812345678</value>");
    changed.push_str(&text[value + "<value>1</value>".len()..]);
    let model = ProfileModel::load(&changed, None, &LoadContext::default()).unwrap();
    let numbers: Vec<u128> = device_references(&model)
        .into_iter()
        .filter(|r| r.label == "Merge Axis")
        .map(|r| r.number)
        .collect();
    assert_eq!(
        numbers,
        [24_197_857_161_011_715_162_171_839_636_988_778_104, 2]
    );
}
