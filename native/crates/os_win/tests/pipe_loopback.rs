// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-pipe 1 over a real named pipe in this process (Rust to Rust); the
//! Rust twin of the loopback part of test/unit/test_pipe_wire.py.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::threads;
use gremlin_core::wire::{Frame, PipeError, PipeErrorCode, FRAME_HARD_CAP, IO_TIMEOUT};
use gremlin_os_win::pipe::{connect, new_nonce, write_private_file, Connection, Listener};
use serde_json::json;

const KEY: &[u8] = b"0123456789abcdef0123456789abcdef";
const WAIT: Duration = Duration::from_secs(10);

fn name() -> String {
    format!("gremlin-wire-rs-test-{}", &new_nonce().unwrap()[..16])
}

fn frame(v: serde_json::Value) -> Frame {
    v.as_object().unwrap().clone()
}

type Accepted = Result<Option<Connection>, PipeError>;

/// Runs one accept on a named thread; the result comes back on the channel.
fn accept_in_thread(
    l: &Arc<Listener>,
    stop: &Arc<AtomicBool>,
    timeout: Option<Duration>,
    pid: Option<u32>,
) -> Receiver<Accepted> {
    let (tx, rx) = channel();
    let l = Arc::clone(l);
    let stop = Arc::clone(stop);
    threads::start(
        "pipe test accept",
        move || {
            let _ = tx.send(l.accept(&stop, timeout, pid));
        },
        None,
    )
    .unwrap();
    rx
}

/// Waits (bounded by `WAIT`) until the listener's accept holds its waiting
/// instance, so a following close or stop is seen by that accept.
fn wait_accepting(l: &Listener) {
    let clock = SystemClock;
    let end = clock.monotonic() + WAIT;
    while !l.is_accepting() {
        assert!(clock.monotonic() < end, "the accept did not start");
        clock.sleep(Duration::from_millis(1));
    }
}

