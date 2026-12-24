// SPDX-License-Identifier: GPL-3.0-only

//! The control API: answers against the saved golden, the off switch, log line, panics and waits.

use super::*;
use crate::clock::{Clock, SystemClock, VirtualClock};
use serde_json::json;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/control_answers.json");

fn s(v: &str) -> Value {
    Value::String(v.to_string())
}

/// The test calls the saved answers register, with the same declarations.
fn build(on: Arc<Mutex<bool>>, version: &str) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), move || *lock(&on), version);
    let echo: Handler = Arc::new(|args| Ok(json!({ "args": args })));
    api.register(
        "t.echo",
        CallSpec::new("Echoes its checked arguments.")
            .arg("s", Arg::new(ArgType::Str).required().help("Some text."))
            .arg(
                "e",
                Arg::new(ArgType::Str)
                    .help("Text that may be empty.")
                    .allow_empty(),
            )
            .arg(
                "n",
                Arg::new(ArgType::Int).help("A count.").min(1.0).max(10.0),
            )
            .arg(
                "f",
                Arg::new(ArgType::Float).help("A ratio.").min(0.5).max(2.5),
            )
            .arg("lo", Arg::new(ArgType::Int).help("At least.").min(3.0))
            .arg("hi", Arg::new(ArgType::Float).help("At most.").max(7.5))
            .arg("b", Arg::new(ArgType::Bool).help("A flag."))
            .arg("o", Arg::new(ArgType::Object).help("An object."))
            .arg("l", Arg::new(ArgType::List).help("A list."))
            .arg("a", Arg::new(ArgType::Any).help("Anything."))
            .arg(
                "c",
                Arg::new(ArgType::Str)
                    .help("A choice.")
                    .choices(vec![s("x"), s("y")]),
            ),
        echo.clone(),
    );
    api.register(
        "t.noargs",
        CallSpec::new("Takes nothing."),
        Arc::new(|_| Ok(json!([1, 2, "three"]))),
    );
    api.register(
        "t.fail",
        CallSpec::new("Always fails with {code}.")
            .arg("code", Arg::new(ArgType::Str).help("The error code.")),
        Arc::new(|args| {
            let code = args.get("code").and_then(Value::as_str).unwrap_or("failed");
            Err(CallError::new("it broke", Code::from_text(code)))
        }),
    );
    api.register(
        "t.text",
        CallSpec::new("Plain text."),
        Arc::new(|_| Ok(s("plain"))),
    );
    api.register(
        "t.req",
        CallSpec::new("Two required arguments.")
            .arg("a", Arg::new(ArgType::Int).required())
            .arg("b", Arg::new(ArgType::Str).required()),
        echo,
    );
    api
}

