// SPDX-License-Identifier: GPL-3.0-only

//! The control API's `state`, `profile.load`, `run.start` and `run.stop` over the main window's one
//! open profile (13 S20): the profile's path and title and whether it has unsaved changes come from
//! the window's `Backend`, the Run's state (run, paused, mode, tracing, Health) from the engine.
//! `profile.load` refuses while the open profile has unsaved changes and loads the file through the
//! window's `Backend` (the one profile the pages edit; the file is read once, and the window's
//! profile change hands the engine the window's copy). `run.start` / `run.stop` ask the window
//! (`Backend.activate_gremlin`, on the main thread) and wait here for its answer (`runStartHandled`
//! / `runStopHandled`), bounded. [`state_now`] gives the `state` answer from any thread (Save
//! Diagnostics' Running now, 01 S254), the window's fields through one bounded hop.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{timeout_error, Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::error::OLD_LAYOUT_SENTENCE;
use gremlin_core::notices::MainThread;
use serde_json::{json, Map, Value};

use crate::main_run::RunWaits;
use crate::test_mode::Engine;

/// The long calls' limit, as the engine's own `profile.load` has it.
const LONG: Duration = Duration::from_secs(120);
/// How long `profile.load` waits for the engine to follow the window's new profile.
const FOLLOW_WAIT: Duration = Duration::from_secs(10);
/// `run.stop`'s answer when the input thread refused the Stop (its queue full).
const STOP_REFUSED: &str = "The Stop was refused: the input thread is busy.";

/// The main window's `Backend` rules by name (a failed one is the call's `failed`).
pub(crate) trait Window: Send + Sync {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError>;
}

/// The `Backend` object at an address (`data_calls` asks it too).
pub(crate) struct BackendObject(pub(crate) usize);

impl Window for BackendObject {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        let answer = gremlin_ui::backend_model::call_address(self.0, name, args);
        match answer.get("ok") {
            Some(value) => Ok(value.clone()),
            None => Err(CallError::failed(
                answer["error"]["message"]
                    .as_str()
                    .unwrap_or("The main window didn't answer.")
                    .to_owned(),
            )),
        }
    }
}

/// What the calls read: the engine and the main window.
struct Parts {
    engine: Arc<Engine>,
    window: Arc<dyn Window>,
    /// What the window's Run and Stop answers set (`runStartHandled`, `runStopHandled`).
    waits: Arc<RunWaits>,
}

impl Parts {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        self.window.call(name, args)
    }

    fn text(&self, name: &str) -> String {
        self.call(name, &json!([]))
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    fn unsaved(&self) -> bool {
        self.call("contains_unsaved", &json!([]))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }
}

/// Registers the two calls (the second registration of a name replaces the engine's).
pub(crate) fn register(api: &ControlApi, engine: Arc<Engine>, backend: usize) {
    if backend == 0 {
        return;
    }
    register_over(
        api,
        engine,
        Arc::new(BackendObject(backend)),
        crate::main_run::program_waits(),
    );
}

/// The same over any window (the tests').
fn register_over(
    api: &ControlApi,
    engine: Arc<Engine>,
    window: Arc<dyn Window>,
    waits: Arc<RunWaits>,
) {
    let parts = Arc::new(Parts {
        engine,
        window,
        waits,
    });
    let p = Arc::clone(&parts);
    // The Run's answer comes on the main thread, so these two cannot run there: the request
    // goes to the main thread, the wait stays on the call's own thread (D-13-RUN-WAIT).
    let run = Arc::clone(&parts);
    api.register(
        "run.start",
        CallSpec::new("Starts the open profile.").timeout(LONG),
        Arc::new(move |_| run_set(&run, true)),
    );
    let stop = Arc::clone(&parts);
    api.register(
        "run.stop",
        CallSpec::new("Stops the profile.").timeout(LONG),
        Arc::new(move |_| run_set(&stop, false)),
    );
    api.register(
        "state",
        CallSpec::new(
            "Version, profile, whether the profile is running, mode, tracing, Health count.",
        )
        .main_thread(),
        Arc::new(move |_| Ok(state(&p))),
    );
    api.register(
        "profile.load",
        CallSpec::new("Opens a profile file {path}.")
            .main_thread()
            .timeout(LONG)
            .arg(
                "path",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The profile file's full path."),
            ),
        Arc::new(move |args| profile_load(&parts, args)),
    );
}

/// `control_api._state`: the engine's answer with the window's profile fields.
fn state(p: &Parts) -> Value {
    with_window(p.engine.state(), Ok(window_facts(p)))
}

