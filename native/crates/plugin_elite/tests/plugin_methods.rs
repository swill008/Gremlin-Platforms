// SPDX-License-Identifier: GPL-3.0-only
//! The plugin's methods over small hand-written Elite files (CONTRACT section 6).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, command, result, started, STANDARD};
use serde_json::{json, Value};
use std::fs;

fn ship_list(plugin: &mut elite_dangerous::dispatch::Plugin) -> Value {
    let reply = call(plugin, "list_commands", json!({"area": "ship"}));
    result(&reply).clone()
}

fn make(plugin: &mut elite_dangerous::dispatch::Plugin, id: &str, input: Value) -> Value {
    let reply = call(
        plugin,
        "make_binding",
        json!({"area": "ship", "command": id, "input": input}),
    );
    result(&reply).clone()
}

fn button() -> Value {
    json!({"device": "G-1", "deviceName": "Stick", "kind": "button", "id": 3, "isVjoy": false})
}

#[test]
fn areas_use_the_file_of_each_area_and_the_highest_version() {
    let (mut p, _, _) = started("areas", &STANDARD);
    let reply = call(&mut p, "areas", json!({}));
    let areas = result(&reply).as_array().unwrap();
    assert_eq!(areas.len(), 4);
    assert_eq!(areas[0]["id"], json!("general"));
    assert_eq!(areas[1]["file"], json!("Custom.4.2.binds"), "4.2 beats 4.0");
    assert_eq!(
        areas[1]["count"],
        json!(12),
        "the repeated MouseGUI counts once, the setting not"
    );
    assert_eq!(areas[0]["count"], json!(0));
    assert_eq!(areas[3]["name"], json!("On Foot"));
    assert_eq!(areas[3]["file"], json!("Sample2.4.0.binds"));
    assert_eq!(areas[3]["count"], json!(1));
}

#[test]
fn a_vjoy_button_is_offered_with_its_vjoy_number() {
    let (mut p, _, _) = started("vjoy_button", &STANDARD);
    let list = ship_list(&mut p);
    let c = command(&list, "YawLeftButton");
    assert_eq!(c["name"], json!("Yaw Left"));
    assert_eq!(c["offer"], json!("vjoy"));
    assert_eq!(c["bound"][0]["slot"], json!("primary"));
    assert_eq!(c["bound"][0]["text"], json!("vJoy 1 Button 5"));
    assert_eq!(c["bound"][1]["text"], json!("A"));
    assert_eq!(
        list["groups"][0]["name"],
        json!("Flight Rotation"),
        "known groups first"
    );
    let last = list["groups"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["name"], json!("Other"), "Other last");

    let b = make(&mut p, "YawLeftButton", button());
    assert_eq!(b["note"], json!("Yaw Left"));
    assert_eq!(
        b["link"],
        json!({"plugin": "elite-dangerous", "command": "YawLeftButton"})
    );
    assert_eq!(b["replace"], json!(false));
    assert_eq!(
        b["input"],
        json!({"device": "G-1", "kind": "button", "id": 3})
    );
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5}])
    );
}

#[test]
fn a_key_with_a_modifier_sends_the_modifier_first() {
    let (mut p, _, _) = started("key_modifier", &STANDARD);
    let list = ship_list(&mut p);
    let c = command(&list, "LandingGearToggle");
    assert_eq!(c["offer"], json!("keyboard"));
    assert_eq!(c["bound"][0]["modifiers"], json!(["Key_LeftControl"]));
    assert_eq!(c["bound"][0]["text"], json!("Left Control + L"));
    let b = make(&mut p, "LandingGearToggle", button());
    assert_eq!(b["note"], json!("Landing Gear"));
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-keyboard", "keys": [
            {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]}])
    );
}

#[test]
fn an_extended_key_uses_the_directinput_rule() {
    let (mut p, _, _) = started("key_extended", &STANDARD);
    let b = make(&mut p, "UseBoostJuice", button());
    assert_eq!(
        b["note"],
        json!("Engine Boost"),
        "the shown name comes from the commands table"
    );
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-keyboard", "keys": [{"scanCode": 29, "extended": true}]}])
    );
}

