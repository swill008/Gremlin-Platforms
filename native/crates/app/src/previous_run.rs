// SPDX-License-Identifier: GPL-3.0-only

//! The previous-run record (01 S233; read by 13 S140 `crash.list` and `state`, and by the
//! doctor).
//!
//! At every start the program writes a small marker file (`running.marker`) in the logs
//! folder: its first line is the start time. A clean exit removes it ([`clean_exit`], called
//! from the quit at the same point as the instance lock is released, before an installer or a
//! restarted copy starts, so a requested restart is not taken for a crash). If the next start
//! finds the marker, the last run did not end cleanly (a crash, a forced close, power loss, a
//! Windows restart): one Warning line goes to system.log and the answer is kept for `state`,
//! `crash.list`, the doctor and Save Diagnostics. Always on (one tiny file, not a Trace row),
//! never History, nothing on screen.
//!
//! Only after that check has read them ([`at_start`], 01 S249): crash.log rotates once it is
//! over the Options › Logs size (a crash only appends to it), and the crash dumps keep the
//! newest N (**Crash dumps to keep**), so the dump and line the check names are still there.
//! The readers here take crash.log's and system.log's older copies too
//! (`log_file::copies`).

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use gremlin_core::clock::Clock;
use gremlin_core::doctor::{CheckResult, DoctorCheck, Outcome, Scope};
use gremlin_core::log::stamp;
use gremlin_core::log_file::{self, Limits};
/// `crash-*.dmp` (the crash filter's dumps): the filter's own name rule.
pub(crate) use gremlin_os_win::crash_dump::is_crash_dump;
use serde_json::{json, Value};

/// The marker's file name in the logs folder.
pub(crate) const MARKER: &str = "running.marker";
/// The system log's file name (the panic lines).
pub(crate) const SYSTEM_LOG: &str = "system.log";
/// The most bytes read from the end of a log file.
pub(crate) const READ_LIMIT: u64 = 4 * 1024 * 1024;

/// What the last run's end was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreviousExit {
    /// False when the marker was left behind.
    pub clean: bool,
    /// When the last run started (ISO, local time), when the marker said.
    pub last_start: Option<String>,
    /// The newest `crash-*.dmp` in the logs folder.
    pub dump: Option<String>,
    /// The last `crash.log` line written since the last run started.
    pub crash_line: Option<String>,
}

impl PreviousExit {
    const fn clean() -> Self {
        Self {
            clean: true,
            last_start: None,
            dump: None,
            crash_line: None,
        }
    }

    /// The `previous_exit` object of `state`.
    pub(crate) fn json(&self) -> Value {
        json!({
            "clean": self.clean,
            "last_start": self.last_start,
            "dump": self.dump,
            "crash_line": self.crash_line,
        })
    }
}

/// One file in a list: name, time (ISO, local) and size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileInfo {
    pub file: String,
    pub time: String,
    pub bytes: u64,
}

impl FileInfo {
    pub(crate) fn json(&self) -> Value {
        json!({"file": self.file, "time": self.time, "bytes": self.bytes})
    }
}

/// The marker's path while this run owns one, and what the last start found.
pub(crate) struct Record {
    marker: Mutex<Option<PathBuf>>,
    previous: Mutex<PreviousExit>,
}

