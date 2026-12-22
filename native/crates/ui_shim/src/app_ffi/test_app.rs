// SPDX-License-Identifier: GPL-3.0-only

//! The test process's one Qt application, shared by every Qt test of this crate. Qt allows one
//! application per process and every call must come from the thread that made it, while the
//! test harness runs tests on parallel threads. So all Qt test bodies run on ONE dedicated
//! thread, one at a time, through [`on_qt_thread`]; [`with_app`] also makes sure the
//! off-screen application exists first (the platform is set INSIDE Qt by `app_create`, and
//! asserted: nothing may touch this PC's screen). A test that needs to make and tear down
//! the application itself uses [`on_qt_thread`] and starts from [`remove_app`].
//!
//! A panic on the Qt thread is raised again in the calling test WITH its text: the thread
//! inherits the output capture of the test that started it, so the panic hook's own message
//! lands in that test's (discarded) output, and a bare `resume_unwind` prints nothing. CI run
//! 50881698743 failed `pictures_match_python` with no reason shown that way.

use std::any::Any;
use std::cell::RefCell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, Once, OnceLock, PoisonError};

use super::app_shim::*;

type Job = Box<dyn FnOnce() + Send>;

const QT_THREAD_NAME: &str = "qt-test-thread";

static QT_THREAD: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

thread_local! {
    /// The last panic's message and place on this thread (filled on the Qt thread only).
    static LAST_PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
    /// What runs before [`remove_app`] takes the application away (Qt thread only).
    static BEFORE_REMOVAL: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

/// Chains a panic hook that keeps the Qt thread's panic text ("panicked at file:line:col:"
/// and the message) for [`on_qt_thread`] to raise again; other threads are untouched.
fn keep_qt_thread_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if std::thread::current().name() == Some(QT_THREAD_NAME) {
                LAST_PANIC.with(|last| *last.borrow_mut() = Some(info.to_string()));
            }
            previous(info);
        }));
    });
}

/// The text of a panic payload (`panic!` gives a `&str` or a `String`).
fn payload_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic with no text".to_owned())
}

/// Puts this test process in the above-normal priority class, so a build beside it cannot
/// starve Qt's low-priority helper threads. Qt's own QML file dialog lists its folder on a
/// thread started at `QThread::LowPriority` that holds the folder list's mutex while it reads
/// the folder; the main thread takes the same mutex when the dialog opens and waits for that
/// thread when it is deleted. With every core busy at normal priority the helper got no time
/// for seconds at once, and the dialog tests took 9-15 s each (to-do 231, 2026-12-21).
#[cfg(windows)]
fn raise_process_priority() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
        fn SetPriorityClass(process: *mut std::ffi::c_void, class: u32) -> i32;
    }
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x8000;
    // SAFETY: the pseudo handle of this process needs no closing; the call only sets its class.
    let done = unsafe { SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS) };
    assert_ne!(done, 0, "the test process's priority class was set");
}

#[cfg(not(windows))]
fn raise_process_priority() {}

fn sender() -> &'static Mutex<Sender<Job>> {
    QT_THREAD.get_or_init(|| {
        keep_qt_thread_panics();
        raise_process_priority();
        let (tx, rx) = channel::<Job>();
        std::thread::Builder::new()
            .name(QT_THREAD_NAME.to_owned())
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
/// raised again in the calling test with its text and place (the thread itself goes on).
pub fn on_qt_thread<T: Send + 'static>(body: impl FnOnce() -> T + Send + 'static) -> T {
    let (done_tx, done_rx) = channel::<Result<T, String>>();
    let job: Job = Box::new(move || {
        LAST_PANIC.with(|last| last.borrow_mut().take());
        let result = catch_unwind(AssertUnwindSafe(body)).map_err(|payload| {
            LAST_PANIC
                .with(|last| last.borrow_mut().take())
                .unwrap_or_else(|| payload_text(payload.as_ref()))
        });
        let _ = done_tx.send(result);
    });
    sender()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .send(job)
        .expect("the Qt test thread is running");
    match done_rx.recv().expect("the Qt test thread answers") {
        Ok(value) => value,
        Err(text) => panic!("on the Qt test thread: {text}"),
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

/// Runs `hook` once, on the Qt thread, before [`remove_app`] next takes the application away:
/// for something a test keeps across tests (a shared window), which must go first.
pub fn before_app_removal(hook: fn()) {
    BEFORE_REMOVAL.with(|hooks| hooks.borrow_mut().push(hook));
}

/// Takes the application away in the program's tear-down order (nothing when there is none).
pub fn remove_app() {
    if !app_platform_name().is_empty() {
        let hooks = BEFORE_REMOVAL.with(|hooks| std::mem::take(&mut *hooks.borrow_mut()));
        for hook in hooks {
            hook();
        }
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

/// Fails on the old code: `resume_unwind` gave the calling test the bare payload and no hook
/// message reached its output, so CI showed "FAILED" with no reason. Now the test's own panic
/// names the place and the text.
#[test]
fn a_panic_on_the_qt_thread_is_raised_in_the_test_with_its_text_and_place() {
    let caught = catch_unwind(|| on_qt_thread(|| panic!("the sub-case that differed")));
    let text = payload_text(caught.expect_err("the panic reaches the test").as_ref());
    assert!(text.contains("the sub-case that differed"), "{text}");
    assert!(text.contains("test_app.rs"), "{text}");
    // The thread goes on: the next job runs.
    assert_eq!(on_qt_thread(|| 7), 7);
}
