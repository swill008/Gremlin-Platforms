// SPDX-License-Identifier: GPL-3.0-only

//! The Feedback backend over OSC's file in memory and stand-ins for the Logical Device, the
//! vJoy driver and the profile's actions. Expected values come from
//! `rust_install._OscFeedbackBackend` over the real OSC file
//! (`test/golden_files/make_osc_feedback_backend_expected.py`).

use std::sync::Mutex;

use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, Notice as HubNotice, Origin};
use gremlin_core::sync::lock;

use super::*;
use crate::backends::osc_support::tracer;
use crate::backends::osc_test_files::{doc, Files};
use crate::backends::test_support::TestMain;
use crate::test_log::{capture_logs, logged};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/osc_feedback_backend_expected.json");

#[derive(Default)]
struct Controls(Mutex<Vec<Doc>>);

impl LogicalControls for Controls {
    fn controls(&self) -> Vec<Doc> {
        lock(&self.0).clone()
    }
}

#[derive(Default)]
struct Vjoy(Mutex<Option<Vec<i64>>>);

impl VjoyIds for Vjoy {
    fn ids(&self) -> Result<Vec<i64>, String> {
        lock(&self.0).clone().ok_or_else(|| "no driver".to_owned())
    }
}

#[derive(Default)]
struct Actions(Mutex<Option<Vec<(String, String)>>>);

impl StatefulActions for Actions {
    fn actions(&self) -> Option<Vec<(String, String)>> {
        lock(&self.0).clone()
    }
}

struct Fixture {
    backend: RustOscFeedbackBackend,
    files: Arc<Files>,
    controls: Arc<Controls>,
    vjoy: Arc<Vjoy>,
    actions: Arc<Actions>,
    tracer: Tracer,
}

fn fixture(initial: &Value) -> Fixture {
    let files = Files::from(initial);
    let (controls, vjoy, actions) = (
        Arc::new(Controls::default()),
        Arc::new(Vjoy::default()),
        Arc::new(Actions::default()),
    );
    let tracer = tracer();
    let backend = RustOscFeedbackBackend::new(
        files.clone(),
        controls.clone(),
        vjoy.clone(),
        actions.clone(),
        tracer.clone(),
        Arc::new(Vec::new),
    );
    Fixture {
        backend,
        files,
        controls,
        vjoy,
        actions,
        tracer,
    }
}

fn hex_id(n: u32) -> String {
    format!("{n:032x}")
}

fn maps(rows: Vec<Doc>) -> Value {
    Value::Array(rows.into_iter().map(Value::Object).collect())
}

