// SPDX-License-Identifier: GPL-3.0-only
//! Keybinds Properties and friendly names (S50), on the user's real keybinds
//! (tests/fixtures/real_bindings). Each test fails on the old code: the methods
//! `keybinds_properties` and `set_friendly_name` and the `friendlyName` field did not exist.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, fixture, result, started, with_game};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// A plugin over a fake Bindings folder holding the real keybinds, with those keybinds also
/// imported from a file outside it. Returns (plugin, data folder, id).
fn real(test: &str) -> (Plugin, PathBuf, String) {
    let (mut p, bindings, data) = started(test, &[]);
    let real = fixture("real_bindings");
    for f in ["StartPreset.4.start", "Custom.4.2.binds"] {
        fs::copy(real.join(f), bindings.join(f)).unwrap();
    }
    with_game(&mut p, &bindings, &[]);
    let downloads = bindings.parent().unwrap().join("Downloads");
    fs::create_dir_all(&downloads).unwrap();
    let file = downloads.join("Real.binds");
    fs::copy(real.join("Custom.4.2.binds"), &file).unwrap();
    let reply = call(
        &mut p,
        "import_keybinds",
        json!({"path": file.to_string_lossy(), "from": "Alex's folder", "devices": []}),
    );
    let id = result(&reply)["id"].as_str().unwrap().to_string();
    (p, data, id)
}

fn props(p: &mut Plugin, id: &str) -> Value {
    result(&call(p, "keybinds_properties", json!({"keybinds": id}))).clone()
}

fn count(devices: &Value, key: &str) -> u64 {
    devices
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["key"] == json!(key))
        .unwrap_or_else(|| panic!("no device {key} in {devices}"))["commands"]
        .as_u64()
        .unwrap()
}

#[test]
fn properties_device_counts_match_the_hardware_section_and_an_unused_xbox_controller_is_zero() {
    let (mut p, _, id) = real("props_counts");
    let hw = call(&mut p, "hardware", json!({"keybinds": id, "devices": []}));
    let hw = result(&hw)["devices"].clone();
    let pr = props(&mut p, &id);
    for d in hw.as_array().unwrap() {
        let key = d["key"].as_str().unwrap();
        assert_eq!(
            count(&pr["devices"], key),
            d["commands"].as_u64().unwrap(),
            "{key}"
        );
    }
    let used = hw.as_array().unwrap().len();
    let rows = pr["devices"].as_array().unwrap();
    let pad = rows.iter().find(|d| d["kind"] == json!("gamepad")).unwrap();
    assert_eq!(pad["commands"], json!(0), "{pr}");
    assert_eq!(pad["kindText"], json!("an Xbox-style controller"));
    assert!(rows.len() > used, "the unused kinds are listed too: {pr}");
    // The same file's totals.
    assert!(pr["commands"]["total"].as_u64().unwrap() > 100, "{pr}");
    assert!(pr["commands"]["bound"].as_u64().unwrap() > 0);
    assert!(pr["commands"]["bound"].as_u64() <= pr["commands"]["total"].as_u64());
    assert_eq!(pr["file"], json!(format!("{id}.binds")));
    assert_eq!(pr["imported"]["from"], json!("Alex's folder"));
    assert!(pr["imported"]["time"].as_u64().unwrap() > 1_700_000_000);
    assert_eq!(pr["active"], json!(false));
}

#[test]
fn properties_of_elites_own_keybinds_match_their_hardware_and_are_active() {
    let (mut p, _, _) = real("props_own");
    let hw = call(
        &mut p,
        "hardware",
        json!({"keybinds": "game", "devices": []}),
    );
    let hw = result(&hw)["devices"].clone();
    let pr = props(&mut p, "game");
    for d in hw.as_array().unwrap() {
        let key = d["key"].as_str().unwrap();
        assert_eq!(count(&pr["devices"], key), d["commands"].as_u64().unwrap());
    }
    assert_eq!(pr["active"], json!(true), "{pr}");
    assert_eq!(pr["imported"], Value::Null);
    assert_eq!(pr["friendlyName"], json!(""));
}

