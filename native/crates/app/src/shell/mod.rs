// SPDX-License-Identifier: GPL-3.0-only

//! The program's shell (stage J1 group A): what happens around the program's own parts at
//! the start and at the quit, over the real Windows and Qt calls or over fakes
//! (`claude/plans/rust-port-j0-contract.md` group A; spec `claude/program-map/01-app-shell.md`
//! S1-S3, S14-S22, S98a, S100, S101, S154).
//!
//! * [`startup`]: the "Ignore Windows display scaling" pre-read, off-screen detection, the
//!   start order of `main()` and the start-failure path.
//! * [`instance`]: the second-copy check (lock file, window scan, the question).
//! * [`dialogs`]: the Windows boxes (second copy, could not start) and the off-screen rule.
//! * [`quit`]: the quit order S1-S24 and the 3 s Qt tear-down guard.
//! * [`qt_log`]: `logs/qt.log` (Qt's own messages).
//!
//! The Qt application, the QML engine, the runtime and the owners are not here: the shell
//! asks for them through [`Program`], which `program` implements over the real pieces
//! (feature `qt`; `main` calls `program::run`, which runs [`startup::run`]).

pub(crate) mod dialogs;
pub(crate) mod instance;
pub(crate) mod qt_log;
pub(crate) mod quit;
pub(crate) mod startup;

#[cfg(feature = "qt")]
pub(crate) mod action_calls; // 13 S118: action.list / action.run, the one action list
#[cfg(feature = "qt")]
pub(crate) mod bstats_calls; // 06 S197, 13 S149: bindings.stats
#[cfg(feature = "qt")]
pub(crate) mod cpu_calls; // 01 S235, 13 S145: perf.cpu
#[cfg(feature = "qt")]
pub(crate) mod crash_calls; // 01 S233, 13 S140: crash.list
#[cfg(feature = "qt")]
pub(crate) mod ctl_calls;
#[cfg(feature = "qt")]
pub(crate) mod data_calls; // control API batch 1: profile, bindings, modes and Undo calls
#[cfg(feature = "qt")]
pub(crate) mod devhist_calls; // 02 S154, 13 S141: devices.history
#[cfg(feature = "qt")]
pub(crate) mod device_calls; // control API batch 2: claims, module.set, calibration, HidHide state, devices, Screen Saver Mode
#[cfg(feature = "qt")]
pub(crate) mod diag_calls; // control API batch 2: trace, perf, threads, ping, support bundle, updates, What's New
#[cfg(feature = "qt")]
pub(crate) mod diff_calls; // 13 S150: profile.diff, history.diff
#[cfg(feature = "qt")]
pub(crate) mod doctor_calls; // 01 S236, 13 S139: doctor.run
#[cfg(feature = "qt")]
pub(crate) mod dump_calls; // 01 S234, 13 S154, S156: program.stacks, program.dump
#[cfg(feature = "qt")]
pub(crate) mod env_calls; // 01 S238, 13 S141: env.changes
#[cfg(feature = "qt")]
pub(crate) mod env_events_calls; // 01 S239, 13 S158: env.events
#[cfg(feature = "qt")]
pub(crate) mod frames_calls; // 01 S226, 13 S146: perf.frames
#[cfg(feature = "qt")]
pub(crate) mod info_calls; // control API batch 1: health, history, search, library, modules, settings, drivers, OSC
#[cfg(feature = "qt")]
pub(crate) mod live_calls; // CTL-LIVE (control API batch 1): vjoy.read, inputs.read, outputs.*, input.simulate, run.pause
#[cfg(feature = "qt")]
pub(crate) mod memory_calls; // 13 S131, S132; 01 S224: perf.memory, facts.*, the diagnostics Memory section
#[cfg(feature = "qt")]
pub(crate) mod options_calls; // control API batch 2: options.changed, help.get, help.search
#[cfg(feature = "qt")]
pub(crate) mod osc_diag_calls; // 09 S194, 13 S151: osc.diagnose
#[cfg(feature = "qt")]
pub(crate) mod pack_calls; // control API batch 2: device.export, device.import (undo scope pack)
#[cfg(feature = "qt")]
pub(crate) mod path_calls; // 06 S196, 13 S147: binding.explain
#[cfg(feature = "qt")]
pub(crate) mod plugin_calls; // control API batch 1: the plugins.* calls
#[cfg(feature = "qt")]
pub(crate) mod profile_calls; // J3: the control API's `state` and `profile.load` over the main window
#[cfg(feature = "qt")]
pub(crate) mod program; // J3: the shell's Program over the real pieces
#[cfg(feature = "qt")]
pub(crate) mod qml_debug_calls; // 13 S134: qml.debug.status, qml.debug.start
#[cfg(feature = "qt")]
pub(crate) mod qml_objects_calls; // 13 S133: qml.objects, qml.objects.now
#[cfg(feature = "qt")]
pub(crate) mod qt_app;
#[cfg(feature = "qt")]
pub(crate) mod session_calls; // 13 S148: session.record, session.replay
#[cfg(feature = "qt")]
pub(crate) mod snapshot_hooks; // 13 S82: test.snapshot / test.restore keep the open profile and close the windows
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the Qt program's start calls it (feature qt)")
)]
pub(crate) mod start_steps; // HYBRID-AUDIT G2-G6: the command line, the start notices, trace and HidHide at start
#[cfg(feature = "qt")]
pub(crate) mod tray_calls; // 13 S153: tray.set, tray.state
#[cfg(feature = "qt")]
pub(crate) mod window_calls;
#[cfg(feature = "qt")]
pub(crate) mod window_place_calls; // 13 S142: window.move, window.state, screens.list // J3: the control API's window calls // CTL-CALLS: option, command, trace, log, save and test-rig calls

#[cfg(test)]
mod tests;

