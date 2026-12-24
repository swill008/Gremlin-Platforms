// SPDX-License-Identifier: GPL-3.0-only

//! The engine as the runtime's parts: the device driver, vJoy set-up and hot-plug adapters, listeners and the quit path.

use super::*;

/// The runtime's parts (`runtime::Runtime`).
impl Engine {
    /// The joystick driver's list, for the device list.
    pub(crate) fn device_driver(self: &Arc<Self>) -> Arc<dyn DeviceDriver> {
        Arc::new(EngineDevices(Arc::downgrade(self)))
    }

    /// The fake vJoy driver's set-up, for the vJoy checks.
    pub(crate) fn vjoy_setup(self: &Arc<Self>) -> Arc<dyn VJoySetup> {
        Arc::new(EngineVJoy(Arc::downgrade(self)))
    }

    /// What a device list update tells the engine.
    pub(crate) fn hot_plug_sink(self: &Arc<Self>) -> Arc<dyn HotPlugSink> {
        Arc::new(EngineHotPlug(Arc::downgrade(self)))
    }

    /// Whether a Run is going (`binding_summary.editing_locked`).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Search and Health (feature qt)")
    )]
    pub(crate) fn run_active(&self) -> bool {
        lock(&self.state).running
    }

    /// The input modules' claim check as it is now (03 S13): the Binding Flow Editor's Setup
    /// tree lists only what it allows.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Binding Flow Editor reads it (feature qt)")
    )]
    pub(crate) fn input_gate(&self) -> gremlin_core::modules::InputGate {
        self.modules.gate()
    }

    /// The last position (-1..1) of each axis of a device, by axis number, from the input
    /// state every driver event keeps (the vJoy Viewer's bars start there).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the vJoy Viewer reads it (feature qt)")
    )]
    pub(crate) fn axis_positions(&self, device_guid: &str) -> Vec<(i64, f64)> {
        self.table
            .axes_of(device_guid)
            .into_iter()
            .map(|(index, value)| (i64::from(index), value))
            .collect()
    }

    /// `device_change_event.connect(listener)`: called, on the hot-plug's thread, whenever a
    /// device update changed the list (Health's results follow it).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "Search and Health (feature qt)")
    )]
    pub(crate) fn follow_device_changes(&self, listener: DeviceListener) {
        lock(&self.device_listeners).push(listener);
    }

    /// Follows the input module feed (`InputModuleRuntime().event.connect`): each joystick
    /// event its module lets through, on the input thread.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn follow_module_events(&self, listener: ModuleEventListener) {
        lock(&self.module_listeners).push(listener);
    }

    /// Follows OSC's inputs (Home's OSC card), from the thread that makes them.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the screens installed by the Qt program (feature qt)"
        )
    )]
    pub(crate) fn follow_osc_events(&self, listener: ModuleEventListener) {
        lock(&self.osc_listeners).push(listener);
    }

    /// How many screens follow the module feed (tests).
    #[cfg(test)]
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens' tests (feature qt)")
    )]
    pub(crate) fn module_listener_count(&self) -> usize {
        lock(&self.module_listeners).len()
    }

    /// Follows the Keyboard module's key events (`InputModuleRuntime().key_event.connect`):
    /// each key its claim lets through, on the input thread, before the Run's own check.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Keyboard page (feature qt)")
    )]
    pub(crate) fn follow_key_events(&self, listener: KeyEventListener) {
        lock(&self.key_listeners).push(listener);
    }

    /// OSC's inputs and what they do (live values, Send Test; the OSC page reads them).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the OSC page (feature qt)")
    )]
    pub(crate) fn osc_host(&self) -> Arc<AppOscHost> {
        Arc::clone(&self.osc)
    }

    /// What the last device list change was: "Name was unplugged.", "Name was plugged in." or "".
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window (feature qt)")
    )]
    pub(crate) fn last_device_change(&self) -> String {
        lock(&self.last_device_change).clone()
    }

    /// The listeners, called with no lock held.
    pub(super) fn tell_device_listeners(&self) {
        let listeners: Vec<DeviceListener> = lock(&self.device_listeners).clone();
        for listener in listeners {
            listener();
        }
    }

    /// A device's folder was made (02 S13): the stick takes its numbered name, if it has one.
    pub(crate) fn folder_made(&self, name: &str, guid: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.folder_made(name, guid);
        }
    }

    /// The folder an undone import made is gone (02 S13): its numbered name goes.
    pub(crate) fn folder_gone(&self, id_key: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.folder_gone(id_key);
        }
    }

    /// An imported setup moved to a plugged-in stick's id (03 S153).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the imported setups' question (feature qt)")
    )]
    pub(crate) fn id_moved(&self, old: &str, new: &str) {
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.id_moved(old, new);
        }
    }

    /// The event listener's hot-plug: the driver's device events reach it.
    pub(crate) fn set_hot_plug(&self, hot_plug: Arc<HotPlug>) {
        *lock(&self.hot_plug) = Some(hot_plug);
    }

    /// `devices.rescan` (control API batch 2): the device list read again at once, as the
    /// 0.2 s hot-plug update does (the driver's list only; nothing on the PC is reset or
    /// restarted). `not_ready` before the event listener's hot-plug exists.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the control API's devices.rescan (feature qt)")
    )]
    pub(crate) fn rescan_devices(&self) -> Result<crate::runtime::devices::Rescan, CallError> {
        let hot_plug = lock(&self.hot_plug).clone();
        hot_plug.map(|h| h.rescan_now()).ok_or_else(|| {
            CallError::new(
                "The program isn't ready for this yet. Wait a moment, then try again.",
                Code::NotReady,
            )
        })
    }

    /// S3 (the input listener's terminate): the hooks stop and the driver calls nothing more.
    pub(crate) fn close_listener(&self) {
        self.hooks.stop();
        self.hook_queue.close();
        self.source.stop();
    }

    /// S4 (`_stop_run_for_quit`): the Run stops on the input thread within `limit`; a Stop
    /// that takes longer is logged and quitting goes on; with the input thread gone it stops
    /// here.
    pub(crate) fn stop_for_quit(&self, limit: Duration) -> Result<(), String> {
        let weak = self.me.clone();
        match self.input.call_wait(
            move || {
                if let Some(engine) = weak.upgrade() {
                    engine.stop_here();
                }
            },
            limit,
        ) {
            Ok(()) => {}
            Err(gremlin_core::error::GremlinError::Timeout(_)) => {
                log::warn!(
                    target: "system",
                    "Quit: Stop on the {} took over {:.0} s; quitting anyway",
                    gremlin_core::input_thread::NAME,
                    limit.as_secs_f64()
                );
                // The last mode is still saved at quit (the hourly write is held and
                // written at quit, `deferred_write.schedule(..., hold=True)`).
                self.flush_last_modes();
            }
            Err(_) => self.stop_here(),
        }
        Ok(())
    }

    /// `store.module_file(name, guid).is_file()` (`_has_module_file`): by the store's folder
    /// rules (`store.device_dir`) with a name, else the folder holding the id.
    pub(crate) fn has_module_file(&self, name: &str, guid: &str) -> bool {
        let folders = gremlin_core::modules::read_folders(&self.modules_folder);
        let folder = if name.is_empty() {
            gremlin_core::modules::dir_of_id(&folders, guid).map(|f| f.path.clone())
        } else {
            let context = self.sources.gate_sources().context();
            match gremlin_core::modules::find_device_dir(&folders, &context, name, guid) {
                gremlin_core::modules::DeviceDir::Existing(found) => Some(found.path.clone()),
                gremlin_core::modules::DeviceDir::New(_) => None,
            }
        };
        folder.is_some_and(|f| f.join(MODULE_FILE).is_file())
    }

    /// `hidhide_setup.forget_devices(label_gone)` over the settings (test mode's HidHide is
    /// the fake driver; forgetting only edits the program's settings).
    pub(crate) fn forget_hidhide(&self, label_gone: &dyn Fn(&str) -> bool) -> Result<(), String> {
        let driver = gremlin_drivers::hidhide::FakeHidHide::default();
        let log = crate::runtime::device_env::HidHideLog::plain();
        let setup =
            gremlin_drivers::hidhide_setup::Setup::new(self.sources.config(), &driver, &log);
        setup.forget_devices(label_gone)
    }

    /// S8: the speech engine is released.
    pub(crate) fn close_speech(&self) {
        self.host.close_speech();
    }

    /// Screen Saver Mode's one instance (the shell's window and tray, the runtime's steps).
    pub(crate) fn screen_saver(&self) -> &Arc<crate::ssm::Ssm> {
        &self.screen_saver
    }

    /// S12 (`output.reset_drivers`): every vJoy released, every pad unplugged.
    pub(crate) fn release_drivers(&self) {
        self.output.run_stopped();
    }

    /// On the input thread: the unplugged stick's axes read centred, then what reads them is
    /// worked out again (05 S105).
    pub(super) fn centre_readers(&self, guid: &str) {
        self.table.centre_axes(guid);
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.centre_readers(guid);
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }

    /// The input listener's let-go: an unplugged stick's pressed buttons are let go and its hats
    /// centred, as its own input would (axes stay where they were): each release passes its
    /// input module's claim check on the input thread, like any stick input (06 S100,
    /// question 18 a, 2026-12-21).
    pub(super) fn let_go(&self, guid: &str) {
        let wanted = norm(guid);
        let mut buttons: Vec<u8> = Vec::new();
        let mut hats: Vec<u8> = Vec::new();
        {
            let mut moved = lock(&self.moved);
            moved.retain(|(input_type, index, device), _| {
                if norm(device) != wanted {
                    return true;
                }
                match *input_type {
                    INPUT_BUTTON => buttons.push(*index),
                    INPUT_HAT => hats.push(*index),
                    _ => return true,
                }
                false
            });
        }
        buttons.sort_unstable();
        hats.sort_unstable();
        let device = guid.to_lowercase();
        for &index in &buttons {
            let event = Event::new(
                InputType::JoystickButton,
                InputId::Index(u32::from(index)),
                &device,
                InputValue::Button(false),
            );
            self.table.set(&event);
            self.queue_joystick(event);
        }
        for &index in &hats {
            let event = Event::new(
                InputType::JoystickHat,
                InputId::Index(u32::from(index)),
                &device,
                InputValue::Hat(gremlin_core::event::HatDirection::Center),
            );
            self.table.set(&event);
            self.queue_joystick(event);
        }
        // 05 S105: its axes read centred from now on, and every Merge Axis and Dual Axis
        // Deadzone that reads it works its output out again, in order after the releases.
        let weak = self.me.clone();
        let stick = device.clone();
        let _ = self.input.call(move || {
            if let Some(engine) = weak.upgrade() {
                engine.centre_readers(&stick);
            }
        });
        if !buttons.is_empty() || !hats.is_empty() {
            let list = |ids: &[u8]| ids.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
            log::info!(
                target: "system",
                "Unplugged {device}: let go of buttons [{}], hats [{}]",
                list(&buttons),
                list(&hats)
            );
        }
    }
}
