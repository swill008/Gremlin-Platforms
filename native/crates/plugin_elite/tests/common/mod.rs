// SPDX-License-Identifier: GPL-3.0-only
//! Shared test helpers: a started plugin over fixture files in a folder inside the test folder.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code"
)]

use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// The test folder: everything the plugin may read in test mode is inside it.
pub fn test_root() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("elite-plugin-tests")
}

pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// One request, the reply parsed.
pub fn call(plugin: &mut Plugin, method: &str, args: Value) -> Value {
    let request = json!({"id": 17, "method": method, "args": args}).to_string();
    let reply: Value = serde_json::from_str(&plugin.handle(&request)).unwrap();
    assert_eq!(reply["id"], json!(17), "the reply carries the request id");
    reply
}

/// The `result` of an ok reply; panics with the reply when it is an error.
pub fn result(reply: &Value) -> &Value {
    assert_eq!(reply["ok"], json!(true), "reply: {reply}");
    &reply["result"]
}

/// A started plugin in test mode whose Elite folder holds the given fixture files.
/// Returns the plugin, the fake Bindings folder and the plugin's data folder.
pub fn started(test_name: &str, files: &[&str]) -> (Plugin, PathBuf, PathBuf) {
    let root = test_root();
    std::env::set_var("GREMLIN_TEST_PLUGINS_DIR", &root);
    let dir = root.join(test_name);
    let _ = fs::remove_dir_all(&dir);
    let bindings = dir.join("Bindings");
    let data = dir.join("data");
    fs::create_dir_all(&bindings).unwrap();
    for f in files {
        fs::copy(fixture(f), bindings.join(f)).unwrap();
    }
    let mut plugin = Plugin::new();
    let reply = call(
        &mut plugin,
        "start",
        json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0.0.0"}),
    );
    result(&reply);
    let reply = call(
        &mut plugin,
        "set_settings",
        json!({"bindingsFolder": bindings.to_string_lossy()}),
    );
    result(&reply);
    (plugin, bindings, data)
}

/// A fake game install inside a test's folder: `<dir>/Game/Products/elite-dangerous-odyssey-64/
/// ControlSchemes` with `DeviceMappings.xml` and the given fixture files, set as the Game folder.
pub fn with_game(plugin: &mut Plugin, bindings: &Path, files: &[&str]) -> PathBuf {
    let game = bindings.parent().unwrap().join("Game");
    let control_schemes = game
        .join("Products")
        .join("elite-dangerous-odyssey-64")
        .join("ControlSchemes");
    fs::create_dir_all(&control_schemes).unwrap();
    fs::copy(
        fixture("DeviceMappings.xml"),
        control_schemes.join("DeviceMappings.xml"),
    )
    .unwrap();
    for f in files {
        fs::copy(fixture(f), control_schemes.join(f)).unwrap();
    }
    let reply = call(
        plugin,
        "set_settings",
        json!({"gameFolder": game.to_string_lossy()}),
    );
    result(&reply);
    game
}

/// The standard fixture set.
pub const STANDARD: [&str; 4] = [
    "StartPreset.4.start",
    "Custom.4.2.binds",
    "Custom.4.0.binds",
    "Sample2.4.0.binds",
];

/// One command of a `list_commands` result.
pub fn command<'a>(list: &'a Value, id: &str) -> &'a Value {
    for group in list["groups"].as_array().unwrap() {
        for c in group["commands"].as_array().unwrap() {
            if c["id"] == json!(id) {
                return c;
            }
        }
    }
    panic!("command {id} not in {list}");
}

/// A started plugin whose four areas all use the keybinds `Pilot` (fixture `Pilot.4.2.binds`),
/// with a fake game for `DeviceMappings.xml`. Returns the plugin, the Bindings folder and the
/// data folder.
pub fn pilot(test_name: &str) -> (Plugin, PathBuf, PathBuf) {
    let (mut plugin, bindings, data) = started(test_name, &["Pilot.4.2.binds"]);
    fs::write(
        bindings.join("StartPreset.4.start"),
        "Pilot\r\nPilot\r\nPilot\r\nPilot\r\n",
    )
    .unwrap();
    with_game(&mut plugin, &bindings, &[]);
    (plugin, bindings, data)
}
