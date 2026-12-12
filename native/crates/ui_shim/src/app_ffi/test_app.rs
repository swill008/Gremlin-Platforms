// SPDX-License-Identifier: GPL-3.0-only

//! The test process's one Qt application, shared by every Qt test of this crate. Qt allows one
//! application per process and every call must come from the thread that made it, while the
//! test harness runs tests on parallel threads. So all Qt test bodies run on ONE dedicated
//! thread, one at a time, through [`on_qt_thread`]; [`with_app`] also makes sure the
//! off-screen application exists first (the platform is set INSIDE Qt by `app_create`, and
//! asserted: nothing may touch this PC's screen). A test that needs to make and tear down
//! the application itself uses [`on_qt_thread`] and starts from [`remove_app`].

use std::any::Any;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};

use super::app_shim::*;

type Job = Box<dyn FnOnce() + Send>;

static QT_THREAD: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

fn sender() -> &'static Mutex<Sender<Job>> {
    QT_THREAD.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::Builder::new()
            .name("qt-test-thread".to_owned())
            .spawn(move || {
                for job in rx {
                    job();
                }
            })
            .expect("the Qt test thread starts");
        Mutex::new(tx)
    })
}

/// Runs `body` on the one Qt test thread and returns its result; a panic in `body` is
/// raised again in the calling test (the thread itself goes on).
pub fn on_qt_thread<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    let (done_tx, done_rx) = channel::<Result<T, Box<dyn Any + Send>>>();
    let job: Job = Box::new(move || {
        let result = catch_unwind(AssertUnwindSafe(body));
        let _ = done_tx.send(result);
    });
    sender()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(job)
        .expect("the Qt test thread is running");
    match done_rx.recv().expect("the Qt test thread answers") {
        Ok(value) => value,
        Err(panic) => resume_unwind(panic),
    }
}

/// Makes the off-screen application if there is none, and asserts the platform.
pub fn ensure_app() {
    if app_platform_name().is_empty() {
        let args = vec!["gremlin_platforms_test.exe".to_owned()];
        assert_ne!(
            app_create(&args, false, "offscreen"),
            0,
            "the application was made"
        );
    }
    assert_eq!(app_platform_name(), "offscreen");
}

/// Takes the application away in the program's tear-down order (nothing when there is none).
pub fn remove_app() {
    if !app_platform_name().is_empty() {
        app_hide_and_destroy_windows();
        app_send_deferred_deletes();
        app_delete();
    }
    assert_eq!(app_platform_name(), "");
}

/// Runs `body` on the Qt test thread with the off-screen application made.
pub fn with_app<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    on_qt_thread(move || {
        ensure_app();
        body()
    })
}