static GLOBAL: Record = Record::new();

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Record {
    pub(crate) const fn new() -> Self {
        Self {
            marker: Mutex::new(None),
            previous: Mutex::new(PreviousExit::clean()),
        }
    }

    /// Reads the marker the last run left (if any), writes this run's marker, and writes the
    /// Warning line when the last run did not end cleanly.
    pub(crate) fn start(&self, logs: &Path, clock: &dyn Clock) -> PreviousExit {
        let path = logs.join(MARKER);
        let previous = match fs::read_to_string(&path) {
            Ok(text) => unclean(logs, text.lines().next().unwrap_or("").trim()),
            Err(_) => PreviousExit::clean(),
        };
        if !previous.clean {
            ::log::warn!(
                target: "system",
                "The last run did not end cleanly (started {}; newest crash dump {}; crash.log: {})",
                previous.last_start.as_deref().unwrap_or("at an unknown time"),
                previous.dump.as_deref().unwrap_or("none"),
                previous.crash_line.as_deref().unwrap_or("no line"),
            );
        }
        let written = fs::create_dir_all(logs).and_then(|()| {
            fs::write(
                &path,
                format!("{}\npid {}\n", iso(clock.now()), std::process::id()),
            )
        });
        *held(&self.marker) = match written {
            Ok(()) => Some(path),
            Err(error) => {
                ::log::warn!(target: "system", "Could not write the previous-run marker: {error}");
                None
            }
        };
        *held(&self.previous) = previous.clone();
        previous
    }

    /// Removes this run's marker (once). Called at the clean end of the run.
    pub(crate) fn clean_exit(&self) {
        let Some(path) = held(&self.marker).take() else {
            return;
        };
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                ::log::warn!(target: "system", "Could not remove the previous-run marker: {error}");
            }
        }
    }

    /// What the last start found.
    pub(crate) fn previous(&self) -> PreviousExit {
        held(&self.previous).clone()
    }
}

/// At start: the marker is read, this run's is written; then crash.log and the crash dumps
/// are tidied by the Options › Logs settings ([`tidy`]). Returns what the last run left.
pub(crate) fn at_start(logs: &Path) -> PreviousExit {
    let previous = GLOBAL.start(logs, gremlin_core::clock::program().as_ref());
    tidy(
        logs,
        crate::log_settings::limits(),
        crate::log_settings::crash_dumps_kept(),
    );
    previous
}

/// After the previous-run check (01 S233, S249): crash.log rotates once it is over the size,
/// keeping the number of older copies, and the crash dumps keep the newest `dumps`. Each step
/// that fails or removes something says so in system.log.
pub(crate) fn tidy(logs: &Path, limits: Limits, dumps: usize) {
    let crash_log = logs.join(gremlin_os_win::crash_dump::CRASH_LOG);
    let over = fs::metadata(&crash_log).is_ok_and(|m| m.len() > limits.max_bytes);
    if over {
        if let Err(error) = log_file::rotate(&crash_log, limits.copies) {
            ::log::warn!(target: "system", "Could not rotate crash.log: {error}");
        }
    }
    match gremlin_os_win::crash_dump::prune(logs, dumps) {
        Ok(removed) if !removed.is_empty() => ::log::info!(
            target: "system",
            "Crash dumps: removed the oldest {} (kept the newest {dumps}): {}",
            removed.len(),
            removed.join(", ")
        ),
        Ok(_) => {}
        Err(error) => {
            ::log::warn!(target: "system", "Could not remove old crash dumps: {error}");
        }
    }
}

/// At the clean end of the run: the marker goes (01 S233).
pub(crate) fn clean_exit() {
    GLOBAL.clean_exit();
}

/// `state`'s `previous_exit`.
pub(crate) fn state_json() -> Value {
    GLOBAL.previous().json()
}

/// Whether the last run ended cleanly, as this start found it (Save Diagnostics' Suggested,
/// 01 S251: the older log copies go in too after a run that didn't).
pub(crate) fn last_run_clean() -> bool {
    GLOBAL.previous().clean
}

/// The doctor's "previous run" check (01 S236).
pub(crate) fn checks() -> Vec<DoctorCheck> {
    vec![DoctorCheck {
        page: "01",
        area: "previous-run",
        name: "previous-run",
        run: Arc::new(|_scope: &Scope| vec![check_result(&GLOBAL.previous())]),
    }]
}

pub(crate) fn check_result(previous: &PreviousExit) -> CheckResult {
    let (result, detail, fix) = if previous.clean {
        (
            Outcome::Ok,
            "The last run ended cleanly.".to_owned(),
            String::new(),
        )
    } else {
        (
            Outcome::Warning,
            format!(
                "The last run did not end cleanly (started {}; newest crash dump {}; crash.log: {}).",
                previous.last_start.as_deref().unwrap_or("at an unknown time"),
                previous.dump.as_deref().unwrap_or("none"),
                previous.crash_line.as_deref().unwrap_or("no line"),
            ),
            "crash.list names the dumps and lines; send the dump only by choice.".to_owned(),
        )
    };
    CheckResult {
        area: "previous-run".to_owned(),
        check: "Last run".to_owned(),
        result,
        detail,
        fix,
        source: format!("logs folder, {MARKER}"),
    }
}

