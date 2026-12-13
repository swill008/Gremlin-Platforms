// SPDX-License-Identifier: GPL-3.0-only

//! The control API's `state` and `profile.load` over the main window's one open profile
//! (13 S20; Python `control_api._state` and `_profile_load` read `Backend`): the profile's path
//! and title and whether it has unsaved changes come from the window's `Backend`, the Run's
//! state (run, paused, mode, tracing, Health) from the engine. `profile.load` refuses while the
//! open profile has unsaved changes, loads the file through the window's `Backend` (the one
//! profile the pages edit) and hands the same file to the Run's engine.

use std::path::Path;
use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use serde_json::{json, Map, Value};

use crate::test_mode::Engine;

/// The long calls' limit, as the engine's own `profile.load` has it.
const LONG: std::time::Duration = std::time::Duration::from_secs(120);

/// The main window's `Backend` rules by name (a failed one is the call's `failed`).
pub(crate) trait Window: Send + Sync {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError>;
}

/// The `Backend` object at an address.
struct BackendObject(usize);

impl Window for BackendObject {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        let answer = gremlin_ui::backend_model::call_address(self.0, name, args);
        match answer.get("ok") {
            Some(value) => Ok(value.clone()),
            None => Err(CallError::failed(
                answer["error"]["message"]
                    .as_str()
                    .unwrap_or("The main window did not answer.")
                    .to_owned(),
            )),
        }
    }
}

/// What the calls read: the engine and the main window.
struct Parts {
    engine: Arc<Engine>,
    window: Arc<dyn Window>,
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
    register_over(api, engine, Arc::new(BackendObject(backend)));
}

/// The same over any window (the tests').
fn register_over(api: &ControlApi, engine: Arc<Engine>, window: Arc<dyn Window>) {
    let parts = Arc::new(Parts { engine, window });
    let p = Arc::clone(&parts);
    api.register(
        "state",
        CallSpec::new("Version, profile, Run state, mode, tracing, Health count.").main_thread(),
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
    let mut state = p.engine.state();
    if let Some(map) = state.as_object_mut() {
        map.insert("profile".into(), Value::String(p.text("profile_path")));
        map.insert("profile_name".into(), Value::String(p.text("window_title")));
        map.insert("unsaved".into(), Value::Bool(p.unsaved()));
    }
    state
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
    // The Run reads its own copy of the file until the Run is wired to the one profile.
    p.engine.profile_load(args)?;
    Ok(json!({"profile": path}))
}

/// `util.same_path`: the same file, whatever the spelling (case, slashes).
fn same_path(a: &str, b: &str) -> bool {
    let key = |text: &str| text.replace('/', "\\").to_lowercase();
    !a.is_empty() && !b.is_empty() && key(a) == key(b)
}

#[cfg(test)]
mod tests;
