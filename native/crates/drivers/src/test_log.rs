// SPDX-License-Identifier: GPL-3.0-only

//! One log capture for every test in this crate (ERR-G4). `log::set_logger` works once per
//! process, so each test module must share this one.

use std::sync::Mutex;

struct Capture;

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        LINES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(format!("{}: {}", record.level(), record.args()));
    }
    fn flush(&self) {}
}

/// Keeps every logged line (tests share them: look for your own text).
pub(crate) fn capture_logs() {
    let _ = log::set_logger(&Capture);
    log::set_max_level(log::LevelFilter::Trace);
}

/// Every line logged so far, as `LEVEL: text`.
pub(crate) fn lines() -> Vec<String> {
    LINES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
