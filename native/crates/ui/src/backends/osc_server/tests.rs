// SPDX-License-Identifier: GPL-3.0-only

//! The Server section's backend over a fake OSC file, a fake discovery and the in-memory
//! tracer. Expected values come from the old osc server backend over the real OSC file
//! (saved answers, kept by hand).

use std::path::PathBuf;
use std::sync::Mutex;

use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, Notice as HubNotice, Origin};
use gremlin_core::osc_files::{OscError, OscResult};
use gremlin_core::owners::{Doc, FileOwner};
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::*;
use crate::backends::osc_support::tracer;
use crate::backends::osc_test_files::{doc, Files};
use crate::backends::test_support::TestMain;
use crate::test_log::{capture_logs, logged};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/osc_server_backend_expected.json");

struct Stub {
    calls: Mutex<Vec<Value>>,
    found: Vec<osc_discovery::Row>,
    available: Mutex<bool>,
    fail: Mutex<bool>,
}

impl DiscoveryPort for Stub {
    fn set_announce(&self, on: bool, port: i64) -> Result<(), String> {
        if *lock(&self.fail) {
            return Err("boom".to_owned());
        }
        lock(&self.calls).push(json!(["set_announce", on, port]));
        Ok(())
    }
    fn set_find(&self, on: bool) -> Result<(), String> {
        if *lock(&self.fail) {
            return Err("boom".to_owned());
        }
        lock(&self.calls).push(json!(["set_find", on]));
        Ok(())
    }
    fn found(&self) -> Vec<osc_discovery::Row> {
        self.found.clone()
    }
    fn available(&self) -> bool {
        *lock(&self.available)
    }
}

struct Pc(Mutex<Vec<String>>);

impl HostInfo for Pc {
    fn pc_name(&self) -> String {
        "PC".to_owned()
    }
    fn local_ipv4_addresses(&self) -> Vec<String> {
        lock(&self.0).clone()
    }
}

#[derive(Default)]
struct Board(Mutex<Vec<String>>);

impl Clipboard for Board {
    fn set_text(&self, text: &str) -> bool {
        lock(&self.0).push(text.to_owned());
        true
    }
}

fn stub(found: bool) -> Arc<Stub> {
    // The golden's stand-in lists these (entries that are not objects don't reach the rows).
    let rows = if found {
        vec![
            ("Companion", "192.168.1.9", 12321),
            ("", "192.168.1.10", 8000),
            ("No host", "", 1),
            ("Zero port", "10.1.1.1", 0),
        ]
    } else {
        Vec::new()
    };
    Arc::new(Stub {
        calls: Mutex::default(),
        found: rows
            .into_iter()
            .map(|(name, host, port)| osc_discovery::Row {
                name: name.to_owned(),
                host: host.to_owned(),
                port,
            })
            .collect(),
        available: Mutex::new(true),
        fail: Mutex::new(false),
    })
}

struct Fixture {
    discovery: Option<Arc<dyn DiscoveryPort>>,
    backend: RustOscServerBackend,
    files: Arc<Files>,
    stub: Arc<Stub>,
    pc: Arc<Pc>,
    tracer: Tracer,
    board: Arc<Board>,
}

fn fixture(initial: &Value, with_discovery: bool) -> Fixture {
    let files = Files::from(initial);
    let stub = stub(true);
    let pc = Arc::new(Pc(Mutex::default()));
    let board = Arc::new(Board::default());
    let tracer = tracer();
    let discovery: Option<Arc<dyn DiscoveryPort>> = if with_discovery {
        Some(stub.clone())
    } else {
        None
    };
    let backend = RustOscServerBackend::new(
        files.clone(),
        discovery.clone(),
        pc.clone(),
        board.clone(),
        tracer.clone(),
        Arc::new(Vec::new),
    );
    Fixture {
        discovery,
        backend,
        files,
        stub,
        pc,
        tracer,
        board,
    }
}