#[test]
fn a_hat_direction_goes_to_the_second_vjoy_device() {
    let (mut p, _, _) = started("hat", &STANDARD);
    let list = ship_list(&mut p);
    assert_eq!(command(&list, "CycleNextTarget")["offer"], json!("vjoy"));
    let b = make(&mut p, "CycleNextTarget", button());
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-vjoy", "vjoy": 2, "kind": "hat", "id": 1, "direction": "north"}])
    );
    // A hat direction pressed on a stick counts as a button; a bare hat or an axis does not.
    let hat = json!({"device": "G-1", "kind": "hat", "id": 1, "direction": "east"});
    assert_eq!(
        make(&mut p, "CycleNextTarget", hat)["input"]["direction"],
        json!("east")
    );
    let axis = json!({"device": "G-1", "kind": "axis", "id": 1});
    assert_eq!(
        make(&mut p, "CycleNextTarget", axis)["offer"],
        json!("none")
    );
}

#[test]
fn half_an_axis_is_the_upper_or_lower_end() {
    let (mut p, _, _) = started("half_axis", &STANDARD);
    let list = ship_list(&mut p);
    assert_eq!(command(&list, "SetSpeedZero")["offer"], json!("vjoy"));
    let b = make(&mut p, "SetSpeedZero", button());
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 4, "buttonEnd": "upper"}])
    );
}

#[test]
fn a_vjoy_modifier_button_comes_first() {
    let (mut p, _, _) = started("vjoy_modifier", &STANDARD);
    let b = make(&mut p, "HyperSuperCombination", button());
    assert_eq!(
        b["actions"],
        json!([
            {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 2},
            {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 7}
        ])
    );
}

#[test]
fn a_whole_axis_needs_an_axis_control() {
    let (mut p, _, _) = started("whole_axis", &STANDARD);
    assert_eq!(make(&mut p, "YawAxisRaw", button())["offer"], json!("none"));
    let b = make(
        &mut p,
        "YawAxisRaw",
        json!({"device": "G-1", "kind": "axis", "id": 2}),
    );
    assert_eq!(
        b["actions"],
        json!([{"type": "map-to-vjoy", "vjoy": 1, "kind": "axis", "id": 1}])
    );
}

#[test]
fn what_cannot_be_sent_is_not_offered_and_says_why() {
    let (mut p, _, _) = started("not_offered", &STANDARD);
    let list = ship_list(&mut p);
    let reason = |id: &str| {
        let c = command(&list, id);
        assert_eq!(c["offer"], json!("none"), "{id}");
        c["reason"].as_str().unwrap().to_string()
    };
    assert_eq!(reason("ToggleCargoScoop"), "Not bound in the game.");
    assert!(reason("FireChaffLauncher").contains("ThrustMasterWarthogJoystick"));
    assert!(reason("PrimaryFire").to_lowercase().contains("mouse"));
    assert!(reason("ExtraMediaThing").contains("no key Gremlin can send"));
    // make_binding answers the same, not an error.
    let none = make(&mut p, "FireChaffLauncher", button());
    assert_eq!(none["offer"], json!("none"));
    assert!(none["reason"].as_str().unwrap().contains("physical"));
    // Still shown: what the game has.
    assert_eq!(
        command(&list, "FireChaffLauncher")["bound"][0]["control"],
        json!("Joy_3")
    );
}

#[test]
fn the_repeated_command_and_the_settings_are_read_once() {
    let (mut p, _, _) = started("repeats", &STANDARD);
    let list = ship_list(&mut p);
    let all: Vec<&Value> = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["commands"].as_array().unwrap().iter())
        .collect();
    assert_eq!(
        all.iter().filter(|c| c["id"] == json!("MouseGUI")).count(),
        1
    );
    assert_eq!(
        command(&list, "MouseGUI")["bound"][0]["text"],
        json!("Mouse 2"),
        "the first one counts"
    );
    assert!(all.iter().all(|c| c["id"] != json!("MouseSensitivity")));
    assert!(
        all.iter().all(|c| c["id"] != json!("OldCommandOnly")),
        "the old 4.0 file is not read"
    );
}

