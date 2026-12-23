// SPDX-License-Identifier: GPL-3.0-only

//! The engine's parts and helpers: what the runtime and the screens ask of it (the open profile, the output module, the rules checks), `shutdown`, the tracer.

use std::borrow::Borrow;

use super::*;

impl Engine {
    /// True over the fakes (test mode): the `test.*` calls exist and control stays on.
    pub(crate) fn test_mode(&self) -> bool {
        self.fakes.is_some()
    }

    /// The open profile's file and a copy of it (none before one is opened).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Save Diagnostics (feature qt)")
    )]
    pub(crate) fn open_profile_with_path(&self) -> Option<(String, Profile)> {
        let state = lock(&self.state);
        state.profile.clone().map(|p| (state.path.clone(), p))
    }

    /// A copy of the open profile (none before one is opened).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn open_profile(&self) -> Option<Profile> {
        lock(&self.state).profile.clone()
    }

    /// The output module (its claims, for where Map to vJoy sends).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn output_module(&self) -> OutputModule {
        self.output.clone()
    }

    /// `input_monitor.device_name(uid)`: the name every screen shows for a device.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn device_shown_name(&self, uid: &str) -> String {
        self.monitor.device_name(uid)
    }

    /// An axis as Trace names it: the user's own name first (02 S150).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Trace tab (feature qt)")
    )]
    pub(crate) fn axis_label(&self, uid: &str, axis: u32) -> String {
        self.sources.axis_label(uid, axis)
    }

    /// The sound, speech, OSC and command services (clones share everything).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Options window (feature qt)")
    )]
    pub(crate) fn host(&self) -> Host {
        self.host.clone()
    }

    /// The Input Monitor capture.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Live Log (feature qt)")
    )]
    pub(crate) fn input_monitor(&self) -> Arc<InputMonitor> {
        Arc::clone(&self.monitor)
    }

    /// `listener.gremlin_active`: a profile runs.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Live Log (feature qt)")
    )]
    pub(crate) fn running_check(&self) -> Arc<dyn Fn() -> bool + Send + Sync> {
        let me = self.me.clone();
        Arc::new(move || me.upgrade().is_some_and(|e| lock(&e.state).running))
    }

    /// The own-pads list the real Xbox bus keeps (none on the fakes).
    pub(crate) fn own_pads(&self) -> Option<Arc<gremlin_drivers::xbox_own_pads::OwnPads>> {
        self.own_pads.clone()
    }

    /// The input thread's heartbeat, for Log When Not Responding (`watchdog::wire`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "called by the Qt program")
    )]
    pub(crate) fn input_heartbeat(&self) -> Arc<dyn crate::watchdog::Heartbeat> {
        Arc::new(self.input.clone())
    }

    /// The keyboard and mouse hooks' one owner: the program keeps it for the Macro recorder's
    /// and the listener's mouse hook (`hook_host::set_program_hooks`).
    pub(crate) fn hook_host(&self) -> Arc<HookHost> {
        Arc::clone(&self.hooks)
    }

    /// the keyboard hook starts, unless `no_hooks`. Once.
    pub(crate) fn start_listener(&self) {
        self.hooks.start();
    }

    /// TEST-RULES: this test builds damage on purpose; its world's checks are left out.
    #[cfg(test)]
    pub(crate) fn rules_off(&self) {
        self.rules_off.store(true, Ordering::SeqCst);
    }

    /// TEST-RULES: the rule problems of the open profile, the module files and (the Run
    /// stopped first when it still runs) what a Run leaves behind.
    #[cfg(test)]
    pub(crate) fn rules_problems(&self) -> Vec<String> {
        use gremlin_core::rules;
        let mut out = Vec::new();
        let keys = gremlin_core::wiring::KeyService::new(crate::program_key_layout::key_layout());
        let logical = self.logical_now();
        let logical_has = move |uid: Option<&str>, kind: Option<InputType>, id: Option<i64>| {
            let (Some(kind), Some(id)) = (kind, id.and_then(|i| u32::try_from(i).ok())) else {
                return false;
            };
            logical.resolve(uid.unwrap_or(""), kind, id).is_some()
        };
        let macro_problems = move |action: &profile_xml::Element| {
            gremlin_actions::macro_action::MacroData::from_element(action, &keys)
                .map(|data| data.problems)
                .unwrap_or_default()
        };
        let env = rules::ProfileEnv {
            logical_has: Some(&logical_has),
            macro_problems: Some(&macro_problems),
        };
        let profile = lock(&self.state).profile.clone();
        if let Some(profile) = profile {
            out.extend(rules::profile(
                &profile,
                &std::collections::HashSet::new(),
                &env,
            ));
        }
        out.extend(rules::modules(
            &self.modules_folder,
            &[],
            &gremlin_core::modules::DeviceContext::default(),
        ));
        if lock(&self.state).running {
            self.stop_here();
        }
        out.extend(self.rules_run_problems());
        out
    }

    /// TEST-RULES: what the Run in its present state holds (`rules::after_stop`), without
    /// stopping it.
    #[cfg(test)]
    pub(crate) fn rules_run_problems(&self) -> Vec<String> {
        use gremlin_core::rules;
        let mut out = Vec::new();
        if let Some(wiring) = lock(&self.wiring).as_ref() {
            let (held_keys, held_buttons, temporary_modes) = wiring.rules_state();
            out.extend(rules::after_stop(&rules::Stopped {
                scope: Some(wiring.run_scope()),
                output: Some(&self.output),
                held_keys,
                held_buttons,
                temporary_modes,
                active: lock(&self.state).running,
                ..rules::Stopped::default()
            }));
        }
        out
    }

    /// TEST-RULES: fails the test with the damage its world is left in.
    #[cfg(test)]
    pub(super) fn rules_check(&self) {
        if self.rules_off.load(Ordering::SeqCst) || std::thread::panicking() {
            return;
        }
        gremlin_core::rules::fail_on_damage(&self.rules_problems(), "in the test's engine");
    }

    /// Test mode's fakes (the tests).
    #[cfg(test)]
    pub(crate) fn test_fakes(&self) -> &Fakes {
        self.fakes.as_ref().expect("test mode")
    }

    /// Ends the input thread (bounded).
    /// Input events dropped so far (threads.list's `dropped_events`, 13 S91): the pump's queue
    /// was full or closed, plus events no device route took.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "threads.list reads it; the Qt program runs the shell (feature qt)"
        )
    )]
    pub fn dropped_events(&self) -> u64 {
        self.pump_wake.dropped() + gremlin_drivers::events::unrouted()
    }

    /// The input thread's queue now and its highest since start (`threads.list`, 01 S235).
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "threads.list reads it; the Qt program runs the shell (feature qt)"
        )
    )]
    pub fn input_queue(&self) -> (u64, u64) {
        (self.input.queue_depth(), self.input.queue_highest())
    }

    pub fn shutdown(&self) {
        // TEST-RULES (D-TEST-RULES-FAIL): a test that left the profile, the module files or
        // the Run damaged fails here, with the rule's code.
        #[cfg(test)]
        self.rules_check();
        self.hooks.stop();
        self.screen_saver.end();
        self.keys.0.stop();
        self.hook_queue.close();
        self.source.stop();
        self.watch.stop();
        self.stop_pump();
        let _ = self.input.stop(Duration::from_secs(2));
    }

    /// The Timing summary's CPU figure: the input thread's CPU seconds (its handle is taken
    /// on that thread) and the program's (`trace_timing._cpu`, 01 S179).
    pub(super) fn tracer(&self) -> gremlin_core::trace::Tracer {
        lock(&self.tracer).clone()
    }

    /// A test's own tracer for the input path (RAW, Timing, the module taps).
    #[cfg(test)]
    pub(super) fn use_tracer(&self, tracer: &gremlin_core::trace::Tracer) {
        *lock(&self.tracer) = tracer.clone();
        self.modules.trace_tap().set_tracer(tracer.clone());
        self.output.trace_tap().set_tracer(tracer.clone());
    }

    pub(super) fn install_timing_cpu(&self) {
        let cell: Arc<OnceLock<gremlin_os_win::cpu_times::ThreadCpu>> = Arc::default();
        let taken = Arc::clone(&cell);
        let _ = self.input.call(move || {
            if let Some(cpu) = gremlin_os_win::cpu_times::ThreadCpu::of_current_thread() {
                let _ = taken.set(cpu);
            }
        });
        gremlin_core::trace::global().set_timing_cpu(Some(Arc::new(move || {
            Some(gremlin_core::trace_timing::CpuReading {
                which: "input",
                thread_s: cell.get()?.seconds()?,
                process_s: gremlin_os_win::cpu_times::process_seconds()?,
            })
        })));
    }

    pub(super) fn outputs(&self) -> Outputs {
        let mut outputs = Outputs::new(
            Box::new(self.output.clone()),
            Box::new(self.output.clone()),
            Box::new(self.keys.clone()),
            // The mouse sender keeps what it sends for `outputs.recent` (13 S68).
            Box::new(RecordedMouse::new(
                if self.live {
                    Box::new(WinMouse::real()) as Box<dyn MouseSender>
                } else {
                    Box::new(self.sent.clone())
                },
                self.vjoy_out.recent().clone(),
            )),
        );
        outputs.set_sound_player(Box::new(self.host.clone()));
        outputs.set_speech_service(Box::new(self.host.clone()));
        outputs.set_osc_sender(Box::new(self.host.clone()));
        outputs.set_osc_runtime(self.osc.clone());
        outputs.set_command_launcher(Box::new(self.host.clone()));
        outputs
    }

    /// What actions and scripts read of other inputs and outputs.
    pub(super) fn app_inputs(&self) -> AppInputs {
        let sources = self.sources.clone();
        AppInputs {
            table: self.table.clone(),
            modules: self.modules.clone(),
            output: self.output.clone(),
            devices: Arc::new(move |guid| sources.listed(guid)),
            osc: Some(Arc::clone(&self.osc)),
        }
    }

    /// Where OSC's events go: the input thread, in order with the calls.
    pub(super) fn osc_sink(&self) -> Arc<dyn Fn(Event) + Send + Sync> {
        let input = self.input.clone();
        let engine = self.me.clone();
        Arc::new(move |event| {
            if let Some(engine) = engine.upgrade() {
                engine.tell_osc_listeners(&event);
            }
            // Refused (and counted) while no Run is on, as any input then.
            let _ = input.deliver(event);
        })
    }

    /// The connected devices, their twin names and aliases, as the module store's folder
    /// rules read them (`store.device_dir`, `sync_dir_name`).
    pub(crate) fn device_context(&self) -> gremlin_core::modules::DeviceContext {
        self.sources.gate_sources().context()
    }

    /// The owner of which controls a device has (03 S151) over this engine's devices and folder.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "used by the windows' worlds (feature qt)")
    )]
    pub(crate) fn device_controls(
        self: &Arc<Self>,
        devices: Arc<crate::runtime::devices::DeviceList>,
    ) -> Arc<crate::known_controls::DeviceControls> {
        let engine = Arc::downgrade(self);
        crate::known_controls::DeviceControls::new(
            devices,
            self.modules_folder.clone(),
            Arc::new(move || {
                engine
                    .upgrade()
                    .map(|e| e.device_context())
                    .unwrap_or_default()
            }),
        )
    }

    /// `output.refresh()`: Run's output claims are read again (after a module file changed).
    pub(crate) fn refresh_output(&self) {
        self.output.refresh();
    }

    /// `device_initialization.output_vjoy_devices()`: the vJoy devices the program's device
    /// list has as outputs, ascending.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "used by the editors' worlds (feature qt)")
    )]
    pub(crate) fn output_vjoy_ids(&self) -> Vec<u32> {
        let mut ids = self.vjoy.ids();
        ids.sort_unstable();
        ids
    }

    /// `OscRuntime().add_recorder`: the callback hears every OSC input event, and the port is
    /// held open while any recorder is registered.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "used by the editors' worlds (feature qt)")
    )]
    pub(crate) fn add_osc_recorder(&self, recorder: crate::osc_host::Recorder) -> u64 {
        let id = self.osc.add_recorder(recorder);
        self.osc_manager
            .hold_open(gremlin_os_win::osc_manager::RECORDER_TOKEN);
        id
    }

    /// `OscRuntime().remove_recorder`: the port is let go with the last recorder.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(dead_code, reason = "used by the editors' worlds (feature qt)")
    )]
    pub(crate) fn remove_osc_recorder(&self, id: u64) {
        self.osc.remove_recorder(id);
        if !self.osc.has_recorders() {
            self.osc_manager
                .release_open(gremlin_os_win::osc_manager::RECORDER_TOKEN);
        }
    }

    /// The open profile's owner the program's facts name devices for (set once, after it is
    /// built).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the program's open profile (feature qt)")
    )]
    pub(crate) fn set_open_profile(&self, profile: &Arc<crate::profile_host::ProfileHost>) {
        // A second owner never replaces the first: the program has one open profile.
        let _ = self.open_profile.set(Arc::downgrade(profile));
        // The names shown before it knew only the built-ins and the drivers'.
        self.sources.forget_names();
    }

    /// A device's name as every screen shows it: the one naming rule (02 S151,
    /// [`crate::profile_host::ProfileHost::device_name`]), from any spelling of its id; `held`
    /// is the name the profile holding the binding stored ("" when none). Before the open
    /// profile's owner is set (an engine without the program's shell) only a built-in's
    /// name, the connected device's driver name and `held` are known ("" for any other
    /// device); a text that is no device id is named by itself, as the rule names it.
    pub(crate) fn device_name(&self, guid: &str, held: &str) -> String {
        self.device_name_from(guid, held, || self.source.devices())
    }

    /// [`Engine::device_name`] with the joystick driver's list from `joysticks`, asked only
    /// when the rule needs it (one build's facts hand in the list they made once).
    pub(super) fn device_name_from<L: Borrow<[DeviceSummary]>>(
        &self,
        guid: &str,
        held: &str,
        joysticks: impl FnOnce() -> L,
    ) -> String {
        if let Some(profile) = self.open_profile.get().and_then(Weak::upgrade) {
            return profile.device_name(guid, held);
        }
        let wanted = norm(guid);
        if wanted.len() != 32 || !wanted.chars().all(|c| c.is_ascii_hexdigit()) {
            return guid.to_owned();
        }
        if let Some(name) = gremlin_core::references::builtin_name(guid) {
            return name.to_owned();
        }
        let listed = joysticks();
        let listed: &[DeviceSummary] = listed.borrow();
        listed
            .iter()
            .find(|d| norm(&guid_text(&d.device_guid)) == wanted)
            .map_or_else(|| held.trim().to_owned(), device_name)
    }

    /// What Search, Health and the Xbox page ask the running program (read live, each time).
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn program_facts(self: &Arc<Self>) -> Arc<EngineFacts> {
        Arc::new(EngineFacts(Arc::downgrade(self)))
    }

    /// The input listener's event streams (what the listener's signals are for it).
    pub(crate) fn program_bus(&self) -> Arc<crate::program_bus::ProgramBus> {
        Arc::clone(&self.listen)
    }

    /// `util._is_output_device`: a vJoy device the profile writes to (not one read as an input)
    /// or one of Gremlin's own Xbox pads.
    pub(crate) fn is_output_device(&self, guid: &str) -> bool {
        let wanted = gremlin_core::modules::guid_key(guid);
        let same = |text: &str| gremlin_core::modules::guid_key(text) == wanted;
        if self.sources.input_axes().iter().any(|(g, _)| same(g)) {
            return false;
        }
        self.sources.devices().iter().any(|summary| {
            if !same(&guid_text(&summary.device_guid)) {
                return false;
            }
            vjoy_ids()
                .iter()
                .any(|&id| gremlin_drivers::fakes::vjoy_guid(id) == summary.device_guid)
                || self.own_pads.as_ref().is_some_and(|pads| {
                    pads.note_device(
                        summary.vendor_id,
                        summary.product_id,
                        &guid_text(&summary.device_guid),
                    )
                })
        })
    }

    /// The Xbox bus (the fake ViGEm in test mode): the Xbox page reads each pad's last report.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn xbox_bus(&self) -> Arc<dyn XboxDriver> {
        Arc::clone(&self.xbox)
    }

    /// `output.vjoy_modules()` as the modules themselves (the Xbox and Auto Mapping screens), read
    /// fresh.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn vjoy_module_objects(&self) -> Vec<(u32, gremlin_core::modules::Module)> {
        self.output.vjoy_module_objects()
    }

    /// OSC's port manager (the OSC screens follow it).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the OSC screens (feature qt)")
    )]
    pub(crate) fn osc_manager(&self) -> OscManager {
        self.osc_manager.clone()
    }

    /// OSC output's routes (server and targets) from OSC's module file now (`osc.diagnose`,
    /// 09 S194); the defaults when there is no file.
    #[cfg(feature = "qt")]
    pub(crate) fn osc_routes(&self) -> gremlin_os_win::osc_net::OscRoutes {
        super::osc::read_osc_routes(&self.modules_folder)
    }

    /// `output.vjoy_modules()`: the vJoy output modules (vJoy number, name, claim), read fresh.
    #[cfg_attr(
        not(any(test, feature = "qt")),
        allow(
            dead_code,
            reason = "used by the editors' worlds and the screens (feature qt)"
        )
    )]
    pub(crate) fn vjoy_module_claims(&self) -> Vec<(u32, String, Claim)> {
        self.output.vjoy_module_claims()
    }

    /// `output.vjoy_driver_ids`: the fake driver's layout, 8 axes, the device's buttons and
    /// 2 hats; nothing for a vJoy it doesn't list (`vjoy_turned_off`).
    pub(crate) fn vjoy_driver_ids(
        &self,
        vjoy_id: u32,
        kind: Kind,
    ) -> std::collections::BTreeSet<u32> {
        vjoy_driver_ids_from(&self.vjoy.ids(), vjoy_id, kind, || {
            self.vjoy_button_count(vjoy_id)
        })
    }

    /// How many buttons vJoy device `vjoy_id` has (the real driver reads the device's layout,
    /// about ten driver calls).
    pub(super) fn vjoy_button_count(&self, vjoy_id: u32) -> u32 {
        gremlin_core::trace_response::timed("dev.vjoy_layout", || self.vjoy.button_count(vjoy_id))
    }

    /// The OSC rows' `uid_of(kind, number)` from OSC's module file (None: no file, or no
    /// such input).
    #[cfg(feature = "qt")]
    pub(crate) fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        let input_type = match kind {
            Kind::Axis => InputType::JoystickAxis,
            Kind::Hat => InputType::JoystickHat,
            Kind::Button | Kind::Key => InputType::JoystickButton,
        };
        let doc = super::osc::read_osc_doc(&self.modules_folder)?;
        gremlin_core::osc_rows::load_inputs(doc.get("inputs")?)
            .rows
            .into_iter()
            .find(|r| r.input_type == input_type && r.id == i64::from(number))
            .and_then(|r| r.uid_text().map(str::to_owned))
    }

    /// The same lookup for one picker build: OSC's module file is read and parsed once, when
    /// the first label asks (none for a build with no OSC label), and every label of that
    /// build shares it. The next build calls this again and reads fresh.
    #[cfg(feature = "qt")]
    pub(crate) fn osc_uids(&self) -> gremlin_core::output_devices::OscUids {
        let folder = self.modules_folder.clone();
        let read = std::sync::OnceLock::new();
        Arc::new(move |kind, number| {
            let lookup = read.get_or_init(|| {
                super::osc::read_osc_doc(&folder).map(|doc| ModuleSources::osc_uid_of(&doc))
            });
            lookup.as_ref().and_then(|uid_of| uid_of(kind, number))
        })
    }

    /// What other threads hand to the main thread (speech); the loop in `main` runs it.
    pub fn main_thread(&self) -> Arc<MainJobs> {
        Arc::clone(&self.main)
    }

    /// OSC's module file was written, replaced or restored (oscFeedbackChanged,
    /// oscServerSettingsChanged, oscDeviceReloaded): Feedback reads its rows and settings
    /// again, mid-Run too (09 S155). Any thread; OSC's file owner calls it.
    pub fn osc_file_changed(&self) {
        self.live_osc.refresh_routes();
        self.feedback.file_changed();
    }

    /// Waits (bounded) until every key the program sent has been sent, heard by the fake
    /// keyboard hook and handled, including the keys that handling sent in turn.
    pub(super) fn settle_keys(&self) {
        for _ in 0..8 {
            self.keys.0.wait_sent(SENDER_FLUSH);
            if self.input.call_wait(|| (), INPUT_WAIT).is_err() || self.keys.0.pending() == 0 {
                return;
            }
        }
    }
}

/// `output.vjoy_driver_ids` over the driver's vJoy ids `ids`: 8 axes, the device's buttons
/// (`buttons`, asked only for a listed device's buttons) and 2 hats; nothing for a vJoy the
/// driver doesn't list (`vjoy_turned_off`).
pub(super) fn vjoy_driver_ids_from(
    ids: &[u32],
    vjoy_id: u32,
    kind: Kind,
    buttons: impl FnOnce() -> u32,
) -> std::collections::BTreeSet<u32> {
    if !ids.contains(&vjoy_id) {
        return std::collections::BTreeSet::new();
    }
    let count = match kind {
        Kind::Axis => AXIS_COUNT,
        Kind::Button => buttons(),
        Kind::Hat => HATS,
        Kind::Key => 0,
    };
    (1..=count).collect()
}
