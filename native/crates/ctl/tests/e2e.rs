// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-ctl end to end against a Rust test server: a real named pipe
//! (gremlin_os_win::pipe::Listener) answering from a control registry
//! (gremlin_core::control) with a few fake calls. The client is pointed at an
//! endpoint.json in a temp folder; the user's running program is never touched.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test helpers")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::threads;
use gremlin_core::wire::{Frame, PipeErrorCode, FRAME_HARD_CAP, IO_TIMEOUT};
use gremlin_ctl::cli::{
    main_with, main_with_interrupt, EXIT_CALL_ERROR, EXIT_NOT_RUNNING, EXIT_OK, EXIT_USAGE,
    EXIT_VERSION,
};
use gremlin_ctl::client::{self, Client, ClientError};
use gremlin_os_win::pipe::{new_nonce, Connection, Listener};
use serde_json::{json, Value};

const KEY: [u8; 32] = [7; 32];
const SLICE: Duration = Duration::from_millis(100);

struct Server {
    dir: PathBuf,
    stop: Arc<AtomicBool>,
    listener: Arc<Listener>,
}

impl Server {
    fn endpoint(&self) -> PathBuf {
        self.dir.join("endpoint.json")
    }

    fn open(&self) -> Result<Client, ClientError> {
        client::connect(5.0, Some(&self.endpoint()))
    }

    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let argv: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = main_with(&argv, &mut out, &mut err, &|| self.open());
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.listener.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn api() -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "9.9.9");
    api.register(
        "state",
        CallSpec::new("state"),
        Arc::new(|_| Ok(json!({"mode": "Default", "running": true, "load": 19.73366}))),
    );
    api.register(
        "devices",
        CallSpec::new("devices"),
        Arc::new(|_| Ok(json!([{"name": "Stick", "guid": "{AB}", "plugged_in": true, "axes": 6}]))),
    );
    api.register(
        "option.get",
        CallSpec::new("option.get").arg("key", Arg::new(ArgType::Str).required()),
        Arc::new(|args| {
            let key = args["key"].as_str().unwrap_or("");
            if key == "a/b/c" {
                Ok(json!(5))
            } else {
                Err(CallError::new(
                    format!("No option '{key}'."),
                    Code::NotFound,
                ))
            }
        }),
    );
    api.register(
        "option.set",
        CallSpec::new("option.set")
            .arg("key", Arg::new(ArgType::Str).required())
            .arg("value", Arg::new(ArgType::Any).required()),
        Arc::new(|args| Ok(json!({"key": args["key"], "value": args["value"]}))),
    );
    // The batch 1 calls the command-line words make: each answers the call's name and the
    // arguments it got, so a test sees exactly what the word sent.
    let echo = |name: &'static str, spec: CallSpec| {
        api.register(
            name,
            spec,
            Arc::new(move |args| Ok(json!({"call": name, "args": args}))),
        );
    };
    let flag = || Arg::new(ArgType::Bool);
    echo(
        "program.exit",
        CallSpec::new("program.exit")
            .arg("save", flag())
            .arg("discard", flag())
            .arg("without_unfinished", flag()),
    );
    echo(
        "program.restart",
        CallSpec::new("program.restart")
            .arg("save", flag())
            .arg("discard", flag())
            .arg("without_unfinished", flag()),
    );
    echo(
        "profile.save",
        CallSpec::new("profile.save")
            .arg("without_unfinished", flag())
            .arg("confirm", flag()),
    );
    echo(
        "profile.export",
        CallSpec::new("profile.export")
            .arg("path", Arg::new(ArgType::Str).required())
            .arg("without_unfinished", flag())
            .arg("confirm", flag()),
    );
    echo("program.version", CallSpec::new("program.version"));
    echo("program.paths", CallSpec::new("program.paths"));
    echo("plugins.list", CallSpec::new("plugins.list"));
    echo(
        "wait.idle",
        CallSpec::new("wait.idle").arg("timeout_s", Arg::new(ArgType::Float)),
    );
    echo(
        "wait.until",
        CallSpec::new("wait.until")
            .arg("what", Arg::new(ArgType::Str).required())
            .arg("field", Arg::new(ArgType::Str))
            .arg("equals", Arg::new(ArgType::Any))
            .arg("not_equals", Arg::new(ArgType::Any))
            .arg("exists", flag())
            .arg("args", Arg::new(ArgType::Object))
            .arg("timeout_s", Arg::new(ArgType::Float))
            .arg("interval_ms", Arg::new(ArgType::Int)),
    );
    // The batch 2 calls the words make (S83, S86, S92, S95).
    echo(
        "trace.read",
        CallSpec::new("trace.read").arg("after", Arg::new(ArgType::Int)),
    );
    echo(
        "support.bundle",
        CallSpec::new("support.bundle").arg("name", Arg::new(ArgType::Str)),
    );
    echo(
        "program.ping",
        CallSpec::new("program.ping").arg("timeout_s", Arg::new(ArgType::Float)),
    );
    echo(
        "help.get",
        CallSpec::new("help.get").arg("topic", Arg::new(ArgType::Str).required()),
    );
    echo(
        "help.search",
        CallSpec::new("help.search").arg("text", Arg::new(ArgType::Str).required()),
    );
    // The action list's two calls the `actions` and `action` words make (13 S118-S123).
    echo(
        "action.list",
        CallSpec::new("action.list")
            .arg("window", Arg::new(ArgType::Str).required())
            .arg("page", Arg::new(ArgType::Str)),
    );
    echo(
        "action.run",
        CallSpec::new("action.run")
            .arg("window", Arg::new(ArgType::Str).required())
            .arg("action", Arg::new(ArgType::Str).required())
            .arg("args", Arg::new(ArgType::Object))
            .arg("confirm", flag()),
    );
    // The real batch, so `batch FILE` is tested against the program's own rules.
    let weak = Arc::downgrade(&api);
    api.register(
        "api.batch",
        CallSpec::new("api.batch")
            .arg("calls", Arg::new(ArgType::List).required())
            .arg("stop_on_error", Arg::new(ArgType::Bool)),
        Arc::new(move |args| {
            let api = weak.upgrade().expect("the test api is alive");
            let calls = args["calls"].as_array().cloned().unwrap_or_default();
            api.batch(&calls, args.get("stop_on_error") == Some(&json!(true)))
        }),
    );
    api
}

