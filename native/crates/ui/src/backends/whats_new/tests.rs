// SPDX-License-Identifier: GPL-3.0-only

//! Tests of [`RustWhatsNewBackend`] against `test/golden_files/whats_new_backend.json` (made
//! by today's Python, `make_whats_new_backend.py`, from `rust_install.new_whats_new_model`).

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
        let config = if setting == "never registered" {
            FakeConfig::with(&[])
        } else {
            FakeConfig::with(&[(
                ("global", "internal", "last-run-version"),
                PropertyType::String,
                Value::Text(setting.to_owned()),
            )])
        };
        let log = Arc::new(Lines::default());
        let backend =
            RustWhatsNewBackend::new(config, current, PathBuf::from("notes"), log.clone());
        let start = backend.start();
        let want = case["args"].as_array().unwrap();
        assert_eq!(start.current, want[0].as_str().unwrap(), "{setting}");
        assert_eq!(start.last_run, want[1].as_str().unwrap(), "{setting}");
        assert_eq!(start.notes_dir, PathBuf::from("notes"));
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
