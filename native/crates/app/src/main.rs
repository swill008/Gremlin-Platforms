// SPDX-License-Identifier: GPL-3.0-only

//! The program binary: main, start-up and thread wiring.
//!
//! With feature `qt` the whole program runs through the shell (`shell::program::run`), in
//! normal or test mode. Without Qt only test mode is built (`--test-api` or
//! `GREMLIN_TEST_API=1`, spec 13 S32-S37): headless, fake drivers, the test clock and the
//! control pipe (what CI's parity corpus runs); without test mode it says so and ends.

#[cfg(feature = "qt")]
mod action_library_host; // S2 A: the Action Library store over the program's folders
#[cfg(feature = "qt")]
mod action_library_window_host; // S2 B: the Action Library window's program side (16 S151-S175)
#[cfg(feature = "qt")]
mod activity; // J3: when the activity log's lines reach logs.txt
mod alias_port; // DEV-DB: the device aliases' port over the settings, device list and store
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the control API's binding calls run in the Qt program (feature qt)"
    )
)]
mod api_journal; // control API batch 1: the API's own Undo and Redo of its binding changes
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start wires it (feature qt)")
)]
mod api_row; // 13 S138: the Trace tab's API row over the control API's call observer
mod axis_refresh;
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the plugin Applier and the control API build in the Qt program (feature qt)"
    )
)]
mod binding_builder; // 15 S9, control API batch 1: the one maker of a new binding (plugin Applier, bindings.add)
#[cfg(feature = "qt")]
mod context; // the program's mode (normal or test)
#[cfg(feature = "qt")]
mod converter_host;
#[cfg(feature = "qt")]
mod device_history; // 02 S154, 13 S141: the device history file and devices.history
#[cfg(feature = "qt")]
mod device_map_world; // J3: what the Device Mapping Editor's pairing reads of the program
mod device_names; // DEV-DB: a stick's own input names
#[cfg(feature = "qt")]
mod diag_source; // J3: what Save Diagnostics reads from the program
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the doctor's checks are registered by the Qt program (feature qt)"
    )
)]
mod doctor_checks; // 01 S236, S237: the doctor's checks over the program's parts
#[cfg(feature = "qt")]
mod editor_install; // WIRE-ACT: the action editors' install over the program
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod editor_world; // ACT-INSTALL: what the action editors' backend asks of the program
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod editor_worlds; // ACT-WORLDS: the editors' families' worlds over the program's owners
#[cfg(feature = "qt")]
mod env_wiring; // 01 S238: the start environment kept at each start (env.changes)
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod flow_editor_host; // 16 S54-S114: the Binding Flow Editor's program side
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start wires it (feature qt)")
)]
mod frames_wiring; // 01 S226: the Redraws row's frame signals
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start calls it (feature qt)")
)]
mod graphics_start; // 01 S221-S223, S246: the graphics and text choices made at start
#[cfg(feature = "qt")]
mod hardware_world; // J3: what the Device Mapping Editor's hardware host asks of the program
mod history_host; // J3-ASM: History's host (what the History owner asks of the app)
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod hook_host; // HOOK-B: the keyboard and mouse hooks' one owner
mod host;
#[cfg(feature = "qt")]
mod imported_setups; // 03 S153: the question whether an imported setup is for this stick
#[cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]
mod input_tester_link; // INPUT-TESTER-LINK: the Input Tester link's host and real launcher
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]
mod known_controls; // 03 S151: which controls a device has, plugged in or not
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]
mod layout_pages; // J3 WIRE-PAGES: the four binding pages' program side
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod layout_world; // J2-W7 PG-P: what the layout pages ask of the program
#[cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "used by the Qt program (feature qt)")
)]
mod library_host; // J1-D2: the Device Library's owner
mod library_owners; // LIB-VIEW: the Device Library window's owners
mod library_store; // J1-D2 follow-up: the Library's module-store ports
#[cfg(feature = "qt")]
mod library_wiring; // J3: the Device Library's owners over the running program
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod listener_host; // LISTEN-TRAY: the input listener's program side
#[cfg(test)]
mod log_capture; // test helper: the log lines a test's code wrote, with target and level
#[cfg(feature = "qt")]
mod log_files_host; // 01 S250: Debug › Log Files…, the program's side
mod log_settings; // 01 S248, S249: the settings the logs read (Options › Logs)
#[cfg(feature = "qt")]
mod logs; // J3: the program's three logs (system, user, event)
#[cfg(any(test, feature = "qt"))]
mod main_facts; // MAIN-FACTS (J3): the main window's labels and names over the owners
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the main window (feature qt) reads the count and follows it"
    )
)]
mod main_health; // MAIN-HEALTH: the main window's Health count and the can't-send list
#[cfg(feature = "qt")]
mod main_run; // MAIN-RUN (J3): the main window's Run over the engine
#[cfg(feature = "qt")]
mod main_window; // MAIN-HOSTS (J3): the main window's backend and uiState
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the Qt program fills the Tools dialog's slot (feature qt)"
    )
)]
mod mapper_wiring; // J3 MAPPER: the Auto Mapping Tool's mapper over the program
#[cfg(feature = "qt")]
mod memory_wiring; // 01 S214-S218, S224: the Memory row's three sources and the memory facts
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "used by the Qt program (feature qt)")
)]
mod mode_manager; // MODE-LOCK: the stopped program's mode, the stored last mode per profile
mod module_sources;
#[cfg(feature = "qt")]
mod modules_feed; // J3: the live presses on Home's cards and in Configure Module's list (03 S41)
#[cfg(feature = "qt")]
mod modules_world; // J3: what Home's cards and Configure Module ask of the program
mod monitor_tap; // J3: the Input Monitor's tap in the input path
mod options_host; // J3 WIRE-5: what the Options window asks of the program
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "osc.diagnose and its doctor check run in the Qt program (feature qt)"
    )
)]
mod osc_diagnose; // 09 S194: why a game may not hear OSC (osc.diagnose, the doctor)
mod osc_feedback;
mod osc_files_env; // J3: what OSC's file owner asks of the program
mod osc_host;
#[cfg(feature = "qt")]
mod output_devices; // MH-OUTDEV (J3): the vJoy selector's port over the engine
mod outputs;
mod own_scripts; // SCRIPTS-FIN: the engine's own scripts list (test mode, before the program's)
mod pack_owners; // J2-W8: the Export / Import Device window's owners
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the program plugins' host runs in the Qt program (feature qt)"
    )
)]
mod plugin_host; // 15 S1-S10: the program plugins (found, run on their own threads, bindings)
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the program plugins' host runs in the Qt program (feature qt)"
    )
)]
mod plugin_trace; // 15 S55: the Trace tab's Plugins row
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the Qt program's start and quit call it (feature qt)"
    )
)]
mod previous_run; // 01 S233, 13 S140: how the previous run ended (state, crash.list)
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "wired by the Qt program (feature qt)")
)]
mod process_watch; // FG-WATCH: the foreground-program watcher's wiring
#[cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "used by the Qt program (feature qt)")
)]
mod profile_host; // J1-D2: the open profile's owner
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod profile_port; // WIRE-ACT: `gremlin_ui::profile_qml::ProfilePort` over the open profile
mod program_bus; // HOOKS: the program's one bus for the four EventListener signals
mod program_history; // J3: the program's one History and its host
mod program_key_layout; // FIX-KEYS: the program's one keyboard layout (every mode)
#[cfg(any(test, feature = "qt"))]
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]
mod program_owners; // J3: the program's one Logical Device rows, OSC rows and key tables
#[cfg(feature = "qt")]
mod program_screens; // J3: History, Library, Export / Import, What's New, edit lock
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program starts the server (feature qt)")
)]
mod qml_debug; // 01 S220: the QML debug server, its state and the freeze note
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start wires it (feature qt)")
)]
mod qt_categories; // 01 S219: the Qt categories row's logging rules
#[cfg(feature = "qt")]
mod recycle_bin;
mod runtime; // J1 group C
#[cfg(feature = "qt")]
mod screen_ports; // J3 group 6: Calibration, OSC Server and Feedback over the program
mod script_logical; // SCRIPTS-FIN: the Logical Device's controls for a script's LogicalDeviceVariable
mod script_osc; // SCRIPT-HOST: scripts' OSC output and OSC inputs
#[cfg(test)]
mod script_owner_tests; // WIRE5-SCRIPTS: the scripts owner against saved answers
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start calls it (feature qt)")
)]
mod script_stacks; // 01 S247: the smaller script-engine stacks set before the QML engine
mod scripts;
#[cfg(feature = "qt")]
mod scripts_wiring; // J3 WIRE-SCRIPTS: the Scripts page's list and a script's OSC targets
#[cfg(feature = "qt")]
mod search_health; // J3 WIRE-2: Search's and Health's program side
#[cfg(feature = "qt")]
mod sensitivity_wiring; // J3 PACK-SENS: the Sensitivity window's program side
mod server;
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "session.record runs in the Qt program (feature qt)"
    )
)]
mod session_record; // 13 S148: the recording behind session.record
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program runs the shell (feature qt)")
)]
mod shell; // J1-A: the second-copy check, start, quit order and qt.log
mod ssm;
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "only --test-home is read without the Qt program (feature qt)"
    )
)]
mod start_flags; // 01 S218, S220-S222; 13 S135, S136: the start flags' one reader
mod store_env; // J1-E finish: what the module store's owner asks of the app
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start wires it (feature qt)")
)]
mod system_row; // 01 S228: the System row over Windows' sleep, session and display events
#[cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "used by the Qt program (feature qt)")
)]
mod test_mode;
#[cfg(test)]
mod test_registry; // test helper: the program's table of box kinds, installed as main does
#[cfg(feature = "qt")]
mod tester_wiring; // J3: the Input Tester's link and the HidHide watch over the program
#[cfg(feature = "qt")]
mod tool_hosts; // J3 WIRE-4: Reset Devices, Drivers, HidHide and Update windows
#[cfg(feature = "qt")]
mod trace_program; // J3 LOG: the trace's Program snapshot section (01 S146-S150)
#[cfg(feature = "qt")]
mod trace_targets; // J3: what the Trace tab reads from the program
mod trace_watch_env;
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod tray_host; // LISTEN-TRAY: the system tray's program side
#[cfg(feature = "qt")]
mod tray_wiring; // J3: the tray made for the main window
#[cfg_attr(
    not(any(test, feature = "qt")),
    allow(dead_code, reason = "built by the Qt program (feature qt)")
)]
mod viewer_owners;
#[cfg(feature = "qt")]
mod viewer_world; // J3: what the vJoy Viewer's lists ask of the program
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "installed by the Qt program (feature qt)")
)]
mod watchdog; // WATCHDOG: Log When Not Responding, installed by the shell
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program installs the screens (feature qt)")
)]
mod xbox_wiring; // J3 WIRE-3: the Xbox page, Xbox Setup and Auto Mapping's program side