#[test]
fn on_foot_reads_its_own_file() {
    let (mut p, _, _) = started("on_foot", &STANDARD);
    let reply = call(&mut p, "list_commands", json!({"area": "on-foot"}));
    let list = result(&reply);
    let c = command(list, "HumanoidForwardButton");
    assert_eq!(c["offer"], json!("keyboard"));
    assert_eq!(c["name"], json!("Move Forward"));
}

#[test]
fn a_file_with_a_dtd_is_refused() {
    let root = common::test_root();
    let (mut p, bindings, _) = started("dtd", &["StartPreset.4.start", "Sample2.4.0.binds"]);
    fs::copy(
        common::fixture("dtd.binds"),
        bindings.join("Custom.4.2.binds"),
    )
    .unwrap();
    let reply = call(&mut p, "list_commands", json!({"area": "ship"}));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"]["code"], json!("bad_file"));
    let text = fs::read_to_string(common::fixture("dtd.binds")).unwrap();
    assert!(elite_dangerous::binds::parse(&text).is_err());
    assert!(root.exists());
}

#[test]
fn a_file_over_the_size_limit_is_refused() {
    let (mut p, bindings, _) = started("too_big", &["StartPreset.4.start", "Sample2.4.0.binds"]);
    let big = format!(
        "<Root>{}</Root>",
        " ".repeat(elite_dangerous::binds::MAX_FILE_BYTES as usize + 1)
    );
    fs::write(bindings.join("Custom.4.2.binds"), big).unwrap();
    let reply = call(&mut p, "list_commands", json!({"area": "ship"}));
    assert_eq!(reply["error"]["code"], json!("bad_file"));
}

#[test]
fn the_elite_folder_is_limited_in_test_mode() {
    let (mut p, bindings, _) = started("settings", &STANDARD);
    // Outside the test folder (the crate's own folder): refused.
    let outside = env!("CARGO_MANIFEST_DIR");
    let reply = call(&mut p, "set_settings", json!({"bindingsFolder": outside}));
    assert_eq!(reply["error"]["code"], json!("refused"));
    // A folder that is not there.
    let reply = call(
        &mut p,
        "set_settings",
        json!({"bindingsFolder": bindings.join("nope").to_string_lossy()}),
    );
    assert_eq!(reply["error"]["code"], json!("not_found"));
    // The kept one is unchanged and found.
    let reply = call(&mut p, "settings", json!({}));
    let s = result(&reply);
    assert_eq!(s["found"], json!(true));
    assert_eq!(s["bindingsFolder"], json!(bindings.to_string_lossy()));
    assert_eq!(s["bindingsFound"], json!(true));
    assert!(s.get("schemesFolder").is_none(), "schemesFolder is gone");
    assert!(s["standardFolder"].as_str().unwrap().ends_with("Bindings"));
}

/// 33b: "Allow writing to this folder" is a setting that is off by default, needs a typed
/// folder, is kept in `settings.json` under the key the manifest's `writesTyped` names (the
/// host checks it there), and is cleared when another folder is chosen. Fails on the old code:
/// the plugin had no such setting.
#[test]
fn allow_writing_to_the_typed_folder_belongs_to_that_folder() {
    let (mut p, bindings, data) = started("allow_write", &STANDARD);
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["allowWriteBindingsFolder"], json!(false));
    let reply = call(
        &mut p,
        "save_settings",
        json!({"allowWriteBindingsFolder": "yes"}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_value"));

    // Typed folder in use (the started plugin has one): allow it; the file holds the key.
    let reply = call(
        &mut p,
        "save_settings",
        json!({"allowWriteBindingsFolder": true}),
    );
    assert_eq!(
        result(&reply)["allowWriteBindingsFolder"],
        json!(true),
        "{reply}"
    );
    let kept: Value =
        serde_json::from_str(&fs::read_to_string(data.join("settings.json")).unwrap()).unwrap();
    assert_eq!(kept["allowWriteBindingsFolder"], json!(true));
    assert_eq!(kept["bindingsFolder"], json!(bindings.to_string_lossy()));

    // The same folder again keeps it; another folder clears it.
    call(
        &mut p,
        "set_settings",
        json!({"bindingsFolder": bindings.to_string_lossy()}),
    );
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["allowWriteBindingsFolder"], json!(true));
    let other = bindings.join("Other");
    fs::create_dir_all(&other).unwrap();
    call(
        &mut p,
        "set_settings",
        json!({"bindingsFolder": other.to_string_lossy()}),
    );
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["allowWriteBindingsFolder"], json!(false));

    // One call with a new folder and the allow key: the tick is kept for the new folder.
    let third = bindings.join("Third");
    fs::create_dir_all(&third).unwrap();
    let reply = call(
        &mut p,
        "set_settings",
        json!({"bindingsFolder": third.to_string_lossy(), "allowWriteBindingsFolder": true}),
    );
    assert!(reply.get("error").is_none(), "{reply}");
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(
        result(&reply)["bindingsFolder"],
        json!(third.to_string_lossy())
    );
    assert_eq!(result(&reply)["allowWriteBindingsFolder"], json!(true));

    // Clearing the folder, then asking to allow with none typed: refused.
    call(&mut p, "set_settings", json!({"bindingsFolder": ""}));
    let reply = call(
        &mut p,
        "save_settings",
        json!({"allowWriteBindingsFolder": true}),
    );
    assert_eq!(reply["error"]["code"], json!("no_folder"));
}

