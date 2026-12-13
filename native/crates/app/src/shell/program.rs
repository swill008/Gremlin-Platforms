// SPDX-License-Identifier: GPL-3.0-only

//! The whole program over the shell (J3, feature `qt`): [`AppProgram`] is the shell's
//! [`Program`] over the real Qt application, the QML engine, the owners and the runtime, in
//! Python `main()`'s order (`shell::startup::run`; `claude/plans/rust-port-j3-assembly.md`
//! section 3). Test mode (D-RUST-J-TESTMODE) is this same program over the fakes: the runtime
//! is built by `Runtime::build_test_mode` and the control API is on.
//!
//! What is not built yet fails loudly (TODO lines naming their TMP row): normal mode's runtime
//! over the real drivers (TMP-82), the screens without a Rust backend and the main window's
//! Python QML types (TMP-80; the plan's section 2).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::NoticeHub;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_os_win::instance_win::InstanceLock;
use gremlin_ui::main_thread_qt::{self, QtMainThread};
use gremlin_ui::window_plumbing::titles;
use gremlin_ui_shim::app_ffi::app_shim;

use super::instance::{check_second_copy, RealInstance};
use super::qt_app::{self, QtApplication};
use super::quit::{self, release_timed_out_message};
use super::startup::{
    self, restart_command, running_offscreen, spawn_detached, windows_scaling_disabled,
    RestartCommand, HIGHDPI_VARIABLE, IDENTITY, USER_DATA_FOLDER,
};
use super::window_calls;
use super::{Program, ShellOs, StartupError, WindowsOs};
use crate::context::Mode;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{self, Runtime, Step, TestInputs};

