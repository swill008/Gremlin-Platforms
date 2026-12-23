// SPDX-License-Identifier: GPL-3.0-only

//! `qml.debug.status` and `qml.debug.start` (13 S134, S157) over a recording restart and a fake
//! start in the running copy. The S134 cases fail on the old code (neither call was registered:
//! `unknown_call`); the S157 cases do not compile on it (`register_with` and `Now` did not exist,
//! and `now` was not an argument: a `now` call restarted the program).

use std::sync::Mutex;

use gremlin_core::clock::SystemClock;

use super::*;

/// The running copy's side for a test: started ready or not, the server on or not, a start that
/// answers this address (or fails), and every start asked for.
struct Fake {
    ready: bool,
    on: Option<QmlDebugStatus>,
    answer: Result<String, String>,
}

impl Fake {
    fn plain() -> Self {
        Self {
            ready: false,
            on: None,
            answer: Ok("127.0.0.1:52431".into()),
        }
    }

    fn ready() -> Self {
        Self {
            ready: true,
            ..Self::plain()
        }
    }
}

type Asked = Arc<Mutex<Vec<NextStart>>>;
type Started = Arc<Mutex<Vec<Services>>>;
type Changes = Arc<Mutex<u32>>;

/// A server on at `address`, started now.
fn started(services: &Services, address: &str) -> QmlDebugStatus {
    QmlDebugStatus {
        on: true,
        services: services.names(),
        transport: "tcp".into(),
        address: address.into(),
        asked_by: NOW_ASKED_BY.into(),
        since: "2026-12-22T06:00:00Z".into(),
    }
}

/// The API with both calls, a restart that records the next start it was given and `fake` for
/// the running copy (its starts recorded).
fn api_with(test_mode: bool, fake: Fake) -> (Arc<ControlApi>, Asked, Started) {
    let (api, asked, starts, _) = api_changes(test_mode, fake);
    (api, asked, starts)
}

/// [`api_with`] that also counts the window being told the server started.
fn api_changes(test_mode: bool, fake: Fake) -> (Arc<ControlApi>, Asked, Started, Changes) {
    let changes: Changes = Arc::new(Mutex::new(0));
    let told = Arc::clone(&changes);
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&asked);
    let starts = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&starts);
    let Fake { ready, on, answer } = fake;
    let now = Now {
        ready: Arc::new(move || ready),
        status: Arc::new(move || on.clone()),
        start: Arc::new(move |services: &Services| {
            seen.lock().unwrap().push(services.clone());
            answer.clone().map(|address| started(services, &address))
        }),
        changed: Arc::new(move || *told.lock().unwrap() += 1),
    };
    register_with(
        &api,
        test_mode,
        Arc::new(move |_: &Map<String, Value>, next: NextStart| {
            kept.lock().unwrap().push(next);
            Ok(json!({"exiting": true, "restart": true, "saved": false, "discarded": false}))
        }),
        now,
    );
    (api, asked, starts, changes)
}