/// Equal JSON, numbers by value (`1` and `1.0` are the same here).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// The log lines a request gives (none when it is not a call).
fn log_of(request: &Value, reply: &Value) -> Vec<Value> {
    let call = request.get("call").and_then(Value::as_str);
    match call {
        Some(call) if request.is_object() => {
            let args = request.get("args").cloned().unwrap_or(Value::Null);
            let args = if args.is_null() { json!({}) } else { args };
            log_line(call, &args, reply)
                .map(Value::String)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The golden's Python log lines as the program writes them since 13 S8 took the safe list
/// (setting 32 a): the argument values of a call off the list (every test call here) left
/// out, their names kept; the rest of the line as Python wrote it.
fn without_values(request: Option<&Value>, python: &Value) -> Value {
    let Value::Array(lines) = python else {
        return python.clone();
    };
    let call = request.and_then(|r| r.get("call")).and_then(Value::as_str);
    let (Some(call), Some(request)) = (call, request.filter(|r| r.is_object())) else {
        return python.clone();
    };
    assert!(!crate::control_safe::values_shown(call), "{call}");
    let args = request.get("args").cloned().unwrap_or(Value::Null);
    let args = if args.is_null() { json!({}) } else { args };
    let before = format!("API: {call}{}", short(&args));
    let lines = lines.iter().map(|line| {
        let text = line.as_str().unwrap_or("");
        match text.strip_prefix(&before) {
            Some(rest) => s(&format!("API: {call}{}{rest}", names_text(&args))),
            None => line.clone(),
        }
    });
    Value::Array(lines.collect())
}

#[test]
fn answers_match_the_python_golden() {
    let gold: Value = serde_json::from_str(GOLDEN).unwrap();
    let on = Arc::new(Mutex::new(true));
    let api = build(on.clone(), gold["program_version"].as_str().unwrap());
    assert_eq!(gold["protocol_version"], json!(PROTOCOL_VERSION));
    assert_eq!(gold["max_request_bytes"], json!(MAX_REQUEST_BYTES));
    assert_eq!(gold["off_text"], s(OFF_TEXT));
    assert!(same(&gold["calls"], &api.calls_list()), "help list differs");
    let cases = gold["cases"].as_array().unwrap();
    assert!(cases.len() > 60);
    for case in cases {
        *lock(&on) = case["switch"].as_bool().unwrap();
        let kind = case["kind"].as_str().unwrap();
        let (answer, log, request) = if kind == "request" {
            let reply = api.handle_request(&case["request"]);
            let log = log_of(&case["request"], &reply);
            (reply, log, Some(case["request"].clone()))
        } else {
            let data: Vec<u8> = match kind {
                "bytes" => case["text"].as_str().unwrap().as_bytes().to_vec(),
                "bytes_hex" => hex::decode(case["hex"].as_str().unwrap()).unwrap(),
                _ => {
                    let size = case["size"].as_u64().unwrap() as usize;
                    let mut data = vec![b' '; size - 20];
                    data.extend_from_slice(br#"{"call": "t.text"}  "#);
                    data.truncate(size);
                    data
                }
            };
            let reply: Value = serde_json::from_slice(&api.handle_bytes(&data)).unwrap();
            let parsed = serde_json::from_slice::<Value>(&data).ok();
            // The log line of a request that got as far as a call.
            let log = match kind {
                "bytes" => parsed
                    .as_ref()
                    .map(|r| log_of(r, &reply))
                    .unwrap_or_default(),
                "bytes_size" if data.len() > MAX_REQUEST_BYTES => {
                    vec![s("API: a request over 1 MB was refused")]
                }
                "bytes_size" => vec![s("API: t.text -> ok")],
                _ => Vec::new(),
            };
            (reply, log, parsed.filter(|_| kind == "bytes"))
        };
        assert!(
            same(&case["answer"], &answer),
            "answer differs for {case}: got {answer}"
        );
        let expected = without_values(request.as_ref(), &case["log"]);
        assert_eq!(expected, Value::Array(log), "log differs for {case}");
    }
}

#[test]
fn an_off_switch_refuses_everything() {
    let api = build(Arc::new(Mutex::new(false)), "v");
    let reply = api.dispatch("hello", None);
    assert_eq!(reply["code"], "refused");
    assert_eq!(reply["error"], OFF_TEXT);
}

#[test]
fn the_log_line_has_the_python_form() {
    assert_eq!(
        log_line("state", &json!({}), &json!({"ok": true})).unwrap(),
        "API: state -> ok"
    );
    assert_eq!(log_line("hello", &json!({}), &json!({"ok": true})), None);
    // A call on the safe list keeps its values, in Python's form, cut at 120 characters.
    let long = json!({"id": "y".repeat(200)});
    let line = log_line("window.open", &long, &json!({"ok": true})).unwrap();
    assert!(line.ends_with("... -> ok"));
    assert_eq!(
        line.chars().count(),
        "API: window.open ".len() + 120 + " -> ok".len()
    );
    let args = json!({"id": [1, 2.5, "\u{e9}"], "wait": null});
    assert_eq!(
        log_line("window.open", &args, &json!({"ok": false, "error": "no"})).unwrap(),
        "API: window.open {\"id\": [1, 2.5, \"\u{e9}\"], \"wait\": null} -> error: no"
    );
}

// Fails on the old code (13 S8, setting 32 a): every call's argument values went to
// system.log (and so into every Save Diagnostics zip), `window.type`'s text and paths too.
#[test]
fn the_log_line_names_only_the_arguments_of_a_call_off_the_safe_list() {
    let ok = json!({"ok": true});
    let typed = json!({"window": "Main", "text": "my secret"});
    assert_eq!(
        log_line("window.type", &typed, &ok).unwrap(),
        "API: window.type {window, text} -> ok"
    );
    let path = json!({"path": "C:\\Users\\someone\\p.xml"});
    assert_eq!(
        log_line("profile.load", &path, &json!({"ok": false, "error": "no"})).unwrap(),
        "API: profile.load {path} -> error: no"
    );
    assert_eq!(
        log_line("window.open", &json!({"id": "tools.options"}), &ok).unwrap(),
        "API: window.open {\"id\": \"tools.options\"} -> ok"
    );
    // A name the call doesn't take is written by name only, also on a safe call.
    assert_eq!(
        log_line("window.open", &json!({"zz": "typed"}), &ok).unwrap(),
        "API: window.open {\"zz\": null} -> ok"
    );
    assert_eq!(
        log_line("window.type", &json!("typed"), &ok).unwrap(),
        "API: window.type -> ok"
    );
}

#[test]
fn a_panicking_handler_answers_failed() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.register(
        "t.panic",
        CallSpec::new("Panics."),
        Arc::new(|_| panic!("kaboom")),
    );
    let reply = api.dispatch("t.panic", None);
    assert_eq!(reply["code"], "failed");
    assert_eq!(reply["error"], "Panic: kaboom");
    // The busy lock was released.
    assert_eq!(api.dispatch("t.text", None)["ok"], true);
}

#[test]
fn a_second_call_waits_then_answers_busy() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    let gate = Arc::new(crate::sync::Event::new());
    let started = Arc::new(crate::sync::Event::new());
    let (g, st) = (gate.clone(), started.clone());
    api.register(
        "t.slow",
        CallSpec::new("Waits."),
        Arc::new(move |_| {
            st.set();
            g.wait_timeout(Duration::from_secs(5));
            Ok(Value::Null)
        }),
    );
    api.register(
        "t.quick",
        CallSpec::new("Quick.").timeout(Duration::from_millis(50)),
        Arc::new(|_| Ok(Value::Null)),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let _first = {
        let api = api.clone();
        crate::threads::start(
            "control test slow call",
            move || {
                let _ = tx.send(api.dispatch("t.slow", None));
            },
            None,
        )
        .unwrap()
    };
    assert!(started.wait_timeout(Duration::from_secs(5)));
    let reply = api.dispatch("t.quick", None);
    assert_eq!(reply["code"], "busy");
    gate.set();
    let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first["ok"], true);
    assert_eq!(api.dispatch("t.quick", None)["ok"], true);
}

#[test]
fn main_thread_calls_use_the_runner_and_time_left_counts_down() {
    let clock = VirtualClock::starting_now();
    let api = ControlApi::new(Arc::new(clock), || true, "v");
    api.set_main_runner(Box::new(|name, handler, args, left| {
        if left.is_zero() {
            return Err(timeout_error(name, Duration::from_secs(10), false));
        }
        handler(&args)
    }));
    let weak = Arc::downgrade(&api);
    api.register(
        "t.left",
        CallSpec::new("Time left.").main_thread(),
        Arc::new(move |_| {
            let left = weak.upgrade().unwrap().time_left(Duration::from_secs(1));
            Ok(json!(left.as_secs_f64()))
        }),
    );
    assert_eq!(api.dispatch("t.left", None)["result"], json!(10.0));
    assert_eq!(
        api.time_left(Duration::from_secs(7)),
        Duration::from_secs(7)
    );
    let err = timeout_error("t.x", Duration::from_secs(10), true);
    assert_eq!(err.text, "t.x took over 10 s; it may still finish.");
    assert_eq!(err.code, Code::Timeout);
    assert_eq!(
        timeout_error("t.x", Duration::from_millis(2500), false).text,
        "t.x took over 2.5 s and wasn't done."
    );
}

/// Runs `call` on its own thread; the answer comes on the receiver.
fn in_background(
    api: &Arc<ControlApi>,
    call: &'static str,
    args: Value,
) -> std::sync::mpsc::Receiver<Value> {
    let (tx, rx) = std::sync::mpsc::channel();
    let api = api.clone();
    let _thread = crate::threads::start(
        "control test background call",
        move || {
            let _ = tx.send(api.dispatch(call, Some(&args)));
        },
        None,
    )
    .unwrap();
    rx
}

fn quick(api: &ControlApi) {
    api.register(
        "t.quick",
        CallSpec::new("Quick.").timeout(Duration::from_millis(50)),
        Arc::new(|_| Ok(json!({"quick": true}))),
    );
}

// Fails on the old code: there `CallSpec::waits` didn't exist and every call held the one
// lock while it waited, so `t.quick` answered `busy` (1a).
#[test]
fn a_waiting_call_lets_other_calls_run() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    quick(&api);
    let gate = Arc::new(crate::sync::Event::new());
    let started = Arc::new(crate::sync::Event::new());
    let (g, st) = (gate.clone(), started.clone());
    api.register(
        "t.wait",
        CallSpec::new("Waits.").waits(),
        Arc::new(move |_| {
            st.set();
            g.wait_timeout(Duration::from_secs(5));
            Ok(json!("waited"))
        }),
    );
    let answer = in_background(&api, "t.wait", json!({}));
    assert!(started.wait_timeout(Duration::from_secs(5)));
    assert_eq!(api.dispatch("t.quick", None)["ok"], true);
    gate.set();
    let first = answer.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first["result"], "waited");
}

