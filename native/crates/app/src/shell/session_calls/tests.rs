// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: `session.record` and `session.replay` through the control API. Each test fails on
//! the old code: neither call existed (`unknown_call`; this file and `session_calls` did not
//! compile there). The replay runs over a fake rig registered on the same API (the calls it
//! uses: `test.send_input`, `test.read_outputs`, `input.simulate`, a window call), so what
//! it sends and lets go is seen call by call.

use super::*;

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::lock;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gp-session-calls-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn api_over(dir: &Path, test_mode: bool, run: bool) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register(
        &api,
        Parts {
            data_dir: dir.to_path_buf(),
            test_mode,
            version: "2.0.7".into(),
            run_active: Arc::new(move || run),
        },
    );
    api
}

/// What the fake rig was sent.
#[derive(Default)]
struct Rig {
    sent: Mutex<Vec<(String, Value)>>,
    changes: Mutex<Vec<Value>>,
    /// The simulate call (counted from 1) that fails as a stopped Run does.
    fail_at: Option<usize>,
    simulated: AtomicUsize,
    windows: AtomicU64,
    stops: AtomicU64,
}

fn spec(args: &[&str]) -> CallSpec {
    args.iter().fold(CallSpec::new("fake"), |spec, name| {
        spec.arg(name, Arg::new(ArgType::Any))
    })
}

fn rig_on(api: &Arc<ControlApi>, fail_at: Option<usize>) -> Arc<Rig> {
    let rig = Arc::new(Rig {
        fail_at,
        ..Rig::default()
    });
    let input = ["device", "kind", "id", "value", "extended"];
    {
        let rig = Arc::clone(&rig);
        api.register(
            "test.send_input",
            spec(&input),
            Arc::new(move |args| {
                let args = Value::Object(args.clone());
                lock(&rig.sent).push(("test.send_input".into(), args.clone()));
                if args["kind"] == json!("button") {
                    lock(&rig.changes).push(json!({"button": args["id"], "on": args["value"]}));
                }
                Ok(json!({"handled": true}))
            }),
        );
    }
    {
        let rig = Arc::clone(&rig);
        api.register(
            "test.read_outputs",
            spec(&["since"]),
            Arc::new(move |args| {
                let changes = lock(&rig.changes).clone();
                let from = args
                    .get("since")
                    .and_then(|s| s["vjoy"]["1"].as_u64())
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0)
                    .min(changes.len());
                Ok(json!({
                    "vjoy": {"1": {"changes": changes[from..].to_vec()}},
                    "xbox": {},
                    "keyboard": [],
                    "mouse": [],
                    "next": {"keyboard": 0, "mouse": 0, "vjoy": {"1": changes.len()}},
                }))
            }),
        );
    }
    {
        let rig = Arc::clone(&rig);
        api.register(
            "input.simulate",
            spec(&input),
            Arc::new(move |args| {
                lock(&rig.sent).push(("input.simulate".into(), Value::Object(args.clone())));
                let n = rig.simulated.fetch_add(1, Ordering::SeqCst) + 1;
                if rig.fail_at == Some(n) {
                    return Err(CallError::new(
                        "No profile is running: start the Run first.",
                        Code::NotReady,
                    ));
                }
                Ok(json!({"handled": true}))
            }),
        );
    }
    {
        let rig = Arc::clone(&rig);
        api.register(
            "window.open",
            spec(&["id"]),
            Arc::new(move |_| {
                rig.windows.fetch_add(1, Ordering::SeqCst);
                Ok(json!({}))
            }),
        );
    }
    {
        let rig = Arc::clone(&rig);
        api.register(
            "run.stop",
            spec(&[]),
            Arc::new(move |_| {
                rig.stops.fetch_add(1, Ordering::SeqCst);
                Ok(json!({}))
            }),
        );
    }
    rig
}

fn header(test_mode: bool) -> Entry {
    Entry::Header {
        format: FORMAT.into(),
        started: "2026-12-22T15:30:00Z".into(),
        program_version: "2.0.7".into(),
        test_mode,
        note: session_file::NOTE.into(),
    }
}

fn input(t_ms: u64, control: &str, value: f64) -> Entry {
    Entry::Input {
        t_ms,
        device: "{STICK}".into(),
        control: control.into(),
        value,
    }
}