/// The window's own fields of `state`, read on the window's thread: the open profile's path and
/// title, whether it has unsaved changes, and its Run facts (`_run_state`, `gremlinPaused`,
/// `currentMode`); a value the window cannot read is null (`_guarded`).
fn window_facts(p: &Parts) -> Map<String, Value> {
    let read = |name: &str| p.call(name, &json!([])).unwrap_or(Value::Null);
    let mut facts = Map::new();
    facts.insert("profile".into(), Value::String(p.text("profile_path")));
    facts.insert("profile_name".into(), Value::String(p.text("window_title")));
    facts.insert("unsaved".into(), Value::Bool(p.unsaved()));
    facts.insert(
        "run".into(),
        run_state(p).map_or(Value::Null, |text| Value::String(text.to_owned())),
    );
    facts.insert("paused".into(), read("gremlin_paused"));
    facts.insert("mode".into(), read("current_mode"));
    facts
}

/// The engine's `state` with the window's fields over the engine's own and how the previous run
/// ended (01 S233, 13 S140). When the window's fields couldn't be read, `window_error` says why,
/// the five facts the engine holds stay (profile, title, Run, paused, mode) and `unsaved` is null:
/// only the window knows whether its profile has unsaved changes.
fn with_window(mut state: Value, window: Result<Map<String, Value>, String>) -> Value {
    if let Some(map) = state.as_object_mut() {
        match window {
            Ok(facts) => map.extend(facts),
            Err(why) => {
                map.insert("unsaved".into(), Value::Null);
                map.insert("window_error".into(), Value::String(why));
            }
        }
        map.insert("previous_exit".into(), crate::previous_run::state_json());
    }
    state
}

/// The main window's `Backend` (its address from `program_screens`, the one owner); none
/// before the window was made.
pub(crate) fn program_window() -> Option<Arc<dyn Window>> {
    crate::program_screens::backend_owner()
        .map(|backend| Arc::new(BackendObject(backend)) as Arc<dyn Window>)
}

/// The `state` call's answer from any thread (Save Diagnostics' Running now, 01 S254): the
/// window's fields are read on the window's thread through one bounded hop (at once when
/// called there). When `window` is none or the hop isn't answered within `limit`, the answer
/// keeps the engine's own profile, title, Run, paused and mode facts, `unsaved` is null (not
/// known), and `window_error` says why.
pub(crate) fn state_now(
    engine: Arc<Engine>,
    window: Option<Arc<dyn Window>>,
    main: &dyn MainThread,
    limit: Duration,
) -> Value {
    let facts = match window {
        None => Err("The main window isn't built yet.".to_owned()),
        Some(window) => {
            let parts = Parts {
                engine: Arc::clone(&engine),
                window,
                waits: crate::main_run::program_waits(),
            };
            super::window_calls::hop(main, limit, move || window_facts(&parts))
                .map_err(|started| timeout_error("The window's own facts", limit, started).text)
        }
    };
    with_window(engine.state(), facts)
}

/// `control_api._profile_load`.
fn profile_load(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let path = args.get("path").and_then(Value::as_str).unwrap_or_default();
    if !Path::new(path).is_absolute() {
        return Err(CallError::new("Give the full path.", Code::BadArgs));
    }
    if !Path::new(path).is_file() {
        return Err(CallError::new(
            format!("No profile file '{path}'."),
            Code::NotFound,
        ));
    }
    // A file in the old layout is never opened through the API, and never opens the update
    // window: the answer is the sentence alone (13 S185, 16 S305). Nothing was opened or changed.
    if gremlin_ui::main_window::backend::profile_files::is_old_layout_file(path) {
        return Err(CallError::failed(OLD_LAYOUT_SENTENCE));
    }
    if p.unsaved() {
        return Err(CallError::new(
            "The open profile has unsaved changes, so save or discard them in the program first.",
            Code::NotReady,
        ));
    }
    let before = p.text("profile_path");
    p.call("load_profile", &json!([path]))?;
    let now = p.text("profile_path");
    if !same_path(&now, path) {
        let state = p.call("state", &json!([]))?;
        let reason = state["load_problem"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .trim_end_matches('.')
            .to_owned();
        let mut text = format!("The profile '{path}' didn't open");
        if !reason.is_empty() {
            text.push_str(&format!(": {reason}"));
        }
        if !before.is_empty() && same_path(&now, &before) {
            text.push_str(&format!("; '{before}' is still open."));
        } else if !now.is_empty() {
            text.push_str(&format!("; '{now}' is open instead."));
        } else {
            text.push_str("; a new, empty profile is open instead.");
        }
        return Err(CallError::failed(text));
    }
    // The window's profile change handed the engine the window's copy (the file is not read
    // again); wait, bounded, until it has taken it.
    if !p.engine.wait_input(FOLLOW_WAIT) {
        log::warn!(target: "system", "The engine did not follow the loaded profile in time.");
    }
    // Health is worked out for the new profile before the answer, so a script asking
    // `health.list` or `state` at once gets the new count (13 S72: not the old profile's).
    if let Some(health) = crate::main_health::program_health() {
        health.count();
    }
    // What the read noted (replaced characters), in the same field and form as `profile.import`'s:
    // a list, empty when there is none (13 S72). A failed call counts as "no warnings": the
    // profile did open.
    let warnings = p
        .call("load_warnings", &json!([]))
        .ok()
        .filter(Value::is_array)
        .unwrap_or_else(|| json!([]));
    Ok(json!({"profile": path, "load_warnings": warnings}))
}

/// `control_api._run_state`.
fn run_state(p: &Parts) -> Result<&'static str, CallError> {
    let starting = p.call("state", &json!([]))?["starting"]
        .as_bool()
        .unwrap_or(false);
    Ok(if starting {
        "starting"
    } else if p.engine.run_active() {
        "running"
    } else {
        "stopped"
    })
}

