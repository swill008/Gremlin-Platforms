// SPDX-License-Identifier: GPL-3.0-only

//! Client for the control pipe. One call
//! at a time per connection: `{"call", "args"}` out, `{"ok", "result"}` or
//! `{"ok": false, "error", "code"}` back.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gremlin_core::pyjson;
use gremlin_core::wire::{Frame, PipeErrorCode, FRAME_HARD_CAP, IO_TIMEOUT, WIRE_VERSION};
use gremlin_os_win::pipe::{self, Connection};
use gremlin_os_win::process::process_alive;
use serde_json::{Map, Value};

pub(crate) use gremlin_core::json_value::truthy_opt as truthy;

pub const PROTOCOL_VERSION: u64 = 2;
pub const LINK: &str = "control";
/// The `client` each request carries, so the program's API row names this caller (13 S138).
pub const CLIENT: &str = "gremlin-ctl";
pub const USER_DATA_FOLDER: &str = "Gremlin Platforms";
/// Points the client at another endpoint.json (tests, a second user folder).
pub const ENDPOINT_ENV: &str = "GREMLIN_CTL_ENDPOINT";
/// The program answers within 10 s (30 s for long calls) or replies with an
/// error; this only covers a program that stopped answering altogether.
pub const DEFAULT_CALL_TIMEOUT_S: f64 = 40.0;
pub const CONNECT_TIMEOUT_S: f64 = 5.0;

pub const NOT_RUNNING_TEXT: &str = "Gremlin-Platforms isn't running";
pub const START_TEXT: &str = "Start Gremlin-Platforms and try again.";
pub const OFF_TEXT: &str = "Gremlin-Platforms isn't running, or control from other programs is off";
pub const TURN_ON_TEXT: &str = "Start Gremlin-Platforms and turn on Options \u{203a} General \u{203a} Control \u{203a} Allow control from other programs.";
/// The text for Ctrl-C during the call.
pub const INTERRUPTED_TEXT: &str = "Stopped. The call may have run.";
pub const STOPPED_TEXT: &str = "The program stopped answering, and the call may have run.";
pub const OUT_OF_DATE_TEXT: &str = "The endpoint file is out of date, so the program refused the connection. Turn Options \u{203a} General \u{203a} Control \u{203a} Allow control from other programs off and on again, or restart Gremlin-Platforms.";

fn not_running_text(reason: &str) -> String {
    if reason.is_empty() {
        format!("{NOT_RUNNING_TEXT}. {START_TEXT}")
    } else {
        format!("{NOT_RUNNING_TEXT} ({reason}). {START_TEXT}")
    }
}

fn off_text(reason: &str) -> String {
    if reason.is_empty() {
        format!("{OFF_TEXT}. {TURN_ON_TEXT}")
    } else {
        format!("{OFF_TEXT} ({reason}). {TURN_ON_TEXT}")
    }
}

/// Every error this module returns; `code()` is the error code (the program's
/// S25 code for `Call`, the client's own otherwise).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientError {
    /// The program couldn't be reached at the start (pipe gone or silent,
    /// endpoint file out of date).
    NotRunning(String),
    /// No endpoint file: not running or the switch is off.
    Off(String),
    /// The program speaks another protocol version.
    VersionMismatch(String),
    /// Reached, but stopped answering or closed during the call.
    StoppedAnswering(String),
    /// Ctrl-C while connecting or waiting for the answer; the call may have run.
    Interrupted,
    /// The program refused or failed the call.
    Call { text: String, code: String },
}

impl ClientError {
    pub fn code(&self) -> &str {
        match self {
            Self::NotRunning(_) => "not_running",
            Self::Off(_) => "control_off",
            Self::VersionMismatch(_) => "version_mismatch",
            Self::StoppedAnswering(_) | Self::Interrupted => "stopped_answering",
            Self::Call { code, .. } => code,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::NotRunning(t)
            | Self::Off(t)
            | Self::VersionMismatch(t)
            | Self::StoppedAnswering(t) => t,
            Self::Call { text, .. } => text,
            Self::Interrupted => INTERRUPTED_TEXT,
        }
    }

