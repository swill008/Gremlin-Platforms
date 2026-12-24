// SPDX-License-Identifier: GPL-3.0-only

//! `program.exit`, `program.restart`, `program.version` and `program.paths` (13, control API
//! batch 1).
//!
//! The exit is the program's ordinary quit (01: S1-S24: the Run stops, the Device Helper and
//! everything outside the Run end, History closes), started once the answer has been written
//! (`ControlApi::after_answer`, 13 S61), so the caller gets its reply before the pipe closes.
//! Inside `api.batch` the exit may only be the last call (M11), and the quit waits for the
//! batch's answer. Unsaved profile changes are never lost
//! silently: the call answers `busy`, naming the profile and every window with unsaved edits,
//! unless it is given `discard: true`; `save: true` saves the open profile first (the "(by
//! API)" save) but never other windows' edits, and while that save would leave unfinished boxes
//! out it is `busy` naming them, as `profile.save` is, unless `without_unfinished: true`. A window that can't let the program end now
//! (the update window while it converts) makes it `busy` with its own words even with
//! `discard: true`. The quit doesn't ask the windows to close (the
//! API has asked its own question), so the main window's close question never shows; the main
//! window's position and size are saved by its `aboutToQuit` handler (`Main.qml`, 01 S79),
//! which the queued exit reaches. `program.restart` is the
//! same with the restart flag set (`Backend.setRestartOnExit`), and is refused in test mode
//! (answer 6a: the test harness starts the program again itself). `program.restart {qt_env}`
//! gives the next start Qt switches from the checked list (13 S135; refused: a name off the list
//! or a slow one; bad_args: a value the switch doesn't take); `qml.debug.start` restarts the same
//! way with the QML debug server for the next start (13 S134). What the next start gets is kept
//! with the quit, after the answer, and is never saved (`start_flags::set_next_start`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gremlin_core::control::{CallError, Code, ControlApi, PROTOCOL_VERSION};
use serde_json::{json, Map, Value};

use super::Parts;
use crate::start_flags::{check_qt_env, NextStart, QtEnvRefusal};

/// Who asked, as the restarted copy's log lines say it.
pub(crate) const RESTART_ASKED_BY: &str = "control API (program.restart)";

/// What would be lost by ending the program now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Unsaved {
    /// The open profile has unsaved changes.
    pub profile: bool,
    /// The titles of the shown windows with unsaved edits (tool windows; the main window's
    /// open page or editor).
    pub windows: Vec<String>,
    /// Why a shown window can't let the program end now, which `discard: true` doesn't
    /// override (the update window while it converts: "The files are being converted.").
    pub busy: Vec<String>,
}

/// [`ProgramParts::unsaved`] in the program: the profile through the `Backend`, the windows
/// through their own `hasUnsavedWork()` and `busyReason()` questions.
pub(crate) fn real_unsaved(window: &dyn super::MainWindowCalls) -> Result<Unsaved, CallError> {
    let profile = window.call("contains_unsaved", &json!([]))?.as_bool() == Some(true);
    Ok(Unsaved {
        profile,
        windows: gremlin_ui::window_plumbing::tools::qt::unsaved_windows(),
        busy: gremlin_ui::window_plumbing::tools::qt::busy_reasons(),
    })
}

/// Asks the main window what has unsaved edits.
pub(crate) type UnsavedFn =
    Arc<dyn Fn(&dyn super::MainWindowCalls) -> Result<Unsaved, CallError> + Send + Sync>;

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
    /// What has unsaved edits, given the main window's `Backend` (main thread).
    pub unsaved: UnsavedFn,
    /// Set once an exit was asked for (a second ask answers the same, nothing more).
    pub exiting: AtomicBool,
    /// Keeps what the next start gets (`start_flags::set_next_start`), with the restart flag.
    pub next_start: Arc<dyn Fn(NextStart) + Send + Sync>,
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

/// `program.exit` (`restart` false) and `program.restart {qt_env?}` (true); the quit is left to
/// `api` to start after the answer.
pub(crate) fn exit(
    p: &Parts,
    args: &Map<String, Value>,
    restart: bool,
    api: &ControlApi,
) -> Result<Value, CallError> {
    if !restart {
        return end_program(p, args, "program.exit", None, api);
    }
    refused_in_test_mode("program.restart", p.test_mode)?;
    let qt_env = qt_env_arg(args.get("qt_env"))?;
    let shown: Map<String, Value> = qt_env
        .iter()
        .map(|(name, value)| (name.clone(), json!(value)))
        .collect();
    let next = NextStart {
        qml_debug: None,
        qt_env,
        asked_by: RESTART_ASKED_BY.to_owned(),
    };
    let mut answer = end_program(p, args, "program.restart", Some(next), api)?;
    if let Value::Object(map) = &mut answer {
        map.insert("qt_env".to_owned(), Value::Object(shown));
    }
    Ok(answer)
}

/// A restart whose next start gets `next` (`qml.debug.start`, called `name`): the checks and
/// the quit of `program.restart`.
pub(crate) fn restart_with(
    p: &Parts,
    args: &Map<String, Value>,
    name: &str,
    next: NextStart,
    api: &ControlApi,
) -> Result<Value, CallError> {
    refused_in_test_mode(name, p.test_mode)?;
    end_program(p, args, name, Some(next), api)
}