/// A pipe server with endpoint.json in a temp folder. `hello_version`
/// overrides what `hello` answers; the call `vanish` closes the pipe
/// without an answer.
fn serve(file_version: Option<u64>, hello_version: Option<u64>) -> Server {
    let name = format!("gremlin-ctl-rs-test-{}", &new_nonce().unwrap()[..16]);
    let dir = std::env::temp_dir().join(format!("gremlin-ctl-rs-{}", &new_nonce().unwrap()[..12]));
    std::fs::create_dir_all(&dir).unwrap();
    let mut file = json!({"address": name, "key": hex_of(&KEY), "pid": std::process::id()});
    if let Some(v) = file_version {
        file["version"] = json!(v);
    }
    std::fs::write(dir.join("endpoint.json"), file.to_string()).unwrap();
    let listener = Arc::new(Listener::new(&name, &KEY, "control", false).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let api = api();
    let (l, s) = (Arc::clone(&listener), Arc::clone(&stop));
    threads::start(
        "ctl test accept",
        move || {
            while !s.load(Ordering::SeqCst) {
                if let Ok(Some(conn)) = l.accept(&s, Some(SLICE), None) {
                    let (api, s) = (Arc::clone(&api), Arc::clone(&s));
                    let _ = threads::start(
                        "ctl test conn",
                        move || serve_connection(&conn, &api, &s, hello_version),
                        None,
                    );
                }
            }
        },
        None,
    )
    .unwrap();
    Server {
        dir,
        stop,
        listener,
    }
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn serve_connection(conn: &Connection, api: &ControlApi, stop: &AtomicBool, hello: Option<u64>) {
    while !stop.load(Ordering::SeqCst) {
        let frame = match conn.recv(Some(SLICE), FRAME_HARD_CAP) {
            Ok(f) => f,
            Err(e) if e.code == PipeErrorCode::Timeout => continue,
            Err(_) => break,
        };
        let call = frame.get("call").and_then(Value::as_str).unwrap_or("");
        if call == "slow" {
            // A call that does not answer for a while (3 s, bounded).
            let mut waited = 0;
            while waited < 30 && !stop.load(Ordering::SeqCst) {
                std::thread::park_timeout(SLICE);
                waited += 1;
            }
        }
        if call == "vanish" {
            conn.close();
            break;
        }
        let answer = match (call, hello) {
            ("hello", Some(v)) => json!({"ok": true, "result": {"version": v}}),
            _ => api.handle_request(&Value::Object(frame)),
        };
        let Value::Object(reply) = answer else { break };
        if conn.send(&Frame::from_iter(reply), IO_TIMEOUT).is_err() {
            break;
        }
    }
    conn.close();
}

#[test]
fn a_call_prints_readable_text() {
    let server = serve(Some(2), None);
    let (code, out, err) = server.run(&["state"]);
    assert_eq!((code, err.as_str()), (EXIT_OK, ""));
    assert_eq!(out, "mode: Default\nrunning: yes\nload: 19.73\n");
    let (code, out, _) = server.run(&["devices"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(out, "Stick  [plugged in]\n  id {AB}  axes 6\n");
}

#[test]
fn json_output_is_the_result_as_json() {
    let server = serve(Some(2), None);
    let (code, out, _) = server.run(&["--json", "state"]);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out,
        "{\n  \"mode\": \"Default\",\n  \"running\": true,\n  \"load\": 19.73366\n}\n"
    );
    let (_, out, _) = server.run(&["option", "get", "a/b/c", "--json"]);
    assert_eq!(out, "5\n");
}

#[test]
fn options_and_call_send_their_arguments() {
    let server = serve(None, None);
    let (code, out, _) = server.run(&["option", "set", "x/y/z", "true"]);
    assert_eq!((code, out.as_str()), (EXIT_OK, "key: x/y/z\nvalue: yes\n"));
    let (_, out, _) = server.run(&["option", "set", "x/y/z", "plain text"]);
    assert_eq!(out, "key: x/y/z\nvalue: plain text\n");
    let (_, out, _) = server.run(&["call", "option.get", "{\"key\": \"a/b/c\"}"]);
    assert_eq!(out, "5\n");
    let (_, out, _) = server.run(&["call", "state"]);
    assert!(out.starts_with("mode: Default"));
}

#[test]
fn an_error_answer_exits_1_with_the_call_named() {
    let server = serve(Some(2), None);
    let (code, out, err) = server.run(&["option", "get", "no/such/key"]);
    assert_eq!((code, out.as_str()), (EXIT_CALL_ERROR, ""));
    assert_eq!(err, "gremlin-ctl: option.get: No option 'no/such/key'.\n");
    let (code, out, _) = server.run(&["option", "get", "no/such/key", "--json"]);
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        out,
        "{\"ok\": false, \"code\": \"not_found\", \"error\": \"No option 'no/such/key'.\", \"exit\": 1}\n"
    );
    // An unknown call is an error answer too; the text names the call already.
    let (code, _, err) = server.run(&["call", "nope"]);
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        err,
        "gremlin-ctl: nope: No call 'nope' (the call 'help' lists them).
"
    );
}

#[test]
fn the_program_closing_during_a_call_exits_1() {
    let server = serve(Some(2), None);
    let (code, _, err) = server.run(&["call", "vanish"]);
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        err,
        "gremlin-ctl: vanish: The program stopped answering, and the call may have run.\n"
    );
    let (code, out, _) = server.run(&["--json", "call", "vanish"]);
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        out,
        "{\"ok\": false, \"code\": \"stopped_answering\", \"error\": \"The program stopped answering, and the call may have run.\", \"exit\": 1}\n"
    );
}