    fn call(text: impl Into<String>) -> Self {
        Self::Call {
            text: text.into(),
            code: "failed".into(),
        }
    }
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}

impl std::error::Error for ClientError {}

/// Where the program writes endpoint.json.
pub fn endpoint_path() -> PathBuf {
    if let Some(over) = std::env::var_os(ENDPOINT_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(over);
    }
    let home = std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_default();
    home.join(USER_DATA_FOLDER)
        .join("api")
        .join("endpoint.json")
}

/// The endpoint file's contents; `Off` when it is missing or unreadable.
pub fn read_endpoint(path: &Path) -> Result<Map<String, Value>, ClientError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ClientError::Off(off_text("")));
        }
        Err(e) => {
            // Plain words on the screen (question 22 a); no Python form, no "os error".
            // A command-line tool with no log: the path stays in the text, after the reason.
            let detail = gremlin_core::os_errors::plain_reason(&e);
            return Err(ClientError::Off(off_text(&format!(
                "endpoint file unreadable: {detail} ({})",
                path.display()
            ))));
        }
    };
    let unreadable =
        |detail: String| ClientError::Off(off_text(&format!("endpoint file unreadable: {detail}")));
    if std::str::from_utf8(&bytes).is_err() {
        return Err(unreadable("the file isn't valid UTF-8 text".to_owned()));
    }
    let text = String::from_utf8_lossy(&bytes);
    if let Some(detail) = pyjson::json_error_text(&text) {
        return Err(unreadable(detail));
    }
    let data = match pyjson::parse(&text) {
        Ok(v) => v,
        Err(e) => return Err(unreadable(e)),
    };
    match data {
        Value::Object(map) if truthy(map.get("address")) && truthy(map.get("key")) => Ok(map),
        _ => Err(ClientError::Off(off_text("endpoint file incomplete"))),
    }
}

