// SPDX-License-Identifier: GPL-3.0-only

//! The screens' Rust backends, installed in order before any QML
//! loads, and the small ports they take (log level, device names, clipboard).

use super::AppProgram;
use crate::runtime::Runtime;
use gremlin_core::config::Config;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::trace;
use gremlin_ui::backends;
use gremlin_ui_shim::app_ffi::app_shim;
use std::path::Path;
use std::sync::Arc;

impl AppProgram {
    /// The screens' Rust backends, before any QML loads. Each one
    /// is installed here, in order (`claude/plans/rust-port-j3-assembly.md` section 4).
    pub(super) fn install_screens(
        &self,
        runtime: &Runtime,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
        engine_address: usize,
    ) -> Option<Arc<crate::profile_host::ProfileHost>> {
        // What's New: its model reads the last-run version, so it is made before the Update
        // window's model records the running one (01 S121).
        if !crate::program_screens::install_whats_new(
            engine_address,
            config,
            &self.version,
            &self.root,
        ) {
            ::log::error!(target: "system", "What's New: the model could not be installed");
        }
        // The pages' edit lock follows the Run.
        crate::program_screens::install_edit_lock(runtime);
        // The Device Mapping Editor's options model and the bindings notice its mapped lists
        // start (WIRE-HOSTS), before any QML loads.
        crate::program_screens::install_device_map_options(config, notices);
        crate::program_screens::install_bindings_notice(notices);
        // The input listener (Record Inputs, the Keyboard page's Add Key, Search's Listen): the
        // engine's streams and the program's input highlighting holds, before any QML loads.
        let holds = Arc::new(crate::listener_host::HighlightHolds::new(Arc::clone(
            &self.clock,
        )));
        if let Some(engine) = runtime.engine() {
            crate::listener_host::install(engine, Arc::clone(&holds) as _, Arc::clone(&self.clock));
        }
        // Options rows (UI scale, Windows scaling, log level; 01 S10): follow the UI scale.
        let rows = Arc::new(backends::option::RustOptionBackend::new(
            Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
            Arc::clone(notices),
            Arc::new(LogLevels),
            backends::option::refresh_models(),
        ));
        backends::option::install(&rows);
        // Live Log Reader (Config, Debug, Input Monitor tabs; 01 S125): the program's log files,
        // the Live feed, the activity log and the Input Monitor capture.
        if let (Some(feed), Some(activity), Some(engine), Some(folders)) = (
            crate::logs::feed(),
            runtime.activity(),
            runtime.engine(),
            self.folders.as_ref(),
        ) {
            let running = engine.running_check();
            let log = backends::live_log::RustLogBackend::new(
                &folders.logs_dir(),
                Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
                Arc::clone(activity),
                Arc::clone(&self.clock),
                backends::live_log::LogPorts {
                    feed: Arc::clone(&feed) as Arc<dyn backends::live_log::LogFeed>,
                    handlers: Arc::new(backends::live_log::OpenLogFiles::new(
                        crate::logs::open_files(),
                    )),
                    profile_running: Arc::clone(&running),
                    // `QUrl(url).toLocalFile()` (RM-C: the one Qt reader).
                    local_file: Arc::new(gremlin_ui::backends::hidhide::qt_local_file),
                },
            );
            let monitor = backends::live_log::RustMonitorBackend::new(
                engine.input_monitor() as Arc<dyn backends::live_log::InputMonitorFeed>,
                running,
            );
            backends::live_log::install(Arc::new(log), Arc::new(monitor));
        }
        // Debug › Log Files… (01 S250): the logs, their copies and the dumps; each log in use is
        // emptied through its own owner.
        if let Some(folders) = self.folders.as_ref() {
            crate::log_files_host::install(folders, runtime.activity().cloned());
        }
        // Trace tab (01 S146-S150): the tracer, and the devices and targets it lists.
        if let (Some(engine), Some(devices)) = (runtime.engine(), runtime.devices()) {
            backends::trace::install(Arc::new(backends::trace::RustTraceBackend::new(
                trace::global().clone(),
                Arc::new(crate::trace_targets::ProgramTraceTargets::new(
                    Arc::clone(devices),
                    engine,
                    trace::global().clone(),
                )),
                Arc::clone(&self.clock),
            )));
        }
        // Red debug mode (01 S125): the frame follows the Live feed, tracing and the level.
        if let Some(feed) = crate::logs::feed() {
            backends::debug_mode::install(Arc::new(
                backends::debug_mode::RustDebugModeBackend::new(
                    feed as Arc<dyn backends::live_log::LogFeed>,
                    trace::global().clone(),
                    Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
                ),
            ));
        }
        // WIRE-2: Search + Health (the program's one ProfileHost is made here). Its env asks
        // the Logical Device's, OSC's and the device names' owners, set below once built.
        let profile_owners = crate::search_health::ProfileOwnersSlot::default();
        let profile = crate::search_health::install_program(
            runtime,
            config,
            notices,
            self.folders.as_deref(),
            &self.clock,
            &profile_owners,
        );
        // The Program section reads the open profile and the Run from here on.
        if let Some(host) = &profile {
            let host = Arc::clone(host);
            let engine = runtime.engine().map(Arc::clone);
            crate::trace_program::set_open_profile(Arc::new(move || {
                let path = host
                    .profile_path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                (Some(path), engine.as_ref().is_some_and(|e| e.run_active()))
            }));
        }
        // The Trace tab's device count reads the plugged-in sticks from here (01 S185, S149).
        if let Some(devices) = runtime.devices() {
            let devices = Arc::clone(devices);
            crate::trace_program::set_connected_devices(Arc::new(move || {
                devices
                    .physical_devices()
                    .iter()
                    .filter_map(|d| gremlin_core::trace::parse_uuid(&d.guid))
                    .collect()
            }));
        }
        // The settings' trace, titles and History (`config.use`).
        crate::program_screens::install_config_hooks(runtime, config);
        // The Input Tester's link and the HidHide watch over the program's one HidHide driver.
        let tester = match (runtime.engine(), runtime.devices(), self.folders.as_deref()) {
            (Some(engine), Some(devices), Some(folders)) => {
                // `tester\` follows the data folder, where the Log Files window and Save
                // Diagnostics read it (02 S116).
                let data_folder = folders.data_folder();
                let wiring = crate::tester_wiring::build(crate::tester_wiring::TesterInputs {
                    engine,
                    devices: Arc::clone(devices),
                    config: Arc::clone(config),
                    clock: Arc::clone(&self.clock),
                    program_dir: self.exe.parent().unwrap_or(Path::new("")),
                    user_folder: &self.user_folder,
                    data_folder: Path::new(&data_folder),
                    modules: &self.user_folder.join("modules"),
                    test_mode: self.test_mode(),
                    tester_args: self.flags.tester_args(),
                });
                // `hidhide_watch.install()` at start: the watch follows the trace's changes.
                wiring.watch.install();
                crate::tester_wiring::set_program(wiring.clone());
                Some(wiring)
            }
            _ => None,
        };
        // What the layout pages need of the device names and the program's rows (filled below).
        let mut page_inputs: Option<(
            Arc<crate::program_owners::ProgramOwners>,
            Option<crate::layout_pages::InputNamesPort>,
        )> = None;
        // The Sensitivity window's names of a stick's inputs (TMP-550).
        let mut sensitivity_names: Option<Arc<crate::device_names::AppInputNames>> = None;
        // The Device Mapping Editor's host, for the HidHide rows' module pictures too.
        let mut hardware_host: Option<Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>> =
            None;
        // History, the Device Library's owners and Export / Import Device, over the program's
        // one History, module store and open profile.
        if let (Some(profile), Some(folders), Some(_)) =
            (profile.as_ref(), self.folders.as_deref(), runtime.history())
        {
            // The device database, the device names' owner and the input names.
            let names = crate::program_screens::install_device_names(
                runtime, config, notices, profile, &self.root,
            );
            if let Some(names) = &names {
                profile_owners.set_aliases(Arc::clone(&names.aliases));
                // `DeviceNames` (Device Mapping Editor): the shown name over the same owner.
                gremlin_ui::device_names_model::set_source(Arc::new(AliasNames(Arc::clone(
                    &names.aliases,
                ))));
            }
            // The Logical Device's and OSC's rows and the key tables, one for the program.
            let owners = crate::program_screens::install_owners(runtime, notices, profile);
            if let Some(owners) = &owners {
                profile_owners.set_owners(Arc::clone(owners));
            }
            sensitivity_names = names.as_ref().map(|names| Arc::clone(&names.inputs));
            if let (Some(owners), Some(engine)) = (&owners, runtime.engine()) {
                // `OscDeviceManagementModel` / `OscBulkCapture`: the program's OSC rows and Listen.
                gremlin_ui::osc_device_model_qt::install(
                    gremlin_ui::osc_model_host::OscModelHost {
                        device: Arc::clone(&owners.osc),
                        manager: engine.osc_manager(),
                        clipboard: Some(Arc::new(OscClipboard)),
                        // The `description` role: the open profile's name for the input.
                        description: {
                            let profile = Arc::clone(profile);
                            Arc::new(move |guid, input_type, input_id, mode| {
                                let key = gremlin_core::profile_model::InputKey::new(
                                    guid, input_type, input_id, mode,
                                );
                                profile.with_open(|model| {
                                    model
                                        .input(&key)
                                        .map(|input| input.action_name.clone())
                                        .unwrap_or_default()
                                })
                            })
                        },
                    },
                );
            }
            if let Some(owners) = &owners {
                page_inputs = Some((
                    Arc::clone(owners),
                    names
                        .as_ref()
                        .map(|names| crate::device_names::port(&names.inputs)),
                ));
            }
            let library = names
                .as_ref()
                .zip(owners.as_ref())
                .and_then(|(names, owners)| {
                    crate::program_screens::install_history_library(
                        crate::program_screens::HistoryLibraryParts {
                            runtime,
                            config,
                            notices,
                            folders,
                            clock: &self.clock,
                            profile: Arc::clone(profile),
                            aliases: Arc::clone(&names.aliases),
                            owners: Arc::clone(owners),
                            install_root: &self.root,
                            version: &self.version,
                            modules: self.user_folder.join("modules"),
                            test_mode: self.test_mode(),
                        },
                    )
                });
            // The vJoy Viewer (and the editor's device list).
            if let Some((names, owners)) = names.as_ref().zip(owners.as_ref()) {
                crate::program_screens::install_viewer(
                    runtime,
                    notices,
                    profile,
                    names,
                    owners,
                    &self.user_folder.join("modules"),
                );
            }
            // Home's cards and Configure Module.
            if let Some((names, owners)) = names.as_ref().zip(owners.as_ref()) {
                // The Device Mapping Editor's host (DME-HOST), whose photos the cards show.
                let hardware = crate::program_screens::install_hardware(
                    runtime,
                    notices,
                    profile,
                    owners,
                    &self.clock,
                    folders,
                    &self.root,
                    self.test_mode(),
                );
                match hardware {
                    Some(hardware) => {
                        hardware_host = Some(Arc::clone(&hardware));
                        if !crate::program_screens::install_modules(
                            runtime,
                            config,
                            notices,
                            profile,
                            names,
                            owners,
                            hardware,
                            &self.clock,
                            &self.user_folder,
                            library.as_ref(),
                        ) {
                            ::log::error!(target: "system", "Home's cards could not be installed");
                        }
                    }
                    None => {
                        ::log::error!(target: "system", "The Device Mapping Editor's host could not be installed");
                    }
                }
            }
            // The action editors (WIRE-ACT): their backend and the editor per action. Its port is
            // the main window's `Gremlin.Profile` models' port, installed here once.
            let profile_qml_port =
                names
                    .as_ref()
                    .zip(owners.as_ref())
                    .and_then(|(names, owners)| {
                        crate::editor_install::install_program(
                            crate::editor_install::EditorInstallParts {
                                runtime,
                                profile: Arc::clone(profile),
                                config: Arc::clone(config),
                                notices: Arc::clone(notices),
                                clock: Arc::clone(&self.clock),
                                owners: Arc::clone(owners),
                                names: Arc::clone(&names.inputs) as _,
                                plugins_dir: self.root.join("action_plugins"),
                            },
                        )
                    });
            if let Some(port) = profile_qml_port {
                gremlin_ui::profile_qml::install(port);
            }
            // Save as Flow, Import and Export (16 S178, S184): the Action Library's one store.
            crate::flow_editor_host::install(
                profile,
                config,
                notices,
                runtime,
                library
                    .as_ref()
                    .map(|library| Arc::clone(&library.action_library)),
                runtime
                    .osc_files()
                    .map(|files| Arc::clone(files) as Arc<dyn OscFilesOwner>),
            );
            if let Some(library) = &library {
                crate::action_library_window_host::install(
                    library,
                    config,
                    notices,
                    self.test_mode(),
                );
            }
            if let Some(library) = library {
                // The editor's library insert: the Library's store (facts) and the program's Logical Device
                // and OSC owners (what an insert's Create makes, in memory; 16 S197, 09 S200).
                let outside =
                    crate::flow_editor_host::insert_world::install(&library.store, &library.owners);
                // A shared item edited from a box (16 S325): over the insert world's owners.
                crate::flow_editor_host::shared_world::install(&library.owners, &outside);
                let _ = self.library_store.set(Arc::clone(&library.store));
                // Save Diagnostics reads the device exports through the Library's pack owners.
                self.install_diagnostics(runtime, Arc::clone(&library.pack_owners));
                let _ = self
                    .library_owners
                    .set(Arc::clone(&library.library_owners) as _);
                // Search's Device Library source (TMP-90's last part).
                if let (Some(index), Some(engine)) = (
                    gremlin_core::search_index::current_index(),
                    runtime.engine(),
                ) {
                    let _ = crate::search_health::add_library_source(
                        &index,
                        library.host.library_shared(),
                        engine.program_facts(),
                    );
                }
                // The Trace tab's last-seen time of a device not plugged in falls back to
                // when the Library saw it (01 S146 (3)); one read for all the uids asked.
                let seen = library.host.library_shared();
                crate::trace_targets::set_library_seen(Arc::new(move |uids| seen.seen_at(uids)));
                crate::program_screens::install_device_map_pairing(runtime, profile, &library);
                crate::imported_setups::install(runtime, &library, config, notices);
                if !crate::program_screens::install_library_model(
                    engine_address,
                    runtime,
                    notices,
                    &library,
                ) {
                    ::log::error!(target: "system", "Device Library: the model could not be installed");
                }
            }
        }
        // WIRE-4: Reset Devices + Drivers + HidHide + Update
        if let Some(tester) = tester {
            self.install_device_tools(runtime, config, profile.clone(), tester, hardware_host);
        }
        // The Update window's model, after What's New (it records the running version).
        match crate::program_screens::install_updater_model(engine_address) {
            Some(model) => self
                .updater_address
                .store(model, std::sync::atomic::Ordering::SeqCst),
            None => ::log::error!(target: "system", "Update: the model could not be installed"),
        }
        // WIRE-3: Xbox page + Xbox Setup + Auto Mapping, over the same open profile.
        let auto_mapping = profile.as_ref().and_then(|profile| {
            crate::xbox_wiring::install_program(
                runtime,
                notices,
                Arc::clone(profile),
                &self.user_folder,
                self.test_mode(),
            )
        });
        // 15 S1-S10: the program plugins, after the Auto Mapping Tool's world (a plugin's
        // binding selects its vJoy output through it); found and started before any QML loads.
        if let (Some(profile), Some(folders)) = (profile.as_ref(), self.folders.as_ref()) {
            let plugins =
                crate::plugin_host::program::install(crate::plugin_host::program::PluginParts {
                    engine_address,
                    shipped: self.root.join("plugins"),
                    user: folders.plugins_dir(),
                    test_mode: self.test_mode(),
                    program_version: self.version.clone(),
                    clock: Arc::clone(&self.clock),
                    history: runtime.history().map(|h| Arc::clone(&h.history)),
                    notices: Arc::clone(notices),
                    profile: Arc::clone(profile),
                    running: runtime.engine().map_or_else(
                        || Arc::new(|| false) as Arc<dyn Fn() -> bool + Send + Sync>,
                        |e| e.running_check(),
                    ),
                    devices: runtime.devices().cloned(),
                    shown_mode: Arc::new(crate::program_screens::shown_mode),
                });
            // Gripe list 2 item 16: plugins that list "devices" hear what was plugged in or
            // out, window open or not (the port keeps the host; this only follows it).
            if let Some(engine) = runtime.engine() {
                let host = Arc::downgrade(&plugins);
                engine.follow_device_changes(Arc::new(move || {
                    if let Some(host) = host.upgrade() {
                        host.devices_changed();
                    }
                }));
            }
        }
        // `InputModuleRuntime().event`: the Xbox page's live pad view (queued to its models).
        if let Some(engine) = runtime.engine() {
            engine.follow_module_events(Arc::new(|event: &gremlin_core::event::Event| {
                let (kind, value, pressed) = match &event.value {
                    gremlin_core::event::InputValue::Axis(v) => ("axis", Some(*v), false),
                    gremlin_core::event::InputValue::Button(p) => ("button", None, *p),
                    _ => ("other", None, false),
                };
                let identifier = match event.identifier {
                    gremlin_core::event::InputId::Index(i) => Some(i64::from(i)),
                    gremlin_core::event::InputId::Key { .. } => None,
                };
                gremlin_ui::xbox_device_model::live_event(
                    &event.device_guid,
                    identifier,
                    kind,
                    value,
                    pressed,
                    true,
                );
            }));
        }
        // `device_change_event`: Auto Mapping lists the devices again.
        if let (Some(sink), Some(engine)) = (auto_mapping, runtime.engine()) {
            engine.follow_device_changes(Arc::new(move || sink.changed()));
        }
        // WIRE-5: Options window + Scripts (the Scripts page waits for an owner of a script's
        // variables, page 14).
        if let Some(engine) = runtime.engine() {
            gremlin_ui::options_window::set_backend(crate::options_host::backend(
                Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
                Arc::clone(notices),
                engine.host(),
                &self.exe,
                &self.root, // OPT-FIX: the rows' qml: names resolve against the program folder
                self.test_mode(),
            ));
        }
        // WIRE-6: Calibration + OSC Server + Feedback (OSC discovery's part joins the runtime)
        crate::screen_ports::install(runtime, config, notices, self.test_mode());
        // The four binding pages (Keyboard, Logical Device, Device Bindings, OSC).
        if let (Some(profile), Some((owners, input_names))) = (profile.as_ref(), page_inputs) {
            let layout_names = sensitivity_names.clone();
            // The Sensitivity window (TMP-550): live once the action editors' backend is installed
            // (WIRE-ACT's install; it logs and returns false until then).
            if let (Some(engine), Some(names)) = (runtime.engine(), sensitivity_names.take()) {
                crate::sensitivity_wiring::install_program(
                    crate::sensitivity_wiring::SensitivityParts {
                        engine: Arc::clone(engine),
                        profile: Arc::clone(profile),
                        keys: Arc::clone(&owners.keys),
                        key_layout: Arc::clone(&owners.key_layout),
                        input_names: names,
                        clock: Arc::clone(&self.clock),
                    },
                );
            }
            crate::layout_pages::install_program(crate::layout_pages::LayoutPagesParts {
                runtime,
                profile: Arc::clone(profile),
                notices: Arc::clone(notices),
                config: Arc::clone(config),
                clock: Arc::clone(&self.clock),
                logical: Arc::clone(&owners.logical),
                osc: Arc::clone(&owners.osc),
                keys: Arc::clone(&owners.keys),
                key_layout: Arc::clone(&owners.key_layout),
                input_names,
                world_names: layout_names,
                highlight_held: Some(Arc::new({
                    let holds = Arc::clone(&holds);
                    move || holds.suspended()
                })),
            });
            // Scripts: the list over the open profile and the owners, a script's OSC targets.
            crate::scripts_wiring::install_program(crate::scripts_wiring::ScriptsWiringParts {
                runtime,
                profile: Arc::clone(profile),
                notices: Arc::clone(notices),
                logical: Arc::clone(&owners.logical),
                osc: Arc::clone(&owners.osc),
                keys: Arc::clone(&owners.keys),
                key_layout: Arc::clone(&owners.key_layout),
            });
        }
        let (Some(engine), Some(files)) = (runtime.engine(), runtime.osc_files()) else {
            return profile;
        };
        let files: Arc<dyn OscFilesOwner> = Arc::clone(files) as Arc<dyn OscFilesOwner>;
        let manager = engine.osc_manager();
        let tracer = trace::global().clone();
        // OSC Monitor, the Home OSC card, its Add window text, the Companion check (09).
        backends::osc_info::install(Arc::clone(&files));
        backends::osc_card::install(manager.clone());
        backends::osc_test::install(manager.clone());
        backends::osc_monitor::install(manager.clone(), Arc::clone(&files), tracer.clone());
        let is_open = manager.clone();
        backends::osc_companion::install(
            files,
            Arc::new(move || is_open.is_open()),
            backends::osc_companion::real_holder(),
            tracer,
        );
        // Screen Saver Mode (12): the window's backend over the one mode and its disabler; its
        // program calls (start, and shutdown at S9) go to the runtime's part.
        crate::ssm::window::install(engine.screen_saver(), config, notices, &self.clock);
        profile
    }
}

/// The Options rows' log level port over the program's logs (`apply_log_level`).
struct LogLevels;

impl backends::option::LogLevelApplier for LogLevels {
    fn apply(&self, level: &str) {
        crate::logs::apply(level);
        // The level changed: the red debug frame reads the level again.
        gremlin_ui::debug_mode_model::debug_mode_changed();
    }
}

/// The shown name of a device (`DeviceNames.display`): the user's alias over `DeviceAliases`.
struct AliasNames(Arc<gremlin_core::device_aliases::DeviceAliases>);

impl gremlin_ui::device_names_model::NameSource for AliasNames {
    fn display(&self, key: &str, fallback: &str) -> String {
        match self.0.display_name(key, fallback) {
            Ok(name) => name,
            Err(error) => {
                ::log::error!(target: "system", "DeviceNames.display: {error}");
                fallback.to_owned()
            }
        }
    }
}

/// The Qt clipboard for the OSC model's `copyText`.
struct OscClipboard;

impl gremlin_ui::backends::Clipboard for OscClipboard {
    fn set_text(&self, text: &str) {
        app_shim::app_clipboard_set_text(text);
    }
}
