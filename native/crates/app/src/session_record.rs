// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: the recording behind `session.record`, the one owner of a running recording.
//!
//! [`start`] opens the session file (`session_file`'s format) in the diagnostics folder,
//! keeps the newest [`KEPT`] recordings, hooks the Run's input events (a run observer, added
//! only while recording) and sets the [`MAX_MINUTES`] limit; the control calls come through
//! the API observer [`wire`] adds once, whose first and only check while nothing records is
//! one atomic load. [`stop`] ends it. Outside test mode the Keyboard's events are not
//! recorded (setting 42: its hook sees keys typed anywhere in Windows) and a call keeps its
//! argument values only when it is on the declared safe list (`control_safe`); the
//! `session.*` calls themselves are never recorded. Nothing is written to History.

use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{self, Clock};
use gremlin_core::control::{CallError, CallSeen, Code, ControlApi};
use gremlin_core::session_file::{self, Entry, KEPT, MAX_MINUTES, NOTE};
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_core::wiring::observe::{observers, EventSeen, ObserverId, RunObserver};
use serde_json::Value;

#[cfg(test)]
mod tests;

/// True while a recording takes entries: the API observer's one check.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// The running recording.
static STATE: Mutex<Option<Recording>> = Mutex::new(None);

/// The recording is one per program: tests that start one take turns.
#[cfg(test)]
pub(crate) static TEST_TURN: Mutex<()> = Mutex::new(());

/// How long a recording runs at most.
pub(crate) const LIMIT: Duration = Duration::from_secs(MAX_MINUTES * 60);

struct Recording {
    path: PathBuf,
    out: BufWriter<File>,
    clock: Arc<dyn Clock>,
    began: Duration,
    entries: u64,
    test_mode: bool,
    observer: Option<ObserverId>,
    timer: Option<TimerHandle>,
}

/// What `session.record {start}` answers.
#[derive(Debug)]
pub(crate) struct Started {
    pub(crate) path: PathBuf,
    pub(crate) ends_at: SystemTime,
}

/// What `session.record {stop}` answers.
#[derive(Debug)]
pub(crate) struct Stopped {
    pub(crate) path: PathBuf,
    pub(crate) entries: u64,
    pub(crate) seconds: f64,
}

/// Adds the API observer that records the control calls and window actions while a recording
/// runs (once, with the other registrations).
pub(crate) fn wire(api: &ControlApi) {
    api.add_listening_observer(
        Arc::new(|| RECORDING.load(Ordering::Relaxed)),
        Arc::new(call_seen),
    );
}

/// Starts a recording into `folder` on the program clock.
pub(crate) fn start(folder: &Path, test_mode: bool, version: &str) -> Result<Started, CallError> {
    start_on(folder, test_mode, version, clock::program())
}

/// [`start`] on `clock` (the tests' clock).
pub(crate) fn start_on(
    folder: &Path,
    test_mode: bool,
    version: &str,
    clock: Arc<dyn Clock>,
) -> Result<Started, CallError> {
    let mut state = lock(&STATE);
    if state.is_some() {
        return Err(CallError::new(
            "A recording is running: stop it first (session.record {stop: true}).",
            Code::Busy,
        ));
    }
    let now = clock.now();
    fs::create_dir_all(folder).map_err(|e| {
        CallError::failed(format!(
            "The diagnostics folder could not be made ({}): {e}",
            folder.display()
        ))
    })?;
    let path = folder.join(session_file::file_name(now));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => CallError::new(
                "A recording started this second already: try again in a second.",
                Code::Busy,
            ),
            _ => CallError::failed(format!(
                "The recording file could not be made ({}): {e}",
                path.display()
            )),
        })?;
    let mut out = BufWriter::new(file);
    let header = Entry::Header {
        format: session_file::FORMAT.into(),
        started: session_file::iso(now),
        program_version: version.into(),
        test_mode,
        note: NOTE.into(),
    };
    writeln!(out, "{}", session_file::to_line(&header))
        .and_then(|()| out.flush())
        .map_err(|e| CallError::failed(format!("The recording file could not be written: {e}")))?;
    prune(folder, KEPT);
    let timer = match threads::timer("session-record-limit", LIMIT, stop_at_limit) {
        Ok(timer) => Some(timer),
        Err(e) => {
            log::warn!(target: "system", "Session recording: no time-limit timer: {e}");
            None
        }
    };
    *state = Some(Recording {
        path: path.clone(),
        out,
        began: clock.monotonic(),
        clock,
        entries: 0,
        test_mode,
        observer: None,
        timer,
    });
    RECORDING.store(true, Ordering::SeqCst);
    drop(state);
    // The run observer is added with the state lock let go: the wiring calls it holding its
    // own list, and `stop` removes it the same way, so the two locks are never held crosswise.
    let id = observers().add(Arc::new(InputTap));
    let kept = {
        let mut state = lock(&STATE);
        match state.as_mut() {
            Some(running) if running.path == path => {
                running.observer = Some(id);
                None
            }
            // Stopped meanwhile (the time limit): unhook at once.
            _ => Some(id),
        }
    };
    if let Some(id) = kept {
        observers().remove(id);
    }
    log::info!(target: "system", "Session recording started: {}", path.display());
    Ok(Started {
        path,
        ends_at: now + LIMIT,
    })
}

