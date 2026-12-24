// SPDX-License-Identifier: GPL-3.0-only

//! The whole program over the shell (feature `qt`): [`AppProgram`] is the shell's
//! [`Program`] over the real Qt application, the QML engine, the owners and the runtime, in
//! the order of `main()` (`shell::startup::run`; `claude/plans/rust-port-j3-assembly.md`
//! section 3). Test mode (D-RUST-J-TESTMODE) is this same program over the fakes: the runtime
//! is built by `Runtime::build_test_mode` and the control API is on.

mod install;
mod paths;
mod screens;
mod start_window;
mod watch;

use crate::context::Mode;
use crate::runtime::drivers::Drivers;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{self, Runtime, Step, TestInputs};
use crate::shell::instance::{check_second_copy, RealInstance};
use crate::shell::qt_app::{self, QtApplication};
use crate::shell::quit::{self, release_timed_out_message};
use crate::shell::startup::{
    self, restart_command, running_offscreen, spawn_detached, windows_scaling_disabled,
    RestartCommand, HIGHDPI_VARIABLE, IDENTITY, USER_DATA_FOLDER,
};
use crate::shell::{start_steps, window_calls, Program, ShellOs, StartupError, WindowsOs};
use crate::start_flags::StartFlags;
use crate::test_mode::Engine;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::control::ControlApi;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::NoticeHub;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_core::trace;
use gremlin_os_win::instance_win::InstanceLock;
use gremlin_ui::main_thread_qt::{self, QtMainThread};
use gremlin_ui::window_plumbing::titles;
use gremlin_ui_shim::app_ffi::app_shim;
pub(crate) use paths::release_name;
use paths::{code_version, dp, resource_missing_line, resource_root, start_folder};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use watch::{follow_device_events, follow_window_events};

/// The window files below the resource folder.
const MAIN_QML: &str = "qml/Main.qml";
const FAILURE_QML: &str = "qml/MainFailure.qml";
const STYLE_QML: &str = "qml/Style.qml";
const DEBUG_FRAME_QML: &str = "qml/DebugFrame.qml";
/// The test guards' session limit in seconds (test/hang_trace): the program quits by then.
const HANG_LIMIT_ENV: &str = "GREMLIN_TEST_HANG_LIMIT";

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
    /// The main window's address once `Main.qml` is up.
    main_window_address: Arc<std::sync::atomic::AtomicUsize>,
    /// The module store (the control API's `devices` call reads it), set by `install_screens`.
    library_store: std::sync::OnceLock<Arc<crate::library_store::LibraryStore>>,
    /// The Device Library's owners (the control API's library calls), set by `install_screens`.
    library_owners:
        std::sync::OnceLock<Arc<dyn gremlin_ui::backends::device_library::LibraryOwners>>,
    /// Log When Not Responding: the beat, the option and the input heartbeat.
    watchdog: Option<crate::watchdog::Wired>,
    /// The foreground-program watcher (auto-load, 02 Q19).
    process_watch: Option<crate::process_watch::Wired>,
    /// The Update window's model (0 until `install_screens` made it), for the start's check.
    updater_address: std::sync::atomic::AtomicUsize,
    /// The folder the program was launched from (`--profile` paths are relative to it).
    launch_dir: PathBuf,
    /// The start flags (`start_flags`): the QML debug server, Qt switches, the census, the
    /// graphics switches, the test home.
    flags: StartFlags,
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
        let flags = StartFlags::read(argv.get(1..).unwrap_or_default(), mode == Mode::Test);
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
            flags,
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
            next_start: Arc::new(crate::start_flags::set_next_start),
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
                start_steps::startup_step(trace::global(), "startup.devices", || {
                    Runtime::build_test_mode(
                        TestInputs {
                            clock: Arc::clone(&self.clock),
                            config: Arc::clone(config),
                            notices,
                            main: Arc::clone(&self.main_jobs),
                        },
                        &options,
                    )
                })
                .map_err(|e| StartupError::new("The program couldn't start.", e.to_string()))
            }
            Mode::Normal => {
                let exe_dir = self.exe.parent().unwrap_or(Path::new("")).to_path_buf();
                let drivers = start_steps::startup_step(trace::global(), "startup.drivers", || {
                    Drivers::real(
                        &exe_dir,
                        &self.root,
                        !self.no_hooks,
                        Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
                    )
                })
                .map_err(|e| StartupError::new("The program couldn't start.", e))?;
                start_steps::startup_step(trace::global(), "startup.devices", || {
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
                })
                .map_err(|e| StartupError::new("The program couldn't start.", e.to_string()))
            }
        }
    }

    /// The engine steps: import path, the Style singleton, the search paths, the
    /// `QT_QUICK_CONTROLS_STYLE` and `QT_FILE_SELECTORS` set at import. The QML debug server
    /// (01 S220) starts first, when asked for, so the engine joins it when it is made.
    fn make_engine(&self) -> usize {
        let since = self
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        crate::qml_debug::start(&self.flags, super::ctl_calls::iso_utc(since));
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
}

