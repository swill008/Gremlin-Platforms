// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: the session file, the one owner of its format. A recording (`session.record`) is
//! one JSON-lines file, `<data folder>\diagnostics\session-YYYYMMDD-HHMMSS.jsonl`: a header
//! line that says what the file holds, then the input events, control calls and window
//! actions (the `window.*` calls) in the order they happened, each with its time in ms since
//! the recording started. The API row's lines (13 S138) are [`Entry::Call`] lines too.
//!
//! An expectation file (`session.replay {expect}`) is JSON lines of [`Output`]: the outputs a
//! test-mode replay gave from its first replayed input on, value changes only (a write of the
//! value an output already has is left out), in order, their times counted from that input;
//! [`first_difference`] compares two such lists.

use std::time::SystemTime;

use serde_json::{json, Map, Value};
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

#[cfg(test)]
mod tests;

/// The header's `format`.
pub const FORMAT: &str = "gremlin-session-1";
/// The header's `note`: the file's first line says that it holds what was pressed.
pub const NOTE: &str = "This file holds what was pressed and which calls were made.";
/// A recording stops by itself after this long [30].
pub const MAX_MINUTES: u64 = 30;
/// At most this many recordings are kept; the oldest go first [5].
pub const KEPT: usize = 5;
/// The recordings' folder, under the data folder.
pub const FOLDER: &str = "diagnostics";

const PREFIX: &str = "session-";
const SUFFIX: &str = ".jsonl";

/// One line of a session file.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Header {
        format: String,
        started: String,
        program_version: String,
        test_mode: bool,
        note: String,
    },
    /// An input event: `device` is the device's id, `control` as `"button 3"` (axis, button,
    /// hat, or key for the Keyboard in test mode). A button is 1 or 0; a hat its continuous
    /// value in degrees (north 0, east 90, -1 centred); a key's number is `extended << 8 | scan code`.
    Input {
        t_ms: u64,
        device: String,
        control: String,
        value: f64,
    },
    Call {
        t_ms: u64,
        caller: String,
        call: String,
        args: Value,
        ms: f64,
        result: String,
    },
    /// A window action: a `window.*` control call.
    Window {
        t_ms: u64,
        call: String,
        args: Value,
    },
}

impl Entry {
    /// The entry's time since the recording started (the header: 0).
    pub fn t_ms(&self) -> u64 {
        match self {
            Entry::Header { .. } => 0,
            Entry::Input { t_ms, .. } | Entry::Call { t_ms, .. } | Entry::Window { t_ms, .. } => {
                *t_ms
            }
        }
    }
}

/// One JSON object, no newline; `kind` first.
pub fn to_line(entry: &Entry) -> String {
    let value = match entry {
        Entry::Header {
            format,
            started,
            program_version,
            test_mode,
            note,
        } => json!({
            "kind": "header",
            "format": format,
            "started": started,
            "program_version": program_version,
            "test_mode": test_mode,
            "note": note,
        }),
        Entry::Input {
            t_ms,
            device,
            control,
            value,
        } => json!({
            "kind": "input",
            "t_ms": t_ms,
            "device": device,
            "control": control,
            "value": value,
        }),
        Entry::Call {
            t_ms,
            caller,
            call,
            args,
            ms,
            result,
        } => json!({
            "kind": "call",
            "t_ms": t_ms,
            "caller": caller,
            "call": call,
            "args": args,
            "ms": ms,
            "result": result,
        }),
        Entry::Window { t_ms, call, args } => json!({
            "kind": "window",
            "t_ms": t_ms,
            "call": call,
            "args": args,
        }),
    };
    value.to_string()
}

/// One line back to its entry; the error names what is wrong.
pub fn parse_line(line: &str) -> Result<Entry, String> {
    let value: Value = serde_json::from_str(line.trim()).map_err(|e| format!("not JSON ({e})"))?;
    let Value::Object(map) = value else {
        return Err("not a JSON object".into());
    };
    let kind = text(&map, "kind")?;
    match kind.as_str() {
        "header" => Ok(Entry::Header {
            format: text(&map, "format")?,
            started: text(&map, "started")?,
            program_version: text(&map, "program_version")?,
            test_mode: map
                .get("test_mode")
                .and_then(Value::as_bool)
                .ok_or_else(|| missing("test_mode", "true or false"))?,
            note: text(&map, "note")?,
        }),
        "input" => Ok(Entry::Input {
            t_ms: whole(&map, "t_ms")?,
            device: text(&map, "device")?,
            control: text(&map, "control")?,
            value: number(&map, "value")?,
        }),
        "call" => Ok(Entry::Call {
            t_ms: whole(&map, "t_ms")?,
            caller: text(&map, "caller")?,
            call: text(&map, "call")?,
            args: map.get("args").cloned().unwrap_or(Value::Null),
            ms: number(&map, "ms")?,
            result: text(&map, "result")?,
        }),
        "window" => Ok(Entry::Window {
            t_ms: whole(&map, "t_ms")?,
            call: text(&map, "call")?,
            args: map.get("args").cloned().unwrap_or(Value::Null),
        }),
        other => Err(format!("unknown kind \"{other}\"")),
    }
}

