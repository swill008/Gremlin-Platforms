// SPDX-License-Identifier: GPL-3.0-only

//! `qml.debug.status` and `qml.debug.start` (13 S134) over a recording restart. Every case fails
//! on the old code: neither call was registered (`unknown_call`).

use std::sync::Mutex;

use gremlin_core::clock::SystemClock;

use super::*;

/// The API with both calls and a restart that records the next start it was given.
fn api(test_mode: bool) -> (Arc<ControlApi>, Arc<Mutex<Vec<NextStart>>>) {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&asked);
    register(
        &api,
        test_mode,
        Arc::new(move |_: &Map<String, Value>, next: NextStart| {
            kept.lock().unwrap().push(next);
            Ok(json!({"exiting": true, "restart": true, "saved": false, "discarded": false}))
        }),
    );
    (api, asked)
}

#[test]
fn the_status_answers_off_when_the_program_started_without_the_flag() {
    let (api, _) = api(false);
    let got = api.dispatch("qml.debug.status", None);
    assert_eq!(
        got["result"],
        json!({
            "on": false, "services": [], "transport": null, "address": null,
            "asked_by": null, "since": null, "measuring_note": MEASURING_NOTE
        })
    );
    let on = QmlDebugStatus {
        on: true,
        services: vec!["profiler".into()],
        transport: "tcp".into(),
        address: "127.0.0.1:52431".into(),
        asked_by: ASKED_BY.into(),
        since: "2026-12-22T06:00:00Z".into(),
    };
    let answer = status_answer(Some(&on));
    assert_eq!(answer["on"], true);
    assert_eq!(answer["services"], json!(["profiler"]));
    assert_eq!(answer["address"], "127.0.0.1:52431");
    assert_eq!(answer["asked_by"], ASKED_BY);
}

#[test]
fn the_start_is_refused_in_test_mode_and_without_confirm() {
    let (test, asked) = api(true);
    let got = test.dispatch("qml.debug.start", Some(&json!({"confirm": true})));
    assert_eq!(got["code"], "refused");
    let (api, _) = api(false);
    let got = api.dispatch("qml.debug.start", None);
    assert_eq!(got["code"], "refused");
    assert!(got["error"].as_str().unwrap().contains("confirm: true"));
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn a_bad_set_or_connection_is_bad_args_and_nothing_restarts() {
    let (api, asked) = api(false);
    for args in [
        json!({"confirm": true, "services": "profiler,everything"}),
        json!({"confirm": true, "transport": "udp"}),
        json!({"confirm": true, "transport": "local:short"}),
    ] {
        let got = api.dispatch("qml.debug.start", Some(&args));
        assert_eq!(got["code"], "bad_args", "{args}");
    }
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn the_start_restarts_with_the_flag_for_the_next_start_only() {
    let (api, asked) = api(false);
    let got = api.dispatch(
        "qml.debug.start",
        Some(&json!({"confirm": true, "services": "profiler", "discard": true})),
    );
    assert_eq!(got["result"]["exiting"], true, "{got}");
    assert_eq!(
        got["result"]["qml_debug"],
        json!({"services": ["profiler"], "transport": "tcp"})
    );
    let next = asked
        .lock()
        .unwrap()
        .pop()
        .expect("a restart was asked for");
    assert_eq!(
        next.qml_debug,
        Some(QmlDebugAsk {
            services: Services::Named(vec![crate::start_flags::Service::Profiler]),
            transport: Transport::Tcp,
        })
    );
    assert!(next.qt_env.is_empty());
    assert_eq!(next.asked_by, ASKED_BY);
    // All, by default.
    let got = api.dispatch("qml.debug.start", Some(&json!({"confirm": true})));
    assert_eq!(got["result"]["qml_debug"]["services"], json!(["all"]));
}