/// Ends the running recording; `not_ready` when none runs.
pub(crate) fn stop() -> Result<Stopped, CallError> {
    finish().ok_or_else(|| CallError::new("No recording is running.", Code::NotReady))
}

/// The timer's end: the recording stops at its limit.
fn stop_at_limit() {
    if let Some(done) = finish() {
        log::info!(
            target: "system",
            "Session recording stopped at its {MAX_MINUTES}-minute limit: {} ({} entries)",
            done.path.display(),
            done.entries
        );
    }
}

/// Takes the recording out, unhooks it and closes its file.
fn finish() -> Option<Stopped> {
    let mut running = lock(&STATE).take()?;
    RECORDING.store(false, Ordering::SeqCst);
    if let Some(id) = running.observer.take() {
        observers().remove(id);
    }
    if let Some(timer) = running.timer.take() {
        timer.cancel();
    }
    if let Err(e) = running.out.flush() {
        log::warn!(target: "system", "Session recording: the file could not be written: {e}");
    }
    let took = running
        .clock
        .monotonic()
        .saturating_sub(running.began)
        .min(LIMIT);
    Some(Stopped {
        path: running.path,
        entries: running.entries,
        seconds: (took.as_secs_f64() * 1000.0).round() / 1000.0,
    })
}

/// Writes the entry `make` builds from the time since the start and whether this is test
/// mode (`None`: nothing to write). Past the limit nothing more is written (the timer ends
/// the recording; in test mode the program clock may run ahead of it).
fn write(make: impl FnOnce(u64, bool) -> Option<Entry>) {
    let mut state = lock(&STATE);
    let Some(running) = state.as_mut() else {
        return;
    };
    let since = running.clock.monotonic().saturating_sub(running.began);
    if since > LIMIT {
        RECORDING.store(false, Ordering::SeqCst);
        return;
    }
    let t_ms = u64::try_from(since.as_millis()).unwrap_or(u64::MAX);
    let Some(entry) = make(t_ms, running.test_mode) else {
        return;
    };
    match writeln!(running.out, "{}", session_file::to_line(&entry)) {
        Ok(()) => running.entries += 1,
        Err(e) => {
            log::warn!(target: "system", "Session recording: an entry could not be written: {e}");
        }
    }
}

/// The API observer: one atomic load while nothing records.
fn call_seen(seen: &CallSeen<'_>) {
    if !RECORDING.load(Ordering::Relaxed) || seen.call.starts_with("session.") {
        return;
    }
    write(|t_ms, test_mode| Some(call_entry(seen, t_ms, test_mode)))
}

/// A seen call as its line: a `window.*` call is a window action. Outside test mode only the
/// safe list's values are kept (the calls replay in test mode only, setting 11).
fn call_entry(seen: &CallSeen<'_>, t_ms: u64, test_mode: bool) -> Entry {
    let args: Value = if test_mode {
        seen.args.clone()
    } else {
        gremlin_core::control_safe::shown_args(seen.call, seen.args)
    };
    if seen.call.starts_with("window.") {
        return Entry::Window {
            t_ms,
            call: seen.call.into(),
            args,
        };
    }
    Entry::Call {
        t_ms,
        caller: seen.caller.into(),
        call: seen.call.into(),
        args,
        ms: (seen.took.as_secs_f64() * 1_000_000.0).round() / 1000.0,
        result: seen.result.into(),
    }
}

/// The run observer, hooked only while recording.
struct InputTap;

impl RunObserver for InputTap {
    fn event(&self, seen: &EventSeen) {
        if !RECORDING.load(Ordering::Relaxed) {
            return;
        }
        write(|t_ms, test_mode| input_entry(seen, t_ms, test_mode));
    }
}

/// An input event as its line; a Keyboard event only in test mode (setting 42), as `key N`.
fn input_entry(seen: &EventSeen, t_ms: u64, test_mode: bool) -> Option<Entry> {
    if seen.keyboard && !test_mode {
        return None;
    }
    let kind = if seen.keyboard {
        "key"
    } else {
        seen.kind.as_str()
    };
    Some(Entry::Input {
        t_ms,
        device: seen.device.clone(),
        control: session_file::control_text(kind, seen.index),
        value: seen.value,
    })
}

/// Keeps the newest `keep` recordings in `folder` (their names sort by start time).
fn prune(folder: &Path, keep: usize) {
    let Ok(read) = fs::read_dir(folder) else {
        return;
    };
    let mut names: Vec<String> = read
        .filter_map(Result::ok)
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| session_file::is_session_file(name))
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(keep);
    for name in &names[..extra] {
        if let Err(e) = fs::remove_file(folder.join(name)) {
            log::warn!(target: "system", "Session recording: {name} could not be removed: {e}");
        }
    }
}
