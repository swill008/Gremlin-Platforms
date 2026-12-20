// SPDX-License-Identifier: GPL-3.0-only
//! The conflict list (gripe list 2, item 10) over small fake Bindings folders. All of these fail
//! on the old code: the plugin has no `conflicts` method (every call answers `unknown_method`).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, result, started};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;

/// One slot as XML.
fn slot(
    tag: &str,
    device: &str,
    index: u32,
    key: &str,
    modifier: Option<(&str, u32, &str)>,
) -> String {
    match modifier {
        None => format!("    <{tag} Device=\"{device}\" DeviceIndex=\"{index}\" Key=\"{key}\" />\n"),
        Some((md, mi, mk)) => format!(
            "    <{tag} Device=\"{device}\" DeviceIndex=\"{index}\" Key=\"{key}\">\n      <Modifier Device=\"{md}\" DeviceIndex=\"{mi}\" Key=\"{mk}\" />\n    </{tag}>\n"
        ),
    }
}

/// A button command with one Primary control (and an empty Secondary).
fn button(id: &str, device: &str, index: u32, key: &str) -> String {
    format!(
        "  <{id}>\n{}    <Secondary Device=\"{{NoDevice}}\" Key=\"\" />\n  </{id}>\n",
        slot("Primary", device, index, key, None)
    )
}

fn root(body: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<Root PresetName=\"T\" MajorVersion=\"4\" MinorVersion=\"0\">\n{body}</Root>\n")
}

fn setup(name: &str, body: &str) -> Plugin {
    let (p, bindings, _) = started(name, &[]);
    fs::write(bindings.join("StartPreset.4.start"), "T\nT\nT\nT\n").unwrap();
    fs::write(bindings.join("T.4.0.binds"), root(body)).unwrap();
    p
}

fn pairs(p: &mut Plugin) -> Vec<Value> {
    let reply = call(p, "conflicts", json!({"devices": []}));
    result(&reply)["pairs"].as_array().unwrap().clone()
}

fn ids(pair: &Value) -> (String, String) {
    (
        pair["a"]["command"].as_str().unwrap().to_string(),
        pair["b"]["command"].as_str().unwrap().to_string(),
    )
}

#[test]
fn two_ship_commands_on_one_vjoy_button_conflict() {
    let body = button("YawLeftButton", "vJoy", 0, "Joy_5")
        + &button("YawRightButton", "vJoy", 0, "Joy_5")
        + &button("YawToRollButton", "vJoy", 0, "Joy_6");
    let mut p = setup("cf_same_area", &body);
    let list = pairs(&mut p);
    assert_eq!(list.len(), 1, "{list:?}");
    let mut got = [ids(&list[0]).0, ids(&list[0]).1];
    got.sort();
    assert_eq!(got, ["YawLeftButton", "YawRightButton"]);
    assert_eq!(list[0]["expected"], json!(false));
    assert_eq!(list[0]["control"], json!("vJoy 1 Button 5"));
    assert_eq!(list[0]["a"]["areaName"], json!("Ship"));
    assert!(list[0]["a"]["name"].is_string());
}

#[test]
fn areas_that_cannot_be_active_together_do_not_conflict_but_general_overlaps_all() {
    // Ship and SRV on one button: not at once. Ship and General: at once. SRV and SRV: at once.
    let body = button("YawLeftButton", "vJoy", 0, "Joy_5")
        + &button("SteerLeftButton", "vJoy", 0, "Joy_5")
        + &button("UI_Back", "vJoy", 0, "Joy_9")
        + &button("YawRightButton", "vJoy", 0, "Joy_9")
        + &button("SteerRightButton", "vJoy", 0, "Joy_12")
        + &button("BuggyRollLeftButton", "vJoy", 0, "Joy_12");
    let mut p = setup("cf_areas", &body);
    let list = pairs(&mut p);
    let mut got: Vec<(String, String)> = list
        .iter()
        .map(|x| {
            let (a, b) = ids(x);
            if a < b {
                (a, b)
            } else {
                (b, a)
            }
        })
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            (
                "BuggyRollLeftButton".to_string(),
                "SteerRightButton".to_string()
            ),
            ("UI_Back".to_string(), "YawRightButton".to_string()),
        ],
        "{list:?}"
    );
}

