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
    assert_eq!(d["row"], json!("GamePad:0"));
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
    assert_eq!(r["notFoundRows"], json!(["GamePad:0"]));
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
    assert_eq!(d["row"], json!(format!("{STICK}:0")));
    assert_eq!(d["used_now"], json!(true));
    assert_eq!(d["name"], json!("Thrust Master Warthog Joystick"));
    assert!(d["sentence"]
        .as_str()
        .unwrap()
        .contains("4 commands use it"));
}

// ---- S47-S49: sticks behind vJoy (`feeds`). Each fails on the old code: `device_check` returned
// no `missingSticks` or `presentChecked` and `hardware` no `feedsFrom`, whatever `feeds` said.

/// One `vjoyFeeds` output: vJoy `vjoy` `kind` `id` is fed by `stick` (name, guid, plugged).
fn out(vjoy: u32, kind: &str, id: Value, stick: (&str, &str, bool)) -> Value {
    json!({"vjoy": vjoy, "kind": kind, "id": id, "feeds": [{
        "device": stick.1, "deviceName": stick.0, "vid": "231D", "pid": "0200",
        "plugged": stick.2, "kind": "button", "id": 1, "label": "Button 1", "mode": "Default"}]})
}

/// Names of the elements of the real fixture with a vJoy `index` control whose key is in `keys`
/// (counted straight from the file text, one per top-level element; the file is tab indented).
fn real_commands_keys(index: u32, keys: &[String]) -> Vec<String> {
    let text = fs::read_to_string(fixture("real_bindings").join("Custom.4.2.binds")).unwrap();
    let dev = format!("Device=\"vJoy\" DeviceIndex=\"{index}\"");
    let wanted: Vec<String> = keys.iter().map(|k| format!("Key=\"{k}\"")).collect();
    let (mut hits, mut name, mut hit) = (Vec::new(), String::new(), false);
    for line in text.lines() {
        let top = line.starts_with('\t') && !line[1..].starts_with(['\t', ' ']);
        if top && !line.trim_start().starts_with("</") && !line.trim_end().ends_with("/>") {
            name = line
                .trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_string();
            hit = false;
        }
        if line.contains(&dev) && wanted.iter().any(|w| line.contains(w.as_str())) {
            hit = true;
        }
        if top && line.trim_start().starts_with("</") && hit {
            hits.push(name.clone());
            hit = false;
        }
    }
    hits
}

fn real_commands_on(index: u32, buttons: &[u32]) -> Vec<String> {
    let keys: Vec<String> = buttons.iter().map(|b| format!("Joy_{b}")).collect();
    real_commands_keys(index, &keys)
}

#[test]
fn an_unplugged_stick_counts_only_the_commands_on_the_buttons_it_feeds() {
    let mut p = real_setup("dc_feeds_real", T0 + 3600, T0 + 3600);
    let stick = ("VKBsim Gladiator EVO R", "G-VKB", false);
    let buttons = [4u32, 5, 11, 12, 13, 14];
    let feeds = json!({"ok": true, "building": false, "outputs":
        buttons.iter().map(|b| out(1, "button", json!(b), stick)).collect::<Vec<_>>()});
    let reply = call(
        &mut p,
        "device_check",
        json!({"devices": [], "feeds": feeds}),
    );
    let r = result(&reply);
    let want = real_commands_on(0, &buttons);
    assert!(!want.is_empty());
    let m = r["missingSticks"].as_array().unwrap();
    assert_eq!(m.len(), 1, "{r}");
    assert_eq!(m[0]["name"], json!("VKBsim Gladiator EVO R"));
    assert_eq!(m[0]["guid"], json!("G-VKB"));
    assert_eq!(m[0]["vid"], json!("231D"));
    assert_eq!(m[0]["vjoys"], json!([1]));
    assert_eq!(m[0]["commands"], json!(want.len()), "{r}");
    assert_eq!(m[0]["row"], json!("vJoy:0"));
    assert_eq!(
        m[0]["examples"].as_array().unwrap().len(),
        3.min(want.len())
    );
    let present: Vec<&str> = r["presentChecked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(
        present.contains(&"vJoy 1") && present.contains(&"vJoy 2"),
        "{r}"
    );
}

