// SPDX-License-Identifier: GPL-3.0-only

//! The registry as the QML reads it. No Qt.

use serde_json::Value;

use super::*;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/action_registry.json");

/// 16 S47: `kindsJson` holds every kind in the JSON form of the golden registry table, with the
/// heading's words added (fails today: no such model).
#[test]
fn kinds_json_has_every_kind_in_the_json_form() {
    crate::binding_pages::testkit::ensure_registry();
    let have: Vec<Value> = serde_json::from_str(&kinds_json()).unwrap();
    let want: Vec<Value> = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(have.len(), want.len());
    for (have, want) in have.iter().zip(&want) {
        let mut have = have.clone();
        let title = have
            .as_object_mut()
            .unwrap()
            .remove("heading_title")
            .unwrap();
        assert_eq!(&have, want, "{}", want["tag"]);
        let heading = want["heading"].as_str().unwrap();
        let expect = match heading {
            "map_to" => "Map to",
            "axis_and_hat" => "Axis and Hat",
            "logic_and_timing" => "Logic and Timing",
            "other" => "Other",
            other => panic!("heading {other}"),
        };
        assert_eq!(title, expect);
    }
}

#[test]
fn the_headings_are_in_the_menus_order() {
    let headings: Vec<Value> = serde_json::from_str(&headings_json()).unwrap();
    let words: Vec<(&str, &str)> = headings
        .iter()
        .map(|h| (h["heading"].as_str().unwrap(), h["title"].as_str().unwrap()))
        .collect();
    assert_eq!(
        words,
        [
            ("map_to", "Map to"),
            ("axis_and_hat", "Axis and Hat"),
            ("logic_and_timing", "Logic and Timing"),
            ("other", "Other")
        ]
    );
}
