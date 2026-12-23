// SPDX-License-Identifier: GPL-3.0-only

//! The start environment's wiring (01 S238). Every test fails on the old code: the module did
//! not exist, so none of them compiles on it.

use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::start_records::read_starts;
use serde_json::json;

use super::*;

/// A fresh logs folder, removed when dropped.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        Self(std::env::temp_dir().join(format!("gremlin-env-wiring-{}-{n}", std::process::id())))
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn leaked_facts() -> &'static Facts {
    Box::leak(Box::default())
}

#[test]
fn the_drawing_method_names_what_was_set_and_defaults_the_rest() {
    assert_eq!(
        qt_drawing_text(None, None, None),
        "backend default, render loop default"
    );
    assert_eq!(
        qt_drawing_text(Some("d3d11"), Some("basic"), Some("software")),
        "backend d3d11, render loop basic, quick backend software"
    );
    assert_eq!(
        qt_drawing_text(Some(" "), Some("threaded"), Some("")),
        "backend default, render loop threaded"
    );
}

#[test]
fn wire_registers_the_section_and_writes_one_start_record_with_the_screens() {
    let dir = Dir::new();
    let facts = leaked_facts();
    facts.register(
        SCREENS,
        Arc::new(|| Ok(json!([{"name": "DISPLAY1", "width": 5120}]))),
    );
    wire(facts, &dir.0);
    assert!(facts.names().contains(&SECTION.to_owned()));
    let starts = read_starts(&dir.0);
    assert_eq!(starts.len(), 1);
    let environment = &starts[0].environment;
    assert_eq!(environment["screens"][0]["width"], json!(5120));
    assert!(environment["windows"]["build"]
        .as_str()
        .is_some_and(|b| !b.is_empty()));
    assert!(starts[0].time.ends_with('Z'), "{}", starts[0].time);
    // Another start adds a second record; the section reads the same shape on request.
    wire(leaked_facts(), &dir.0);
    assert_eq!(read_starts(&dir.0).len(), 2);
    let read = facts.read(Some(SECTION)).unwrap();
    assert!(read[SECTION].get("graphics").is_some());
}

// Fails on the old code: the screens' window titles went into the environment (01 S238).
#[test]
fn the_environment_keeps_each_screens_own_fields_not_the_window_titles() {
    let dir = Dir::new();
    let facts = leaked_facts();
    facts.register(
        SCREENS,
        Arc::new(|| Ok(json!([{"name": "DISPLAY1", "width": 5120, "windows": ["Secret title"]}]))),
    );
    wire(facts, &dir.0);
    let environment = &read_starts(&dir.0)[0].environment;
    assert_eq!(environment["screens"][0]["width"], json!(5120));
    assert!(environment["screens"][0].get("windows").is_none());
    let nested = without_windows(json!({"screens": [{"name": "A", "windows": ["x"]}]}));
    assert_eq!(nested, json!({"screens": [{"name": "A"}]}));
}

#[test]
fn without_a_screens_section_the_environment_still_reads_with_null_screens() {
    let facts = leaked_facts();
    register(facts);
    let read = facts.read(Some(SECTION)).unwrap();
    assert_eq!(read[SECTION]["screens"], Value::Null);
}
