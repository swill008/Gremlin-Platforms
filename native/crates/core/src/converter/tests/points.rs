// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): every kind's points in the registry match the converter's frozen table of
//! the old list tags (16 RB5: only the converter knows the old tags). `true-actions` is `true`,
//! `chain-0` is `1`, and so on.

use super::*;
use crate::action_registry;
use crate::converter::old_reader::{CHANGED_THE_VALUE, COMPASS, OLD_LISTS, ROOT};

/// The old tags and their points, written out here (box review E-7): a swapped pair in the
/// converter's table fails, which a compare of sorted sets can't see.
const EXPECTED: [(&str, &str, &str); 15] = [
    ("axis-delta", "positive-actions", "positive"),
    ("axis-delta", "negative-actions", "negative"),
    ("condition", "true-actions", "true"),
    ("condition", "false-actions", "false"),
    ("double-tap", "single-actions", "single"),
    ("double-tap", "double-actions", "double"),
    ("dual-axis-deadzone", "output1-actions", "first"),
    ("dual-axis-deadzone", "output2-actions", "second"),
    ("merge-axis", "actions", "out"),
    ("root", "actions", "out"),
    ("smart-toggle", "actions", "out"),
    ("split-axis", "lower-actions", "lower"),
    ("split-axis", "upper-actions", "upper"),
    ("tempo", "short-actions", "short"),
    ("tempo", "long-actions", "long"),
];

/// E-7: each old list, found by its tag, becomes the connections of its own point: every kind
/// with one Map to vJoy per list, a different button each, lists written last tag first.
#[test]
fn each_old_list_becomes_the_connections_of_its_point() {
    for (kind, lists) in OLD_LISTS {
        if kind == ROOT {
            continue;
        }
        let mut body = String::new();
        let mut outputs = Vec::new();
        for (n, (tag, _)) in lists.iter().enumerate().rev() {
            let id = format!("v{n}");
            body.push_str(&list(tag, &[id.as_str()]));
            outputs.push(vjoy(&id, u32::try_from(n + 1).expect("small")));
        }
        let mut actions = vec![root("r1", "", &["k1"]), action("k1", kind, &body)];
        actions.extend(outputs);
        let old = profile(16, &[input("axis", "1", "Default", &["r1"])], &actions);
        let (_, new) = converted(&old);
        for (n, (tag, _)) in lists.iter().enumerate() {
            let point = EXPECTED
                .iter()
                .find(|(k, t, _)| *k == kind && t == tag)
                .map(|(_, _, p)| *p)
                .expect("an expected point");
            let to: Vec<String> = outs(&new, "k1", point).into_iter().map(|c| c.to).collect();
            assert_eq!(to, [format!("v{n}")], "{kind}: {tag} becomes {point}");
        }
    }
}

fn settings_with(name: &str, value: &str) -> Element {
    profile_xml::parse_element(&action("x", "any", &prop("int", name, value))).expect("XML")
}

#[test]
fn every_kinds_points_match_the_old_list_tags() {
    let table: Vec<(&str, &str, &str)> = OLD_LISTS
        .iter()
        .flat_map(|(kind, lists)| lists.iter().map(|(tag, point)| (*kind, *tag, *point)))
        .collect();
    assert_eq!(
        table, EXPECTED,
        "each old tag becomes its own point, in the kind's order"
    );
    for (kind, lists) in OLD_LISTS {
        if kind == ROOT {
            continue;
        }
        let points = action_registry::point_names(kind, &Element::new("action"));
        let converted: Vec<&str> = lists.iter().map(|(_, point)| *point).collect();
        let known: Vec<&str> = points.iter().map(String::as_str).collect();
        assert_eq!(
            known, converted,
            "{kind}: the registry's points are the old lists' points, in order"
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
