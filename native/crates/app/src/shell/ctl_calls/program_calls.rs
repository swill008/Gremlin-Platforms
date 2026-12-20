// SPDX-License-Identifier: GPL-3.0-only

//! `program.exit`, `program.restart`, `program.version` and `program.paths` (13, control API
//! batch 1).
//!
//! The exit is the program's ordinary quit (01: S1-S24: the Run stops, the Device Helper and
//! everything outside the Run end, History closes), started a moment after the answer is sent,
//! so the caller gets its reply before the pipe closes. Unsaved profile changes are never lost
//! silently: the call answers `busy`, naming the profile and every window with unsaved edits,
//! unless it is given `discard: true`; `save: true` saves the open profile first (the "(by
//! API)" save) but never other windows' edits. The quit doesn't ask the windows to close (the
//! API has asked its own question), so the main window's close question never shows; the main
//! window's position and size are saved by its `aboutToQuit` handler (`Main.qml`, 01 S79),
//! which the queued exit reaches. `program.restart` is the
//! same with the restart flag set (`Backend.setRestartOnExit`), and is refused in test mode
//! (answer 6a: the test harness starts the program again itself).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::control::{CallError, Code, PROTOCOL_VERSION};
use serde_json::{json, Map, Value};

use super::Parts;

/// How long after the answer the quit starts (the reply is written before the pipe closes).
pub(crate) const EXIT_DELAY: Duration = Duration::from_millis(300);

/// What would be lost by ending the program now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Unsaved {
    /// The open profile has unsaved changes.
    pub profile: bool,
    /// The titles of the shown windows with unsaved edits (tool windows; the main window's
    /// open page or editor).
    pub windows: Vec<String>,
}

/// [`ProgramParts::unsaved`] in the program: the profile through the `Backend`, the windows
/// through their own `hasUnsavedWork()` questions.
pub(crate) fn real_unsaved(backend: usize) -> Result<Unsaved, CallError> {
    let profile = super::backend_call_at(backend, "contains_unsaved", &json!([]))?.as_bool()
        == Some(true);
    Ok(Unsaved {
        profile,
        windows: gremlin_ui::window_plumbing::tools::qt::unsaved_windows(),
    })
}

/// What the program calls give: the program's facts and its quit.
pub(crate) struct ProgramParts {
    /// `version.json`'s version.
    pub version: String,
    /// The release name ("R2").
    pub release: String,
    /// `version.json`'s commit ("" when it has none).
    pub commit: String,
    /// The running program file.
    pub exe: PathBuf,
    /// The named folders and files (`program.paths`), in the order shown.
    pub paths: Vec<(String, PathBuf)>,
    /// `Backend.restart_on_exit`: read after the event loop (quit S22).
    pub restart: Arc<AtomicBool>,
    /// Ends the event loop without asking the windows to close (`app_exit_later`); the
    /// ordered quit follows.
    pub quit: Arc<dyn Fn() + Send + Sync>,
    /// What has unsaved edits, given the main window's `Backend` address (main thread).
    pub unsaved: Arc<dyn Fn(usize) -> Result<Unsaved, CallError> + Send + Sync>,
    /// Set once an exit was asked for (a second ask answers the same, nothing more).
    pub exiting: AtomicBool,
}

fn not_ready() -> CallError {
    CallError::new(
        "The program's window isn't ready yet. Wait a moment, then try again.",
        Code::NotReady,
    )
}

fn program(p: &Parts) -> Result<&ProgramParts, CallError> {
    p.program.as_ref().ok_or_else(not_ready)
}

fn flag(args: &Map<String, Value>, key: &str) -> bool {
    args.get(key) == Some(&Value::Bool(true))
}

/// `program.exit` (`restart` false) and `program.restart` (true).
pub(crate) fn exit(
    p: &Parts,
    args: &Map<String, Value>,
    restart: bool,
) -> Result<Value, CallError> {
    let name = if restart {
        "program.restart"
    } else {
        "program.exit"
    };
    if restart && p.test_mode {
        return Err(CallError::new(
            "program.restart is refused in test mode; the test harness starts the program again itself.",
            Code::Refused,
        ));
    }
    let prog = program(p)?;
    let (save, discard) = (flag(args, "save"), flag(args, "discard"));
    if save && discard {
        return Err(CallError::new(
            format!("{name} takes save or discard, not both."),
            Code::BadArgs,
        ));
    }
    if prog.exiting.load(Ordering::SeqCst) {
        return Ok(
            json!({"exiting": true, "restart": restart, "saved": false, "discarded": false}),
        );
    }
    let found = (prog.unsaved)(p.backend)?;
    let unsaved = found.profile || !found.windows.is_empty();
    let mut saved = false;
    if !discard {
        // Everything is checked before anything is saved: a refused call changes nothing.
        let mut names = Vec::new();
        if found.profile && !save {
            names.push("the open profile".to_owned());
        }
        names.extend(found.windows.iter().map(|w| format!("\"{w}\"")));
        if !names.is_empty() {
            return Err(CallError::new(
                format!(
                    "Unsaved changes in {}; the program is not ended. Save or close them first, \
                     or give discard: true to end without saving.",
                    names.join(", ")
                ),
                Code::Busy,
            ));
        }
        if found.profile {
            super::profile_save(p, &Map::new())?;
            saved = true;
        }
    }
    if prog.exiting.swap(true, Ordering::SeqCst) {
        return Ok(
            json!({"exiting": true, "restart": restart, "saved": saved, "discarded": false}),
        );
    }
    if restart {
        prog.restart.store(true, Ordering::SeqCst);
    }
    ::log::warn!(target: "system", "API: {name}: the program ends now");
    let quit = Arc::clone(&prog.quit);
    if let Err(error) = gremlin_core::threads::timer("control API exit", EXIT_DELAY, move || quit())
    {
        prog.exiting.store(false, Ordering::SeqCst);
        return Err(CallError::failed(format!(
            "The quit couldn't start: {error}"
        )));
    }
    Ok(json!({
        "exiting": true,
        "restart": restart,
        "saved": saved,
        "discarded": unsaved && discard,
    }))
}

/// `program.version`.
pub(crate) fn version(p: &Parts) -> Result<Value, CallError> {
    let prog = program(p)?;
    let built = std::fs::metadata(&prog.exe)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(Value::Null, |d| json!(iso_utc(d.as_secs())));
    Ok(json!({
        "version": prog.version,
        "release": prog.release,
        "commit": if prog.commit.is_empty() { Value::Null } else { json!(prog.commit) },
        "built": built,
        "api_version": PROTOCOL_VERSION,
        "exe": prog.exe.display().to_string(),
        "test_mode": p.test_mode,
    }))
}

/// `program.paths`.
pub(crate) fn paths(p: &Parts) -> Result<Value, CallError> {
    let prog = program(p)?;
    let mut map = Map::new();
    map.insert("exe".into(), json!(prog.exe.display().to_string()));
    for (name, path) in &prog.paths {
        map.insert(name.clone(), json!(path.display().to_string()));
    }
    Ok(Value::Object(map))
}

/// Seconds since 1970 as `YYYY-MM-DDTHH:MM:SSZ` (UTC; days to a date by the civil calendar).
pub(crate) fn iso_utc(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// The time now as [`iso_utc`] (for tests and logs).
#[cfg(test)]
pub(crate) fn now_iso() -> String {
    iso_utc(
        gremlin_core::clock::Clock::now(&gremlin_core::clock::SystemClock)
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_are_civil_utc() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_798_761_599), "2026-12-31T23:59:59Z");
        assert_eq!(now_iso().len(), 20);
    }
}
