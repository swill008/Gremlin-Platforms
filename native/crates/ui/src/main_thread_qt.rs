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

        /// Whether the caller is on Qt's main thread.
        #[cxx_name = "gremlin_ui_is_main_thread"]
        fn is_main_thread() -> bool;
        /// Queues `job` to the main thread; false (dropped) without an application.
        #[cxx_name = "gremlin_ui_post_to_main"]
        fn post_to_main(job: Box<MainJob>) -> bool;
    }

    extern "Rust" {
        type MainJob;
        #[cxx_name = "gremlin_ui_run_main_job"]
        fn run_main_job(job: Box<MainJob>);
    }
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
