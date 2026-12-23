// SPDX-License-Identifier: GPL-3.0-only

//! The engine's construction: `new`, `with`, `over`, `with_hook_port` and `build`.

use super::osc::{osc_feedback, read_osc_doc, read_osc_routes};
use super::*;

impl Engine {
    /// The fakes, the test clock, the input and output modules and the input thread
    /// (started). vJoy devices are opened at Run start (06 S106) and released at Stop.
    #[cfg(test)]
    pub fn new(user_folder: &Path) -> Result<Arc<Self>, String> {
        Self::with(user_folder, Arc::new(MainJobs::default()), None)
    }

    /// The engine over the fakes, `main` and, when given, the settings (one `Config` per
    /// process); without one it opens the user folder's own. The program builds through
    /// [`Engine::over`] (`Runtime::build_with`).
    #[cfg(test)]
    pub fn with(
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
    ) -> Result<Arc<Self>, String> {
        Self::over(Drivers::fakes(&VJOY_IDS), user_folder, main, config, None)
    }

    /// The engine over `drivers`: the fakes (test mode) or the real drivers (normal mode).
    /// `folders` are the program's data folders, frozen at start (the Screen Saver Mode journal
    /// follows their data folder, D50); none (the tests): read from the settings when built.
    pub(crate) fn over(
        drivers: Drivers,
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
        folders: Option<Arc<gremlin_core::data_folder::DataFolders>>,
    ) -> Result<Arc<Self>, String> {
        Self::build(
            drivers,
            user_folder,
            main,
            config,
            folders,
            HookChoice::Drivers,
        )
    }

    /// The engine over the fakes and a test's hook port (a `FakeHooks`; never a real hook).
    #[cfg(test)]
    pub(crate) fn with_hook_port(
        user_folder: &Path,
        port: Box<dyn HookPort>,
        no_hooks: bool,
    ) -> Result<Arc<Self>, String> {
        Self::build(
            Drivers::fakes(&VJOY_IDS),
            user_folder,
            Arc::new(MainJobs::default()),
            None,
            None,
            HookChoice::Port(port, no_hooks),
        )
    }

