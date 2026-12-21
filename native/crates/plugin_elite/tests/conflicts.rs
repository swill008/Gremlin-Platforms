// SPDX-License-Identifier: GPL-3.0-only
//! The conflict list (S34) over small fake Bindings folders and two real keybinds files. The first
//! tests failed on the code before the `conflicts` method (every call answered `unknown_method`);
//! the ones marked "(S34 rule)" fail on the code before the VoidCompass / EliteIntel rule
//! (General overlapped every area, so a key shared between situations was a pair; no `kind`,
//! `context` or hold).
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
    assert_eq!(list[0]["kind"], json!("clash"));
    assert_eq!(list[0]["context"], json!("Ship"));
    assert_eq!(list[0]["control"], json!("vJoy 1 Button 5"));
    assert_eq!(list[0]["a"]["areaName"], json!("Ship"));
    assert!(list[0]["a"]["name"].is_string());
    // S34: each side's control sign rides along, so a rebind makes a different Keep Both key.
    assert!(
        list[0]["signA"].as_str().is_some_and(|t| !t.is_empty()),
        "{list:?}"
    );
    assert!(
        list[0]["signB"].as_str().is_some_and(|t| !t.is_empty()),
        "{list:?}"
    );
}

#[test]
fn only_commands_of_one_situation_conflict() {
    // (S34 rule) Ship and SRV on one button: never at once. A panel key and a ship key: the panel
    // reads its keys, so not at once (on the old code General overlapped everything: a pair).
    // SRV and SRV: at once.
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
        [(
            "BuggyRollLeftButton".to_string(),
            "SteerRightButton".to_string()
        )],
        "{list:?}"
    );
    assert_eq!(list[0]["context"], json!("SRV"));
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
fn two_interface_commands_on_one_control_conflict() {
    // (S34 rule) Two panel keys on one control are both read by the focused panel: a clash, no
    // longer an "expected" pair counted apart (the old reply had `expected: true` and no `kind`).
    let body = button("UI_Up", "vJoy", 0, "Joy_1")
        + &button("UI_Down", "vJoy", 0, "Joy_1")
        + &button("YawLeftButton", "vJoy", 0, "Joy_2")
        + &button("YawRightButton", "vJoy", 0, "Joy_2");
    let mut p = setup("cf_expected", &body);
    let reply = call(&mut p, "conflicts", json!({"devices": []}));
    let r = result(&reply);
    let list = r["pairs"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(r["count"], json!(2));
    let ui = list.iter().find(|x| ids(x).0.starts_with("UI_")).unwrap();
    assert_eq!(ui["kind"], json!("clash"));
    assert_eq!(ui["context"], json!("Interface Mode (UI panels)"));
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

/// A button command with one keyboard Primary (and optionally `<Hold Value="1" />`).
fn key(id: &str, k: &str, hold: bool) -> String {
    let hold = if hold {
        "\n      <Hold Value=\"1\" />\n    "
    } else {
        ""
    };
    let primary = if hold.is_empty() {
        format!("    <Primary Device=\"Keyboard\" Key=\"{k}\" />\n")
    } else {
        format!("    <Primary Device=\"Keyboard\" Key=\"{k}\">{hold}</Primary>\n")
    };
    format!("  <{id}>\n{primary}    <Secondary Device=\"{{NoDevice}}\" Key=\"\" />\n  </{id}>\n")
}

fn sorted_ids(list: &[Value]) -> Vec<(String, String)> {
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
    got
}

/// A started plugin whose Active keybinds is a copy of a real file.
fn setup_real(name: &str, preset: &str, file: &std::path::Path) -> Plugin {
    let (p, bindings, _) = started(name, &[]);
    fs::write(
        bindings.join("StartPreset.4.start"),
        format!("{preset}\n{preset}\n{preset}\n{preset}\n"),
    )
    .unwrap();
    fs::copy(file, bindings.join(format!("{preset}.4.2.binds"))).unwrap();
    p
}

fn listing(list: &[Value]) -> String {
    list.iter()
        .map(|x| {
            format!(
                "{} | {} ({}) + {} ({}) | {} | {}",
                x["control"].as_str().unwrap(),
                x["a"]["name"].as_str().unwrap(),
                x["a"]["command"].as_str().unwrap(),
                x["b"]["name"].as_str().unwrap(),
                x["b"]["command"].as_str().unwrap(),
                x["kind"].as_str().unwrap(),
                x["context"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn frontier_default_sharing_is_not_a_conflict() {
    // (S34 rule) Frontier's own default keyboard preset (KeyboardMouseOnly.binds) puts W on the
    // panel, ship, map, free camera, on-foot and SRV commands at once, A/S the same, Space on
    // jump / SRV thrusters / Select / the free camera's world lock, and the panel keys 1-4 in
    // ship and SRV. Reproduced here in small (Frontier's file is not copied into the repository).
    // Its map camera on W/A/S/D against the panel keys is the one blocking case (tested below).
    // On the old code General overlapped every area: UI_Up + ForwardKey etc. were pairs.
    let body = key("UI_Up", "Key_W", false)
        + &key("ForwardKey", "Key_W", false)
        + &key("MoveFreeCamForward", "Key_W", false)
        + &key("HumanoidForwardButton", "Key_W", false)
        + &key("BuggyPitchUpButton", "Key_W", false)
        + &key("UI_Left", "Key_A", false)
        + &key("YawLeftButton", "Key_A", false)
        + &key("SteerLeftButton", "Key_A", false)
        + &key("BuggyRollLeftButton", "Key_A", false)
        + &key("HumanoidStrafeLeftButton", "Key_A", false)
        + &key("MoveFreeCamLeft", "Key_A", false)
        + &key("ExplorationFSSRadioTuningX_Decrease", "Key_A", false)
        + &key("UI_Down", "Key_S", false)
        + &key("BackwardKey", "Key_S", false)
        + &key("HumanoidBackwardButton", "Key_S", false)
        + &key("MoveFreeCamBackwards", "Key_S", false)
        + &key("UI_Select", "Key_Space", false)
        + &key("HumanoidJumpButton", "Key_Space", false)
        + &key("VerticalThrustersButton", "Key_Space", false)
        + &key("FixCameraWorldToggle", "Key_Space", false)
        + &key("FocusLeftPanel", "Key_1", false)
        + &key("FocusLeftPanel_Buggy", "Key_1", false)
        + &key("HumanoidSelectPrimaryWeaponButton", "Key_1", false)
        + &key("QuickCommsPanel", "Key_Enter", false)
        + &key("QuickCommsPanel_Buggy", "Key_Enter", false)
        + &key("QuickCommsPanel_Humanoid", "Key_Enter", false);
    let mut p = setup("cf_frontier_small", &body);
    let list = pairs(&mut p);
    assert!(list.is_empty(), "{}", listing(&list));
}

/// The real default preset from the game folder, when this PC has the game (it is Frontier's file,
/// so it is read in place, never copied into the repository; skipped elsewhere, e.g. on CI).
#[test]
fn frontier_default_preset_in_the_game_folder() {
    let file = std::path::Path::new(
        r"D:\SteamLibrary\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes\KeyboardMouseOnly.binds",
    );
    if !file.is_file() {
        return; // no game folder on this PC
    }
    let mut p = setup_real("cf_frontier_real", "KeyboardMouseOnly", file);
    let list = pairs(&mut p);
    // 12 left, none an ordinary clash: the map camera against the panel keys on W/A/S/D (blocking,
    // both tools flag Frontier's own default there) and 8 pairs Elite's own rebind check warns
    // about. The old code gave 343-odd pairs (General overlapped everything).
    let mut want: Vec<(&str, &str)> = vec![
        ("CamTranslateBackward", "UI_Down"),
        ("CamTranslateForward", "UI_Up"),
        ("CamTranslateLeft", "UI_Left"),
        ("CamTranslateRight", "UI_Right"),
        ("CommanderCreator_Rotation_MouseToggle", "UI_Back"),
        ("CommanderCreator_Undo", "CyclePreviousPage"),
        ("CycleNextSubsystem", "TriggerColonisationModule"),
        ("CyclePreviousPage", "StoreCamZoomOut"),
        (
            "ExplorationSAAChangeScannedAreaViewToggle",
            "HeadLookToggle",
        ),
        ("MultiCrewPrimaryFire", "PrimaryFire"),
        ("MultiCrewSecondaryFire", "SecondaryFire"),
        ("MultiCrewToggleMode", "UseBoostJuice"),
    ];
    want.sort_unstable();
    let got = sorted_ids(&list);
    let got: Vec<(&str, &str)> = got.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(got, want, "{}", listing(&list));
    assert!(list.iter().all(|x| x["kind"] != json!("clash")));
}

#[test]
fn the_users_real_keybinds() {
    // (S34 rule) The user's own Custom.4.2.binds: 335 pairs on the old code.
    let file = common::fixture("real_bindings").join("Custom.4.2.binds");
    let mut p = setup_real("cf_user_real", "Custom", &file);
    let list = pairs(&mut p);
    // 11 left (the same keys Frontier's default preset uses): 4 blocking (the map camera against
    // the panel keys on W/A/S/D) and 7 Elite warns about.
    let mut want: Vec<(&str, &str)> = vec![
        ("CamTranslateBackward", "UI_Down"),
        ("CamTranslateForward", "UI_Up"),
        ("CamTranslateLeft", "UI_Left"),
        ("CamTranslateRight", "UI_Right"),
        ("CommanderCreator_Undo", "CyclePreviousPage"),
        ("CycleNextSubsystem", "TriggerColonisationModule"),
        ("CyclePreviousPage", "StoreCamZoomOut"),
        (
            "ExplorationSAAChangeScannedAreaViewToggle",
            "HeadLookToggle",
        ),
        ("MultiCrewPrimaryFire", "PrimaryFire"),
        ("MultiCrewSecondaryFire", "SecondaryFire"),
        ("MultiCrewToggleMode", "UseBoostJuice"),
    ];
    want.sort_unstable();
    let got = sorted_ids(&list);
    let got: Vec<(&str, &str)> = got.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(got, want, "{}", listing(&list));
    assert_eq!(
        result(&call(&mut p, "conflicts", json!({"devices": []})))["count"],
        json!(11)
    );
    // W for UI Panel Up against the ship's W (Forward Thrust) is not a pair: the panel reads it.
    assert!(!list.iter().any(|x| {
        let (a, b) = ids(x);
        (a == "UI_Up" || b == "UI_Up")
            && (a == "ForwardKey"
                || b == "ForwardKey"
                || a == "IncreaseThrottle"
                || b == "IncreaseThrottle")
    }));
}

#[test]
fn two_on_foot_commands_on_one_key_conflict() {
    // (S34 rule) A real clash on foot: Jump and Crouch both on C. The ship's Boost on C too is in
    // another situation. Fails on the old code at `kind` / `context` (the pair was found, but the
    // reply had neither).
    let body = key("HumanoidJumpButton", "Key_C", false)
        + &key("HumanoidCrouchButton", "Key_C", false)
        + &key("UseBoostJuice", "Key_C", false);
    let mut p = setup("cf_on_foot", &body);
    let list = pairs(&mut p);
    assert_eq!(
        sorted_ids(&list),
        [(
            "HumanoidCrouchButton".to_string(),
            "HumanoidJumpButton".to_string()
        )],
        "{}",
        listing(&list)
    );
    assert_eq!(list[0]["kind"], json!("clash"));
    assert_eq!(list[0]["context"], json!("On foot"));
}

#[test]
fn a_tap_and_a_hold_of_one_key_do_not_conflict() {
    // (S34 rule) Elite tells a tap and a hold apart (VoidCompass rules.py:243-245). On the old
    // code the hold was not read, so these two were a pair.
    let body =
        key("HumanoidJumpButton", "Key_C", false) + &key("HumanoidCrouchButton", "Key_C", true);
    let mut p = setup("cf_hold", &body);
    let list = pairs(&mut p);
    assert!(list.is_empty(), "{}", listing(&list));
}

#[test]
fn elite_warns_about_interface_mode_and_holo_me() {
    // (S34 rule) Two General groups that are not live together, but Elite's own rebind check
    // warns about them (EliteIntel GameConflictMatrix.java:29-30): listed as kind "elite". The
    // Galaxy Map against Holo-Me is not warned about: no pair. On the old code both were pairs
    // (General against General) with no `kind`.
    let body = key("UI_Back", "Key_Z", false)
        + &key("CommanderCreator_Undo", "Key_Z", false)
        + &key("CamZoomIn", "Key_X", false)
        + &key("CommanderCreator_Redo", "Key_X", false);
    let mut p = setup("cf_elite", &body);
    let list = pairs(&mut p);
    assert_eq!(
        sorted_ids(&list),
        [("CommanderCreator_Undo".to_string(), "UI_Back".to_string())],
        "{}",
        listing(&list)
    );
    assert_eq!(list[0]["kind"], json!("elite"));
}

#[test]
fn the_map_camera_and_the_panel_keys_are_blocking() {
    // (S34 rule) In the galaxy map both are live (VoidCompass rules.py:111-112, 149; EliteIntel
    // BindingConflictRules.java:350-353): kind "blocking". A free-camera key on the same W is not.
    let body = key("UI_Up", "Key_W", false)
        + &key("CamTranslateForward", "Key_W", false)
        + &key("MoveFreeCamForward", "Key_W", false);
    let mut p = setup("cf_blocking", &body);
    let list = pairs(&mut p);
    assert_eq!(
        sorted_ids(&list),
        [("CamTranslateForward".to_string(), "UI_Up".to_string())],
        "{}",
        listing(&list)
    );
    assert_eq!(list[0]["kind"], json!("blocking"));
    assert_eq!(list[0]["context"], json!("Galaxy and System Map"));
}