#[test]
fn a_version_in_endpoint_json_that_differs_exits_3() {
    let server = serve(Some(3), None);
    let (code, out, err) = server.run(&["state"]);
    assert_eq!((code, out.as_str()), (EXIT_VERSION, ""));
    assert_eq!(
        err,
        "gremlin-ctl: Gremlin-Platforms speaks control protocol 3; this client speaks 2. Use a client from the same Gremlin-Platforms version.\n"
    );
}

#[test]
fn a_hello_with_another_version_exits_3() {
    let server = serve(None, Some(7));
    let (code, _, err) = server.run(&["state"]);
    assert_eq!(code, EXIT_VERSION);
    assert!(err.contains("speaks control protocol 7; this client speaks 2."));
    let (code, out, _) = server.run(&["--json", "state"]);
    assert_eq!(code, EXIT_VERSION);
    assert!(out.starts_with("{\"ok\": false, \"code\": \"version_mismatch\", \"error\": \"Gremlin-Platforms speaks control protocol 7;"));
    assert!(out.ends_with("\"exit\": 3}\n"));
}

#[test]
fn no_endpoint_file_exits_4_control_off() {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-ctl-rs-none-{}",
        &new_nonce().unwrap()[..12]
    ));
    let path = dir.join("endpoint.json");
    let argv = ["--json".to_string(), "state".to_string()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with(&argv, &mut out, &mut err, &|| {
        client::connect(1.0, Some(&path))
    });
    assert_eq!(code, EXIT_NOT_RUNNING);
    let want = "Gremlin-Platforms isn't running, or control from other programs is off. Start Gremlin-Platforms and turn on Options \u{203a} General \u{203a} Control \u{203a} Allow control from other programs.";
    assert_eq!(
        String::from_utf8(err).unwrap(),
        format!("gremlin-ctl: {want}\n")
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "{{\"ok\": false, \"code\": \"control_off\", \"error\": \"{want}\", \"exit\": 4}}\n"
        )
    );
}