use std::time::Duration;

use ::log::Level;

/// What the box title says (01 S14).
pub(crate) const BOX_TITLE: &str = "Gremlin-Platforms R2";

/// Why the program could not start, and the details the box shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartupError {
    pub summary: String,
    pub details: String,
}

impl StartupError {
    pub(crate) fn new(summary: impl Into<String>, details: impl Into<String>) -> Self {
        Self {
            summary: summary.into(),
            details: details.into(),
        }
    }
}

/// What the shell does on Windows: boxes and the emergency exit. The real one is
/// [`WindowsOs`]; tests record instead (nothing shown, nothing ended).
pub(crate) trait ShellOs {
    /// A Windows message box; the button pressed (6 Yes, 7 No, 2 Cancel, 1 OK).
    fn message_box(&self, text: &str, title: &str, flags: u32) -> i32;
    /// Ends the process without Qt's DLL unload (01 S154). Does not return in the program.
    fn end_at_once(&self, code: u32);
    /// Ends the process the ordinary way, after the quit steps.
    fn exit_process(&self, code: i32);
    /// A line in the system log.
    fn log(&self, level: Level, text: &str) {
        ::log::log!(target: "system", level, "{text}");
    }
}

/// The real Windows calls.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct WindowsOs;

impl ShellOs for WindowsOs {
    fn message_box(&self, text: &str, title: &str, flags: u32) -> i32 {
        gremlin_os_win::instance_win::message_box(text, title, flags)
    }

    fn end_at_once(&self, code: u32) {
        gremlin_os_win::instance_win::end_at_once(code)
    }

    fn exit_process(&self, code: i32) {
        std::process::exit(code)
    }
}

/// The longest `threads::shutdown` waits when nothing else says.
pub(crate) const THREADS_LIMIT: Duration = Duration::from_secs(2);
/// How long a failed start waits for threads.
pub(crate) const FAILED_START_THREADS_LIMIT: Duration = Duration::from_secs(1);

/// Every step the shell takes in the program's own parts, in the order `main()` takes them.
/// The program (`AppProgram`) implements it over the real owners; the shell's tests implement it with a recorder.
/// The method names are the steps of the spec (S3-S24 of `rust-port-stage-j.md` 2b).
pub(crate) trait Program: ShellOs {
    /// The second-copy lock (a file lock; None when this copy runs without it).
    type Lock;
    /// The built program: the application, the engine and the windows.
    type App;

    /// True when the program runs off-screen (01 S21).
    fn off_screen(&self) -> bool;
    /// The logs folder, for the "could not start" box.
    fn logs_folder(&self) -> String;
    /// A failure from before `main` (the user folder could not be made; 01 S16).
    fn early_failure(&mut self) -> Option<StartupError>;
    /// Off-screen no keyboard or mouse hook is installed (01 S21).
    fn no_hooks_off_screen(&mut self);
    /// The second-copy check (01 S17-S20): the lock, and false when the user said not to start.
    fn check_second_copy(&mut self) -> (Option<Self::Lock>, bool);
    /// Qt's messages into `logs/qt.log` (01 S101).
    fn install_qt_log(&mut self) -> Result<(), String>;
    /// Builds the application: the context, the runtime, Qt and the main window.
    fn build_app(&mut self) -> Result<Self::App, StartupError>;
    /// OSC discovery follows the saved switches.
    fn start_osc_discovery(&mut self) -> Result<(), String>;
    /// OSC listens while the program is open.
    fn open_osc_always(&mut self) -> Result<(), String>;
    /// Screen Saver Mode follows its saved settings.
    fn start_screen_saver_mode(&mut self) -> Result<(), String>;
    /// The control API's window calls join and the pipe opens while the switch is on.
    fn start_control_api(&mut self) -> Result<(), String>;
    /// Runs Qt's event loop until the program quits. The quit steps S1-S13 (Qt's
    /// `aboutToQuit`) are run by the caller right after it returns ([`quit::about_to_quit`]).
    fn exec(&mut self, app: &mut Self::App);
    /// S1: the Device Photo Maker closes.
    fn close_photo_maker(&mut self, app: &mut Self::App);
    /// S2: the tray icon is released (nothing when there is none).
    fn release_tray(&mut self, app: &mut Self::App);
    /// S3-S13: the Run and everything outside it stops (runs once; later calls do nothing).
    fn shutdown_cleanup(&mut self);
    /// S16: every program thread is asked to stop within `limit`.
    fn threads_shutdown(&mut self, limit: Duration);
    /// S17 and S19: writes still waiting (settings, the activity log) go to disk.
    fn flush_deferred_writes(&mut self);
    /// S18: History is written and closed.
    fn history_close(&mut self);
    /// S21: a started installer launches the new version itself; true when one was started.
    fn start_pending_install(&mut self, app: &mut Self::App) -> bool;
    /// Whether the user asked for a restart (Options, update).
    fn restart_requested(&mut self, app: &mut Self::App) -> bool;
    /// S22: what starts the program again.
    fn restart_command(&mut self) -> startup::RestartCommand;
    /// S22: starts the program again, detached.
    fn restart(&mut self, restart: &startup::RestartCommand);
    /// What the Qt tear-down guard does when it fires (S23, 01 S154): a log line, the logs
    /// closed and the process ended at once. Runs on the guard's thread.
    fn release_timeout_action(&self, limit: Duration) -> Box<dyn FnOnce() + Send>;
    /// S23: the windows hide, the QML engine goes, the application is released.
    fn release_qt(&mut self, app: &mut Self::App);
    /// The logs are closed.
    fn shutdown_logging(&mut self);
    /// The clock the guard timer runs on.
    fn clock(&self) -> std::sync::Arc<dyn gremlin_core::clock::Clock>;
}
