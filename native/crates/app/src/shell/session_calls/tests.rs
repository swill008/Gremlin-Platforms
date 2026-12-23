// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: `session.record` and `session.replay` through the control API. Each test fails on
//! the old code: neither call existed (`unknown_call`; this file and `session_calls` did not
//! compile there). The replay runs over a fake rig registered on the same API (the calls it
//! uses: `test.send_input`, `test.read_outputs`, `input.simulate`, a window call), so what
//! it sends and lets go is seen call by call. A replay outside test mode runs in the
//! background (answer 8 a), so those tests read its end through `{status: true}`.

use super::*;

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::sync::lock;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gp-session-calls-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn api_over(dir: &Path, test_mode: bool, run: bool) -> Arc<ControlApi> {
    api_on(Arc::new(SystemClock), dir, test_mode, run)
}

fn api_on(clock: Arc<dyn Clock>, dir: &Path, test_mode: bool, run: bool) -> Arc<ControlApi> {
    let api = ControlApi::new(clock, || true, "test");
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
    /// How many more `test.step_clock` calls write axis 2 at rest, as a Run settling after
    /// its start does.
    settle: AtomicUsize,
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
                if matches!(args["kind"].as_str(), Some("axis" | "button")) {
                    lock(&rig.changes).push(
                        json!({"kind": args["kind"], "id": args["id"], "value": args["value"]}),
                    );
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
                let mut device = state_after(&changes);
                device["changes"] = json!(changes[from..].to_vec());
                Ok(json!({
                    "vjoy": {"1": device},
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
                        "The profile isn't running. Start the profile, then try again.",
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
            "test.step_clock",
            spec(&["ms"]),
            Arc::new(move |_| {
                let settling = rig
                    .settle
                    .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                    .is_ok();
                if settling {
                    lock(&rig.changes).push(json!({"kind": "axis", "id": 2, "value": 0.0}));
                }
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

/// vJoy 1's state as `test.read_outputs` lists it after `changes`: axes 1 and 2 start at
/// rest (0.0), the pressed buttons by number, no hats.
fn state_after(changes: &[Value]) -> Value {
    let mut axes = json!({"1": 0.0, "2": 0.0});
    let mut pressed = BTreeSet::new();
    for change in changes {
        let id = change["id"].as_u64().unwrap();
        match change["kind"].as_str() {
            Some("axis") => axes[id.to_string()] = change["value"].clone(),
            Some("button") if change["value"] == json!(true) => {
                pressed.insert(id);
            }
            _ => {
                pressed.remove(&id);
            }
        }
    }
    json!({"axes": axes, "buttons": pressed.into_iter().collect::<Vec<_>>(), "hats": {}})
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

fn status(api: &ControlApi) -> Value {
    let answer = api.dispatch("session.replay", Some(&json!({"status": true})));
    assert_eq!(answer["ok"], json!(true), "{answer}");
    answer["result"].clone()
}

/// The background replay's status once `done` holds for it, within 10 s of real time.
fn status_when(api: &ControlApi, done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..1000 {
        let now = status(api);
        if done(&now) {
            return now;
        }
        SystemClock.sleep(Duration::from_millis(10));
    }
    panic!("the replay's status never got there: {}", status(api));
}

/// The background replay's status once it has ended.
fn ended(api: &ControlApi) -> Value {
    status_when(api, |s| s["running"] == json!(false))
}

/// Starts a replay outside test mode; it answers at once that it runs.
fn start_replay(api: &ControlApi, file: &str) -> Value {
    let answer = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    assert_eq!(answer["result"]["running"], json!(true), "{answer}");
    answer["result"].clone()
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
            t_ms: 0,
            output: "vjoy 1".into(),
            value: json!({"kind": "button", "id": 3, "value": true}),
        },
        Output {
            t_ms: 20,
            output: "vjoy 1".into(),
            value: json!({"kind": "button", "id": 3, "value": false}),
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
        json!({
            "replayed": 3,
            "mode": "exact",
            "released": 0,
            "difference": null,
            "expect": "compared",
            "tolerance_ms": 10,
        }),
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
    changed[1].value = json!({"kind": "button", "id": 4, "value": false});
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
            "t_ms": 20,
            "output": "vjoy 1",
            "expected": {"kind": "button", "id": 4, "value": false},
            "got": {"kind": "button", "id": 3, "value": false},
        }),
        "{answer}"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A test-mode recording holds each press twice: the input entry the Run's input tap wrote and
/// the `test.send_input` (or `input.simulate`) call that made it. The exact replay presses it
/// once, from the input entry; a recorded call that delivers no input entry (a mouse button)
/// and the other calls still replay. Fails on the old code: every recorded call replayed too,
/// so each press and let-go was sent twice.
#[test]
fn an_exact_replay_sends_each_recorded_input_once() {
    let dir = folder("once");
    let call = |t_ms: u64, call: &str, args: Value| Entry::Call {
        t_ms,
        caller: "unknown".into(),
        call: call.into(),
        args,
        ms: 0.1,
        result: "ok".into(),
    };
    let button = |on: bool| json!({"device": "Test Stick", "kind": "button", "id": 3, "value": on});
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(0, "button 3", 1.0),
            call(0, "test.send_input", button(true)),
            input(1, "button 3", 0.0),
            call(
                1,
                "input.simulate",
                json!({"device": "Test Stick", "kind": "button", "id": 3, "value": false}),
            ),
            call(
                2,
                "test.send_input",
                json!({"kind": "mouse", "id": 1, "value": true}),
            ),
            call(3, "window.open", json!({"id": "tools.options"})),
        ],
    );
    let api = api_over(&dir, true, false);
    let rig = rig_on(&api, None);
    let answer = api.dispatch("session.replay", Some(&json!({"path": file})));
    assert_eq!(answer["result"]["replayed"], json!(4), "{answer}");
    let got: Vec<(String, Value, Value)> = sent(&rig)
        .into_iter()
        .map(|(name, args)| (name, args["kind"].clone(), args["value"].clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("test.send_input".to_owned(), json!("button"), json!(true)),
            ("test.send_input".to_owned(), json!("button"), json!(false)),
            ("test.send_input".to_owned(), json!("mouse"), json!(true)),
        ]
    );
    assert_eq!(
        rig.windows.load(Ordering::SeqCst),
        1,
        "the window action ran"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// Outside test mode (confirm, a Run going) a replay stopped mid-way (the Run stopped: the
/// fourth `input.simulate` is `not_ready`) lets go of every button and hat it left pressed,
/// and its status gives the error with how far it got; an axis is not held.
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
    start_replay(&api, &file);
    let end = ended(&api);
    assert_eq!(end["error"]["code"], json!("not_ready"), "{end}");
    assert_eq!(end["released"], json!(2), "{end}");
    let text = end["error"]["text"].as_str().unwrap();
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
/// went out as scan code 0x11C. Compiles on the old code. In test mode, the one mode that
/// replays keys (outside it `input.simulate` takes sticks only, so the key was skipped and
/// this test could not pass there).
#[test]
fn a_replayed_hat_is_in_degrees_and_an_extended_key_is_split() {
    let dir = folder("units");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(0, "hat 1", 90.0),
            input(1, "key 284", 1.0),
        ],
    );
    let api = api_over(&dir, true, false);
    let rig = rig_on(&api, None);
    let answer = api.dispatch("session.replay", Some(&json!({"path": file})));
    assert_eq!(answer["result"]["replayed"], json!(2), "{answer}");
    let all = sent(&rig);
    assert_eq!(all[0].1["value"], json!([1, 0]), "{all:?}");
    assert_eq!(all[1].1["id"], json!(0x1C), "{all:?}");
    assert_eq!(all[1].1["extended"], json!(true), "{all:?}");
    let _ = fs::remove_dir_all(&dir);
}

/// Outside test mode only the input events replay, through `input.simulate`: a recorded
/// control call is not run, and a button left pressed at the end is let go (`released`, in
/// the status once the background replay has ended).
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
    start_replay(&api, &file);
    assert_eq!(
        ended(&api),
        json!({
            "running": false,
            "path": file,
            "mode": "inputs",
            "replayed": 1,
            "total": 1,
            "released": 1,
            "error": null,
        })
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

/// Answer 7 a: an expectation file that does not exist yet is written from the replay's
/// outputs (JSON lines of {t_ms, output, value}, the times counted from the first replayed
/// input); the next replay compares with it. Fails on the old code: a missing expectation
/// file was `bad_args` (it could not be read).
#[test]
fn a_missing_expectation_file_is_written_then_compared() {
    let dir = folder("expect-write");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(10, "button 3", 1.0),
            input(30, "button 3", 0.0),
        ],
    );
    let expect = dir.join("expect.jsonl");
    let api = api_over(&dir, true, false);
    rig_on(&api, None);
    let args = json!({"path": file, "expect": expect.display().to_string()});
    let first = api.dispatch("session.replay", Some(&args));
    assert_eq!(first["result"]["expect"], json!("written"), "{first}");
    assert_eq!(first["result"]["difference"], json!(null), "{first}");
    assert_eq!(first["result"]["tolerance_ms"], json!(null), "{first}");
    let lines: Vec<Output> = fs::read_to_string(&expect)
        .unwrap()
        .lines()
        .map(|line| session_file::parse_output_line(line).unwrap())
        .collect();
    assert_eq!(
        lines,
        vec![
            Output {
                t_ms: 0,
                output: "vjoy 1".into(),
                value: json!({"kind": "button", "id": 3, "value": true}),
            },
            Output {
                t_ms: 20,
                output: "vjoy 1".into(),
                value: json!({"kind": "button", "id": 3, "value": false}),
            },
        ]
    );
    let api = api_over(&dir, true, false);
    rig_on(&api, None);
    let again = api.dispatch("session.replay", Some(&args));
    assert_eq!(again["result"]["expect"], json!("compared"), "{again}");
    assert_eq!(again["result"]["difference"], json!(null), "{again}");
    let nowhere = dir.join("no-such-folder").join("expect.jsonl");
    let bad = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "expect": nowhere.display().to_string()})),
    );
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    let _ = fs::remove_dir_all(&dir);
}