// Fails on the old code: `ControlApi::unlocked` didn't exist; a call holding the lock kept
// every other call out for its whole wait.
#[test]
fn a_call_can_let_the_lock_go_while_it_waits() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    quick(&api);
    let gate = Arc::new(crate::sync::Event::new());
    let started = Arc::new(crate::sync::Event::new());
    let (g, st) = (gate.clone(), started.clone());
    let weak = Arc::downgrade(&api);
    api.register(
        "t.held",
        CallSpec::new("Lets the lock go while it waits."),
        Arc::new(move |_| {
            let api = weak.upgrade().unwrap();
            api.unlocked(|| {
                st.set();
                g.wait_timeout(Duration::from_secs(5));
            });
            Ok(json!("done"))
        }),
    );
    let answer = in_background(&api, "t.held", json!({}));
    assert!(started.wait_timeout(Duration::from_secs(5)));
    assert_eq!(api.dispatch("t.quick", None)["ok"], true);
    gate.set();
    assert_eq!(
        answer.recv_timeout(Duration::from_secs(5)).unwrap()["result"],
        "done"
    );
    // The lock came back and went again: the next call runs.
    assert_eq!(api.dispatch("t.quick", None)["ok"], true);
}

fn with_batch(api: &Arc<ControlApi>) {
    let weak = Arc::downgrade(api);
    api.register(
        BATCH_CALL,
        CallSpec::new("Calls in order.")
            .timeout(LONG_TIMEOUT)
            .arg("calls", Arg::new(ArgType::List).required())
            .arg("stop_on_error", Arg::new(ArgType::Bool)),
        Arc::new(move |args| {
            let calls = args["calls"].as_array().cloned().unwrap_or_default();
            let stop = args.get("stop_on_error") == Some(&Value::Bool(true));
            weak.upgrade().unwrap().batch(&calls, stop)
        }),
    );
}

