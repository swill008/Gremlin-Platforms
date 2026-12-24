// SPDX-License-Identifier: GPL-3.0-only

//! The helper's log rotates while it is written, at the size and number of older copies set
//! on Options › Logs, read from the program's settings file (01 S249). The size is 2 MB, not the
//! default 1 MB, so a reader that ignored `max-mb` fails. Fails on the old code: `setup_log`
//! took no settings file and device_helper.log was only ever appended to.
//! This file is its own test process: the logger is installed once.

#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use std::path::Path;

use common::temp_dir;
use gremlin_core::log_file::{copies, numbered};
use gremlin_helper::cli::setup_log;

const MB: u64 = 1024 * 1024;

fn size(file: &Path) -> u64 {
    std::fs::metadata(file).map_or(0, |m| m.len())
}

#[test]
fn the_log_rotates_at_the_settings_files_size_and_copies() {
    let dir = temp_dir("log-rotation");
    let settings = dir.join("configuration.json");
    let entry = |value: &str| serde_json::json!({"data_type": "int", "expose": true, "properties": {}, "value": value});
    let file = serde_json::json!({"global": {"logs": {
        "max-mb": entry("2"),
        "copies": entry("2"),
    }}});
    std::fs::write(&settings, file.to_string()).unwrap();
    let path = dir.join("logs").join("device_helper.log");
    assert!(setup_log(&path, &settings));
    // Each line is about 1030 bytes: about 2036 lines fill 2 MB.
    let text = "y".repeat(1000);
    // About 1.5 MB: past the default 1 MB and still one file.
    for _ in 0..1500 {
        log::info!("{text}");
    }
    log::logger().flush();
    assert!(copies(&path).is_empty(), "rotated before 2 MB");
    assert!(size(&path) > MB, "{} bytes", size(&path));
    // About 5.4 MB in all at 2 MB a log: two rotations, two older copies kept.
    for _ in 1500..5200 {
        log::info!("{text}");
    }
    log::logger().flush();
    let older = [numbered(&path, 1), numbered(&path, 2)];
    assert_eq!(copies(&path), older);
    assert!(size(&path) <= 2 * MB, "{} bytes", size(&path));
    for copy in &older {
        let len = size(copy);
        assert!(
            len > MB && len <= 2 * MB,
            "{} is {len} bytes",
            copy.display()
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
