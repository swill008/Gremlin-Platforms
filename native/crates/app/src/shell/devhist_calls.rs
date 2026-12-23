// SPDX-License-Identifier: GPL-3.0-only

//! `devices.history {since?, device?, limit?}` (13 S141, read only): the device history file
//! (02 S154, `crate::device_history`) as lines, oldest first, the newest `limit` of those that
//! match. Reads the file only; it changes nothing and is answered at any time.
//!
//! - `since`: UTC time as `YYYY-MM-DD`, `YYYY-MM-DDTHH:MM` or `YYYY-MM-DDTHH:MM:SS`, with an
//!   optional `Z`; only lines at or after it. Anything else is `bad_args`.
//! - `device`: a part of the device's name (any case) or its id; only that device's lines.
//! - `limit`: 1-2000, default 200.
//!
//! The answer is `{"lines": [{time, change, name, vendor_id, product_id, kind, ids}],
//! "file_bytes": n}`. A missing file answers no lines and 0 bytes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, ControlApi};
use serde_json::{json, Map, Value};

use super::info_calls::{bad_args, str_arg};
use crate::device_history;

/// Lines answered when `limit` is not given.
const DEFAULT_LIMIT: usize = 200;
/// The most lines one answer holds.
const MAX_LIMIT: usize = 2000;

/// Registers `devices.history`; it reads the history file in `logs_dir`.
pub(crate) fn register(api: &ControlApi, logs_dir: &Path) {
    let dir: PathBuf = logs_dir.to_path_buf();
    api.register(
        "devices.history",
        CallSpec::new(
            "The device history {since?, device?, limit?}: when devices arrived, were removed or were there at start, oldest first. since is a UTC time, device a part of the name or the id, limit 1-2000 (default 200). Read only.",
        )
        .reads()
        .arg(
            "since",
            Arg::new(ArgType::Str).help("Only lines at or after this UTC time (YYYY-MM-DDTHH:MM:SSZ)."),
        )
        .arg(
            "device",
            Arg::new(ArgType::Str).help("Only this device: a part of its name, or its id."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(2000.0)
                .help("The most lines (the newest ones; default 200)."),
        ),
        Arc::new(move |args| history(&dir, args)),
    );
}

fn history(dir: &Path, args: &Map<String, Value>) -> Result<Value, CallError> {
    let since = match str_arg(args, "since").trim() {
        "" => None,
        text => Some(normal_time(text).ok_or_else(|| {
            bad_args(format!(
                "'{text}' is not a UTC time. Use YYYY-MM-DDTHH:MM:SSZ (the time and the Z may be left off)."
            ))
        })?),
    };
    let device = str_arg(args, "device").trim().to_lowercase();
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_LIMIT, |n| usize::try_from(n).unwrap_or(MAX_LIMIT))
        .clamp(1, MAX_LIMIT);
    let (lines, file_bytes) = device_history::read(dir);
    let mut found: Vec<Value> = lines
        .into_iter()
        .filter(|l| {
            since
                .as_deref()
                .is_none_or(|s| l["time"].as_str().is_some_and(|t| t >= s))
        })
        .filter(|l| device.is_empty() || of_device(l, &device))
        .collect();
    let skip = found.len().saturating_sub(limit);
    found.drain(..skip);
    Ok(json!({"lines": found, "file_bytes": file_bytes}))
}

/// Whether a line is for the device asked about (lower case): its id, or a part of its name.
fn of_device(line: &Value, device: &str) -> bool {
    let name = line["name"].as_str().unwrap_or_default().to_lowercase();
    let ids = line["ids"].as_str().unwrap_or_default().to_lowercase();
    name.contains(device) || ids.trim_matches(['{', '}']) == device.trim_matches(['{', '}'])
}

/// `text` as `YYYY-MM-DDTHH:MM:SSZ` (so it compares with the file's times as text), None when it
/// is not a UTC time of one of the accepted shapes.
fn normal_time(text: &str) -> Option<String> {
    let text = text.strip_suffix(['Z', 'z']).unwrap_or(text);
    let (date, time) = text.split_once(['T', ' ']).unwrap_or((text, ""));
    let mut d = date.split('-');
    let (year, month, day) = (d.next()?, d.next()?, d.next()?);
    if d.next().is_some() {
        return None;
    }
    let number = |s: &str, width: usize, max: u32| -> Option<u32> {
        if s.len() != width || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse::<u32>().ok().filter(|n| *n <= max)
    };
    let (year, month, day) = (
        number(year, 4, 9999)?,
        number(month, 2, 12)?,
        number(day, 2, 31)?,
    );
    if month == 0 || day == 0 {
        return None;
    }
    let mut t = time.split(':');
    let hour = t
        .next()
        .filter(|s| !s.is_empty())
        .map_or(Some(0), |s| number(s, 2, 23))?;
    let minute = t.next().map_or(Some(0), |s| number(s, 2, 59))?;
    let second = t.next().map_or(Some(0), |s| number(s, 2, 59))?;
    if t.next().is_some() {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

#[cfg(test)]
mod tests;