/// What a left marker means: the start time it holds, the newest crash dump and the last
/// `crash.log` line written since that start.
fn unclean(logs: &Path, start: &str) -> PreviousExit {
    let last_start = (!start.is_empty()).then(|| start.to_owned());
    let dump = files_matching(logs, is_crash_dump)
        .into_iter()
        .next()
        .map(|f| f.file);
    // The marker's time in the log's own stamp form, to compare with each line's stamp.
    let since = last_start.as_deref().map(|s| s.replacen('T', " ", 1));
    let crash_line = crash_log_lines(logs).into_iter().find(|line| match &since {
        Some(since) => line_stamp(line) >= since.as_str(),
        None => true,
    });
    PreviousExit {
        clean: false,
        last_start,
        dump,
        crash_line,
    }
}

/// `YYYY-MM-DDTHH:MM:SS` in local time.
pub(crate) fn iso(time: SystemTime) -> String {
    stamp(time).replacen(' ', "T", 1)
}

/// The files in `dir` whose name passes `want`, newest first (time, then name).
pub(crate) fn files_matching(dir: &Path, want: impl Fn(&str) -> bool) -> Vec<FileInfo> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(SystemTime, FileInfo)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            want(&name).then(|| {
                let time = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                (
                    time,
                    FileInfo {
                        file: name,
                        time: iso(time),
                        bytes: meta.len(),
                    },
                )
            })
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.file.cmp(&a.1.file)));
    found.into_iter().map(|(_, info)| info).collect()
}

/// The text of the last [`READ_LIMIT`] bytes of a file ("" when it can't be read).
fn read_tail(path: &Path) -> String {
    let Ok(file) = fs::File::open(path) else {
        return String::new();
    };
    let mut bytes = Vec::new();
    let mut take = file.take(READ_LIMIT);
    // A file longer than the limit is read from its end.
    let long = take
        .get_ref()
        .metadata()
        .is_ok_and(|m| m.len() > READ_LIMIT);
    if long {
        let back = i64::try_from(READ_LIMIT).unwrap_or(i64::MAX);
        let _ = take.get_mut().seek(SeekFrom::End(-back));
    }
    let _ = take.read_to_end(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The start of a log line (`YYYY-MM-DD HH:MM:SS`), or "" when it has none.
fn line_stamp(line: &str) -> &str {
    let bytes = line.as_bytes();
    let shaped = bytes.len() >= 19
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b' '
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[..4].iter().all(u8::is_ascii_digit);
    if shaped {
        line.get(..19).unwrap_or("")
    } else {
        ""
    }
}

/// The lines of a log and its older copies that pass `want`, newest first (the log's newest
/// line, back to its oldest copy's first).
fn lines_newest_first(log: &Path, want: impl Fn(&str) -> bool) -> Vec<String> {
    std::iter::once(log.to_path_buf())
        .chain(log_file::copies(log))
        .flat_map(|path| {
            let text = read_tail(&path);
            let mut lines: Vec<String> = text
                .lines()
                .filter(|line| want(line))
                .map(str::to_owned)
                .collect();
            lines.reverse();
            lines
        })
        .collect()
}

/// The lines of `crash.log` and its older copies that start an entry (a panic's backtrace
/// lines under it are not listed), newest first.
pub(crate) fn crash_log_lines(logs: &Path) -> Vec<String> {
    lines_newest_first(&logs.join(gremlin_os_win::crash_dump::CRASH_LOG), |line| {
        !line_stamp(line).is_empty()
    })
}

/// The panic lines in system.log and its older copies (`... Panic on <thread> at <place>:
/// <message>`), newest first.
pub(crate) fn panic_lines(logs: &Path) -> Vec<String> {
    lines_newest_first(&logs.join(SYSTEM_LOG), |line| {
        !line_stamp(line).is_empty() && line.contains(" Panic on ")
    })
}

#[cfg(test)]
mod tests;