// Fails on the old code: there was no `api.batch`, and a call made from inside a call
// waited for the lock its own thread held (`busy`).
#[test]
fn a_batch_runs_its_calls_in_order_under_one_hold() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    with_batch(&api);
    let order = Arc::new(Mutex::new(Vec::new()));
    let seen = order.clone();
    api.register(
        "t.note",
        CallSpec::new("Notes its n.").arg("n", Arg::new(ArgType::Int).required()),
        Arc::new(move |args| {
            lock(&seen).push(args["n"].as_i64().unwrap());
            Ok(args["n"].clone())
        }),
    );
    let calls = json!([
        {"call": "t.note", "args": {"n": 1}},
        {"call": "t.fail", "args": {"code": "not_found"}},
        {"call": "t.note", "args": {"n": 2}},
        {"call": "no.such"}
    ]);
    let got = api.dispatch(BATCH_CALL, Some(&json!({ "calls": calls })));
    assert_eq!(got["ok"], true, "{got}");
    let results = got["result"]["results"].as_array().unwrap();
    assert_eq!(results.len(), 4);
    assert_eq!(results[0]["result"], 1);
    assert_eq!(results[1]["code"], "not_found");
    assert_eq!(results[2]["result"], 2);
    assert_eq!(results[3]["code"], "unknown_call");
    assert_eq!(got["result"]["failed_at"], 1);
    assert_eq!(*lock(&order), vec![1, 2]);
    // stop_on_error: nothing runs after the first error.
    let got = api.dispatch(
        BATCH_CALL,
        Some(&json!({ "calls": calls, "stop_on_error": true })),
    );
    assert_eq!(got["result"]["results"].as_array().unwrap().len(), 2);
    assert_eq!(*lock(&order), vec![1, 2, 1]);
    // Nested, too many and malformed are refused before anything runs.
    for calls in [
        json!([{"call": "t.note", "args": {"n": 9}}, {"call": BATCH_CALL, "args": {"calls": []}}]),
        Value::Array(vec![json!({"call": "t.text"}); BATCH_MAX + 1]),
        json!([{"args": {}}]),
    ] {
        let got = api.dispatch(BATCH_CALL, Some(&json!({ "calls": calls })));
        assert_eq!(got["code"], "bad_args", "{got}");
    }
    assert_eq!(*lock(&order), vec![1, 2, 1]);
    // The lock is free after a batch.
    assert_eq!(api.dispatch("t.text", None)["ok"], true);
}