/// `control_api._run_send`, on the main thread: asks for the Run (or Stop). `done` when
/// nothing is left to wait for (already in the wanted state).
fn run_send(p: &Parts, run: bool) -> Result<(bool, &'static str), CallError> {
    let state = run_state(p)?;
    if state == if run { "running" } else { "stopped" } {
        return Ok((true, state));
    }
    if !(run && state == "starting") {
        // A Run already on its way isn't asked for again: its answer follows.
        let answer = p.call("activate_gremlin", &json!([run]))?;
        if !run && answer["refused"] == json!(true) {
            // The Stop never reached the input thread: no answer will come (06 section 12,
            // question 15 a). The Run goes on.
            return Err(CallError::failed(STOP_REFUSED.to_owned()));
        }
        if run {
            // A Run the input thread refused (its queue full) isn't Starting: no answer will
            // come, so the call ends now with what runs (06 THR-QUICK-STOP).
            let now = run_state(p)?;
            if now != "starting" {
                return Ok((true, now));
            }
        }
    }
    if !p.engine.input_is_running() {
        return Ok((true, run_state(p)?));
    }
    Ok((false, state))
}

/// A Run that didn't start, under the heading the program shows.
fn run_failed(reason: &str) -> CallError {
    const HEADING: &str = "The profile couldn't start";
    let reason = reason.trim();
    let mut text = if reason.starts_with(HEADING) {
        reason.to_owned()
    } else if reason.is_empty() {
        format!("{HEADING}.")
    } else {
        format!("{HEADING}: {reason}")
    };
    if !text.ends_with('.') {
        text.push('.');
    }
    CallError::failed(text)
}

fn run_late(run: bool) -> CallError {
    CallError::new(
        format!(
            "The Run didn't {} within {} s.",
            if run { "start" } else { "stop" },
            LONG.as_secs()
        ),
        Code::Timeout,
    )
}

/// `control_api._run_set`: the request goes to the main thread (`Backend.activate_gremlin`),
/// the wait for its answer stays here.
fn run_set(p: &Arc<Parts>, run: bool) -> Result<Value, CallError> {
    let clock = SystemClock;
    let deadline = clock.monotonic() + LONG;
    // Armed before the request, so the answer cannot come first.
    let mark = p.waits.mark();
    let (tx, rx) = std::sync::mpsc::channel();
    let asked = Arc::clone(p);
    p.engine.main_thread().post(Box::new(move || {
        let _ = tx.send(run_send(&asked, run));
    }));
    let (done, state) = rx.recv_timeout(LONG).map_err(|_| run_late(run))??;
    if done {
        if run && state != "running" {
            return Err(run_failed(""));
        }
        return Ok(json!({"run": state}));
    }
    let left = deadline.saturating_sub(clock.monotonic());
    if run {
        match p.waits.wait_started(mark, left) {
            None => Err(run_late(true)),
            Some((false, error)) => Err(run_failed(&error)),
            Some((true, _)) => Ok(json!({"run": "running"})),
        }
    } else if p.waits.wait_stopped(mark, left) {
        Ok(json!({"run": "stopped"}))
    } else {
        Err(run_late(false))
    }
}

/// `util.same_path`: the same file, whatever the spelling (case, slashes).
fn same_path(a: &str, b: &str) -> bool {
    let key = |text: &str| text.replace('/', "\\").to_lowercase();
    !a.is_empty() && !b.is_empty() && key(a) == key(b)
}

#[cfg(test)]
mod tests;
