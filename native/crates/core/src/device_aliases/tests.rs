// SPDX-License-Identifier: GPL-3.0-only

//! The names owner over fakes: every scenario of
//! `test/golden_files/device_aliases_expected.json` (made by the frozen old program module,
//! `make_device_aliases_expected.py --old`) is replayed and must give the same events, in
//! the same order: the calls the owner makes outside itself, the notices and the log lines.
//! Plus the pure rules (`python_uuid`, `same_key`) and a race of threads asking.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::Mutex;

use serde_json::{json, Value as Json};

use super::*;
use crate::burst::tests::FakeTurns;
use crate::error::GremlinError;
use crate::notices::hub::Hub;
use crate::notices::MainThread;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/device_aliases_expected.json");

struct MainHere;

impl MainThread for MainHere {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

#[derive(Default)]
struct World {
    config: BTreeMap<String, Json>,
    devices: Json,
    fixed: Vec<String>,
    plugged: Vec<String>,
    rename: Json,
    sync: Json,
    listener: bool,
}

struct FakePort {
    world: Mutex<World>,
    events: Arc<Mutex<Vec<Json>>>,
    hub: Mutex<Option<Arc<Hub>>>,
    connected: AtomicBool,
}

fn hook(text: &str) -> GremlinError {
    // UNLOGGED: a fake hook failing as a hook may, not a GremlinError.
    GremlinError::Gremlin(crate::error::ErrorText::unlogged(text))
}

impl FakePort {
    fn log_event(&self, event: Json) {
        self.events.lock().unwrap().push(event);
    }

    fn device(&self, uid: &str, field: &str) -> Result<Json> {
        let world = self.world.lock().unwrap();
        world.devices[uid]
            .get(field)
            .cloned()
            .ok_or_else(|| hook(&format!("not found: {uid}")))
    }
}

impl AliasPort for FakePort {
    fn exists(&self) -> Result<bool> {
        self.log_event(json!(["cfg", "exists"]));
        Ok(self
            .world
            .lock()
            .unwrap()
            .config
            .contains_key("devices/display/aliases"))
    }

    fn register(&self) -> Result<()> {
        self.log_event(json!([
            "cfg",
            "register",
            "devices",
            "display",
            "aliases",
            "List",
            [],
            false
        ]));
        self.world
            .lock()
            .unwrap()
            .config
            .insert("devices/display/aliases".to_owned(), json!([]));
        Ok(())
    }

    fn value(&self) -> Result<Json> {
        self.log_event(json!(["cfg", "value", "aliases"]));
        self.world
            .lock()
            .unwrap()
            .config
            .get("devices/display/aliases")
            .cloned()
            .ok_or_else(|| hook("not found: aliases"))
    }

    fn set(&self, rows: &Json) -> Result<()> {
        self.log_event(json!(["cfg", "set", rows]));
        self.world
            .lock()
            .unwrap()
            .config
            .insert("devices/display/aliases".to_owned(), rows.clone());
        let hub = self.hub.lock().unwrap().clone().unwrap();
        hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
        Ok(())
    }

    fn input_names(&self) -> Json {
        self.log_event(json!(["cfg", "value", "display-mode"]));
        self.world
            .lock()
            .unwrap()
            .config
            .get("ui/general/display-mode")
            .cloned()
            .unwrap_or(Json::Null)
    }

