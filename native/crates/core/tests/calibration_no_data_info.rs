// SPDX-License-Identifier: GPL-3.0-only

//! Spec 02 S38: an axis with no calibration data uses the default centred curve and logs
//! "No calibration data for <device> - Axis <n>" once per axis at Info (the old program
//! `event_handler._apply_calibration` with `log_once`). One process logger for this file.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::modules::Calibrations;

struct Lines(Mutex<Vec<(log::Level, String)>>);

static LINES: Lines = Lines(Mutex::new(Vec::new()));

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        self.0
            .lock()
            .unwrap()
            .push((record.level(), record.args().to_string()));
    }

    fn flush(&self) {}
}

// Old code: no line is written at all, so the first assert on the line count fails.
#[test]
fn no_calibration_data_is_logged_once_per_axis_at_info() {
    log::set_logger(&LINES).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let curves = Calibrations::default();
    let guid = "{AAAA0000-0000-0000-0000-000000000001}";
    assert_eq!(curves.apply(guid, 3, 32767), 1.0);
    assert_eq!(curves.apply(guid, 3, -32768), -1.0);
    assert_eq!(curves.apply(guid, 3, 0), 0.0);
    assert_eq!(curves.apply(guid, 4, 0), 0.0);
    let lines = LINES.0.lock().unwrap().clone();
    assert_eq!(
        lines,
        vec![
            (
                log::Level::Info,
                format!("No calibration data for {guid} - Axis 3")
            ),
            (
                log::Level::Info,
                format!("No calibration data for {guid} - Axis 4")
            ),
        ]
    );
}
