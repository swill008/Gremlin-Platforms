// SPDX-License-Identifier: GPL-3.0-only

//! The whole program over the shell (feature `qt`): [`AppProgram`] is the shell's
//! [`Program`] over the real Qt application, the QML engine, the owners and the runtime, in
//! Python `main()`'s order (`shell::startup::run`; `claude/plans/rust-port-j3-assembly.md`
//! section 3). Test mode (D-RUST-J-TESTMODE) is this same program over the fakes: the runtime
//! is built by `Runtime::build_test_mode` and the control API is on.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::NoticeHub;
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_core::trace;
use gremlin_os_win::instance_win::InstanceLock;
use gremlin_ui::backends;
use gremlin_ui::main_thread_qt::{self, QtMainThread};
use gremlin_ui::window_plumbing::titles;
use gremlin_ui_shim::app_ffi::app_shim;

use super::instance::{check_second_copy, RealInstance};
use super::qt_app::{self, QtApplication};
use super::quit::{self, release_timed_out_message};
use super::start_steps::{self, CallFailed, StartArgs, StartWindow};
use super::startup::{
    self, restart_command, running_offscreen, spawn_detached, windows_scaling_disabled,
    RestartCommand, HIGHDPI_VARIABLE, IDENTITY, USER_DATA_FOLDER,
};
use super::window_calls;
use super::{Program, ShellOs, StartupError, WindowsOs};
use crate::context::Mode;
use crate::runtime::drivers::Drivers;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{self, Runtime, Step, TestInputs};

/// The window files below the resource folder.
const MAIN_QML: &str = "qml/Main.qml";
const FAILURE_QML: &str = "qml/MainFailure.qml";
const STYLE_QML: &str = "qml/Style.qml";
const DEBUG_FRAME_QML: &str = "qml/DebugFrame.qml";
/// The test guards' session limit in seconds (test/hang_trace): the program quits by then.
const HANG_LIMIT_ENV: &str = "GREMLIN_TEST_HANG_LIMIT";

/// The program folder: the one that holds `qml/Main.qml` (the install folder; from a build
/// folder, the nearest parent that has it, or `GREMLIN_RESOURCE_DIR`).
pub(crate) fn resource_root(exe: &Path) -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("GREMLIN_RESOURCE_DIR").map(PathBuf::from) {
        return folder.join(MAIN_QML).is_file().then_some(folder);
    }
    let mut folder = exe.parent();
    for _ in 0..8 {
        let here = folder?;
        if here.join(MAIN_QML).is_file() {
            return Some(here.to_path_buf());
        }
        folder = here.parent();
    }
    None
}

