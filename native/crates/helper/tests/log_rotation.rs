// SPDX-License-Identifier: GPL-3.0-only

//! The helper's log rotates while it is written, at the size and number of older copies set
//! on Options › Logs, read from the program's settings file (01 S249). Fails on the old code:
//! `setup_log` took no settings file and device_helper.log was only ever appended to.
//! This file is its own test process: the logger is installed once.

#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::temp_dir;
use gremlin_core::log_file::{copies, numbered};
use gremlin_helper::cli::setup_log;

#[test]
fn the_log_rotates_at_the_settings_files_size_and_copies() {
    let dir = temp_dir("log-rotation");
    let settings = dir.join("configuration.json");
    let entry = |value: &str| serde_json::json!({"data_type": "int", "expose": true, "properties": {}, "value": value});
    let file = serde_json::json!({"global": {"logs": {
        "max-mb": entry("1"),
        "copies": entry("2"),
    }}});
    std::fs::write(&settings, file.to_string()).unwrap();
    let path = dir.join("logs").join("device_helper.log");
    assert!(setup_log(&path, &settings));
    let text = "y".repeat(1000);
    // About 2.3 MB at 1 MB a log.
    for _ in 0..2200 {
        log::info!("{text}");
    }
    log::logger().flush();
    assert_eq!(copies(&path), [numbered(&path, 1), numbered(&path, 2)]);
    for file in [path.clone(), numbered(&path, 1), numbered(&path, 2)] {
        assert!(std::fs::metadata(&file).unwrap().len() <= 1024 * 1024);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
