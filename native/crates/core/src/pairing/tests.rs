// SPDX-License-Identifier: GPL-3.0-only

//! What-drives-what over fakes: every scenario of `test/golden_files/pairing_expected.json`
//! (made by the frozen Python module, `make_pairing_expected.py --old`) is replayed and must
//! give the same results and calls, in the same order, and the same notices. Plus the
//! notice's order against a queued call and a race.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value as Json};

use super::*;
use crate::burst::tests::FakeTurns;
use crate::error::GremlinError;
use crate::notices::hub::Hub;
use crate::notices::MainThread;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/pairing_expected.json");

struct MainHere;

impl MainThread for MainHere {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

struct FakePort {
    world: Json,
    events: Arc<Mutex<Vec<Json>>>,
    held: Mutex<Vec<(Json, Vec<RefRow>)>>,
}

fn ref_row(row: &Json) -> RefRow {
    RefRow {
        role: row[0].as_str().unwrap().to_owned(),
        own: row[1].as_bool().unwrap(),
        action_tag: row[2].as_str().unwrap().to_owned(),
        target: row[3].as_array().unwrap().clone(),
        xbox_labelled: row[4].as_bool().unwrap(),
    }
}

impl FakePort {
    fn log(&self, event: Json) {
        self.drain_errors();
        self.events.lock().unwrap().push(event);
    }

    /// The error lines `ErrorText::made` wrote on this thread since the last event are the
    /// golden's `["log", "ERROR", text]` events (Python's fact `gremlin_error`), in order.
    fn drain_errors(&self) {
        let lines = crate::error::LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
        for line in lines {
            let text = line.trim_start_matches("ERROR: ");
            self.events
                .lock()
                .unwrap()
                .push(json!(["log", "ERROR", text]));
        }
    }
}

impl DestFacts for FakePort {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.log(json!(["output", "module_name", vjoy_id]));
        self.world["modules"][vjoy_id.to_string()]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        self.log(json!(["output", "claim", vjoy_id]));
        let claim = &self.world["claims"][vjoy_id.to_string()];
        if claim.is_null() {
            json!({})
        } else {
            claim.clone()
        }
    }
}

fn missing(what: &str) -> GremlinError {
    // UNLOGGED: Python's KeyError in a fake world, not a GremlinError.
    GremlinError::Gremlin(crate::error::ErrorText::unlogged(format!(
        "KeyError {what}"
    )))
}

impl PairingPort for FakePort {
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>> {
        let profile = &self.world["profile"];
        if profile.is_null() {
            return Ok(Vec::new());
        }
        let Some(uid) = guid_text(guid) else {
            return Ok(Vec::new());
        };
        self.log(json!(["items", uid]));
        let mut held = self.held.lock().unwrap();
        held.clear();
        for item in profile[&uid]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            let refs = item["refs"]
                .as_array()
                .unwrap()
                .iter()
                .map(ref_row)
                .collect();
            held.push((item["id"].clone(), refs));
        }
        Ok(profile[&uid]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|item| ItemRow {
                input_type: item["type"].as_i64(),
                input_id: item["id"].clone(),
            })
            .collect())
    }

    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>> {
        let held = self.held.lock().unwrap();
        self.log(json!(["refs", held[index].0]));
        Ok(held[index].1.clone())
    }

    fn vjoy_guid(&self, vjoy_id: i64) -> String {
        self.log(json!(["dev", "vjoy_devices"]));
        self.world["vjoy_guids"][vjoy_id.to_string()]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    fn init_device_name(&self, uid: &str) -> Result<String> {
        self.log(json!(["dev", "device_name", uid]));
        self.world["names"][uid]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| missing(uid))
    }

    /// The recorded Python world's answer (`pairing.device_label`): a built-in's name, the
    /// device list's shown name (asked, a failure passed over), else the device's own name;
    /// the program's answer is the one rule's (02 S151).
    fn device_name(&self, guid: &str) -> String {
        if let Some(uid) = guid_text(guid) {
            if let Some(name) = self.world["internal"][&uid].as_str() {
                return name.to_owned();
            }
            self.log(json!(["alias", "shown_name", uid]));
            match self.world["shown"][&uid].as_str() {
                Some("RAISE") | None | Some("") => {}
                Some(text) => return text.to_owned(),
            }
        }
        device_name(self, guid)
    }
}

