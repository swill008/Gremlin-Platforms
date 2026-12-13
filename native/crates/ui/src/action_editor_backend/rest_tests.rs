// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests of family 4's tag calls: `testdata/rest_*.json`, written by
//! `test/golden_files/make_editor_backend_rest_expected.py` from Python's editor backend,
//! replayed over the Rust calls with the fakes of the same fixed world (the generator's
//! `install_world`): a US-style key layout, the OSC targets, the Xbox pads, identifier and
//! list objects whose addresses come from fixed counters.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::keys::KeyLayout;

use super::map_to_keyboard::SharedLayout;
use super::map_to_xbox::XboxWorld;
use super::rest_world::{from_py_enum_name, IdFields, Identifiers, PickerFacts, SelectionLists};
use super::send_osc::{OscTarget, OscWorld};
use super::tests::replay;
use super::*;

fn world_of(golden: &str) -> Value {
    serde_json::from_str::<Value>(golden).unwrap()["world"].clone()
}

/// The generator's key layout: scan codes to virtual keys, virtual keys to text.
struct FakeLayout {
    scan_to_vk: HashMap<u32, u32>,
    to_unicode: HashMap<u32, String>,
}

impl FakeLayout {
    fn of(world: &Value) -> Self {
        let layout = &world["layout"];
        let table = |name: &str| -> Vec<(u32, Value)> {
            layout[name]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.parse().unwrap(), v.clone()))
                .collect()
        };
        Self {
            scan_to_vk: table("scan_to_vk")
                .into_iter()
                .map(|(k, v)| (k, u32::try_from(v.as_u64().unwrap()).unwrap()))
                .collect(),
            to_unicode: table("to_unicode")
                .into_iter()
                .map(|(k, v)| (k, v.as_str().unwrap().to_owned()))
                .collect(),
        }
    }
}

impl KeyLayout for FakeLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        self.scan_to_vk.get(&value).copied().unwrap_or(0)
    }
    fn virtual_to_scan(&self, _virtual_code: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _character: char) -> i16 {
        -1
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        self.to_unicode.get(&virtual_code).cloned()
    }
}

struct FakeOsc {
    targets: Vec<OscTarget>,
}

impl OscWorld for FakeOsc {
    fn targets(&self) -> Vec<OscTarget> {
        self.targets.clone()
    }
    fn cant_send_text(&self, target: &str, name: &str) -> String {
        if target == "gone" {
            format!("cant:{target}|{name}")
        } else {
            String::new()
        }
    }
}

struct FakeXbox {
    pads: Vec<i64>,
}

impl XboxWorld for FakeXbox {
    fn pads_on(&self) -> Vec<i64> {
        self.pads.clone()
    }
    fn pad_label(&self, pad: i64) -> String {
        format!("Xbox 360 {pad}")
    }
    fn cant_send_text(&self, pad: i64) -> String {
        if self.pads.contains(&pad) {
            String::new()
        } else {
            format!(
                "Xbox 360 {pad} is off in Xbox Setup (pads 1-{} on).",
                self.pads.len()
            )
        }
    }
}

/// One list object (`LabelValueSelectionModel` without Qt).
struct FakeList {
    addr: u64,
    labels: Vec<String>,
    values: Vec<String>,
    bootstrap: Vec<String>,
    selected: i64,
}

struct ListState {
    held: HashMap<(Handle, String), FakeList>,
    next: u64,
}

pub(crate) struct FakeLists(Mutex<ListState>);

impl FakeLists {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(ListState {
            held: HashMap::new(),
            next: 3000,
        }))
    }
}

impl SelectionLists for FakeLists {
    fn reuse_or_replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
    ) -> u64 {
        let mut state = self.0.lock().unwrap();
        let slot = (handle, key.to_owned());
        let mut selected = 0;
        if let Some(current) = state.held.get(&slot) {
            if current.labels == labels
                && current.values == values
                && current.bootstrap == bootstrap
            {
                return current.addr;
            }
            // The selection kept when the new entries have it.
            if let Some(value) = usize::try_from(current.selected)
                .ok()
                .and_then(|i| current.values.get(i))
            {
                if let Some(i) = values.iter().position(|v| v == value) {
                    selected = i64::try_from(i).unwrap();
                }
            }
        }
        let addr = state.next;
        state.next += 1;
        state.held.insert(
            slot,
            FakeList {
                addr,
                labels: labels.to_vec(),
                values: values.to_vec(),
                bootstrap: bootstrap.to_vec(),
                selected,
            },
        );
        addr
    }

    fn held(&self, handle: Handle, key: &str) -> Option<u64> {
        self.0
            .lock()
            .unwrap()
            .held
            .get(&(handle, key.to_owned()))
            .map(|l| l.addr)
    }

    fn selection(&self, handle: Handle, key: &str) -> Option<i64> {
        self.0
            .lock()
            .unwrap()
            .held
            .get(&(handle, key.to_owned()))
            .map(|l| l.selected)
    }

    fn replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
        selected: i64,
    ) -> u64 {
        let mut state = self.0.lock().unwrap();
        let addr = state.next;
        state.next += 1;
        state.held.insert(
            (handle, key.to_owned()),
            FakeList {
                addr,
                labels: labels.to_vec(),
                values: values.to_vec(),
                bootstrap: bootstrap.to_vec(),
                selected,
            },
        );
        addr
    }
}