    pub(super) fn build(
        drivers: Drivers,
        user_folder: &Path,
        main: Arc<MainJobs>,
        config: Option<Arc<Config>>,
        folders: Option<Arc<gremlin_core::data_folder::DataFolders>>,
        hook_choice: HookChoice,
    ) -> Result<Arc<Self>, String> {
        let Drivers {
            clock,
            source,
            vjoy,
            xbox,
            fakes,
            live,
            own_pads,
        } = drivers;
        // The heartbeat is real time in both modes (01 S113): the watchdog and `threads.list`
        // read it on the program's clock, and test mode's fake clock moves only on
        // `test.step_clock` (13 S32), so a stall on it would never show (to-do 248).
        let input = InputThread::with_heartbeat_clock(Arc::clone(&clock), Arc::new(SystemClock));
        let (queue, receiver) = event_queue(QUEUE_CAPACITY);
        let pump_wake = queue.clone();
        source.start(queue).map_err(|e| e.to_string())?;
        let vjoy_out = VJoyOut::new(Arc::clone(&vjoy));
        let modules_folder = user_folder.join(MODULES_FOLDER);
        let output = OutputModule::new(
            Arc::new(vjoy_out.clone()),
            Arc::new(XboxOut::new(Arc::clone(&xbox)).with_recent(vjoy_out.recent().clone())),
            Arc::clone(&clock),
            &modules_folder,
        );
        // The settings the module layer reads (twin names, aliases, older calibration).
        let config = config.unwrap_or_else(|| {
            Arc::new(Config::open(
                user_folder.join(CONFIG_FILE),
                Arc::new(SystemClock) as Arc<dyn Clock>,
            ))
        });
        let sources = ModuleSources::new(source.devices(), Arc::clone(&config));
        let told = Arc::new(Told::default());
        let turn_wake = pump_wake.clone();
        told.set_turn(Arc::new(move || turn_wake.wake()));
        output.set_notice_sink(told.sink());
        let modules = InputModules::new();
        let labeler_sources = sources.clone();
        let labeler: gremlin_core::modules::ControlLabeler =
            Arc::new(move |device, kind, index| labeler_sources.control_label(device, kind, index));
        modules.trace_tap().set_labeler(Arc::clone(&labeler));
        output.trace_tap().set_labeler(labeler);
        let reader = sources.clone();
        modules.configure(
            &modules_folder,
            Arc::new(move || reader.gate_sources()),
            Some(sources.calibration_fallback()),
        );
        let table = InputStateTable::new();
        // The fake `keybd_event` remembers a key, then the fake keyboard hook hears it; the
        // input thread drains that hook's queue (`EventHandler._keyboard_handler`).
        let sent = Sent::default();
        let hook_queue = Arc::new(HookQueue::<KeyEvent>::new());
        let hook_rx = hook_queue.open(QUEUE_CAPACITY);
        let me_cell: Arc<OnceLock<Weak<Engine>>> = Arc::default();
        // The Input Monitor's, Input Tester's and Trace's device names: the one naming rule
        // (02 S151) with no holding profile. The engine is only reached through a Weak link.
        let namer_cell = Arc::clone(&me_cell);
        sources.set_namer(Arc::new(move |guid: &str| {
            namer_cell
                .get()
                .and_then(Weak::upgrade)
                .map(|engine| engine.device_name(guid, ""))
                .unwrap_or_default()
        }));
        let axis_cell = Arc::clone(&me_cell);
        sources.set_axis_namer(Arc::new(move |guid: &str, axis| {
            axis_cell
                .get()
                .and_then(Weak::upgrade)
                .map(|engine| engine.modules.axis_custom_name(guid, axis))
                .unwrap_or_default()
        }));
        // The hook callbacks' wake: one drain job on the input thread (D-HOOK-WAKE-DIRECT).
        let drain_pending = Arc::new(AtomicBool::new(false));
        let wake: Wake = {
            let (cell, pending) = (Arc::clone(&me_cell), Arc::clone(&drain_pending));
            Arc::new(move || request_drain(&cell, &pending))
        };
        let listen = crate::program_bus::ProgramBus::new();
        let feed: Arc<dyn MouseFeed> = Arc::clone(&listen) as Arc<dyn MouseFeed>;
        // The real hooks only in the real program with hooks on (`Live.hooks`, the program's
        // one `no_hooks` switch); test mode and every test: none, or a test's port.
        let hooks = match hook_choice {
            HookChoice::Drivers => match live {
                Some(Live { hooks }) => HookHost::for_program(!hooks, feed, Arc::clone(&wake)),
                None => HookHost::new(Box::new(NoHooks), feed, true, Arc::clone(&wake)),
            },
            #[cfg(test)]
            HookChoice::Port(port, no_hooks) => {
                HookHost::new(port, feed, no_hooks, Arc::clone(&wake))
            }
        };
        // Test mode's fake `keybd_event` remembers a key and the fake keyboard hook hears it.
        let heard: Arc<dyn Fn(KeyEvent) + Send + Sync> = {
            let (queue, cell) = (Arc::clone(&hook_queue), Arc::clone(&me_cell));
            Arc::new(move |event| {
                if queue.push(event) {
                    request_drain(&cell, &drain_pending);
                }
            })
        };
        let keys = SharedKeys(
            Arc::new(match live {
                Some(_) => WinKeySender::real(),
                None => WinKeySender::new(fake_key_send(sent.clone(), heard)),
            }),
            vjoy_out.recent().clone(),
        );
        let recorder = HostRecorder::new();
        let main_thread = Arc::clone(&main) as Arc<dyn MainThread>;
        // OSC output reads its routes from OSC's file (`osc_output._settings`). Test mode sends
        // through it only while loopback OSC is on (13 S55); otherwise it records (13 S32).
        let live_osc = {
            let folder = modules_folder.clone();
            LiveOsc::new(Arc::new(move || read_osc_routes(&folder)))
        };
        let loopback_of: Arc<OnceLock<OscManager>> = Arc::default();
        let (hosts, spoken_on) = if live.is_some() {
            // Voice Settings' files live in the data folder fixed at start (09 S185).
            let data_folder = match &folders {
                Some(folders) => folders.data_folder(),
                None => gremlin_core::data_folder::DataFolders::new(
                    user_folder.parent().unwrap_or(user_folder),
                    Some(Arc::clone(&config)),
                )
                .data_folder(),
            };
            (
                Hosts::real(&config, main_thread, &live_osc, Path::new(&data_folder)),
                Arc::default(),
            )
        } else {
            let (hosts, spoken_on) = Hosts::recording(&recorder, main_thread);
            let manager = Arc::clone(&loopback_of);
            let loopback = Arc::new(move || manager.get().is_some_and(OscManager::loopback_on));
            (
                hosts.with_test_osc(&recorder, &live_osc, loopback),
                spoken_on,
            )
        };
        let host = Host::new(hosts).with_modules(modules_folder.clone());
        // OSC's inputs: read from the module file, applied on the input thread's timers.
        let osc_modules = modules_folder.clone();
        let osc_mode = Arc::clone(&me_cell);
        let osc = AppOscHost::new(
            Arc::new(move || read_osc_doc(&osc_modules)),
            Arc::new(move || {
                osc_mode
                    .get()
                    .and_then(Weak::upgrade)
                    .map(|engine| lock(&engine.state).mode.clone())
                    .unwrap_or_default()
            }),
            Arc::new(input.clone()),
            gremlin_core::trace::global().clone(),
        );
        // Test mode keeps OSC off (13 S32) unless a test turns on loopback OSC (S55, test.osc_loopback);
        // normal mode's manager is not in test mode.
        let osc_manager = OscManager::new(
            osc.clone(),
            gremlin_core::trace::global().clone(),
            live.is_none(),
        );
        live_osc.attach(osc_manager.shared().clone());
        let _ = loopback_of.set(osc_manager.clone());
        let logical = read_logical_device(user_folder);
        let feedback = osc_feedback(&me_cell, &modules_folder, &input, &host, &osc, &output);
        let mut factory = ActionFactory::new();
        // Test mode fakes only keybd_event: key lookups (`key_from_code`) still
        // ask this PC's keyboard layout, so the keys of a profile resolve the same way.
        factory.set_key_layout(crate::program_key_layout::key_layout());
        gremlin_actions::register_all(&mut factory);
        factory.set_vjoy_reader(Arc::new(ModuleReader(output.clone())));
        factory.set_osc_runtime(osc.clone());
        // The one naming rule (02 S151) with the profile's stored name, asked while a Run is
        // built: a Condition's Path reason names its devices so (06 S196).
        let names_cell = Arc::clone(&me_cell);
        factory.set_device_namer(Arc::new(move |guid: &str, held: &str| {
            names_cell
                .get()
                .and_then(Weak::upgrade)
                .map(|engine| engine.device_name(guid, held))
                .unwrap_or_else(|| held.to_owned())
        }));
        let clock_for_monitor = Arc::clone(&clock);
        let me_cell_monitor = Arc::clone(&me_cell);
        // Screen Saver Mode: its device journal is in the data folder;
        // its feeds are the output module's facts and the driver's device list.
        let feeds = crate::ssm::Feeds::of(
            &output,
            {
                let sources = sources.clone();
                Arc::new(move || sources.devices())
            },
            own_pads.clone(),
        );
        let screen_saver = crate::ssm::Ssm::build(
            Arc::clone(&clock),
            Arc::clone(&main) as Arc<dyn MainThread>,
            live.map(|l| l.hooks),
            Path::new(&match &folders {
                // The folder fixed at start, as `util.data_folder()` (D50).
                Some(folders) => folders.data_folder(),
                None => gremlin_core::data_folder::DataFolders::new(
                    user_folder.parent().unwrap_or(user_folder),
                    Some(Arc::clone(&config)),
                )
                .data_folder(),
            }),
            feeds,
        );
        scripts::register(&mut factory);
        // The scripts' load errors: the engine's own list until the program hands over its.
        let own_scripts = crate::own_scripts::OwnScripts::new(
            user_folder,
            crate::program_key_layout::key_layout(),
        );
        let own_errors: Arc<dyn scripts::ScriptErrors> = Arc::new(own_scripts.list());
        // The out-of-step watch (`trace_watch.install`, 01 S150): it follows Tracing on/off;
        // the engine keeps it alive and stops it at shutdown.
        let watch = gremlin_core::trace_watch::Watch::install(
            gremlin_core::trace::global(),
            Arc::new(crate::trace_watch_env::AppWatchEnv {
                source: Arc::clone(&source),
                sources: sources.clone(),
                modules: modules.clone(),
                output: output.clone(),
            }),
        );
        let xbox_state = crate::xbox_wiring::XboxBusState::new(
            Arc::clone(&xbox) as Arc<dyn gremlin_drivers::xbox_output::XboxOutput>,
            crate::xbox_wiring::AppXboxWorld::default_driver_file(),
        );
        let engine = Arc::new_cyclic(|me| Self {
            time: clock,
            fakes,
            live: live.is_some(),
            monitor: InputMonitor::new(
                Arc::clone(&clock_for_monitor),
                Arc::new(EngineNames(me_cell_monitor.clone(), Mutex::default())),
            ),
            live_osc,
            own_pads,
            hooks,
            input,
            factory: Mutex::new(factory),
            logical,
            source,
            watch,
            tracer: Mutex::new(gremlin_core::trace::global().clone()),
            receiver: Arc::new(Mutex::new(receiver)),
            modules,
            sources,
            told,
            modules_folder,
            user_folder: user_folder.to_path_buf(),
            output,
            vjoy_out,
            vjoy,
            xbox,
            xbox_state,
            sent,
            keys,
            hook_queue,
            hook_rx: Mutex::new(hook_rx),
            host,
            recorder,
            spoken_on,
            main,
            hot_plug: Mutex::new(None),
            device_listeners: Mutex::new(Vec::new()),
            last_device_change: Mutex::new(String::new()),
            module_listeners: Mutex::new(Vec::new()),
            osc_listeners: Mutex::new(Vec::new()),
            key_listeners: Mutex::new(Vec::new()),
            listen,
            feedback,
            osc,
            osc_manager,
            table,
            state: Mutex::default(),
            wiring: Mutex::new(None),
            moved: Mutex::default(),
            fired: AtomicUsize::new(0),
            #[cfg(test)]
            rules_off: AtomicBool::new(false),
            key_times: Mutex::default(),
            pump_requested: AtomicU64::new(0),
            pump_done: AtomicU64::new(0),
            pump_wake,
            pump_stop: Arc::new(AtomicBool::new(false)),
            pump_done_signal: Signal::new(),
            pump_thread: Mutex::new(None),
            screen_saver,
            calibration_feed: OnceLock::new(),
            logical_rows: OnceLock::new(),
            open_profile: OnceLock::new(),
            script_targets: OnceLock::new(),
            script_errors: Mutex::new(Arc::clone(&own_errors)),
            own_scripts: Mutex::new(Some(own_scripts)),
            run_events: Mutex::new(None),
            health_count: OnceLock::new(),
            version: OnceLock::new(),
            snapshots: snapshots::Snapshots::new(user_folder.to_path_buf()),
            me: me.clone(),
        });
        // The program's own keys come back as keyboard input (test mode's
        // `keybd_event` calls the keyboard callbacks): the fake send function's hook queue is
        // drained on the input thread.
        let _ = me_cell.set(Arc::downgrade(&engine));
        engine.osc.set_sink(engine.osc_sink());
        engine.osc.set_input_thread(engine.input.clone());
        // A message's and an auto-release's events reach the wiring at once on the input
        // thread(RUST-OSCMGR-THREADS).
        let now = engine.input.clone();
        let heard = Arc::downgrade(&engine);
        engine.osc.set_sink_now(Arc::new(move |event| {
            if let Some(engine) = heard.upgrade() {
                engine.tell_osc_listeners(&event);
            }
            let _ = now.deliver_now(event);
        }));
        engine.input.start().map_err(|e| e.to_string())?;
        engine.install_timing_cpu();
        engine.start_pump()?;
        // The engine's own snapshot hooks (13 S59), test mode only.
        if engine.fakes.is_some() {
            rig_calls::add_engine_hooks(&engine);
        }
        Ok(engine)
    }
}
