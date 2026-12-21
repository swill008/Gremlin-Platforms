// SPDX-License-Identifier: GPL-3.0-only

//! The program's runtime (J1 group C): the device list and its hot-plug, the input path, the
//! output drivers, Screen Saver Mode and the control API, started and stopped in the Python
//! program's order (`joystick_gremlin.py`; plan sections 2a and 2b). Normal mode builds it
//! over the real drivers, test mode over fakes (D-RUST-J-TESTMODE: one program).
//!
//! Order (golden: `test/golden_files/runtime_order_expected.json`, from `main()` over fakes):
//! - [`Runtime::build_test_mode`] (the fakes) or [`Runtime::build_with`] (the real drivers):
//!   the device scan (start-up steps 37-38; a failed scan is kept for the shell's
//!   `MainFailure.qml`, step 68), then the event listener with its hot-plug (step 55);
//! - the steps after the window: the vJoy notice (step 77), then OSC discovery, OSC's
//!   always-listen port, Screen Saver Mode and the control API (steps 83-87), each failure
//!   logged as Python's `Could not start ...` and the next one still started. The Qt shell
//!   starts them one by one ([`Runtime::start_step`]); the headless test mode without Qt
//!   (CI's parity corpus) all at once ([`Runtime::after_window`]);
//! - [`Runtime::shutdown`]: `shutdown_cleanup`'s steps S3-S13 ([`Step::SHUTDOWN`]), each only
//!   when it was built, each bounded, each failure logged as `Shutdown: <step>` and the next
//!   one still run. The shell then stops the threads, flushes and releases Qt (S14-S24).
//!
//! No lock of the runtime is held while a part runs.

pub(crate) mod device_env;
pub(crate) mod devices;
pub(crate) mod drivers;
#[cfg(test)]
mod hidhide_log_tests;
pub(crate) mod hosts;
pub(crate) mod main_jobs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod twin_folder_tests;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::activity_log::ActivityLog;
use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::error::{ErrorText, GremlinError};
use gremlin_core::history::History;
use gremlin_core::history_modules::ModuleHistory;
use gremlin_core::module_pictures::ModulePicturesOwner;
use gremlin_core::module_store::FolderModuleHistory;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::{ConfigOwner, ModuleStoreOwner};
use gremlin_core::store_host::{StoreEnv, StoreHost};
use gremlin_core::sync::lock;
use gremlin_core::Result;

use gremlin_core::control::ControlApi;

use gremlin_core::osc_files::OscFiles;

use crate::osc_files_env::AppOscFilesHooks;
use crate::program_history::{self, HistoryParts, ProgramHistory};
use crate::server::ControlSwitch;
use crate::store_env::{AppModuleHistoryEnv, AppStoreEnv, Devices, Refresh};
use crate::test_mode::Engine;
use devices::{DeviceList, HotPlug};
use drivers::Drivers;
use main_jobs::MainJobs;

/// `_QUIT_STOP_LIMIT_S`: the longest quitting waits for the Run's Stop (01 S95).
pub(crate) const QUIT_STOP_LIMIT: Duration = Duration::from_secs(5);

/// One step of the runtime's start or shutdown (Python's `shutdown_cleanup` blocks, in
/// their order; their log names are Python's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Step {
    /// S3: `EventListener.terminate` (hot-plug timer, hooks, driver callbacks).
    EventListener,
    /// S4: the Run stops on the input thread, at most [`QUIT_STOP_LIMIT`].
    RunStop,
    /// S5: the process monitor.
    ProcessMonitor,
    /// S6: OSC's always-listen port.
    OscAlwaysListen,
    /// S7: OSC discovery.
    OscDiscovery,
    /// S8: text to speech's engine.
    TextToSpeech,
    /// S9: Screen Saver Mode.
    ScreenSaverMode,
    /// S10: the control API's pipe.
    ControlApi,
    /// S11: the Device Helper.
    DeviceHelper,
    /// S12: every vJoy device released, every Xbox pad unplugged.
    Drivers,
    /// S13: the notice hub sends nothing more.
    NoticeHub,
}

