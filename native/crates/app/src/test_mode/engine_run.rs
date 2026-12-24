// SPDX-License-Identifier: GPL-3.0-only

//! The engine's Run: stop, start and the open profile (the spec's Run start and stop).

use super::*;

impl Engine {
    pub(super) fn stop_here(&self) {
        self.stop_with(false);
    }

    /// Stop; `restarting`: a Run start ends the Run going first, which writes no "Profile
    /// stopped" trace line (`CodeRunner._restarting`).
    pub(super) fn stop_with(&self, restarting: bool) {
        let tracer = self.tracer();
        tracer.timing_phase_begin("Run stop");
        gremlin_core::trace_response::timed("run.stop", || self.stop_run(restarting));
        tracer.timing_phase_end();
    }

    pub(super) fn stop_run(&self, restarting: bool) {
        let mut marks = run_log::Marks::new(Arc::clone(&self.time));
        self.input.set_handler(None);
        // Presses no longer switch a button or key (02 S41a: only while Run is on).
        self.table.run_stopped();
        let running = lock(&self.state).running;
        if running {
            // Every start has its stop in the system log, a restart too (06 S190); written
            // before the wiring lock is taken (no log or Tracer call under a lock).
            let name = run_log::profile_name(&lock(&self.state).path);
            log::log!(target: "system", run_log::START_STOP_LEVEL, "Profile stopped ({name})");
            if !restarting {
                self.tracer().event("Profile stopped");
            }
        }
        let mut slot = lock(&self.wiring);
        if running {
            // CUT_INPUT, first: OSC Feedback stops (nothing is sent after this).
            self.feedback.stop();
            if let Some(wiring) = slot.as_mut() {
                // CUT_INPUT: the actions' states are dropped, then every OSC button held is
                // released while the profile's callbacks still see it (`code_runner`
                // `_register_stop`).
                gremlin_actions::action_state::clear();
                self.osc.collect_begin();
                self.osc.release_held_events();
                for event in self.osc.collect_end(self.osc_sink()) {
                    wiring.process_event(event);
                }
                self.after(wiring);
                wiring.stop();
                self.after(wiring);
                // CANCEL: OSC's run ends and its last values go.
                self.osc_manager.stop();
            }
            // Stop's RELEASE_HELD stage ends with the wait for the key sender (`keyboard.
            // wait_sent`): the releases just queued go out before the drivers are reset.
            self.keys.0.wait_sent(SENDER_FLUSH);
            // The NEUTRAL stage: sound and speech stop taking requests.
            self.host.set_run(false);
            // After Stop's steps: devices released at rest, pads unplugged (06 S17).
            self.output.run_stopped();
        }
        drop(slot);
        lock(&self.state).running = false;
        if running {
            // The last mode, kept in memory during play, is saved now (`CodeRunner.stop`:
            // `mode_manager.flush_last_modes`, on the input thread).
            self.flush_last_modes();
        }
        marks.mark("stop stages");
        marks.report("stop", &self.tracer());
    }

    /// Runs the open profile in `mode` (the toolbar mode, `RunControl.start`), or, without
    /// one, its start-up mode (the headless test mode's `run.start` and Load Profile).
    pub(super) fn start_here(&self, mode: Option<&str>) -> Result<(), String> {
        self.start_as(mode, false)
    }

    /// `restarting`: a Run was going and ended just before (the trace says "restarted").
    pub(super) fn start_as(&self, mode: Option<&str>, restarting: bool) -> Result<(), String> {
        // Timing probes (01 S179): names the stall line's "waited for" (`RunControl.start`).
        let tracer = self.tracer();
        tracer.timing_phase_begin("Run start");
        let already = lock(&self.state).running;
        let result = gremlin_core::trace_response::timed("run.start", || self.start_run(mode));
        tracer.timing_phase_end();
        match &result {
            Ok(()) if !already && lock(&self.state).running => {
                let (name, mode) = {
                    let state = lock(&self.state);
                    (run_log::profile_name(&state.path), state.mode.clone())
                };
                log::log!(target: "system", run_log::START_STOP_LEVEL, "Profile started ({name})");
                tracer.event(&run_log::started_event(restarting, &mode));
            }
            Err(error) => tracer.event(&format!("Profile start failed: {error}")),
            Ok(()) => {}
        }
        result
    }