fn refused_in_test_mode(name: &str, test_mode: bool) -> Result<(), CallError> {
    match crate::start_flags::restart_refusal(name, test_mode) {
        Some(text) => Err(CallError::new(text, Code::Refused)),
        None => Ok(()),
    }
}

/// `qt_env {NAME: VALUE}` (13 S135): each from the checked list; a slow one is refused here
/// too (a restart is never a test copy's: `program.restart` is refused in test mode).
fn qt_env_arg(given: Option<&Value>) -> Result<Vec<(String, String)>, CallError> {
    let map = match given {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Object(map)) => map,
        Some(_) => {
            return Err(CallError::new(
                "qt_env is an object {NAME: VALUE}.",
                Code::BadArgs,
            ))
        }
    };
    let mut switches = Vec::with_capacity(map.len());
    for (name, value) in map {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Number(number) if number.is_u64() => number.to_string(),
            _ => {
                return Err(CallError::new(
                    format!("qt_env {name}: the value is text or a whole number."),
                    Code::BadArgs,
                ))
            }
        };
        match check_qt_env(name, &text, false) {
            Ok(()) => switches.push((name.clone(), text)),
            Err(QtEnvRefusal::BadValue(why)) => {
                return Err(CallError::new(format!("qt_env: {why}."), Code::BadArgs))
            }
            Err(refusal) => {
                return Err(CallError::new(
                    format!("qt_env: {}.", refusal.text()),
                    Code::Refused,
                ))
            }
        }
    }
    Ok(switches)
}

/// The log line naming what the next start gets and who asked.
fn next_start_line(name: &str, next: &NextStart) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(ask) = &next.qml_debug {
        parts.push(format!(
            "the QML debug server (services {}, {})",
            ask.services.names().join(", "),
            ask.transport.text()
        ));
    }
    if !next.qt_env.is_empty() {
        let list: Vec<String> = next
            .qt_env
            .iter()
            .map(|(n, v)| format!("{n}={v}"))
            .collect();
        parts.push(format!("Qt switches {}", list.join(", ")));
    }
    (!parts.is_empty()).then(|| {
        format!(
            "API: {name}: the next start only gets {}, asked by {}",
            parts.join(" and "),
            next.asked_by
        )
    })
}

/// The ordered quit after the answer, with what a restart's next start gets (`next`, None for
/// `program.exit`).
fn end_program(
    p: &Parts,
    args: &Map<String, Value>,
    name: &str,
    next: Option<NextStart>,
    api: &ControlApi,
) -> Result<Value, CallError> {
    let restart = next.is_some();
    let prog = program(p)?;
    let (save, discard) = (flag(args, "save"), flag(args, "discard"));
    let without_unfinished = flag(args, super::WITHOUT_UNFINISHED);
    if save && discard {
        return Err(CallError::new(
            format!("{name} takes save or discard, not both."),
            Code::BadArgs,
        ));
    }
    if without_unfinished && (!save || discard) {
        // It only changes how a save goes; with nothing saved it would mislead.
        return Err(CallError::new(
            format!(
                "{name} takes without_unfinished only with save: true, not with discard: true."
            ),
            Code::BadArgs,
        ));
    }
    if prog.exiting.load(Ordering::SeqCst) {
        return Ok(json!({
            "exiting": true, "restart": restart, "saved": false, "discarded": false,
            "left_out": [],
        }));
    }
    let found = (prog.unsaved)(&*p.window)?;
    if !found.busy.is_empty() {
        // A window that can't let the program end now (13 S61): busy whatever the flags,
        // with its own words, and nothing is saved or closed.
        return Err(CallError::new(found.busy.join(" "), Code::Busy));
    }
    let unsaved = found.profile || !found.windows.is_empty();
    let mut saved = false;
    let mut left_out = json!([]);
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
            // The save's own question first (04 S11): busy naming the unfinished boxes, and
            // nothing saved or ended, unless without_unfinished.
            let answer = super::save_checked(
                p,
                without_unfinished,
                false,
                "The program is not ended and the profile wasn't saved",
                ", or discard: true to end without saving",
            )?;
            left_out = answer["left_out"].clone();
            saved = true;
        }
    }
    if prog.exiting.swap(true, Ordering::SeqCst) {
        return Ok(json!({
            "exiting": true, "restart": restart, "saved": saved, "discarded": false,
            "left_out": left_out,
        }));
    }
    ::log::warn!(target: "system", "API: {name}: the program ends now");
    if let Some(line) = next.as_ref().and_then(|n| next_start_line(name, n)) {
        ::log::warn!(target: "system", "{line}");
    }
    let quit = Arc::clone(&prog.quit);
    let restart_flag = Arc::clone(&prog.restart);
    let next_start = Arc::clone(&prog.next_start);
    // The restart and its next start are set with the quit, after the answer: an answer that
    // never goes out leaves nothing armed (M11).
    api.after_answer(Box::new(move || {
        if let Some(next) = next {
            next_start(next);
            restart_flag.store(true, Ordering::SeqCst);
        }
        quit();
    }));
    Ok(json!({
        "exiting": true,
        "restart": restart,
        "saved": saved,
        "discarded": unsaved && discard,
        "left_out": left_out,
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