struct IdState {
    objects: HashMap<u64, IdFields>,
    views: HashMap<(Handle, i64), u64>,
    next: u64,
}

pub(crate) struct FakeIds(Mutex<IdState>);

impl FakeIds {
    fn of(world: &Value) -> Self {
        let mut objects = HashMap::new();
        for (addr, f) in world["idents"].as_object().unwrap() {
            objects.insert(
                addr.parse().unwrap(),
                IdFields {
                    guid: f[0].as_str().map(str::to_owned),
                    kind: f[1].as_str().and_then(from_py_enum_name),
                    id: f[2].clone(),
                },
            );
        }
        Self(Mutex::new(IdState {
            objects,
            views: HashMap::new(),
            next: 7100,
        }))
    }
}

impl Identifiers for FakeIds {
    fn make(
        &self,
        _handle: Handle,
        guid: Option<&str>,
        kind: Option<InputType>,
        id: &Value,
    ) -> u64 {
        let mut state = self.0.lock().unwrap();
        let addr = state.next;
        state.next += 1;
        state.objects.insert(
            addr,
            IdFields {
                guid: guid.map(str::to_owned),
                kind,
                id: id.clone(),
            },
        );
        addr
    }

    fn view(&self, handle: Handle, idx: i64) -> u64 {
        let mut state = self.0.lock().unwrap();
        if let Some(addr) = state.views.get(&(handle, idx)) {
            return *addr;
        }
        let addr = state.next;
        state.next += 1;
        state.objects.insert(
            addr,
            IdFields {
                guid: None,
                kind: None,
                id: Value::Null,
            },
        );
        state.views.insert((handle, idx), addr);
        addr
    }

    fn fields(&self, address: u64) -> Option<IdFields> {
        self.0.lock().unwrap().objects.get(&address).cloned()
    }

    fn set_fields(&self, address: u64, fields: IdFields) {
        self.0.lock().unwrap().objects.insert(address, fields);
    }

    fn control_picker(&self, record: &Record) -> u64 {
        9000 + record.node as u64
    }

    fn picker_facts(&self, _: &Record, _: InputType, _: i64, _: Option<&str>) -> PickerFacts {
        PickerFacts::default()
    }
}

#[test]
fn the_tag_calls_answer_as_python() {
    let golden = include_str!("testdata/rest_a.json");
    let world = world_of(golden);
    let layout: Arc<dyn SharedLayout> = Arc::new(FakeLayout::of(&world));
    let osc = Arc::new(FakeOsc {
        targets: world["osc_targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| OscTarget {
                id: t["id"].as_str().unwrap().to_owned(),
                name: t["name"].as_str().unwrap().to_owned(),
                host: t["host"].as_str().unwrap().to_owned(),
                port: t["port"].to_string().trim_matches('"').to_owned(),
            })
            .collect(),
    });
    let xbox = Arc::new(FakeXbox {
        pads: world["xbox_pads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_i64().unwrap())
            .collect(),
    });
    let ids = Arc::new(FakeIds::of(&world));
    let lists = Arc::new(FakeLists::new());
    let calls = replay(golden, |backend| {
        map_to_keyboard::register(backend, Arc::clone(&layout));
        send_osc::register(backend, osc.clone());
        map_to_xbox::register(backend, xbox.clone());
        map_to_logical_device::register(backend, ids.clone());
        axis_pair::register(backend, ids.clone(), lists.clone());
    });
    assert!(calls > 150, "only {calls} calls compared");
    let _ = json!(null);
}

#[test]
fn reference_calls_answer_as_python() {
    let golden = include_str!("testdata/rest_reference.json");
    let lists = Arc::new(FakeLists::new());
    let calls = replay(golden, |backend| {
        reference::register(backend, lists.clone());
    });
    assert!(calls > 30, "only {calls} calls compared");
}

/// The live feed's calls the fake counts.
#[derive(Default)]
struct FakeFeed(Mutex<Vec<String>>);

impl response_curve::CurveWorld for FakeFeed {
    fn connect_feed(&self, record: &Record) {
        self.0
            .lock()
            .unwrap()
            .push(format!("connect {}", record.node));
    }
    fn disconnect_feed(&self, _handle: Handle) {
        self.0.lock().unwrap().push("disconnect".to_owned());
    }
}

#[test]
fn response_curve_calls_answer_as_python() {
    let golden = include_str!("testdata/rest_curve.json");
    let feed = Arc::new(FakeFeed::default());
    let calls = replay(golden, |backend| {
        response_curve::register(backend, feed.clone());
    });
    assert!(calls > 20, "only {calls} calls compared");
    // The input feed connects once for each editor, as Python's `rec.extra["feed"]` did, and
    // the editor's `dispose` ends it.
    let seen = feed.0.lock().unwrap().clone();
    assert_eq!(seen, ["connect 2", "disconnect", "connect 2"]);
}