    pub(super) fn start_run(&self, mode: Option<&str>) -> Result<(), String> {
        let mut marks = run_log::Marks::new(Arc::clone(&self.time));
        let (mut profile, mode) = {
            let state = lock(&self.state);
            if state.running {
                return Ok(());
            }
            let profile = state
                .profile
                .clone()
                .ok_or_else(|| "no profile is open".to_owned())?;
            let mode = mode.map_or_else(|| startup_mode(&profile), str::to_owned);
            (profile, mode)
        };
        // This Run's actions report their state afresh (`action_state.clear`, 09 S157).
        gremlin_actions::action_state::clear();
        // The input modules' claims read again: a module saved since the last read counts
        // for this Run (`module_bus.reload()`, 02 S43, S48).
        self.modules.reload_configured();
        // Options > General > vJoy > Keep vJoy devices awake, read before the claimed vJoy
        // devices are opened (`output.keep_alive_enabled`, 06 S54).
        self.output
            .set_keep_alive(keep_alive_on(self.sources.config()));
        // OSC's file read again; its inputs decide whether the profile uses OSC
        // (`profile_uses_osc`), and the OSC bindings follow their input's uid; one whose
        // input is gone never runs (`refresh_osc_items`, D-09-OSC-FILE decision 2).
        self.osc.reload();
        self.osc.set_uses_osc(osc_host::profile_uses_osc(&profile));
        let missing = osc_host::refresh_osc_items(&mut profile, &self.osc.rows());
        marks.mark("OSC reload");
        if missing > 0 {
            log::warn!(
                target: "system",
                "{missing} OSC binding(s) not run: their OSC input no longer exists"
            );
        }
        // Options > Action > Macro > Default delay, read when the Run starts
        // (`profile.options_macro_delay`, `code_runner._start`).
        lock(&self.factory).set_options_macro_delay(macro_delay(self.sources.config()));
        let logical = self.logical_now();
        // The user scripts load first (`_setup_user_scripts`): their callbacks become
        // bindings of the profile this Run is built from.
        let loading = gremlin_core::trace_response::timed("run.scripts_load", || {
            scripts::load(
                &profile,
                &scripts::LoadWith {
                    user_folder: self.user_folder.clone(),
                    clock: Arc::clone(&self.time),
                    logical: logical.clone(),
                    layout: crate::program_key_layout::key_layout(),
                    inputs: self.app_inputs(),
                    output: self.output.clone(),
                    osc_output: Arc::new(AppScriptOsc::new(
                        self.script_osc_targets(),
                        Box::new(self.host.clone()),
                        gremlin_core::trace::global().clone(),
                    )),
                    osc_inputs: Arc::new(AppOscInputs(Arc::clone(&self.osc))),
                    logical_inputs: self.logical_inputs(),
                    errors: Arc::clone(&lock(&self.script_errors)),
                },
            )
        });
        marks.mark("user scripts");
        // A script that can't load stops the Run before it starts (06 S10, S12).
        if !loading.failed.is_empty() {
            return Err(loading.failed.join("\n"));
        }
        scripts::set_active(Some(Arc::clone(&loading.run)));
        let built = gremlin_core::trace_response::timed("run.build", || {
            Wiring::build_with_logical_device(&loading.profile, &lock(&self.factory), logical)
        });
        scripts::set_active(None);
        let mut wiring = built.map_err(|e| e.to_string())?;
        marks.mark("profile setup");
        // Status, not a problem: Info, so it is not in a Warning log (`CodeRunner._start`). The
        // script callbacks are the bindings the scripts added to the profile.
        let sequences = binding_count(&profile);
        let callbacks = binding_count(&loading.profile).saturating_sub(sequences);
        log::info!(
            target: "system",
            "Gremlin start: {sequences} UI sequences, {callbacks} script callbacks, mode={mode}"
        );
        wiring.set_outputs(self.outputs());
        wiring.set_input_state(Box::new(self.app_inputs()));
        // The Logical Device Loop notice, once per Run (logged and kept: test mode has no
        // notifications).
        wiring.set_notice_sink(self.told.wiring_sink());
        // A script or Condition that meets a failing vJoy driver: the error box (06 Q10).
        wiring.set_error_sink(self.told.wiring_error_sink());
        // The Input Monitor (Live Log Reader): each event and the bindings it matched.
        wiring.set_monitor(Arc::new(crate::monitor_tap::EngineMonitorTap::new(
            Arc::clone(&self.monitor),
            self.output.clone(),
        )));
        // The Trace tab's WIRING line and current input (the module layer's tracer and names).
        wiring.set_trace_tap(self.modules.trace_tap().clone());
        wiring.run_scope().set_host(Arc::new(self.input.clone()));
        let weak = self.me.clone();
        wiring.run_scope().set_runner(Arc::new(move || {
            if let Some(engine) = weak.upgrade() {
                engine.on_timers();
            }
        }));
        // Output modules read, claimed vJoy devices opened, before any input (06 S106).
        gremlin_core::trace_response::timed("run.open_outputs", || {
            self.output.run_started(wiring.run_scope().clone());
        });
        marks.mark("open outputs");
        // Sound and speech take requests from the Run's start (`AudioPlayer.start`,
        // `TTSManager.start`, before the mode starts).
        self.host.set_run(true);
        wiring.start(&mode);
        marks.mark("mode start");
        scripts::start_periodics(&loading.run, &loading.periodics, wiring.run_scope());
        let loads = self.after(&mut wiring);
        *lock(&self.wiring) = Some(wiring);
        // Every stick button and key starts the Run switched off; presses switch them from
        // now on, before any input reaches the profile (`input_cache.reset_switched`, 02 S41a).
        self.table.run_started();
        lock(&self.state).running = true;
        let weak = self.me.clone();
        self.input.set_handler(Some(Box::new(move |event| {
            if let Some(engine) = weak.upgrade() {
                engine.handle_event(event);
            }
        })));
        // `OscRuntime().start()`: the Run's input state starts fresh and OSC counts as running.
        self.osc.run_started();
        self.osc_manager.start();
        marks.mark("OSC start");
        // `_refresh_axes`: the vJoy Initial Values, always (06 S8), then the axes sent
        // again when the switch is on (02 S42).
        gremlin_core::trace_response::timed("run.initial_values", || {
            axis_refresh::write_initial_values(&profile, &self.output);
        });
        let mut loads = loads;
        if axis_refresh::switched_on(self.sources.config(), axis_refresh::ON_RUN_START) {
            if let Some(wiring) = lock(&self.wiring).as_mut() {
                self.refresh_axes(wiring);
                loads.extend(self.after_input(wiring));
            }
        }
        // After the Initial Values: the first resend shows them (D-09-OSC-FEEDBACK).
        marks.mark("initial values");
        let path = lock(&self.state).path.clone();
        self.feedback
            .start((!path.is_empty()).then_some(path.as_str()));
        marks.mark("OSC feedback");
        marks.report("start", &self.tracer());
        self.load_requested(loads);
        Ok(())
    }