/// Python `util.get_code_version`: `version.json`'s version, "0.0.0" when unreadable.
pub(crate) fn code_version(root: &Path) -> String {
    std::fs::read(root.join("version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("version").and_then(|s| s.as_str()).map(str::to_owned))
        .unwrap_or_else(|| "0.0.0".to_owned())
}

/// The release line from `version.json`'s "name" ("Gremlin-Platforms R2" gives "R2"); the
/// whole name when it has no such prefix, "" when unreadable. About shows it before the version.
pub(crate) fn release_name(root: &Path) -> String {
    std::fs::read(root.join("version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("name").and_then(|s| s.as_str()).map(str::to_owned))
        .map(|name| {
            name.strip_prefix("Gremlin-Platforms ")
                .unwrap_or(&name)
                .trim()
                .to_owned()
        })
        .unwrap_or_default()
}

/// Python `ui_scale_option.dp`: pixels at the active UI scale (the saved scale only when
/// Windows scaling is off).
pub(crate) fn dp(pixels: f64, scaling_off: bool, config: Option<&Config>) -> i32 {
    let scale = if scaling_off {
        config
            .and_then(|c| c.value("ui", "general", "ui-scale").ok())
            .and_then(|v| match v {
                gremlin_core::config::Value::Int(i) => Some(i),
                _ => None,
            })
            .map_or(100, |s| s.clamp(70, 200))
    } else {
        100
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "a font size in pixels"
    )]
    let pixels = (pixels * scale as f64 / 100.0 + 0.5).floor() as i32;
    pixels
}

/// The settings over their file, saving the way Python's `Configuration.save` does: one write
/// about a second after the last change (`deferred_write.schedule`, 1000 ms), and always at
/// quit (`flush_deferred_writes`, S17).
pub(crate) fn open_config(path: PathBuf, clock: Arc<dyn Clock>) -> Arc<Config> {
    let config = Arc::new(Config::open(path, clock));
    config.defer_saves(Some(SAVE_DELAY));
    config
}

/// `deferred_write.schedule(.., delay_ms=1000)`.
const SAVE_DELAY: Duration = Duration::from_secs(1);

/// How often the shown windows are looked at for `windowOpened` / `windowClosed` (13 S62).
const WINDOW_LOOK: Duration = Duration::from_millis(500);

/// `devicePlugged` / `deviceUnplugged` (13 S62): each device-list change, against the list
/// before it.
fn follow_device_events(runtime: &Runtime, notices: &Arc<dyn NoticeHub>) {
    fn listed(list: &crate::runtime::devices::DeviceList) -> Vec<(String, String)> {
        list.joystick_devices()
            .into_iter()
            .map(|d| (d.guid, d.name))
            .collect()
    }
    let (Some(engine), Some(devices)) = (runtime.engine(), runtime.devices()) else {
        return;
    };
    let watch = super::ctl_calls::DeviceWatch::new(listed(devices));
    let (devices, hub) = (Arc::clone(devices), Arc::clone(notices));
    engine.follow_device_changes(Arc::new(move || {
        watch.changed(hub.as_ref(), listed(&devices));
    }));
}

/// `windowOpened` / `windowClosed` (13 S62): the shown windows, looked at on the main thread
/// every [`WINDOW_LOOK`] (one look queued at a time, so a frozen window thread never gets a
/// pile of them); the timer ends with the program's threads.
fn follow_window_events(notices: &Arc<dyn NoticeHub>) {
    use gremlin_ui::window_plumbing::tools::{qt::QtSeam, Seam};
    use std::sync::atomic::{AtomicBool, Ordering};
    let watch = Arc::new(super::ctl_calls::WindowWatch::default());
    let queued = Arc::new(AtomicBool::new(false));
    let hub = Arc::clone(notices);
    let look = Arc::new(move || {
        if queued.swap(true, Ordering::SeqCst) {
            return;
        }
        let (watch, hub, queued) = (Arc::clone(&watch), Arc::clone(&hub), Arc::clone(&queued));
        gremlin_core::notices::MainThread::post(
            &QtMainThread,
            Box::new(move || {
                let shown = QtSeam
                    .windows()
                    .into_iter()
                    .filter(|w| w.visible && !w.title.is_empty())
                    .map(|w| (w.ptr, w.title))
                    .collect();
                watch.look(hub.as_ref(), shown);
                queued.store(false, Ordering::SeqCst);
            }),
        );
    });
    if let Err(error) = threads::repeat("control API window events", WINDOW_LOOK, look) {
        ::log::warn!(target: "system", "The window events for the control API couldn't start: {error}");
    }
}

/// The running Qt side: the application, the engine and the timers that end with it.
pub(crate) struct App {
    qt: QtApplication,
    /// The session limit's quit (test runs).
    limit: Option<TimerHandle>,
}

/// The program over the real pieces.
pub(crate) struct AppProgram {
    mode: Mode,
    /// `argv`, program first.
    argv: Vec<String>,
    exe: PathBuf,
    root: PathBuf,
    user_profile: PathBuf,
    user_folder: PathBuf,
    scaling_off: bool,
    launch_highdpi: Option<String>,
    no_hooks: bool,
    clock: Arc<dyn Clock>,
    main_jobs: Arc<MainJobs>,
    config: Option<Arc<Config>>,
    folders: Option<Arc<DataFolders>>,
    /// When the activity log's lines reach `logs.txt`.
    activity: Option<crate::activity::ActivityWriter>,
    runtime: Option<Runtime>,
    /// The program's History (closed at S18).
    history: Option<Arc<gremlin_core::history::History>>,
    version: String,
    /// The notice hub the runtime and the main window share.
    notices: Option<Arc<dyn NoticeHub>>,
    /// The main window's `backend` and `uiState` (MAIN-HOSTS).
    main_window: Option<crate::main_window::MainWindow>,
    /// `Backend.restart_on_exit` (`setRestartOnExit`), read after the event loop.
    restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
    /// The main window's address once `Main.qml` is up (Python's `app.main_window`).
    main_window_address: Arc<std::sync::atomic::AtomicUsize>,
    /// The module store (the control API's `devices` call reads it), set by `install_screens`.
    library_store: std::sync::OnceLock<Arc<crate::library_store::LibraryStore>>,
    /// The Device Library's owners (the control API's library calls), set by `install_screens`.
    library_owners:
        std::sync::OnceLock<Arc<dyn gremlin_ui::backends::device_library::LibraryOwners>>,
    /// Log When Not Responding (`watchdog.py`): the beat, the option and the input heartbeat.
    watchdog: Option<crate::watchdog::Wired>,
    /// The foreground-program watcher (auto-load, 02 Q19).
    process_watch: Option<crate::process_watch::Wired>,
    /// The Update window's model (0 until `install_screens` made it), for the start's check.
    updater_address: std::sync::atomic::AtomicUsize,
    /// The folder the program was launched from (`--profile` paths are relative to it).
    launch_dir: PathBuf,
}

impl AppProgram {
    /// The program for `argv` (program first); `root` is the resource folder.
    pub(crate) fn new(mode: Mode, argv: Vec<String>, exe: PathBuf, root: PathBuf) -> Self {
        let user_profile = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_default();
        let user_folder = user_profile.join(USER_DATA_FOLDER);
        let scaling_off = windows_scaling_disabled(Some(user_profile.as_os_str()));
        let version = code_version(&root);
        Self {
            mode,
            argv,
            exe,
            root,
            user_profile,
            user_folder,
            scaling_off,
            launch_highdpi: std::env::var(HIGHDPI_VARIABLE).ok(),
            no_hooks: false,
            // Test mode's program clock: real time whose wall reading `test.clock.set` moves
            // (13 S58), so saved dates and History follow it.
            clock: if mode == Mode::Test {
                Arc::new(gremlin_core::clock::ShiftedClock::new(Arc::new(
                    SystemClock,
                ))) as Arc<dyn Clock>
            } else {
                Arc::new(SystemClock) as Arc<dyn Clock>
            },
            main_jobs: Arc::new(MainJobs::default()),
            config: None,
            folders: None,
            activity: None,
            runtime: None,
            history: None,
            version,
            notices: None,
            main_window: None,
            restart_on_exit: Arc::default(),
            main_window_address: Arc::default(),
            library_store: std::sync::OnceLock::new(),
            library_owners: std::sync::OnceLock::new(),
            watchdog: None,
            process_watch: None,
            updater_address: std::sync::atomic::AtomicUsize::new(0),
            launch_dir: std::env::current_dir().unwrap_or_default(),
        }
    }

    fn program_title(&self) -> String {
        titles::program_title(&self.version)
    }

    /// What the control API's `program.*` calls give: the version facts, the folders and the
    /// quit (`app_exit_later`: the event loop ends without the windows' close question; the
    /// ordered quit S1-S24 follows).
    fn program_facts(&self) -> super::ctl_calls::ProgramParts {
        let mut paths = vec![
            ("program_folder".to_owned(), self.root.clone()),
            ("user_folder".to_owned(), self.user_folder.clone()),
            (
                "endpoint".to_owned(),
                crate::server::endpoint_path(&self.user_folder),
            ),
        ];
        if let Some(f) = self.folders.as_ref() {
            for (name, path) in [
                ("data_folder", f.userprofile_path()),
                ("logs", f.logs_dir()),
                ("profiles", f.profiles_dir()),
                ("modules", f.modules_dir()),
                ("library", f.library_dir()),
                ("plugins", f.plugins_dir()),
                ("history", f.history_dir()),
                ("scripts", f.scripts_dir()),
                ("export", f.export_dir()),
                ("updates", f.updates_dir()),
            ] {
                paths.push((name.to_owned(), path));
            }
        }
        super::ctl_calls::ProgramParts {
            version: self.version.clone(),
            release: release_name(&self.root),
            commit: crate::trace_program::build_of(&self.root),
            exe: self.exe.clone(),
            paths,
            restart: Arc::clone(&self.restart_on_exit),
            quit: Arc::new(app_shim::app_exit_later),
            unsaved: Arc::new(super::ctl_calls::real_unsaved),
            exiting: std::sync::atomic::AtomicBool::new(false),
        }
    }

    fn test_mode(&self) -> bool {
        self.mode == Mode::Test
    }

    /// The runtime: test mode over the fakes; normal mode over the real drivers.
    fn build_runtime(
        &self,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
    ) -> Result<Runtime, StartupError> {
        let notices = Arc::clone(notices);
        let options = runtime::Options {
            user_folder: self.user_folder.clone(),
            folders: self.folders.clone(),
            version: self.version.clone(),
        };
        match self.mode {
            Mode::Test => {
                gremlin_core::test_drivers::seed_installed();
                if let Err(error) = crate::test_mode::seed_test_stick_module(&options.user_folder) {
                    ::log::warn!(
                        target: "system",
                        "Test mode: the Test Stick's module was not written: {error}"
                    );
                }
                Runtime::build_test_mode(
                    TestInputs {
                        clock: Arc::clone(&self.clock),
                        config: Arc::clone(config),
                        notices,
                        main: Arc::clone(&self.main_jobs),
                    },
                    &options,
                )
                .map_err(|e| StartupError::new("The program couldn't start.", e.to_string()))
            }
            Mode::Normal => {
                let exe_dir = self.exe.parent().unwrap_or(Path::new("")).to_path_buf();
                let drivers = Drivers::real(
                    &exe_dir,
                    &self.root,
                    !self.no_hooks,
                    Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
                )
                .map_err(|e| StartupError::new("The program couldn't start.", e))?;
                Runtime::build_with(
                    TestInputs {
                        clock: Arc::clone(&self.clock),
                        config: Arc::clone(config),
                        notices,
                        main: Arc::clone(&self.main_jobs),
                    },
                    drivers,
                    &options,
                )
                .map_err(|e| StartupError::new("The program couldn't start.", e.to_string()))
            }
        }
    }

    /// Python's engine steps: import path, the Style singleton, the search paths, the
    /// `QT_QUICK_CONTROLS_STYLE` and `QT_FILE_SELECTORS` it set at import.
    fn make_engine(&self) -> usize {
        let path = |p: &Path| p.display().to_string();
        app_shim::engine_create(
            &vec![path(&self.root.join("theme"))],
            &path(&self.root.join(STYLE_QML)),
            &vec![
                format!("core_plugins={}/", path(&self.root.join("action_plugins"))),
                format!("qml={}/", path(&self.root.join("qml"))),
            ],
        )
    }

    /// The QML modules Python registered by importing its `@QmlElement` files, and the main
    /// window's `backend` and `uiState` over the owners (`Backend(engine)` then the context
    /// properties, `joystick_gremlin.py` steps 58-66); the constructor's last step,
    /// `profileChanged`, before `Main.qml` loads.
    fn install_main_window(
        &mut self,
        engine: usize,
        config: &Arc<Config>,
        runtime: &Runtime,
        profile: Option<Arc<crate::profile_host::ProfileHost>>,
    ) {
        let (Some(folders), Some(notices), Some(profile), Some(tester)) = (
            self.folders.as_ref(),
            self.notices.clone(),
            profile,
            crate::tester_wiring::program(),
        ) else {
            return;
        };
        // `Gremlin.Device` (DeviceModuleMarker's only job, TMP-40), `Gremlin.UI`,
        // `Gremlin.Config` and the types Python registered in them, `ModelFactory`.
        crate::main_window::install_program_types(
            config,
            &self.main_window_address,
            Arc::clone(&notices),
            tester.link,
            gremlin_core::file_refs::Places::new(
                &self.user_profile.to_string_lossy(),
                &folders.profiles_dir().to_string_lossy(),
            ),
        );
        // MH-OUTDEV: the vJoy selector's port over the engine's output module.
        if let Some(engine) = runtime.engine() {
            crate::output_devices::install(engine);
        }
        let window = crate::main_window::build(crate::main_window::Inputs {
            config,
            folders,
            notices: Arc::clone(&notices),
            profile,
            held: runtime.held().clone(),
            clock: Arc::clone(&self.clock),
            devices: runtime.devices(),
            version: self.version.clone(),
            exe: &self.exe,
            root: &self.root,
        });
        app_shim::engine_set_context_object(engine, "backend", window.installed.backend);
        app_shim::engine_set_context_object(engine, "uiState", window.installed.ui_state);
        // `gremlin.signal.signal`: the hub as a QObject (made by `install_program_types`).
        app_shim::engine_set_context_object(engine, "signal", gremlin_ui::signal_object::address());
        // `whatsNew` was made first, in `install_screens`: before the Update model records the
        // running version (01 S121).
        // MH-WIN: `windowTrace` and `memoryRelease` before Main.qml loads (its first page loads
        // are seen); Screen Saver Mode's line of the Save Window State block
        // (`on, keeping displays off no`).
        let ssm_text: Option<gremlin_ui::backends::window_trace::ScreenSaverText> =
            runtime.engine().map(|engine| {
                let ssm = Arc::clone(engine.screen_saver());
                Arc::new(move || {
                    let status = ssm.mode().status();
                    format!(
                        "{}, keeping displays off {}",
                        if status.listening { "on" } else { "off" },
                        if status.keeping_off { "yes" } else { "no" }
                    )
                }) as _
            });
        let (release, trace) = crate::main_window::window_trace_objects(engine, ssm_text);
        // MH-WIN: the three context properties of the window trace, the memory release and the
        // device photo maker (the maker works over the module files' owner).
        app_shim::engine_set_context_object(engine, "windowTrace", trace);
        app_shim::engine_set_context_object(engine, "memoryRelease", release);
        if let Some((owner, env)) = runtime.pictures() {
            let maker = crate::main_window::device_photo_maker(owner, env, engine);
            app_shim::engine_set_context_object(engine, "devicePhotoMaker", maker);
        }
        window
            .installed
            .call("profile_changed", &serde_json::json!([]));
        // FG-WATCH: auto-load's foreground watcher, started now when the option is on.
        self.process_watch = Some(crate::process_watch::wire_program(
            config,
            &notices,
            window.installed.backend,
        ));
        self.restart_on_exit = Arc::clone(&window.restart_on_exit);
        self.main_window = Some(window);
    }

    /// Save Diagnostics (01 S126-S132, S212, S213): the program's facts and its device exports
    /// (the Library's pack owners), this PC's names and Desktop, and the tracer for the
    /// trace-first countdown.
    fn install_diagnostics(
        &self,
        runtime: &Runtime,
        pack_owners: Arc<crate::pack_owners::AppPackOwners>,
    ) {
        let (Some(engine), Some(devices), Some(folders)) =
            (runtime.engine(), runtime.devices(), self.folders.as_ref())
        else {
            return;
        };
        let source = crate::diag_source::ProgramDiagSource {
            logs: folders.logs_dir(),
            settings: self.user_folder.join("configuration.json"),
            tester: crate::diag_source::tester_dir(Path::new(&folders.data_folder())),
            modules: self.user_folder.join("modules"),
            library: folders.library_dir(),
            devices: Arc::clone(devices),
            engine: Arc::downgrade(engine),
            window_state: crate::diag_source::window_state(),
            version: self.version.clone(),
            pack_owners,
        };
        let targets = Arc::new(crate::trace_targets::ProgramTraceTargets::new(
            Arc::clone(devices),
            engine,
        ));
        backends::diagnostics::install(Arc::new(
            backends::diagnostics::RustDiagnosticsBackend::new(
                Arc::new(source),
                Arc::new(backends::diagnostics::SystemHost::new(Arc::new(
                    app_shim::desktop_location,
                ))),
                Arc::clone(&self.clock),
                Arc::new(backends::diagnostics::TracerControl::new(
                    trace::global().clone(),
                    targets,
                )),
            ),
        ));
    }

    /// The screens' Rust backends (Python `install_defaults`), before any QML loads. Each one
    /// is installed here, in order (`claude/plans/rust-port-j3-assembly.md` section 4).
    fn install_screens(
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
        // Trace tab (01 S146-S150): the tracer, and the devices and targets it lists.
        if let (Some(engine), Some(devices)) = (runtime.engine(), runtime.devices()) {
            backends::trace::install(Arc::new(backends::trace::RustTraceBackend::new(
                trace::global().clone(),
                Arc::new(crate::trace_targets::ProgramTraceTargets::new(
                    Arc::clone(devices),
                    engine,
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
        // The settings' trace, titles and History (`config.use`).
        crate::program_screens::install_config_hooks(runtime, config);
        // The Input Tester's link and the HidHide watch over the program's one HidHide driver.
        let tester = match (runtime.engine(), runtime.devices()) {
            (Some(engine), Some(devices)) => {
                let wiring = crate::tester_wiring::build(crate::tester_wiring::TesterInputs {
                    engine,
                    devices: Arc::clone(devices),
                    config: Arc::clone(config),
                    clock: Arc::clone(&self.clock),
                    program_dir: self.exe.parent().unwrap_or(Path::new("")),
                    data_folder: &self.user_folder,
                    modules: &self.user_folder.join("modules"),
                    test_mode: self.test_mode(),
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
            if let Some(library) = library {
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
        // binding ticks its vJoy output through it); found and started before any QML loads.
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
        // program calls (start at step 85, shutdown at S9) go to the runtime's part.
        crate::ssm::window::install(engine.screen_saver(), config, notices, &self.clock);
        profile
    }

    /// WIRE-4: Reset Devices + Drivers + HidHide + Update (`tool_hosts`); in test mode over fakes
    /// that touch no device, driver, HidHide state or network.
    fn install_device_tools(
        &self,
        runtime: &Runtime,
        config: &Arc<Config>,
        profile: Option<Arc<crate::profile_host::ProfileHost>>,
        tester: crate::tester_wiring::TesterWiring,
        hardware: Option<Arc<gremlin_ui::backends::hardware_host::RustHardwareHost>>,
    ) {
        let devices = runtime.devices().cloned();
        let env = crate::tool_hosts::ToolEnv {
            test_mode: self.test_mode(),
            config: Arc::clone(config),
            clock: Arc::clone(&self.clock),
            folders: match &self.folders {
                Some(folders) => Arc::clone(folders),
                None => return,
            },
            joysticks: Arc::new(move || {
                devices
                    .as_ref()
                    .map(|d| d.joystick_devices())
                    .unwrap_or_default()
            }),
            version: self.version.clone(),
            exe_dir: self.exe.parent().map(Path::to_path_buf).unwrap_or_default(),
            tester,
            hardware,
        };
        let profile = profile.map(|p| p as Arc<dyn crate::tool_hosts::OpenProfile>);
        match crate::tool_hosts::ToolBackends::build(&env, profile) {
            Ok(tools) => {
                tools.install();
                // `device_change_event`: the two windows list the devices again.
                if let Some(engine) = runtime.engine() {
                    engine.follow_device_changes(Arc::new(crate::tool_hosts::devices_changed));
                }
            }
            Err(error) => {
                ::log::error!(target: "system", "Device tool windows not installed: {error}");
            }
        }
    }

    /// Python's steps once `Main.qml` is up (`process_cmd_args`, the update check, the settings
    /// and folder notices; the vJoy notice follows in `build_app`): HYBRID-AUDIT G2-G4.
    fn after_main_loaded(
        &self,
        config: &Arc<Config>,
        notices: &Arc<dyn NoticeHub>,
        args: &StartArgs,
    ) -> Result<(), StartupError> {
        let backend = self.main_window.as_ref().map_or(0, |w| w.installed.backend);
        if backend != 0 {
            let mut window = MainBackend {
                backend,
                window: self
                    .main_window_address
                    .load(std::sync::atomic::Ordering::SeqCst),
            };
            start_steps::process_cmd_args(
                args,
                &self.launch_dir,
                config,
                notices.as_ref(),
                &mut window,
            )?;
        }
        // `update_model.startup(self.updater)`: said after a failed update, then the check when
        // the user wants one (01 S11); called at once, as Python's was.
        let updater = self
            .updater_address
            .load(std::sync::atomic::Ordering::SeqCst);
        if updater != 0 && !gremlin_ui::action_editor_models::invoke_json(updater, "startup", &[]) {
            ::log::error!(target: "system", "Update: the model has no startup call");
        }
        if let Some(folders) = self.folders.as_ref() {
            start_steps::announce_start_notices(config, folders, notices);
        }
        Ok(())
    }
}

/// The Options rows' log level port over the program's logs (`apply_log_level`).
struct LogLevels;

impl backends::option::LogLevelApplier for LogLevels {
    fn apply(&self, level: &str) {
        crate::logs::apply(level);
        // Python's level signal: the red debug frame reads the level again.
        gremlin_ui::debug_mode_model::debug_mode_changed();
    }
}

/// Python's environment set before Qt starts (`QT_QUICK_CONTROLS_STYLE`, the Universal file
/// selector).
fn set_qt_environment() {
    let style = std::env::var("QT_QUICK_CONTROLS_STYLE").unwrap_or_else(|_| "GremlinStyle".into());
    app_shim::env_set("QT_QUICK_CONTROLS_STYLE", &style);
    let selectors = std::env::var("QT_FILE_SELECTORS").unwrap_or_default();
    let joined = [selectors.as_str(), "Universal"]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(",");
    app_shim::env_set("QT_FILE_SELECTORS", &joined);
}

impl ShellOs for AppProgram {
    fn message_box(&self, text: &str, title: &str, flags: u32) -> i32 {
        WindowsOs.message_box(text, title, flags)
    }

    fn end_at_once(&self, code: u32) {
        WindowsOs.end_at_once(code);
    }

    fn exit_process(&self, code: i32) {
        ::log::logger().flush();
        WindowsOs.exit_process(code);
    }
}

impl Program for AppProgram {
    type Lock = InstanceLock;
    type App = App;

    fn off_screen(&self) -> bool {
        let qt = app_shim::app_platform_name();
        let env = std::env::var("QT_QPA_PLATFORM").ok();
        running_offscreen(
            &self.argv,
            env.as_deref(),
            (!qt.is_empty()).then_some(qt.as_str()),
        )
    }

    fn logs_folder(&self) -> String {
        self.folders.as_ref().map_or_else(
            || self.user_folder.join("logs").display().to_string(),
            |f| f.logs_dir().display().to_string(),
        )
    }

    fn early_failure(&mut self) -> Option<StartupError> {
        if let Err(error) = std::fs::create_dir_all(&self.user_folder) {
            return Some(StartupError::new(
                "The program couldn't create your user folder.",
                format!("{}: {error}", self.user_folder.display()),
            ));
        }
        let config = open_config(
            self.user_folder.join("configuration.json"),
            Arc::clone(&self.clock),
        );
        let folders = DataFolders::new(self.user_profile.clone(), Some(Arc::clone(&config)));
        folders.freeze_start_folders();
        // `register_config_options` (every setting the program reads, SET-REG) and the data
        // folders; then the program's one tracer gets its logs folder (the folders read their
        // settings, so after the registering; nothing else may have asked for the tracer yet),
        // its settings, and `purge_unused` (settings no part registers go).
        if let Err(error) = start_steps::register_settings(&config, &folders) {
            return Some(error);
        }
        if !trace::init_global(folders.logs_dir()) {
            ::log::error!(target: "system", "The tracer was made before its logs folder was known");
        }
        if let Err(error) = start_steps::tidy_settings(&config, trace::global(), &self.version) {
            return Some(error);
        }
        // `configure_loggers`, then the saved level (`apply_log_level`).
        let logs_dir = folders.logs_dir();
        if let Err(error) = crate::logs::open(&logs_dir, &config) {
            return Some(StartupError::new(
                "The program couldn't open its log files.",
                format!("{}: {error}", logs_dir.display()),
            ));
        }
        // `error_report.install` (01 S100): crash.log and the minidump in the logs folder.
        if let Err(error) = crate::logs::install_crash_records(&logs_dir) {
            ::log::error!(target: "system", "Could not open the crash log: {error}");
        }
        // Keep tracing on (01 S186), then the saved HidHide setup (Python's order after
        // `apply_log_level`); not in test mode, whose driver is a fake.
        // The Program section of the state snapshot, before the snapshot "start" writes it.
        crate::trace_program::register(
            trace::global(),
            Arc::clone(&config),
            self.version.clone(),
            crate::trace_program::build_of(&self.root),
        );
        start_steps::restore_trace(trace::global());
        let driver = gremlin_drivers::hidhide::real();
        start_steps::apply_hidhide_on_start(
            &config,
            &driver,
            self.off_screen() || self.test_mode(),
        );
        self.config = Some(config);
        self.folders = Some(Arc::new(folders));
        None
    }

    fn no_hooks_off_screen(&mut self) {
        self.no_hooks = self.off_screen();
    }

    fn check_second_copy(&mut self) -> (Option<InstanceLock>, bool) {
        let data = self.folders.as_ref().map_or_else(
            || self.user_folder.clone(),
            |f| PathBuf::from(f.data_folder()),
        );
        let off_screen = self.off_screen();
        let os = WindowsOs;
        let mut check = RealInstance::new(data, Arc::clone(&self.clock), &os, off_screen);
        check_second_copy(&mut check, self.test_mode())
    }

    fn install_qt_log(&mut self) -> Result<(), String> {
        qt_app::install_qt_log(&PathBuf::from(self.logs_folder()), Arc::clone(&self.clock))
    }

    fn build_app(&mut self) -> Result<App, StartupError> {
        // The command line is read first, as `JoystickGremlinApp.__init__` reads it: one argparse
        // refuses ends the process here (usage on stderr, exit code 2), before Qt or a window.
        let Some(start_args) = start_steps::read_command_line(
            &self.argv,
            &*self,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        ) else {
            return Err(StartupError::new(
                "The program didn't understand the command line.",
                "",
            ));
        };
        set_qt_environment();
        let qt = QtApplication::create(&self.argv, self.scaling_off, None).ok_or_else(|| {
            StartupError::new(
                "The program couldn't start its window system.",
                "an application exists already",
            )
        })?;
        ::log::info!(target: "system", "Qt platform: {}", qt.platform_name());
        let config = self
            .config
            .clone()
            .ok_or_else(|| StartupError::new("The program couldn't start.", "no settings"))?;
        let font = dp(15.0, self.scaling_off, Some(&config));
        if let Err(failed) = qt.setup(
            &IDENTITY,
            &self.version,
            &self.root.join("gfx").join("icon.png"),
            &self.root.join("gfx").join("bootstrap-icons.otf"),
            font,
        ) {
            ::log::error!(target: "system", "{failed}");
        }
        // Every title bar starts with the program's name (01 S57); off-screen nothing is written.
        if qt.platform_name() == "windows" {
            gremlin_ui::title_bars::start(&self.program_title());
        }
        // Jobs other threads hand to the main thread run on Qt's next turn.
        let jobs = Arc::downgrade(&self.main_jobs);
        self.main_jobs.set_waker(Box::new(move || {
            let jobs = jobs.clone();
            main_thread_qt::next_turn(Box::new(move || {
                if let Some(jobs) = jobs.upgrade() {
                    jobs.run_pending();
                }
            }));
        }));
        // The notice hub (J1-B): Qt's main thread delivers the queued notices.
        let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::new(QtMainThread)));
        self.notices = Some(Arc::clone(&notices));
        let runtime = self.build_runtime(&config, &notices)?;
        if let Some(engine) = runtime.engine() {
            // The program's hook host (TMP-930), kept before the editors, the listener and the
            // tray use it.
            crate::hook_host::set_program_hooks(engine.hook_host());
            // WATCHDOG-WIRE (TMP-970): installed on the window thread, input thread watched.
            match crate::watchdog::wire(
                Arc::clone(&self.clock),
                &config,
                Arc::new(main_thread_qt::QtMainThread),
                engine.input_heartbeat(),
                &format!(
                    "version {}, commit {}",
                    self.version,
                    Some(crate::trace_program::build_of(&self.root))
                        .filter(|c| !c.is_empty())
                        .unwrap_or_else(|| "unknown".to_owned())
                ),
            ) {
                Ok(wired) => self.watchdog = Some(wired),
                Err(error) => ::log::error!(target: "system", "{error}"),
            }
        }
        self.history = runtime.history().map(|h| Arc::clone(&h.history));
        if self.test_mode() {
            ::log::warn!(
                target: "system",
                "Test mode: fake joystick driver, vJoy, ViGEm, key and mouse output, and clock \
                 (test.* control calls)"
            );
        }
        let mut app = App { qt, limit: None };
        let engine = self.make_engine();
        if engine == 0 {
            return Err(StartupError::new(
                "The program couldn't start its window system.",
                "no QML engine",
            ));
        }
        app.qt.set_engine(engine);
        let mut errors = String::new();
        if let Some(error) = runtime.device_error() {
            // Step 68: the device scan failed; MainFailure.qml says why.
            app_shim::engine_set_context_text(engine, "errorString", error);
            app_shim::engine_load(
                engine,
                &self.root.join(FAILURE_QML).display().to_string(),
                &mut errors,
            );
        } else {
            let profile = self.install_screens(&runtime, &config, &notices, engine);
            self.install_main_window(engine, &config, &runtime, profile);
            let roots = app_shim::engine_load(
                engine,
                &self.root.join(MAIN_QML).display().to_string(),
                &mut errors,
            );
            let window = app_shim::engine_root_window(engine);
            self.main_window_address
                .store(window, std::sync::atomic::Ordering::SeqCst);
            // Python's order: the command line, the update check, the start notices and the vJoy
            // notice come before the window trace, the debug frame and the tray (a window that
            // did not load ends the start below). A failed call of the command line ends the
            // start, as the exception ended Python's.
            if roots > 0 {
                if let Err(error) = self.after_main_loaded(&config, &notices, &start_args) {
                    self.runtime = Some(runtime);
                    return Err(error);
                }
                // Step 77: the vJoy notice (`announce_vjoy_problems`).
                runtime.announce_vjoy();
            }
            // The window trace's taps on the main window (MH-WIN).
            if window != 0 {
                gremlin_ui::window_trace_model::window_trace_attach(window as u64, engine as u64);
            }
            // Red debug mode (01 S110, S125, S147): a frame on every window while debugging
            // (`debug_mode.install`).
            app_shim::debug_frame_install(&self.root.join(DEBUG_FRAME_QML).display().to_string());
            // The system tray for the main window (a native icon only in normal mode).
            if let (Some(live), Some(notices)) = (runtime.engine(), self.notices.as_ref()) {
                crate::tray_wiring::make(&crate::tray_wiring::Parts {
                    config: &config,
                    notices,
                    engine: live,
                    backend: self.main_window.as_ref().map_or(0, |w| w.installed.backend),
                    window: &self.main_window_address,
                    qml_engine: engine,
                    exe: &self.exe,
                    root: &self.root,
                    test_mode: self.test_mode(),
                });
            }
            if roots <= 0 {
                self.runtime = Some(runtime);
                return Err(StartupError::new("The main window couldn't load.", errors));
            }
        }
        if let Some(api) = runtime.control_api() {
            window_calls::set_qt_main_runner(api);
            // CTL-WIN: the Backend's address for `window.open`.
            let backend = self.main_window.as_ref().map_or(0, |w| w.installed.backend);
            window_calls::register(api, &self.program_title(), self.test_mode(), backend);
            // 13 S118: the one action list (action.list / action.run), next to command.run.
            super::action_calls::register(api, backend, self.test_mode());
            let mut parts = super::ctl_calls::Parts::new(
                Arc::clone(&config) as _,
                self.history.clone(),
                self.folders.as_ref().map(|f| f.logs_dir()),
                self.main_window.as_ref().map_or(0, |w| w.installed.backend),
                self.test_mode(),
            );
            // The `devices` call reads the module store's lists.
            if let Some(store) = self.library_store.get() {
                parts = parts.with_devices(Arc::clone(store) as _);
            }
            // Control API batch 1: program.*, events.tail (the notice hub), the waits.
            parts = parts.with_program(self.program_facts());
            if let Some(notices) = self.notices.as_ref() {
                parts = parts.with_notices(Arc::clone(notices));
            }
            // `wait.idle` also waits for the input thread to finish what it holds (13 S62).
            if let Some(engine) = runtime.engine() {
                let engine = Arc::clone(engine);
                parts
                    .idle_steps
                    .push(Arc::new(move |limit| engine.settle_input(limit)));
            }
            // CTL-CALLS
            super::ctl_calls::start(api, parts);
            // The event feed's devices and windows (13 S62).
            if let Some(notices) = self.notices.as_ref() {
                follow_device_events(&runtime, notices);
                follow_window_events(notices);
            }
            // `state` and `profile.load` answer from the main window's one profile (13 S20).
            if let Some(engine) = runtime.engine() {
                super::profile_calls::register(api, Arc::clone(engine), backend);
                // Test mode: `test.snapshot` / `test.restore` also keep the open profile and
                // close the tool windows (13 S82).
                if self.test_mode() && backend != 0 {
                    let program = Arc::<str>::from(self.program_title());
                    super::snapshot_hooks::add(
                        engine,
                        Arc::new(super::profile_calls::BackendObject(backend)),
                        Arc::new(move || {
                            gremlin_ui::window_plumbing::tools::call(
                                &gremlin_ui::window_plumbing::tools::qt::QtSeam,
                                "window.close_all",
                                &serde_json::json!({}),
                                &program,
                            )
                            .map(|done| {
                                done.result["closed"]
                                    .as_array()
                                    .map(|t| {
                                        t.iter()
                                            .filter_map(|x| x.as_str().map(str::to_owned))
                                            .collect()
                                    })
                                    .unwrap_or_default()
                            })
                            .map_err(|e| e.text)
                        }),
                    );
                }
                // Control API batch 1: the profile's data, the program's information and the
                // live values.
                super::data_calls::register(api, Arc::clone(engine), backend);
                super::info_calls::register(
                    api,
                    super::info_calls::Parts::program(
                        Arc::clone(&config) as _,
                        self.history.clone(),
                        backend,
                        Arc::clone(engine),
                        self.library_owners.get().cloned(),
                        self.folders.as_ref().map(|f| f.modules_dir()),
                        self.test_mode(),
                    ),
                );
                super::live_calls::register(api, engine);
                // Control API batch 2: device packs (device.export, device.import).
                super::pack_calls::register(api, Arc::clone(engine));
                // Control API batch 2: trace, perf, threads, ping, the support bundle,
                // updates and What's New.
                super::diag_calls::register(
                    api,
                    super::diag_calls::Parts::program(
                        Arc::clone(engine),
                        runtime.devices().map(Arc::clone),
                        self.watchdog.as_ref().map(crate::watchdog::Wired::watchdog),
                        &self.root,
                        &self.version,
                        self.user_folder.clone(),
                        self.user_profile.clone(),
                        self.test_mode(),
                    ),
                );
                // Control API batch 2: devices, claims, calibration, HidHide state, Screen
                // Saver Mode.
                super::device_calls::register(
                    api,
                    super::device_calls::Parts::program(
                        Arc::clone(engine),
                        runtime.devices().cloned(),
                        self.folders.as_ref().map(|f| f.modules_dir()),
                        Arc::clone(&config) as _,
                        self.test_mode(),
                    ),
                );
            }
            // Control API batch 2: options.changed, help.get, help.search.
            super::options_calls::register(
                api,
                super::options_calls::Parts::program(
                    Arc::clone(&config),
                    self.root.join("qml"),
                    self.test_mode(),
                ),
            );
            // The plugins (they read the plugin port when a call runs).
            super::plugin_calls::register(api);
            // Read-only calls registered elsewhere: `wait.until` may poll them.
            api.mark_reads(&["hello", "help", "state", "window.list", "window.read"]);
        }
        if let (Some(activity), Some(folders)) = (runtime.activity(), self.folders.as_ref()) {
            // `activity_log.start()`.
            self.activity = Some(crate::activity::ActivityWriter::start(
                Arc::clone(activity),
                &folders.logs_dir(),
            ));
        }
        self.runtime = Some(runtime);
        // Test runs end by the session limit, through the ordinary quit.
        let limit = std::env::var(HANG_LIMIT_ENV)
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        if let Some(limit) = limit {
            app.limit = threads::timer("session-limit", limit, || {
                ::log::warn!(target: "system", "The session limit passed; quitting");
                app_shim::app_quit_later();
            })
            .ok();
        }
        Ok(app)
    }

    fn start_osc_discovery(&mut self) -> Result<(), String> {
        self.start(Step::OscDiscovery)
    }

    fn open_osc_always(&mut self) -> Result<(), String> {
        self.start(Step::OscAlwaysListen)
    }

    fn start_screen_saver_mode(&mut self) -> Result<(), String> {
        self.start(Step::ScreenSaverMode)
    }

    fn start_control_api(&mut self) -> Result<(), String> {
        self.start(Step::ControlApi)
    }

    fn exec(&mut self, app: &mut App) {
        app.qt.exec();
    }

    /// The Device Photo Maker is a child of the QML engine: it goes with it (MH-WIN).
    fn close_photo_maker(&mut self, _app: &mut App) {}

    fn release_tray(&mut self, _app: &mut App) {
        crate::tray_wiring::release();
    }

    fn shutdown_cleanup(&mut self) {
        if let Some(wired) = self.watchdog.take() {
            wired.stop();
        }
        if let Some(wired) = self.process_watch.take() {
            wired.stop();
        }
        crate::search_health::stop(); // WIRE-2
        crate::tester_wiring::stop();
        crate::program_screens::close_owners();
        // `app.aboutToQuit -> _recovery.forget_session` (a clean close), the timer first; the
        // main window's notice links go before the hub closes.
        if let Some(window) = self.main_window.take() {
            window.profile.quit();
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown(super::THREADS_LIMIT);
        }
    }

    fn threads_shutdown(&mut self, limit: Duration) {
        let left = threads::shutdown(limit);
        if !left.is_empty() {
            ::log::warn!(target: "system", "Threads still running at quit: {}", left.join(", "));
        }
    }

    fn flush_deferred_writes(&mut self) {
        if let Some(config) = &self.config {
            config.flush();
        }
        if let Some(activity) = &self.activity {
            activity.flush();
        }
    }

    /// S18: History writes what is queued and closes (`history.close()`).
    fn history_close(&mut self) {
        if let Some(history) = self.history.take() {
            history.close();
        }
    }

    /// S21: a verified download the user chose to install starts its installer.
    fn start_pending_install(&mut self, _app: &mut App) -> bool {
        gremlin_ui::update_model::start_pending_install()
    }

    fn restart_requested(&mut self, _app: &mut App) -> bool {
        self.restart_on_exit
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    fn restart_command(&mut self) -> RestartCommand {
        restart_command(&self.argv, &self.exe, self.launch_highdpi.as_deref())
    }

    fn restart(&mut self, restart: &RestartCommand) {
        if let Err(error) = spawn_detached(restart) {
            ::log::error!(target: "system", "Restart failed: {error}");
        }
    }

    fn release_timeout_action(&self, limit: Duration) -> Box<dyn FnOnce() + Send> {
        Box::new(move || {
            ::log::error!(target: "system", "{}", release_timed_out_message(limit));
            ::log::logger().flush();
            WindowsOs.end_at_once(0);
        })
    }

    fn release_qt(&mut self, app: &mut App) {
        if let Some(limit) = app.limit.take() {
            limit.cancel();
        }
        quit::release_steps(&mut app.qt);
        qt_app::uninstall_qt_log();
    }

    fn shutdown_logging(&mut self) {
        ::log::logger().flush();
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::clone(&self.clock)
    }
}

/// The main window's `Backend` for the command line: the calls go through the Backend's own
/// rules by name, on the main thread (Python `self.backend`).
struct MainBackend {
    /// The `Backend` object's address.
    backend: usize,
    /// The main window's address (0 when there is none).
    window: usize,
}

impl MainBackend {
    /// The call's answer; an error is Python's raised exception (`Backend._call`).
    fn call(&self, name: &str, args: serde_json::Value) -> Result<(), CallFailed> {
        let answer = gremlin_ui::backend_model::call_address(self.backend, name, &args);
        match answer.get("error") {
            None => Ok(()),
            Some(error) => {
                let text = |key: &str| {
                    error
                        .get(key)
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                Err(CallFailed {
                    call: name.to_owned(),
                    class: text("class"),
                    message: text("message"),
                })
            }
        }
    }
}

impl StartWindow for MainBackend {
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.call("load_profile", serde_json::json!([path]))
    }

    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.call("open_last_profile", serde_json::json!([path]))
    }

    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed> {
        self.call("activate_gremlin", serde_json::json!([activate]))
    }

    fn minimize(&mut self) -> Result<(), CallFailed> {
        if self.window != 0 {
            gremlin_ui::window_placement_model::minimize_window_at(self.window);
        }
        Ok(())
    }
}

impl AppProgram {
    fn start(&self, step: Step) -> Result<(), String> {
        self.runtime.as_ref().map_or(Ok(()), |r| r.start_step(step))
    }
}

/// `main()` over the real pieces: the exit code (the process normally ends inside).
pub(crate) fn run(mode: Mode) -> i32 {
    let argv: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(root) = resource_root(&exe) else {
        ::log::error!(target: "system", "Could not start: qml/Main.qml was not found");
        return 1;
    };
    let folder = start_folder(mode, &exe);
    // Keeps the folder the program was launched from for `--profile` (01 S7), so first.
    let mut program = AppProgram::new(mode, argv, exe, root);
    if let Some(folder) = folder {
        if let Err(error) = std::env::set_current_dir(&folder) {
            ::log::warn!(target: "system", "Could not change to {}: {error}", folder.display());
        }
    }
    startup::run(&mut program)
}

/// The folder the program works in: its own, wherever it was started from (upstream's
/// `os.chdir(install_path)`). dill.dll writes its log to the current folder and does not
/// load where it may not write, such as the Windows folder Start with Windows starts in.
/// Test mode loads no driver and stays where it is.
fn start_folder(mode: Mode, exe: &Path) -> Option<PathBuf> {
    (mode == Mode::Normal)
        .then(|| exe.parent())
        .flatten()
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(Path::to_owned)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Started by Windows at sign-in the current folder is Windows' own, where dill.dll may not
    /// write its log and did not load: the program works in its own folder instead.
    #[test]
    fn the_program_works_in_its_own_folder_wherever_it_was_started() {
        let exe = Path::new(r"C:\Programs\Gremlin\gremlin_platforms.exe");
        assert_eq!(
            start_folder(Mode::Normal, exe),
            Some(PathBuf::from(r"C:\Programs\Gremlin"))
        );
        assert_eq!(start_folder(Mode::Test, exe), None);
        assert_eq!(start_folder(Mode::Normal, Path::new("")), None);
    }

    #[test]
    fn dp_follows_the_saved_scale_only_with_windows_scaling_off() {
        assert_eq!(dp(15.0, false, None), 15);
        assert_eq!(dp(15.0, true, None), 15);
    }

    /// A setting set in test mode is in the file after the quit's flush, and the next start
    /// over the same folder reads it back (nothing wrote `configuration.json` before the save
    /// was deferred).
    #[test]
    fn a_setting_survives_a_stop_and_a_start_on_the_same_folder() {
        use gremlin_core::config::Value;
        let dir = std::env::temp_dir().join(format!("j3-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("configuration.json");
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let folders =
            |config: &Arc<Config>| DataFolders::new(dir.clone(), Some(Arc::clone(config)));
        let first = open_config(file.clone(), Arc::clone(&clock));
        gremlin_core::settings_registry::register_all(&first, &folders(&first)).unwrap();
        first
            .set("ui", "general", "ui-scale", Value::Int(130))
            .unwrap();
        // The write waits for its delay; the quit's flush (S17) writes it at once.
        assert!(first.save_pending());
        first.flush();
        assert!(!first.save_pending());
        assert!(file.is_file());
        // The next start reads it.
        let second = open_config(file, clock);
        gremlin_core::settings_registry::register_all(&second, &folders(&second)).unwrap();
        assert_eq!(
            second.value("ui", "general", "ui-scale").unwrap(),
            Value::Int(130)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_version_is_read_from_version_json_or_is_zero() {
        let dir = std::env::temp_dir().join(format!("j3-version-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(code_version(&dir), "0.0.0");
        std::fs::write(dir.join("version.json"), br#"{"version": "1.0.30"}"#).unwrap();
        assert_eq!(code_version(&dir), "1.0.30");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_release_is_the_name_in_version_json_without_the_program_name() {
        let dir = std::env::temp_dir().join(format!("j3-release-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(release_name(&dir), "");
        std::fs::write(
            dir.join("version.json"),
            br#"{"name": "Gremlin-Platforms R2", "version": "2.0.1"}"#,
        )
        .unwrap();
        assert_eq!(release_name(&dir), "R2");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
