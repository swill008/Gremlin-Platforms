// SPDX-License-Identifier: GPL-3.0-only

//! The control pipe (spec 13 S1-S12): `api/endpoint.json` in
//! the user folder and a gremlin-pipe server whose requests `core::control` answers; and
//! its switch ([`ControlSwitch`], `control_api.start` / `apply` / `stop`): the pipe is open
//! while Options > General > "Allow control from other programs" is on (test mode: always,
//! 13 S32), and follows the setting's changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::config::Value as Setting;
use gremlin_core::control::{
    error_answer, Code, ControlApi, IDLE, MAX_CONNECTIONS, MAX_REQUEST_BYTES, PROTOCOL_VERSION,
};
use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::stores::Endpoint;
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_core::wire::{self, PipeErrorCode, IO_TIMEOUT};
use gremlin_os_win::pipe::{self, Connection, Listener};
use serde_json::Value;

/// The handshake's link name for control clients.
pub const LINK: &str = "control";
pub const ENDPOINT_FOLDER: &str = "api";
pub const ENDPOINT_NAME: &str = "endpoint.json";

/// How long one accept waits before it looks at the stop flag again.
const ACCEPT_SLICE: Duration = Duration::from_secs(1);
/// The start of [`Server::start`]'s error when only the endpoint file failed.
const ENDPOINT_FAILED: &str = "endpoint.json could not be written";
/// The pause after an OS error in accept, so a repeating fault is no busy loop.
const FAULT_PAUSE: Duration = Duration::from_millis(100);

/// The connections being served. The list does not own them: each is owned by its serving
/// thread, so its pipe handle closes as soon as that thread ends (the idle limit, a bad frame,
/// the other end gone) and the client's next write or read is told at once (13 S9, S159).
type Conns = Arc<Mutex<Vec<Weak<Connection>>>>;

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
        Self::start_with_idle(api, user_folder, IDLE)
    }

    /// [`Server::start`] where a connection with no request for `idle` is ended (the program
    /// uses [`IDLE`]; tests a short one).
    pub(crate) fn start_with_idle(
        api: Arc<ControlApi>,
        user_folder: &Path,
        idle: Duration,
    ) -> Result<Self, String> {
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
            move || accept_loop(&listener, &stop, &conns, &api, idle),
            Some(Box::new(move || {
                stop_f.store(true, Ordering::SeqCst);
                stop_l.close();
            })),
        )
        .map_err(|e| e.to_string())?;
        if let Err(error) = write_endpoint(&server.endpoint, &endpoint) {
            server.close();
            return Err(format!("{ENDPOINT_FAILED}: {error}"));
        }
        Ok(server)
    }

    /// Closes the pipe and every connection still served and removes the endpoint file;
    /// returns at once.
    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.listener.close();
        let live: Vec<Arc<Connection>> =
            lock(&self.conns).iter().filter_map(Weak::upgrade).collect();
        for conn in live {
            conn.close();
        }
        remove_file(&self.endpoint);
    }
}

/// `control_api.SWITCH_KEY`.
pub const SWITCH_KEY: (&str, &str, &str) = ("global", "control", "allow-other-programs");

/// An open pipe as the switch sees it.
pub trait OpenPipe: Send + Sync {
    fn close(&self);
}

impl OpenPipe for Server {
    fn close(&self) {
        Server::close(self);
    }
}

/// Opens the pipe (`control_api._open`'s server and endpoint file).
pub type PipeOpener = Box<dyn Fn() -> Result<Box<dyn OpenPipe>, String> + Send + Sync>;

#[derive(Default)]
struct SwitchState {
    started: bool,
    watching: Option<SubscriptionId>,
    server: Option<Box<dyn OpenPipe>>,
    /// An `apply` is opening the pipe outside the lock.
    opening: bool,
}

/// `control_api.start` / `apply` / `stop`: the pipe follows the switch.
pub struct ControlSwitch {
    open: PipeOpener,
    config: Arc<dyn ConfigOwner>,
    notices: Arc<dyn NoticeHub>,
    endpoint: PathBuf,
    /// Test mode counts as on (13 S32), the saved setting unchanged.
    test_mode: bool,
    /// Held while the pipe opens or closes, never while a notice is sent.
    state: Mutex<SwitchState>,
    me: std::sync::Weak<ControlSwitch>,
}

impl ControlSwitch {
    /// The switch over the real pipe serving `api`.
    pub(crate) fn new(
        api: Arc<ControlApi>,
        config: Arc<dyn ConfigOwner>,
        notices: Arc<dyn NoticeHub>,
        user_folder: PathBuf,
        test_mode: bool,
    ) -> Arc<Self> {
        let folder = user_folder.clone();
        let open: PipeOpener = Box::new(move || {
            Server::start(Arc::clone(&api), &folder).map(|s| Box::new(s) as Box<dyn OpenPipe>)
        });
        Self::with_opener(open, config, notices, &user_folder, test_mode)
    }

