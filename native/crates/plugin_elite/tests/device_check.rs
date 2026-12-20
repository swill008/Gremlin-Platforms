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
    assert_eq!(lines[3]["params"], json!(["GamePad"]));
    assert!(lines[3]["plain"].as_str().unwrap().contains("GamePad"));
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