/// Answer 8 a: outside test mode the replay runs in the background. The call answers at once
/// although the recording's second input is a minute later, the one-call lock is free
/// meanwhile, a second replay is `busy`, and `{status: true}` follows it to the end. Fails on
/// the old code: the replay ran inside the call, and a gap past the 30 s call limit answered
/// `timeout` after letting go of the first press.
#[test]
fn a_replay_outside_test_mode_answers_at_once_and_status_follows_it() {
    let dir = folder("background");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(false),
            input(0, "button 1", 1.0),
            input(60_000, "button 1", 0.0),
        ],
    );
    let clock = Arc::new(VirtualClock::starting_now());
    let api = api_on(Arc::clone(&clock) as Arc<dyn Clock>, &dir, false, true);
    let rig = rig_on(&api, None);
    assert_eq!(status(&api)["running"], json!(false), "none yet");
    let started = start_replay(&api, &file);
    assert_eq!(started["total"], json!(2), "{started}");
    let pressed = status_when(&api, |s| s["replayed"] == json!(1));
    assert_eq!(pressed["running"], json!(true), "{pressed}");
    assert_eq!(
        api.dispatch("hello", None)["ok"],
        json!(true),
        "the lock is free"
    );
    let second = api.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true})),
    );
    assert_eq!(second["code"], json!("busy"), "{second}");
    let mut waited = 0;
    while clock.sleeping() == 0 {
        assert!(waited < 1000, "the replay never waited on the API's clock");
        SystemClock.sleep(Duration::from_millis(10));
        waited += 1;
    }
    let _ = clock.step(Duration::from_secs(60));
    let end = ended(&api);
    assert_eq!(end["replayed"], json!(2), "{end}");
    assert_eq!(
        end["released"],
        json!(0),
        "the recording let go itself: {end}"
    );
    assert_eq!(end["error"], json!(null), "{end}");
    let values: Vec<Value> = sent(&rig)
        .into_iter()
        .map(|(_, a)| a["value"].clone())
        .collect();
    assert_eq!(values, vec![json!(true), json!(false)]);
    let _ = fs::remove_dir_all(&dir);
}

