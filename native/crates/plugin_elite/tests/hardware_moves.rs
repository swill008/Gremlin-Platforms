// SPDX-License-Identifier: GPL-3.0-only
//! The Hardware section for Elite's own keybinds (gripe list 2 items 5 and 12): `hardware` lists
//! the devices with a default, `move_plan` plans moving a device's binds to another of the
//! user's devices. Fake folders only; nothing here writes to Elite (a plan is bytes).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, pilot, result, started, with_game};
use elite_dangerous::binds::{self, BindsFile};
use elite_dangerous::dispatch::Plugin;
use elite_dangerous::store::{from_b64, sha256_hex};
use serde_json::{json, Value};
use std::fs;

const WART: &str = "ThrustMasterWarthogJoystick:0";

/// The user's devices as the host's `devices()` gives them (counts included).
fn mine() -> Value {
    json!([
        {"guid": "G-WART", "name": "My Warthog", "vid": "044F", "pid": "0402",
         "buttons": 19, "axes": 6, "hats": 1},
        {"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A",
         "buttons": 16, "axes": 6, "hats": 1},
        {"guid": "G-VKB", "name": "My Gladiator", "vid": "231D", "pid": "0200",
         "buttons": 32, "axes": 8, "hats": 4},
        {"guid": "V-1", "name": "vJoy Device", "vid": "1234", "pid": "BEAD",
         "isVjoy": true, "vjoyId": 1, "buttons": 128, "axes": 8, "hats": 4}
    ])
}

fn t16() -> Value {
    json!({"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A"})
}

fn device<'a>(hw: &'a Value, key: &str) -> &'a Value {
    hw["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["key"] == json!(key))
        .unwrap_or_else(|| panic!("no device {key} in {hw}"))
}

fn plan(p: &mut Plugin, moves: Value, devices: Value) -> Value {
    let reply = call(
        p,
        "move_plan",
        json!({"keybinds": "game", "moves": moves, "devices": devices}),
    );
    result(&reply).clone()
}

/// The new bytes of the plan's one file, and the file as it is on disk now.
fn changed(plan: &Value, bindings: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    let files = plan["files"].as_array().unwrap();
    assert_eq!(
        files.len(),
        1,
        "one file (all four areas use Pilot): {plan}"
    );
    let old = fs::read(bindings.join("Pilot.4.2.binds")).unwrap();
    assert_eq!(
        files[0]["expectHash"],
        json!(sha256_hex(&old)),
        "the plan names the file it read"
    );
    let new = from_b64(files[0]["bytes_b64"].as_str().unwrap()).unwrap();
    assert_eq!(files[0]["newHash"], json!(sha256_hex(&new)));
    (old, new)
}

fn parsed(bytes: &[u8]) -> BindsFile {
    binds::parse(std::str::from_utf8(bytes).unwrap()).unwrap()
}

fn cmd<'a>(file: &'a BindsFile, id: &str) -> &'a binds::Command {
    file.commands.iter().find(|c| c.id == id).unwrap()
}

// Fails on the old code: `hardware` refused the game's own keybinds (error not_imported), and
// its rows had no `perArea`, `target`, `default` or `isDefault`.
#[test]
fn own_hardware_lists_each_device_with_counts_per_area_and_the_users_device_as_default() {
    let (mut p, _, _) = pilot("hm_hardware");
    let reply = call(
        &mut p,
        "hardware",
        json!({"keybinds": "game", "devices": mine()}),
    );
    let hw = result(&reply);
    let wart = device(hw, WART);
    assert_eq!(wart["kind"], json!("stick"));
    assert_eq!(wart["commands"], json!(8));
    assert_eq!(
        wart["perArea"],
        json!({"general": 1, "ship": 6, "srv": 1, "on-foot": 0})
    );
    assert_eq!(wart["vid"], json!("044F"), "from DeviceMappings.xml");
    assert_eq!(wart["target"]["guid"], json!("G-WART"), "your same device");
    assert_eq!(wart["default"]["guid"], json!("G-WART"));
    assert_eq!(wart["isDefault"], json!(true));
    let vkb = device(hw, "231D0200:0");
    assert_eq!(vkb["target"]["guid"], json!("G-VKB"));
    for key in ["Keyboard:0", "vJoy:0", "Mouse:0"] {
        assert_eq!(device(hw, key)["target"], json!({"same": true}), "{key}");
        assert_eq!(device(hw, key)["isDefault"], json!(true));
    }

    // Not plugged in (no device of that model): nothing to move to, so "leave as they are".
    let reply = call(
        &mut p,
        "hardware",
        json!({"keybinds": "game", "devices": []}),
    );
    let wart = device(result(&reply), WART).clone();
    assert_eq!(wart["target"], json!({"same": true}));
    assert_eq!(wart["default"], json!({"same": true}));
    assert_eq!(wart["isDefault"], json!(true));
}