    fn shown_name(&self, uid: &str) -> Result<String> {
        self.log_event(json!(["dev", "shown_name", uid]));
        Ok(self
            .device(uid, "shown")?
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    fn device_name(&self, uid: &str) -> Result<String> {
        self.log_event(json!(["dev", "device_name", uid]));
        Ok(self
            .device(uid, "name")?
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    fn is_virtual(&self, uid: &str) -> Result<Option<bool>> {
        self.log_event(json!(["dev", "device_for_uuid", uid]));
        Ok(self.device(uid, "virtual")?.as_bool())
    }

    fn is_fixed_id(&self, uid: &str) -> Result<bool> {
        self.log_event(json!(["dev", "is_fixed_id", uid]));
        Ok(self.world.lock().unwrap().fixed.iter().any(|f| f == uid))
    }

    fn joystick_uids(&self) -> Result<Vec<String>> {
        self.log_event(json!(["dev", "joystick_devices"]));
        Ok(self.world.lock().unwrap().plugged.clone())
    }

    fn rename_device_dir(
        &self,
        device_name: &str,
        uid: &str,
        shown: &str,
    ) -> Result<std::result::Result<(bool, String), String>> {
        self.log_event(json!(["store", "rename", device_name, uid, shown]));
        let step = self.world.lock().unwrap().rename.get(uid).cloned();
        Ok(match step {
            None => Ok((true, String::new())),
            Some(step) => {
                let kind = step[0].as_str().unwrap_or_default();
                let text = step[1].as_str().unwrap_or_default().to_owned();
                if kind == "raise" {
                    Err(text)
                } else {
                    Ok((kind == "ok", text))
                }
            }
        })
    }

    fn sync_dir_name(&self, name: &str, uid: &str) -> Result<std::result::Result<(), String>> {
        self.log_event(json!(["store", "sync", name, uid]));
        let step = self.world.lock().unwrap().sync.get(uid).cloned();
        Ok(match step {
            Some(text) => Err(text.as_str().unwrap_or_default().to_owned()),
            None => Ok(()),
        })
    }

    fn connect_device_change(&self) -> std::result::Result<(), String> {
        if !self.world.lock().unwrap().listener {
            return Err("no listener".to_owned());
        }
        self.log_event(json!(["listener", "connect"]));
        self.connected.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn log(&self, level: Level, text: &str) {
        let name = match level {
            Level::Exception => "ERROR",
            Level::Warning => "WARNING",
            Level::Debug => "DEBUG",
        };
        self.log_event(json!(["log", name, text]));
    }
}

fn replay(scenario: &Json) -> Vec<Json> {
    let app = scenario["app"].as_bool().unwrap();
    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let hub = Arc::new(Hub::new(Arc::new(MainHere)));
    let port = Arc::new(FakePort {
        world: Mutex::default(),
        events: Arc::clone(&events),
        hub: Mutex::new(Some(Arc::clone(&hub))),
        connected: AtomicBool::new(false),
    });
    let sink = Arc::clone(&events);
    hub.subscribe(
        Topic::DeviceNamesChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            sink.lock()
                .unwrap()
                .push(json!(["notice", "deviceNamesChanged"]))
        }),
    );
    let turns = FakeTurns::new(app);
    let owner = DeviceAliases::new(port.clone(), hub.clone(), turns.clone());
    let push = |event: Json| events.lock().unwrap().push(event);
    let settle = || {
        if app {
            turns.run();
        }
    };
    let call = |name: &str, args: &[Json], run: &dyn Fn() -> Result<Json>| {
        let mut op = vec![json!("op"), json!(name)];
        op.extend(args.iter().cloned());
        events.lock().unwrap().push(Json::Array(op));
        match run() {
            Ok(value) => events.lock().unwrap().push(json!(["result", value])),
            Err(error) => events
                .lock()
                .unwrap()
                .push(json!(["raised", error.to_string()])),
        }
        settle();
    };
    for op in scenario["ops"].as_array().unwrap() {
        let kind = op[0].as_str().unwrap();
        match kind {
            "world" => {
                let w = &op[1];
                let list = |key: &str| -> Vec<String> {
                    w[key]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect()
                };
                let mut world = port.world.lock().unwrap();
                world.devices = w["devices"].clone();
                world.fixed = list("fixed");
                world.plugged = list("plugged");
                world.rename = w["rename"].clone();
                world.sync = w["sync"].clone();
                world.listener = w["listener"].as_bool().unwrap();
            }
            "set_rows" => {
                port.world
                    .lock()
                    .unwrap()
                    .config
                    .insert("devices/display/aliases".to_owned(), op[1].clone());
            }
            "put_back" => {
                port.world
                    .lock()
                    .unwrap()
                    .config
                    .insert("devices/display/aliases".to_owned(), op[1].clone());
                push(json!(["op", "put_back", op[1]]));
                hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
                settle();
            }
            "input_names" => {
                port.world
                    .lock()
                    .unwrap()
                    .config
                    .insert("ui/general/display-mode".to_owned(), op[1].clone());
            }
            "emit_config" => {
                push(json!(["op", "emit_config"]));
                hub.send(Notice::Plain(Topic::ConfigChanged), Origin::Rust);
                settle();
            }
            "watch" => call("watch", &[], &|| owner.watch().map(Json::Bool)),
            "load" => call("load", &[], &|| {
                owner.load().map(|names| {
                    Json::Array(names.into_iter().map(|(k, v)| json!([k, v])).collect())
                })
            }),
            "display_name" => call("display_name", &op.as_array().unwrap()[1..], &|| {
                owner
                    .display_name(op[1].as_str().unwrap(), op[2].as_str().unwrap())
                    .map(Json::String)
            }),
            "set_alias" => call("set_alias", &op.as_array().unwrap()[1..], &|| {
                owner
                    .set_alias(op[1].as_str().unwrap(), op[2].as_str().unwrap())
                    .map(Json::String)
            }),
            "forget" => {
                let gone: Vec<String> = op[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect();
                call("forget", &[], &|| {
                    owner
                        .forget(&|uid: &str| Ok(gone.contains(&uid.to_lowercase())))
                        .map(Json::Bool)
                });
            }
            "scanned" => call("scanned", &[], &|| owner.scanned().map(|()| Json::Null)),
            "settings_changed" => call("settings_changed", &[], &|| {
                owner.settings_changed().map(|()| Json::Null)
            }),
            "notify" => call("notify", &[], &|| owner.notify().map(|()| Json::Null)),
            "drop_cache" => {
                // The names are read again from the settings next time.
                let mut snapshot = owner.snapshot();
                snapshot.cache = None;
                owner.restore(snapshot);
                push(json!(["op", "drop_cache"]));
            }
            other => panic!("unknown op {other}"),
        }
    }
    let seen = events.lock().unwrap().clone();
    seen
}

#[test]
fn every_scenario_gives_the_events_the_frozen_python_gave() {
    let golden: Vec<Json> = serde_json::from_str(GOLDEN).unwrap();
    assert!(golden.len() >= 8);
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
fn ids_are_read_as_python_reads_them() {
    let id = "AbCdEf01-2345-6789-abcd-ef0123456789";
    let want = "abcdef01-2345-6789-abcd-ef0123456789";
    assert_eq!(uuid_text(python_uuid(id).unwrap()), want);
    assert_eq!(python_uuid(&format!("{{{id}}}")), python_uuid(id));
    assert_eq!(python_uuid(&id.replace('-', "")), python_uuid(id));
    assert_eq!(python_uuid(&format!("urn:uuid:{id}")), python_uuid(id));
    assert_eq!(python_uuid("1-2-3"), None);
    assert_eq!(python_uuid(""), None);
    assert_eq!(python_uuid(&"g".repeat(32)), None);
    // int(hex, 16) accepts a 0x prefix and single underscores: Python's UUID takes them.
    let odd = format!("0x{}", "a".repeat(30));
    assert_eq!(
        python_uuid(&odd),
        u128::from_str_radix(&"a".repeat(30), 16).ok()
    );
    assert_eq!(
        python_uuid(&format!("{}_{}", "a".repeat(16), "b".repeat(15))),
        Some(u128::from_str_radix(&format!("{}{}", "a".repeat(16), "b".repeat(15)), 16).unwrap())
    );
}

#[test]
fn same_key_matches_device_ids_without_braces_or_case() {
    let upper = "ABCDEF01-2345-6789-ABCD-EF0123456789";
    assert_eq!(same_key("{abcdef01-2345-6789-abcd-ef0123456789}"), upper);
    assert_eq!(same_key("  keyboard "), "keyboard");
    assert_eq!(
        id_upper("{abcdef01-2345-6789-abcd-ef0123456789}").unwrap(),
        upper
    );
}

#[test]
fn race_workers_renaming_and_notifying_while_the_main_thread_runs_the_loop() {
    use std::time::Duration;
    let events = Arc::new(Mutex::new(Vec::<Json>::new()));
    let hub = Arc::new(Hub::new(Arc::new(MainHere)));
    let port = Arc::new(FakePort {
        world: Mutex::default(),
        events: Arc::clone(&events),
        hub: Mutex::new(Some(Arc::clone(&hub))),
        connected: AtomicBool::new(false),
    });
    {
        let mut world = port.world.lock().unwrap();
        world.devices = json!({});
        world.listener = true;
    }
    let sent = Arc::new(Mutex::new(0usize));
    let sent2 = Arc::clone(&sent);
    hub.subscribe(
        Topic::DeviceNamesChanged,
        Delivery::Auto,
        Arc::new(move |_| *sent2.lock().unwrap() += 1),
    );
    let turns = FakeTurns::new(true);
    let owner = DeviceAliases::new(port, hub, turns.clone());
    assert!(owner.watch().unwrap());
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let mut workers = Vec::new();
    for n in 0..4 {
        let owner = Arc::clone(&owner);
        let done = done_tx.clone();
        workers.push(
            crate::threads::start(
                "d1-test-worker",
                move || {
                    for i in 0..50 {
                        // A key that is not a device id: no folder is touched.
                        owner.set_alias(&format!("name-{n}-{i}"), "x").unwrap();
                        owner.notify().unwrap();
                    }
                    done.send(()).unwrap();
                },
                None,
            )
            .expect("worker starts"),
        );
    }
    for _ in 0..4 {
        done_rx.recv_timeout(Duration::from_secs(20)).unwrap();
        turns.run();
    }
    for worker in workers {
        assert!(worker.wait(Duration::from_secs(20)), "worker ended");
    }
    turns.run();
    assert!(*sent.lock().unwrap() >= 1);
    assert!(!owner.load().unwrap().is_empty());
}