/// `{status: true}` only reads: `wait.until` may poll it, and with any other argument it is
/// `bad_args` (so a poll never starts a replay). Fails on the old code: `status` was not an
/// argument (`bad_args`) and `session.replay` was no read in any form.
#[test]
fn the_replay_status_is_a_read_that_takes_no_other_argument() {
    let dir = folder("status");
    let api = api_over(&dir, false, true);
    let rig = rig_on(&api, None);
    assert!(!api.is_read("session.replay"), "a replay writes");
    assert!(api.reads_with("session.replay", Some(&json!({"status": true}))));
    assert!(!api.reads_with("session.replay", Some(&json!({"path": "x"}))));
    let mixed = api.dispatch(
        "session.replay",
        Some(&json!({"status": true, "path": "x", "confirm": true})),
    );
    assert_eq!(mixed["code"], json!("bad_args"), "{mixed}");
    let none = api.dispatch("session.replay", Some(&json!({"confirm": true})));
    assert_eq!(none["code"], json!("bad_args"), "{none}");
    assert!(sent(&rig).is_empty(), "nothing was pressed");
    let _ = fs::remove_dir_all(&dir);
}

/// A recording made after a Run start: a clock step, then a press and a let-go.
fn settle_session(dir: &Path) -> String {
    write_session(
        dir,
        "s.jsonl",
        &[
            header(true),
            Entry::Call {
                t_ms: 0,
                caller: "gremlin-ctl".into(),
                call: "test.step_clock".into(),
                args: json!({"ms": 20}),
                ms: 0.1,
                result: "ok".into(),
            },
            input(20, "button 3", 1.0),
            input(60, "button 3", 0.0),
        ],
    )
}