#[cfg(not(feature = "qt"))]
use std::path::{Path, PathBuf};
use std::process::ExitCode;
#[cfg(not(feature = "qt"))]
use std::sync::Arc;
#[cfg(not(feature = "qt"))]
use std::time::Duration;

#[cfg(not(feature = "qt"))]
use ::log::LevelFilter;
#[cfg(not(feature = "qt"))]
use gremlin_core::clock::{Clock, SystemClock};
#[cfg(not(feature = "qt"))]
use gremlin_core::config::Config;
use gremlin_core::log;
#[cfg(not(feature = "qt"))]
use gremlin_core::log::SystemLog;
#[cfg(not(feature = "qt"))]
use gremlin_core::notices::hub::Hub;
#[cfg(not(feature = "qt"))]
use gremlin_core::notices::NoticeHub;
#[cfg(not(feature = "qt"))]
use gremlin_core::sync::Event;
#[cfg(not(feature = "qt"))]
use gremlin_core::threads;
#[cfg(not(feature = "qt"))]
use gremlin_core::Result;

#[cfg(not(feature = "qt"))]
/// Lines the system log keeps in memory.
const LOG_CAPACITY: usize = 10_000;
#[cfg(not(feature = "qt"))]
/// The user folder below `%USERPROFILE%` (the same folder name gremlin-ctl uses).
const USER_DATA_FOLDER: &str = "Gremlin Platforms";
#[cfg(not(feature = "qt"))]
/// The test guards' session limit in seconds (test/hang_trace): the program ends by then.
const HANG_LIMIT_ENV: &str = "GREMLIN_TEST_HANG_LIMIT";
#[cfg(not(feature = "qt"))]
/// How long the main thread waits before it looks at the session limit again.
const MAIN_SLICE: Duration = Duration::from_secs(1);
#[cfg(not(feature = "qt"))]
/// The bound on ending the threads at quit.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(2);

