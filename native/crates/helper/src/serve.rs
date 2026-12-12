// SPDX-License-Identifier: GPL-3.0-only

//! Pipe mode (spec 12 S25): answers requests until "quit", the connection closes or
//! Gremlin's process is gone. The Rust twin of `handle` and `serve` in
//! `gremlin_device_helper.py`. Nothing received is anything but a JSON object; any other
//! frame gets the "bad request" answer.

use std::path::Path;
use std::time::Duration;

use gremlin_core::wire::{Frame, PipeError, PipeErrorCode, FRAME_HARD_CAP};
use serde_json::{json, Map, Value};

use crate::protocol::{self, OPS};
use crate::runner::DeviceRunner;

/// How often the parent process is looked at.
pub const POLL: Duration = Duration::from_secs(1);

/// What the serve loop needs of a pipe connection.
pub trait Link {
    fn recv(&self, timeout: Duration) -> Result<Frame, PipeError>;
    fn send(&self, frame: &Frame) -> Result<(), PipeError>;
    fn close(&self);
}

impl Link for gremlin_os_win::pipe::Connection {
    fn recv(&self, timeout: Duration) -> Result<Frame, PipeError> {
        gremlin_os_win::pipe::Connection::recv(self, Some(timeout), FRAME_HARD_CAP)
    }
    fn send(&self, frame: &Frame) -> Result<(), PipeError> {
        gremlin_os_win::pipe::Connection::send(self, frame, gremlin_core::wire::IO_TIMEOUT)
    }
    fn close(&self) {
        gremlin_os_win::pipe::Connection::close(self);
    }
}

/// Why the serve loop ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Quit,
    Closed,
    ParentGone,
}

impl End {
    /// Python's words: "quit" | "closed" | "parent gone".
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Quit => "quit",
            Self::Closed => "closed",
            Self::ParentGone => "parent gone",
        }
    }
}

/// The journal's entries, `{id: {"name", "state", ...}}`; empty when the file is missing
/// or unreadable (then nothing is allowed).
pub fn load_journal(path: &Path) -> Map<String, Value> {
    let data = match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| gremlin_core::pyjson::parse(&text))
    {
        Ok(data) => data,
        Err(error) => {
            log::warn!("Could not read the journal {}: {error}", path.display());
            return Map::new();
        }
    };
    let Value::Object(map) = data else {
        return Map::new();
    };
    for key in ["devices", "entries"] {
        if let Some(Value::Object(inner)) = map.get(key) {
            return inner.clone();
        }
    }
    map
}

fn response(ok: bool, results: Map<String, Value>, error: Option<&str>) -> Frame {
    let mut frame = Map::new();
    frame.insert("ok".into(), Value::Bool(ok));
    frame.insert("results".into(), Value::Object(results));
    if let Some(error) = error {
        frame.insert("error".into(), json!(error));
    }
    frame
}

/// The response to one request (`None`: a frame that could not be read). Never fails.
pub fn handle(req: Option<&Frame>, journal_path: &Path, runner: &dyn DeviceRunner) -> Frame {
    let Some(req) = req.filter(|r| matches!(r.get("ids"), None | Some(Value::Array(_)))) else {
        log::warn!("Bad request: {req:?}");
        return response(false, Map::new(), Some("bad request"));
    };
    let op = req
        .get("op")
        .and_then(Value::as_str)
        .filter(|op| OPS.contains(op));
    let Some(op) = op else {
        let checked = protocol::check_request(req, &Map::new());
        log::warn!(
            "Unknown operation {}",
            req.get("op").map_or("None".to_owned(), protocol::py_repr)
        );
        let results = checked
            .refused
            .into_iter()
            .map(|(k, v)| (k, Value::String(v)))
            .collect();
        return response(false, results, Some("unknown operation"));
    };
    if op == "ping" || op == "quit" {
        return response(true, Map::new(), None);
    }
    let checked = protocol::check_request(req, &load_journal(journal_path));
    let mut results: Map<String, Value> = Map::new();
    for (device_id, why) in &checked.refused {
        log::warn!("{op} {device_id} {why}");
        results.insert(device_id.clone(), Value::String(why.clone()));
    }
    for device_id in &checked.allowed {
        let mut result = runner.run(op, device_id);
        if result != "done" && !result.starts_with("error: ") {
            result = format!("error: {result}");
        }
        log::info!("{op} {device_id}: {result}");
        results.insert(device_id.clone(), Value::String(result));
    }
    let ok = results.values().all(|v| v.as_str() == Some("done"));
    response(ok, results, None)
}

/// Answers requests until "quit", the connection closes or the parent is gone.
pub fn serve(
    link: &dyn Link,
    journal_path: &Path,
    runner: &dyn DeviceRunner,
    parent_alive: &dyn Fn() -> bool,
    poll: Duration,
) -> End {
    loop {
        if !parent_alive() {
            return End::ParentGone;
        }
        let req = match link.recv(poll) {
            Ok(frame) => Some(frame),
            Err(PipeError {
                code: PipeErrorCode::Timeout,
                ..
            }) => continue,
            Err(
                error @ PipeError {
                    code: PipeErrorCode::BadFrame | PipeErrorCode::TooLarge,
                    ..
                },
            ) => {
                log::warn!("Could not read a request: {error}");
                None
            }
            Err(_) => return End::Closed,
        };
        let answer = handle(req.as_ref(), journal_path, runner);
        if link.send(&answer).is_err() {
            return End::Closed;
        }
        if req
            .as_ref()
            .is_some_and(|r| r.get("op").and_then(Value::as_str) == Some("quit"))
        {
            return End::Quit;
        }
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn journal_reads_python_only_values() {
        let dir =
            std::env::temp_dir().join(format!("gp-json-readers-journal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("journal.json");
        std::fs::write(
            &path,
            r#"{"x": {"name": "n", "state": "s", "v": NaN, "b": 123456789012345678901234567890}}"#,
        )
        .unwrap();
        assert_eq!(load_journal(&path).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