#[test]
fn an_incomplete_or_unreadable_endpoint_file_is_off() {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-ctl-rs-bad-{}",
        &new_nonce().unwrap()[..12]
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("endpoint.json");
    std::fs::write(&path, "{\"address\": \"x\"}").unwrap();
    let e = client::connect(1.0, Some(&path)).err().unwrap();
    assert_eq!(e.code(), "control_off");
    assert!(e.text().contains("(endpoint file incomplete)"));
    std::fs::write(&path, "not json").unwrap();
    let e = client::connect(1.0, Some(&path)).err().unwrap();
    assert!(e.text().contains("(endpoint file unreadable: "));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_left_over_file_of_a_finished_program_exits_4() {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-ctl-rs-old-{}",
        &new_nonce().unwrap()[..12]
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut child = std::process::Command::new("cmd")
        .args(["/C", "exit 0"])
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    let path = dir.join("endpoint.json");
    let file = json!({"address": "gremlin-ctl-rs-nowhere", "key": "00", "pid": pid, "version": 2});
    std::fs::write(&path, file.to_string()).unwrap();
    let argv = ["state".to_string()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with(&argv, &mut out, &mut err, &|| {
        client::connect(1.0, Some(&path))
    });
    assert_eq!(code, EXIT_NOT_RUNNING);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "gremlin-ctl: Gremlin-Platforms isn't running (its endpoint file is left over). Start Gremlin-Platforms and try again.\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pipe_that_is_gone_exits_4_not_running() {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-ctl-rs-gone-{}",
        &new_nonce().unwrap()[..12]
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("endpoint.json");
    let file = json!({"address": "gremlin-ctl-rs-nowhere", "key": hex_of(&KEY), "pid": std::process::id()});
    std::fs::write(&path, file.to_string()).unwrap();
    let argv = ["state".to_string()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with(&argv, &mut out, &mut err, &|| {
        client::connect(1.0, Some(&path))
    });
    assert_eq!(code, EXIT_NOT_RUNNING);
    let text = String::from_utf8(err).unwrap();
    assert!(
        text.starts_with("gremlin-ctl: Gremlin-Platforms isn't running"),
        "{text}"
    );
    assert!(
        text.ends_with("Start Gremlin-Platforms and try again.\n"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_wrong_key_means_the_endpoint_file_is_out_of_date() {
    let server = serve(Some(2), None);
    let mut file: Value =
        serde_json::from_str(&std::fs::read_to_string(server.endpoint()).unwrap()).unwrap();
    file["key"] = json!(hex_of(&[9; 32]));
    std::fs::write(server.endpoint(), file.to_string()).unwrap();
    let (code, _, err) = server.run(&["state"]);
    assert_eq!(code, EXIT_NOT_RUNNING);
    assert!(
        err.contains("The endpoint file is out of date, so the program refused the connection."),
        "{err}"
    );
}

static PRESS: AtomicBool = AtomicBool::new(false);

fn pressed() -> bool {
    PRESS.load(Ordering::SeqCst)
}

#[test]
fn ctrl_c_during_a_call_stops_it_with_the_python_text_and_exit_1() {
    let server = serve(Some(2), None);
    let presser = std::thread::spawn(|| {
        std::thread::park_timeout(Duration::from_millis(300));
        PRESS.store(true, Ordering::SeqCst); // the test hook, no console event
    });
    let argv = |a: &[&str]| a.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with_interrupt(
        &argv(&["call", "slow"]),
        &mut out,
        &mut err,
        &|| server.open(),
        pressed,
    );
    presser.join().unwrap();
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "gremlin-ctl: Stopped. The call may have run.\n"
    );
    assert!(out.is_empty());
    // --json: same text and code, as the old program's _Fail(..., "stopped_answering").
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main_with_interrupt(
        &argv(&["--json", "call", "slow"]),
        &mut out,
        &mut err,
        &|| server.open(),
        pressed,
    );
    assert_eq!(code, EXIT_CALL_ERROR);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"ok\": false, \"code\": \"stopped_answering\", \"error\": \"Stopped. The call may have run.\", \"exit\": 1}\n"
    );
    PRESS.store(false, Ordering::SeqCst);
}

static CONNECT_INTERRUPT: AtomicBool = AtomicBool::new(false);

fn connect_interrupt_pressed() -> bool {
    CONNECT_INTERRUPT.load(Ordering::SeqCst)
}

/// The old program's `KeyboardInterrupt` ends a connect at once; the Rust client noticed Ctrl-C only after
/// the connect returned (up to 5 s). The server here accepts the pipe but never says hello, so
/// the client sits in the handshake; the interrupt flag (the seam Ctrl-C sets) turns true after
/// 300 ms and the connect must end within a second, as `Interrupted`.
#[test]
fn ctrl_c_while_connecting_ends_the_connect_at_once() {
    let name = format!("gremlin-ctl-rs-test-{}", &new_nonce().unwrap()[..16]);
    let dir = std::env::temp_dir().join(format!("gremlin-ctl-rs-{}", &new_nonce().unwrap()[..12]));
    std::fs::create_dir_all(&dir).unwrap();
    let file = json!({"address": name, "key": hex_of(&KEY), "pid": std::process::id()});
    let path = dir.join("endpoint.json");
    std::fs::write(&path, file.to_string()).unwrap();
    let listener = Arc::new(Listener::new(&name, &KEY, "control", false).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let (l, s) = (Arc::clone(&listener), Arc::clone(&stop));
    threads::start(
        "ctl test silent server",
        move || {
            // Accepts without the handshake and holds the pipe, silent, until the test ends.
            let held = l.accept_raw(&s, Some(Duration::from_secs(5)), None);
            let mut waited = 0;
            while waited < 100 && !s.load(Ordering::SeqCst) {
                std::thread::park_timeout(SLICE);
                waited += 1;
            }
            drop(held);
        },
        None,
    )
    .unwrap();
    CONNECT_INTERRUPT.store(false, Ordering::SeqCst);
    threads::start(
        "ctl test interrupt",
        || {
            std::thread::park_timeout(Duration::from_millis(300));
            CONNECT_INTERRUPT.store(true, Ordering::SeqCst);
        },
        None,
    )
    .unwrap();
    let clock = SystemClock;
    let started = clock.monotonic();
    let result = client::connect_interruptible(5.0, Some(&path), connect_interrupt_pressed);
    let took = clock.monotonic() - started;
    stop.store(true, Ordering::SeqCst);
    listener.close();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(result, Err(ClientError::Interrupted)));
    assert!(took < Duration::from_secs(2), "took {took:?}");
}

/// What a command-line word sent: the call it made and its arguments.
fn sent(server: &Server, words: &[&str]) -> Value {
    let mut argv = vec!["--json"];
    argv.extend_from_slice(words);
    let (code, out, err) = server.run(&argv);
    assert_eq!((code, err.as_str()), (EXIT_OK, ""), "{words:?}");
    serde_json::from_str(&out).unwrap()
}

/// Fails on the old code: `program`, `plugins` and `wait` were not commands (usage error, exit 2).
#[test]
fn the_program_plugins_and_wait_words_make_their_calls() {
    let server = serve(None, None);
    for (words, call, args) in [
        (vec!["program", "exit"], "program.exit", json!({})),
        (
            vec!["program", "exit", "save"],
            "program.exit",
            json!({"save": true}),
        ),
        (
            vec!["program", "exit", "discard"],
            "program.exit",
            json!({"discard": true}),
        ),
        (
            vec!["program", "restart", "save"],
            "program.restart",
            json!({"save": true}),
        ),
        (vec!["program", "version"], "program.version", json!({})),
        (vec!["program", "paths"], "program.paths", json!({})),
        (vec!["plugins", "list"], "plugins.list", json!({})),
        (vec!["wait", "idle"], "wait.idle", json!({})),
        (
            vec!["wait", "idle", "2.5"],
            "wait.idle",
            json!({"timeout_s": 2.5}),
        ),
        (
            vec!["wait", "until", "state", "run", "running"],
            "wait.until",
            json!({"what": "state", "field": "run", "equals": "running"}),
        ),
        (
            vec!["wait", "until", "state", "paused", "true", "5"],
            "wait.until",
            json!({"what": "state", "field": "paused", "equals": true, "timeout_s": 5.0}),
        ),
    ] {
        assert_eq!(
            sent(&server, &words),
            json!({"call": call, "args": args}),
            "{words:?}"
        );
    }
}

/// 13 S20, S61, S69; 04 S11. Fails on the old code: the shortcuts took no `--without-unfinished`
/// (usage error, exit 2) and `profile export` was not a word.
#[test]
fn the_without_unfinished_flag_goes_with_the_save_export_and_exit_words() {
    let server = serve(None, None);
    for (words, call, args) in [
        (
            vec!["profile", "save", "--without-unfinished"],
            "profile.save",
            json!({"without_unfinished": true}),
        ),
        (vec!["profile", "save"], "profile.save", json!({})),
        // 04 S110a: --confirm answers the replaced-characters question.
        (
            vec!["profile", "save", "--confirm"],
            "profile.save",
            json!({"confirm": true}),
        ),
        (
            vec!["program", "exit", "save", "--without-unfinished"],
            "program.exit",
            json!({"save": true, "without_unfinished": true}),
        ),
        (
            vec!["program", "restart", "save", "--without-unfinished"],
            "program.restart",
            json!({"save": true, "without_unfinished": true}),
        ),
    ] {
        assert_eq!(
            sent(&server, &words),
            json!({"call": call, "args": args}),
            "{words:?}"
        );
    }
    let exported = sent(
        &server,
        &[
            "profile",
            "export",
            "C:/copies/a.xml",
            "--without-unfinished",
        ],
    );
    assert_eq!(exported["call"], "profile.export");
    assert_eq!(exported["args"]["without_unfinished"], true);
    assert!(exported["args"]["path"]
        .as_str()
        .unwrap()
        .ends_with("a.xml"));
    // The flag goes only where a save or an export is made.
    for words in [
        vec!["profile", "load", "a.xml", "--without-unfinished"],
        vec!["program", "exit", "--without-unfinished"],
        vec!["program", "exit", "discard", "--without-unfinished"],
        vec!["program", "version", "--without-unfinished"],
    ] {
        let mut argv = vec!["--json"];
        argv.extend_from_slice(&words);
        let (code, _, err) = server.run(&argv);
        assert_eq!(code, EXIT_USAGE, "{words:?}: {err}");
    }
}

/// Fails on the old code: `trace read`, `support bundle`, `ping` and `help get|search` were not
/// words of the command line (`ping` and `support` not commands: usage error, exit 2; `help get`
/// printed the local help).
#[test]
fn the_trace_read_support_ping_and_help_words_make_their_calls() {
    let server = serve(None, None);
    for (words, call, args) in [
        (vec!["trace", "read"], "trace.read", json!({})),
        (
            vec!["trace", "read", "42"],
            "trace.read",
            json!({"after": 42}),
        ),
        (vec!["support", "bundle"], "support.bundle", json!({})),
        (
            vec!["support", "bundle", "mine.zip"],
            "support.bundle",
            json!({"name": "mine.zip"}),
        ),
        (vec!["ping"], "program.ping", json!({})),
        (
            vec!["ping", "1.5"],
            "program.ping",
            json!({"timeout_s": 1.5}),
        ),
        (
            vec!["help", "get", "Getting", "started"],
            "help.get",
            json!({"topic": "Getting started"}),
        ),
        (
            vec!["help", "search", "dead", "zone"],
            "help.search",
            json!({"text": "dead zone"}),
        ),
    ] {
        assert_eq!(
            sent(&server, &words),
            json!({"call": call, "args": args}),
            "{words:?}"
        );
    }
}

/// Mistyped words of the new commands are usage errors (exit 2), nothing is sent.
#[test]
fn the_new_words_refuse_bad_arguments_with_exit_2() {
    let server = serve(None, None);
    for words in [
        vec!["ping", "0"],
        vec!["ping", "11"],
        vec!["ping", "soon"],
        vec!["trace", "read", "-3"],
        vec!["trace", "read", "x"],
        vec!["help", "get"],
        vec!["help", "search"],
        vec!["support"],
        vec!["batch"],
        vec!["batch", "no-such-file.json"],
    ] {
        let (code, out, _) = server.run(&words);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""), "{words:?}");
    }
}

/// Fails on the old code: `batch` was not a command (exit 2). A file of calls runs as one
/// `api.batch`, a list or an object with `stop_on_error`; a failed call ends with exit 1 after the
/// whole answer is printed.
#[test]
fn batch_runs_the_calls_of_a_json_file() {
    let server = serve(None, None);
    let file = server.dir.join("calls.json");
    std::fs::write(
        &file,
        r#"[{"call": "program.version"}, {"call": "plugins.list", "args": {}}]"#,
    )
    .unwrap();
    let path = file.to_str().unwrap();
    let answer = sent(&server, &["batch", path]);
    assert_eq!(answer["failed_at"], Value::Null);
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["result"]["call"], "program.version");
    assert_eq!(results[1]["result"]["call"], "plugins.list");

    std::fs::write(
        &file,
        r#"{"calls": [{"call": "nope.nothing"}, {"call": "program.version"}], "stop_on_error": true}"#,
    )
    .unwrap();
    let (code, out, _) = server.run(&["--json", "batch", path]);
    assert_eq!(code, EXIT_CALL_ERROR);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["failed_at"], 0);
    assert_eq!(answer["results"].as_array().unwrap().len(), 1);

    std::fs::write(&file, r#"{"calls": "no"}"#).unwrap();
    let (code, out, _) = server.run(&["batch", path]);
    assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
}

/// Every call reaches the program through `call`, whatever its name, with its arguments.
#[test]
fn call_reaches_a_batch_1_call_by_name() {
    let server = serve(None, None);
    assert_eq!(
        sent(&server, &["call", "program.exit", "{\"discard\": true}"]),
        json!({"call": "program.exit", "args": {"discard": true}})
    );
    assert_eq!(
        sent(&server, &["call", "plugins.list"]),
        json!({"call": "plugins.list", "args": {}})
    );
}

/// Fails on the old code: `actions` and `action` were not commands (usage error, exit 2).
#[test]
fn the_action_words_make_action_list_and_action_run_calls() {
    let server = serve(None, None);
    for (words, call, args) in [
        (
            vec!["actions", "Health"],
            "action.list",
            json!({"window": "Health"}),
        ),
        (
            vec!["actions", "Main", "bindings"],
            "action.list",
            json!({"window": "Main", "page": "bindings"}),
        ),
        (
            vec!["action", "Main", "main.profile.save"],
            "action.run",
            json!({"window": "Main", "action": "main.profile.save"}),
        ),
        (
            vec!["action", "Main", "bindings.select", r#"{"row": 2}"#],
            "action.run",
            json!({"window": "Main", "action": "bindings.select", "args": {"row": 2}}),
        ),
        (
            vec!["action", "--confirm", "Options", "options.reset"],
            "action.run",
            json!({"window": "Options", "action": "options.reset", "confirm": true}),
        ),
        (
            vec!["action", "Options", "options.reset", "--confirm"],
            "action.run",
            json!({"window": "Options", "action": "options.reset", "confirm": true}),
        ),
    ] {
        assert_eq!(
            sent(&server, &words),
            json!({"call": call, "args": args}),
            "{words:?}"
        );
    }
}

/// Fails on the old code: the words did not exist (exit 2 for every line, so the missing-word
/// lines would pass; the bad-JSON line is the one that proves the check, since only the new code
/// reaches it with exit 2 and nothing sent for the right reason: `--confirm` on `actions` is
/// refused too).
#[test]
fn the_action_words_refuse_bad_arguments_with_exit_2() {
    let server = serve(None, None);
    for words in [
        vec!["actions"],
        vec!["action", "Main"],
        vec!["action", "Main", "x", "[1]"],
        vec!["action", "Main", "x", "nope"],
        vec!["actions", "Main", "--confirm"],
    ] {
        let (code, out, _) = server.run(&words);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""), "{words:?}");
    }
}