impl Step {
    /// `shutdown_cleanup`'s order.
    pub(crate) const SHUTDOWN: [Step; 11] = [
        Step::EventListener,
        Step::RunStop,
        Step::ProcessMonitor,
        Step::OscAlwaysListen,
        Step::OscDiscovery,
        Step::TextToSpeech,
        Step::ScreenSaverMode,
        Step::ControlApi,
        Step::DeviceHelper,
        Step::Drivers,
        Step::NoticeHub,
    ];

    #[cfg_attr(
        feature = "qt",
        allow(
            dead_code,
            reason = "the headless test mode without Qt (CI's parity corpus)"
        )
    )]
    /// `main()`'s steps after the window (83-87).
    pub(crate) const AFTER_WINDOW: [Step; 4] = [
        Step::OscDiscovery,
        Step::OscAlwaysListen,
        Step::ScreenSaverMode,
        Step::ControlApi,
    ];

    /// The name in the `Shutdown: <name>` log line.
    pub(crate) fn shutdown_name(self) -> &'static str {
        match self {
            Step::EventListener => "event listener",
            Step::RunStop => "Stop",
            Step::ProcessMonitor => "backend",
            Step::OscAlwaysListen => "OSC",
            Step::OscDiscovery => "OSC discovery",
            Step::TextToSpeech => "text to speech",
            Step::ScreenSaverMode => "Screen Saver Mode",
            Step::ControlApi => "control API",
            Step::DeviceHelper => "device helper",
            Step::Drivers => "vJoy / Xbox",
            Step::NoticeHub => "notice hub",
        }
    }

    #[cfg_attr(
        feature = "qt",
        allow(
            dead_code,
            reason = "the headless test mode without Qt (CI's parity corpus)"
        )
    )]
    /// The log line when its start fails (only the steps of [`Step::AFTER_WINDOW`]).
    pub(crate) fn start_failure(self) -> &'static str {
        match self {
            Step::OscDiscovery => "The program couldn't start OSC discovery.",
            Step::OscAlwaysListen => "The program couldn't start OSC listening.",
            Step::ScreenSaverMode => "The program couldn't start Screen Saver Mode.",
            Step::ControlApi => "The program couldn't start control from other programs.",
            _ => "The program couldn't start.",
        }
    }

    /// How long its stop may take: the Run's Stop has its own limit.
    fn limit(self, limit: Duration) -> Duration {
        if self == Step::RunStop {
            QUIT_STOP_LIMIT
        } else {
            limit
        }
    }
}

/// One piece the runtime starts and stops.
pub(crate) trait Part: Send + Sync {
    /// Its start after the window (only the steps of [`Step::AFTER_WINDOW`] are started).
    fn start(&self) -> std::result::Result<(), String> {
        Ok(())
    }
    /// Its stop at quit, within `limit`.
    fn stop(&self, limit: Duration) -> std::result::Result<(), String>;
}

/// A part that only stops.
pub(crate) struct StopPart(Box<dyn Fn(Duration) -> std::result::Result<(), String> + Send + Sync>);

impl StopPart {
    pub(crate) fn part(
        stop: impl Fn(Duration) -> std::result::Result<(), String> + Send + Sync + 'static,
    ) -> Arc<dyn Part> {
        Arc::new(Self(Box::new(stop)))
    }
}

impl Part for StopPart {
    fn stop(&self, limit: Duration) -> std::result::Result<(), String> {
        (self.0)(limit)
    }
}

/// The parts a build made, by step (only what exists is stopped: Python's "only one that
/// was loaded").
#[derive(Default, Clone)]
pub(crate) struct Parts(BTreeMap<Step, Arc<dyn Part>>);

impl Parts {
    pub(crate) fn insert(&mut self, step: Step, part: Arc<dyn Part>) {
        self.0.insert(step, part);
    }

    fn get(&self, step: Step) -> Option<Arc<dyn Part>> {
        self.0.get(&step).cloned()
    }
}

/// What the build is given from the program: its clock, its one `Config`, the notice hub and
/// the main thread's queue (both modes; the name is the test mode's, where it began).
pub(crate) struct TestInputs {
    pub clock: Arc<dyn Clock>,
    pub config: Arc<Config>,
    pub notices: Arc<dyn NoticeHub>,
    pub main: Arc<MainJobs>,
}

