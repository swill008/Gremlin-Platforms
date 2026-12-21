// SPDX-License-Identifier: GPL-3.0-only
//! The missing devices check and the plain-words reading of BindingLoadingErrors.log (gripe list
//! 2, item 8), over small fake Bindings folders. All of these fail on the old code: the plugin
//! has no `device_check` method (every call answers `unknown_method`).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, result, started, with_game};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const STICK: &str = "ThrustMasterWarthogJoystick";

/// A `.binds` text with one Primary per (id, device, index, key).
fn binds(rows: &[(&str, &str, u32, &str)]) -> String {
    let mut text = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<Root PresetName=\"T\" MajorVersion=\"4\" MinorVersion=\"0\">\n");
    for (id, device, index, key) in rows {
        text.push_str(&format!(
            "  <{id}>\n    <Primary Device=\"{device}\" DeviceIndex=\"{index}\" Key=\"{key}\" />\n    <Secondary Device=\"{{NoDevice}}\" Key=\"\" />\n  </{id}>\n"
        ));
    }
    text.push_str("</Root>\n");
    text
}

/// A started plugin whose four areas all read one file `T.4.0.binds` with the given rows, and
/// the game's DeviceMappings.xml in a fake game folder.
fn setup(name: &str, rows: &[(&str, &str, u32, &str)]) -> (Plugin, PathBuf) {
    let (mut p, bindings, _) = started(name, &[]);
    fs::write(bindings.join("StartPreset.4.start"), "T\nT\nT\nT\n").unwrap();
    fs::write(bindings.join("T.4.0.binds"), binds(rows)).unwrap();
    with_game(&mut p, &bindings, &[]);
    (p, bindings)
}

fn names(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_string())
        .collect()
}

fn other_stick() -> Value {
    json!({"guid": "G-9", "name": "Some Other Stick", "vid": "1234", "pid": "5678"})
}

#[test]
fn a_stick_that_is_not_plugged_in_is_missing_with_its_commands_per_area() {
    let rows = [
        ("YawLeftButton", STICK, 0, "Joy_1"),
        ("YawRightButton", STICK, 0, "Joy_2"),
        ("UI_Up", STICK, 0, "Joy_3"),
        ("YawToRollButton", "Keyboard", 0, "Key_A"),
    ];
    let (mut p, _) = setup("dc_missing", &rows);
    let reply = call(&mut p, "device_check", json!({"devices": [other_stick()]}));
    let r = result(&reply);
    let missing = r["missing"].as_array().unwrap();
    assert_eq!(
        missing.len(),
        1,
        "only the Warthog, never the keyboard: {r}"
    );
    assert_eq!(missing[0]["name"], json!("Thrust Master Warthog Joystick"));
    assert_eq!(missing[0]["vid"], json!("044F"));
    assert_eq!(missing[0]["pid"], json!("0402"));
    assert_eq!(missing[0]["perArea"]["ship"], json!(2));
    assert_eq!(missing[0]["perArea"]["general"], json!(1));
    assert_eq!(missing[0]["commands"], json!(3));
    assert!(r["text"]
        .as_str()
        .unwrap()
        .contains("Thrust Master Warthog"));
}