/// The window files below the resource folder.
const MAIN_QML: &str = "qml/Main.qml";
const FAILURE_QML: &str = "qml/MainFailure.qml";
const STYLE_QML: &str = "qml/Style.qml";
/// The test guards' session limit in seconds (test/hang_trace): the program quits by then.
const HANG_LIMIT_ENV: &str = "GREMLIN_TEST_HANG_LIMIT";
/// Lets the assembly keep running when Main.qml cannot load, so the control API can be
/// checked (otherwise the start fails as Python's does, 01 S15).
// TEMP (TMP-80): removed at J3 (when Main.qml loads in the Rust program)
const KEEP_RUNNING_ENV: &str = "GREMLIN_ASSEMBLY_KEEP_RUNNING";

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
    folders: Option<DataFolders>,
    runtime: Option<Runtime>,
    version: String,
    /// The notice hub the runtime and the main window share.
    notices: Option<Arc<dyn NoticeHub>>,
    /// The main window's `backend` and `uiState` (MAIN-HOSTS).
    main_window: Option<crate::main_window::MainWindow>,
    /// `Backend.restart_on_exit` (`setRestartOnExit`), read after the event loop.
    restart_on_exit: Arc<std::sync::atomic::AtomicBool>,
    /// The main window's address once `Main.qml` is up (Python's `app.main_window`).
    main_window_address: Arc<std::sync::atomic::AtomicUsize>,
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
            clock: Arc::new(SystemClock),
            main_jobs: Arc::new(MainJobs::default()),
            config: None,
            folders: None,
            runtime: None,
            version,
            notices: None,
            main_window: None,
            restart_on_exit: Arc::default(),
            main_window_address: Arc::default(),
        }
    }

    fn program_title(&self) -> String {
        titles::program_title(&self.version)
    }

    fn test_mode(&self) -> bool {
        self.mode == Mode::Test
    }

    /// The runtime: test mode over the fakes; normal mode's real drivers are not built yet.
    fn build_runtime(&mut self, config: &Arc<Config>) -> Result<Runtime, StartupError> {
        let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::new(QtMainThread)));
        self.notices = Some(Arc::clone(&notices));
        let options = runtime::Options {
            no_hooks: self.no_hooks,
            user_folder: self.user_folder.clone(),
        };
        match self.mode {
            Mode::Test => Runtime::build_test_mode(
                TestInputs {
                    clock: Arc::clone(&self.clock),
                    config: Arc::clone(config),
                    notices,
                    main: Arc::clone(&self.main_jobs),
                },
                &options,
            )
            .map_err(|e| StartupError::new("The program could not start.", e.to_string())),
            // TEMP (TMP-82): removed at J3 (normal mode's runtime over the real drivers)
            Mode::Normal => Err(StartupError::new(
                "The program could not start.",
                "TODO (TMP-82): normal mode's runtime over the real drivers is not built yet \
                 (J3); start the Rust program with --test-api",
            )),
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
    fn install_main_window(&mut self, engine: usize, config: &Arc<Config>, runtime: &Runtime) {
        let (Some(folders), Some(notices)) = (self.folders.as_ref(), self.notices.clone()) else {
            return;
        };
        // `Gremlin.Device` (DeviceModuleMarker's only job, TMP-40), `Gremlin.UI`,
        // `Gremlin.Config` and the types Python registered in them, `ModelFactory`.
        crate::main_window::install_program_types(
            config,
            &self.main_window_address,
            Arc::clone(&notices),
            &self.exe,
            &self.root,
        );
        let window = crate::main_window::build(crate::main_window::Inputs {
            config,
            folders,
            notices,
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
        app_shim::engine_set_context_object(
            engine,
            "whatsNew",
            crate::main_window::whats_new_model(config, &self.version, &self.root),
        );
        // MH-WIN: `windowTrace` and `memoryRelease` before Main.qml loads (its first page loads
        // are seen); no Screen Saver Mode text reader yet (the block says "off").
        let (release, trace) = crate::main_window::window_trace_objects(engine, None);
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
        self.restart_on_exit = Arc::clone(&window.restart_on_exit);
        self.main_window = Some(window);
    }

    /// The screens' Rust backends (Python `install_defaults`): none is installed yet; each is
    /// added as J3 step 3 reaches it (plan section 4).
    // TEMP (TMP-80): removed at J3 (every screen's install(..) called here)
    fn install_screens(&self) {
        ::log::error!(
            target: "system",
            "TODO (TMP-80): no screen backend is installed in the Rust program yet \
             (claude/plans/rust-port-j3-assembly.md section 4)"
        );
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
                "The user folder could not be made.",
                format!("{}: {error}", self.user_folder.display()),
            ));
        }
        let config = Arc::new(Config::open(
            self.user_folder.join("configuration.json"),
            Arc::clone(&self.clock),
        ));
        let folders = DataFolders::new(self.user_profile.clone(), Some(Arc::clone(&config)));
        folders.freeze_start_folders();
        self.config = Some(config);
        self.folders = Some(folders);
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
        set_qt_environment();
        let qt = QtApplication::create(&self.argv, self.scaling_off, None).ok_or_else(|| {
            StartupError::new("Qt could not start.", "an application exists already")
        })?;
        ::log::info!(target: "system", "Qt platform: {}", qt.platform_name());
        let config = self
            .config
            .clone()
            .ok_or_else(|| StartupError::new("The program could not start.", "no settings"))?;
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
        let runtime = self.build_runtime(&config)?;
        let mut app = App { qt, limit: None };
        let engine = self.make_engine();
        if engine == 0 {
            return Err(StartupError::new("Qt could not start.", "no QML engine"));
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
            self.install_screens();
            self.install_main_window(engine, &config, &runtime);
            let roots = app_shim::engine_load(
                engine,
                &self.root.join(MAIN_QML).display().to_string(),
                &mut errors,
            );
            self.main_window_address.store(
                app_shim::engine_root_window(engine),
                std::sync::atomic::Ordering::SeqCst,
            );
            if roots <= 0 {
                let keep = std::env::var(KEEP_RUNNING_ENV).is_ok_and(|v| v == "1");
                if !keep {
                    self.runtime = Some(runtime);
                    return Err(StartupError::new(
                        "The main window could not be loaded.",
                        errors,
                    ));
                }
                ::log::error!(
                    target: "system",
                    "TODO (TMP-80): the main window could not be loaded; running without it \
                     ({KEEP_RUNNING_ENV}=1)\n{errors}"
                );
            }
        }
        if let Some(api) = runtime.control_api() {
            window_calls::set_qt_main_runner(api);
            window_calls::register(api, &self.program_title(), self.test_mode());
        }
        // Step 77: the vJoy notice once the window is up.
        runtime.announce_vjoy();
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

    fn close_photo_maker(&mut self, _app: &mut App) {
        // TEMP (TMP-80): removed at J3 (the Device Photo Maker is installed)
        ::log::debug!(target: "system", "TODO (TMP-80): no Device Photo Maker to close");
    }

    fn release_tray(&mut self, _app: &mut App) {
        // TEMP (TMP-80): removed at J3 (the tray, D-RUST-J-TRAY)
        ::log::debug!(target: "system", "TODO (TMP-80): no tray icon to release");
    }

    fn shutdown_cleanup(&mut self) {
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
    }

    fn history_close(&mut self) {
        // TEMP (TMP-80): removed at J3 (History's app host is built)
        ::log::debug!(target: "system", "TODO (TMP-80): History is not built yet");
    }

    fn start_pending_install(&mut self, _app: &mut App) -> bool {
        false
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
}

/// `main()` over the real pieces: the exit code (the process normally ends inside).
pub(crate) fn run(mode: Mode) -> i32 {
    let argv: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(root) = resource_root(&exe) else {
        ::log::error!(target: "system", "Could not start: qml/Main.qml was not found");
        return 1;
    };
    let mut program = AppProgram::new(mode, argv, exe, root);
    startup::run(&mut program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dp_follows_the_saved_scale_only_with_windows_scaling_off() {
        assert_eq!(dp(15.0, false, None), 15);
        assert_eq!(dp(15.0, true, None), 15);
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
}
