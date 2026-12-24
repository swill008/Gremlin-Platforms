// SPDX-License-Identifier: GPL-3.0-only

//! The engine's control calls: run start and stop, profile load, `state`, device lookup.

use super::facts::TestFacts;
use super::*;

impl Engine {
    // ---- The calls (on the control API's threads) -------------------------------------

    pub(super) fn on_input<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Engine) -> T + Send + 'static,
        wait: Duration,
    ) -> Result<T, CallError> {
        let weak = self.me.clone();
        let outcome = self
            .input
            .call_wait(move || weak.upgrade().map(|engine| f(&engine)), wait)
            .map_err(|e| CallError::new(e.to_string(), Code::Timeout))?;
        outcome.ok_or_else(|| CallError::failed("The program is closing."))
    }

    /// The headless test mode's `run.start`: the engine's own copy in its start-up mode.
    pub(super) fn ctl_run_start(&self) -> Result<Value, CallError> {
        let started = self.on_input(|e| e.start_here(None), RUN_WAIT)?;
        started.map_err(|reason| {
            let mut text = format!("The profile couldn't start: {reason}");
            if !text.ends_with('.') {
                text.push('.');
            }
            CallError::failed(text)
        })?;
        Ok(json!({"run": "running"}))
    }

    /// The headless test mode's `run.stop`.
    pub(super) fn ctl_run_stop(&self) -> Result<Value, CallError> {
        self.on_input(Engine::stop_here, RUN_WAIT)?;
        Ok(json!({"run": "stopped"}))
    }

    pub(crate) fn profile_load(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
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
        let owned = path.to_owned();
        let replaced = self
            .on_input(move |engine| engine.open_here(&owned), RUN_WAIT)?
            .map_err(|reason| {
                let stop = if reason.ends_with('.') { "" } else { "." };
                CallError::failed(format!("The profile '{path}' didn't open: {reason}{stop}"))
            })?;
        // A list, empty when the read noted nothing (13 S72).
        let warnings = if replaced {
            vec![gremlin_core::error::CHARACTERS_REPLACED_SENTENCE]
        } else {
            Vec::new()
        };
        Ok(json!({"profile": path, "load_warnings": warnings}))
    }

    /// What Health asks the running program for one question (Health reads the device list,
    /// the output module and the OSC and Logical Device files): nothing is listed until a
    /// question needs it. A build asks [`Engine::build_facts`] instead.
    pub(super) fn health_facts(&self) -> TestFacts<'_> {
        TestFacts::new(self)
    }

    /// The program's version `state` reports; the first call wins (`control_api` makes it).
    pub(crate) fn set_version(&self, version: &str) {
        let _ = self.version.set(version.to_owned());
    }

    pub(crate) fn state(&self) -> Value {
        // Health is counted with no engine lock held: its facts name devices through the
        // open profile's owner, which takes the profile's lock, and that owner's
        // `editing_locked` takes `state` (slots -> state); holding `state` here would invert it.
        let health = match self.health_count.get() {
            Some(count) => count(),
            None => {
                let profile = lock(&self.state).profile.clone();
                profile.as_ref().map_or(0, |profile| {
                    // The box lines from the one owner the toolbar and health.list read.
                    let rules = gremlin_actions::validity::rules();
                    let boxes = crate::main_health::box_lines(profile, Some(&rules));
                    health::broken_count_of(profile, &self.build_facts(), &boxes)
                })
            }
        };
        let state = lock(&self.state);
        let name = Path::new(&state.path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        json!({
            "version": self.version.get().cloned().unwrap_or_default(),
            "api_version": gremlin_core::control::PROTOCOL_VERSION,
            "profile": state.path,
            "profile_name": name,
            "unsaved": false,
            "run": if state.running { "running" } else { "stopped" },
            "paused": state.paused,
            "mode": state.mode,
            // The tracer (core::trace) and the open profile's Health count.
            "tracing": gremlin_core::trace::global().enabled(),
            "health": health,
            "screen_saver_mode": self.screen_saver.state(),
        })
    }

    pub(super) fn find_device(&self, wanted: &str) -> Result<Guid, CallError> {
        let key = norm(wanted);
        self.source
            .devices()
            .iter()
            .find(|d| device_name(d) == wanted || norm(&guid_text(&d.device_guid)) == key)
            .map(|d| d.device_guid)
            .ok_or_else(|| {
                CallError::new(
                    format!("No device '{wanted}' (devices lists them)."),
                    Code::NotFound,
                )
            })
    }
}