// Fails on the old code: no `move_plan` method (unknown_method).
#[test]
fn a_move_rewrites_every_slot_of_that_device_and_nothing_else() {
    let (mut p, bindings, _) = pilot("hm_move");
    let moved = plan(&mut p, json!([{"from": WART, "to": t16()}]), mine());
    let (old, new) = changed(&moved, &bindings);
    let (before, after) = (parsed(&old), parsed(&new));
    assert_eq!(before.commands.len(), after.commands.len());

    let t16_control =
        |c: &binds::Control, key: &str| c.device == "044FB10A" && c.key == key && !c.has_index;
    let chaff = cmd(&after, "FireChaffLauncher");
    assert!(t16_control(
        &chaff.primary.as_ref().unwrap().control,
        "Joy_3"
    ));
    assert_eq!(chaff.secondary, cmd(&before, "FireChaffLauncher").secondary);
    let hat = cmd(&after, "CycleNextTarget");
    assert!(t16_control(
        &hat.primary.as_ref().unwrap().control,
        "Joy_POV1Up"
    ));
    let axis = cmd(&after, "PitchAxisRaw");
    assert!(t16_control(
        &axis.binding.as_ref().unwrap().control,
        "Joy_YAxis"
    ));
    for id in ["UI_Up", "BuggyPrimaryFireButton", "ToggleCargoScoop"] {
        let slot = cmd(&after, id).primary.as_ref().unwrap();
        assert_eq!(
            slot.control.device, "044FB10A",
            "{id}: every area's commands move"
        );
    }

    // A combination keeps its vJoy part (with its index) and moves the Warthog one.
    let combo = cmd(&after, "HyperSuperCombination")
        .primary
        .as_ref()
        .unwrap();
    assert_eq!(
        (
            combo.control.device.as_str(),
            combo.control.device_index,
            combo.control.has_index
        ),
        ("vJoy", 0, true)
    );
    assert_eq!(combo.control.key, "Joy_7");
    assert!(t16_control(&combo.modifiers[0], "Joy_5"));
    let gear = cmd(&after, "LandingGearToggle");
    let slot = gear.primary.as_ref().unwrap();
    assert_eq!(
        (slot.control.device.as_str(), slot.control.key.as_str()),
        ("Keyboard", "Key_L")
    );
    assert!(t16_control(&slot.modifiers[0], "Joy_4"));
    assert_eq!(gear.secondary, cmd(&before, "LandingGearToggle").secondary);

    // Nothing that is not the Warthog changed: same commands, and only lines naming the
    // Warthog differ in the bytes.
    for id in [
        "RollAxisRaw",
        "ThrottleAxis",
        "YawAxisRaw",
        "UseBoostJuice",
        "PrimaryFire",
    ] {
        assert_eq!(cmd(&after, id), cmd(&before, id), "{id} is untouched");
    }
    let (old_text, new_text) = (
        String::from_utf8(old).unwrap(),
        String::from_utf8(new).unwrap(),
    );
    assert_eq!(old_text.lines().count(), new_text.lines().count());
    for (a, b) in old_text.lines().zip(new_text.lines()) {
        if a != b {
            assert!(
                a.contains("ThrustMasterWarthogJoystick"),
                "changed line: {a}"
            );
        }
    }

    // The check, in words and numbers.
    let check = &moved["check"];
    assert_eq!(check["moved"], json!(8));
    assert_eq!(check["cleared"], json!([]));
    assert_eq!(check["unchecked"], json!(false));
    let missing = check["missing"].as_array().unwrap();
    assert_eq!(
        missing.len(),
        1,
        "only Button 40 is above the T.16000M's 16"
    );
    assert_eq!(missing[0]["command"], json!("ToggleCargoScoop"));
    assert_eq!(missing[0]["control"], json!("Button 40"));
    assert_eq!(check["perDevice"][0]["commands"], json!(8));
    assert_eq!(
        moved["label"],
        json!("Move Thrust Master Warthog Joystick binds to My T.16000M in Elite")
    );
    assert!(moved["text"]
        .as_str()
        .unwrap()
        .contains("8 commands move from"));
}

