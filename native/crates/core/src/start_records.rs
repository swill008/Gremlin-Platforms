// SPDX-License-Identifier: GPL-3.0-only

//! The two capped records in the logs folder (01 S238, 02 S154): the environment at each start
//! (`start-environments.jsonl`, the last [`KEEP_STARTS`] starts) and the device history
//! (`device-history.log`). Both are always on, never History, and share one cap of about
//! [`SHARED_CAP_BYTES`] on disk (setting 44 a). The environments keep their last [`KEEP_STARTS`]
//! starts whatever the device history holds (setting 44 a needs those 20); the device history
//! drops its oldest lines until the two together fit, so its budget is the cap minus the
//! environments' size. The newest line of the file written always stays.
//!
//! One owner for both files, so the device history's writer and the start environment's writer
//! cannot disagree about the cap. A file is written whole through the safe swap
//! (`module_file_io::write_bytes_unnoted`), so a crash leaves the old file whole.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::clock::Clock;
use crate::module_file_io::write_bytes_unnoted;

/// The environment record's file name.
pub const ENVIRONMENTS_FILE: &str = "start-environments.jsonl";
/// The device history's file name.
pub const DEVICE_HISTORY_FILE: &str = "device-history.log";
/// The two files together hold at most about this many bytes ("about 200 KB").
pub const SHARED_CAP_BYTES: u64 = 200 * 1024;
/// The start environments kept.
pub const KEEP_STARTS: usize = 20;

/// Which of the two files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    Environments,
    DeviceHistory,
}

impl Record {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Environments => ENVIRONMENTS_FILE,
            Self::DeviceHistory => DEVICE_HISTORY_FILE,
        }
    }

    fn other(self) -> Self {
        match self {
            Self::Environments => Self::DeviceHistory,
            Self::DeviceHistory => Self::Environments,
        }
    }

    /// A count limit of its own: the environments keep the last [`KEEP_STARTS`] starts.
    fn keep_max(self) -> Option<usize> {
        match self {
            Self::Environments => Some(KEEP_STARTS),
            Self::DeviceHistory => None,
        }
    }
}

/// The file's place in the logs folder `dir`.
pub fn path(dir: &Path, record: Record) -> PathBuf {
    dir.join(record.file_name())
}

/// One kept start: the time it was written (as the writer gave it) and the environment.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub time: String,
    pub environment: Value,
}

/// Appends `line` (one line; line breaks inside it become spaces) to the file, then drops that
/// file's oldest lines past its own count limit; the device history also drops lines until both
/// files fit [`SHARED_CAP_BYTES`] (the environments are never cut by the shared cap, so a full
/// history can't shrink them). The new line is never dropped. The logs folder is made when missing.
pub fn append(dir: &Path, record: Record, line: &str, clock: &dyn Clock) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let own = path(dir, record);
    let mut lines = read_lines(&own);
    lines.push(line.replace(['\r', '\n'], " "));
    let other_bytes = match record {
        Record::Environments => 0,
        Record::DeviceHistory => {
            std::fs::metadata(path(dir, record.other())).map_or(0, |m| m.len())
        }
    };
    let kept = trimmed(lines, record.keep_max(), other_bytes);
    let mut text = kept.join("\n");
    text.push('\n');
    write_bytes_unnoted(&own, text.as_bytes(), clock).map_err(|e| e.error)
}

/// Writes one start environment: `{"time": time, "environment": environment}`.
pub fn append_start(
    dir: &Path,
    time: &str,
    environment: &Value,
    clock: &dyn Clock,
) -> io::Result<()> {
    let line = json!({ "time": time, "environment": environment }).to_string();
    append(dir, Record::Environments, &line, clock)
}

/// The kept starts, oldest first; a line that isn't a start record is skipped.
pub fn read_starts(dir: &Path) -> Vec<Start> {
    read_lines(&path(dir, Record::Environments))
        .iter()
        .filter_map(|line| {
            let value: Value = serde_json::from_str(line).ok()?;
            Some(Start {
                time: value.get("time")?.as_str()?.to_owned(),
                environment: value.get("environment")?.clone(),
            })
        })
        .collect()
}

/// The size in bytes of the file as written: every line and its line break.
fn bytes_of(lines: &[String]) -> u64 {
    lines.iter().map(|l| l.len() as u64 + 1).sum()
}

/// `lines` (oldest first) without its oldest lines: past `keep_max` lines, then until its size
/// plus `other_bytes` is within the cap. The last line always stays.
pub fn trimmed(mut lines: Vec<String>, keep_max: Option<usize>, other_bytes: u64) -> Vec<String> {
    if let Some(max) = keep_max {
        let extra = lines.len().saturating_sub(max.max(1));
        lines.drain(..extra);
    }
    let mut drop_count = 0;
    let mut total = bytes_of(&lines);
    while lines.len() - drop_count > 1 && total + other_bytes > SHARED_CAP_BYTES {
        total -= lines[drop_count].len() as u64 + 1;
        drop_count += 1;
    }
    lines.drain(..drop_count);
    lines
}

fn read_lines(file: &Path) -> Vec<String> {
    let Ok(bytes) = std::fs::read(file) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