fn replay(scenario: &Json) -> Vec<Json> {
    let app = scenario["app"].as_bool().unwrap();
    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let hub = Arc::new(Hub::new(Arc::new(MainHere)));
    let mut world = scenario["world"].clone();
    if world["vjoy_guids"].is_null() {
        world["vjoy_guids"] = json!({});
    }
    let port = FakePort {
        world,
        events: Arc::clone(&events),
        held: Mutex::default(),
    };
    let sink = Arc::clone(&events);
    hub.subscribe(
        Topic::BindingsChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            sink.lock()
                .unwrap()
                .push(json!(["notice", "bindingsChanged"]))
        }),
    );
    let turns = FakeTurns::new(app);
    let pairing = Pairing::new(hub.clone(), turns.clone());
    let settle = || {
        if app {
            turns.run();
        }
    };
    let call = |name: &str, args: &[Json], run: &dyn Fn() -> std::result::Result<Json, String>| {
        let mut op = vec![json!("op"), json!(name)];
        op.extend(args.iter().cloned());
        events.lock().unwrap().push(Json::Array(op));
        crate::error::LOGGED.with(|l| l.borrow_mut().clear());
        let outcome = run();
        port.drain_errors();
        match outcome {
            Ok(value) => events.lock().unwrap().push(json!(["result", value])),
            Err(class) => events.lock().unwrap().push(json!(["raised", class])),
        }
        settle();
    };
    let refs_of =
        |rows: &Json| -> Vec<RefRow> { rows.as_array().unwrap().iter().map(ref_row).collect() };
    for op in scenario["ops"].as_array().unwrap() {
        let kind = op[0].as_str().unwrap();
        let args = &op.as_array().unwrap()[1..];
        match kind {
            "mapped_rows" => call(kind, args, &|| {
                let rows = mapped_rows(&port, op[1].as_str().unwrap(), op[2].as_i64().unwrap())
                    .map_err(|e| e.to_string())?;
                Ok(Json::Array(
                    rows.into_iter()
                        .map(|r| {
                            json!({"identifier": r.identifier, "label": r.label,
                                   "vjoyId": r.vjoy_id, "vjoyInput": r.vjoy_input,
                                   "vjoyLabel": r.vjoy_label, "vjoyGuid": r.vjoy_guid})
                        })
                        .collect(),
                ))
            }),
            "device_label" => call(kind, args, &|| {
                Ok(json!(port.device_name(op[1].as_str().unwrap())))
            }),
            "device_name" => call(kind, args, &|| {
                Ok(json!(device_name(&port, op[1].as_str().unwrap())))
            }),
            "vjoy_guid" => call(kind, args, &|| {
                Ok(json!(port.vjoy_guid(op[1].as_i64().unwrap())))
            }),
            "labels" => call(kind, args, &|| {
                labels_of(&port, &refs_of(&op[1]))
                    .map(|l| json!(l))
                    .map_err(|e| e.to_string())
            }),
            "maps" => call(kind, args, &|| {
                maps_of(&refs_of(&op[1]))
                    .map(|maps| {
                        Json::Array(
                            maps.into_iter()
                                .map(|(id, t, c)| json!([id, t, c]))
                                .collect(),
                        )
                    })
                    .map_err(|raise| raise.class.to_owned())
            }),
            "map_refs" => call(kind, args, &|| Ok(json!(map_refs(&refs_of(&op[1]))))),
            "watch" => call(kind, args, &|| {
                pairing
                    .watch_bindings()
                    .map(Json::Bool)
                    .map_err(|e| e.to_string())
            }),
            "notify" => call(kind, args, &|| {
                pairing
                    .notify_bindings()
                    .map(|()| Json::Null)
                    .map_err(|e| e.to_string())
            }),
            "emit" => {
                let name = op[1].as_str().unwrap();
                events.lock().unwrap().push(json!(["op", "emit", name]));
                let topic = Topic::from_python_name(name).unwrap();
                let notice = match topic {
                    Topic::InputItemChanged => Notice::InputItemChanged(0),
                    Topic::ModeDeleted => Notice::ModeDeleted(String::new()),
                    other => Notice::Plain(other),
                };
                hub.send(notice, Origin::Rust);
                settle();
            }
            other => panic!("unknown op {other}"),
        }
    }
    port.drain_errors();
    let seen = events.lock().unwrap().clone();
    seen
}

#[test]
fn every_scenario_gives_what_the_frozen_python_gave() {
    let golden: Vec<Json> = serde_json::from_str(GOLDEN).unwrap();
    assert!(golden.len() >= 6);
    for scenario in &golden {
        let name = scenario["name"].as_str().unwrap();
        let got = replay(scenario);
        let want = scenario["events"].as_array().unwrap();
        for (index, (have, expected)) in got.iter().zip(want).enumerate() {
            assert_eq!(have, expected, "{name}: event {index}");
        }
        assert_eq!(got.len(), want.len(), "{name}: number of events");
    }
}

