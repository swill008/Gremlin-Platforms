// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's backend over fakes: the lists answer what the old program modules
//! gave in each world of `test/golden_files/module_pairing_expected.json` (the rules are
//! tested in `gremlin_core::module_pairing`; here the rows reach the window as it reads
//! them), the claimed lists keep what they read until dropped, and the input thread's events
//! reach a card while its list is rebuilt and the profile is edited.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::dest_text::DestFacts;
use gremlin_core::error::Result;
use gremlin_core::pairing::{ItemRow, PairingPort, RefRow};
use gremlin_core::threads;
use serde_json::{json, Value as Json};

use super::*;
use crate::input_viewer_window::{
    pair_on_event, pair_refresh_vjoy_ids, pair_set_guid, EventKind, LiveEvent, PairLive,
};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/module_pairing_expected.json");

/// A world of the golden answering every seam, and what the viewer takes beyond them.
struct Owners {
    world: Json,
    last: Mutex<String>,
    /// The profile has no wires now (an edit that took them away).
    unwired: AtomicBool,
    held: AtomicBool,
    running: AtomicBool,
}

fn py_key(args: &[Json]) -> String {
    let parts: Vec<String> = args
        .iter()
        .map(|a| match a {
            Json::String(s) => gremlin_core::pyjson::dumps(
                &Json::String(s.clone()),
                &gremlin_core::pyjson::Style::DEFAULT,
            ),
            other => other.to_string(),
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

impl Owners {
    fn new(scenario: &Json) -> Owners {
        Owners {
            world: scenario["world"].clone(),
            last: Mutex::new(String::new()),
            unwired: AtomicBool::new(false),
            held: AtomicBool::new(false),
            running: AtomicBool::new(true),
        }
    }

    fn table(&self, name: &str, args: &[Json]) -> &Json {
        let key = py_key(args);
        self.world[name]
            .get(&key)
            .unwrap_or_else(|| panic!("no answer recorded: {name} {key}"))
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

impl DestFacts for Owners {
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

impl PairingPort for Owners {
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>> {
        *self.last.lock().unwrap() = guid.to_owned();
        // The profile is edited meanwhile in a race: it then answers as it is now.
        let unwired = self.unwired.load(Ordering::SeqCst) && guid.starts_with("97b7");
        let rows = if unwired {
            Vec::new()
        } else {
            self.world["items"][guid]
                .as_array()
                .cloned()
                .unwrap_or_default()
        };
        Ok(rows
            .iter()
            .map(|r| ItemRow {
                input_type: r[0].as_i64(),
                input_id: r[1].clone(),
            })
            .collect())
    }
    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>> {
        let guid = self.last.lock().unwrap().clone();
        Ok(self.world["refs"][&guid]
            .get(index)
            .and_then(Json::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|row| RefRow {
                        role: row[0].as_str().unwrap().to_owned(),
                        own: row[1].as_bool().unwrap(),
                        action_tag: row[2].as_str().unwrap().to_owned(),
                        target: row[3].as_array().unwrap().clone(),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.table("vjoy_guid", &[json!(vjoy_id)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn init_device_name(&self, uid: &str) -> Result<String> {
        Ok(self.world["init_device_name"][uid]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }
    /// The recorded the old program world's answer (`pairing.device_label`): a built-in's name, the
    /// shown name, else the device's own name.
    fn device_name(&self, guid: &str) -> String {
        if let Some(uid) = gremlin_core::pairing::guid_text(guid) {
            for table in ["internal_name", "shown_name"] {
                match self.world[table][&uid].as_str() {
                    Some(name) if !name.is_empty() => return name.to_owned(),
                    _ => {}
                }
            }
        }
        gremlin_core::pairing::device_name(self, guid)
    }
}

impl ModulePairingPort for Owners {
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
        let doc = self.world["store_read"].get(py_key(&[json!(name), json!(guid)]))?;
        (!doc.is_null()).then(|| doc.clone())
    }
    fn output_module(&self, vjoy_id: i64) -> Option<Option<Json>> {
        let module = self.table("output_module", &[json!(vjoy_id)]);
        if module.is_null() {
            return None;
        }
        Some((!module["doc"].is_null()).then(|| module["doc"].clone()))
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

impl ViewerOwners for Owners {
    fn vjoy_ids_by_guid(&self) -> Vec<(String, i64)> {
        vec![("33333333333333333333333333333333".to_owned(), 1)]
    }
    fn gremlin_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn vjoy_state(&self, _vjoy_id: i64) -> Vec<(String, i64, f64)> {
        Vec::new()
    }
    fn vjoy_hat_state(&self, _vjoy_id: i64) -> Vec<StateEntry> {
        Vec::new()
    }
    fn vjoy_held(&self, _vjoy_id: i64) -> bool {
        self.held.load(Ordering::SeqCst)
    }
    fn vjoy_taps(&self, _vjoy_id: i64) -> Vec<(String, i64)> {
        Vec::new()
    }
    fn plugged_in(&self, guid: &str, _name: &str) -> bool {
        guid.starts_with("97b7")
    }
    fn axis_positions(&self, _guid: &str) -> Vec<(i64, f64)> {
        Vec::new()
    }
    fn device_shape(&self, guid: &str) -> Option<DeviceShape> {
        guid.starts_with("97b7").then(|| DeviceShape {
            axis_ids: vec![1, 2, 3],
            axis_count: 3,
            button_count: 5,
            hat_count: 1,
        })
    }
    fn input_name(&self, _guid: &str, kind: &str, id: i64) -> Option<String> {
        (kind == "axis" && id == 2).then(|| "Throttle".to_owned())
    }
    fn input_ui_string(&self, kind: &str, id: i64) -> String {
        format!("{kind} {id}")
    }
    fn input_description(&self, _guid: &str, kind: &str, id: i64, mode: &str) -> String {
        format!("{kind} {id} in {mode}")
    }
    fn live_device(&self, _guid: &str, _incoming: &str) -> Option<LiveDevice> {
        None
    }
    fn resolve_vjoy(&self, _name: &str, _guid: &str) -> i64 {
        1
    }
    fn build(&self, f: &mut dyn FnMut(&dyn ModulePairingPort)) {
        f(self);
    }
    fn runtime_active(&self) -> bool {
        false
    }
    fn assert_main(&self, _what: &str) -> Option<String> {
        None
    }
}

fn golden() -> Json {
    serde_json::from_str(GOLDEN).unwrap()
}

fn backend(scenario: usize) -> (Arc<Owners>, Arc<RustViewerBackend>) {
    let owners = Arc::new(Owners::new(&golden()["scenarios"][scenario]));
    (Arc::clone(&owners), RustViewerBackend::new(owners))
}

#[test]
fn the_lists_reach_the_window_as_pythons_rows() {
    let golden = golden();
    for (i, scenario) in golden["scenarios"].as_array().unwrap().iter().enumerate() {
        let (_owners, be) = backend(i);
        let name = scenario["name"].as_str().unwrap();
        let rows: Vec<Json> = ViewerBackend::device_rows(&*be)
            .iter()
            .map(|r| {
                json!({"guid": r.guid, "name": r.name, "deviceName": r.device_name,
                       "pairLabel": r.pair_label, "mapped": true, "destEmpty": r.dest_empty})
            })
            .collect();
        assert_eq!(Json::Array(rows), scenario["device_rows"], "{name}");
        for case in scenario["pair_rows"].as_array().unwrap() {
            let kind = match case["type"].as_i64().unwrap() {
                2 => Kind::Axis,
                3 => Kind::Button,
                _ => continue,
            };
            let rows: Vec<Json> = be
                .mapped_rows(
                    case["guid"].as_str().unwrap(),
                    case["deviceName"].as_str().unwrap(),
                    kind,
                )
                .iter()
                // The golden is the old program's list of one input kind: the axis model also holds the
                // buttons on axes and the hats (03 S156, S157), checked in core.
                .filter(|r| r.in_type == case["type"].as_i64().unwrap())
                .map(|r| {
                    json!({"identifier": r.identifier, "label": r.label, "vjoyId": r.vjoy_id,
                           "vjoyInput": r.vjoy_input, "vjoyLabel": r.vjoy_label,
                           "vjoyGuid": r.vjoy_guid, "destClaimed": r.dest_claimed})
                })
                .collect();
            assert_eq!(Json::Array(rows), case["rows"], "{name}: {}", case["guid"]);
        }
        let rows: Vec<Json> = be
            .viewer_device_rows()
            .iter()
            .map(|r| json!({"guid": r.guid, "name": r.name, "pairLabel": r.pair_label, "mapped": r.mapped}))
            .collect();
        assert_eq!(
            Json::Array(rows),
            scenario["viewer_rows"],
            "{name}: the editor's list"
        );
    }
}

#[test]
fn the_card_watches_the_vjoy_devices_its_source_sends_to() {
    let (_owners, be) = backend(0);
    let left = "97b77b40-07d8-11f0-8028-444553540000";
    assert_eq!(
        be.watched_vjoy(left),
        vec![("33333333333333333333333333333333".to_owned(), 1)]
    );
    // A stick that sends nowhere, and something that is no id.
    assert!(be
        .watched_vjoy("12345678-1234-1234-1234-1234567890ab")
        .is_empty());
    assert_eq!(
        be.hardware_key(left).as_deref(),
        Some("97b77b4007d811f08028444553540000")
    );
    assert_eq!(be.hardware_key("not an id"), None);
}

#[test]
fn a_claimed_list_keeps_its_device_until_it_is_dropped() {
    let (_owners, be) = backend(4);
    let left = "97b77b40-07d8-11f0-8028-444553540000";
    // Not read yet: names from the shared fallback, no description.
    let rows = be.claim_rows(7, "Left stick", left).unwrap();
    assert!(rows.iter().all(|(_, _, label)| !label.is_empty()));
    assert_eq!(be.description(7, left, "axis", 1, "Default"), "");
    let shape = be.read_device(7, left).unwrap();
    assert_eq!(shape.axis_count, 3);
    assert_eq!(
        be.description(7, left, "axis", 1, "Default"),
        "axis 1 in Default"
    );
    let rows = be.claim_rows(7, "Left stick", left).unwrap();
    // axes, then buttons, then hats; the database's name for axis 2.
    let kinds: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    let mut sorted = kinds.clone();
    sorted.sort_by_key(|k| match *k {
        "axis" => 0,
        "button" => 1,
        _ => 2,
    });
    assert_eq!(kinds, sorted);
    if let Some(row) = rows.iter().find(|r| r.0 == "axis" && r.1 == 2) {
        assert_eq!(row.2, "Throttle");
    }
    // A device that can't be read forgets what the list kept.
    assert!(be
        .read_device(7, "12345678-1234-1234-1234-1234567890ab")
        .is_none());
    assert_eq!(be.description(7, left, "axis", 1, "Default"), "");
    // A dropped list forgets at the next call.
    be.read_device(8, left).unwrap();
    crate::input_viewer_window::owner_dropped(8);
    assert_eq!(be.description(8, left, "axis", 1, "Default"), "");
    // A module file with no content has no list.
    assert!(be.claim_rows(7, "Nobody", "").is_none());
}

/// The input thread's events reach a card while its list is rebuilt (the profile is read
/// again and again) and the card's source is set again: nothing hangs, and the last event
/// fed after the last rebuild is what the card shows.
#[test]
fn input_events_reach_the_card_while_the_lists_rebuild() {
    let (owners, be) = backend(0);
    let be: Arc<dyn ViewerBackend> = be;
    let left = "97b77b40-07d8-11f0-8028-444553540000";
    let card = Arc::new(Mutex::new(PairLive::default()));
    pair_set_guid(&card, &*be, left, &mut |_| {});
    let key = be.hardware_key(left).unwrap();
    let event = |value: f64| LiveEvent {
        device_key: key.clone(),
        kind: EventKind::Axis,
        identifier: Some(3),
        value: Some(value),
        pressed: None,
        hat: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let feeder = {
        let (card, stop) = (Arc::clone(&card), Arc::clone(&stop));
        let key = key.clone();
        threads::start(
            "viewer input thread",
            move || {
                let mut n = 0.0_f64;
                while !stop.load(Ordering::SeqCst) {
                    n = (n + 0.01) % 1.0;
                    let ev = LiveEvent {
                        device_key: key.clone(),
                        kind: EventKind::Axis,
                        identifier: Some(3),
                        value: Some(n),
                        pressed: None,
                        hat: None,
                    };
                    pair_on_event(&card, &ev, &mut |_| {});
                }
            },
            None,
        )
        .unwrap()
    };
    // The profile's wires come and go meanwhile.
    let editor = {
        let (owners, stop) = (Arc::clone(&owners), Arc::clone(&stop));
        threads::start(
            "viewer profile edit",
            move || {
                while !stop.load(Ordering::SeqCst) {
                    owners.unwired.fetch_xor(true, Ordering::SeqCst);
                    std::thread::yield_now();
                }
            },
            None,
        )
        .unwrap()
    };
    let rebuilder = {
        let (be, card) = (Arc::clone(&be), Arc::clone(&card));
        let left = left.to_owned();
        threads::start(
            "viewer rebuild",
            move || {
                for round in 0..60 {
                    // Wired or not as the edit stands, each list is a whole one.
                    let rows = be.device_rows();
                    assert!(rows.len() <= 1, "round {round}");
                    // The stick's own axes (the model also holds its hats, 03 S156).
                    let axes = be
                        .mapped_rows(&left, "Left stick", Kind::Axis)
                        .iter()
                        .filter(|r| r.in_type == 2)
                        .count();
                    assert!(axes <= 1, "round {round}: {axes} axes");
                    let buttons = be.mapped_rows(&left, "Left stick", Kind::Button).len();
                    assert!(
                        buttons == 0 || buttons == 2,
                        "round {round}: {buttons} buttons"
                    );
                    assert!(be.viewer_device_rows().len() >= 6);
                    pair_set_guid(&card, &*be, &left, &mut |_| {});
                    pair_refresh_vjoy_ids(&card, &*be, &mut |_| {});
                }
            },
            None,
        )
        .unwrap()
    };
    assert!(
        rebuilder.wait(Duration::from_secs(60)),
        "the rebuilds finished"
    );
    stop.store(true, Ordering::SeqCst);
    assert!(
        feeder.wait(Duration::from_secs(10)),
        "the input thread stopped"
    );
    assert!(editor.wait(Duration::from_secs(10)), "the edits stopped");
    // After the last rebuild, an event is the value the card shows.
    pair_on_event(&card, &event(0.75), &mut |_| {});
    assert_eq!(card.lock().unwrap().axis_value(3), 0.75);
}
