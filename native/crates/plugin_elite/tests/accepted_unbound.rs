// SPDX-License-Identifier: GPL-3.0-only
//! Accepted unbound commands (15 S53). Every test here fails on the old code: the plugin has no
//! `accept_unbound`, `undo_unbound`, `accepted_unbound` or `unbound_commands` method (each answers
//! `unknown_method`) and `areas` has no `acceptedUnbound`.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, command, pilot, result};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};

fn ship_unbound(p: &mut Plugin) -> i64 {
    let reply = call(p, "areas", json!({}));
    result(&reply)[1]["unbound"].as_i64().unwrap()
}

fn accepted(p: &mut Plugin) -> Vec<Value> {
    let reply = call(p, "accepted_unbound", json!({}));
    result(&reply)["acceptedUnbound"]
        .as_array()
        .unwrap()
        .clone()
}

/// The Ship group holding `id`, and the unbound ids of that group.
fn group_of(p: &mut Plugin, id: &str) -> (String, Vec<String>) {
    let list = result(&call(p, "list_commands", json!({"area": "ship"}))).clone();
    let group = list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| {
            g["commands"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["id"] == json!(id))
        })
        .unwrap();
    let name = group["name"].as_str().unwrap().to_string();
    let reply = call(
        p,
        "unbound_commands",
        json!({"area": "ship", "group": name}),
    );
    let ids = result(&reply)["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    (name, ids)
}

#[test]
fn accepting_one_unbound_command_drops_the_count_and_lists_it() {
    let (mut p, _, _) = pilot("unb_one");
    assert_eq!(ship_unbound(&mut p), 2, "Yaw Axis and Engine Boost");
    let reply = call(
        &mut p,
        "accept_unbound",
        json!({"commands": ["YawAxisRaw"]}),
    );
    let list = result(&reply)["acceptedUnbound"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["command"], json!("YawAxisRaw"));
    assert_eq!(list[0]["area"], json!("ship"));
    assert_eq!(list[0]["areaName"], json!("Ship"));
    assert!(list[0]["name"].as_str().is_some_and(|n| !n.is_empty()));
    assert!(list[0]["group"].as_str().is_some_and(|n| !n.is_empty()));
    assert_eq!(ship_unbound(&mut p), 1);
    let areas = result(&call(&mut p, "areas", json!({}))).clone();
    assert_eq!(areas[1]["acceptedUnbound"], json!(1));
    let rows = result(&call(&mut p, "list_commands", json!({"area": "ship"}))).clone();
    assert_eq!(command(&rows, "YawAxisRaw")["acceptedUnbound"], json!(true));
    assert_eq!(
        command(&rows, "UseBoostJuice")["acceptedUnbound"],
        json!(false)
    );
}

#[test]
fn accepting_a_group_moves_all_its_unbound_commands_and_undo_brings_them_back() {
    let (mut p, _, _) = pilot("unb_group");
    let (group, ids) = group_of(&mut p, "YawAxisRaw");
    assert!(ids.contains(&"YawAxisRaw".to_string()));
    let before = ship_unbound(&mut p);
    call(&mut p, "accept_unbound", json!({"commands": ids}));
    assert_eq!(ship_unbound(&mut p), before - ids.len() as i64);
    let shown = accepted(&mut p);
    assert_eq!(shown.len(), ids.len());
    assert!(shown.iter().all(|r| r["group"] == json!(group)));
    // The group has nothing left to accept.
    assert_eq!(group_of(&mut p, "YawAxisRaw").1.len(), 0);
    // Undo one: back in the count, gone from the list.
    let reply = call(&mut p, "undo_unbound", json!({"commands": ["YawAxisRaw"]}));
    assert_eq!(
        result(&reply)["acceptedUnbound"].as_array().unwrap().len(),
        ids.len() - 1
    );
    assert_eq!(ship_unbound(&mut p), before - ids.len() as i64 + 1);
    // Undo the rest.
    call(&mut p, "undo_unbound", json!({"commands": ids}));
    assert_eq!(ship_unbound(&mut p), before);
    assert!(accepted(&mut p).is_empty());
}

#[test]
fn accepted_unbound_survives_a_restart_and_other_settings_saves() {
    let (mut p, bindings, data) = pilot("unb_reload");
    call(
        &mut p,
        "accept_unbound",
        json!({"commands": ["UseBoostJuice"]}),
    );
    call(&mut p, "save_settings", json!({"watch": false}));
    let text = std::fs::read_to_string(data.join("settings.json")).unwrap();
    let saved: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(saved["acceptedUnbound"], json!(["UseBoostJuice"]));
    assert_eq!(saved["acceptedConflicts"], json!([]), "the rest is kept");
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["acceptedUnbound"], json!(["UseBoostJuice"]));
    // A new plugin object on the same data folder sees it.
    let mut q = Plugin::new();
    let args = json!({"interface": 1, "dataFolder": data.to_string_lossy(), "testMode": true, "programVersion": "0.0.0"});
    result(&call(&mut q, "start", args));
    let _ = &bindings;
    let reply = call(&mut q, "settings", json!({}));
    assert_eq!(result(&reply)["acceptedUnbound"], json!(["UseBoostJuice"]));
}

#[test]
fn a_bound_command_is_never_shown_as_accepted_unbound_and_odd_ids_are_refused() {
    let (mut p, _, _) = pilot("unb_bound");
    // PitchAxisRaw is bound in the Pilot keybinds.
    let reply = call(
        &mut p,
        "accept_unbound",
        json!({"commands": ["PitchAxisRaw", "YawAxisRaw"]}),
    );
    let list = result(&reply)["acceptedUnbound"].as_array().unwrap();
    assert_eq!(list.len(), 1, "only the unbound one is listed");
    assert_eq!(list[0]["command"], json!("YawAxisRaw"));
    assert_eq!(ship_unbound(&mut p), 1, "a bound command changes no count");
    for bad in [json!([]), json!(["a b"]), json!([1]), json!("YawAxisRaw")] {
        let reply = call(&mut p, "accept_unbound", json!({"commands": bad}));
        assert_eq!(reply["error"]["code"], json!("bad_value"));
    }
}
