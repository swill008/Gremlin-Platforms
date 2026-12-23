// SPDX-License-Identifier: GPL-3.0-only

//! The quit, step by step (`claude/plans/rust-port-stage-j.md` 2b; 01 S154). The order was taken
//! from the earlier program's quit run over fakes (saved answers, kept by hand):
//!
//! | Step | What | Where |
//! |---|---|---|
//! | S1 | the Device Photo Maker closes | [`about_to_quit`] |
//! | S2 | the tray icon is released | [`about_to_quit`] |
//! | S3-S13 | the Run stops and what runs outside it ends (once) | `Program::shutdown_cleanup` |
//! | S14 | the log says "Terminating Gremlin" | [`after_exec`] |
//! | S15 | `shutdown_cleanup` again: nothing, it ran | [`after_exec`] |
//! | S16 | every program thread is asked to stop | [`after_exec`] |
//! | S17-S19 | waiting writes go to disk, History closes, the writes the close made go | [`after_exec`] |
//! | S20 | the instance lock is released and the previous-run marker removed (01 S233) | [`release_instance`] |
//! | S21 | a started installer launches the new version itself | [`after_exec`] |
//! | S22 | a requested restart starts the program again | [`after_exec`] |
//! | S23 | windows hide, the engine goes, the application is released, within 3 s | [`release_qt`] |
//! | S24 | the process ends | [`after_exec`] |
//!
//! S3-S13 are group C's (`runtime::shutdown`) behind `Program::shutdown_cleanup`; each is bounded
//! there.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

use ::log::Level;
use gremlin_core::log::panic_text;

use super::startup::restart_message;
use super::{Program, THREADS_LIMIT};

/// Longest the Qt tear-down may take before the process ends anyway.
pub(crate) const RELEASE_LIMIT: Duration = Duration::from_secs(3);

/// Qt's `aboutToQuit` (S1-S13), in the order the slots were connected: the Device Photo
/// Maker closes, the tray is released, then the Run and everything outside it stops.
pub(crate) fn about_to_quit<P: Program>(program: &mut P, app: &mut P::App) {
    program.close_photo_maker(app);
    program.release_tray(app);
    program.shutdown_cleanup();
}

/// What happens after the event loop ends (S14-S24). Does not return in the program: the
/// last step ends the process.
pub(crate) fn after_exec<P: Program>(program: &mut P, app: &mut P::App, lock: Option<P::Lock>) {
    program.log(Level::Info, "Terminating Gremlin");
    // A second call: the first ran from `about_to_quit` and nothing is left to do.
    guarded(program, "Shutdown after exec", |p| p.shutdown_cleanup());
    // Every program thread is asked to stop; any that don't are logged.
    program.threads_shutdown(THREADS_LIMIT);
    // Writes still waiting (settings, the activity log): the process ends below without
    // atexit, and a restart must start from saved settings.
    program.flush_deferred_writes();
    // History: what the settings write recorded is written now, and no writer is left
    // mid-line when the program ends.
    program.history_close();
    // The activity lines History just added.
    program.flush_deferred_writes();
    // Dropping the lock removes the lock file; the previous-run marker goes with it, before
    // an installer or a restarted copy starts (a requested restart is not a crash).
    release_instance(lock);
    // A started installer launches the new version itself when it is done.
    let installing = program.start_pending_install(app);
    if !installing && program.restart_requested(app) {
        let command = program.restart_command();
        program.log(Level::Info, &restart_message(&command));
        program.restart(&command);
    }
    release_qt(program, app, RELEASE_LIMIT);
    // A thread that didn't stop (logged above) must not keep the program open.
    program.exit_process(0);
}

/// S20: the lock file goes and the previous-run marker goes (01 S233): this run ended cleanly.
pub(crate) fn release_instance<L>(lock: Option<L>) {
    drop(lock);
    crate::previous_run::clean_exit();
}

/// Runs one step; a panic in it is logged as `what` and the quit goes on.
fn guarded<P: Program>(program: &mut P, what: &str, step: impl FnOnce(&mut P)) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| step(program))) {
        program.log(
            Level::Error,
            &format!("{what}: {}", panic_text(payload.as_ref())),
        );
    }
}

/// S23: the windows hide, the QML engine goes, the application is
/// released (01 S154, D-01-QUIT-CLOSE), so Qt's clean-up at DLL unload never runs on objects
/// still alive. Bounded: a stuck step ends the process after `limit`.
pub(crate) fn release_qt<P: Program>(program: &mut P, app: &mut P::App, limit: Duration) {
    let clock = program.clock();
    let action = program.release_timeout_action(limit);
    let guard = clock.call_after("quit-guard", limit, action);
    guarded(program, "Shutdown: releasing Qt", |p| p.release_qt(app));
    guard.cancel();
}

/// What the Qt tear-down does, in order.
pub(crate) trait QtRelease {
    /// Every top-level window is hidden and destroyed.
    fn hide_and_destroy_windows(&mut self);
    /// The QML engine is queued for deletion.
    fn delete_engine_later(&mut self);
    /// The event loop has ended: the deferred deletes (the engine) are done here.
    fn send_deferred_deletes(&mut self);
    /// Windows made in QML without a parent went with the engine; the application is
    /// deleted, and with it any made elsewhere.
    fn shutdown_application(&mut self);
}

/// The tear-down steps, in order.
pub(crate) fn release_steps(qt: &mut dyn QtRelease) {
    qt.hide_and_destroy_windows();
    qt.delete_engine_later();
    qt.send_deferred_deletes();
    qt.shutdown_application();
}

/// What the guard does when the tear-down takes too long.
pub(crate) fn release_timed_out_message(limit: Duration) -> String {
    format!(
        "Releasing Qt took over {:.0} s; ending anyway",
        limit.as_secs_f64()
    )
}

#[cfg(test)]
mod tests;