#[cfg(not(feature = "qt"))]
/// Text for the person who started the program when the log can't reach them.
#[allow(
    clippy::print_stderr,
    reason = "nothing else shows a refusal to start or a failed start: no window yet"
)]
fn tell(text: &str) {
    eprintln!("{text}");
}

#[cfg(not(feature = "qt"))]
/// First start-up steps: the panic hook, then the system log (a file when given).
fn start(log_file: Option<&Path>) -> Result<&'static SystemLog> {
    log::install_panic_hook(None);
    log::init(SystemLog::new(log_file, LOG_CAPACITY, LevelFilter::Info)?)
}

#[cfg(not(feature = "qt"))]
/// `%USERPROFILE%/Gremlin Platforms`.
fn user_folder() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")?;
    Some(PathBuf::from(home).join(USER_DATA_FOLDER))
}

fn run(args: &[String], test_env: Option<&str>) -> ExitCode {
    let test = test_mode::requested(args, test_env);
    // With the Qt side built: the whole program (test mode = the same program over fakes)
    // with the program's three logs.
    #[cfg(feature = "qt")]
    {
        log::install_panic_hook(None);
        if logs::install().is_err() {
            return ExitCode::FAILURE;
        }
        let mode = if test {
            context::Mode::Test
        } else {
            context::Mode::Normal
        };
        ExitCode::from(u8::try_from(shell::program::run(mode)).unwrap_or(1))
    }
    #[cfg(not(feature = "qt"))]
    {
        let folder = if test { user_folder() } else { None };
        let log_file = folder.as_ref().and_then(|f| {
            std::fs::create_dir_all(f).ok()?;
            Some(f.join("system.log"))
        });
        // A log that cannot start has nowhere to report it; nothing else runs yet.
        if start(log_file.as_deref()).is_err() {
            return ExitCode::FAILURE;
        }
        run_headless(test, folder)
    }
}

