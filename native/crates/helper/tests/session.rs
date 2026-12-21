// SPDX-License-Identifier: GPL-3.0-only

//! A whole pipe session over a real loopback named pipe: this test plays Gremlin (the
//! listener), the helper's `pipe_mode` runs on a named thread with a recording fake in
//! place of pnputil. Nothing touches a real device.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::threads;
use gremlin_core::wire::{Frame, PipeError, PipeErrorCode, FRAME_HARD_CAP};
use gremlin_helper::cli::{pipe_mode, real_connect, PipeDeps};
use gremlin_helper::protocol::PIPE_PREFIX;
use gremlin_helper::runner::fakes::FakeDevices;
use gremlin_helper::serve::{serve, End, Link};
use gremlin_os_win::pipe::{new_nonce, Connection, Listener};
use serde_json::{json, Value};

use common::{frame, temp_dir};

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";
const WAIT: Duration = Duration::from_secs(10);

type Accepted = Result<Option<Connection>, PipeError>;

fn accept_in_thread(listener: &Arc<Listener>) -> Receiver<Accepted> {
    let (tx, rx) = channel();
    let l = Arc::clone(listener);
    let stop = Arc::new(AtomicBool::new(false));
    threads::start(
        "helper test accept",
        move || {
            let _ = tx.send(l.accept(&stop, Some(WAIT), Some(std::process::id())));
        },
        None,
    )
    .unwrap();
    rx
}

fn ask(program: &Connection, request: Value) -> Value {
    program.send(&frame(request), WAIT).unwrap();
    Value::Object(program.recv(Some(WAIT), FRAME_HARD_CAP).unwrap())
}

fn raw_frame(body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(body);
    out
}

#[test]
fn a_whole_session_over_a_real_pipe() {
    let dir = temp_dir("session");
    let journal = dir.join("devices.json");
    let key_file = dir.join("helper.key");
    std::fs::write(&key_file, KEY).unwrap();
    std::fs::write(
        &journal,
        json!({"HID\\a": {"state": "to be disabled"}, "HID\\b": {"state": "to be enabled"}})
            .to_string(),
    )
    .unwrap();

    let name = format!("{PIPE_PREFIX}{}", &new_nonce().unwrap()[..16]);
    let listener = Arc::new(Listener::new(&name, KEY, "helper", false).unwrap());
    let accepted = accept_in_thread(&listener);

    let devices = Arc::new(FakeDevices::default());
    let (done_tx, done_rx) = channel();
    {
        let devices = Arc::clone(&devices);
        let journal = journal.clone();
        let key_file = key_file.clone();
        let name = name.clone();
        threads::start(
            "helper test helper",
            move || {
                let alive = || true;
                let deps = PipeDeps {
                    connect: &real_connect,
                    runner: devices.as_ref(),
                    parent_alive: &alive,
                    poll: Duration::from_millis(100),
                };
                let code = pipe_mode(&name, &journal, &key_file, std::process::id(), &deps);
                let _ = done_tx.send(code);
            },
            None,
        )
        .unwrap();
    }
    let program = accepted.recv_timeout(WAIT).unwrap().unwrap().unwrap();
    // The key file was read and deleted before the connection was made.
    assert!(!key_file.exists());

    assert_eq!(
        ask(&program, json!({"op": "ping", "ids": []})),
        json!({"ok": true, "results": {}})
    );

    let answer = ask(
        &program,
        json!({"op": "disable", "ids": ["HID\\a", "HID\\b", "HID\\zz"]}),
    );
    assert_eq!(
        answer,
        json!({"ok": false, "results": {
            "HID\\b": "refused: the journal has it as 'to be enabled'",
            "HID\\zz": "refused: not in the journal",
            "HID\\a": "done",
        }})
    );
    assert_eq!(
        devices.calls(),
        vec![("disable".to_owned(), "HID\\a".to_owned())]
    );

    // Gremlin updates the journal; the helper reads it afresh for the next request.
    std::fs::write(
        &journal,
        json!({"HID\\a": {"state": "disabled"}}).to_string(),
    )
    .unwrap();
    let answer = ask(&program, json!({"op": "disable", "ids": ["HID\\a"]}));
    assert_eq!(
        answer,
        json!({"ok": false, "results": {"HID\\a": "refused: the journal has it as 'disabled'"}})
    );
    assert_eq!(devices.calls().len(), 1);

    // A frame that is not a JSON object gets "bad request" and the session goes on.
    program.write_raw(&raw_frame(b"[1,2]"), WAIT).unwrap();
    let bad = program.recv(Some(WAIT), FRAME_HARD_CAP).unwrap();
    assert_eq!(
        Value::Object(bad),
        json!({"ok": false, "results": {}, "error": "bad request"})
    );
    program.write_raw(&raw_frame(b"not json"), WAIT).unwrap();
    assert_eq!(
        program.recv(Some(WAIT), FRAME_HARD_CAP).unwrap()["error"],
        "bad request"
    );
    assert_eq!(
        ask(&program, json!({"op": "format", "ids": []})),
        json!({"ok": false, "results": {}, "error": "unknown operation"})
    );
    // A list, dict or number op answers like any unknown operation (the old program's handle matches).
    for op in [json!([1]), json!({"a": 1}), json!(5), Value::Null] {
        assert_eq!(
            ask(&program, json!({"op": op, "ids": ["X"]})),
            json!({"ok": false, "results": {"X": "refused: unknown operation"},
                   "error": "unknown operation"})
        );
    }

    assert_eq!(
        ask(&program, json!({"op": "quit"})),
        json!({"ok": true, "results": {}})
    );
    assert_eq!(done_rx.recv_timeout(WAIT).unwrap(), 0);
    // The helper closed its end.
    let after = program
        .recv(Some(Duration::from_secs(2)), FRAME_HARD_CAP)
        .unwrap_err();
    assert!(
        matches!(after.code, PipeErrorCode::Closed | PipeErrorCode::OsError),
        "{after:?}"
    );
}

