// SPDX-License-Identifier: GPL-3.0-only

//! The Add window's Listening text over a fake OSC file owner. Expected texts are the
//! Python ones (`test_osc_settings_info.py`, `OscSettingsInfo.summary`).

use gremlin_core::osc_files::OscError;
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::*;
use crate::backends::osc_support::FakeOscFiles;
use crate::osc_monitor_window::summary;

fn backend(files: &Arc<FakeOscFiles>) -> RustOscInfoBackend {
    RustOscInfoBackend::new(files.clone())
}

fn doc(value: Value) -> Doc {
    value.as_object().cloned().unwrap_or_default()
}

#[test]
fn the_default_file_reads_as_the_default_summary() {
    let files = FakeOscFiles::new();
    let settings = backend(&files).settings();
    assert_eq!(settings.port, "8001");
    assert!(settings.enabled && settings.output_enabled);
    assert_eq!(settings.targets, vec!["Default 127.0.0.1:8000".to_owned()]);
    assert_eq!(
        summary(&settings),
        "OSC enabled: Yes\nInput host: All addresses on this PC\nInput port: 8001\n\
         OSC output: On\nTargets: Default 127.0.0.1:8000\n\n\
         Send the OSC packet to the input host and port."
    );
}

#[test]
fn an_edited_target_and_every_target_are_listed() {
    let files = FakeOscFiles::new();
    *lock(&files.targets) = vec![
        doc(json!({"id": "a", "name": "Default", "host": "192.168.1.30", "port": 9000})),
        doc(json!({"id": "b", "name": "Companion", "host": "127.0.0.1", "port": 12321})),
    ];
    let text = summary(&backend(&files).settings());
    assert!(
        text.contains("Targets: Default 192.168.1.30:9000, Companion 127.0.0.1:12321"),
        "{text}"
    );
    assert!(!text.contains("127.0.0.1:8000"));
}

#[test]
fn output_off_and_no_targets() {
    let files = FakeOscFiles::new();
    lock(&files.server).insert("output_enabled".into(), json!(false));
    lock(&files.targets).clear();
    let text = summary(&backend(&files).settings());
    assert!(text.contains("OSC output: Off"), "{text}");
    assert!(text.contains("Targets: none"), "{text}");
}

#[test]
fn a_host_shows_stripped_and_python_text_rules_apply_to_the_port() {
    let files = FakeOscFiles::new();
    {
        let mut server = lock(&files.server);
        server.insert("host".into(), json!("  192.168.1.5 "));
        server.insert("port".into(), json!(8001.0));
        server.insert("enabled".into(), json!(0));
    }
    let settings = backend(&files).settings();
    assert_eq!(settings.host, "  192.168.1.5 ");
    assert_eq!(settings.port, "8001.0", "str(float)");
    assert!(!settings.enabled, "bool(0)");
    assert!(summary(&settings).contains("Input host: 192.168.1.5\n"));
    lock(&files.server).remove("port");
    assert_eq!(backend(&files).settings().port, "None");
}

#[test]
fn a_file_that_cannot_be_read_reads_as_nothing() {
    let files = FakeOscFiles::new();
    *lock(&files.fail) = Some(OscError::Hook("path failed".into()));
    let settings = backend(&files).settings();
    assert_eq!(settings, Settings::from_json("{}"));
    assert_eq!(settings.port, "None");
    assert!(settings.targets.is_empty());
}

#[test]
fn a_target_missing_a_key_is_the_python_key_error() {
    let files = FakeOscFiles::new();
    *lock(&files.targets) = vec![doc(json!({"name": "x", "host": "h"}))];
    assert_eq!(backend(&files).settings(), Settings::from_json("{}"));
}
