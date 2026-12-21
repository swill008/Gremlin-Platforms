// SPDX-License-Identifier: GPL-3.0-only

//! The real [`Listener`] (Python `InputClock`'s window thread) over that window.

use super::consts::{
    POLL_TIMER_ID, RETRY_TIMER_ID, START_WAIT, STOP_WAIT, THREAD_NAME, WM_ARM_POLL, WM_ARM_RETRY,
    WM_WATCH_CONTROLLERS,
};
use super::window::{
    listen, post_quit, set_controllers, timer_ms, DisplayStateHandler, Handlers, Shared,
    TimerHandler,
};
use gremlin_core::screen_saver::{InputClock, Listener};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, StopFn, ThreadHandle};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetTimer};

/// The real [`Listener`] (Python `InputClock`'s window thread).
pub struct RawListener {
    pub(super) shared: Arc<Shared>,
    pub(super) hooks: bool,
    pub(super) thread: Mutex<Option<ThreadHandle>>,
}

impl RawListener {
    /// `input` is the clock the window procedure feeds; `hooks_enabled` false (tests) makes
    /// [`Listener::start`] fail without registering anything.
    pub fn new(input: Arc<InputClock>, hooks_enabled: bool) -> Self {
        Self {
            shared: Arc::new(Shared {
                input,
                running: AtomicBool::new(false),
                registered: AtomicBool::new(false),
                hwnd: AtomicUsize::new(0),
                thread_id: AtomicU32::new(0),
                controllers: AtomicBool::new(false),
                ready: Event::new(),
                error: Mutex::new(String::new()),
                notify_error: Mutex::new(String::new()),
                handlers: Mutex::new(Handlers::default()),
            }),
            hooks: hooks_enabled,
            thread: Mutex::new(None),
        }
    }

    /// The handlers the window thread calls: the display state (`ScreenSaverMode::
    /// on_display_state`), the keep-off re-send timer (`on_retry_timer`) and the device wait
    /// poll timer (`on_power_wait_timer`).
    pub fn set_handlers(
        &self,
        display_state: Option<DisplayStateHandler>,
        retry: Option<TimerHandler>,
        poll: Option<TimerHandler>,
    ) {
        *lock(&self.shared.handlers) = Handlers {
            display_state,
            retry,
            poll,
        };
    }

    fn arm(&self, id: usize, post: u32, delay_s: f64) -> bool {
        let Some(hwnd) = self.shared.hwnd() else {
            return false;
        };
        let ms = timer_ms(delay_s);
        if self.shared.on_listener_thread() {
            // SAFETY: SetTimer on the window's own thread.
            return unsafe { SetTimer(Some(hwnd), id, ms, None) } != 0;
        }
        // SAFETY: posting to a window that may be gone only makes the call fail.
        unsafe { PostMessageW(Some(hwnd), post, WPARAM(ms as usize), LPARAM(0)) }.is_ok()
    }
}

impl Listener for RawListener {
    fn start(&self) -> Result<(), String> {
        let mut thread = lock(&self.thread);
        if self.shared.running.load(Ordering::SeqCst) {
            return if self.listening_now(&thread) {
                Ok(())
            } else {
                Err("not listening".into())
            };
        }
        self.shared.set_error(String::new());
        // Tests turn the hooks off: no raw input is registered on their PC.
        if !self.hooks {
            return Err("input hooks are off".into());
        }
        if gremlin_core::real_mode::refused() {
            return Err(gremlin_core::real_mode::REFUSED_TEXT.into());
        }
        self.shared.running.store(true, Ordering::SeqCst);
        self.shared.registered.store(false, Ordering::SeqCst);
        self.shared.ready.clear();
        let stop_shared = Arc::clone(&self.shared);
        let stop: StopFn = Box::new(move || {
            stop_shared.running.store(false, Ordering::SeqCst);
            post_quit(stop_shared.thread_id.load(Ordering::SeqCst));
        });
        let run_shared = Arc::clone(&self.shared);
        let started = threads::start(THREAD_NAME, move || listen(run_shared), Some(stop));
        let handle = match started {
            Ok(h) => h,
            Err(e) => {
                self.shared.running.store(false, Ordering::SeqCst);
                return Err(e.to_string());
            }
        };
        *thread = Some(handle);
        drop(thread);
        self.shared.ready.wait_timeout(START_WAIT);
        if !self.shared.registered.load(Ordering::SeqCst) {
            let mut reason = lock(&self.shared.error).clone();
            if reason.is_empty() {
                reason = format!("no answer within {} s", START_WAIT.as_secs());
            }
            self.stop();
            return Err(reason);
        }
        Ok(())
    }

    /// Bounded: WM_QUIT is posted again until the thread ends (one posted before the thread
    /// had its message queue would be lost), for at most [`STOP_WAIT`].
    fn stop(&self) {
        let handle = lock(&self.thread).take();
        self.shared.running.store(false, Ordering::SeqCst);
        let Some(handle) = handle else { return };
        let slice = Duration::from_millis(50);
        let mut waited = Duration::ZERO;
        while handle.is_alive() && waited < STOP_WAIT {
            post_quit(self.shared.thread_id.load(Ordering::SeqCst));
            if handle.wait(slice) {
                break;
            }
            waited += slice;
        }
        if handle.is_alive() {
            log::warn!(target: "system", "{} did not stop", handle.name());
        }
        self.shared.registered.store(false, Ordering::SeqCst);
    }

    fn listening(&self) -> bool {
        let thread = lock(&self.thread);
        self.listening_now(&thread)
    }

    fn hooks_enabled(&self) -> bool {
        self.hooks
    }

    fn notify_error(&self) -> String {
        lock(&self.shared.notify_error).clone()
    }

    fn arm_timer(&self, delay_s: f64) -> bool {
        self.arm(RETRY_TIMER_ID, WM_ARM_RETRY, delay_s)
    }

    fn arm_poll_timer(&self, delay_s: f64) -> bool {
        self.arm(POLL_TIMER_ID, WM_ARM_POLL, delay_s)
    }

    /// Hears game controller reports (on) or stops (off), only to name the last input before
    /// a wake. Any thread: from another thread it posts to the listener, which registers.
    fn watch_controllers(&self, on: bool) -> bool {
        let Some(hwnd) = self.shared.hwnd() else {
            return false;
        };
        if self.shared.on_listener_thread() {
            set_controllers(&self.shared, on);
            return true;
        }
        // SAFETY: posting to a window that may be gone only makes the call fail.
        unsafe {
            PostMessageW(
                Some(hwnd),
                WM_WATCH_CONTROLLERS,
                WPARAM(usize::from(on)),
                LPARAM(0),
            )
        }
        .is_ok()
    }
}

impl RawListener {
    fn listening_now(&self, thread: &Option<ThreadHandle>) -> bool {
        self.shared.running.load(Ordering::SeqCst)
            && self.shared.registered.load(Ordering::SeqCst)
            && thread.as_ref().is_some_and(ThreadHandle::is_alive)
    }
}