fn pair(link: &str) -> (Arc<Listener>, Connection, Connection) {
    let n = name();
    let l = Arc::new(Listener::new(&n, KEY, link, false).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let rx = accept_in_thread(&l, &stop, Some(WAIT), None);
    let client = connect(&n, KEY, link, WAIT, Some(std::process::id())).unwrap();
    let server = rx.recv_timeout(WAIT).unwrap().unwrap().unwrap();
    (l, server, client)
}

#[test]
fn round_trip() {
    let (_l, server, client) = pair("control");
    assert_eq!(server.peer_pid, std::process::id());
    assert_eq!(client.peer_pid, std::process::id());
    let msg = frame(json!({"call": "hello", "t": "é€", "n": [1, 2.5, null, false]}));
    client.send(&msg, IO_TIMEOUT).unwrap();
    assert_eq!(server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap(), msg);
    server
        .send(&frame(json!({"ok": true})), IO_TIMEOUT)
        .unwrap();
    assert_eq!(client.recv(Some(WAIT), FRAME_HARD_CAP).unwrap()["ok"], true);
}

#[test]
fn several_clients_in_turn() {
    let n = name();
    let l = Arc::new(Listener::new(&n, KEY, "helper", true).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    for i in 0..3 {
        let rx = accept_in_thread(&l, &stop, Some(WAIT), None);
        let c = connect(&n, KEY, "helper", WAIT, None).unwrap();
        let s = rx.recv_timeout(WAIT).unwrap().unwrap().unwrap();
        c.send(&frame(json!({ "i": i })), IO_TIMEOUT).unwrap();
        assert_eq!(s.recv(Some(WAIT), FRAME_HARD_CAP).unwrap()["i"], i);
    }
}

fn failed_handshake(client_key: &[u8], client_link: &str) -> (PipeError, PipeError) {
    let n = name();
    let l = Arc::new(Listener::new(&n, KEY, "control", false).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let rx = accept_in_thread(&l, &stop, Some(WAIT), None);
    let client_err = connect(&n, client_key, client_link, WAIT, None).unwrap_err();
    let server_err = rx.recv_timeout(WAIT).unwrap().unwrap_err();
    // The listener stays usable.
    let rx = accept_in_thread(&l, &stop, Some(WAIT), None);
    let c = connect(&n, KEY, "control", WAIT, None).unwrap();
    assert!(rx.recv_timeout(WAIT).unwrap().unwrap().is_some());
    drop(c);
    (client_err, server_err)
}

#[test]
fn wrong_key_auth_failed() {
    let (c, s) = failed_handshake(b"another key", "control");
    assert_eq!(c.code, PipeErrorCode::AuthFailed);
    assert_eq!(c.message, "the key check failed");
    assert_eq!(s.code, PipeErrorCode::AuthFailed);
}

#[test]
fn wrong_link_auth_failed() {
    let (c, s) = failed_handshake(KEY, "helper");
    assert_eq!(c.code, PipeErrorCode::AuthFailed);
    assert_eq!(s.code, PipeErrorCode::AuthFailed);
}

#[test]
fn too_large_within_cap_keeps_connection() {
    let (_l, server, client) = pair("control");
    let big = frame(json!({"x": "a".repeat(5000)}));
    client.send(&big, IO_TIMEOUT).unwrap();
    client
        .send(&frame(json!({"after": 1})), IO_TIMEOUT)
        .unwrap();
    let e = server.recv(Some(WAIT), 1000).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::TooLarge);
    assert!(!server.is_closed());
    assert_eq!(server.recv(Some(WAIT), 1000).unwrap()["after"], 1);
}

#[test]
fn over_hard_cap_closes() {
    let (_l, server, client) = pair("control");
    let header = u32::try_from(FRAME_HARD_CAP + 1).unwrap().to_be_bytes();
    client.write_raw(&header, IO_TIMEOUT).unwrap();
    let e = server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::TooLarge);
    assert!(server.is_closed());
}

/// A frame whose length arrived but whose body did not: after IO_TIMEOUT the
/// receive fails with a timeout and the connection closes. Takes about 5 s
/// (IO_TIMEOUT is fixed), and is bounded by the checks on the elapsed time.
#[test]
fn partial_frame_times_out_and_closes() {
    let (_l, server, client) = pair("control");
    let mut data = 100u32.to_be_bytes().to_vec();
    data.extend_from_slice(br#"{"a":"#);
    client.write_raw(&data, IO_TIMEOUT).unwrap();
    let clock = SystemClock;
    let start = clock.monotonic();
    let e = server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap_err();
    let took = clock.monotonic() - start;
    assert_eq!(e.code, PipeErrorCode::Timeout);
    assert!(server.is_closed());
    assert!(took >= IO_TIMEOUT - Duration::from_millis(500), "{took:?}");
    assert!(took < IO_TIMEOUT + Duration::from_secs(3), "{took:?}");
}

#[test]
fn bad_frame_keeps_connection() {
    let (_l, server, client) = pair("control");
    for body in [&b"[1,2]"[..], b"not json", b"\xff\xfe"] {
        let mut data = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
        data.extend_from_slice(body);
        client.write_raw(&data, IO_TIMEOUT).unwrap();
        let e = server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap_err();
        assert_eq!(e.code, PipeErrorCode::BadFrame);
    }
    client.send(&frame(json!({"ok": 1})), IO_TIMEOUT).unwrap();
    assert_eq!(server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap()["ok"], 1);
}

#[test]
fn recv_timeout_keeps_connection() {
    let (_l, server, client) = pair("control");
    let e = server
        .recv(Some(Duration::from_millis(150)), FRAME_HARD_CAP)
        .unwrap_err();
    assert_eq!(e.code, PipeErrorCode::Timeout);
    assert!(!server.is_closed());
    client
        .send(&frame(json!({"late": true})), IO_TIMEOUT)
        .unwrap();
    assert_eq!(
        server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap()["late"],
        true
    );
}

#[test]
fn close_from_other_thread_wakes_recv() {
    let (_l, server, _client) = pair("control");
    let server = Arc::new(server);
    let (tx, rx) = channel();
    let s2 = Arc::clone(&server);
    threads::start(
        "pipe test recv",
        move || {
            let _ = tx.send(s2.recv(None, FRAME_HARD_CAP));
        },
        None,
    )
    .unwrap();
    // Nothing arrives within this wait, so the thread is inside recv.
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    server.close();
    let e = rx.recv_timeout(WAIT).unwrap().unwrap_err();
    assert_eq!(e.code, PipeErrorCode::Closed);
}

#[test]
fn peer_close_seen_as_closed() {
    let (_l, server, client) = pair("control");
    drop(client);
    let e = server.recv(Some(WAIT), FRAME_HARD_CAP).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::Closed);
}

#[test]
fn accept_stop_timeout_and_close() {
    let n = name();
    let l = Arc::new(Listener::new(&n, KEY, "control", false).unwrap());
    let stop = Arc::new(AtomicBool::new(true));
    assert!(l.accept(&stop, None, None).unwrap().is_none());
    let go = Arc::new(AtomicBool::new(false));
    assert!(l
        .accept(&go, Some(Duration::from_millis(150)), None)
        .unwrap()
        .is_none());
    let rx = accept_in_thread(&l, &go, None, None);
    wait_accepting(&l);
    // No timeout and no stop: the accept doesn't end on its own.
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    l.close();
    assert!(rx.recv_timeout(WAIT).unwrap().unwrap().is_none());
    // An accept that starts after the close fails at once, as in Python.
    let e = l.accept(&go, None, None).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::Closed);
}