#[test]
fn the_helper_ends_when_the_parent_is_gone() {
    let dir = temp_dir("parent");
    let journal = dir.join("devices.json");
    let name = format!("{PIPE_PREFIX}{}", &new_nonce().unwrap()[..16]);
    let listener = Arc::new(Listener::new(&name, KEY, "helper", false).unwrap());
    let accepted = accept_in_thread(&listener);
    let conn = gremlin_os_win::pipe::connect(&name, KEY, "helper", WAIT, Some(std::process::id()))
        .unwrap();
    let program = accepted.recv_timeout(WAIT).unwrap().unwrap().unwrap();

    let alive = Arc::new(AtomicBool::new(true));
    let (tx, rx) = channel();
    {
        let alive = Arc::clone(&alive);
        threads::start(
            "helper test serve",
            move || {
                let devices = FakeDevices::default();
                let check = || alive.load(Ordering::SeqCst);
                let end = serve(&conn, &journal, &devices, &check, Duration::from_millis(50));
                let _ = tx.send(end);
            },
            None,
        )
        .unwrap();
    }
    // Still serving while the parent lives.
    assert_eq!(
        ask(&program, json!({"op": "ping"})),
        json!({"ok": true, "results": {}})
    );
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    alive.store(false, Ordering::SeqCst);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), End::ParentGone);
}

#[test]
fn the_helper_ends_when_the_connection_closes() {
    let dir = temp_dir("closed");
    let journal = dir.join("devices.json");
    let name = format!("{PIPE_PREFIX}{}", &new_nonce().unwrap()[..16]);
    let listener = Arc::new(Listener::new(&name, KEY, "helper", false).unwrap());
    let accepted = accept_in_thread(&listener);
    let conn = gremlin_os_win::pipe::connect(&name, KEY, "helper", WAIT, Some(std::process::id()))
        .unwrap();
    let program = accepted.recv_timeout(WAIT).unwrap().unwrap().unwrap();
    let (tx, rx) = channel();
    threads::start(
        "helper test serve",
        move || {
            let devices = FakeDevices::default();
            let end = serve(
                &conn,
                &journal,
                &devices,
                &|| true,
                Duration::from_millis(50),
            );
            let _ = tx.send(end);
        },
        None,
    )
    .unwrap();
    // Dropping the program's end closes the pipe handle.
    drop(program);
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), End::Closed);
}

/// A link that never gets a request: for the parent check and the start-up exit codes.
struct SilentLink;

impl Link for SilentLink {
    fn recv(&self, _: Duration) -> Result<Frame, PipeError> {
        Err(PipeError::new(PipeErrorCode::Timeout, "nothing"))
    }
    fn send(&self, _: &Frame) -> Result<(), PipeError> {
        Ok(())
    }
    fn close(&self) {}
}

#[test]
fn a_fake_parent_check_ends_the_loop_after_a_few_looks() {
    let looks = std::cell::Cell::new(0);
    let check = || {
        looks.set(looks.get() + 1);
        looks.get() < 4
    };
    let devices = FakeDevices::default();
    let end = serve(
        &SilentLink,
        std::path::Path::new("none"),
        &devices,
        &check,
        Duration::from_millis(1),
    );
    assert_eq!(end, End::ParentGone);
    assert_eq!(looks.get(), 4);
}

/// Hands the serve loop a fixed list of receive results, then "closed"; keeps what it sent.
struct ScriptedLink {
    incoming: std::sync::Mutex<std::collections::VecDeque<Result<Frame, PipeError>>>,
    sent: std::sync::Mutex<Vec<Frame>>,
}

