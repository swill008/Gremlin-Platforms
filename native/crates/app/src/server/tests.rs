// SPDX-License-Identifier: GPL-3.0-only

//! The control pipe's server over a real named pipe in this process: a connection the program
//! ends closes its pipe handle there and then, so the client is told at once instead of waiting
//! for an answer nobody will write (13 S9, S159).

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::wire::{Frame, PipeError, FRAME_HARD_CAP};

use super::*;
use crate::profile_host::tests::TempDir;

/// How long the client waits for an answer; a pipe handle the server keeps open ends in this
/// wait's `Timeout`.
const CLIENT_WAIT: Duration = Duration::from_secs(3);
/// "At once": well under [`CLIENT_WAIT`].
const AT_ONCE: Duration = Duration::from_secs(2);
const CONNECT_WAIT: Duration = Duration::from_secs(10);
/// The idle limit the idle test serves with.
const SHORT_IDLE: Duration = Duration::from_millis(300);

/// A started server in its own user folder, closed when the test ends (also when it fails).
struct Open {
    server: Server,
    dir: TempDir,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.server.close();
    }
}

fn start_server(
    tag: &str,
    start: impl FnOnce(Arc<ControlApi>, &Path) -> Result<Server, String>,
) -> Open {
    let dir = TempDir::new(tag);
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let server = start(api, dir.0.as_path()).unwrap();
    Open { server, dir }
}

/// Connects as a control client does: the address and key from `api/endpoint.json`.
fn connect(open: &Open) -> Connection {
    let text = fs::read_to_string(endpoint_path(&open.dir.0)).unwrap();
    let endpoint = Endpoint::read(&text).unwrap();
    let key = endpoint.key_bytes().unwrap();
    pipe::connect(
        &endpoint.address,
        &key,
        LINK,
        CONNECT_WAIT,
        Some(std::process::id()),
    )
    .unwrap()
}

fn hello() -> Frame {
    serde_json::json!({"call": "hello", "args": {}})
        .as_object()
        .unwrap()
        .clone()
}

/// One call as a client makes it (send, then wait for the answer): the error it ends in and
/// how long that took.
fn call_error(client: &Connection) -> (PipeError, Duration) {
    let clock = SystemClock;
    let started = clock.monotonic();
    let error = match client.send(&hello(), IO_TIMEOUT) {
        Err(error) => error,
        Ok(()) => client
            .recv(Some(CLIENT_WAIT), MAX_REQUEST_BYTES)
            .unwrap_err(),
    };
    (error, clock.monotonic() - started)
}

#[test]
fn a_connection_the_server_ends_is_seen_closed_by_the_client_at_once() {
    let open = start_server("control-pipe-ends", Server::start);
    let client = connect(&open);
    // A frame header over the hard cap: the server closes the connection, and its serving
    // thread ends once the refusal can't be sent.
    let size = u32::try_from(FRAME_HARD_CAP + 1).unwrap();
    client.write_raw(&size.to_be_bytes(), IO_TIMEOUT).unwrap();

    let clock = SystemClock;
    let started = clock.monotonic();
    let error = client
        .recv(Some(CLIENT_WAIT), MAX_REQUEST_BYTES)
        .unwrap_err();
    let took = clock.monotonic() - started;

    assert_eq!(error.code, PipeErrorCode::Closed, "{error:?}");
    assert!(took < AT_ONCE, "the client was told after {took:?}");
}

#[test]
fn an_idle_connection_is_closed_and_the_client_is_told_at_once() {
    let open = start_server("control-pipe-idle", |api, dir| {
        Server::start_with_idle(api, dir, SHORT_IDLE)
    });
    let client = connect(&open);
    SystemClock.sleep(SHORT_IDLE * 2);

    let (error, took) = call_error(&client);

    assert_eq!(error.code, PipeErrorCode::Closed, "{error:?}");
    assert!(took < AT_ONCE, "the client was told after {took:?}");
}

#[test]
fn closing_the_server_closes_a_connection_it_still_serves() {
    let open = start_server("control-pipe-close", Server::start);
    let client = connect(&open);
    client.send(&hello(), IO_TIMEOUT).unwrap();
    let answer = client.recv(Some(CLIENT_WAIT), MAX_REQUEST_BYTES).unwrap();
    assert_eq!(answer.get("ok"), Some(&Value::Bool(true)), "{answer:?}");

    open.server.close();
    let (error, took) = call_error(&client);

    assert_eq!(error.code, PipeErrorCode::Closed, "{error:?}");
    assert!(took < AT_ONCE, "the client was told after {took:?}");
}
