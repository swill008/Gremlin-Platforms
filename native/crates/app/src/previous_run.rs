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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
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
    /// The newest `crash-*.dmp` in the logs folder written since the last run started (any
    /// dump, when the marker held no start time).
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

    /// The dump as the Warning and the doctor line say it: its name, or that there is none
    /// since the unclean run started.
    fn dump_text(&self) -> &str {
        match (&self.dump, &self.last_start) {
            (Some(dump), _) => dump,
            (None, Some(_)) => "none since then",
            (None, None) => "none",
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

/// What this run did about the marker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MarkerState {
    /// This run's marker is in place; its clean exit removes it.
    Written,
    /// Another copy on this data folder is running (its process id): its marker is left as it
    /// is, and this run keeps none (a crash of this run is not noticed at the next start).
    Shared(u32),
    /// This run's marker could not be put in place (why): a crash of this run is not noticed
    /// at the next start, and the last run's marker may be left to say "not clean" again.
    Failed(String),
}

/// The marker's path while this run owns one, and what the last start found.
pub(crate) struct Record {
    marker: Mutex<Option<PathBuf>>,
    previous: Mutex<PreviousExit>,
    state: Mutex<MarkerState>,
    /// Why the last run's marker could not be read (it was there, but unreadable): the last
    /// run's end is then not known (01 S233).
    unreadable: Mutex<Option<String>>,
}

static GLOBAL: Record = Record::new();

/// The tests that use the process-wide record or the program's log settings
/// (`log_settings`) hold this, so they do not read each other's marker, previous-run answer
/// or settings (they run on parallel threads).
#[cfg(test)]
pub(crate) static GLOBAL_TEST_LOCK: Mutex<()> = Mutex::new(());

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the marker holds: the start time and the process id of the run that wrote it.
fn marker_fields(text: &str) -> (&str, Option<u32>) {
    let mut lines = text.lines();
    let start = lines.next().unwrap_or("").trim();
    let pid = lines
        .find_map(|line| line.trim().strip_prefix("pid "))
        .and_then(|pid| pid.trim().parse().ok());
    (start, pid)
}

/// Whether a Gremlin-Platforms process with this id is running now: not this process (a
/// marker with its own id is left from an earlier run that had the same id), and the id is
/// still a `gremlin_platforms.exe`, not another program that took the id after a crash.
fn copy_is_running(pid: u32) -> bool {
    pid != std::process::id()
        && gremlin_os_win::instance_win::process_image_name(pid)
            == gremlin_os_win::instance_win::GREMLIN_EXE_NAME
}

impl Record {
    pub(crate) const fn new() -> Self {
        Self {
            marker: Mutex::new(None),
            previous: Mutex::new(PreviousExit::clean()),
            state: Mutex::new(MarkerState::Written),
            unreadable: Mutex::new(None),
        }
    }

    /// Reads the marker the last run left (if any), writes this run's marker, and writes the
    /// Warning line when the last run did not end cleanly.
    pub(crate) fn start(&self, logs: &Path, clock: &dyn Clock) -> PreviousExit {
        self.start_checking(logs, clock, &copy_is_running)
    }

    /// [`Record::start`] with the question "is a copy with this process id running" given, so
    /// a test can answer it.
    ///
    /// A marker whose run is still going is not a crash: its copy owns it. This run then
    /// leaves it alone (does not read it as a crash, overwrite it or remove it at its own
    /// exit), so the first copy's marker still stands for the first copy's end. A second copy
    /// that runs beside it keeps no marker of its own; one marker per data folder is the whole
    /// design, and the price is that a crash of such a second copy goes unseen.
    pub(crate) fn start_checking(
        &self,
        logs: &Path,
        clock: &dyn Clock,
        running: &dyn Fn(u32) -> bool,
    ) -> PreviousExit {
        let path = logs.join(MARKER);
        let mut previous = PreviousExit::clean();
        let mut shared = None;
        // Whether a marker is there to be replaced (also one that could not be read).
        let mut stale = false;
        // Why the marker is there but could not be read: only "not found" means clean.
        let mut unreadable = None;
        match fs::read_to_string(&path) {
            Ok(text) => {
                let (start, pid) = marker_fields(&text);
                match pid.filter(|pid| running(*pid)) {
                    Some(pid) => shared = Some(pid),
                    None => {
                        previous = unclean(logs, start);
                        stale = true;
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                unreadable = Some(error.to_string());
                stale = true;
            }
        }
        if let Some(why) = &unreadable {
            ::log::warn!(
                target: "system",
                "Could not read the last run's previous-run marker ({why}): the last run's state is not known"
            );
        }
        if !previous.clean {
            ::log::warn!(
                target: "system",
                "The last run did not end cleanly (started {}; newest crash dump {}; crash.log: {})",
                previous.last_start.as_deref().unwrap_or("at an unknown time"),
                previous.dump_text(),
                previous.crash_line.as_deref().unwrap_or("no line"),
            );
        }
        let (owned, state) = if let Some(pid) = shared {
            ::log::info!(
                target: "system",
                "Another copy (process {pid}) is running on this data folder: its previous-run marker is left as it is"
            );
            (None, MarkerState::Shared(pid))
        } else {
            match self.put_marker(&path, logs, clock, stale) {
                Ok(()) => (Some(path), MarkerState::Written),
                Err(why) => {
                    ::log::warn!(target: "system", "Could not write the previous-run marker: {why}");
                    (None, MarkerState::Failed(why))
                }
            }
        };
        *held(&self.marker) = owned;
        *held(&self.state) = state;
        *held(&self.unreadable) = unreadable;
        *held(&self.previous) = previous.clone();
        previous
    }

    /// Replaces the last run's marker with this run's: the old one is removed first (a marker
    /// that can be read but not overwritten would say "not clean" at every start), then the
    /// new one written. Err says why not.
    fn put_marker(
        &self,
        path: &Path,
        logs: &Path,
        clock: &dyn Clock,
        stale: bool,
    ) -> Result<(), String> {
        if stale {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(format!(
                        "the last run's marker can't be replaced ({error}), so the next start may say again that the last run did not end cleanly"
                    ));
                }
            }
        }
        fs::create_dir_all(logs)
            .and_then(|()| {
                fs::write(
                    path,
                    format!("{}\npid {}\n", iso(clock.now()), std::process::id()),
                )
            })
            .map_err(|error| error.to_string())
    }

    /// Removes this run's marker (once). Called at the clean end of the run; a run that kept no
    /// marker (a second copy, or one whose marker could not be written) removes nothing.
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

    /// What this run did about the marker.
    pub(crate) fn state(&self) -> MarkerState {
        held(&self.state).clone()
    }

    /// The doctor's line for what the last start found.
    pub(crate) fn result(&self) -> CheckResult {
        check_result_with(
            &self.previous(),
            &self.state(),
            held(&self.unreadable).as_deref(),
        )
    }
}

/// At start: the marker is read, this run's is written; then crash.log and the crash dumps
/// are tidied by the Options › Logs settings ([`tidy`]), and the dumps are pruned again
/// whenever **Crash dumps to keep** changes ([`follow_dumps_kept`]). Returns what the last run
/// left.
pub(crate) fn at_start(logs: &Path) -> PreviousExit {
    let previous = GLOBAL.start(logs, gremlin_core::clock::program().as_ref());
    tidy(
        logs,
        crate::log_settings::limits(),
        crate::log_settings::crash_dumps_kept(),
    );
    if let Some(config) = crate::log_settings::config() {
        follow_dumps_kept(&config, logs);
    }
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
    prune_dumps(logs, dumps);
}

/// The crash dumps keep the newest `dumps`; each one removed or left in place is told in
/// system.log. A dump that can't be removed does not stop the others.
pub(crate) fn prune_dumps(logs: &Path, dumps: usize) {
    match gremlin_os_win::crash_dump::prune(logs, dumps) {
        Ok(done) => {
            if !done.removed.is_empty() {
                ::log::info!(
                    target: "system",
                    "Crash dumps: removed the oldest {} (kept the newest {dumps}): {}",
                    done.removed.len(),
                    done.removed.join(", ")
                );
            }
            for (name, error) in &done.failed {
                ::log::warn!(target: "system", "Could not remove the crash dump {name}: {error}");
            }
        }
        Err(error) => {
            ::log::warn!(target: "system", "Could not remove old crash dumps: {error}");
        }
    }
}

/// 01 S248: a change of **Crash dumps to keep** takes effect at once: the dumps past the new
/// number go when the setting changes, not at the next start. The hook is added beside the
/// one the watchdog holds ([`Config::add_on_change`]) and runs after every settings change; it
/// does work only when this one number changed.
pub(crate) fn follow_dumps_kept(config: &Arc<Config>, logs: &Path) {
    let last = AtomicUsize::new(gremlin_core::log_file::limits::crash_dumps_kept(config));
    let (weak, logs) = (Arc::downgrade(config), logs.to_path_buf());
    config.add_on_change(Arc::new(move || {
        let Some(config) = weak.upgrade() else {
            return;
        };
        let now = gremlin_core::log_file::limits::crash_dumps_kept(&config);
        if last.swap(now, Ordering::SeqCst) != now {
            prune_dumps(&logs, now);
        }
    }));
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
        run: Arc::new(|_scope: &Scope| vec![GLOBAL.result()]),
    }]
}