/// What the build is given besides the context.
#[derive(Clone, Default)]
pub(crate) struct Options {
    /// The user folder (`%USERPROFILE%/Gremlin Platforms`): the control API's endpoint file,
    /// the modules folder and the scripts below it.
    pub user_folder: PathBuf,
    /// The data folders (History's and the profiles folder follow the settings); None (the
    /// tests): the folders below the user folder.
    pub folders: Option<Arc<DataFolders>>,
    /// The program's version, read once at start-up from `version.json`
    /// (`shell::program::code_version`); the control API's `state` and `hello` report it.
    pub version: String,
}

/// Runs one step; a failure (an error or a panic) is logged as `name` with the reason on
/// the next line (Python's `log.exception(name)`), noted in `steps`, and not passed on.
fn run_step(
    steps: &Mutex<Vec<String>>,
    name: &str,
    step: impl FnOnce() -> std::result::Result<(), String>,
) {
    let reason = match catch_unwind(AssertUnwindSafe(step)) {
        Ok(Ok(())) => return,
        Ok(Err(error)) => error,
        Err(panic) => {
            let text = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            format!("panic: {text}")
        }
    };
    ::log::error!(target: "system", "{name}\n{reason}");
    lock(steps).push(format!("ERROR: {name}"));
}

/// The running program's engine. Built after the context, before the QML engine loads.
pub(crate) struct Runtime {
    /// Behind a lock: a screen's install adds a part once the runtime stands ([`Runtime::add_part`]).
    parts: Mutex<Parts>,
    /// The device list (`device_initialization`).
    devices: Option<Arc<DeviceList>>,
    /// `str(e)[1:-1]` of a failed start-up scan, for `MainFailure.qml`'s `errorString`.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt shell's MainFailure.qml reads it (feature qt)"
        )
    )]
    device_error: Option<String>,
    /// Test mode's engine (fakes, the test clock, the control calls).
    engine: Option<Arc<Engine>>,
    /// The control API's calls (the shell adds the window calls).
    api: Option<Arc<ControlApi>>,
    /// OSC's own file (J1-E `OscFiles`).
    osc_files: Option<Arc<OscFiles>>,
    /// The module files' owner (the Calibration screen writes through it).
    module_store: Option<Arc<dyn ModuleStoreOwner>>,
    /// The program's activity log (`logs.txt`'s waiting lines).
    activity: Option<Arc<ActivityLog>>,
    /// The module files' owner (the screens that make and delete modules read it).
    store: Option<Arc<dyn ModuleStoreOwner>>,
    /// The device list's other owners' steps (the device names' forget, the open profile's
    /// names): each owner sets its own when it is built.
    device_env: Option<Arc<device_env::AppDeviceEnv>>,
    /// The program's one History and its app host (bound to the owners by the shell's install).
    history: Option<ProgramHistory>,
    /// The module store as itself (History's restores write module files through it).
    store_host: Option<Arc<StoreHost>>,
    /// The Device Bindings page's unsaved layouts (set when the binding pages are installed).
    held: crate::layout_pages::HeldSlot,
    /// What a new action takes from the program's owners (set when the editors are installed).
    creation: crate::editor_worlds::creation::CreationSlot,
    /// The module files' owner and its environment, for what works on the pictures (the device
    /// photo maker's store); none until test mode builds them.
    pictures: Option<(Arc<dyn ModulePicturesOwner>, Arc<dyn StoreEnv>)>,
    /// Steps run so far, in order (what the order tests read).
    log: Arc<Mutex<Vec<String>>>,
}