#[test]
fn one_command_using_a_control_twice_is_not_a_conflict() {
    let body = "  <YawLeftButton>\n".to_string()
        + &slot("Primary", "vJoy", 0, "Joy_5", None)
        + &slot("Secondary", "vJoy", 0, "Joy_5", None)
        + "  </YawLeftButton>\n";
    let mut p = setup("cf_self", &body);
    assert!(pairs(&mut p).is_empty());
}

#[test]
fn a_combination_conflicts_only_with_the_same_combination() {
    let combo = |id: &str, key: &str, modifier: &str| {
        format!(
            "  <{id}>\n{}    <Secondary Device=\"{{NoDevice}}\" Key=\"\" />\n  </{id}>\n",
            slot("Primary", "vJoy", 0, key, Some(("vJoy", 0, modifier)))
        )
    };
    let body = button("YawLeftButton", "vJoy", 0, "Joy_4")
        + &combo("YawRightButton", "Joy_4", "Joy_12")
        + &combo("YawToRollButton", "Joy_4", "Joy_12")
        + &combo("PitchUpButton", "Joy_4", "Joy_13");
    let mut p = setup("cf_combo", &body);
    let list = pairs(&mut p);
    assert_eq!(
        list.len(),
        1,
        "only the two identical combinations: {list:?}"
    );
    let (a, b) = ids(&list[0]);
    let mut got = [a, b];
    got.sort();
    assert_eq!(got, ["YawRightButton", "YawToRollButton"]);
    assert!(list[0]["control"].as_str().unwrap().contains("Button 4"));
}

#[test]
fn mouse_buttons_are_compared() {
    let body = button("YawLeftButton", "Mouse", 0, "Mouse_1")
        + &button("YawRightButton", "Mouse", 0, "Mouse_1")
        + &button("YawToRollButton", "Mouse", 0, "Mouse_2");
    let mut p = setup("cf_mouse", &body);
    assert_eq!(pairs(&mut p).len(), 1);
}

#[test]
fn a_whole_axis_conflicts_with_half_of_it_but_two_halves_do_not() {
    let axis = |id: &str, key: &str| {
        format!(
            "  <{id}>\n{}  </{id}>\n",
            slot("Binding", "vJoy", 0, key, None)
        )
    };
    let body = axis("YawAxisRaw", "Joy_RXAxis")
        + &button("YawLeftButton", "vJoy", 0, "Pos_Joy_RXAxis")
        + &button("YawRightButton", "vJoy", 0, "Neg_Joy_RXAxis");
    let mut p = setup("cf_axis", &body);
    let list = pairs(&mut p);
    assert_eq!(
        list.len(),
        2,
        "whole vs each half, halves not together: {list:?}"
    );
    assert!(list
        .iter()
        .all(|x| x["why"].as_str().unwrap().contains("axis")));
    assert!(list
        .iter()
        .all(|x| ids(x).0 == "YawAxisRaw" || ids(x).1 == "YawAxisRaw"));
}

#[test]
fn interface_commands_are_marked_expected_and_counted_apart() {
    let body = button("UI_Up", "vJoy", 0, "Joy_1")
        + &button("UI_Down", "vJoy", 0, "Joy_1")
        + &button("YawLeftButton", "vJoy", 0, "Joy_2")
        + &button("YawRightButton", "vJoy", 0, "Joy_2");
    let mut p = setup("cf_expected", &body);
    let reply = call(&mut p, "conflicts", json!({"devices": []}));
    let r = result(&reply);
    let list = r["pairs"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    let expected: Vec<bool> = list
        .iter()
        .map(|x| x["expected"].as_bool().unwrap())
        .collect();
    assert_eq!(expected.iter().filter(|e| **e).count(), 1, "{list:?}");
    assert_eq!(r["count"], json!(1));
    assert_eq!(r["expectedCount"], json!(1));
    let ui = list.iter().find(|x| x["expected"] == json!(true)).unwrap();
    assert!(ids(ui).0.starts_with("UI_"));
}

#[test]
fn already_used_still_answers_the_same_after_the_overlap_rule_is_shared() {
    let body = button("YawLeftButton", "vJoy", 0, "Joy_5")
        + &button("SteerLeftButton", "vJoy", 0, "Joy_5");
    let mut p = setup("cf_in_use", &body);
    let control = json!({"kind": "button", "id": 5, "isVjoy": true, "vjoyId": 1});
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": control, "area": "ship"}),
    );
    let used = result(&reply)["used"].as_array().unwrap().clone();
    assert_eq!(used.len(), 1, "SRV is not active with Ship: {used:?}");
    assert_eq!(used[0]["command"], json!("YawLeftButton"));
}