#[test]
fn a_plugged_in_stick_is_not_listed_and_an_empty_device_list_cannot_tell() {
    let (mut p, _) = setup("dc_plugged", &[("YawLeftButton", STICK, 0, "Joy_1")]);
    let warthog = json!({"guid": "G-1", "name": "Warthog", "vid": 0x044F, "pid": "0402"});
    let reply = call(&mut p, "device_check", json!({"devices": [warthog]}));
    let r = result(&reply);
    assert!(r["missing"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["unknown"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(r["text"], json!(""));
    // No device list at all: the check can't tell, so nothing is reported missing.
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert!(r["missing"].as_array().unwrap().is_empty(), "{r}");
    assert_eq!(names(&r["unknown"]), vec!["Thrust Master Warthog Joystick"]);
}

#[test]
fn keyboard_and_mouse_are_never_reported() {
    let rows = [
        ("YawLeftButton", "Keyboard", 0, "Key_A"),
        ("YawRightButton", "Mouse", 0, "Mouse_1"),
    ];
    let (mut p, _) = setup("dc_keys", &rows);
    let reply = call(&mut p, "device_check", json!({"devices": [other_stick()]}));
    let r = result(&reply);
    assert!(r["missing"].as_array().unwrap().is_empty(), "{r}");
    assert!(r["unknown"].as_array().unwrap().is_empty(), "{r}");
}

#[test]
fn a_vjoy_device_that_is_not_there_is_missing() {
    let rows = [
        ("YawLeftButton", "vJoy", 0, "Joy_1"),
        ("YawRightButton", "vJoy", 1, "Joy_1"),
    ];
    let (mut p, _) = setup("dc_vjoy", &rows);
    // Only vJoy 1 (Elite's index 0) exists.
    let devices = json!([
        {"guid": "V-1", "name": "vJoy Device", "isVjoy": true, "vjoyId": 1},
        other_stick(),
    ]);
    let reply = call(&mut p, "device_check", json!({"devices": devices}));
    let r = result(&reply);
    assert_eq!(names(&r["missing"]), vec!["vJoy 2"], "{r}");
    assert_eq!(r["missing"][0]["perArea"]["ship"], json!(1));
}

#[test]
fn the_log_is_read_in_plain_words_and_unknown_lines_stay_raw() {
    let (mut p, bindings) = setup("dc_log", &[("YawLeftButton", "Keyboard", 0, "Key_A")]);
    let log = "There where errors when loading preset file: Custom.4.2.binds\n\
There are multiple entries of binding \"MouseGUI\" Only the first will be used\n\
There are multiple entries of binding \"MouseGUI\" Only the first will be used\n\
Missing devices: GamePad\n\
\n\
Something nobody has seen before\n";
    fs::write(bindings.join("BindingLoadingErrors.log"), log).unwrap();
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert_eq!(r["logPresent"], json!(true));
    let lines = r["log"].as_array().unwrap();
    let kinds: Vec<&str> = lines.iter().map(|l| l["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "header",
            "duplicate",
            "duplicate",
            "missing_devices",
            "other"
        ]
    );
    assert_eq!(
        lines[0]["plain"],
        json!("Elite had errors loading the keybinds file Custom.4.2.binds.")
    );
    assert_eq!(lines[1]["params"], json!(["MouseGUI"]));
    assert!(lines[1]["plain"].as_str().unwrap().contains("harmless"));
    assert_eq!(lines[3]["params"][0]["raw"], json!("GamePad"));
    assert_eq!(lines[3]["params"][0]["kind"], json!("gamepad"));
    assert!(lines[3]["plain"]
        .as_str()
        .unwrap()
        .contains("an Xbox-style controller"));
    assert_eq!(lines[4]["plain"], json!("Something nobody has seen before"));
    assert_eq!(lines[4]["raw"], lines[4]["plain"]);
    assert!(lines[0]["raw"].as_str().unwrap().starts_with("There where"));
}

#[test]
fn no_log_file_means_no_lines() {
    let (mut p, _) = setup("dc_nolog", &[("YawLeftButton", "Keyboard", 0, "Key_A")]);
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert_eq!(r["logPresent"], json!(false));
    assert!(r["log"].as_array().unwrap().is_empty());
}

#[test]
fn a_log_that_is_too_big_is_not_read_and_does_not_panic() {
    let (mut p, bindings) = setup("dc_biglog", &[("YawLeftButton", "Keyboard", 0, "Key_A")]);
    fs::write(
        bindings.join("BindingLoadingErrors.log"),
        "x\n".repeat(200 * 1024),
    )
    .unwrap();
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert_eq!(r["logPresent"], json!(true));
    assert_eq!(r["log"][0]["kind"], json!("unreadable"));
}

/// Runs `device_check` over a log with one Missing devices line and returns the line.
fn missing_line(name: &str, rows: &[(&str, &str, u32, &str)], devices: Value, line: &str) -> Value {
    let (mut p, bindings) = setup(name, rows);
    fs::write(bindings.join("BindingLoadingErrors.log"), line).unwrap();
    let reply = call(&mut p, "device_check", json!({"devices": devices}));
    result(&reply)["log"][0].clone()
}

// Each of the next three fails on the old code: its line was only "These devices were not found
// when Elite loaded the keybinds: GamePad", with no kind, no matched name, no count or examples,
// and `params` was a list of bare names.
#[test]
fn a_missing_gamepad_says_xbox_style_controller_with_its_command_count() {
    let rows = [
        ("YawLeftButton", "GamePad", 0, "Joy_1"),
        ("YawRightButton", "GamePad", 0, "Joy_2"),
        ("UI_Up", "GamePad", 0, "Joy_3"),
        ("UI_Down", "GamePad", 0, "Joy_4"),
    ];
    let line = missing_line("dc_nf_pad", &rows, json!([]), "Missing devices: GamePad\n");
    assert_eq!(line["kind"], json!("missing_devices"));
    let d = &line["params"][0];
    assert_eq!(d["kind"], json!("gamepad"));
    assert_eq!(d["kindText"], json!("an Xbox-style controller"));
    assert_eq!(d["count"], json!(4));
    assert_eq!(d["examples"].as_array().unwrap().len(), 3);
    assert_eq!(d["matched"], Value::Null);
    assert_eq!(d["row"], json!("GamePad"));
    let plain = line["plain"].as_str().unwrap();
    assert!(
        plain.contains("an Xbox-style controller: 4 commands use it (e.g. "),
        "{plain}"
    );
    assert!(plain.ends_with("Plug it in, or use Hardware to move its binds to another device."));
}

#[test]
fn a_missing_stick_named_by_its_ids_shows_the_matching_device_of_the_user() {
    let rows = [("YawLeftButton", "231D0200", 0, "Joy_1")];
    let mine =
        json!([{"guid": "G-1", "name": "VKBsim Gladiator EVO R", "vid": "231D", "pid": "0200"}]);
    let line = missing_line("dc_nf_match", &rows, mine, "Missing devices: 231D0200\n");
    let d = &line["params"][0];
    assert_eq!(d["kind"], json!("stick"));
    assert_eq!(d["matched"], json!("VKBsim Gladiator EVO R"));
    assert_eq!(d["count"], json!(1));
    let plain = line["plain"].as_str().unwrap();
    assert!(
        plain.contains("VKBsim Gladiator EVO R (Elite: 231D0200): 1 command uses it (e.g. "),
        "{plain}"
    );
}

#[test]
fn a_missing_stick_with_no_matching_device_says_not_connected_now() {
    let rows = [("YawLeftButton", "231D0200", 0, "Joy_1")];
    let line = missing_line(
        "dc_nf_none",
        &rows,
        json!([other_stick()]),
        "Missing devices: 231D0200\n",
    );
    let d = &line["params"][0];
    assert_eq!(d["matched"], Value::Null);
    let plain = line["plain"].as_str().unwrap();
    assert!(
        plain.contains("a joystick (Elite: 231D0200), not connected now: 1 command uses it"),
        "{plain}"
    );
}

// The next four fail on the old code: it returned no `missingNow`, `stale`, `logModified`,
// `keybindsModified`, `notFoundRows` or `used_now`, and wrote "no commands use it" for a device
// the keybinds no longer use.

use std::time::{Duration, UNIX_EPOCH};

const T0: u64 = 1_700_000_000;

fn set_time(path: &std::path::Path, secs: u64) {
    let f = fs::File::options().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// The user's real keybinds (no GamePad in it) and its real load report, in a fake Bindings folder.
fn real_setup(name: &str, log_at: u64, binds_at: u64) -> Plugin {
    let (mut p, bindings, _) = started(name, &[]);
    let real = fixture("real_bindings");
    for f in ["StartPreset.4.start", "Custom.4.2.binds", LOG] {
        fs::copy(real.join(f), bindings.join(f)).unwrap();
    }
    set_time(&bindings.join("Custom.4.2.binds"), binds_at);
    set_time(&bindings.join("StartPreset.4.start"), binds_at);
    set_time(&bindings.join(LOG), log_at);
    with_game(&mut p, &bindings, &[]);
    p
}

const LOG: &str = "BindingLoadingErrors.log";

use common::fixture;

#[test]
fn a_stale_log_naming_a_device_the_keybinds_no_longer_use_says_so_and_offers_no_row() {
    // Fails on old code: no `stale`, no `used_now`, sentence said "no commands use it".
    let mut p = real_setup("dc_stale_real", T0, T0 + 3600);
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert_eq!(r["stale"], json!(true), "{r}");
    assert_eq!(r["logModified"], json!(T0));
    assert_eq!(r["keybindsModified"], json!(T0 + 3600));
    let d = &r["log"][3]["params"][0];
    assert_eq!(d["raw"], json!("GamePad"));
    assert_eq!(d["used_now"], json!(false));
    assert_eq!(
        d["sentence"],
        json!("an Xbox-style controller: your keybinds no longer use it.")
    );
    assert!(r["notFoundRows"].as_array().unwrap().is_empty(), "{r}");
    assert!(!r["log"][3]["plain"]
        .as_str()
        .unwrap()
        .contains("Plug it in"));
    assert!(r["missingNow"].as_array().unwrap().is_empty(), "{r}");
}

#[test]
fn a_log_not_older_than_the_keybinds_is_not_stale() {
    // Fails on old code: no `stale` field. One second older is inside the 2 s tolerance.
    let mut p = real_setup("dc_fresh_real", T0 + 3599, T0 + 3600);
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    assert_eq!(result(&reply)["stale"], json!(false));
    let mut q = real_setup("dc_newer_real", T0 + 7200, T0 + 3600);
    let reply = call(&mut q, "device_check", json!({"devices": []}));
    assert_eq!(result(&reply)["stale"], json!(false));
}

#[test]
fn a_current_log_naming_a_used_device_is_offered_for_show_in_hardware() {
    // Fails on old code: no `used_now` or `notFoundRows`.
    let rows = [
        ("YawLeftButton", "GamePad", 0, "Joy_1"),
        ("UI_Up", "GamePad", 0, "Joy_3"),
    ];
    let (mut p, bindings) = setup("dc_used_now", &rows);
    fs::write(bindings.join(LOG), "Missing devices: GamePad\n").unwrap();
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert_eq!(r["log"][0]["params"][0]["used_now"], json!(true));
    assert_eq!(r["notFoundRows"], json!(["GamePad"]));
}

#[test]
fn the_current_check_lists_a_used_device_that_is_not_plugged_in_with_count_and_examples() {
    // Fails on old code: no `missingNow` list (only the bare `missing` rows).
    let rows = [
        ("YawLeftButton", STICK, 0, "Joy_1"),
        ("YawRightButton", STICK, 0, "Joy_2"),
        ("UI_Up", STICK, 0, "Joy_3"),
        ("UI_Down", STICK, 0, "Joy_4"),
        ("YawToRollButton", "Keyboard", 0, "Key_A"),
    ];
    let (mut p, _) = setup("dc_missing_now", &rows);
    let reply = call(&mut p, "device_check", json!({"devices": [other_stick()]}));
    let r = result(&reply);
    let now = r["missingNow"].as_array().unwrap();
    assert_eq!(now.len(), 1, "{r}");
    let d = &now[0];
    assert_eq!(d["raw"], json!(STICK));
    assert_eq!(d["kind"], json!("stick"));
    assert_eq!(d["kindText"], json!("a joystick"));
    assert_eq!(d["count"], json!(4));
    assert_eq!(d["commands"], json!(4));
    assert_eq!(d["examples"].as_array().unwrap().len(), 3);
    assert_eq!(d["row"], json!(STICK));
    assert_eq!(d["used_now"], json!(true));
    assert_eq!(d["name"], json!("Thrust Master Warthog Joystick"));
    assert!(d["sentence"]
        .as_str()
        .unwrap()
        .contains("4 commands use it"));
}