/// The program's module files' owner: `StoreHost` over the program's History (every write and
/// delete of a module file is kept, 08 S12), with the engine's connected devices and Output
/// module behind it.
fn program_store(
    engine: &Arc<Engine>,
    activity: &Arc<ActivityLog>,
    clock: &Arc<dyn Clock>,
    notices: &Arc<dyn NoticeHub>,
    history: &Arc<History>,
    options: &Options,
    held: &crate::layout_pages::HeldSlot,
) -> (Arc<StoreHost>, Arc<dyn StoreEnv>) {
    let weak = Arc::downgrade(engine);
    let devices: Devices = {
        let weak = weak.clone();
        Arc::new(move || {
            weak.upgrade()
                .map(|e| e.device_context())
                .unwrap_or_default()
        })
    };
    let devices_of = Arc::clone(&devices);
    let (made_of, gone_of) = (weak.clone(), weak.clone());
    let refresh: Refresh = Arc::new(move || {
        if let Some(engine) = weak.upgrade() {
            engine.refresh_output();
        }
        Ok(())
    });
    let env = AppStoreEnv::new(
        devices,
        Arc::clone(activity),
        Arc::clone(notices),
        engine.main_thread(),
        refresh,
    )
    .with_held(held.clone())
    .with_folders(
        Arc::new(move |name: &str, guid: &str| {
            if let Some(engine) = made_of.upgrade() {
                engine.folder_made(name, guid);
            }
        }),
        Arc::new(move |key: &str| {
            if let Some(engine) = gone_of.upgrade() {
                engine.folder_gone(key);
            }
        }),
    );
    let modules = options.user_folder.join("modules");
    // The module files' History (08 S12): every write and delete of a module file is kept.
    let module_history = ModuleHistory::new(Arc::new(AppModuleHistoryEnv::new(
        modules.clone(),
        Arc::clone(&devices_of),
    )));
    let env: Arc<dyn StoreEnv> = Arc::new(env);
    let store = Arc::new(StoreHost::new(
        modules,
        Arc::new(FolderModuleHistory::new(
            Arc::clone(history),
            module_history,
        )),
        Arc::clone(clock),
        Arc::clone(&env),
    ));
    (store, env)
}

/// The engine's own start-up failure text as an error.
fn engine_failed(text: String) -> GremlinError {
    // Rust-only plumbing around `Engine::over`'s `String` error; the engine's own steps
    // log what they report.
    // UNLOGGED: Python has no GremlinError at this point.
    GremlinError::Gremlin(ErrorText::unlogged(text))
}

impl Runtime {
    /// Test mode over the fakes (D-RUST-J-TESTMODE: one program): the Qt shell's test mode
    /// and the headless test mode without Qt.
    pub(crate) fn build_test_mode(inputs: TestInputs, options: &Options) -> Result<Runtime> {
        crate::test_mode::check_vjoys_env().map_err(engine_failed)?;
        let mut drivers = Drivers::fakes_with(crate::test_mode::vjoy_specs());
        // `test.clock.set` moves the program clock's wall time too (13 S58).
        if let Some(fakes) = drivers.fakes.as_mut() {
            fakes.program_clock = Some(Arc::clone(&inputs.clock));
        }
        Self::build_with(inputs, drivers, options)
    }

    /// The runtime over `drivers` (D-RUST-J-TESTMODE: one program): the fakes in test mode,
    /// the real drivers in normal mode. Only the fakes register the `test.*` calls and keep
    /// the control API on (13 S32); over the real drivers it follows Options.
    pub(crate) fn build_with(
        inputs: TestInputs,
        drivers: Drivers,
        options: &Options,
    ) -> Result<Runtime> {
        let engine = Engine::over(
            drivers,
            &options.user_folder,
            inputs.main,
            Some(Arc::clone(&inputs.config)),
            options.folders.clone(),
        )
        .map_err(engine_failed)?;
        // What the module layer tells (errors, notifications, what can't be sent) goes through
        // the program's hub.
        engine.set_notice_hub(&inputs.notices);
        // The program's one activity log (`logs.txt`): the stores and the Live Log share it.
        let activity = Arc::new(ActivityLog::new());
        // The program's one History: its folder and the profiles folder follow the settings.
        let (history_dir, profiles_dir) = match &options.folders {
            Some(folders) => (folders.history_dir(), folders.profiles_dir()),
            None => (
                options.user_folder.join("history"),
                options.user_folder.join("profiles"),
            ),
        };
        let history = program_history::build(HistoryParts {
            history_dir,
            profiles_dir,
            running: engine.running_check(),
            notices: Arc::clone(&inputs.notices),
            activity: Arc::clone(&activity),
            clock: Arc::clone(&inputs.clock),
        });
        let held = crate::layout_pages::HeldSlot::default();
        let (store, store_env) = program_store(
            &engine,
            &activity,
            &inputs.clock,
            &inputs.notices,
            &history.history,
            options,
            &held,
        );
        let mut runtime = Self::build_over(
            engine,
            inputs.clock,
            inputs.config as Arc<dyn ConfigOwner>,
            inputs.notices,
            Arc::clone(&store) as Arc<dyn ModuleStoreOwner>,
            options,
        )?;
        runtime.activity = Some(activity);
        runtime.history = Some(history);
        runtime.pictures = Some((
            Arc::clone(&store) as Arc<dyn ModulePicturesOwner>,
            store_env,
        ));
        runtime.store_host = Some(store);
        runtime.held = held;
        Ok(runtime)
    }