#[test]
fn two_sticks_on_one_vjoy_are_counted_separately_and_a_plugged_one_is_not_missing() {
    let mut p = real_setup("dc_feeds_split", T0 + 3600, T0 + 3600);
    let (a, b) = (("Stick A", "G-A", false), ("Stick B", "G-B", true));
    let feeds = json!({"outputs": [
        out(1, "button", json!(4), a), out(1, "button", json!(5), a),
        out(1, "button", json!(11), b), out(1, "button", json!(12), b),
        out(1, "axis", json!("X"), a)]});
    let reply = call(
        &mut p,
        "device_check",
        json!({"devices": [], "feeds": feeds}),
    );
    let r = result(&reply);
    let m = r["missingSticks"].as_array().unwrap();
    assert_eq!(m.len(), 1, "only the unplugged one: {r}");
    assert_eq!(m[0]["name"], json!("Stick A"));
    let a_buttons = real_commands_on(0, &[4, 5]);
    let a_axis = real_commands_keys(0, &["Joy_XAxis".to_string()]);
    let mut both = a_buttons.clone();
    both.extend(a_axis.into_iter().filter(|c| !a_buttons.contains(c)));
    assert_eq!(m[0]["commands"], json!(both.len()), "{r}");
    let present = r["presentChecked"].to_string();
    assert!(
        present.contains("Stick B") && !present.contains("Stick A"),
        "{r}"
    );
}