/// The `str()` text of a JSON value, for the version texts.
pub(crate) fn py_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(Value::Bool(true)) => "True".into(),
        Some(Value::Bool(false)) => "False".into(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

fn mismatch_text(version: Option<&Value>) -> String {
    format!(
        "Gremlin-Platforms speaks control protocol {}; this client speaks {PROTOCOL_VERSION}. \
         Use a client from the same Gremlin-Platforms version.",
        py_str(version)
    )
}

fn is_protocol_version(v: &Value) -> bool {
    v.as_f64() == Some(PROTOCOL_VERSION as f64)
}

/// Connects and runs the key handshake both ways within `timeout`; the pipe
/// must belong to `expect_pid` when given.
fn open_pipe(
    address: &str,
    key: &[u8],
    timeout: Duration,
    expect_pid: Option<u32>,
    interrupted: fn() -> bool,
) -> Result<Connection, ClientError> {
    match pipe::connect_interruptible(address, key, LINK, timeout, expect_pid, &interrupted) {
        Ok(conn) => Ok(conn),
        Err(error) => Err(match error.code {
            PipeErrorCode::AuthFailed => ClientError::NotRunning(OUT_OF_DATE_TEXT.into()),
            PipeErrorCode::VersionMismatch => ClientError::VersionMismatch(format!(
                "Gremlin-Platforms speaks another pipe protocol ({error}); this client speaks \
                 {WIRE_VERSION}. Use a client from the same Gremlin-Platforms version."
            )),
            PipeErrorCode::Timeout => ClientError::NotRunning(not_running_text(&format!(
                "no answer within {} s",
                crate::format::g(timeout.as_secs_f64())
            ))),
            PipeErrorCode::WrongProcess => ClientError::NotRunning(not_running_text(
                "the pipe doesn't belong to the program its endpoint file names",
            )),
            // 2: no pipe of that name (the program is gone).
            _ if error.code == PipeErrorCode::Closed || error.winerror == 2 => {
                ClientError::NotRunning(not_running_text(""))
            }
            _ => ClientError::NotRunning(not_running_text(&error.to_string())),
        }),
    }
}

/// One connection to the program. Use [`connect`] to make one.
pub struct Client {
    conn: Option<Connection>,
    /// Seconds to wait for an answer.
    pub call_timeout_s: f64,
    pub program_version: String,
    /// Asked between short waits; true ends the call with `Interrupted`.
    pub interrupted: Option<fn() -> bool>,
}

/// How long one read wait lasts before the interrupt check.
const WAIT_SLICE: Duration = Duration::from_millis(100);

/// One request: `{"call", "args", "client": "gremlin-ctl"}`.
fn request_frame(name: &str, args: Map<String, Value>) -> Frame {
    let mut request = Frame::new();
    request.insert("call".into(), name.into());
    request.insert("args".into(), Value::Object(args));
    request.insert(gremlin_core::control::CLIENT_KEY.into(), CLIENT.into());
    request
}

pub(crate) fn seconds(s: f64) -> Duration {
    // Ten years stands for "no limit"; it also keeps from_secs_f64 from panicking.
    Duration::try_from_secs_f64(s.clamp(0.0, 315_360_000.0)).unwrap_or(Duration::from_secs(1))
}

impl Client {
    pub fn new(conn: Connection) -> Self {
        Self {
            conn: Some(conn),
            call_timeout_s: DEFAULT_CALL_TIMEOUT_S,
            program_version: String::new(),
            interrupted: None,
        }
    }

    /// Makes one call; the result, or `Call` or `StoppedAnswering` (no answer
    /// within `call_timeout_s`, or the program closed the pipe during the call).
    pub fn call(&mut self, name: &str, args: Map<String, Value>) -> Result<Value, ClientError> {
        let Some(conn) = self.conn.as_ref() else {
            return Err(ClientError::StoppedAnswering(STOPPED_TEXT.into()));
        };
        let request = request_frame(name, args);
        let pressed = |this: &Self| this.interrupted.is_some_and(|f| f());
        if pressed(self) {
            return Err(ClientError::Interrupted);
        }
        let sent = conn.send(&request, IO_TIMEOUT).and_then(|()| {
            // Waits in short slices so Ctrl-C is noticed; a slice that times
            // out read nothing, so the next one loses no bytes.
            let mut left = seconds(self.call_timeout_s);
            loop {
                let slice = left.min(WAIT_SLICE);
                match conn.recv(Some(slice), FRAME_HARD_CAP) {
                    Err(e) if e.code == PipeErrorCode::Timeout => {
                        left -= slice;
                        if left.is_zero() || pressed(self) {
                            return Err(e);
                        }
                    }
                    other => return other,
                }
            }
        });
        let reply = match sent {
            Ok(reply) => reply,
            // Read whole; the pipe is fine.
            Err(error) if error.code == PipeErrorCode::BadFrame => {
                return Err(ClientError::call(format!(
                    "The program's answer to '{name}' couldn't be read: {error}."
                )));
            }
            // No answer in time, the pipe closed, or a write that couldn't
            // finish: the call may have run.
            Err(_) => {
                self.drop_connection();
                if pressed(self) {
                    return Err(ClientError::Interrupted);
                }
                return Err(ClientError::StoppedAnswering(STOPPED_TEXT.into()));
            }
        };
        let Some(ok) = reply.get("ok") else {
            return Err(ClientError::call(format!(
                "The program's answer to '{name}' couldn't be read."
            )));
        };
        if !truthy(Some(ok)) {
            let text = reply.get("error").filter(|v| truthy(Some(v))).map_or_else(
                || "The program gave no reason.".to_string(),
                |v| py_str(Some(v)),
            );
            let code = reply
                .get("code")
                .filter(|v| truthy(Some(v)))
                .map_or_else(|| "failed".to_string(), |v| py_str(Some(v)));
            return Err(ClientError::Call { text, code });
        }
        Ok(reply.get("result").cloned().unwrap_or(Value::Null))
    }

    fn drop_connection(&mut self) {
        if let Some(conn) = self.conn.take() {
            conn.close();
        }
    }

    pub fn close(&mut self) {
        self.drop_connection();
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.drop_connection();
    }
}

/// Connects to the running program and checks its protocol version. `Off` (no
/// endpoint file), `NotRunning` (pipe gone, silent, or the file left over or
/// out of date) or `VersionMismatch`.
pub fn connect(timeout_s: f64, endpoint: Option<&Path>) -> Result<Client, ClientError> {
    connect_interruptible(timeout_s, endpoint, || false)
}

/// [`connect`] that asks `interrupted` between short waits while connecting and during the
/// handshake call (an interrupt ends a connect at once); a true answer gives
/// `Interrupted`.
pub fn connect_interruptible(
    timeout_s: f64,
    endpoint: Option<&Path>,
    interrupted: fn() -> bool,
) -> Result<Client, ClientError> {
    let path = endpoint.map_or_else(endpoint_path, Path::to_path_buf);
    let info = read_endpoint(&path)?;
    // Alive first: a file left over by any version means not running.
    let pid = info.get("pid").and_then(Value::as_i64);
    if let Some(pid) = pid {
        if let Ok(pid) = u32::try_from(pid) {
            if !process_alive(pid) {
                return Err(ClientError::NotRunning(not_running_text(
                    "its endpoint file is left over",
                )));
            }
        }
    }
    if let Some(v) = info.get("version").filter(|v| !v.is_null()) {
        if !is_protocol_version(v) {
            return Err(ClientError::VersionMismatch(mismatch_text(Some(v))));
        }
    }
    let key = hex::decode(py_str(info.get("key")))
        .map_err(|_| ClientError::Off(off_text("endpoint key unreadable")))?;
    // The pipe must belong to the program that wrote the file (S12).
    let expect_pid = pid.and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0);
    let address = py_str(info.get("address"));
    let conn = match open_pipe(&address, &key, seconds(timeout_s), expect_pid, interrupted) {
        Err(_) if interrupted() => return Err(ClientError::Interrupted),
        other => other?,
    };
    let mut client = Client::new(conn);
    client.interrupted = Some(interrupted);
    let hello = match client.call("hello", Map::new()) {
        Ok(h) => h,
        // Reached the pipe but no handshake: couldn't be reached at the start.
        Err(ClientError::Interrupted) => {
            client.close();
            return Err(ClientError::Interrupted);
        }
        Err(ClientError::StoppedAnswering(_)) => {
            client.close();
            return Err(ClientError::NotRunning(not_running_text(
                "it didn't answer the handshake",
            )));
        }
        Err(e) => {
            client.close();
            return Err(e);
        }
    };
    let version = hello.as_object().and_then(|h| h.get("version"));
    if !version.is_some_and(is_protocol_version) {
        client.close();
        return Err(ClientError::VersionMismatch(mismatch_text(version)));
    }
    client.program_version = hello
        .get("program_version")
        .map_or_else(String::new, |v| py_str(Some(v)));
    Ok(client)
}