#[test]
fn test_mode_without_a_folder_reads_nothing() {
    let root = common::test_root();
    std::env::set_var("GREMLIN_TEST_PLUGINS_DIR", &root);
    let data = root.join("no_folder").join("data");
    let mut p = elite_dangerous::dispatch::Plugin::new();
    call(
        &mut p,
        "start",
        json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0"}),
    );
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["found"], json!(false));
    let reply = call(&mut p, "areas", json!({}));
    assert_eq!(reply["error"]["code"], json!("no_folder"));
}

#[test]
fn the_vjoy_order_is_kept_and_used() {
    let (mut p, _, data) = started("vjoy_order", &STANDARD);
    let reply = call(&mut p, "vjoy_order", json!({}));
    let order = result(&reply);
    let devices = order["devices"].as_array().unwrap();
    assert_eq!(devices.len(), 2, "the two vJoy indexes the files use");
    assert_eq!(
        devices[0],
        json!({"eliteIndex": 0, "vjoy": 1, "confirmed": false})
    );

    let reply = call(
        &mut p,
        "set_vjoy_order",
        json!({"devices": [
        {"eliteIndex": 0, "vjoy": 3, "confirmed": true}, {"eliteIndex": 1, "vjoy": 1, "confirmed": true}]}),
    );
    result(&reply);
    assert!(data.join("vjoy_order.json").is_file());
    let b = make(&mut p, "YawLeftButton", button());
    assert_eq!(b["actions"][0]["vjoy"], json!(3));
    let list = ship_list(&mut p);
    assert_eq!(
        command(&list, "YawLeftButton")["bound"][0]["text"],
        json!("vJoy 3 Button 5")
    );
    let reply = call(&mut p, "vjoy_order", json!({}));
    assert_eq!(result(&reply)["devices"][0]["confirmed"], json!(true));

    let reply = call(
        &mut p,
        "set_vjoy_order",
        json!({"devices": [
        {"eliteIndex": 0, "vjoy": 3}, {"eliteIndex": 1, "vjoy": 3}]}),
    );
    assert_eq!(
        reply["error"]["code"],
        json!("bad_order"),
        "one vJoy device twice"
    );
}

#[test]
fn find_looks_in_every_area() {
    let (mut p, _, _) = started("find", &STANDARD);
    let found = |p: &mut elite_dangerous::dispatch::Plugin, text: &str| {
        let reply = call(p, "find", json!({"text": text}));
        result(&reply)["matches"].as_array().unwrap().clone()
    };
    let m = found(&mut p, "landing gear");
    assert_eq!(m.len(), 1);
    assert_eq!(m[0]["id"], json!("LandingGearToggle"));
    assert_eq!(m[0]["area"], json!("ship"));
    assert_eq!(m[0]["group"], json!("Miscellaneous"));
    let m = found(&mut p, "FORWARD");
    assert_eq!(m[0]["area"], json!("on-foot"));
    assert!(found(&mut p, "zzzz").is_empty());
    assert!(found(&mut p, "  ").is_empty());
}

