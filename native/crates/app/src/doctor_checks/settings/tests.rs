// SPDX-License-Identifier: GPL-3.0-only

//! Doctor, settings (01 S237). New with the module; the tests do not compile on today's code
//! (`doctor_checks` does not exist there).

use std::path::PathBuf;

use serde_json::{json, Map};

use super::*;
use gremlin_core::config::PropertyType;

const BOTH: Scope = Scope {
    profile: true,
    settings: true,
};
const NO_SETTINGS: Scope = Scope {
    profile: true,
    settings: false,
};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-doctor-settings-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn entry(value: Value, default: Option<Value>, props: serde_json::Value) -> Entry {
    let properties: Map<String, serde_json::Value> = props.as_object().cloned().unwrap_or_default();
    Entry {
        value,
        data_type: PropertyType::Int,
        description: String::new(),
        properties,
        expose: true,
        registered: true,
        default,
    }
}

fn key(name: &str) -> Key {
    ("global".to_owned(), "general".to_owned(), name.to_owned())
}

#[test]
fn a_settings_file_that_is_read_only_is_a_settings_problem() {
    let dir = temp_dir("readonly");
    let file = dir.join("configuration.json");
    std::fs::write(&file, b"{}").unwrap();
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();

    let line = write_line(&file);
    assert_eq!(line.result, Outcome::Problem);
    assert!(line.detail.contains("read-only"), "{}", line.detail);
    assert_eq!(line.area, "settings");

    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    #[allow(
        clippy::permissions_set_readonly_false,
        reason = "undoing the test's own change"
    )]
    permissions.set_readonly(false);
    std::fs::set_permissions(&file, permissions).unwrap();
}

#[test]
fn a_settings_file_in_a_missing_folder_is_a_settings_problem() {
    let file = temp_dir("missing").join("gone").join("configuration.json");
    assert_eq!(write_line(&file).result, Outcome::Problem);
}

#[test]
fn a_writable_settings_file_is_ok() {
    let dir = temp_dir("fine");
    let file = dir.join("configuration.json");
    std::fs::write(&file, b"{}").unwrap();
    assert_eq!(write_line(&file).result, Outcome::Ok);
    // No file yet: the folder is enough.
    assert_eq!(write_line(&dir.join("new.json")).result, Outcome::Ok);
}

#[test]
fn a_number_outside_its_limits_is_found() {
    let entries = vec![
        (
            key("a"),
            entry(Value::Int(150), None, json!({"min": 0, "max": 100})),
        ),
        (
            key("b"),
            entry(Value::Int(50), None, json!({"min": 0, "max": 100})),
        ),
        (
            key("c"),
            entry(Value::Float(0.1), None, json!({"min": 0.5})),
        ),
        (
            key("d"),
            entry(Value::Text("x".into()), None, json!({"min": 0})),
        ),
    ];
    let found = out_of_range(&entries);
    assert_eq!(found.len(), 2);
    assert!(found[0].starts_with("global/general/a is 150"));
    assert!(found[1].starts_with("global/general/c is 0.1"));
}

#[test]
fn only_registered_settings_off_their_default_are_listed_by_name() {
    let mut unregistered = entry(Value::Int(9), Some(Value::Int(1)), json!({}));
    unregistered.registered = false;
    let entries = vec![
        (
            key("same"),
            entry(Value::Int(1), Some(Value::Int(1)), json!({})),
        ),
        (
            key("changed"),
            entry(Value::Int(2), Some(Value::Int(1)), json!({})),
        ),
        (key("nodefault"), entry(Value::Int(2), None, json!({}))),
        (key("old"), unregistered),
        (
            (
                "global".to_owned(),
                "internal".to_owned(),
                "settings-version".to_owned(),
            ),
            entry(Value::Int(3), Some(Value::Int(1)), json!({})),
        ),
    ];
    assert_eq!(
        not_default(&entries),
        vec!["global/general/changed".to_owned()]
    );
}

#[test]
fn the_defaults_line_names_settings_only_when_the_settings_part_is_ticked() {
    let entries = vec![
        (
            key("one"),
            entry(Value::Int(2), Some(Value::Int(1)), json!({})),
        ),
        (
            key("two"),
            entry(Value::Int(3), Some(Value::Int(1)), json!({})),
        ),
    ];
    let full = defaults_line(&entries, &BOTH);
    assert!(
        full.detail.contains("global/general/one"),
        "{}",
        full.detail
    );
    assert!(full
        .detail
        .starts_with("2 settings are not at their defaults"));
    let counted = defaults_line(&entries, &NO_SETTINGS);
    assert_eq!(
        counted.detail,
        "settings: 2 not at their defaults, not included"
    );
    assert!(!counted.detail.contains("global/general"));
}

#[test]
fn the_range_line_hides_values_when_the_settings_part_is_off() {
    let entries = vec![(key("a"), entry(Value::Int(150), None, json!({"max": 100})))];
    assert_eq!(range_line(&entries, &BOTH).result, Outcome::Warning);
    assert!(range_line(&entries, &BOTH).detail.contains("150"));
    let counted = range_line(&entries, &NO_SETTINGS);
    assert_eq!(counted.result, Outcome::Warning);
    assert_eq!(counted.detail, "settings: 1 out of range, not included");
    assert_eq!(range_line(&[], &BOTH).result, Outcome::Ok);
}

#[test]
fn the_registered_checks_read_the_installed_settings_owner() {
    use gremlin_core::clock::VirtualClock;
    let dir = temp_dir("owner");
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    install(config);
    let all = checks();
    assert_eq!(all.len(), 3);
    assert!(all.iter().all(|c| c.page == "01" && c.area == "settings"));
    let write = all
        .iter()
        .find(|c| c.name == "settings-write-back")
        .unwrap();
    assert_eq!((write.run)(&BOTH)[0].result, Outcome::Ok);
}