fn write_session(dir: &Path, name: &str, entries: &[Entry]) -> String {
    let path = dir.join(name);
    let text: String = entries
        .iter()
        .map(|e| session_file::to_line(e) + "\n")
        .collect();
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn write_expected(dir: &Path, name: &str, outputs: &[Output]) -> String {
    let path = dir.join(name);
    let text: String = outputs
        .iter()
        .map(|o| session_file::output_line(o) + "\n")
        .collect();
    fs::write(&path, text).unwrap();
    path.display().to_string()
}

fn sent(rig: &Rig) -> Vec<(String, Value)> {
    lock(&rig.sent).clone()
}

/// `session.record {start}` makes the recording in the data folder's diagnostics folder and
/// answers its path and end; a call made meanwhile is in it; `{stop}` answers the count. A
/// second start is `busy`, a stop with none running `not_ready`, neither or both `bad_args`.
#[test]
fn session_record_starts_and_stops_through_the_api() {
    let _turn = lock(&session_record::TEST_TURN);
    let dir = folder("record");
    let api = api_over(&dir, true, false);
    session_record::wire(&api);
    let started = api.dispatch("session.record", Some(&json!({"start": true})));
    assert_eq!(started["result"]["recording"], json!(true), "{started}");
    let path = PathBuf::from(started["result"]["path"].as_str().unwrap());
    assert!(path.starts_with(dir.join("diagnostics")), "{started}");
    assert!(started["result"]["ends_at"].as_str().is_some(), "{started}");
    let again = api.dispatch("session.record", Some(&json!({"start": true})));
    assert_eq!(again["code"], json!("busy"), "{again}");
    api.dispatch("hello", None);
    let stopped = api.dispatch("session.record", Some(&json!({"stop": true})));
    assert_eq!(stopped["result"]["recording"], json!(false), "{stopped}");
    assert_eq!(
        stopped["result"]["entries"],
        json!(1),
        "only hello: {stopped}"
    );
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.lines().next().unwrap().contains("what was pressed"));
    let none = api.dispatch("session.record", Some(&json!({"stop": true})));
    assert_eq!(none["code"], json!("not_ready"), "{none}");
    for args in [json!({}), json!({"start": true, "stop": true})] {
        let bad = api.dispatch("session.record", Some(&args));
        assert_eq!(bad["code"], json!("bad_args"), "{args}: {bad}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// Outside test mode a replay without `confirm` is refused and with no Run is `not_ready`,
/// and nothing is sent; a file that is not a recording is `bad_args`.
#[test]
fn a_replay_outside_test_mode_needs_confirm_and_a_run() {
    let dir = folder("refused");
    let file = write_session(&dir, "s.jsonl", &[header(false), input(0, "button 1", 1.0)]);
    let api = api_over(&dir, false, false);
    let rig = rig_on(&api, None);
    let refused = api.dispatch("session.replay", Some(&json!({"path": file})));
    assert_eq!(refused["code"], json!("refused"), "{refused}");
    assert!(refused["error"].as_str().unwrap().contains("confirm"));
    let no_run = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    assert_eq!(no_run["code"], json!("not_ready"), "{no_run}");
    assert!(sent(&rig).is_empty(), "nothing was pressed");
    let test = api_over(&dir, true, false);
    let other = dir.join("other.txt");
    fs::write(&other, "{\"kind\":\"input\"}\n").unwrap();
    for path in [
        other.display().to_string(),
        dir.join("gone").display().to_string(),
    ] {
        let bad = test.dispatch("session.replay", Some(&json!({"path": path})));
        assert_eq!(bad["code"], json!("bad_args"), "{path}: {bad}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// In test mode the replay is exact: the inputs through `test.send_input` and the recorded
/// window action, in order (a session call in the file is not replayed). With the outputs it
/// gives as the expectation there is no difference; a changed expectation answers the first
/// difference with its time, output and both values.
#[test]
fn an_exact_replay_gives_the_same_outputs_and_answers_the_first_difference() {
    let dir = folder("exact");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(10, "button 3", 1.0),
            Entry::Window {
                t_ms: 20,
                call: "window.open".into(),
                args: json!({"id": "tools.options"}),
            },
            input(30, "button 3", 0.0),
            Entry::Call {
                t_ms: 40,
                caller: "gremlin-ctl".into(),
                call: "session.replay".into(),
                args: json!({"path": "loop"}),
                ms: 1.0,
                result: "ok".into(),
            },
        ],
    );
    let same = vec![
        Output {
            t_ms: 10,
            output: "vjoy 1".into(),
            value: json!({"button": 3, "on": true}),
        },
        Output {
            t_ms: 30,
            output: "vjoy 1".into(),
            value: json!({"button": 3, "on": false}),
        },
    ];
    let expect = write_expected(&dir, "same.jsonl", &same);
    let api = api_over(&dir, true, false);
    let rig = rig_on(&api, None);
    let answer = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "expect": expect})),
    );
    assert_eq!(
        answer["result"],
        json!({"replayed": 3, "mode": "exact", "released": 0, "difference": null}),
        "{answer}"
    );
    assert_eq!(
        rig.windows.load(Ordering::SeqCst),
        1,
        "the window action ran"
    );
    let inputs: Vec<Value> = sent(&rig)
        .into_iter()
        .map(|(_, args)| args["value"].clone())
        .collect();
    assert_eq!(inputs, vec![json!(true), json!(false)]);
    let mut changed = same.clone();
    changed[1].value = json!({"button": 4, "on": false});
    let expect = write_expected(&dir, "changed.jsonl", &changed);
    let api = api_over(&dir, true, false);
    rig_on(&api, None);
    let answer = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "expect": expect})),
    );
    assert_eq!(
        answer["result"]["difference"],
        json!({
            "t_ms": 30,
            "output": "vjoy 1",
            "expected": {"button": 4, "on": false},
            "got": {"button": 3, "on": false},
        }),
        "{answer}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Outside test mode (confirm, a Run going) a replay stopped mid-way (the Run stopped: the
/// fourth `input.simulate` is `not_ready`) lets go of every button and hat it left pressed
/// and answers the error with how far it got; an axis is not held.
#[test]
fn a_replay_stopped_mid_way_releases_every_held_input() {
    let dir = folder("stopped");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(false),
            input(0, "button 1", 1.0),
            input(1, "hat 1", 90.0),
            input(2, "axis 1", 0.5),
            input(3, "button 2", 1.0),
            input(4, "button 1", 0.0),
        ],
    );
    let api = api_over(&dir, false, true);
    let rig = rig_on(&api, Some(4));
    let answer = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    assert_eq!(answer["code"], json!("not_ready"), "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(text.contains("after 3 of 5"), "{text}");
    assert!(text.contains("2 held input(s) were let go"), "{text}");
    let after: Vec<Value> = sent(&rig)[4..]
        .iter()
        .map(|(_, args)| args.clone())
        .collect();
    assert_eq!(
        after,
        vec![
            json!({"device": "{STICK}", "kind": "button", "id": 1, "value": false}),
            json!({"device": "{STICK}", "kind": "hat", "id": 1, "value": [0, 0]}),
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A recorded east hat (90 degrees) replays as east, and an extended key (`0x11C`) replays as
/// scan code 0x1C with `extended` true; on the old code east replayed centred and the key
/// went out as scan code 0x11C. Compiles on the old code.
#[test]
fn a_replayed_hat_is_in_degrees_and_an_extended_key_is_split() {
    let dir = folder("units");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(false),
            input(0, "hat 1", 90.0),
            input(1, "key 284", 1.0),
        ],
    );
    let api = api_over(&dir, false, true);
    let rig = rig_on(&api, None);
    let _ = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    let all = sent(&rig);
    assert_eq!(all[0].1["value"], json!([1, 0]), "{all:?}");
    assert_eq!(all[1].1["id"], json!(0x1C), "{all:?}");
    assert_eq!(all[1].1["extended"], json!(true), "{all:?}");
    let _ = fs::remove_dir_all(&dir);
}

/// Outside test mode only the input events replay, through `input.simulate`: a recorded
/// control call is not run, and a button left pressed at the end is let go (`released`).
#[test]
fn outside_test_mode_only_inputs_replay_and_the_end_lets_go() {
    let dir = folder("inputs");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(false),
            input(0, "button 5", 1.0),
            Entry::Call {
                t_ms: 1,
                caller: "gremlin-ctl".into(),
                call: "run.stop".into(),
                args: json!({}),
                ms: 1.0,
                result: "ok".into(),
            },
        ],
    );
    let api = api_over(&dir, false, true);
    let rig = rig_on(&api, None);
    let answer = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    assert_eq!(
        answer["result"],
        json!({"replayed": 1, "mode": "inputs", "released": 1, "difference": null}),
        "{answer}"
    );
    assert_eq!(
        rig.stops.load(Ordering::SeqCst),
        0,
        "the call was not replayed"
    );
    let calls: Vec<String> = sent(&rig).into_iter().map(|(call, _)| call).collect();
    assert_eq!(calls, vec!["input.simulate", "input.simulate"]);
    assert_eq!(sent(&rig)[1].1["value"], json!(false));
    let _ = fs::remove_dir_all(&dir);
}