// Fails on the old code: no `move_plan`. Two devices at once; the second goes to Nothing.
#[test]
fn a_device_moved_to_nothing_is_emptied_and_listed_and_the_twin_keeps_its_index() {
    let (mut p, bindings, _) = pilot("hm_empty");
    let moved = plan(
        &mut p,
        json!([{"from": WART, "to": t16()}, {"from": "231D0200:1", "to": {"empty": true}}]),
        mine(),
    );
    let (old, new) = changed(&moved, &bindings);
    let (before, after) = (parsed(&old), parsed(&new));
    assert_eq!(cmd(&after, "RollAxisRaw").binding, None, "emptied");
    assert_eq!(moved["check"]["cleared"], json!(["Roll Axis"]));
    // The first twin was not moved: all of it, DeviceIndex included, stays.
    assert_eq!(cmd(&after, "ThrottleAxis"), cmd(&before, "ThrottleAxis"));
    let kept = cmd(&after, "ThrottleAxis").binding.as_ref().unwrap();
    assert_eq!(
        (kept.control.device_index, kept.control.has_index),
        (0, true)
    );
    assert!(moved["text"].as_str().unwrap().contains("Roll Axis"));
}

// Fails on the old code: no `move_plan`. A device that is not moved is never emptied, and the
// twin that is not moved keeps its DeviceIndex.
#[test]
fn moving_one_twin_leaves_the_other_with_its_device_index() {
    let (mut p, bindings, _) = pilot("hm_twin");
    let moved = plan(&mut p, json!([{"from": "231D0200:0", "to": t16()}]), mine());
    let (old, new) = changed(&moved, &bindings);
    let (before, after) = (parsed(&old), parsed(&new));
    let thr = cmd(&after, "ThrottleAxis").binding.as_ref().unwrap();
    assert_eq!(
        (thr.control.device.as_str(), thr.control.key.as_str()),
        ("044FB10A", "Joy_ZAxis")
    );
    let roll = cmd(&after, "RollAxisRaw").binding.as_ref().unwrap();
    assert_eq!(
        (
            roll.control.device.as_str(),
            roll.control.device_index,
            roll.control.has_index
        ),
        ("231D0200", 1, true)
    );
    assert_eq!(
        cmd(&after, "FireChaffLauncher"),
        cmd(&before, "FireChaffLauncher")
    );
}

// Fails on the old code: no `move_plan`. Without button counts the plan says it did not check.
#[test]
fn without_button_counts_the_check_says_so() {
    let (mut p, _, _) = pilot("hm_unchecked");
    let bare = json!([
        {"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A"},
        {"guid": "G-WART", "name": "My Warthog", "vid": "044F", "pid": "0402"}
    ]);
    let moved = plan(&mut p, json!([{"from": WART, "to": t16()}]), bare);
    assert_eq!(moved["check"]["unchecked"], json!(true));
    assert_eq!(moved["check"]["missing"], json!([]));
    assert!(moved["text"].as_str().unwrap().contains("did not check"));
}

// Fails on the old code: no `move_plan`. The defaults change nothing.
#[test]
fn the_default_and_same_choices_plan_no_file() {
    let (mut p, _, _) = pilot("hm_default");
    for moves in [
        json!([]),
        json!([{"from": WART, "to": {"same": true}}]),
        json!([{"from": WART, "to": {"guid": "G-WART", "name": "My Warthog",
                                      "vid": "044F", "pid": "0402"}}]),
    ] {
        let moved = plan(&mut p, moves.clone(), mine());
        assert_eq!(moved["files"], json!([]), "{moves}");
        assert_eq!(moved["check"]["moved"], json!(0));
    }
}

// Fails on the old code: no `move_plan`. Presets kept with the game are not patched.
#[test]
fn a_preset_kept_with_the_game_is_refused() {
    let (mut p, bindings, _) = started("hm_game_preset", &[]);
    fs::write(
        bindings.join("StartPreset.4.start"),
        "Pilot\r\nPilot\r\nPilot\r\nPilot\r\n",
    )
    .unwrap();
    with_game(&mut p, &bindings, &["Pilot.4.2.binds"]);
    let reply = call(
        &mut p,
        "move_plan",
        json!({"keybinds": "game", "moves": [{"from": WART, "to": t16()}], "devices": mine()}),
    );
    assert_eq!(reply["error"]["code"], json!("not_in_bindings"), "{reply}");
}