#[cfg(test)]
mod request_tests {
    use super::*;

    // Fails on the old code (13 S138): the request carried only call and args, so the
    // program's API row couldn't name gremlin-ctl as the caller (the program reads `client`).
    #[test]
    fn each_request_names_gremlin_ctl_as_its_client() {
        let mut args = Map::new();
        args.insert("id".into(), "tools.options".into());
        let request = request_frame("window.open", args);
        assert_eq!(request.get("call"), Some(&Value::from("window.open")));
        assert_eq!(
            request.get("args"),
            Some(&serde_json::json!({"id": "tools.options"}))
        );
        assert_eq!(request.get("client"), Some(&Value::from("gremlin-ctl")));
        assert_eq!(request.len(), 3);
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn endpoint_file_reads_what_json_load_reads() {
        let dir = std::env::temp_dir().join(format!("gp-ctl-endpoint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("endpoint.json");
        std::fs::write(
            &path,
            r#"{"address": "a", "key": "k", "pid": 123456789012345678901234567890, "x": NaN, "s": "\ud800"}"#,
        )
        .unwrap();
        assert!(read_endpoint(&path).is_ok());
        std::fs::write(&path, r#"{"address": "a", "key": "#).unwrap();
        let err = read_endpoint(&path).unwrap_err().to_string();
        assert!(err.contains("Expecting value: line 1 column"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