impl Fixture {
    /// A new tracer (its repeat limit starts again, as the golden's call-level record has none).
    fn fresh_tracer(&mut self) {
        self.tracer = tracer();
        self.backend = RustOscServerBackend::new(
            self.files.clone(),
            self.discovery.clone(),
            self.pc.clone(),
            self.board.clone(),
            self.tracer.clone(),
            Arc::new(Vec::new),
        );
    }

    /// The Setup lines with a key, as (text, warning).
    fn traced(&self) -> Vec<(String, bool)> {
        let lines = self.tracer.lines();
        self.tracer.clear_view();
        lines.into_iter().map(|l| (l.detail, l.warning)).collect()
    }
}

fn senders_of(files: &Files) -> Vec<Value> {
    lock(&files.server)
        .get("allow_senders")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer_and_leaves_the_same_file() {
    capture_logs();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut checked = 0;
    for (name, scenario) in golden.as_object().unwrap() {
        let mut f = fixture(&scenario["before"], true);
        for (n, op) in scenario["ops"].as_array().unwrap().iter().enumerate() {
            let case = format!("{name} #{n} {}", op["op"]);
            let args = &op["args"];
            let state = &op["state"];
            *lock(&f.stub.fail) = state["fail_discovery"].as_bool().unwrap();
            *lock(&f.stub.available) = state["available"].as_bool().unwrap();
            *lock(&f.files.write_fails) = state["write_fails"].as_bool().unwrap();
            *lock(&f.files.write_text) = state["write_text"].as_str().unwrap().to_owned();
            lock(&f.stub.calls).clear();
            f.fresh_tracer();
            f.traced();
            let result = &op["result"];
            match op["op"].as_str().unwrap() {
                kind @ ("add_sender" | "remove_sender") => {
                    let text = args[0].as_str().unwrap();
                    let got = if kind == "add_sender" {
                        f.backend.add_sender(text)
                    } else {
                        f.backend.remove_sender(text)
                    };
                    assert_eq!(got.ok, result["ok"], "{case}");
                    assert_eq!(got.why, result["why"].as_str().unwrap(), "{case}");
                    assert_eq!(got.error, result["error"], "{case}");
                    assert_eq!(
                        senders_of(&f.files),
                        op["after"]["server"]["allow_senders"]
                            .as_array()
                            .unwrap()
                            .clone(),
                        "{case}"
                    );
                }
                "apply_discovery" => {
                    let got = f.backend.apply_discovery(
                        args[0].as_str().unwrap(),
                        args[1].as_str().unwrap(),
                        args[2].as_bool().unwrap(),
                        args[3].as_bool().unwrap(),
                    );
                    assert_eq!(got, result.as_bool().unwrap(), "{case}");
                    assert_eq!(
                        Value::Array(lock(&f.stub.calls).clone()),
                        op["discovery"],
                        "{case}"
                    );
                }
                "found" => {
                    let got: Vec<Value> = f
                        .backend
                        .found()
                        .iter()
                        .map(|d| json!({"name": d.name, "host": d.host, "port": d.port}))
                        .collect();
                    assert_eq!(Value::Array(got), *result, "{case}");
                }
                "discovery_available" => {
                    assert_eq!(f.backend.discovery_available(), result.as_bool().unwrap());
                }
                "write_server" => {
                    let settings = doc(&args[0]);
                    assert_eq!(
                        f.backend.write_server(&settings),
                        result.as_bool().unwrap(),
                        "{case}"
                    );
                    if result.as_bool().unwrap() {
                        for key in settings.keys() {
                            assert_eq!(
                                lock(&f.files.server)[key],
                                op["after"]["server"][key],
                                "{case}"
                            );
                        }
                    }
                }
                "write_targets" => {
                    let targets: Vec<Doc> = args[0].as_array().unwrap().iter().map(doc).collect();
                    assert_eq!(
                        f.backend.write_targets(&targets),
                        result.as_bool().unwrap(),
                        "{case}"
                    );
                    if result.as_bool().unwrap() {
                        assert_eq!(
                            Value::Array(
                                lock(&f.files.targets)
                                    .iter()
                                    .cloned()
                                    .map(Value::Object)
                                    .collect()
                            ),
                            op["after"]["targets"],
                            "{case}"
                        );
                    }
                }
                "pc_addresses" => {
                    *lock(&f.pc.0) = strings(&args[0]);
                    assert_eq!(f.backend.pc_addresses(), strings(result), "{case}");
                }
                other => panic!("unknown op {other}"),
            }
            let traced: Vec<(String, bool)> = op["traces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (t[1].as_str().unwrap().to_owned(), t[2].as_bool().unwrap()))
                .collect();
            assert_eq!(f.traced(), traced, "{case}");
            for line in op["logs"].as_array().unwrap() {
                assert!(
                    logged(&format!("ERROR: {}", line.as_str().unwrap())),
                    "{case}"
                );
            }
            checked += 1;
        }
        if let Some(none) = scenario.get("no_discovery") {
            let f = fixture(&scenario["before"], false);
            assert_eq!(f.backend.discovery_available(), none["available"]);
            assert!(f.backend.found().is_empty());
            assert_eq!(
                f.backend.apply_discovery("announce", "8001", true, false),
                none["apply"].as_bool().unwrap()
            );
        }
    }
    assert!(checked > 200, "{checked}");
}

#[test]
fn the_file_is_read_as_it_is_and_an_unreadable_file_reads_as_nothing() {
    capture_logs();
    let initial = json!({"server": {"port": 9000}, "targets": [{"id": "a", "name": "A"}]});
    let f = fixture(&initial, true);
    assert_eq!(f.backend.read_server()["port"], 9000);
    assert_eq!(f.backend.read_targets().len(), 1);
    *lock(&f.files.read_fails) = Some(OscError::Hook("no file".to_owned()));
    assert!(f.backend.read_server().is_empty());
    assert!(f.backend.read_targets().is_empty());
    assert!(logged("ERROR: OscServerModel.reload raised: no file"));
    assert_eq!(f.backend.new_id(), "id");
}

#[test]
fn an_overflow_is_logged_by_the_slot_and_reads_as_not_written() {
    capture_logs();
    struct Overflowing(Arc<Files>);
    impl FileOwner for Overflowing {
        fn owner_name(&self) -> &'static str {
            "osc_files"
        }
        fn owned_paths(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn flush(&self) {}
    }
    impl OscFilesOwner for Overflowing {
        fn read_server(&self) -> OscResult<Doc> {
            self.0.read_server()
        }
        fn read_targets(&self) -> OscResult<Vec<Doc>> {
            self.0.read_targets()
        }
        fn read_feedback(&self) -> OscResult<Vec<Doc>> {
            Ok(Vec::new())
        }
        fn read_inputs(&self) -> OscResult<Vec<Doc>> {
            Ok(Vec::new())
        }
        fn write_server(&self, _s: &Doc, _w: &str) -> OscResult<bool> {
            Err(OscError::Overflow(
                "cannot convert float infinity to integer".into(),
            ))
        }
        fn write_targets(&self, _t: &[Doc], _w: &str) -> OscResult<bool> {
            Err(OscError::Overflow(
                "cannot convert float infinity to integer".into(),
            ))
        }
        fn write_feedback(&self, _r: &[Doc], _w: &str) -> OscResult<bool> {
            Ok(true)
        }
        fn save_if_dirty(&self, _w: &str) -> OscResult<bool> {
            Ok(true)
        }
        fn new_id(&self) -> OscResult<String> {
            Ok(String::new())
        }
    }
    let f = fixture(&json!({"server": {"allow_senders": []}}), true);
    f.traced();
    let be = RustOscServerBackend::new(
        Arc::new(Overflowing(f.files.clone())),
        None,
        f.pc.clone(),
        f.board.clone(),
        f.tracer.clone(),
        Arc::new(Vec::new),
    );
    assert!(!be.write_server(&Doc::new()));
    assert!(!be.write_targets(&[]));
    let answer = be.add_sender("192.168.1.5");
    assert!(!answer.ok && !answer.error && answer.why.is_empty());
    assert!(logged(
        "ERROR: OscServerModel.setValue raised: bad value: cannot convert float infinity to integer"
    ));
    assert!(logged(
        "ERROR: OscServerModel.addSender raised: bad value: cannot convert float infinity to integer"
    ));
    // An overflow is not a written-file error: nothing is traced.
    assert!(f.traced().is_empty());
}

#[test]
fn the_text_goes_to_the_clipboard() {
    let f = fixture(&json!({"server": {}}), true);
    assert!(f.backend.copy_text("192.168.1.7"));
    assert_eq!(*lock(&f.board.0), ["192.168.1.7"]);
}

#[test]
fn the_notices_that_came_in_during_a_call_are_the_models() {
    let seen: Arc<Mutex<Vec<Notice>>> = Arc::new(Mutex::new(vec![Notice::Reload, Notice::Found]));
    let take = Arc::clone(&seen);
    let f = fixture(&json!({"server": {}}), true);
    let be = RustOscServerBackend::new(
        f.files.clone(),
        None,
        f.pc.clone(),
        f.board.clone(),
        f.tracer.clone(),
        Arc::new(move || std::mem::take(&mut *lock(&take))),
    );
    assert_eq!(be.take_notices(), [Notice::Reload, Notice::Found]);
    assert!(be.take_notices().is_empty());
}

#[test]
fn the_hubs_notices_tell_the_models_as_the_signals_did() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<Notice>>> = Arc::default();
    let sink = Arc::clone(&told);
    let ids = RustOscServerBackend::subscribe(&hub, Arc::new(move |n| lock(&sink).push(n)));
    assert_eq!(ids.len(), 3);
    hub.send(
        HubNotice::Plain(Topic::OscServerSettingsChanged),
        Origin::Rust,
    );
    hub.send(HubNotice::Plain(Topic::OscDevicesFound), Origin::Rust);
    hub.send(HubNotice::Plain(Topic::OscDeviceReloaded), Origin::Rust);
    hub.send(HubNotice::Plain(Topic::OscFeedbackChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(
        *lock(&told),
        [Notice::Reload, Notice::Found, Notice::Reload]
    );
}

/// A notice sent from another thread is told on the main thread (queued), in order.
#[test]
fn a_notice_from_a_worker_thread_reaches_the_models_on_the_main_thread_in_order() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<(Notice, bool)>>> = Arc::default();
    let (sink, probe) = (Arc::clone(&told), Arc::clone(&main));
    RustOscServerBackend::subscribe(
        &hub,
        Arc::new(move |n| lock(&sink).push((n, probe.is_main()))),
    );
    let worker = {
        let hub = Arc::clone(&hub);
        gremlin_core::threads::start(
            "j2w3a notice sender",
            move || {
                for _ in 0..50 {
                    hub.send(HubNotice::Plain(Topic::OscDevicesFound), Origin::Rust);
                    hub.send(
                        HubNotice::Plain(Topic::OscServerSettingsChanged),
                        Origin::Rust,
                    );
                }
            },
            None,
        )
        .expect("thread")
    };
    assert!(worker.wait(std::time::Duration::from_secs(5)));
    main.run_pending();
    let told = lock(&told);
    assert_eq!(told.len(), 100);
    assert!(told.iter().all(|(_, on_main)| *on_main));
    for pair in told.chunks(2) {
        assert_eq!(pair[0].0, Notice::Found);
        assert_eq!(pair[1].0, Notice::Reload);
    }
}

#[test]
fn a_port_that_is_not_a_number_is_said_in_plain_words() {
    assert_eq!(announce_port("9000"), Ok(9000));
    let why = announce_port("x").unwrap_err();
    assert_eq!(why, "the port 'x' isn't a whole number");
    assert!(
        !why.contains("invalid literal") && !why.contains("int()"),
        "{why}"
    );
}