#[test]
fn a_stick_feeding_nothing_the_keybinds_use_is_not_listed_and_no_feeds_means_no_fields() {
    let mut p = real_setup("dc_feeds_none", T0 + 3600, T0 + 3600);
    let feeds = json!({"outputs": [out(1, "button", json!(30), ("Far", "G-F", false)),
        out(3, "button", json!(1), ("Other", "G-O", false))]});
    let reply = call(
        &mut p,
        "device_check",
        json!({"devices": [], "feeds": feeds}),
    );
    assert!(result(&reply)["missingSticks"]
        .as_array()
        .unwrap()
        .is_empty());
    let reply = call(&mut p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    assert!(
        r.get("missingSticks").is_none() && r.get("presentChecked").is_none(),
        "{r}"
    );
}

#[test]
fn the_present_line_never_lists_a_vjoy_that_has_a_not_plugged_in_card() {
    // Fails on old code: `presentChecked` held every vJoy the keybinds use, so it said "vJoy 2"
    // under a card saying vJoy 2 is not plugged in (2026-12-21, user's approved picture).
    let mut p = real_setup("dc_feeds_vjoy_gone", T0 + 3600, T0 + 3600);
    let only_one = json!([{"isVjoy": true, "vjoyId": 1, "name": "vJoy Device"}]);
    let feeds = json!({"outputs": [out(1, "button", json!(4), ("Stick B", "G-B", true))]});
    let reply = call(
        &mut p,
        "device_check",
        json!({"devices": only_one, "feeds": feeds}),
    );
    let r = result(&reply);
    let now = r["missingNow"].to_string();
    assert!(now.contains("vJoy:1"), "vJoy 2 has a card: {r}");
    let present: Vec<&str> = r["presentChecked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(present.contains(&"vJoy 1"), "{r}");
    assert!(!present.contains(&"vJoy 2"), "{r}");
}

#[test]
fn hardware_names_the_sticks_feeding_each_vjoy() {
    let mut p = real_setup("dc_feeds_hw", T0 + 3600, T0 + 3600);
    let feeds = json!({"outputs": [
        out(1, "button", json!(4), ("Stick A", "G-A", true)),
        out(1, "axis", json!("Y"), ("Stick B", "G-B", false)),
        out(1, "button", json!(5), ("Stick A", "G-A", true))]});
    let reply = call(
        &mut p,
        "hardware",
        json!({"keybinds": "", "devices": [], "feeds": feeds}),
    );
    let r = result(&reply);
    let rows = r["devices"].as_array().unwrap();
    let vj = |k: &str| rows.iter().find(|d| d["key"] == json!(k)).unwrap();
    assert_eq!(vj("vJoy:0")["feedsFrom"], json!(["Stick A", "Stick B"]));
    assert_eq!(vj("vJoy:1")["feedsFrom"], json!([]));
    let keyboard = rows
        .iter()
        .find(|d| d["kind"] == json!("keyboard"))
        .unwrap();
    assert!(keyboard.get("feedsFrom").is_none());
    let reply = call(&mut p, "hardware", json!({"keybinds": "", "devices": []}));
    assert!(result(&reply)["devices"][0].get("feedsFrom").is_none());
}

#[test]
fn row_is_the_exact_hardware_key_so_vjoy_2_is_not_vjoy_1() {
    // Fails on the old code: `row` was the bare "vJoy" for both.
    let rows = [
        ("YawLeftButton", "vJoy", 0, "Joy_1"),
        ("YawRightButton", "vJoy", 1, "Joy_2"),
    ];
    let (mut p, bindings) = setup("dc_row_vjoy2", &rows);
    fs::write(bindings.join(LOG), "Missing devices: vJoy\n").unwrap();
    let here = json!([{"isVjoy": true, "vjoyId": 1, "name": "vJoy Device"}]);
    let reply = call(&mut p, "device_check", json!({"devices": here}));
    let r = result(&reply);
    let now = r["missingNow"].as_array().unwrap();
    assert_eq!(now.len(), 1, "{r}");
    assert_eq!(now[0]["name"], json!("vJoy 2"));
    assert_eq!(now[0]["row"], json!("vJoy:1"));
    assert_eq!(r["notFoundRows"], json!(["vJoy:1"]), "{r}");
    let hw = call(&mut p, "hardware", json!({"keybinds": "", "devices": []}));
    let keys: Vec<&str> = result(&hw)["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["key"].as_str().unwrap())
        .collect();
    assert!(keys.contains(&"vJoy:1"), "{keys:?}");
}

// ---- S52: the dismissed report. Each fails on the old code: device_check had no `logSignature` or
// `logSeen`, and there was no `dismiss_report` method (it answered `unknown_method`).

fn put_log(bindings: &std::path::Path, text: &str, secs: u64) {
    let path = bindings.join("BindingLoadingErrors.log");
    fs::write(&path, text).unwrap();
    let f = fs::File::options().write(true).open(&path).unwrap();
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
        .unwrap();
}

fn sig_of(p: &mut Plugin) -> (Value, Value) {
    let reply = call(p, "device_check", json!({"devices": []}));
    let r = result(&reply);
    (r["logSignature"].clone(), r["logSeen"].clone())
}

const REPORT: &str = "Missing devices: GamePad\n";

#[test]
fn the_log_signature_is_stable_and_not_seen_until_dismissed() {
    let (mut p, bindings) = setup(
        "dc_sig_stable",
        &[("YawLeftButton", "Keyboard", 0, "Key_A")],
    );
    put_log(&bindings, REPORT, 1_766_000_000);
    let (a, seen) = sig_of(&mut p);
    let (b, _) = sig_of(&mut p);
    assert!(
        a.as_str().is_some_and(|s| s.starts_with("1766000000-")),
        "{a}"
    );
    assert_eq!(a, b, "the same log gives the same signature");
    assert_eq!(seen, json!(false));
}

#[test]
fn dismiss_report_marks_it_seen_and_survives_a_reload() {
    let (mut p, bindings) = setup(
        "dc_sig_dismiss",
        &[("YawLeftButton", "Keyboard", 0, "Key_A")],
    );
    put_log(&bindings, REPORT, 1_766_000_000);
    let (sig, _) = sig_of(&mut p);
    let reply = call(&mut p, "dismiss_report", json!({"signature": sig}));
    assert_eq!(result(&reply)["seenReport"], sig);
    assert_eq!(sig_of(&mut p).1, json!(true));
    // A second plugin on the same data folder (a restart) still sees it as seen.
    let data = bindings.parent().unwrap().join("data");
    let mut q = Plugin::new();
    result(&call(
        &mut q,
        "start",
        json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0.0.0"}),
    ));
    let reply = call(&mut q, "device_check", json!({"devices": []}));
    assert_eq!(result(&reply)["logSeen"], json!(true));
    // An empty signature is refused.
    let reply = call(&mut p, "dismiss_report", json!({"signature": ""}));
    assert_eq!(reply["error"]["code"], json!("bad_value"));
}

#[test]
fn a_new_report_is_not_seen() {
    let (mut p, bindings) = setup("dc_sig_new", &[("YawLeftButton", "Keyboard", 0, "Key_A")]);
    put_log(&bindings, REPORT, 1_766_000_000);
    let (sig, _) = sig_of(&mut p);
    call(&mut p, "dismiss_report", json!({"signature": sig}));
    // Same bytes, later time.
    put_log(&bindings, REPORT, 1_766_000_100);
    let (later, seen) = sig_of(&mut p);
    assert_ne!(later, sig);
    assert_eq!(seen, json!(false), "a newer time is a new report");
    // Same time, other bytes.
    call(&mut p, "dismiss_report", json!({"signature": later}));
    put_log(&bindings, "Missing devices: Other\n", 1_766_000_100);
    let (changed, seen) = sig_of(&mut p);
    assert_ne!(changed, later);
    assert_eq!(seen, json!(false), "other bytes are a new report");
}

#[test]
fn no_log_has_no_signature_and_is_not_seen() {
    let (mut p, _) = setup("dc_sig_none", &[("YawLeftButton", "Keyboard", 0, "Key_A")]);
    call(
        &mut p,
        "save_settings",
        json!({"seenReport": "1766000000-abc"}),
    );
    let (sig, seen) = sig_of(&mut p);
    assert_eq!(sig, Value::Null);
    assert_eq!(seen, json!(false));
}
