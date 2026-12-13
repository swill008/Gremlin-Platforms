// SPDX-License-Identifier: GPL-3.0-only

//! One capture of the process log for this crate's tests (`log::set_logger` works once per
//! process). Every line is kept as `"<LEVEL> <target>: <text>"`; a test uses its own unique
//! text and counts the lines that contain it.

use std::sync::{Mutex, Once};

static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Capture;

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        LOGGED.lock().unwrap().push(format!(
            "{} {}: {}",
            record.level(),
            record.target(),
            record.args()
        ));
    }
    fn flush(&self) {}
}

/// Starts recording every log line of the process (once).
pub fn capture_logs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = log::set_logger(&Capture);
        log::set_max_level(log::LevelFilter::Trace);
    });
}

/// Every line recorded so far.
pub fn logged() -> Vec<String> {
    LOGGED.lock().unwrap().clone()
}