// Fails on the old code: `wait_flag` and the idle waiter didn't exist.
#[test]
fn wait_true_settles_after_the_call_without_the_lock() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    quick(&api);
    api.register(
        "t.act",
        CallSpec::new("Acts.").wait_flag(),
        Arc::new(|_| Ok(json!({"done": true}))),
    );
    let waited = Arc::new(Mutex::new(0));
    let (count, weak) = (waited.clone(), Arc::downgrade(&api));
    api.set_idle_waiter(Arc::new(move |left| {
        *lock(&count) += 1;
        assert!(left > Duration::ZERO);
        // The waiter runs without the one-call lock: another call gets in.
        let other = weak.upgrade().unwrap().dispatch("t.quick", None);
        assert_eq!(other["ok"], true);
        Ok(Value::Bool(true))
    }));
    let got = api.dispatch("t.act", Some(&json!({"wait": true})));
    assert_eq!(got["result"], json!({"done": true, "settled": true}));
    assert_eq!(*lock(&waited), 1);
    let got = api.dispatch("t.act", None);
    assert_eq!(got["result"], json!({"done": true}));
    assert_eq!(*lock(&waited), 1);
    // `wait` is declared, so help lists it, and calls without the flag refuse it.
    let help = api.calls_list().to_string();
    assert!(help.contains("\"wait\""));
    assert_eq!(
        api.dispatch("t.text", Some(&json!({"wait": true})))["code"],
        "bad_args"
    );
}

// 13 S148 (answer 8 a): `session.replay {status: true}` only reads. Fails on the old code:
// `reads_when` and `reads_with` didn't exist (this test did not compile there).
#[test]
fn a_call_reads_when_its_argument_is_true() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.register(
        "t.both",
        CallSpec::new("Writes, or reads with status.").reads_when("status"),
        Arc::new(|_| Ok(json!(1))),
    );
    api.register(
        "t.read",
        CallSpec::new("Reads.").reads(),
        Arc::new(|_| Ok(json!(2))),
    );
    assert!(!api.is_read("t.both"), "not a read call by its name alone");
    assert!(api.reads_with("t.both", Some(&json!({"status": true}))));
    for args in [
        json!({"status": false}),
        json!({"status": "yes"}),
        json!({}),
    ] {
        assert!(!api.reads_with("t.both", Some(&args)), "{args}");
    }
    assert!(!api.reads_with("t.both", None));
    assert!(
        api.reads_with("t.read", None),
        "a read call reads with any args"
    );
    assert!(!api.reads_with("no.such", Some(&json!({"status": true}))));
}

// Fails on the old code: `reads`, `mark_reads`, `is_read` and `poll` didn't exist.
#[test]
fn read_calls_are_marked_and_polled() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.register(
        "t.read",
        CallSpec::new("Reads.").reads(),
        Arc::new(|_| Ok(json!(7))),
    );
    assert!(api.is_read("t.read"));
    assert!(!api.is_read("t.text"));
    api.mark_reads(&["t.text", "no.such"]);
    assert!(api.is_read("t.text"));
    assert!(!api.is_read("no.such"));
    assert!(api.has_call("t.text") && !api.has_call("no.such"));
    assert_eq!(api.poll("t.read", None, DEFAULT_TIMEOUT)["result"], 7);
    // A call registered again without `reads` is no longer one.
    api.register(
        "t.read",
        CallSpec::new("Writes."),
        Arc::new(|_| Ok(json!(8))),
    );
    assert!(!api.is_read("t.read"));
    let off = Arc::new(Mutex::new(true));
    let gated = build(off.clone(), "v");
    *lock(&off) = false;
    assert_eq!(
        gated.poll("t.text", None, DEFAULT_TIMEOUT)["code"],
        "refused"
    );
}

#[test]
fn codes_round_trip_and_unknown_is_failed() {
    for code in Code::ALL {
        assert_eq!(Code::from_text(code.as_str()), code);
    }
    assert_eq!(Code::from_text("bogus"), Code::Failed);
}

// Fails on the old code (H3): the runner's lock was held for the whole main-thread wait,
// so a second caller's `on_main` hop (`program.ping`) waited for the first call to end:
// the first call's gate timed out and it answered "stuck".
#[test]
fn a_main_thread_wait_does_not_hold_the_runner() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    let entered = Arc::new(crate::sync::Event::new());
    let pinged = Arc::new(crate::sync::Event::new());
    let (inside, heard) = (entered.clone(), pinged.clone());
    api.set_main_runner(Box::new(move |name, handler, args, _left| {
        if name == "t.frozen" {
            // The window thread is frozen until the other caller's hop got through.
            inside.set();
            if !heard.wait_timeout(Duration::from_secs(3)) {
                return Ok(json!("stuck"));
            }
        }
        handler(&args)
    }));
    api.register(
        "t.frozen",
        CallSpec::new("Main thread.").main_thread(),
        Arc::new(|_| Ok(json!("done"))),
    );
    let answer = in_background(&api, "t.frozen", json!({}));
    assert!(entered.wait_timeout(Duration::from_secs(5)));
    let ping = api.on_main(
        "t.ping",
        Arc::new(|_| Ok(json!("pong"))),
        Map::new(),
        Duration::from_secs(1),
    );
    assert_eq!(ping.unwrap(), "pong");
    pinged.set();
    let first = answer.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(first["result"], "done");
}