#[test]
fn second_listener_same_name_fails() {
    let n = name();
    let _l = Listener::new(&n, KEY, "control", false).unwrap();
    let e = Listener::new(&n, KEY, "control", false).err().unwrap();
    assert_eq!(e.code, PipeErrorCode::OsError);
}

#[test]
fn connect_without_server() {
    let e = connect(&name(), KEY, "control", Duration::from_secs(1), None).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::OsError);
    assert!(e.message.starts_with("no pipe named"));
}

#[test]
fn expect_pid_mismatch_both_sides() {
    let n = name();
    let l = Arc::new(Listener::new(&n, KEY, "control", false).unwrap());
    let stop = Arc::new(AtomicBool::new(false));
    let rx = accept_in_thread(&l, &stop, Some(WAIT), Some(4));
    let _ = connect(&n, KEY, "control", WAIT, None);
    // Longer than the accept's own timeout, so the accept answers first.
    let e = rx.recv_timeout(WAIT * 2).unwrap().unwrap_err();
    assert_eq!(e.code, PipeErrorCode::WrongProcess);

    let rx = accept_in_thread(&l, &stop, Some(WAIT), None);
    let e = connect(&n, KEY, "control", WAIT, Some(4)).unwrap_err();
    assert_eq!(e.code, PipeErrorCode::WrongProcess);
    let _ = rx.recv_timeout(WAIT);
}

#[test]
fn private_file_written_and_replaced() {
    let dir = std::env::temp_dir().join(format!("gremlin-wire-{}", &new_nonce().unwrap()[..12]));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("endpoint.json");
    write_private_file(&path, b"first").unwrap();
    write_private_file(&path, b"second").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"second");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert_eq!(left.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn pipe_sddl_user_and_admins() {
    let sid = gremlin_os_win::pipe::current_user_sid().unwrap();
    assert!(sid.starts_with("S-1-5-"));
    assert_eq!(
        gremlin_os_win::pipe::pipe_sddl(false).unwrap(),
        format!("D:P(A;;GA;;;{sid})")
    );
    assert_eq!(
        gremlin_os_win::pipe::pipe_sddl(true).unwrap(),
        format!("D:P(A;;GA;;;{sid})(A;;GA;;;BA)")
    );
}