/// To-do 245: the expectation file written by one replay matches a second replay of the same
/// recording made at another time after the Run start. The first replay's Run still settles
/// (its clock step writes axis 2 at rest, before the first input), the second's has settled;
/// that write is left out, and the file's times count from the first input. Fails on the old
/// code: the file held the settle write, its times were the recording's, and the second
/// replay differed at the settle write.
#[test]
fn an_expectation_leaves_out_the_runs_settle_writes_before_the_first_input() {
    let dir = folder("settle");
    let file = settle_session(&dir);
    let expect = dir.join("expect.jsonl");
    let args = json!({"path": file, "expect": expect.display().to_string()});
    let api = api_over(&dir, true, false);
    let rig = rig_on(&api, None);
    rig.settle.store(1, Ordering::SeqCst);
    let first = api.dispatch("session.replay", Some(&args));
    assert_eq!(first["result"]["expect"], json!("written"), "{first}");
    assert_eq!(
        lock(&rig.changes).first(),
        Some(&json!({"kind": "axis", "id": 2, "value": 0.0})),
        "the first Run was settling"
    );
    let lines: Vec<Output> = fs::read_to_string(&expect)
        .unwrap()
        .lines()
        .map(|line| session_file::parse_output_line(line).unwrap())
        .collect();
    assert_eq!(
        lines,
        vec![
            Output {
                t_ms: 0,
                output: "vjoy 1".into(),
                value: json!({"kind": "button", "id": 3, "value": true}),
            },
            Output {
                t_ms: 40,
                output: "vjoy 1".into(),
                value: json!({"kind": "button", "id": 3, "value": false}),
            },
        ]
    );
    let api = api_over(&dir, true, false);
    rig_on(&api, None);
    let again = api.dispatch("session.replay", Some(&args));
    assert_eq!(again["result"]["expect"], json!("compared"), "{again}");
    assert_eq!(again["result"]["difference"], json!(null), "{again}");
    assert_eq!(again["result"]["tolerance_ms"], json!(10), "{again}");
    let _ = fs::remove_dir_all(&dir);
}

