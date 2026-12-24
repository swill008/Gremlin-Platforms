// SPDX-License-Identifier: GPL-3.0-only

//! The Add Action Menu's kinds (05 S3, S4, S6, S8). Every test names a kind, so each installs the
//! registry first; each fails on today's code, which has no `offered_kinds` and keeps hand lists.

use serde_json::json;

use super::*;

fn registry() {
    crate::binding_pages::testkit::ensure_registry();
}

fn all_tags(menu: &OfferedKinds) -> Vec<&str> {
    menu.quick
        .iter()
        .chain(menu.groups.iter().flat_map(|g| g.kinds.iter()))
        .map(|k| k.tag.as_str())
        .collect()
}

/// A `match` over every heading: adding one without adding it to `HEADING_ORDER` stops compiling
/// here, and the test then checks the list holds each one once.
#[test]
fn every_heading_is_in_the_heading_order_once() {
    for heading in [
        Heading::MapTo,
        Heading::AxisAndHat,
        Heading::LogicAndTiming,
        Heading::Other,
    ] {
        match heading {
            Heading::MapTo | Heading::AxisAndHat | Heading::LogicAndTiming | Heading::Other => {}
        }
        assert_eq!(HEADING_ORDER.iter().filter(|h| **h == heading).count(), 1);
    }
}

#[test]
fn offered_kinds_keeps_the_persons_order_and_hides_a_hidden_kind() {
    registry();
    let priority = json!([["Macro", true], ["Map to vJoy", false], ["Chain", true]]);
    let menu = offered_kinds(Some(InputType::JoystickButton), true, &priority);
    assert_eq!(menu.quick.len(), 3);
    assert_eq!(menu.quick[0].tag, "macro");
    assert_eq!(menu.quick[1].tag, "chain");
    assert!(
        !all_tags(&menu).contains(&"map-to-vjoy"),
        "a hidden kind is not offered"
    );
    // A kind the list does not hold stays, after the listed ones.
    assert!(all_tags(&menu).contains(&"wait"));
}

#[test]
fn offered_kinds_does_not_repeat_the_quick_three_and_leaves_out_empty_headings() {
    registry();
    let menu = offered_kinds(Some(InputType::JoystickButton), true, &json!([]));
    assert_eq!(menu.quick.len(), 3);
    let grouped: Vec<&str> = menu
        .groups
        .iter()
        .flat_map(|g| g.kinds.iter().map(|k| k.tag.as_str()))
        .collect();
    for quick in &menu.quick {
        assert!(
            !grouped.contains(&quick.tag.as_str()),
            "{} repeats",
            quick.tag
        );
    }
    assert!(menu.groups.iter().all(|g| !g.kinds.is_empty()));
    let titles: Vec<&str> = menu.groups.iter().map(|g| g.title.as_str()).collect();
    let order: Vec<&str> = HEADING_ORDER.iter().map(|h| h.title()).collect();
    let mut seen = order.iter().filter(|t| titles.contains(t));
    for title in &titles {
        assert_eq!(seen.next(), Some(title), "headings keep their order");
    }
}

#[test]
fn offered_kinds_puts_wait_under_logic_and_timing_and_never_reference() {
    registry();
    let button = offered_kinds(Some(InputType::JoystickButton), false, &json!([]));
    let quick = OfferedGroup {
        title: "Quick".to_owned(),
        kinds: button.quick.clone(),
    };
    let logic = button
        .groups
        .iter()
        .chain(std::iter::once(&quick))
        .find(|g| g.kinds.iter().any(|k| k.tag == "wait"))
        .expect("Wait is offered to a button");
    assert!(
        logic.title == "Logic and Timing" || logic.title == "Quick",
        "{}",
        logic.title
    );
    assert!(
        !all_tags(&button).contains(&"map-to-vjoy"),
        "no vJoy output"
    );
    for tag in all_tags(&button) {
        assert!(tag != "reference" && tag != "root", "{tag}");
    }
    let axis = offered_kinds(Some(InputType::JoystickAxis), true, &json!([]));
    assert!(
        !all_tags(&axis).contains(&"wait"),
        "Wait is not for an axis"
    );
    let every = offered_kinds(None, true, &json!([]));
    assert_eq!(
        all_tags(&every).len(),
        gremlin_core::action_registry::all().len(),
        "Fits off lists every kind once"
    );
}

#[test]
fn a_damaged_list_gives_the_default_order_never_an_empty_menu() {
    registry();
    let damaged = json!([[["a list as a name"], true]]);
    let menu = offered_kinds(Some(InputType::JoystickButton), true, &damaged);
    assert!(!all_tags(&menu).is_empty());
    let fine = offered_kinds(Some(InputType::JoystickButton), true, &json!(7));
    assert!(!all_tags(&fine).is_empty());
}

#[test]
fn the_json_form_has_quick_and_groups() {
    registry();
    let menu = offered_kinds(Some(InputType::JoystickButton), true, &json!([]));
    let form = serde_json::to_value(&menu).unwrap();
    assert_eq!(form["quick"].as_array().unwrap().len(), 3);
    assert!(form["groups"][0]["title"].is_string());
    assert!(form["groups"][0]["kinds"][0]["tag"].is_string());
}

/// The JSON the menu has always been read in (`{quick: [{tag, name}], groups: [{title, kinds:
/// [{tag, name}]}]}`), written out by hand: serde's output for the same value must equal it.
#[test]
fn serde_gives_the_json_shape_the_panel_and_menus_read() {
    registry();
    let by_hand = |k: &OfferedKind| json!({"tag": k.tag, "name": k.name});
    for input in [
        None,
        Some(InputType::JoystickButton),
        Some(InputType::JoystickAxis),
        Some(InputType::JoystickHat),
    ] {
        let menu = offered_kinds(input, true, &json!([]));
        let expected = json!({
            "quick": menu.quick.iter().map(by_hand).collect::<Vec<_>>(),
            "groups": menu.groups.iter().map(|g| json!({
                "title": g.title,
                "kinds": g.kinds.iter().map(by_hand).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        });
        assert_eq!(serde_json::to_value(&menu).unwrap(), expected);
        assert!(!menu.quick.is_empty() && !menu.groups.is_empty());
    }
}

/// 05 S4, S9: Fits off (no input) is every kind, but a map to vJoy only when a vJoy output
/// exists. Fails on the code where `None` ignored `vjoy_output`.
#[test]
fn every_kind_without_a_vjoy_output_leaves_out_map_to_vjoy() {
    registry();
    assert!(!all_tags(&offered_kinds(None, false, &json!([]))).contains(&"map-to-vjoy"));
    assert!(all_tags(&offered_kinds(None, true, &json!([]))).contains(&"map-to-vjoy"));
}