fn with_exit(api: &Arc<ControlApi>, quits: &Arc<Mutex<u32>>) {
    let (weak, count) = (Arc::downgrade(api), quits.clone());
    api.register(
        "t.exit",
        CallSpec::new("Ends the program.").ends_program(),
        Arc::new(move |_| {
            let count = count.clone();
            weak.upgrade().unwrap().after_answer(Box::new(move || {
                *lock(&count) += 1;
            }));
            Ok(json!({"exiting": true}))
        }),
    );
}

// Fails on the old code (M11): `ends_program`, `after_answer` and `answered` didn't exist;
// the quit ran on a fixed timer, so a batch's answer could be lost, and an exit in the
// middle of a batch let the later calls run while the program was quitting.
#[test]
fn an_exit_runs_after_its_answer_and_only_last_in_a_batch() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    with_batch(&api);
    let quits = Arc::new(Mutex::new(0));
    with_exit(&api, &quits);
    // Served: nothing runs until the server says the answer was written.
    let got = api.handle_request(&json!({"call": "t.exit"}));
    assert_eq!(got["result"]["exiting"], true);
    assert_eq!(*lock(&quits), 0);
    api.answered();
    assert_eq!(*lock(&quits), 1);
    // A caller inside the program: after its answer is back.
    api.dispatch("t.exit", None);
    assert_eq!(*lock(&quits), 2);
    // In a batch: only as the last call, and the quit waits for the batch's answer.
    let early = json!([{"call": "t.exit"}, {"call": "t.text"}]);
    let got = api.handle_request(&json!({"call": BATCH_CALL, "args": {"calls": early}}));
    assert_eq!(got["code"], "bad_args", "{got}");
    api.answered();
    assert_eq!(*lock(&quits), 2);
    let last = json!([{"call": "t.text"}, {"call": "t.exit"}]);
    let got = api.handle_request(&json!({"call": BATCH_CALL, "args": {"calls": last}}));
    assert_eq!(
        got["result"]["results"][1]["result"]["exiting"], true,
        "{got}"
    );
    assert_eq!(*lock(&quits), 2);
    api.answered();
    assert_eq!(*lock(&quits), 3);
}

// Fails on the old code (wait.until's bound): a poll kept only to the polled call's own
// limit (10 s here), so one slow poll could outlast the wait's own `timeout_s`.
#[test]
fn a_poll_keeps_to_the_wait_s_time_left() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    let seen = Arc::new(Mutex::new(Duration::ZERO));
    let given = seen.clone();
    api.set_main_runner(Box::new(move |_name, handler, args, left| {
        *lock(&given) = left;
        handler(&args)
    }));
    api.register(
        "t.main_read",
        CallSpec::new("Reads on the main thread.")
            .main_thread()
            .reads(),
        Arc::new(|_| Ok(json!(1))),
    );
    let got = api.poll("t.main_read", None, Duration::from_millis(500));
    assert_eq!(got["result"], 1);
    let left = *lock(&seen);
    assert!(
        left > Duration::ZERO && left <= Duration::from_millis(500),
        "{left:?}"
    );
}

// Fails on the old code (M18): the key was `idle`, and a result that wasn't an object
// came back without the wait's outcome.
#[test]
fn wait_true_reports_settled_on_any_result() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.register(
        "t.number",
        CallSpec::new("Answers a number.").wait_flag(),
        Arc::new(|_| Ok(json!(5))),
    );
    api.set_idle_waiter(Arc::new(|_| Ok(Value::Bool(false))));
    let got = api.dispatch("t.number", Some(&json!({"wait": true})));
    assert_eq!(got["result"], json!({"result": 5, "settled": false}));
    assert_eq!(api.dispatch("t.number", None)["result"], 5);
}

#[test]
fn requests_follow_python_json_loads() {
    // json.loads takes big ints and lone surrogates, parse_constant refuses NaN.
    let refused = crate::pyjson::parse_refusing_constants(r#"{"a": NaN}"#);
    assert_eq!(refused.unwrap_err(), "NaN is not valid JSON");
    assert!(crate::pyjson::parse_refusing_constants(
        r#"{"call": "t.text", "n": 123456789012345678901234567890, "s": "\ud800"}"#
    )
    .is_ok());
}

/// What the observer is told of each call: (caller, call, args, result).
type Seen = Arc<Mutex<Vec<(String, String, Value, String)>>>;

fn watch(api: &ControlApi) -> Seen {
    let seen: Seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    api.add_listening_observer(
        Arc::new(|| true),
        Arc::new(move |call: &CallSeen<'_>| {
            lock(&kept).push((
                call.caller.to_string(),
                call.call.to_string(),
                call.args.clone(),
                call.result.to_string(),
            ));
        }),
    );
    seen
}

