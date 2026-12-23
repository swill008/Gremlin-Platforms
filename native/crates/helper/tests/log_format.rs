// SPDX-License-Identifier: GPL-3.0-only

//! The helper's log lines are the old program's default logging format, as
//! `gremlin_device_helper.setup_log` writes them: `%(asctime)s %(levelname)s %(message)s`
//! (`2026-12-11 13:09:00,123 WARNING text`), not the system log's padded format.
//! This file is its own test process: the logger is installed once.

#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::temp_dir;
use gremlin_helper::cli::setup_log;

#[test]
fn log_lines_have_pythons_default_format() {
    let dir = temp_dir("log-format");
    let path = dir.join("logs").join("device_helper.log");
    // No settings file: the first values.
    assert!(setup_log(&path, &dir.join("configuration.json")));
    log::info!("Started for process 7");
    log::warn!("Bad request: None");
    log::logger().flush();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    for (line, tail) in lines
        .iter()
        .zip([" INFO Started for process 7", " WARNING Bad request: None"])
    {
        // "YYYY-MM-DD HH:MM:SS,mmm" is 23 characters.
        let b = line.as_bytes();
        assert!(line.ends_with(tail), "{line}");
        assert_eq!(line.len(), 23 + tail.len(), "{line}");
        assert_eq!(
            (b[4], b[7], b[10], b[13], b[16], b[19]),
            (b'-', b'-', b' ', b':', b':', b',')
        );
    }
}