// Fails on the old code: no `move_plan`. Only devices of the keybinds that can be swapped.
#[test]
fn the_keyboard_and_unknown_devices_and_imported_keybinds_are_refused() {
    let (mut p, _, _) = pilot("hm_refused");
    let ask = |p: &mut Plugin, keybinds: &str, from: &str| {
        call(
            p,
            "move_plan",
            json!({"keybinds": keybinds, "moves": [{"from": from, "to": t16()}], "devices": mine()}),
        )
    };
    assert_eq!(
        ask(&mut p, "game", "Keyboard:0")["error"]["code"],
        json!("refused")
    );
    assert_eq!(
        ask(&mut p, "game", "vJoy:0")["error"]["code"],
        json!("refused")
    );
    assert_eq!(
        ask(&mut p, "game", "NoSuchStick:0")["error"]["code"],
        json!("not_found")
    );
    assert_eq!(
        ask(&mut p, "someone", WART)["error"]["code"],
        json!("refused")
    );
    let too_many: Vec<Value> = (0..65)
        .map(|_| json!({"from": WART, "to": t16()}))
        .collect();
    let reply = call(
        &mut p,
        "move_plan",
        json!({"keybinds": "game", "moves": too_many, "devices": mine()}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_request"));
}

// Q12. Fails on the old code: a slot whose control can't be named on the new device was emptied
// (listed as cleared) and the file was planned with it empty; the check had no `notMoved`.
#[test]
fn a_slot_that_cant_be_moved_stays_and_is_listed_under_not_moved() {
    let (mut p, _, _) = pilot("hm_not_moved");
    // A stick whose vendor and product ids aren't known: Elite has no name for its controls.
    let mystery = json!({"guid": "G-X", "name": "Mystery Stick"});
    let mut devices = mine();
    devices.as_array_mut().unwrap().push(mystery.clone());
    let moved = plan(&mut p, json!([{"from": WART, "to": mystery}]), devices);
    assert_eq!(
        moved["files"],
        json!([]),
        "every slot stays as it was: {moved}"
    );
    let check = &moved["check"];
    assert_eq!(check["cleared"], json!([]), "nothing is emptied");
    let not_moved = check["notMoved"].as_array().unwrap();
    assert_eq!(not_moved.len(), 8, "every Warthog slot: {not_moved:?}");
    for m in not_moved {
        assert!(
            m["reason"]
                .as_str()
                .unwrap()
                .contains("vendor and product ids"),
            "{m}"
        );
    }
    assert!(not_moved
        .iter()
        .any(|m| m["command"] == json!("LandingGearToggle")));
    let text = moved["text"].as_str().unwrap();
    assert!(text.contains("Not moved (8), left as they were:"), "{text}");
}

// Q13. Fails on the old code: the check had no `clashes` and the text named none.
#[test]
fn a_move_onto_a_control_another_command_uses_is_listed_and_still_planned() {
    let (mut p, bindings, _) = pilot("hm_clash");
    // Primary Fire already uses the T.16000M's button 3.
    let path = bindings.join("Pilot.4.2.binds");
    let text = fs::read_to_string(&path).unwrap();
    let mouse = "<Primary Device=\"Mouse\" Key=\"Mouse_1\" />";
    assert!(text.contains(mouse));
    fs::write(
        &path,
        text.replace(mouse, "<Primary Device=\"044FB10A\" Key=\"Joy_3\" />"),
    )
    .unwrap();
    let moved = plan(&mut p, json!([{"from": WART, "to": t16()}]), mine());
    // Still planned: the clash is listed, not refused.
    let (_, new) = changed(&moved, &bindings);
    let chaff = cmd(&parsed(&new), "FireChaffLauncher")
        .primary
        .clone()
        .unwrap();
    assert_eq!(
        (chaff.control.device.as_str(), chaff.control.key.as_str()),
        ("044FB10A", "Joy_3")
    );
    let clashes = moved["check"]["clashes"].as_array().unwrap();
    assert_eq!(clashes.len(), 1, "{clashes:?}");
    assert_eq!(clashes[0]["command"], json!("FireChaffLauncher"));
    assert_eq!(clashes[0]["other"], json!("PrimaryFire"));
    assert_eq!(clashes[0]["control"], json!("Button 3"));
    assert_eq!(clashes[0]["target"], json!("My T.16000M"));
    let text = moved["text"].as_str().unwrap();
    assert!(
        text.contains("Button 3 on My T.16000M") && text.contains("is also bound to"),
        "{text}"
    );
}