/// Without the Qt side: test mode headless (what CI's parity corpus runs), else a refusal.
#[cfg(not(feature = "qt"))]
fn run_headless(test: bool, folder: Option<PathBuf>) -> ExitCode {
    if !test {
        tell("Gremlin-Platforms (Rust): only test mode is built so far; start it with --test-api.");
        return ExitCode::from(2);
    }
    let Some(folder) = folder else {
        tell("Gremlin-Platforms (Rust): USERPROFILE is not set, so there is no user folder.");
        return ExitCode::FAILURE;
    };
    match run_test_mode(&folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            ::log::error!(target: "system", "Test mode could not start: {error}");
            tell(&format!(
                "Gremlin-Platforms (Rust): test mode could not start: {error}"
            ));
            ExitCode::FAILURE
        }
    }
}

/// Test mode until the session limit (or for good without one), built through the runtime
/// (D-RUST-J-TESTMODE): the device list, the event listener, the control API's switch (on in
/// test mode, 13 S32), then at quit `shutdown_cleanup`'s steps and the threads.
#[cfg(not(feature = "qt"))]
fn run_test_mode(folder: &Path) -> std::result::Result<(), String> {
    let main_jobs = Arc::new(runtime::main_jobs::MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(
        Arc::clone(&main_jobs) as Arc<dyn gremlin_core::notices::MainThread>
    ));
    let config = Arc::new(Config::open(
        folder.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    // SET-REG: register all settings (the folder is both the data and the profile folder here)
    let here = folder.display().to_string();
    if let Err(error) = gremlin_core::settings_registry::register_with(&config, &here, &here) {
        ::log::error!(target: "system", "Settings could not be registered: {error}");
    }
    gremlin_core::test_drivers::seed_installed();
    if let Err(error) = test_mode::seed_test_stick_module(folder) {
        ::log::warn!(
            target: "system",
            "Test mode: the Test Stick's module was not written: {error}"
        );
    }
    let runtime = runtime::Runtime::build_test_mode(
        runtime::TestInputs {
            clock: Arc::new(SystemClock),
            config,
            notices,
            main: Arc::clone(&main_jobs),
        },
        &runtime::Options {
            user_folder: folder.to_path_buf(),
            folders: None,
            // No version.json is read on this headless path (the shell is Qt-only).
            version: "0.0.0".to_owned(),
        },
    )
    .map_err(|e| e.to_string())?;
    // No window in test mode: the steps after it run at once.
    runtime.after_window();
    ::log::warn!(
        target: "system",
        "Test mode: fake joystick driver, vJoy, ViGEm, key and mouse output, and clock \
         (test.* control calls)"
    );
    let limit = std::env::var(HANG_LIMIT_ENV)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let clock = SystemClock;
    let began = clock.monotonic();
    let quit = Event::new();
    loop {
        // What other threads handed to the main thread (speech, notices), then a bounded wait.
        main_jobs.run_pending();
        main_jobs.wait(MAIN_SLICE);
        if quit.is_set() {
            break;
        }
        if limit.is_some_and(|l| clock.monotonic().saturating_sub(began) >= l) {
            ::log::warn!(target: "system", "Test mode: the session limit passed; quitting");
            break;
        }
    }
    ::log::info!(target: "system", "Terminating Gremlin");
    runtime.shutdown(SHUTDOWN_LIMIT);
    let left = threads::shutdown(SHUTDOWN_LIMIT);
    if !left.is_empty() {
        ::log::warn!(target: "system", "Threads still running at quit: {}", left.join(", "));
    }
    Ok(())
}

/// `--test-home` (13 S136), before anything reads the environment: the folder is made and
/// marked, and USERPROFILE, test mode, offline and off-screen (unless `--test-screen` names a
/// screen) are set for this process. None to go on; the exit code when the start ends here (a
/// bad test home never falls back to the real one).
#[allow(
    clippy::print_stderr,
    reason = "no log and no window yet: the person who started it reads stderr"
)]
fn prepare_test_home(args: &[String]) -> Option<ExitCode> {
    let flags = start_flags::StartFlags::read(args, true);
    if let Some(why) = flags.test_home_error() {
        eprintln!("Gremlin-Platforms: {why}");
        return Some(ExitCode::from(2));
    }
    let home = flags.test_home.as_deref()?;
    match test_mode::test_home::prepare(home, flags.test_screen.as_deref()) {
        Ok(()) => None,
        Err(why) => {
            eprintln!("Gremlin-Platforms: --test-home {}: {why}", home.display());
            Some(ExitCode::from(2))
        }
    }
}

fn main() -> ExitCode {
    // First thing: run-time library loads search only this folder and System32 (packaging P4).
    let _ = gremlin_os_win::dll_search::restrict_to_application_and_system();
    // Then the start's first step, before any other (05 S6, S7).
    shell::start_steps::install_action_kinds();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = prepare_test_home(&args) {
        return code;
    }
    let env = std::env::var(test_mode::ENV).ok();
    // The real ports act only for the real program in normal mode; test mode (and every
    // test, which never runs this `main`) keeps them refusing.
    if !test_mode::requested(&args, env.as_deref()) {
        gremlin_core::real_mode::enable();
    }
    run(&args, env.as_deref())
}

// The headless test mode's refusal (with the Qt side, main runs the whole program).
#[cfg(all(test, not(feature = "qt")))]
mod tests {
    use super::*;

    // The refusal itself. `run` also installs the process-wide logger, which the shared test
    // helper (`log_capture`) may already own in this test process, so `run` is not called here.
    #[test]
    fn without_test_mode_it_refuses() {
        assert_eq!(run_headless(false, None), ExitCode::from(2));
    }
}