fn missing(field: &str, what: &str) -> String {
    format!("{field} is missing or not {what}")
}

fn text(map: &Map<String, Value>, field: &str) -> Result<String, String> {
    map.get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| missing(field, "text"))
}

fn whole(map: &Map<String, Value>, field: &str) -> Result<u64, String> {
    map.get(field)
        .and_then(Value::as_u64)
        .ok_or_else(|| missing(field, "a whole number"))
}

fn number(map: &Map<String, Value>, field: &str) -> Result<f64, String> {
    map.get(field)
        .and_then(Value::as_f64)
        .ok_or_else(|| missing(field, "a number"))
}

/// A control as a session file names it: `"button 3"`.
pub fn control_text(kind: &str, index: u32) -> String {
    format!("{kind} {index}")
}

/// `"button 3"` to `("button", 3)`; `None` for anything else.
pub fn parse_control(control: &str) -> Option<(&str, u32)> {
    let (kind, index) = control.split_once(' ')?;
    let index = index.parse().ok()?;
    matches!(kind, "axis" | "button" | "hat" | "key").then_some((kind, index))
}

const NAME_FORMAT: &[FormatItem<'static>] =
    format_description!("[year][month][day]-[hour][minute][second]");
const ISO_FORMAT: &[FormatItem<'static>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");

/// The file name of a recording started at `at`: `session-YYYYMMDD-HHMMSS.jsonl`, local time
/// (UTC when the local offset can't be read).
pub fn file_name(at: SystemTime) -> String {
    let utc = OffsetDateTime::from(at);
    let local = UtcOffset::local_offset_at(utc).map_or(utc, |offset| utc.to_offset(offset));
    format!(
        "{PREFIX}{}{SUFFIX}",
        local.format(NAME_FORMAT).unwrap_or_default()
    )
}

/// Whether `name` is a recording's file name (the ones the keep limit counts).
pub fn is_session_file(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .and_then(|rest| rest.strip_suffix(SUFFIX))
        .is_some_and(|stamp| {
            stamp.len() == 15
                && stamp
                    .char_indices()
                    .all(|(i, c)| if i == 8 { c == '-' } else { c.is_ascii_digit() })
        })
}

/// `at` as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
pub fn iso(at: SystemTime) -> String {
    OffsetDateTime::from(at)
        .format(ISO_FORMAT)
        .unwrap_or_default()
}

/// How far an output's time may differ from the expected time when `session.replay` compares,
/// unless the call gives `tolerance_ms` [10 ms].
pub const DEFAULT_TOLERANCE_MS: u64 = 10;

/// One output a test-mode replay gave: `output` names where it went (`"vjoy 1"`, `"xbox 1"`,
/// `"keyboard"`, `"mouse"`), `value` is the change as `test.read_outputs` lists it, `t_ms`
/// the time of the entry that caused it, counted from the replay's first input.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub t_ms: u64,
    pub output: String,
    pub value: Value,
}

/// One expectation-file line, no newline.
pub fn output_line(output: &Output) -> String {
    json!({"t_ms": output.t_ms, "output": output.output, "value": output.value}).to_string()
}

/// One expectation-file line back to its output.
pub fn parse_output_line(line: &str) -> Result<Output, String> {
    let value: Value = serde_json::from_str(line.trim()).map_err(|e| format!("not JSON ({e})"))?;
    let Value::Object(map) = value else {
        return Err("not a JSON object".into());
    };
    Ok(Output {
        t_ms: whole(&map, "t_ms")?,
        output: text(&map, "output")?,
        value: map
            .get("value")
            .cloned()
            .ok_or_else(|| missing("value", "there"))?,
    })
}

/// The first place `got` differs from `expected`, as `session.replay` answers it. The outputs
/// must match in order, place and value; each one's time may differ from the expected time by
/// at most `tolerance_ms` (0: exact). The answer is `{"t_ms", "output", "expected", "got"}`
/// (`null` on the side that has no output there); an output that came too early or too late
/// also gives `got_t_ms`. `None` when they match.
pub fn first_difference(expected: &[Output], got: &[Output], tolerance_ms: u64) -> Option<Value> {
    let longest = expected.len().max(got.len());
    (0..longest).find_map(|i| match (expected.get(i), got.get(i)) {
        (Some(e), Some(g)) if e.output == g.output && e.value == g.value => {
            (e.t_ms.abs_diff(g.t_ms) > tolerance_ms).then(|| {
                json!({
                    "t_ms": e.t_ms,
                    "output": e.output,
                    "expected": e.value,
                    "got": g.value,
                    "got_t_ms": g.t_ms,
                })
            })
        }
        (e, g) => {
            let at = e.or(g)?;
            Some(json!({
                "t_ms": at.t_ms,
                "output": at.output,
                "expected": e.map_or(Value::Null, |o| o.value.clone()),
                "got": g.map_or(Value::Null, |o| o.value.clone()),
            }))
        }
    })
}
