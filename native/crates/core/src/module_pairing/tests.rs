// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's lists and the Device Mapping Editor's device list over a fake of every
//! seam they read, answering what the frozen Python modules were answered in each of five
//! worlds (`test/golden_files/make_module_pairing_expected.py`,
//! `module_pairing_expected.json`): a profile open or not, a stick gone, an alias, a claimed
//! vJoy. Each world's rows, and every input list of every source module, must match.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use serde_json::{json, Value as Json};

use super::*;
use crate::dest_text::DestFacts;
use crate::pairing::{ItemRow, RefRow};

const GOLDEN: &str = include_str!("../../../../../test/golden_files/module_pairing_expected.json");

struct World {
    world: Json,
    last: Mutex<String>,
}

fn key(args: Json) -> String {
    serde_json::to_string(&args).unwrap()
}

/// Python's `json.dumps` of a list of arguments, as the generator keyed its record.
fn py_key(args: &[Json]) -> String {
    let parts: Vec<String> = args
        .iter()
        .map(|a| match a {
            Json::String(s) => {
                crate::pyjson::dumps(&Json::String(s.clone()), &crate::pyjson::Style::DEFAULT)
            }
            other => other.to_string(),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

impl World {
    fn table(&self, name: &str, args: &[Json]) -> &Json {
        let found = &self.world[name][py_key(args)];
        assert!(
            !self.world[name].is_null() && self.world[name].get(py_key(args)).is_some(),
            "no answer recorded: {name} {}",
            py_key(args)
        );
        found
    }

    fn pairs(&self, name: &str) -> Vec<(String, String)> {
        self.world[name]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }
}

impl DestFacts for World {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.table("vjoy_module_name", &[json!(vjoy_id)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        let claim = self.table("vjoy_claim", &[json!(vjoy_id)]);
        if claim.is_null() {
            json!({})
        } else {
            claim.clone()
        }
    }
}

impl PairingPort for World {
    fn items(&self, guid: &str) -> crate::error::Result<Vec<ItemRow>> {
        *self.last.lock().unwrap() = guid.to_owned();
        let rows = self.world["items"][guid]
            .as_array()
            .unwrap_or_else(|| panic!("no items recorded for {guid}"));
        Ok(rows
            .iter()
            .map(|r| ItemRow {
                input_type: r[0].as_i64(),
                input_id: r[1].clone(),
            })
            .collect())
    }
    fn item_refs(&self, index: usize) -> crate::error::Result<Vec<RefRow>> {
        let guid = self.last.lock().unwrap().clone();
        Ok(self.world["refs"][&guid][index]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| RefRow {
                role: row[0].as_str().unwrap().to_owned(),
                own: row[1].as_bool().unwrap(),
                action_tag: row[2].as_str().unwrap().to_owned(),
                target: row[3].as_array().unwrap().clone(),
                xbox_labelled: row[4].as_bool().unwrap(),
            })
            .collect())
    }
    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.table("vjoy_guid", &[json!(vjoy_id)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn init_device_name(&self, uid: &str) -> crate::error::Result<String> {
        Ok(self.world["init_device_name"][uid]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }
    /// The recorded Python world's answer (`pairing.device_label`): a built-in's name, the
    /// shown name, else the device's own name.
    fn device_name(&self, guid: &str) -> String {
        if let Some(uid) = crate::pairing::guid_text(guid) {
            for table in ["internal_name", "shown_name"] {
                match self.world[table][&uid].as_str() {
                    Some(name) if !name.is_empty() => return name.to_owned(),
                    _ => {}
                }
            }
        }
        crate::pairing::device_name(self, guid)
    }
}

impl ModulePairingPort for World {
    fn physical_devices(&self) -> Vec<(String, String)> {
        self.pairs("physical")
    }
    fn input_devices(&self) -> Vec<(String, String)> {
        self.pairs("input_devices")
    }
    fn joystick_devices(&self) -> Vec<(String, String)> {
        self.pairs("joystick")
    }
    fn profile_devices(&self) -> Option<Vec<String>> {
        self.world["profile_devices"]
            .as_array()
            .map(|a| a.iter().map(|g| g.as_str().unwrap().to_owned()).collect())
    }
    fn device_kind(&self, guid: &str, name: &str) -> String {
        self.table("device_kind", &[json!(guid), json!(name)])
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn home_key(&self, kind: &str) -> String {
        self.table("home_key", &[json!(kind)])
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn is_internal_kind(&self, kind: &str) -> bool {
        self.table("internal_kind", &[json!(kind)])
            .as_bool()
            .unwrap()
    }
    fn kind_display_name(&self, kind: &str) -> String {
        self.table("kind_display_name", &[json!(kind)])
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn module_devices(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn internal_inputs(&self) -> Vec<(String, String)> {
        self.pairs("internal")
    }
    fn store_exists(&self, name: &str, guid: &str) -> bool {
        self.table("store_exists", &[json!(name), json!(guid)])
            .as_bool()
            .unwrap()
    }
    fn store_read(&self, name: &str, guid: &str) -> Option<Json> {
        let doc = self.table("store_read", &[json!(name), json!(guid)]);
        (!doc.is_null()).then(|| doc.clone())
    }
    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>> {
        let module = self.table("output_module", &[json!(vjoy_id)]);
        if module.is_null() {
            return None;
        }
        let doc = &module["doc"];
        Some((!doc.is_null()).then(|| doc.clone()))
    }
    fn display_name(&self, key: &str, default: &str) -> String {
        self.table("display_name", &[json!(key), json!(default)])
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn builtin_label(&self, kind: &str, input_type: i64, hid: i64) -> String {
        self.table(
            "builtin_label",
            &[json!(kind), json!(input_type), json!(hid)],
        )
        .as_str()
        .unwrap()
        .to_owned()
    }
    fn osc_uid(&self, kind: &str, number: i64) -> String {
        self.table("osc_uid", &[json!(kind), json!(number)])
            .as_str()
            .unwrap()
            .to_owned()
    }
}

fn golden() -> Json {
    serde_json::from_str(GOLDEN).unwrap()
}

#[test]
fn every_list_of_every_world_is_pythons() {
    let golden = golden();
    for scenario in golden["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let port = World {
            world: scenario["world"].clone(),
            last: Mutex::new(String::new()),
        };
        // The source modules with vJoy wires.
        let rows: Vec<Json> = device_rows(&port)
            .unwrap()
            .iter()
            .map(|r| {
                json!({"guid": r.guid, "name": r.name, "deviceName": r.device_name,
                       "pairLabel": r.pair_label, "mapped": true, "destEmpty": r.dest_empty})
            })
            .collect();
        assert_eq!(
            Json::Array(rows),
            scenario["device_rows"],
            "{name}: device_rows"
        );
        // Each source module's wired inputs of each kind.
        for case in scenario["pair_rows"].as_array().unwrap() {
            let rows: Vec<Json> = module_pair_rows(
                &port,
                case["guid"].as_str().unwrap(),
                case["deviceName"].as_str().unwrap(),
                case["type"].as_i64().unwrap(),
            )
            .unwrap()
            .iter()
            .map(|r| {
                json!({"identifier": r.identifier, "label": r.label, "vjoyId": r.vjoy_id,
                       "vjoyInput": r.vjoy_input, "vjoyLabel": r.vjoy_label,
                       "vjoyGuid": r.vjoy_guid, "destClaimed": r.dest_claimed})
            })
            .collect();
            assert_eq!(
                Json::Array(rows),
                case["rows"],
                "{name}: pair rows of {} ({}) type {}",
                case["guid"],
                case["deviceName"],
                case["type"]
            );
        }
        // The Device Mapping Editor's list.
        let rows: Vec<Json> = viewer_device_rows(&port)
            .unwrap()
            .iter()
            .map(|r| {
                json!({"guid": r.guid, "name": r.name, "pairLabel": r.pair_label, "mapped": r.mapped})
            })
            .collect();
        assert_eq!(
            Json::Array(rows),
            scenario["viewer_rows"],
            "{name}: viewer_rows"
        );
    }
    let _ = key;
}

// ---- 03 S154, S157 (to-do 211 VIEWER-COMPLAINT) -------------------------------------------

fn target(mode: &str, kind: &str, vjoy: i64, input: i64) -> ModeTarget {
    ModeTarget {
        mode: mode.to_owned(),
        out_kind: kind.to_owned(),
        vjoy_id: vjoy,
        vjoy_input: input,
        word: String::new(),
    }
}

fn chain(modes: &[&str]) -> Vec<String> {
    modes.iter().map(|m| (*m).to_owned()).collect()
}

/// S154: the mode's own binding wins, else the nearest parent's; none in the chain is none.
/// (New: old code had no modes at all.)
#[test]
fn the_active_modes_target_is_its_own_else_its_parents() {
    let targets = [target("Run", "axis", 1, 2), target("Extra", "axis", 1, 7)];
    assert_eq!(
        target_in(&targets, &chain(&["Extra", "Run"]))
            .unwrap()
            .vjoy_input,
        7
    );
    assert_eq!(
        target_in(&targets, &chain(&["Power", "Run"]))
            .unwrap()
            .vjoy_input,
        2
    );
    assert_eq!(target_in(&targets, &chain(&["Run"])).unwrap().vjoy_input, 2);
    let only_extra = [target("Extra", "button", 2, 30)];
    assert!(
        target_in(&only_extra, &chain(&["Run"])).is_none(),
        "dimmed in Run"
    );
}

/// S157: the card's usual vJoy is the one most of its top-mode rows send to (lower number on
/// a tie); Change Modes and rows with nothing in the top mode don't count.
#[test]
fn the_usual_vjoy_is_the_one_most_top_mode_rows_send_to() {
    let rows = [
        vec![target("Run", "axis", 3, 1)],
        vec![
            target("Run", "button", 3, 1),
            target("Power", "button", 2, 30),
        ],
        vec![target("Power", "button", 2, 31)],
        vec![target("Run", "mode", 0, 0)],
        vec![target("Run", "button", 2, 5)],
    ];
    let refs: Vec<&[ModeTarget]> = rows.iter().map(Vec::as_slice).collect();
    assert_eq!(usual_vjoy(&refs, &chain(&["Run"])), 3);
    let tie = [
        vec![target("Run", "button", 4, 1)],
        vec![target("Run", "button", 2, 1)],
    ];
    let refs: Vec<&[ModeTarget]> = tie.iter().map(Vec::as_slice).collect();
    assert_eq!(usual_vjoy(&refs, &chain(&["Run"])), 2);
    assert_eq!(usual_vjoy(&[], &chain(&["Run"])), 0);
}

/// S154: a child mode's binding that sends nothing (kind "") is the target that counts there,
/// as at run time; the parent's vJoy target doesn't show through. Old code had no such target,
/// so `target_in` fell through to the parent's.
#[test]
fn a_binding_that_sends_nothing_still_replaces_the_parents() {
    let targets = [target("Run", "button", 1, 6), target("Extra", "", 0, 0)];
    let found = target_in(&targets, &chain(&["Extra", "Run"])).unwrap();
    assert_eq!(found.out_kind, "");
    assert_eq!(target_in(&targets, &chain(&["Run"])).unwrap().vjoy_input, 6);
}