#[test]
fn changes_lists_only_bindings_that_no_longer_match() {
    let (mut p, _, _) = started("changes", &STANDARD);
    let linked = |command: &str, actions: Value, plugin: &str| {
        json!({"link": {"plugin": plugin, "command": command},
               "input": {"device": "G-1", "kind": "button", "id": 3}, "mode": "Default", "actions": actions})
    };
    let keys_now = json!([{"type": "map-to-keyboard", "keys": [
        {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]}]);
    let keys_old =
        json!([{"type": "map-to-keyboard", "keys": [{"scanCode": 38, "extended": false}]}]);
    let reply = call(
        &mut p,
        "changes",
        json!({"linked": [
            linked("LandingGearToggle", keys_old, "elite-dangerous"),
            linked("UseBoostJuice", json!([{"type": "map-to-keyboard", "keys": [{"scanCode": 29, "extended": true}]}]), "elite-dangerous"),
            linked("LandingGearToggle", json!([]), "someone-else"),
            linked("GoneCommand", json!([]), "elite-dangerous"),
        ]}),
    );
    let changed = result(&reply)["changed"].as_array().unwrap();
    assert_eq!(
        changed.len(),
        2,
        "unchanged and other plugins' bindings are left out: {changed:?}"
    );
    assert_eq!(changed[0]["command"], json!("LandingGearToggle"));
    assert_eq!(changed[0]["name"], json!("Landing Gear"));
    assert_eq!(changed[0]["was"], json!("Map to Keyboard: L"));
    assert_eq!(
        changed[0]["now"],
        json!("Map to Keyboard: Left Control + L")
    );
    assert_eq!(changed[0]["binding"]["replace"], json!(true));
    assert_eq!(changed[0]["binding"]["mode"], json!("Default"));
    assert_eq!(changed[0]["binding"]["actions"], keys_now);
    assert_eq!(changed[1]["command"], json!("GoneCommand"));
    assert_eq!(changed[1]["binding"], Value::Null);
}

#[test]
fn unknown_methods_and_bad_requests_answer_with_an_error() {
    let (mut p, _, _) = started("errors", &STANDARD);
    let reply = call(&mut p, "no_such_method", json!({}));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"]["code"], json!("unknown_method"));
    let reply = call(&mut p, "list_commands", json!({"area": "space"}));
    assert_eq!(reply["error"]["code"], json!("bad_area"));
    let reply = call(
        &mut p,
        "make_binding",
        json!({"area": "ship", "command": "NotThere", "input": button()}),
    );
    assert_eq!(reply["error"]["code"], json!("not_found"));
    let garbage: Value = serde_json::from_str(&p.handle("not json")).unwrap();
    assert_eq!(garbage["ok"], json!(false));
    let mut fresh = elite_dangerous::dispatch::Plugin::new();
    let reply = call(&mut fresh, "areas", json!({}));
    assert_eq!(reply["error"]["code"], json!("not_started"));
    let reply = call(
        &mut fresh,
        "start",
        json!({"interface": 2, "dataFolder": "x"}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_interface"));
}

#[test]
fn unknown_commands_fall_back_to_other_with_a_name_from_the_id() {
    let table = elite_dangerous::commands::table();
    let info = table.info("SomethingNewToggle");
    assert_eq!(info.group, "Other");
    assert_eq!(info.name, "Something New Toggle");
    assert!(!info.known);
    assert_eq!(table.info("LandingGearToggle").name, "Landing Gear");
    assert_eq!(table.info("HumanoidJump").area, "on-foot");
    assert_eq!(table.info("BuggyPrimaryFireButton").area, "srv");
    assert_eq!(elite_dangerous::util::spaced("SRVTurret"), "SRV Turret");
    assert_eq!(
        elite_dangerous::util::spaced("Key_Numpad_0"),
        "Key Numpad 0"
    );
}

// ---- gripe list 2 item 1: the Keyboard and Controller columns ----

fn pilot_ship_list() -> (elite_dangerous::dispatch::Plugin, Value) {
    let (mut p, _, _) = common::pilot("columns_pilot");
    let list = ship_list(&mut p);
    (p, list)
}

// Fails on the old code: a row has no `keyboard` / `controller` cells, only `bound[].text`.
#[test]
fn each_slot_goes_in_the_column_of_its_kind_with_the_device_named_once() {
    let (mut p, _, _) = started("columns", &STANDARD);
    let list = ship_list(&mut p);

    let yaw = command(&list, "YawLeftButton");
    assert_eq!(yaw["keyboard"]["possible"], json!(true));
    assert_eq!(
        yaw["keyboard"]["items"],
        json!([{"slot": "secondary", "device": "", "control": "A", "text": "A"}])
    );
    assert_eq!(
        yaw["controller"]["items"],
        json!([{"slot": "primary", "device": "vJoy 1", "control": "Button 5",
                "text": "vJoy 1 \u{b7} Button 5"}])
    );

    // A vJoy button held with a vJoy button: the device is said once.
    let combo = &command(&list, "HyperSuperCombination")["controller"]["items"][0];
    assert_eq!(combo["device"], json!("vJoy 1"));
    assert_eq!(combo["control"], json!("Button 2 + Button 7"));
    assert_eq!(combo["text"], json!("vJoy 1 \u{b7} Button 2 + Button 7"));

    // A key with a modifier is one keyboard item; the Controller cell is possible but empty.
    let gear = command(&list, "LandingGearToggle");
    assert_eq!(
        gear["keyboard"]["items"][0]["control"],
        json!("Left Control + L")
    );
    assert_eq!(gear["controller"], json!({"possible": true, "items": []}));

    // The mouse goes in the Controller column, with no device to name.
    let fire = command(&list, "PrimaryFire");
    assert_eq!(
        fire["controller"]["items"],
        json!([{"slot": "primary", "device": "", "control": "Mouse 1", "text": "Mouse 1"}])
    );
    assert_eq!(fire["keyboard"]["items"], json!([]));

    // A stick is named as the keybinds name it.
    let chaff = &command(&list, "FireChaffLauncher")["controller"]["items"][0];
    assert_eq!(chaff["device"], json!("Thrust Master Warthog Joystick"));
    assert_eq!(chaff["control"], json!("Button 3"));

    // Nothing bound on a button command: both cells possible, both empty (the window shows dashes).
    let scoop = command(&list, "ToggleCargoScoop");
    assert_eq!(scoop["shape"], json!("button"));
    assert_eq!(scoop["keyboard"], json!({"possible": true, "items": []}));
    assert_eq!(scoop["controller"], json!({"possible": true, "items": []}));
}

// Fails on the old code: no `shape`; an unbound axis command parsed as "no slots" and looked like
// a button command.
#[test]
fn an_axis_command_takes_no_key_even_when_nothing_is_bound() {
    let (_, list) = pilot_ship_list();
    let bound = command(&list, "PitchAxisRaw");
    assert_eq!(bound["shape"], json!("axis"));
    assert_eq!(bound["keyboard"], json!({"possible": false, "items": []}));
    assert_eq!(bound["controller"]["items"][0]["control"], json!("Axis 2"));
    let unbound = command(&list, "YawAxisRaw");
    assert_eq!(unbound["shape"], json!("axis"));
    assert_eq!(unbound["bound"], json!([]));
    assert_eq!(unbound["keyboard"], json!({"possible": false, "items": []}));
    assert_eq!(
        unbound["controller"],
        json!({"possible": true, "items": []})
    );
    assert_eq!(command(&list, "UseBoostJuice")["shape"], json!("button"));
}

// Fails on the old code: `areas` has no `unbound`.
#[test]
fn areas_count_the_commands_with_nothing_bound() {
    let (mut p, _, _) = started("areas_unbound", &STANDARD);
    let reply = call(&mut p, "areas", json!({}));
    let areas = result(&reply).as_array().unwrap();
    assert_eq!(
        areas[1]["unbound"],
        json!(1),
        "only Cargo Scoop is empty in Ship"
    );
    assert_eq!(areas[0]["unbound"], json!(0));
    let (mut p, _, _) = common::pilot("areas_unbound_pilot");
    let reply = call(&mut p, "areas", json!({}));
    let ship = &result(&reply)[1];
    assert_eq!(ship["unbound"], json!(2), "Yaw Axis and Engine Boost");
}