/// [`api_with`] for a copy started without `--qml-debug-ready`.
fn api(test_mode: bool) -> (Arc<ControlApi>, Asked) {
    let (api, asked, _) = api_with(test_mode, Fake::plain());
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

// 13 S157: without --qml-debug-ready, `now` is refused (even with confirm), and neither starts
// nor restarts; on the old code `now` was ignored and the call restarted the program.
#[test]
fn now_without_the_ready_flag_is_refused_and_nothing_starts() {
    let (api, asked, starts) = api_with(false, Fake::plain());
    let got = api.dispatch(
        "qml.debug.start",
        Some(&json!({"now": true, "confirm": true})),
    );
    assert_eq!(got["code"], "refused", "{got}");
    assert!(got["error"].as_str().unwrap().contains("--qml-debug-ready"));
    assert!(asked.lock().unwrap().is_empty());
    assert!(starts.lock().unwrap().is_empty());
}

// 13 S157 (setting 35): in a test copy started ready, `now` with confirm starts the server on
// 127.0.0.1 and answers as qml.debug.status, naming the sets that miss what came before; without
// confirm it is refused; the restart form stays refused in test mode.
#[test]
fn now_in_a_ready_test_copy_starts_the_server_on_loopback_with_confirm() {
    let (api, asked, starts) = api_with(true, Fake::ready());
    let got = api.dispatch("qml.debug.start", Some(&json!({"now": true})));
    assert_eq!(got["code"], "refused", "{got}");
    assert!(got["error"].as_str().unwrap().contains("confirm: true"));
    assert!(starts.lock().unwrap().is_empty());

    let got = api.dispatch(
        "qml.debug.start",
        Some(&json!({"now": true, "confirm": true})),
    );
    let answer = &got["result"];
    assert_eq!(answer["on"], true, "{got}");
    assert_eq!(answer["transport"], "tcp");
    assert!(answer["address"]
        .as_str()
        .unwrap()
        .starts_with("127.0.0.1:"));
    assert_eq!(answer["services"], json!(["all"]));
    assert_eq!(answer["asked_by"], NOW_ASKED_BY);
    assert_eq!(answer["measuring_note"], MEASURING_NOTE);
    assert_eq!(
        answer["cannot_see_earlier"],
        json!(["debugger", "inspector"])
    );
    assert_eq!(*starts.lock().unwrap(), [Services::All]);
    assert!(asked.lock().unwrap().is_empty(), "now never restarts");

    let got = api.dispatch("qml.debug.start", Some(&json!({"confirm": true})));
    assert_eq!(
        got["code"], "refused",
        "the restart form in test mode: {got}"
    );
    assert!(asked.lock().unwrap().is_empty());
}

// 13 S157: `now` takes the asked sets, listens over tcp only, and names only the started sets
// that miss what came before.
#[test]
fn now_takes_the_asked_sets_and_tcp_only() {
    let (api, _, starts) = api_with(false, Fake::ready());
    for args in [
        json!({"now": true, "confirm": true, "transport": "native"}),
        json!({"now": true, "confirm": true, "transport": "local:gremlin-tool-1234"}),
        json!({"now": true, "confirm": true, "services": "profiler,everything"}),
    ] {
        let got = api.dispatch("qml.debug.start", Some(&args));
        assert_eq!(got["code"], "bad_args", "{args}");
    }
    assert!(starts.lock().unwrap().is_empty());
    let got = api.dispatch(
        "qml.debug.start",
        Some(
            &json!({"now": true, "confirm": true, "services": "profiler,inspector",
                     "transport": "tcp"}),
        ),
    );
    assert_eq!(
        got["result"]["services"],
        json!(["profiler", "inspector"]),
        "{got}"
    );
    assert_eq!(got["result"]["cannot_see_earlier"], json!(["inspector"]));
    assert_eq!(
        *starts.lock().unwrap(),
        [Services::Named(vec![
            crate::start_flags::Service::Profiler,
            crate::start_flags::Service::Inspector,
        ])]
    );
}

// 13 S157: with the server already on, `now` answers the running server and starts no second
// one; a start that fails answers `failed` and the server stays off.
#[test]
fn now_while_on_starts_nothing_and_a_failed_start_is_failed() {
    let profiler = Services::Named(vec![crate::start_flags::Service::Profiler]);
    let running = started(&profiler, "127.0.0.1:40000");
    let (api, _, starts) = api_with(
        false,
        Fake {
            on: Some(running.clone()),
            ..Fake::ready()
        },
    );
    let got = api.dispatch(
        "qml.debug.start",
        Some(&json!({"now": true, "confirm": true})),
    );
    assert_eq!(got["result"]["address"], running.address, "{got}");
    assert_eq!(got["result"]["services"], json!(["profiler"]));
    assert!(starts.lock().unwrap().is_empty());

    let (api, _, starts) = api_with(
        false,
        Fake {
            answer: Err("no port on 127.0.0.1 could be listened on".into()),
            ..Fake::ready()
        },
    );
    let got = api.dispatch(
        "qml.debug.start",
        Some(&json!({"now": true, "confirm": true})),
    );
    assert_eq!(got["code"], "failed", "{got}");
    assert!(got["error"].as_str().unwrap().contains("127.0.0.1"));
    assert_eq!(starts.lock().unwrap().len(), 1);
}

// 01 S241: a start in the running copy tells the window once, so its footer line and menu check mark
// follow; a server already on, a failed start and a refusal tell it nothing. On the old code
// `Now` had no `changed` (this does not compile there) and nothing told the window.
#[test]
fn an_in_place_start_tells_the_window_once() {
    let (api, _, _, changes) = api_changes(false, Fake::ready());
    let args = json!({"now": true, "confirm": true});
    api.dispatch("qml.debug.start", Some(&args));
    assert_eq!(*changes.lock().unwrap(), 1);
    let (api, _, _, changes) = api_changes(false, Fake::ready());
    api.dispatch("qml.debug.start", Some(&json!({"now": true})));
    assert_eq!(*changes.lock().unwrap(), 0, "refused: nothing started");
    let failing = Fake {
        answer: Err("no port".into()),
        ..Fake::ready()
    };
    let (api, _, _, changes) = api_changes(false, failing);
    api.dispatch("qml.debug.start", Some(&args));
    assert_eq!(*changes.lock().unwrap(), 0, "failed: still off");
}