#[test]
fn the_bindings_notice_comes_after_calls_queued_for_the_same_change() {
    // d3368926: a viewer's queued read of a Logical Device edit runs before the burst's
    // zero-length timer, so the burst's read is the only second one.
    let hub = Arc::new(Hub::new(Arc::new(MainHere)));
    let turns = FakeTurns::new(true);
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let pairing = Pairing::new(hub.clone(), turns.clone());
    assert!(pairing.watch_bindings().unwrap());
    let sink = Arc::clone(&order);
    hub.subscribe(
        Topic::BindingsChanged,
        Delivery::Auto,
        Arc::new(move |_| sink.lock().unwrap().push("bindings")),
    );
    let (queue_turns, sink) = (turns.clone(), Arc::clone(&order));
    hub.subscribe(
        Topic::LogicalDeviceModified,
        Delivery::Auto,
        Arc::new(move |_| {
            let sink = Arc::clone(&sink);
            queue_turns.to_main(Box::new(move || sink.lock().unwrap().push("viewer read")));
        }),
    );
    hub.send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
    turns.run();
    assert_eq!(*order.lock().unwrap(), ["viewer read", "bindings"]);
}

#[test]
fn ids_read_as_python_reads_them() {
    assert_eq!(
        guid_text(" {ABCDEF01-2345-6789-abcd-ef0123456789} ").as_deref(),
        Some("abcdef01-2345-6789-abcd-ef0123456789")
    );
    assert_eq!(guid_text("nope"), None);
    assert_eq!(guid_text(""), None);
}

#[test]
fn race_workers_notifying_while_the_main_thread_runs_the_loop_send_at_least_once() {
    let hub = Arc::new(Hub::new(Arc::new(MainHere)));
    let turns = FakeTurns::new(true);
    let sent = Arc::new(Mutex::new(0usize));
    let sink = Arc::clone(&sent);
    hub.subscribe(
        Topic::BindingsChanged,
        Delivery::Auto,
        Arc::new(move |_| *sink.lock().unwrap() += 1),
    );
    let pairing = Arc::new(Pairing::new(hub.clone(), turns.clone()));
    assert!(pairing.watch_bindings().unwrap());
    let mut workers = Vec::new();
    for _ in 0..4 {
        let pairing = Arc::clone(&pairing);
        workers.push(
            crate::threads::start(
                "d1-test-worker",
                move || {
                    for _ in 0..100 {
                        pairing.notify_bindings().unwrap();
                    }
                },
                None,
            )
            .expect("worker starts"),
        );
    }
    for worker in workers {
        assert!(worker.wait(Duration::from_secs(20)), "worker ended");
        turns.run();
    }
    turns.run();
    assert!(*sent.lock().unwrap() >= 1);
}

/// A port whose `vjoy_module_name` raises on the second call: the steps after it do not run.
struct Failing {
    inner: FakePort,
    calls: Mutex<usize>,
}

impl DestFacts for Failing {
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        *self.calls.lock().unwrap() += 1;
        self.inner.vjoy_module_name(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Json {
        self.inner.vjoy_claim(vjoy_id)
    }
}

impl PairingPort for Failing {
    fn items(&self, guid: &str) -> Result<Vec<ItemRow>> {
        self.inner.items(guid)
    }
    fn item_refs(&self, index: usize) -> Result<Vec<RefRow>> {
        self.inner.item_refs(index)
    }
    fn vjoy_guid(&self, id: i64) -> String {
        self.inner.vjoy_guid(id)
    }
    fn init_device_name(&self, uid: &str) -> Result<String> {
        self.inner.init_device_name(uid)
    }
    fn device_name(&self, guid: &str) -> String {
        self.inner.device_name(guid)
    }
    fn failed(&self) -> bool {
        *self.calls.lock().unwrap() >= 2
    }
}

#[test]
fn a_fact_that_raises_stops_the_labels_at_that_ref() {
    let golden: Vec<Json> = serde_json::from_str(GOLDEN).unwrap();
    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let port = Failing {
        inner: FakePort {
            world: golden[0]["world"].clone(),
            events: Arc::clone(&events),
            held: Mutex::default(),
        },
        calls: Mutex::new(0),
    };
    let rows = json!([
        [
            "sends-output",
            true,
            "map-to-vjoy",
            ["vjoy", 1, 3, 1],
            false
        ],
        [
            "sends-output",
            true,
            "map-to-vjoy",
            ["vjoy", 1, 3, 5],
            false
        ],
        [
            "sends-output",
            true,
            "map-to-vjoy",
            ["vjoy", 1, 3, 6],
            false
        ]
    ]);
    let refs: Vec<RefRow> = rows.as_array().unwrap().iter().map(ref_row).collect();
    assert!(labels_of(&port, &refs).is_err());
    let asked = events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e[1] == "module_name")
        .count();
    assert_eq!(asked, 2, "the third ref's facts are not asked");
}