    pub(crate) fn with_opener(
        open: PipeOpener,
        config: Arc<dyn ConfigOwner>,
        notices: Arc<dyn NoticeHub>,
        user_folder: &Path,
        test_mode: bool,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            open,
            config,
            notices,
            endpoint: endpoint_path(user_folder),
            test_mode,
            state: Mutex::default(),
            me: me.clone(),
        })
    }

    /// `allowed`: the switch is on (false when it can't be read); test mode is on.
    pub fn allowed(&self) -> bool {
        if self.test_mode {
            return true;
        }
        let (s, g, n) = SWITCH_KEY;
        matches!(self.config.value(s, g, n), Ok(Setting::Bool(true)))
    }

    /// `start`: at program start the pipe opens while the switch is on, and follows it
    /// (`configChanged`) until [`ControlSwitch::stop`].
    pub fn start(&self) {
        let subscribe = {
            let mut state = lock(&self.state);
            state.started = true;
            state.watching.is_none()
        };
        if subscribe {
            let weak = self.me.clone();
            let id = self.notices.subscribe(
                Topic::ConfigChanged,
                Delivery::Auto,
                Arc::new(move |_| {
                    if let Some(me) = weak.upgrade() {
                        me.apply();
                    }
                }),
            );
            lock(&self.state).watching = Some(id);
        }
        self.apply();
    }

    /// `apply`: opens or closes the pipe to match the switch.
    ///
    /// The open (pipe, endpoint.json) runs outside the state lock: `opening` marks it under the
    /// lock so a second `apply` does not open twice, and the result is recorded under the lock
    /// again, after the switch is read once more (a `stop` or an off-switch in between wins).
    pub fn apply(&self) {
        let allowed = self.allowed();
        let open_now = {
            let mut state = lock(&self.state);
            let want = state.started && allowed;
            if want && state.server.is_none() {
                if state.opening {
                    return;
                }
                state.opening = true;
                true
            } else {
                if !want && state.server.is_some() {
                    Self::close_server(&mut state, &self.endpoint);
                } else if !want {
                    // One left by a program that ended badly.
                    remove_file(&self.endpoint);
                }
                false
            }
        };
        if !open_now {
            return;
        }
        let opened = (self.open)();
        let allowed = self.allowed();
        let mut state = lock(&self.state);
        state.opening = false;
        match opened {
            Ok(server) => {
                state.server = Some(server);
                if state.started && allowed {
                    log::warn!(target: "system", "API: control from other programs is on (pipe open)");
                } else {
                    // Switched off or stopped while it opened.
                    Self::close_server(&mut state, &self.endpoint);
                }
            }
            Err(error) => {
                let what = if error.starts_with(ENDPOINT_FAILED) {
                    "API: endpoint.json could not be written"
                } else {
                    "API: the pipe could not open"
                };
                log::error!(target: "system", "{what}\n{error}");
            }
        }
    }

    /// `stop`: at quit the pipe closes and endpoint.json goes.
    pub fn stop(&self) {
        let watching = {
            let mut state = lock(&self.state);
            state.started = false;
            state.watching.take()
        };
        if let Some(id) = watching {
            self.notices.unsubscribe(id);
        }
        let mut state = lock(&self.state);
        Self::close_server(&mut state, &self.endpoint);
    }

    /// The pipe is open (`running`).
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn running(&self) -> bool {
        lock(&self.state).server.is_some()
    }

    fn close_server(state: &mut SwitchState, endpoint: &Path) {
        if let Some(server) = state.server.take() {
            server.close();
            log::warn!(target: "system", "API: control from other programs is off (pipe closed)");
        }
        remove_file(endpoint);
    }
}

impl crate::runtime::Part for ControlSwitch {
    /// Starts the control API.
    fn start(&self) -> std::result::Result<(), String> {
        ControlSwitch::start(self);
        Ok(())
    }

    /// `control_api.stop` (S10).
    fn stop(&self, _limit: Duration) -> std::result::Result<(), String> {
        ControlSwitch::stop(self);
        Ok(())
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

fn accept_loop(
    listener: &Listener,
    stop: &Arc<AtomicBool>,
    conns: &Conns,
    api: &Arc<ControlApi>,
    idle: Duration,
) {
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
            // Only connections still served count against the limit.
            list.retain(|w| w.upgrade().is_some_and(|c| !c.is_closed()));
            let full = list.len() >= MAX_CONNECTIONS;
            if !full {
                list.push(Arc::downgrade(&conn));
            }
            full
        };
        if full {
            log::warn!(target: "system", "API: a connection was refused (too many at once)");
            conn.close();
            continue;
        }
        // The serving thread owns the connection: when it ends, the connection drops there and
        // its pipe handle closes. The stop hook only refers to it.
        let (served, closer, api, stop) = (
            Arc::clone(&conn),
            Arc::downgrade(&conn),
            Arc::clone(api),
            Arc::clone(stop),
        );
        let started = threads::start(
            "Control API connection",
            move || {
                serve(&served, &api, &stop, idle);
                served.close();
            },
            Some(Box::new(move || {
                if let Some(conn) = closer.upgrade() {
                    conn.close();
                }
            })),
        );
        if let Err(error) = started {
            log::warn!(target: "system", "API: a connection could not be served: {error}");
            conn.close();
        }
    }
}

/// One connection: one request at a time until it closes, makes no request for `idle` or the
/// server stops.
fn serve(conn: &Connection, api: &ControlApi, stop: &AtomicBool, idle: Duration) {
    while !stop.load(Ordering::SeqCst) {
        let reply = match conn.recv(Some(idle), MAX_REQUEST_BYTES) {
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
        let sent = conn.send(&frame, IO_TIMEOUT).is_ok();
        // Work a call left for after its answer (program.exit's quit, 13 S61) runs now that
        // the answer is written, or couldn't be.
        api.answered();
        if !sent {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