/// To-do 245: an output 7 ms later than expected matches with the default tolerance (the
/// answer says 10) and is the difference with `tolerance_ms` 0 (the answer gives both times);
/// `tolerance_ms` without `expect`, or outside test mode, is `bad_args`. Fails on the old
/// code: `tolerance_ms` was an unknown argument (`bad_args`), and the exact compare differed.
#[test]
fn an_output_7_ms_late_matches_by_default_and_differs_with_tolerance_0() {
    let dir = folder("tolerance");
    let file = settle_session(&dir);
    let press = json!({"kind": "button", "id": 3, "value": true});
    let release = json!({"kind": "button", "id": 3, "value": false});
    let expected = vec![
        Output {
            t_ms: 0,
            output: "vjoy 1".into(),
            value: press,
        },
        Output {
            t_ms: 33,
            output: "vjoy 1".into(),
            value: release.clone(),
        },
    ];
    let expect = write_expected(&dir, "late.jsonl", &expected);
    let replay = |extra: Value| {
        let api = api_over(&dir, true, false);
        rig_on(&api, None);
        let mut args = json!({"path": file, "expect": expect});
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        api.dispatch("session.replay", Some(&args))
    };
    let default = replay(json!({}));
    assert_eq!(default["result"]["difference"], json!(null), "{default}");
    assert_eq!(default["result"]["tolerance_ms"], json!(10), "{default}");
    let strict = replay(json!({"tolerance_ms": 0}));
    assert_eq!(strict["result"]["tolerance_ms"], json!(0), "{strict}");
    assert_eq!(
        strict["result"]["difference"],
        json!({
            "t_ms": 33,
            "output": "vjoy 1",
            "expected": release,
            "got": release,
            "got_t_ms": 40,
        }),
        "{strict}"
    );
    for args in [
        json!({"path": file, "tolerance_ms": 10}),
        json!({"path": file, "expect": expect, "tolerance_ms": -1}),
    ] {
        let api = api_over(&dir, true, false);
        rig_on(&api, None);
        let bad = api.dispatch("session.replay", Some(&args));
        assert_eq!(bad["code"], json!("bad_args"), "{args}: {bad}");
    }
    let outside = api_over(&dir, false, true);
    let rig = rig_on(&outside, None);
    let bad = outside.dispatch(
        "session.replay",
        Some(&json!({"path": file, "confirm": true, "tolerance_ms": 10})),
    );
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    assert!(sent(&rig).is_empty(), "nothing was pressed");
    let _ = fs::remove_dir_all(&dir);
}

