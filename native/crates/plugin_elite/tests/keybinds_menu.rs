// SPDX-License-Identifier: GPL-3.0-only
//! The keybinds right-click menu methods (S51), on the user's real keybinds
//! (tests/fixtures/real_bindings). Each test fails on the old code: the methods
//! `duplicate_keybinds`, `export_keybinds` and `keybinds_file` did not exist (the plugin
//! answered `unknown_method`).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, fixture, result, started, with_game};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// (plugin, Bindings folder, data folder, imported id, bytes of the real file).
fn real(test: &str) -> (Plugin, PathBuf, PathBuf, String, Vec<u8>) {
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
    let bytes = fs::read(&file).unwrap();
    (p, bindings, data, id, bytes)
}

fn items(p: &mut Plugin) -> Vec<Value> {
    result(&call(p, "keybinds", json!({})))["items"]
        .as_array()
        .unwrap()
        .clone()
}

fn code(reply: &Value) -> String {
    assert_eq!(reply["ok"], json!(false), "reply: {reply}");
    reply["error"]["code"].as_str().unwrap().to_string()
}

#[test]
fn duplicating_imported_keybinds_copies_the_bytes_and_names_the_copy() {
    let (mut p, _, data, id, bytes) = real("menu_dup_imported");
    call(
        &mut p,
        "set_friendly_name",
        json!({"keybinds": id, "name": "VKB pair"}),
    );
    let before = items(&mut p);
    let reply = call(&mut p, "duplicate_keybinds", json!({"keybinds": id}));
    let new = result(&reply).clone();
    let new_id = new["id"].as_str().unwrap();
    assert_ne!(new_id, id);
    assert_eq!(new["source"], json!("imported"));
    assert_eq!(new["friendlyName"], json!("VKB pair (copy)"));
    assert!(new["name"].as_str().unwrap().ends_with(" (copy)"));
    let kept = data.join("keybinds").join(format!("{new_id}.binds"));
    assert_eq!(fs::read(kept).unwrap(), bytes);
    let after = items(&mut p);
    assert_eq!(after.len(), before.len() + 1);
    let orig = after.iter().find(|i| i["id"] == json!(id)).unwrap();
    assert_eq!(orig, before.iter().find(|i| i["id"] == json!(id)).unwrap());
    assert_eq!(orig["friendlyName"], json!("VKB pair"));
    let listed = after.iter().find(|i| i["id"] == json!(new_id)).unwrap();
    assert_eq!(listed["friendlyName"], json!("VKB pair (copy)"));
}

#[test]
fn duplicating_your_own_keybinds_makes_a_new_imported_entry() {
    let (mut p, _, _, _, bytes) = real("menu_dup_own");
    let before = items(&mut p).len();
    let reply = call(&mut p, "duplicate_keybinds", json!({"keybinds": "game"}));
    let new = result(&reply);
    assert_eq!(new["source"], json!("imported"));
    assert!(new["name"].as_str().unwrap().ends_with(" (copy)"));
    assert_eq!(items(&mut p).len(), before + 1);
    let file = call(&mut p, "keybinds_file", json!({"keybinds": new["id"]}));
    assert_eq!(
        fs::read(result(&file)["path"].as_str().unwrap()).unwrap(),
        bytes
    );
}

#[test]
fn exporting_writes_identical_bytes_at_the_chosen_path() {
    let (mut p, bindings, _, id, bytes) = real("menu_export");
    let out = bindings.parent().unwrap().join("Out");
    fs::create_dir_all(&out).unwrap();
    for keybinds in [id.as_str(), "game"] {
        let target = out.join(format!("{keybinds}.binds"));
        let reply = call(
            &mut p,
            "export_keybinds",
            json!({"keybinds": keybinds, "path": target.to_string_lossy()}),
        );
        assert_eq!(result(&reply)["path"], json!(target.to_string_lossy()));
        assert_eq!(fs::read(&target).unwrap(), bytes);
    }
}

#[test]
fn exporting_is_refused_for_a_relative_path_the_bindings_folder_and_the_store() {
    let (mut p, bindings, data, id, _) = real("menu_export_refused");
    let relative = call(
        &mut p,
        "export_keybinds",
        json!({"keybinds": id, "path": "x.binds"}),
    );
    assert_eq!(code(&relative), "bad_request");
    for dir in [bindings, data.join("keybinds")] {
        let target = dir.join("Copy.binds");
        let reply = call(
            &mut p,
            "export_keybinds",
            json!({"keybinds": id, "path": target.to_string_lossy()}),
        );
        assert_eq!(code(&reply), "refused", "{dir:?}");
        assert!(!target.exists());
    }
}

#[test]
fn keybinds_file_gives_an_existing_path() {
    let (mut p, bindings, data, id, bytes) = real("menu_file");
    let reply = call(&mut p, "keybinds_file", json!({"keybinds": id}));
    let path = PathBuf::from(result(&reply)["path"].as_str().unwrap());
    assert!(path.is_file() && path.starts_with(data.join("keybinds")));
    assert_eq!(fs::read(path).unwrap(), bytes);
    let own = call(&mut p, "keybinds_file", json!({"keybinds": "game"}));
    let own = PathBuf::from(result(&own)["path"].as_str().unwrap());
    assert!(own.is_file());
    assert!(own.starts_with(&bindings) || own.exists());
    let none = call(&mut p, "keybinds_file", json!({"keybinds": "nope"}));
    assert_eq!(code(&none), "no_keybinds");
}