    fn build_over(
        engine: Arc<Engine>,
        clock: Arc<dyn Clock>,
        config: Arc<dyn ConfigOwner>,
        notices: Arc<dyn NoticeHub>,
        store: Arc<dyn ModuleStoreOwner>,
        options: &Options,
    ) -> Result<Runtime> {
        let module_store = Arc::clone(&store);
        // OSC's file: its folder follows the connected devices; a change reaches Feedback.
        let osc_files = {
            let (ctx, changed) = (Arc::downgrade(&engine), Arc::downgrade(&engine));
            let hooks = AppOscFilesHooks::new(
                &options.user_folder.join("modules"),
                Arc::new(move || {
                    ctx.upgrade()
                        .map(|e| e.device_context())
                        .unwrap_or_default()
                }),
                Arc::clone(&store),
                Arc::new(move || {
                    if let Some(engine) = changed.upgrade() {
                        engine.osc_file_changed();
                    }
                }),
            );
            Arc::new(OscFiles::new(
                Arc::clone(&store),
                Arc::clone(&notices),
                Arc::new(hooks),
            ))
        };
        // Screen Saver Mode (12 S24): devices it disabled and didn't get back are enabled again
        // before the window shows (async).
        engine.screen_saver().recover_at_start();
        // `signal.configChanged` reaches the engine's input modules, also during a Run.
        engine.follow_config_changes(&notices);
        // Steps 37-38: the device list and the vJoy checks over the fakes.
        let env = device_env::AppDeviceEnv::new(
            Arc::clone(&config),
            clock,
            engine.device_driver(),
            options.user_folder.join("modules"),
            engine.own_pads(),
        );
        let program_store = Arc::clone(&store);
        // The module store's folder rules (group E) and HidHide's photos (group G).
        let weak = Arc::downgrade(&engine);
        env.set_hooks(|hooks| {
            let w = weak.clone();
            hooks.has_module_file = Some(Arc::new(move |name: &str, guid: &str| {
                w.upgrade().is_none_or(|e| e.has_module_file(name, guid))
            }));
            // The folder of each plugged-in stick follows its shown name (`store.sync_dir_name`).
            hooks.sync_dir_name = Some(Arc::new(move |name: &str, guid: &str| {
                store.sync_dir_name(name, guid);
            }));
            hooks.forget_hidhide = Some(Arc::new(move |label_gone: device_env::Gone<'_>| {
                if let Some(engine) = weak.upgrade() {
                    if let Err(error) = engine.forget_hidhide(label_gone) {
                        ::log::error!(target: "system", "HidHide photos not cleaned up\n{error}");
                    }
                }
            }));
        });
        let devices = DeviceList::new(
            engine.device_driver(),
            engine.vjoy_setup(),
            Arc::clone(&env) as Arc<dyn devices::DeviceEnv>,
            Arc::clone(&notices),
            engine.main_thread(),
        );
        let device_error = devices.initialize().err().map(|e| e.to_string());
        // Step 55: the event listener and its hot-plug.
        let hot_plug = HotPlug::new(Arc::clone(&devices), engine.hot_plug_sink());
        engine.set_hot_plug(Arc::clone(&hot_plug));
        // The keyboard hook starts here (`EventListener.__init__`), unless `no_hooks`; it stops
        // with the part below (S3).
        engine.start_listener();
        let mut parts = Parts::default();
        let (e, h) = (Arc::clone(&engine), Arc::clone(&hot_plug));
        parts.insert(
            Step::EventListener,
            StopPart::part(move |_| {
                h.terminate();
                e.close_listener();
                Ok(())
            }),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::RunStop,
            StopPart::part(move |limit| e.stop_for_quit(limit)),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::TextToSpeech,
            StopPart::part(move |_| {
                e.close_speech();
                Ok(())
            }),
        );
        // Screen Saver Mode: started after the window (step 85), ended at S9; the helper at S11.
        let ssm = Arc::clone(engine.screen_saver());
        parts.insert(Step::ScreenSaverMode, crate::ssm::part(&ssm));
        parts.insert(
            Step::DeviceHelper,
            StopPart::part(move |_| {
                ssm.stop_helper();
                Ok(())
            }),
        );
        let api = crate::test_mode::control_api(&engine, &options.version);
        parts.insert(
            Step::ControlApi,
            ControlSwitch::new(
                Arc::clone(&api),
                Arc::clone(&config),
                Arc::clone(&notices),
                options.user_folder.clone(),
                engine.test_mode(),
            ),
        );
        let e = Arc::clone(&engine);
        parts.insert(
            Step::Drivers,
            StopPart::part(move |_| {
                e.release_drivers();
                Ok(())
            }),
        );
        parts.insert(
            Step::NoticeHub,
            StopPart::part(move |_| {
                notices.close();
                Ok(())
            }),
        );
        Ok(Runtime {
            parts: Mutex::new(parts),
            devices: Some(devices),
            device_error,
            device_env: Some(env),
            engine: Some(engine),
            api: Some(api),
            osc_files: Some(osc_files),
            module_store: Some(module_store),
            activity: None,
            store: Some(program_store),
            history: None,
            store_host: None,
            held: crate::layout_pages::HeldSlot::default(),
            creation: crate::editor_worlds::creation::CreationSlot::default(),
            pictures: None,
            log: Arc::default(),
        })
    }

    /// A runtime over the given parts (the order tests).
    #[cfg(test)]
    pub(crate) fn from_parts(parts: Parts) -> Runtime {
        Runtime {
            parts: Mutex::new(parts),
            devices: None,
            device_error: None,
            device_env: None,
            engine: None,
            api: None,
            osc_files: None,
            module_store: None,
            activity: None,
            store: None,
            history: None,
            store_host: None,
            held: crate::layout_pages::HeldSlot::default(),
            creation: crate::editor_worlds::creation::CreationSlot::default(),
            pictures: None,
            log: Arc::default(),
        }
    }

    /// The failed start-up scan's text (step 68), if it failed.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt shell's MainFailure.qml reads it (feature qt)"
        )
    )]
    pub(crate) fn device_error(&self) -> Option<&str> {
        self.device_error.as_deref()
    }

    /// The device list.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt program's screens read it (feature qt)")
    )]
    pub(crate) fn devices(&self) -> Option<&Arc<DeviceList>> {
        self.devices.as_ref()
    }

    /// The program's activity log.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Live Log (feature qt)")
    )]
    pub(crate) fn activity(&self) -> Option<&Arc<ActivityLog>> {
        self.activity.as_ref()
    }

    /// The module files' owner (the Calibration screen writes through it).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn module_store(&self) -> Option<&Arc<dyn ModuleStoreOwner>> {
        self.module_store.as_ref()
    }

    /// OSC's own file.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn osc_files(&self) -> Option<&Arc<OscFiles>> {
        self.osc_files.as_ref()
    }

    /// The module files' owner.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn store(&self) -> Option<&Arc<dyn ModuleStoreOwner>> {
        self.store.as_ref()
    }

    /// The device list's env, for the owners that set its steps.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn device_env(&self) -> Option<&Arc<device_env::AppDeviceEnv>> {
        self.device_env.as_ref()
    }

    /// The program's one History and its host.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn history(&self) -> Option<&ProgramHistory> {
        self.history.as_ref()
    }

    /// The module store as itself.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the screens (feature qt)")
    )]
    pub(crate) fn store_host(&self) -> Option<&Arc<StoreHost>> {
        self.store_host.as_ref()
    }

    /// The unsaved Device Bindings layouts' slot: the module store's env, the profile's env
    /// and Discard read it; the binding pages' install fills it.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the binding pages (feature qt)")
    )]
    pub(crate) fn held(&self) -> &crate::layout_pages::HeldSlot {
        &self.held
    }

    /// Where the program's first-control facts for a new action are put: the open profile's env
    /// asks it, the editors' install fills it.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the editors' install and Search (feature qt)")
    )]
    pub(crate) fn creation(&self) -> &crate::editor_worlds::creation::CreationSlot {
        &self.creation
    }

    /// Test mode's engine (the Qt shell's ports read it: MH-OUTDEV's vJoy selector).
    #[cfg(any(test, feature = "qt"))]
    pub(crate) fn engine(&self) -> Option<&Arc<Engine>> {
        self.engine.as_ref()
    }

    /// The module files' owner and its environment (the device photo maker's store works over
    /// them).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's device photo maker")
    )]
    pub(crate) fn pictures(&self) -> Option<(Arc<dyn ModulePicturesOwner>, Arc<dyn StoreEnv>)> {
        self.pictures.clone()
    }

    /// The control API's calls (the shell adds the window calls before the pipe opens).
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's window calls")
    )]
    pub(crate) fn control_api(&self) -> Option<&Arc<ControlApi>> {
        self.api.as_ref()
    }

    #[cfg_attr(
        feature = "qt",
        allow(
            dead_code,
            reason = "the headless test mode without Qt (CI's parity corpus)"
        )
    )]
    /// The window is up: the vJoy notice (step 77), then steps 83-87 in order.
    pub(crate) fn after_window(&self) {
        self.announce_vjoy();
        for step in Step::AFTER_WINDOW {
            let Some(part) = lock(&self.parts).get(step) else {
                continue;
            };
            lock(&self.log).push(format!("start {step:?}"));
            run_step(&self.log, step.start_failure(), || part.start());
        }
    }

    /// Adds the part of a step whose owner is built after the runtime (OSC discovery: its
    /// screen's install makes it); a part already there is replaced.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell's installs call it")
    )]
    pub(crate) fn add_part(&self, step: Step, part: Arc<dyn Part>) {
        lock(&self.parts).insert(step, part);
    }

    /// The vJoy notice (step 77).
    pub(crate) fn announce_vjoy(&self) {
        if let Some(devices) = &self.devices {
            devices.announce_vjoy_problems();
        }
    }

    /// One of steps 83-87 on its own (the shell's order, `shell::startup::run`): its failure
    /// (an error or a panic) comes back for the shell to log; a step not built does nothing.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt shell starts them")
    )]
    pub(crate) fn start_step(&self, step: Step) -> std::result::Result<(), String> {
        let Some(part) = lock(&self.parts).get(step) else {
            return Ok(());
        };
        lock(&self.log).push(format!("start {step:?}"));
        match catch_unwind(AssertUnwindSafe(|| part.start())) {
            Ok(result) => result,
            Err(panic) => Err(format!(
                "panic: {}",
                gremlin_core::log::panic_text(panic.as_ref())
            )),
        }
    }

    /// `shutdown_cleanup` (S3-S13), once: each built step within `limit` (the Run's Stop
    /// within [`QUIT_STOP_LIMIT`]); a failing step is logged and the next one runs. Then the
    /// engine's own threads end (bounded).
    pub(crate) fn shutdown(self, limit: Duration) {
        for step in Step::SHUTDOWN {
            let Some(part) = lock(&self.parts).get(step) else {
                continue;
            };
            lock(&self.log).push(format!("stop {step:?}"));
            let name = format!("Shutdown: {}", step.shutdown_name());
            run_step(&self.log, &name, || part.stop(step.limit(limit)));
        }
        if let Some(engine) = &self.engine {
            engine.shutdown();
        }
    }

    /// The steps run so far.
    #[cfg(test)]
    pub(crate) fn steps(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.log)
    }
}