/// The result for a run whose marker is in place (what the tests ask).
#[cfg(test)]
pub(crate) fn check_result(previous: &PreviousExit) -> CheckResult {
    check_result_for(previous, &MarkerState::Written)
}

/// The check's result for how the last run ended and what this run did about its marker: a
/// marker that could not be written is a Warning of its own (a crash of this run would not be
/// noticed at the next start), also after a clean last run.
#[cfg(test)]
pub(crate) fn check_result_for(previous: &PreviousExit, marker: &MarkerState) -> CheckResult {
    check_result_with(previous, marker, None)
}

/// The check's result, as `check_result_for` gives it, with why the last run's marker could
/// not be read, when it could not: the last run's end is then not known, which is a Warning
/// and not "ended cleanly".
pub(crate) fn check_result_with(
    previous: &PreviousExit,
    marker: &MarkerState,
    unreadable: Option<&str>,
) -> CheckResult {
    let (mut result, mut detail, mut fix) = if let Some(why) = unreadable {
        (
            Outcome::Warning,
            format!("The last run's state is not known. Its marker could not be read ({why})."),
            "Make sure nothing else holds the logs folder's running.marker open, then restart the program."
                .to_owned(),
        )
    } else if previous.clean {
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
                previous.dump_text(),
                previous.crash_line.as_deref().unwrap_or("no line"),
            ),
            "Save Diagnostics lists the crash dumps and lines; send a dump only if you choose to."
                .to_owned(),
        )
    };
    match marker {
        MarkerState::Written => {}
        MarkerState::Shared(pid) => {
            detail.push_str(&format!(
                " Another copy (process {pid}) is running on this data folder; this copy leaves its marker alone, so a crash of this copy is not noticed at the next start."
            ));
        }
        MarkerState::Failed(why) => {
            result = Outcome::Warning;
            detail.push_str(&format!(
                " The marker that tells the next start whether this run ended cleanly could not be put in place ({why}), so a crash of this run will not be noticed."
            ));
            if !fix.is_empty() {
                fix.push(' ');
            }
            fix.push_str(
                "Make the logs folder writable (the Logs folder writing check says why not).",
            );
        }
    }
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
    // Only a dump written since that start is from this crash (01 S233): an older one belongs
    // to an earlier crash. Both times are in the same ISO form, so they compare as text.
    let dump = files_matching(logs, is_crash_dump)
        .into_iter()
        .next()
        .filter(|f| {
            last_start
                .as_deref()
                .is_none_or(|start| f.time.as_str() >= start)
        })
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

/// The files in `dir` whose name passes `want`, newest first (time, then the name's own order:
/// a dump's `-2` is later than the first dump of that second).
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
    found.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| {
            gremlin_os_win::crash_dump::newest_first_key(&b.1.file)
                .cmp(&gremlin_os_win::crash_dump::newest_first_key(&a.1.file))
        })
    });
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