#[test]
fn a_friendly_name_shows_in_the_list_and_properties_survives_a_reload_and_an_empty_name_clears_it()
{
    let (mut p, data, id) = real("props_friendly");
    let r = call(
        &mut p,
        "set_friendly_name",
        json!({"keybinds": id, "name": "  VKB Gladiator pair  "}),
    );
    assert_eq!(result(&r)["friendlyName"], json!("VKB Gladiator pair"));
    let friendly = |p: &mut Plugin| -> Value {
        let list = call(p, "keybinds", json!({}));
        let items = result(&list)["items"].as_array().unwrap().clone();
        let imported = items.iter().find(|i| i["id"] == json!(id)).unwrap();
        let game = items.iter().find(|i| i["id"] == json!("game")).unwrap();
        assert_eq!(game["friendlyName"], json!(""));
        imported["friendlyName"].clone()
    };
    assert_eq!(friendly(&mut p), json!("VKB Gladiator pair"));
    assert_eq!(
        props(&mut p, &id)["friendlyName"],
        json!("VKB Gladiator pair")
    );
    // A new plugin over the same data folder: the name was saved in the settings file.
    let mut q = Plugin::new();
    let r = call(
        &mut q,
        "start",
        json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0.0.0"}),
    );
    result(&r);
    assert_eq!(friendly(&mut q), json!("VKB Gladiator pair"));
    assert_eq!(
        props(&mut q, &id)["friendlyName"],
        json!("VKB Gladiator pair")
    );
    // Settings saved by the window keep it.
    result(&call(&mut q, "save_settings", json!({"lastTab": "ship"})));
    assert_eq!(friendly(&mut q), json!("VKB Gladiator pair"));
    // Empty clears it.
    result(&call(
        &mut q,
        "set_friendly_name",
        json!({"keybinds": id, "name": ""}),
    ));
    assert_eq!(friendly(&mut q), json!(""));
    assert_eq!(props(&mut q, &id)["friendlyName"], json!(""));
}

#[test]
fn your_own_keybinds_can_be_named_and_cleared_and_unknown_ones_cannot() {
    // Failed on the old code: Elite's own keybinds were refused (code `refused`).
    let (mut p, data, _) = real("props_own_name");
    let game = |p: &mut Plugin| -> (Value, Value) {
        let list = call(p, "keybinds", json!({}));
        let items = result(&list)["items"].as_array().unwrap().clone();
        let g = items.iter().find(|i| i["id"] == json!("game")).unwrap();
        (
            g["friendlyName"].clone(),
            props(p, "game")["friendlyName"].clone(),
        )
    };
    for id in ["game", "active", ""] {
        let r = call(
            &mut p,
            "set_friendly_name",
            json!({"keybinds": id, "name": " My ship "}),
        );
        assert_eq!(result(&r)["friendlyName"], json!("My ship"), "{r}");
        assert_eq!(game(&mut p), (json!("My ship"), json!("My ship")));
    }
    // It survives a reload; an empty name clears it back to "Your keybinds".
    let mut q = Plugin::new();
    result(&call(
        &mut q,
        "start",
        json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0.0.0"}),
    ));
    assert_eq!(game(&mut q), (json!("My ship"), json!("My ship")));
    result(&call(
        &mut q,
        "set_friendly_name",
        json!({"keybinds": "game", "name": ""}),
    ));
    assert_eq!(game(&mut q), (json!(""), json!("")));
    // Delete stays refused for your own keybinds.
    let r = call(&mut q, "delete_keybinds", json!({"id": "game"}));
    assert_eq!(r["error"]["code"], json!("refused"), "{r}");
    let r = call(
        &mut q,
        "set_friendly_name",
        json!({"keybinds": "nope", "name": "X"}),
    );
    assert_eq!(r["error"]["code"], json!("no_keybinds"), "{r}");
}

#[test]
fn deleting_imported_keybinds_forgets_their_friendly_name() {
    let (mut p, data, id) = real("props_delete");
    result(&call(
        &mut p,
        "set_friendly_name",
        json!({"keybinds": id, "name": "Mine"}),
    ));
    result(&call(&mut p, "delete_keybinds", json!({"id": id})));
    let text = fs::read_to_string(data.join("settings.json")).unwrap();
    assert!(!text.contains("Mine"), "{text}");
}

// Fails on the old code: the devices were listed most used first, and in the user's keybinds vJoy 2
// (36 commands) has more than vJoy 1 (35), so vJoy 2 came before vJoy 1. The approved picture
// lists vJoy 1 first, and keeps the vJoy lines together.
#[test]
fn properties_and_hardware_list_vjoy_1_before_vjoy_2_together() {
    let (mut p, _, id) = real("props_vjoy_order");
    let pr = props(&mut p, &id);
    let hw = result(&call(
        &mut p,
        "hardware",
        json!({"keybinds": id, "devices": []}),
    ))
    .clone();
    for (what, rows) in [("properties", &pr["devices"]), ("hardware", &hw["devices"])] {
        let keys: Vec<&str> = rows
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|d| d["key"].as_str())
            .collect();
        let one = keys.iter().position(|k| *k == "vJoy:0").unwrap();
        let two = keys.iter().position(|k| *k == "vJoy:1").unwrap();
        assert_eq!(
            two,
            one + 1,
            "{what}: vJoy 1 then vJoy 2, together: {keys:?}"
        );
    }
}
