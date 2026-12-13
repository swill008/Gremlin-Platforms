// SPDX-License-Identifier: GPL-3.0-only

//! Tests of [`RustWhatsNewBackend`] against `test/golden_files/whats_new_backend.json` (made
//! by the Python program, `make_whats_new_backend.py`, from `rust_install.new_whats_new_model`).
//! Each case's "show" (the switch **Show What's New after an update**, `null` when it is not
//! registered) and "banner_last_run" (what the banner is decided from), and the two last cases,
//! were added by hand for 01 S204 (D-WN-CHANGELOG): Python has no such switch.

use std::sync::Mutex;

use gremlin_core::config::{PropertyType, Value};
use gremlin_core::sync::lock;
use serde_json::Value as Json;

use super::*;
use crate::backends::test_support::FakeConfig;

fn golden() -> Json {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/whats_new_backend.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

#[derive(Default)]
struct Lines(Mutex<Vec<String>>);

impl StartLog for Lines {
    fn exception(&self, text: &str) {
        lock(&self.0).push(text.to_owned());
    }
}

#[test]
fn the_model_is_made_with_what_python_made_it_with() {
    let g = golden();
    let current = g["current"].as_str().unwrap();
    for case in g["cases"].as_array().unwrap() {
        let setting = case["setting"].as_str().unwrap();
        let mut entries = Vec::new();
        if setting != "never registered" {
            entries.push((
                ("global", "internal", "last-run-version"),
                PropertyType::String,
                Value::Text(setting.to_owned()),
            ));
        }
        if let Some(show) = case["show"].as_bool() {
            entries.push((
                ("global", "general", "show-whats-new-after-update"),
                PropertyType::Bool,
                Value::Bool(show),
            ));
        }
        let config = FakeConfig::with(&entries);
        let log = Arc::new(Lines::default());
        let backend =
            RustWhatsNewBackend::new(config, current, PathBuf::from("notes"), log.clone());
        let start = backend.start();
        let want = case["args"].as_array().unwrap();
        assert_eq!(start.current, want[0].as_str().unwrap(), "{setting}");
        assert_eq!(start.last_run, want[1].as_str().unwrap(), "{setting}");
        assert_eq!(start.notes_dir, PathBuf::from("notes"));
        let banner = case["banner_last_run"].as_str().unwrap();
        assert_eq!(
            start.banner_last_run(),
            banner,
            "{setting} {}",
            case["show"]
        );
        assert_eq!(start.show_after_update, case["show"] != false, "{setting}");
        // The lines of Python's own settings read are the settings owner's; this screen's line
        // is the one that starts with its name.
        let ours: Vec<String> = case["log"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l[1].as_str().unwrap().to_owned())
            .filter(|l| l.starts_with("What's New"))
            .collect();
        assert_eq!(*lock(&log.0), ours, "{setting}");
    }
}

/// 01 S204, S121: with the switch off there is no banner after an update, though the version
/// that ran last is still read (the Update model records the running one either way).
#[test]
fn the_switch_off_means_no_banner() {
    let config = FakeConfig::with(&[
        (
            ("global", "internal", "last-run-version"),
            PropertyType::String,
            Value::Text("1.0.38".to_owned()),
        ),
        (
            ("global", "general", "show-whats-new-after-update"),
            PropertyType::Bool,
            Value::Bool(false),
        ),
    ]);
    let log = Arc::new(Lines::default());
    let start = RustWhatsNewBackend::new(config, "1.1.3", PathBuf::from("notes"), log).start();
    assert!(!start.show_after_update);
    assert_eq!(start.last_run, "1.0.38");
    assert_eq!(start.banner_last_run(), "");
    let notes = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../release-notes"
    ));
    let state = crate::whats_new::WhatsNew::new(&notes, &start.current, start.banner_last_run());
    assert!(!state.banner_shown());
}
