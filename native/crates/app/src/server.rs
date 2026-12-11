// SPDX-License-Identifier: GPL-3.0-only

//! The control pipe (Python `control_api._Server`, spec 13 S1-S12): `api/endpoint.json` in
//! the user folder and a gremlin-pipe server whose requests `core::control` answers.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::control::{
    error_answer, Code, ControlApi, IDLE, MAX_CONNECTIONS, MAX_REQUEST_BYTES, PROTOCOL_VERSION,
};
use gremlin_core::stores::Endpoint;
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_core::wire::{self, PipeErrorCode, IO_TIMEOUT};
use gremlin_os_win::pipe::{self, Connection, Listener};
use serde_json::Value;

/// The handshake's link name for control clients (`gremlin_ctl/client.py` LINK).
pub const LINK: &str = "control";
pub const ENDPOINT_FOLDER: &str = "api";
pub const ENDPOINT_NAME: &str = "endpoint.json";

/// How long one accept waits before it looks at the stop flag again.
const ACCEPT_SLICE: Duration = Duration::from_secs(1);
/// The pause after an OS error in accept, so a repeating fault is no busy loop.
const FAULT_PAUSE: Duration = Duration::from_millis(100);

type Conns = Arc<Mutex<Vec<Arc<Connection>>>>;

/// The open pipe: its accept thread, the connections it serves and the endpoint file.
pub struct Server {
    listener: Arc<Listener>,
    stop: Arc<AtomicBool>,
    conns: Conns,
    endpoint: PathBuf,
}

/// `<user folder>/api/endpoint.json`.
pub fn endpoint_path(user_folder: &Path) -> PathBuf {
    user_folder.join(ENDPOINT_FOLDER).join(ENDPOINT_NAME)
}

impl Server {
    /// Opens the pipe, starts serving `api` and writes the endpoint file (readable by the
    /// user only, written whole then moved into place).
    pub fn start(api: Arc<ControlApi>, user_folder: &Path) -> Result<Self, String> {
        let name: String = pipe::new_nonce()
            .map_err(|e| e.to_string())?
            .chars()
            .take(32)
            .collect();
        let endpoint = Endpoint {
            address: wire::pipe_path(&name),
            key: pipe::new_nonce().map_err(|e| e.to_string())?,
            version: i64::try_from(PROTOCOL_VERSION).unwrap_or(i64::MAX),
            pid: i64::from(std::process::id()),
        };
        let key = endpoint
            .key_bytes()
            .ok_or_else(|| "the pipe key is not hex".to_string())?;
        let listener =
            Arc::new(Listener::new(&name, &key, LINK, false).map_err(|e| e.to_string())?);
        let server = Self {
            listener,
            stop: Arc::new(AtomicBool::new(false)),
            conns: Arc::default(),
            endpoint: endpoint_path(user_folder),
        };
        let (listener, stop, conns) = (
            Arc::clone(&server.listener),
            Arc::clone(&server.stop),
            Arc::clone(&server.conns),
        );
        let (stop_l, stop_f) = (Arc::clone(&server.listener), Arc::clone(&server.stop));
        threads::start(
            "Control API",
            move || accept_loop(&listener, &stop, &conns, &api),
            Some(Box::new(move || {
                stop_f.store(true, Ordering::SeqCst);
                stop_l.close();
            })),
        )
        .map_err(|e| e.to_string())?;
        if let Err(error) = write_endpoint(&server.endpoint, &endpoint) {
            server.close();
            return Err(format!("endpoint.json could not be written: {error}"));
        }
        Ok(server)
    }

    /// Closes the pipe and every connection and removes the endpoint file; returns at once.
    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.listener.close();
        for conn in lock(&self.conns).iter() {
            conn.close();
        }
        remove_file(&self.endpoint);
    }
}

fn remove_file(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            log::warn!(target: "system", "API: {} could not be removed: {e}", path.display());
        }
    }
}

fn write_endpoint(path: &Path, endpoint: &Endpoint) -> Result<(), String> {
    let folder = path
        .parent()
        .ok_or_else(|| "the endpoint path has no folder".to_string())?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    // One left by a program that ended badly.
    remove_file(path);
    let temp = path.with_file_name(format!("{ENDPOINT_NAME}.tmp"));
    remove_file(&temp);
    pipe::write_private_file(&temp, endpoint.write().as_bytes()).map_err(|e| e.to_string())?;
    // A rename keeps the file's access list.
    fs::rename(&temp, path).map_err(|e| e.to_string())
}

fn accept_loop(listener: &Listener, stop: &Arc<AtomicBool>, conns: &Conns, api: &Arc<ControlApi>) {
    let pause = Event::new();
    while !stop.load(Ordering::SeqCst) {
        let conn = match listener.accept(stop, Some(ACCEPT_SLICE), None) {
            Ok(None) => {
                if listener.is_closed() {
                    return;
                }
                continue;
            }
            Ok(Some(conn)) => Arc::new(conn),
            Err(error) => {
                // One client failed the handshake (or left during it); the listener goes on.
                if stop.load(Ordering::SeqCst) || listener.is_closed() {
                    return;
                }
                log::warn!(target: "system", "API: a connection was refused ({})", error.code);
                if error.code == PipeErrorCode::OsError {
                    pause.wait_timeout(FAULT_PAUSE);
                }
                continue;
            }
        };
        let full = {
            let mut list = lock(conns);
            list.retain(|c| !c.is_closed());
            let full = list.len() >= MAX_CONNECTIONS;
            if !full {
                list.push(Arc::clone(&conn));
            }
            full
        };
        if full {
            log::warn!(target: "system", "API: a connection was refused (too many at once)");
            conn.close();
            continue;
        }
        let (served, closer, api, stop) = (
            Arc::clone(&conn),
            Arc::clone(&conn),
            Arc::clone(api),
            Arc::clone(stop),
        );
        let started = threads::start(
            "Control API connection",
            move || {
                serve(&served, &api, &stop);
                served.close();
            },
            Some(Box::new(move || closer.close())),
        );
        if let Err(error) = started {
            log::warn!(target: "system", "API: a connection could not be served: {error}");
            conn.close();
        }
    }
}

/// One connection: one request at a time until it closes, idles or the server stops.
fn serve(conn: &Connection, api: &ControlApi, stop: &AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        let reply = match conn.recv(Some(IDLE), MAX_REQUEST_BYTES) {
            Ok(frame) => api.handle_request(&Value::Object(frame)),
            // Over 1 MB or not a JSON object: answered, the connection stays open (S9).
            Err(error) if error.code == PipeErrorCode::TooLarge => {
                log::warn!(target: "system", "API: a request over 1 MB was refused");
                error_answer("The request is over 1 MB.", Code::TooLarge)
            }
            Err(error) if error.code == PipeErrorCode::BadFrame => {
                error_answer("The request isn't JSON.", Code::BadArgs)
            }
            Err(_) => return,
        };
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let Value::Object(frame) = reply else {
            return;
        };
        if conn.send(&frame, IO_TIMEOUT).is_err() {
            return;
        }
    }
}