/// To-do 245: after the first input, a changed value fails at any tolerance, and so do a
/// missing and an extra output. Fails on the old code: `tolerance_ms` was an unknown argument
/// (`bad_args`, no difference answered).
#[test]
fn a_changed_missing_or_extra_output_after_the_first_input_differs() {
    let dir = folder("differs");
    let file = settle_session(&dir);
    let at = |t_ms: u64, on: bool| Output {
        t_ms,
        output: "vjoy 1".into(),
        value: json!({"kind": "button", "id": 3, "value": on}),
    };
    let (press, release) = (
        json!({"kind": "button", "id": 3, "value": true}),
        json!({"kind": "button", "id": 3, "value": false}),
    );
    let cases = [
        (
            "changed",
            vec![at(0, true), at(40, true)],
            press.clone(),
            release.clone(),
        ),
        ("missing", vec![at(0, true)], json!(null), release),
        (
            "extra",
            vec![at(0, true), at(40, false), at(40, true)],
            press,
            json!(null),
        ),
    ];
    for (name, expected, want, got) in cases {
        let expect = write_expected(&dir, &format!("{name}.jsonl"), &expected);
        let api = api_over(&dir, true, false);
        rig_on(&api, None);
        let answer = api.dispatch(
            "session.replay",
            Some(&json!({"path": file, "expect": expect, "tolerance_ms": 1_000_000})),
        );
        assert_eq!(
            answer["result"]["difference"]["t_ms"],
            json!(40),
            "{name}: {answer}"
        );
        assert_eq!(
            answer["result"]["difference"]["expected"], want,
            "{name}: {answer}"
        );
        assert_eq!(
            answer["result"]["difference"]["got"], got,
            "{name}: {answer}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

fn step_call(t_ms: u64, ms: u64) -> Entry {
    Entry::Call {
        t_ms,
        caller: "gremlin-ctl".into(),
        call: "test.step_clock".into(),
        args: json!({"ms": ms}),
        ms: 0.1,
        result: "ok".into(),
    }
}

fn lines_of(path: &Path) -> Vec<Output> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| session_file::parse_output_line(line).unwrap())
        .collect()
}

fn vjoy(t_ms: u64, change: Value) -> Output {
    Output {
        t_ms,
        output: "vjoy 1".into(),
        value: change,
    }
}

fn button_3(on: bool) -> Value {
    json!({"kind": "button", "id": 3, "value": on})
}

/// To-do 245, the night test's pattern (audit section 4, defect 2): 2 taps with clock steps
/// of 80 and 120 ms. The first replay's Run still settles, so each step writes axis 2 at rest
/// (0.0, the value it has) between the presses; the next replays settle less or not at all.
/// Only value changes are compared, so the file holds the 4 button changes and every replay
/// matches it. Fails on the old code: the file held the 4 settle writes after the first input
/// (B a B a B a B a), and the replay without them differed at the first one (t_ms 0, expected
/// the axis write, got the let-go).
#[test]
fn the_runs_settle_writes_between_the_inputs_are_no_change_and_every_replay_matches() {
    let dir = folder("settle-between");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(0, "button 3", 1.0),
            step_call(0, 80),
            input(80, "button 3", 0.0),
            step_call(80, 120),
            input(200, "button 3", 1.0),
            step_call(200, 80),
            input(280, "button 3", 0.0),
            step_call(280, 120),
        ],
    );
    let expect = dir.join("expect.jsonl");
    let args = json!({"path": file, "expect": expect.display().to_string()});
    let replay = |settle: usize| {
        let api = api_over(&dir, true, false);
        let rig = rig_on(&api, None);
        rig.settle.store(settle, Ordering::SeqCst);
        let answer = api.dispatch("session.replay", Some(&args));
        let settled = lock(&rig.changes)
            .iter()
            .filter(|c| c["kind"] == json!("axis"))
            .count();
        (answer, settled)
    };
    let (first, settled) = replay(100);
    assert_eq!(first["result"]["expect"], json!("written"), "{first}");
    assert_eq!(settled, 4, "the first Run settled at every step");
    assert_eq!(
        lines_of(&expect),
        vec![
            vjoy(0, button_3(true)),
            vjoy(80, button_3(false)),
            vjoy(200, button_3(true)),
            vjoy(280, button_3(false)),
        ]
    );
    for settle in [0, 2, 100] {
        let (again, _) = replay(settle);
        assert_eq!(again["result"]["expect"], json!("compared"), "{again}");
        assert_eq!(
            again["result"]["difference"],
            json!(null),
            "{settle} settle writes: {again}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

/// To-do 245: among the settle writes, a real value change still counts. Axis 1 moved to 0.5
/// is a change, the same 0.5 written again is not (left out of the file), and the button's
/// press and let-go are changes; an expectation missing the let-go, holding the repeated axis
/// write, or giving the axis another value differs, at any tolerance. Fails on the old code:
/// the file held the repeated axis write and the settle writes.
#[test]
fn a_real_change_missing_extra_or_different_still_differs_among_the_settle_writes() {
    let dir = folder("settle-changes");
    let file = write_session(
        &dir,
        "s.jsonl",
        &[
            header(true),
            input(0, "axis 1", 0.5),
            step_call(0, 50),
            input(50, "button 3", 1.0),
            step_call(50, 50),
            input(100, "axis 1", 0.5),
            step_call(100, 50),
            input(150, "button 3", 0.0),
        ],
    );
    let axis = |value: f64| json!({"kind": "axis", "id": 1, "value": value});
    let replay = |expect: &str, settle: usize| {
        let api = api_over(&dir, true, false);
        let rig = rig_on(&api, None);
        rig.settle.store(settle, Ordering::SeqCst);
        api.dispatch(
            "session.replay",
            Some(&json!({"path": file, "expect": expect, "tolerance_ms": 1_000_000})),
        )
    };
    let written = dir.join("written.jsonl").display().to_string();
    let first = replay(&written, 100);
    assert_eq!(first["result"]["expect"], json!("written"), "{first}");
    let same = vec![
        vjoy(0, axis(0.5)),
        vjoy(50, button_3(true)),
        vjoy(150, button_3(false)),
    ];
    assert_eq!(lines_of(Path::new(&written)), same);
    let cases = [
        (
            "missing",
            same[..2].to_vec(),
            json!({"t_ms": 150, "output": "vjoy 1", "expected": null, "got": button_3(false)}),
        ),
        (
            "extra",
            vec![
                same[0].clone(),
                same[1].clone(),
                vjoy(100, axis(0.5)),
                same[2].clone(),
            ],
            json!({"t_ms": 100, "output": "vjoy 1", "expected": axis(0.5), "got": button_3(false)}),
        ),
        (
            "different",
            vec![vjoy(0, axis(0.25)), same[1].clone(), same[2].clone()],
            json!({"t_ms": 0, "output": "vjoy 1", "expected": axis(0.25), "got": axis(0.5)}),
        ),
    ];
    for (name, expected, difference) in cases {
        let expect = write_expected(&dir, &format!("{name}.jsonl"), &expected);
        for settle in [0, 100] {
            let answer = replay(&expect, settle);
            assert_eq!(
                answer["result"]["difference"], difference,
                "{name}, {settle} settle writes: {answer}"
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}
