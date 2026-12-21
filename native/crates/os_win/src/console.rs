// SPDX-License-Identifier: GPL-3.0-only

//! Ctrl-C for a console program (`SetConsoleCtrlHandler`). The handler only
//! sets a flag; the program checks [`CtrlC::is_pressed`]
//! between its own bounded waits. The twin of Python's `KeyboardInterrupt`
//! in `gremlin_ctl/cli.py`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
#[cfg(test)]
use std::sync::{Condvar, Mutex, MutexGuard};
#[cfg(test)]
use std::time::Duration;

use windows::core::BOOL;
use windows::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_C_EVENT};

static PRESSED: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
static WAKE: Condvar = Condvar::new();
#[cfg(test)]
static WAKE_LOCK: Mutex<()> = Mutex::new(());
static INSTALLED: OnceLock<Result<(), String>> = OnceLock::new();

#[cfg(test)]
fn lock() -> MutexGuard<'static, ()> {
    WAKE_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Runs on a thread Windows makes: no work beyond the flag.
unsafe extern "system" fn handler(kind: u32) -> BOOL {
    if kind == CTRL_C_EVENT {
        PRESSED.store(true, Ordering::SeqCst);
        BOOL(1) // handled: the process does not end
    } else {
        BOOL(0) // Ctrl-Break, close, logoff: the default
    }
}

/// The process-wide Ctrl-C flag. Cheap to copy; all copies share the flag.
#[derive(Clone, Copy, Debug)]
pub struct CtrlC;

impl CtrlC {
    /// Installs the console handler (once per process; later calls reuse it).
    pub fn install() -> Result<Self, String> {
        INSTALLED
            .get_or_init(|| {
                // SAFETY: `handler` is a valid `extern "system"` routine that only
                // touches statics, and stays loaded for the life of the process.
                unsafe { SetConsoleCtrlHandler(Some(handler), true) }
                    .map_err(|e| format!("SetConsoleCtrlHandler: {e}"))
            })
            .clone()
            .map(|()| Self)
    }

    /// True once Ctrl-C was pressed (until [`CtrlC::clear`]).
    pub fn is_pressed(self) -> bool {
        PRESSED.load(Ordering::SeqCst)
    }

    pub fn clear(self) {
        PRESSED.store(false, Ordering::SeqCst);
    }

    /// Waits up to `timeout` for a press; true if pressed. Always bounded.
    #[cfg(test)]
    pub fn wait_pressed(self, timeout: Duration) -> bool {
        // Short slices up to the timeout: a wake can come early (spurious)
        // or be missed (the handler doesn't take the lock), so the flag is
        // checked again after each slice.
        const SLICE: Duration = Duration::from_millis(20);
        let mut left = timeout;
        let mut guard = lock();
        loop {
            if self.is_pressed() {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            let slice = left.min(SLICE);
            left -= slice;
            guard = WAKE
                .wait_timeout(guard, slice)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }

    /// Test hook: acts as if Ctrl-C was pressed, without a console event.
    #[cfg(test)]
    pub fn inject_press(self) {
        PRESSED.store(true, Ordering::SeqCst);
        WAKE.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as TestMutex;

    // The flag is process-wide: tests that touch it run one at a time.
    static ONE_AT_A_TIME: TestMutex<()> = TestMutex::new(());

    #[test]
    fn a_press_sets_the_flag_until_cleared() {
        let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let c = CtrlC;
        c.clear();
        assert!(!c.is_pressed());
        c.inject_press();
        assert!(c.is_pressed());
        c.clear();
        assert!(!c.is_pressed());
    }

    #[test]
    fn wait_times_out_without_a_press_and_returns_at_once_with_one() {
        let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let c = CtrlC;
        c.clear();
        assert!(!c.wait_pressed(Duration::from_millis(30)));
        c.inject_press();
        assert!(c.wait_pressed(Duration::from_secs(30)));
        c.clear();
    }

    #[test]
    fn a_press_from_another_thread_wakes_the_wait() {
        let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let c = CtrlC;
        c.clear();
        let t = std::thread::spawn(move || {
            std::thread::park_timeout(Duration::from_millis(20));
            c.inject_press();
        });
        assert!(c.wait_pressed(Duration::from_secs(10)));
        t.join().unwrap();
        c.clear();
    }

    #[test]
    fn the_handler_takes_ctrl_c_only() {
        let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        CtrlC.clear();
        // SAFETY: the handler only touches statics.
        assert!(!unsafe { handler(1) }.as_bool()); // CTRL_BREAK_EVENT
        assert!(!CtrlC.is_pressed());
        // SAFETY: as above.
        assert!(unsafe { handler(CTRL_C_EVENT) }.as_bool());
        assert!(CtrlC.is_pressed());
        CtrlC.clear();
    }

    #[test]
    fn install_works_twice() {
        assert!(CtrlC::install().is_ok());
        assert!(CtrlC::install().is_ok());
    }
}