    /// Opens the profile file at `path`; once it has been read, the Run stops and it
    /// replaces the open profile (a file that can't be read leaves both as they are). Answers
    /// whether the read replaced characters (said in the log, once per file).
    pub(super) fn open_here(&self, path: &str) -> Result<bool, String> {
        // The window's decoder (04, new encoding statement): a declared encoding honoured.
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let decoded = gremlin_core::file_text::decode(&bytes).map_err(|e| e.to_string())?;
        let text = decoded.text.as_ref();
        let profile = profile_xml::read(text).map_err(|e| e.to_string())?;
        self.stop_here();
        *lock(&self.wiring) = None;
        self.profile_changed(&profile);
        // The scripts start loading at profile load, without waiting for them (the engine's
        // own list; the program's follows its own open profile).
        if let Some(own) = lock(&self.own_scripts).as_ref() {
            own.open(text, path);
        }
        let mut state = lock(&self.state);
        state.mode = startup_mode(&profile);
        state.paused = false;
        state.path = path.to_owned();
        state.profile = Some(profile);
        if decoded.replaced && gremlin_core::file_text::first_replaced_log(path) {
            let name = std::path::Path::new(path)
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            log::warn!(target: "system", "{name}: {}", gremlin_core::error::CHARACTERS_REPLACED_SENTENCE);
        }
        Ok(decoded.replaced)
    }
}
