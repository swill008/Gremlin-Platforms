// SPDX-License-Identifier: GPL-3.0-only

//! J1 group B: [`QtMainThread`], the notice hub's [`MainThread`] over Qt (feature
//! `qt_base`). `is_main` is Qt's main thread (`QThread::isMainThread`, the thread the
//! application was made on); `post` queues one call on the application object with
//! `Qt::QueuedConnection`, so jobs run on the main thread in the order posted, among the
//! program's other queued calls, as a queued Qt connection's slot call did
//! (`main_thread_qt.cpp`). Without an application a posted job is dropped, not run.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use std::panic::{self, AssertUnwindSafe};

use gremlin_core::notices::MainThread;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("gremlin_ui_main_thread.h");
        include!("gremlin_ui_leave_text.h");

        /// Installs the application-wide text box filter (01 S134; `leave_text.cpp`) on the
        /// running application (0); its address.
        #[cxx_name = "gremlin_ui_leave_text_install"]
        fn leave_text_install(app: u64) -> u64;

        /// Whether the caller is on Qt's main thread.
        #[cxx_name = "gremlin_ui_is_main_thread"]
        fn is_main_thread() -> bool;
        /// Queues `job` to the main thread; false (dropped) without an application.
        #[cxx_name = "gremlin_ui_post_to_main"]
        fn post_to_main(job: Box<MainJob>) -> bool;
        /// Runs `job` on the main thread at the loop's next turn (a zero-length timer);
        /// false (dropped) without an application.
        #[cxx_name = "gremlin_ui_next_turn"]
        fn next_turn(job: Box<MainJob>) -> bool;
    }

    extern "Rust" {
        type MainJob;
        #[cxx_name = "gremlin_ui_run_main_job"]
        fn run_main_job(job: Box<MainJob>);
    }
}

/// Leaving a text box (01 S134, Python `leave_text.LeaveTextFilter`, installed by
/// `JoystickGremlinApp`): Esc or a press outside the text box being typed in takes the focus
/// off it, keeping what was typed. Installed once on the running application, which owns it;
/// call on the main thread after the application exists.
pub fn install_leave_text() {
    ffi::leave_text_install(0);
}

/// The same for the application at `app` (0: the running one); the filter's address. The
/// hybrid's window plumbing installs it through here (one bridge declares the C++ function).
pub fn install_leave_text_on(app: u64) -> u64 {
    ffi::leave_text_install(app)
}

/// One job on its way to the main thread.
pub struct MainJob(Option<Box<dyn FnOnce() + Send>>);

/// Runs a posted job on the main thread. A panic stops here (it must not unwind into Qt).
#[allow(clippy::boxed_local)] // the cxx bridge passes the job as a Box
fn run_main_job(job: Box<MainJob>) {
    let MainJob(run) = *job;
    if let Some(run) = run {
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(run)) {
            log::error!(
                "main-thread job raised: panic: {}",
                gremlin_core::log::panic_text(payload.as_ref())
            );
        }
    }
}

/// Runs `job` on the main thread at the event loop's next turn (J1-D1: the burst notice's
/// zero-length timer, `gremlin_core::burst::Turns::next_turn`). Called on the main thread.
/// Without an application the job is dropped, not run.
pub fn next_turn(job: Box<dyn FnOnce() + Send>) {
    if !ffi::next_turn(Box::new(MainJob(Some(job)))) {
        log::debug!("no Qt application: a next-turn job was dropped");
    }
}

/// [`MainThread`] over the Qt application's thread and event loop.
#[derive(Debug, Default, Clone, Copy)]
pub struct QtMainThread;

impl MainThread for QtMainThread {
    fn is_main(&self) -> bool {
        ffi::is_main_thread()
    }

    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        if !ffi::post_to_main(Box::new(MainJob(Some(job)))) {
            log::debug!("no Qt application: a main-thread job was dropped");
        }
    }
}