// Fails on the old code (13 S138): a call had no caller; a request's `client` was ignored and
// nothing in the program could name itself (it doesn't compile there: no `add_observer`,
// `with_caller`).
#[test]
fn a_request_s_client_or_with_caller_names_the_caller() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    let seen = watch(&api);
    let text = |client: Value| {
        let mut request = json!({"call": "t.text"});
        if !client.is_null() {
            request[CLIENT_KEY] = client;
        }
        api.handle_request(&request)
    };
    assert_eq!(text(json!("gremlin-ctl"))["ok"], true);
    text(json!("mcp"));
    text(Value::Null);
    text(json!("Not Good"));
    text(json!("x".repeat(CLIENT_MAX + 1)));
    text(json!(""));
    text(json!(5));
    api.dispatch("t.text", None);
    with_caller("plugin:elite", || api.dispatch("t.text", None));
    let callers: Vec<String> = lock(&seen).iter().map(|s| s.0.clone()).collect();
    assert_eq!(
        callers,
        [
            "gremlin-ctl",
            "mcp",
            "unknown",
            "unknown",
            "unknown",
            "unknown",
            "unknown",
            "program",
            "plugin:elite"
        ]
    );
    // The request's caller ended with the request.
    assert_eq!(current_caller(), PROGRAM_CALLER);
}

// Fails on the old code: no `with_caller` (13 S138).
#[test]
fn with_caller_puts_the_caller_back_also_after_a_panic() {
    assert_eq!(current_caller(), "program");
    assert_eq!(with_caller("a", || with_caller("b", current_caller)), "b");
    with_caller("a", || {
        let panicked = catch_unwind(|| with_caller("b", || -> u32 { panic!("caller test") }));
        assert!(panicked.is_err());
        assert_eq!(current_caller(), "a");
    });
    assert_eq!(current_caller(), "program");
}

// Fails on the old code (13 S138): no observer. Only top-level calls are told (a batch once,
// its calls not; a poll not), each with its arguments as given and its result code, never
// the answer's body.
#[test]
fn the_observer_is_told_each_top_level_call_with_its_result_code() {
    let on = Arc::new(Mutex::new(true));
    let api = build(on.clone(), "v");
    with_batch(&api);
    let seen = watch(&api);
    api.dispatch("t.echo", Some(&json!({"s": "a"})));
    api.dispatch("t.fail", Some(&json!({"code": "not_found"})));
    api.dispatch("nope", None);
    api.dispatch(
        BATCH_CALL,
        Some(&json!({"calls": [{"call": "t.text"}, {"call": "t.noargs"}]})),
    );
    api.poll("t.text", None, Duration::from_secs(1));
    *lock(&on) = false;
    api.dispatch("t.text", None);
    let got = lock(&seen).clone();
    let calls: Vec<(&str, &str)> = got
        .iter()
        .map(|(_, call, _, result)| (call.as_str(), result.as_str()))
        .collect();
    assert_eq!(
        calls,
        [
            ("t.echo", "ok"),
            ("t.fail", "not_found"),
            ("nope", "unknown_call"),
            (BATCH_CALL, "ok"),
            ("t.text", "refused")
        ]
    );
    assert_eq!(got[0].2, json!({"s": "a"}));
    assert_eq!(got[2].2, json!({}));
}

// Fails on the old code (13 S138): no observer, so no call's time.
#[test]
fn the_observer_is_told_the_time_the_call_took() {
    let clock = VirtualClock::starting_now();
    let api = ControlApi::new(Arc::new(clock.clone()), || true, "v");
    let stepper = clock.clone();
    api.register(
        "t.slow",
        CallSpec::new("Takes 40 ms."),
        Arc::new(move |_| {
            let _ = stepper.step(Duration::from_millis(40));
            Ok(Value::Null)
        }),
    );
    let took = Arc::new(Mutex::new(None));
    let kept = took.clone();
    api.add_listening_observer(
        Arc::new(|| true),
        Arc::new(move |call: &CallSeen<'_>| {
            *lock(&kept) = Some(call.took);
        }),
    );
    api.dispatch("t.slow", None);
    assert_eq!(*lock(&took), Some(Duration::from_millis(40)));
}