impl Link for ScriptedLink {
    fn recv(&self, _timeout: Duration) -> Result<Frame, PipeError> {
        self.incoming
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(PipeError::new(PipeErrorCode::Closed, "closed")))
    }
    fn send(&self, frame: &Frame) -> Result<(), PipeError> {
        self.sent.lock().unwrap().push(frame.clone());
        Ok(())
    }
    fn close(&self) {}
}

/// 12 helper protocol: a frame over the size limit (the pipe's `TooLarge`) gets "bad request",
/// like a frame that is not JSON (`BadFrame`), and the session goes on to the next request.
#[test]
fn an_oversize_or_unreadable_frame_gets_bad_request_and_the_session_goes_on() {
    let link = ScriptedLink {
        incoming: std::sync::Mutex::new(
            [
                Err(PipeError::new(PipeErrorCode::TooLarge, "frame too large")),
                Err(PipeError::new(PipeErrorCode::BadFrame, "frame is not JSON")),
                Ok(frame(json!({"op": "quit"}))),
            ]
            .into(),
        ),
        sent: std::sync::Mutex::default(),
    };
    let devices = FakeDevices::default();
    let end = serve(
        &link,
        std::path::Path::new("none"),
        &devices,
        &|| true,
        Duration::from_millis(1),
    );
    assert_eq!(end, End::Quit);
    let bad = json!({"ok": false, "results": {}, "error": "bad request"});
    let sent: Vec<Value> = link
        .sent
        .lock()
        .unwrap()
        .iter()
        .cloned()
        .map(Value::Object)
        .collect();
    assert_eq!(
        sent,
        vec![bad.clone(), bad, json!({"ok": true, "results": {}})]
    );
    assert!(devices.calls().is_empty());
}

#[test]
fn start_up_exit_codes() {
    let dir = temp_dir("exit");
    let journal = dir.join("devices.json");
    let devices = FakeDevices::default();
    let alive = || false;
    let fails = |code: PipeErrorCode| {
        move |_: &str, _: &[u8], _: u32| -> Result<Box<dyn Link>, PipeError> {
            Err(PipeError::new(code, "pipe protocol 1 expected, got 2"))
        }
    };
    let ok_link = |_: &str, _: &[u8], _: u32| -> Result<Box<dyn Link>, PipeError> {
        Ok(Box::new(SilentLink))
    };

    // A missing key file, an empty key file.
    let key = dir.join("k");
    let deps = PipeDeps {
        connect: &ok_link,
        runner: &devices,
        parent_alive: &alive,
        poll: Duration::from_millis(1),
    };
    assert_eq!(pipe_mode("x", &journal, &key, 1, &deps), 2);
    std::fs::write(&key, b"").unwrap();
    assert_eq!(pipe_mode("x", &journal, &key, 1, &deps), 2);
    assert!(!key.exists());
    // A version mismatch and any other connect failure exit 3; the key is gone either way.
    std::fs::write(&key, KEY).unwrap();
    let mismatch = fails(PipeErrorCode::VersionMismatch);
    let deps = PipeDeps {
        connect: &mismatch,
        runner: &devices,
        parent_alive: &alive,
        poll: Duration::from_millis(1),
    };
    assert_eq!(pipe_mode("x", &journal, &key, 1, &deps), 3);
    assert!(!key.exists());
    std::fs::write(&key, KEY).unwrap();
    let refused = fails(PipeErrorCode::AuthFailed);
    let deps = PipeDeps {
        connect: &refused,
        runner: &devices,
        parent_alive: &alive,
        poll: Duration::from_millis(1),
    };
    assert_eq!(pipe_mode("x", &journal, &key, 1, &deps), 3);
    // A connected link whose parent is already gone ends the session at once with 0.
    std::fs::write(&key, KEY).unwrap();
    let deps = PipeDeps {
        connect: &ok_link,
        runner: &devices,
        parent_alive: &alive,
        poll: Duration::from_millis(1),
    };
    assert_eq!(pipe_mode("x", &journal, &key, 1, &deps), 0);
}

#[test]
fn a_helper_started_for_another_parent_is_refused_by_the_pipe() {
    // The server of the pipe must be the parent process: a wrong expected pid fails.
    let name = format!("{PIPE_PREFIX}{}", &new_nonce().unwrap()[..16]);
    let listener = Arc::new(Listener::new(&name, KEY, "helper", false).unwrap());
    let _accepted = accept_in_thread(&listener);
    let wrong = std::process::id().wrapping_add(1);
    let error = real_connect(&name, KEY, wrong).err().unwrap();
    assert_eq!(error.code, PipeErrorCode::WrongProcess);
}
