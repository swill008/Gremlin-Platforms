// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): every kind's points in the registry match the converter's frozen table of
//! the old list tags (16 RB5: only the converter knows the old tags). `true-actions` is `true`,
//! `chain-0` is `1`, and so on.

use super::*;
use crate::action_registry;
use crate::converter::old_reader::{CHANGED_THE_VALUE, COMPASS, OLD_LISTS, ROOT};

fn settings_with(name: &str, value: &str) -> Element {
    profile_xml::parse_element(&action("x", "any", &prop("int", name, value))).expect("XML")
}

#[test]
fn every_kinds_points_match_the_old_list_tags() {
    for (kind, lists) in OLD_LISTS {
        if kind == ROOT {
            continue;
        }
        let points = action_registry::point_names(kind, &Element::new("action"));
        let converted: Vec<&str> = lists.iter().map(|(_, point)| *point).collect();
        let mut sorted = converted.clone();
        sorted.sort_unstable();
        let mut known: Vec<&str> = points.iter().map(String::as_str).collect();
        known.sort_unstable();
        assert_eq!(
            known, sorted,
            "{kind}: the registry's points are the old lists' points"
        );
        assert!(action_registry::get(kind).is_some(), "{kind} is declared");
    }
    let chain = action_registry::point_names("chain", &settings_with("steps", "3"));
    assert_eq!(
        chain,
        ["1", "2", "3"],
        "chain-0, chain-1, chain-2 are steps 1, 2, 3"
    );
    let eight = action_registry::point_names("hat-buttons", &settings_with("button-count", "8"));
    assert_eq!(eight, COMPASS, "the eight directions and Center");
    let four = action_registry::point_names("hat-buttons", &settings_with("button-count", "4"));
    assert!(four.iter().all(|p| COMPASS.contains(&p.as_str())));
}

/// 16 S17: the kinds the registry says change the value are among the old value changers (the
/// converter connects the actions after them from their out point).
#[test]
fn the_registrys_value_changers_changed_the_value_before() {
    for declaration in action_registry::all() {
        if declaration.changes_value {
            assert!(
                CHANGED_THE_VALUE.contains(&declaration.tag),
                "{} changes the value but the converter doesn't know it did",
                declaration.tag
            );
        }
    }
    assert!(
        action_registry::get("reference").is_none() && action_registry::get(ROOT).is_none(),
        "Reference and Root are not kinds any more (16 S310)"
    );
}