// Fails on the old code (13 S138): no observer. It runs once the call has let the one-call
// lock go (a call it made would wait and answer `busy`), and the calls it makes are not told.
#[test]
fn the_observer_runs_outside_the_one_call_lock_and_its_calls_are_not_told() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.register(
        "t.inner",
        CallSpec::new("A quick call.").timeout(Duration::from_millis(200)),
        Arc::new(|_| Ok(json!("inner"))),
    );
    let weak = Arc::downgrade(&api);
    let inner = Arc::new(Mutex::new(Value::Null));
    let got = inner.clone();
    api.add_listening_observer(
        Arc::new(|| true),
        Arc::new(move |call: &CallSeen<'_>| {
            if call.call == "t.text" {
                if let Some(api) = weak.upgrade() {
                    *lock(&got) = api.dispatch("t.inner", None);
                }
            }
        }),
    );
    let seen = watch(&api);
    api.dispatch("t.text", None);
    assert_eq!(lock(&inner)["result"], "inner");
    let calls: Vec<String> = lock(&seen).iter().map(|s| s.1.clone()).collect();
    assert_eq!(calls, ["t.text"]);
}

// Fails on the old code: no observer. A panicking observer is logged; the answer stands and
// the next observer is still told.
#[test]
fn a_panicking_observer_leaves_the_answer_and_the_other_observers() {
    let api = build(Arc::new(Mutex::new(true)), "v");
    api.add_listening_observer(
        Arc::new(|| true),
        Arc::new(|_: &CallSeen<'_>| panic!("observer test")),
    );
    let seen = watch(&api);
    assert_eq!(api.dispatch("t.text", None)["result"], "plain");
    assert_eq!(lock(&seen).len(), 1);
}

/// A clock that counts how often `monotonic` is read; the rest is the real clock.
struct CountingClock {
    reads: std::sync::atomic::AtomicUsize,
    real: SystemClock,
}

impl CountingClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            reads: std::sync::atomic::AtomicUsize::new(0),
            real: SystemClock,
        })
    }

    fn reads(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Clock for CountingClock {
    fn now(&self) -> std::time::SystemTime {
        self.real.now()
    }
    fn monotonic(&self) -> Duration {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.real.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        self.real.sleep(duration);
    }
    fn wait_timeout(&self, event: &crate::sync::Event, duration: Duration) -> bool {
        self.real.wait_timeout(event, duration)
    }
    fn call_after(
        &self,
        name: &str,
        delay: Duration,
        f: crate::clock::TimerFn,
    ) -> crate::threads::TimerHandle {
        self.real.call_after(name, delay, f)
    }
}

/// Clock reads of one `t.quick` call on an API with the given observers added.
fn reads_of_one_call(add: impl FnOnce(&ControlApi)) -> usize {
    let clock = CountingClock::new();
    let api = ControlApi::new(clock.clone(), || true, "v");
    api.register(
        "t.quick",
        CallSpec::new("A quick call."),
        Arc::new(|_| Ok(Value::Null)),
    );
    add(&api);
    let before = clock.reads();
    api.dispatch("t.quick", None);
    clock.reads() - before
}

// Fails on the old code (13 S138, 01 S225): an observer made every call read the clock twice
// and build a `CallSeen`, listening or not; no listening check existed.
#[test]
fn observers_not_listening_cost_a_call_no_clock_reads() {
    let told = Arc::new(Mutex::new(0_u32));
    let none = reads_of_one_call(|_| {});
    let idle = reads_of_one_call(|api| {
        for _ in 0..2 {
            let told = told.clone();
            api.add_listening_observer(
                Arc::new(|| false),
                Arc::new(move |_: &CallSeen<'_>| *lock(&told) += 1),
            );
        }
    });
    assert_eq!(idle, none);
    assert_eq!(*lock(&told), 0);
}

// Fails on the old code: no listening check; a listening observer is told, and the call is timed.
#[test]
fn a_listening_observer_is_told_and_the_call_is_timed() {
    let told = Arc::new(Mutex::new(0_u32));
    let count = told.clone();
    let none = reads_of_one_call(|_| {});
    let reads = reads_of_one_call(|api| {
        api.add_listening_observer(
            Arc::new(|| true),
            Arc::new(move |_: &CallSeen<'_>| *lock(&count) += 1),
        );
    });
    assert_eq!(*lock(&told), 1);
    assert!(reads > none);
}

// 13 S20, S61: an error answer can carry more fields (a save that failed says what it left out),
// but never replaces `error` or `code`.
#[test]
fn an_error_carries_its_extra_fields_in_the_answer() {
    let error = CallError::new("It failed.", Code::Failed).with("left_out", json!(["a", "b"]));
    let answer = error_answer_for(&error);
    assert_eq!(answer["ok"], false);
    assert_eq!(answer["error"], "It failed.");
    assert_eq!(answer["code"], "failed");
    assert_eq!(answer["left_out"], json!(["a", "b"]));
    let sneaky = CallError::new("No.", Code::Busy).with("code", json!("x"));
    assert_eq!(error_answer_for(&sneaky)["code"], "busy");
    assert!(error_answer(&error.text, error.code)
        .get("left_out")
        .is_none());
}