#[test]
fn every_call_of_the_python_backend_gives_the_same_answer() {
    capture_logs();
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut checked = 0;
    for (name, scenario) in golden.as_object().unwrap() {
        let f = fixture(&scenario["before"]);
        // The ids the golden's patched `new_id` gave, in the order they are used.
        *lock(&f.files.ids) = (101..120).map(hex_id).collect();
        *lock(&f.controls.0) = scenario["stubs"]["controls"]
            .as_array()
            .unwrap()
            .iter()
            .map(doc)
            .collect();
        *lock(&f.files.inputs) = scenario["stubs"]["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(doc)
            .collect();
        for (n, op) in scenario["ops"].as_array().unwrap().iter().enumerate() {
            let case = format!("{name} #{n} {}", op["op"]);
            let (args, result) = (&op["args"], &op["result"]);
            f.tracer.clear_view();
            *lock(&f.files.write_fails) = op["write_fails"].as_bool().unwrap_or(false);
            match op["op"].as_str().unwrap() {
                "read_server" => {
                    assert_eq!(Value::Object(f.backend.read_server()), *result, "{case}");
                }
                "read_feedback" => assert_eq!(maps(f.backend.read_feedback()), *result, "{case}"),
                "read_targets" => assert_eq!(maps(f.backend.read_targets()), *result, "{case}"),
                "new_row" => {
                    assert_eq!(Value::Object(f.backend.new_row()), *result, "{case}");
                }
                "check_pattern" => {
                    let text = args[0].as_str().unwrap();
                    assert_eq!(
                        f.backend.check_pattern(text),
                        result.as_str().unwrap(),
                        "{case}"
                    );
                }
                "vjoy_ids" => {
                    *lock(&f.vjoy.0) = args[0]
                        .as_array()
                        .and_then(|a| a.iter().map(Value::as_i64).collect::<Option<Vec<_>>>());
                    let want: Vec<i64> = result
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_i64().unwrap())
                        .collect();
                    assert_eq!(f.backend.vjoy_ids(), want, "{case}");
                }
                "logical_choices" => {
                    assert_eq!(Value::Array(f.backend.logical_choices()), *result, "{case}");
                }
                "osc_choices" => {
                    assert_eq!(Value::Array(f.backend.osc_choices()), *result, "{case}");
                }
                "action_choices" => {
                    *lock(&f.actions.0) = (args[0] == "profile").then(|| {
                        scenario["stubs"]["actions"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|a| {
                                (
                                    a[0].as_str().unwrap().to_owned(),
                                    a[1].as_str().unwrap().to_owned(),
                                )
                            })
                            .collect()
                    });
                    assert_eq!(Value::Array(f.backend.action_choices()), *result, "{case}");
                }
                "companion_target" => {
                    let targets: Vec<Doc> = args[0].as_array().unwrap().iter().map(doc).collect();
                    if op["write_fails"].as_bool().unwrap_or(false) {
                        // Python's `ensure_companion_target` raised; here it must write.
                        lock(&f.files.targets).clear();
                    }
                    let want = result.as_str().filter(|s| !s.is_empty());
                    assert_eq!(
                        f.backend.companion_target(&targets).as_deref(),
                        want,
                        "{case}"
                    );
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
                "write_feedback" => {
                    let rows: Vec<Doc> = args[0].as_array().unwrap().iter().map(doc).collect();
                    assert_eq!(
                        f.backend.write_feedback(&rows),
                        result.as_bool().unwrap(),
                        "{case}"
                    );
                    if result.as_bool().unwrap() {
                        assert_eq!(lock(&f.files.feedback).len(), rows.len(), "{case}");
                        assert_eq!(lock(&f.files.writes).last().unwrap().1, "OSC Module Setup");
                    }
                }
                other => panic!("unknown op {other}"),
            }
            if matches!(op["op"].as_str().unwrap(), "companion_target")
                && result.as_str() != Some("")
            {
                assert_eq!(
                    maps(lock(&f.files.targets).clone()),
                    op["after"]["targets"],
                    "{case}"
                );
            }
            let traced: Vec<(String, bool)> = op["traces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| (t[0].as_str().unwrap().to_owned(), t[1].as_bool().unwrap()))
                .collect();
            let got: Vec<(String, bool)> = f
                .tracer
                .lines()
                .into_iter()
                .map(|l| (l.detail, l.warning))
                .collect();
            assert_eq!(got, traced, "{case}");
            for line in op["logs"].as_array().unwrap() {
                assert!(
                    logged(&format!("ERROR: {}", line.as_str().unwrap())),
                    "{case}"
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 150, "{checked}");
}

#[test]
fn an_unreadable_file_reads_as_nothing_and_the_slot_logs_it() {
    capture_logs();
    let f = fixture(&json!({}));
    *lock(&f.files.read_fails) = Some(OscError::Hook("no file".to_owned()));
    assert!(f.backend.read_server().is_empty());
    assert!(f.backend.read_feedback().is_empty());
    assert!(f.backend.read_targets().is_empty());
    assert!(f.backend.osc_choices().is_empty());
    assert!(logged("ERROR: OscFeedbackModel.reload raised: no file"));
    assert!(logged("ERROR: OscFeedbackModel.oscChoices raised: no file"));
}

#[test]
fn the_hubs_notices_tell_the_models_as_the_signals_did() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<Told>>> = Arc::default();
    let sink = Arc::clone(&told);
    let ids = RustOscFeedbackBackend::subscribe(&hub, Arc::new(move |t| lock(&sink).push(t)));
    assert_eq!(ids.len(), 4);
    for topic in [
        Topic::OscFeedbackChanged,
        Topic::LogicalDeviceModified,
        Topic::OscServerSettingsChanged,
        Topic::OscDeviceReloaded,
        Topic::OscDevicesFound,
    ] {
        hub.send(HubNotice::Plain(topic), Origin::Rust);
    }
    main.run_pending();
    assert_eq!(
        *lock(&told),
        [Told::Reload, Told::Logical, Told::Reload, Told::Reload]
    );
}

#[test]
fn notices_sent_from_a_worker_thread_reach_the_models_on_the_main_thread_in_order() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<(Told, bool)>>> = Arc::default();
    let (sink, probe) = (Arc::clone(&told), Arc::clone(&main));
    RustOscFeedbackBackend::subscribe(
        &hub,
        Arc::new(move |t| lock(&sink).push((t, probe.is_main()))),
    );
    let worker = {
        let hub = Arc::clone(&hub);
        gremlin_core::threads::start(
            "j2w3a feedback notice sender",
            move || {
                for _ in 0..50 {
                    hub.send(HubNotice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
                    hub.send(HubNotice::Plain(Topic::OscFeedbackChanged), Origin::Rust);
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
        assert_eq!((pair[0].0, pair[1].0), (Told::Logical, Told::Reload));
    }
}