/// The environment set before Qt starts (`QT_QUICK_CONTROLS_STYLE`, the Universal file
/// selector), and the Qt switches this start was given (`--qt-env`, 13 S135; for this start
/// only: a restart keeps them out of the new copy).
fn set_qt_environment(flags: &StartFlags) {
    for (name, value) in flags.qt_variables() {
        gremlin_os_win::process_env::set_or_warn(name, value);
    }
    let style = std::env::var("QT_QUICK_CONTROLS_STYLE").unwrap_or_else(|_| "GremlinStyle".into());
    gremlin_os_win::process_env::set_or_warn("QT_QUICK_CONTROLS_STYLE", &style);
    let selectors = std::env::var("QT_FILE_SELECTORS").unwrap_or_default();
    let joined = [selectors.as_str(), "Universal"]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(",");
    gremlin_os_win::process_env::set_or_warn("QT_FILE_SELECTORS", &joined);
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
        // Start-up times (01 S230): the settings read is measured now and written once the logs
        // are open and the selections are known (`restore_trace`).
        let settings_began = self.clock.monotonic();
        // Test mode runs only in a marked test home (13 S137), checked before anything is made.
        if self.test_mode() {
            if let Err(why) = crate::test_mode::test_home::check_marked(&self.user_profile) {
                return Some(StartupError::new(
                    "Test mode needs a marked test home.",
                    why,
                ));
            }
            // W-13: from here on every Recycle Bin call goes to test mode's own, never the real
            // one, whatever a test presses.
            if let Err(why) = crate::test_mode::fake_bin::switch_on(&self.user_profile) {
                return Some(StartupError::new(
                    "Test mode needs a marked test home.",
                    why,
                ));
            }
        }
        if let Err(error) = std::fs::create_dir_all(&self.user_folder) {
            return Some(StartupError::new(
                "The program couldn't create your user folder.",
                format!("{}: {error}", self.user_folder.display()),
            ));
        }
        let config = start_steps::open_config(
            self.user_folder.join("configuration.json"),
            Arc::clone(&self.clock),
        );
        let folders = DataFolders::new(self.user_profile.clone(), Some(Arc::clone(&config)));
        // In test mode every data folder stays inside the test home (13 S137).
        let folders = if self.test_mode() {
            folders.with_test_home(self.user_profile.clone())
        } else {
            folders
        };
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
        let settings_took = self.clock.monotonic().saturating_sub(settings_began);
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
        // Keep tracing on (01 S186), then the saved HidHide setup (after
        // `apply_log_level`); not in test mode, whose driver is a fake.
        // The Program section of the state snapshot, before the snapshot "start" writes it.
        crate::trace_program::register(
            trace::global(),
            Arc::clone(&config),
            self.version.clone(),
            crate::trace_program::build_of(&self.root),
        );
        start_steps::restore_trace(trace::global(), startup::process_entered(), settings_took);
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
        let (lock, start) = check_second_copy(&mut check, self.test_mode());
        // How the previous run ended (01 S233): read, and this run's marker written, only by the
        // copy that goes on (a second copy that hands off never touches it).
        if start {
            if let Some(folders) = self.folders.as_ref() {
                crate::previous_run::at_start(&folders.logs_dir());
            }
        }
        (lock, start)
    }

    fn install_qt_log(&mut self) -> Result<(), String> {
        qt_app::install_qt_log(&PathBuf::from(self.logs_folder()), Arc::clone(&self.clock))
    }

    fn build_app(&mut self) -> Result<App, StartupError> {
        // The command line is read first, as the app's start reads it: one argparse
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
        // The refused start flags and the accepted Qt switches, with who asked.
        self.flags.log_at_start();
        set_qt_environment(&self.flags);
        crate::script_stacks::before_qt();
        // The graphics start switches (01 S221, S222) and the Qt logging rules the switches ask
        // for (01 S219), before the application exists.
        crate::graphics_start::before_qt(&self.flags);
        crate::qt_categories::set_start_rules(self.flags.qt_start_rules());
        // Qt's own `-qmljsdebugger` reaches Qt only with `--qml-debug` (01 S220); the GDI text
        // platform (01 S246) when nothing else names Qt's platform.
        let mut qt_argv = self.flags.qt_argv(&self.argv);
        qt_argv.extend(crate::graphics_start::text_drawing_qt_args(
            self.config.as_deref(),
            &self.argv,
        ));
        let qt_step = start_steps::StartStep::begin(trace::global());
        let qt = QtApplication::create(&qt_argv, self.scaling_off, None).ok_or_else(|| {
            StartupError::new(
                "The program couldn't start its window system.",
                "an application exists already",
            )
        })?;
        // Software drawing (01 S223) and the window filter, before any window is made.
        crate::graphics_start::after_qt(self.config.as_deref(), &self.flags);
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
        qt_step.end(trace::global(), "startup.qt_app");
        // The Qt categories row's rules (01 S219), after `app_setup` set the program's own rule.
        crate::qt_categories::wire(trace::global());
        // The tool start flags (02 S155): the trim after a tool window closes (01 S232) and the
        // QML debug server's ready state (13 S157), before the engine is made.
        gremlin_ui::window_trace_model::set_trim_after_close(self.flags.trim_after_close);
        crate::qml_debug::set_ready(self.flags.qml_debug_ready);
        // The Files row knows test mode (01 S242).
        gremlin_core::file_trace::set_test_mode(self.test_mode());
        // The Redraws and System rows (01 S226, S228) and this start's environment (01 S238).
        crate::frames_wiring::wire(trace::global());
        crate::system_row::wire(trace::global());
        // The facts `screens` section (13 S142), before the environment record reads it (01 S238).
        super::window_place_calls::register_facts(Arc::new(
            gremlin_ui::window_plumbing::tools::qt::QtPlace,
        ));
        // A test copy on a named screen (13 S136) places every window on it, from the main
        // window (below, as Main.qml loads) on; test mode only, never in normal use.
        self.place_on_test_screen();
        if let Some(folders) = self.folders.as_ref() {
            crate::env_wiring::wire(gremlin_core::facts::global(), &folders.logs_dir());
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
        // The notice hub: Qt's main thread delivers the queued notices.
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
        // The device history (02 S154): the devices there now, then every change.
        if let Some(folders) = self.folders.as_ref() {
            crate::device_history::follow(&runtime, &folders.logs_dir());
        }
        if self.test_mode() {
            ::log::warn!(
                target: "system",
                "Test mode: fake joystick driver, vJoy, ViGEm, key and mouse output, and clock \
                 (test.* control calls)"
            );
        }
        let mut app = App { qt, limit: None };
        // `--qml-census` (01 S218): counting starts before the first QML engine.
        if self.flags.qml_census {
            crate::memory_wiring::census_from_start(trace::global());
        }
        let engine =
            start_steps::startup_step(trace::global(), "startup.qml_engine", || self.make_engine());
        if engine == 0 {
            return Err(StartupError::new(
                "The program couldn't start its window system.",
                "no QML engine",
            ));
        }
        // The Memory row's three sources and the memory facts (01 S214-S218).
        crate::memory_wiring::wire(trace::global(), gremlin_core::facts::global());
        app.qt.set_engine(engine);
        let mut errors = String::new();
        if let Some(error) = runtime.device_error() {
            // the device scan failed; MainFailure.qml says why.
            app_shim::engine_set_context_text(engine, "errorString", error);
            app_shim::engine_load(
                engine,
                &self.root.join(FAILURE_QML).display().to_string(),
                &mut errors,
            );
        } else {
            let window_step = start_steps::StartStep::begin(trace::global());
            let profile = self.install_screens(&runtime, &config, &notices, engine);
            self.install_main_window(engine, &config, &runtime, profile);
            let roots = app_shim::engine_load(
                engine,
                &self.root.join(MAIN_QML).display().to_string(),
                &mut errors,
            );
            window_step.end(trace::global(), "startup.main_window");
            // The first frame ends in Main.qml (`_timeFirstFrame`), after the window is shown.
            gremlin_core::trace_response::mark_named("startup.first_frame");
            let window = app_shim::engine_root_window(engine);
            self.main_window_address
                .store(window, std::sync::atomic::Ordering::SeqCst);
            // The order is: the command line, the update check, the start notices and the vJoy
            // notice come before the window trace, the debug frame and the tray (a window that
            // did not load ends the start below). A failed call of the command line ends the
            // start.
            if roots > 0 {
                if let Err(error) = self.after_main_loaded(&config, &notices, &start_args) {
                    self.runtime = Some(runtime);
                    return Err(error);
                }
                // the vJoy notice (`announce_vjoy_problems`).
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
            // The main window's one show (01 S79, S194): Main.qml made it hidden and placed it,
            // the command line ran and the tray is made; before the event loop runs.
            if window != 0 {
                let how = start_steps::start_show(
                    &start_args,
                    start_steps::minimize_to_tray(&config),
                    crate::tray_wiring::icon_shown(),
                );
                start_steps::show_main_window(how, &mut start_window::MainShow(window));
            }
        }
        // The doctor's checks (01 S236, S237), with or without the control API: Save
        // Diagnostics' README reads the doctor too.
        self.wire_doctor(&config);
        if let Some(api) = runtime.control_api() {
            window_calls::set_qt_main_runner(api);
            // CTL-WIN: the Backend's address for `window.open`.
            let backend = self.main_window.as_ref().map_or(0, |w| w.installed.backend);
            // `window.open` finds a `device` by the one device match over the `devices` call's list.
            let devices = self
                .library_store
                .get()
                .map(|s| Arc::clone(s) as Arc<dyn super::ctl_calls::DeviceSource>);
            window_calls::register(
                api,
                &self.program_title(),
                self.test_mode(),
                backend,
                devices,
            );
            // 13 S142: window.move, window.state, screens.list over Qt's windows and screens.
            super::window_place_calls::register(
                api,
                &self.program_title(),
                self.test_mode(),
                Arc::new(gremlin_ui::window_plumbing::tools::qt::QtPlace),
            );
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
                super::data_calls::register(
                    api,
                    Arc::clone(engine),
                    backend,
                    self.library_store
                        .get()
                        .map(|s| Arc::clone(s) as Arc<dyn super::ctl_calls::DeviceSource>),
                );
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
                self.register_run_calls(api, engine);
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
            // 13 S131-S133: perf.memory, facts.*, qml.objects and qml.objects.now.
            super::memory_calls::register(api, super::memory_calls::Parts { qml_engine: engine });
            super::qml_objects_calls::register(api);
            // 13 S138, S148: the Trace tab's API row and the session recording, over the call
            // observer.
            crate::api_row::wire(api, trace::global());
            crate::session_record::wire(api);
            self.register_diagnose_calls(api);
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

impl AppProgram {
    fn start(&self, step: Step) -> Result<(), String> {
        self.runtime.as_ref().map_or(Ok(()), |r| r.start_step(step))
    }

    /// The doctor's checks (01 S236, S237) and the parts they read, given once at start.
    fn wire_doctor(&self, config: &Arc<Config>) {
        use crate::doctor_checks::{access, drivers, plugins, profile, settings};
        let doctor = gremlin_core::doctor::global();
        if let Some(folders) = self.folders.as_ref() {
            crate::doctor_checks::register_all(
                doctor,
                &crate::doctor_checks::Program {
                    config: Arc::clone(config),
                    folders: Arc::clone(folders),
                    root: self.root.clone(),
                    exe: self.exe.clone(),
                    version: self.version.clone(),
                    started: startup::process_entered(),
                },
            );
            access::install(access::AccessFacts {
                logs: folders.logs_dir(),
                elevated: Some(gremlin_os_win::environment::is_administrator()),
            });
        }
        settings::install(Arc::clone(config));
        drivers::install(drivers::windows_reader(|| {
            let backend = gremlin_ui::drivers_window::backend()
                .ok_or_else(|| "The Drivers page isn't ready yet.".to_owned())?;
            backend.installed_versions().map_err(|e| e.text)
        }));
        plugins::install(Arc::new(|| plugins::PluginFacts {
            plugins: gremlin_ui::plugins_port::port()
                .map(|port| port.rows().iter().map(plugins::plugin_fact).collect())
                .unwrap_or_default(),
            scripts: super::data_calls::program_scripts()
                .map(|list| {
                    (0..list.script_count())
                        .filter_map(|row| list.script(row))
                        .map(|view| plugins::script_fact(&view))
                        .collect()
                })
                .unwrap_or_default(),
        }));
        if let Some(window) = self.main_window.as_ref() {
            let host = Arc::downgrade(&window.profile);
            profile::install(Arc::new(move || {
                host.upgrade()
                    .map(|h| h.with_open(|model| model.document().clone()))
            }));
        }
        for check in crate::previous_run::checks()
            .into_iter()
            .chain(crate::qml_debug::checks())
            .chain(crate::osc_diagnose::checks())
        {
            doctor.register(check);
        }
    }

    /// The calls over the Run's engine: `binding.explain`, `bindings.stats`, `session.*` and
    /// `osc.diagnose` (13 S147-S149, S151).
    fn register_run_calls(&self, api: &Arc<ControlApi>, engine: &Arc<Engine>) {
        super::path_calls::register(api, {
            let engine = Arc::clone(engine);
            Arc::new(move |device: &str, control: &str, value: Option<f64>| {
                engine.live_explain(device, control, value)
            })
        });
        super::bstats_calls::register(api, {
            let engine = Arc::clone(engine);
            Arc::new(move || engine.live_binding_ids())
        });
        super::session_calls::register(
            api,
            super::session_calls::Parts {
                data_dir: self.user_folder.clone(),
                test_mode: self.test_mode(),
                version: self.version.clone(),
                run_active: {
                    let engine = Arc::clone(engine);
                    Arc::new(move || engine.run_active())
                },
            },
        );
        let osc = {
            let host = engine.osc_host();
            let routes = Arc::clone(engine);
            crate::osc_diagnose::ProgramOscDiag::new(
                engine.osc_manager(),
                Arc::new(move || gremlin_os_win::osc_manager::OscHost::settings(&*host)),
                Arc::new(move || routes.osc_routes()),
            )
        };
        super::osc_diag_calls::register(api, Arc::new(osc), self.test_mode());
    }

    /// The diagnosis calls that need no engine (13 S139-S146, S150, S153-S158).
    fn register_diagnose_calls(&self, api: &Arc<ControlApi>) {
        super::frames_calls::register(api);
        super::cpu_calls::register(api);
        super::doctor_calls::register(api, gremlin_core::doctor::global());
        super::tray_calls::register(
            api,
            self.test_mode(),
            Arc::new(crate::tray_host::QtTrayControl::new()),
        );
        super::diff_calls::register(
            api,
            super::diff_calls::Parts {
                sources: Arc::new(ProgramDiff {
                    profile: self
                        .main_window
                        .as_ref()
                        .map(|w| Arc::downgrade(&w.profile)),
                    history: self.history.clone(),
                }),
            },
        );
        let Some(folders) = self.folders.as_ref() else {
            return;
        };
        let logs = folders.logs_dir();
        // The folder Save Diagnostics writes to (`support.bundle`).
        let diagnostics = crate::diag_source::diagnostics_dir(&self.user_folder);
        super::crash_calls::register(api, logs.clone(), diagnostics.clone());
        super::dump_calls::register(api, diagnostics, Arc::new(super::dump_calls::WindowsSource));
        super::devhist_calls::register(api, &logs);
        super::env_calls::register(api, logs);
        // The folders a Windows error entry must not show: the user's folder, the data folder
        // and the Device Library folder.
        let (user, data, library) = (
            self.user_profile.display().to_string(),
            self.user_folder.display().to_string(),
            folders.library_dir().display().to_string(),
        );
        let mut hidden = gremlin_os_win::diagnostics::user_folders(&user);
        hidden.extend(gremlin_os_win::diagnostics::folder_pairs(&[
            (data.as_str(), gremlin_os_win::diagnostics::DATA_FOLDER),
            (
                library.as_str(),
                gremlin_os_win::diagnostics::LIBRARY_FOLDER,
            ),
        ]));
        super::env_events_calls::register(api, super::env_events_calls::Parts { folders: hidden });
    }
}

/// `profile.diff` and `history.diff`'s texts (13 S150): the open profile and History.
struct ProgramDiff {
    /// The main window's open profile (none when the window did not load).
    profile: Option<std::sync::Weak<crate::profile_host::ProfileHost>>,
    history: Option<Arc<gremlin_core::history::History>>,
}

impl super::diff_calls::DiffSources for ProgramDiff {
    fn open_text(&self) -> Option<String> {
        let host = self.profile.as_ref()?.upgrade()?;
        Some(host.with_open(|model| model.xml_text()))
    }

    fn entries(&self) -> Vec<gremlin_core::history::Entry> {
        self.history
            .as_ref()
            .map(|h| h.entries(None))
            .unwrap_or_default()
    }

    fn profile_text(&self, entry: &gremlin_core::history::Entry, which: &str) -> Option<String> {
        self.history.as_ref()?.side_text(entry, which)
    }
}

/// `main()` over the real pieces: the exit code (the process normally ends inside).
pub(crate) fn run(mode: Mode) -> i32 {
    // The start of the one figure `startup.before_logs` (01 S230), before anything else.
    startup::process_entered();
    // Each thread's Windows id for `threads.list` and `perf.cpu` (01 S235), before any thread
    // starts (threads started earlier are matched by name).
    gremlin_core::threads::set_os_id_source(gremlin_os_win::thread_times::current_thread_id);
    let argv: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(root) = resource_root(&exe) else {
        ::log::error!(target: "system", "{}", resource_missing_line(&exe));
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
