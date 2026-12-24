// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Arc;

use serde_json::{json, Value as Json};

use super::*;
use crate::clock::VirtualClock;

fn golden() -> Vec<Json> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/settings_registry_expected.json"
    );
    let text = std::fs::read_to_string(path).expect("settings_registry_expected.json");
    let Json::Array(rows) = serde_json::from_str(&text).expect("golden is JSON") else {
        panic!("golden is not a list");
    };
    rows
}

fn config() -> Config {
    // A virtual clock never fires the deferred save, so nothing is written.
    Config::open(
        std::env::temp_dir().join("gremlin-settings-registry-never-written.json"),
        Arc::new(VirtualClock::starting_now()),
    )
}

/// The default as the golden writes it (folder tokens left in).
fn default_json(spec: &Spec) -> Json {
    match spec.default {
        Def::Bool(b) => json!(b),
        Def::Int(i) => json!(i),
        Def::Float(f) => json!(f),
        Def::Text(t) | Def::Path(t) => json!(t),
        Def::Json(j) => serde_json::from_str(j).expect("default JSON"),
    }
}

fn properties_json(spec: &Spec) -> Json {
    if spec.properties.is_empty() {
        json!({})
    } else {
        serde_json::from_str(spec.properties).expect("properties JSON")
    }
}

#[test]
fn table_equals_python_golden() {
    let golden = golden();
    assert_eq!(SPECS.len(), golden.len(), "number of settings");
    for (spec, row) in SPECS.iter().zip(&golden) {
        let key = format!("{}/{}/{}", spec.section, spec.group, spec.name);
        assert_eq!(json!(spec.section), row["section"], "{key}");
        assert_eq!(json!(spec.group), row["group"], "{key}");
        assert_eq!(json!(spec.name), row["name"], "{key}");
        assert_eq!(json!(spec.kind.name()), row["type"], "{key} type");
        assert_eq!(default_json(spec), row["default"], "{key} default");
        assert_eq!(json!(spec.description), row["description"], "{key} text");
        assert_eq!(properties_json(spec), row["properties"], "{key} properties");
        assert_eq!(json!(spec.expose), row["expose"], "{key} expose");
    }
}

#[test]
fn every_key_is_registered_once() {
    let mut seen = std::collections::HashSet::new();
    for spec in SPECS {
        assert!(
            seen.insert((spec.section, spec.group, spec.name)),
            "{}/{}/{} twice",
            spec.section,
            spec.group,
            spec.name
        );
    }
}

#[test]
fn register_all_registers_every_setting_with_its_type_default_and_text() {
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\profile\\Gremlin Platforms").expect("registers");
    for spec in SPECS {
        let (s, g, n) = (spec.section, spec.group, spec.name);
        assert!(cfg.exists(s, g, n), "{s}/{g}/{n} missing");
        assert_eq!(cfg.data_type(s, g, n).unwrap(), spec.kind, "{s}/{g}/{n}");
        assert_eq!(cfg.description(s, g, n).unwrap(), spec.description);
        assert_eq!(cfg.expose(s, g, n).unwrap(), spec.expose);
        assert_eq!(
            cfg.value(s, g, n).unwrap(),
            spec.default_value("D:\\data", "C:\\profile\\Gremlin Platforms"),
            "{s}/{g}/{n} value"
        );
    }
}

#[test]
fn folders_follow_the_data_and_profile_folders() {
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\profile\\Gremlin Platforms").expect("registers");
    let path = |name: &str| match cfg.value("global", "files", name).unwrap() {
        Value::Path(p) => p,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(path("data-folder"), "C:\\profile\\Gremlin Platforms");
    assert_eq!(path("modules-folder"), "D:\\data\\modules");
    assert_eq!(path("device-library-folder"), "D:\\data\\device library");
    let props = cfg.properties("global", "files", "logs-folder").unwrap();
    assert_eq!(props["default_path"], json!("D:\\data\\logs"));
    assert_eq!(props["is_folder"], json!(true));
}

#[test]
fn registering_twice_changes_nothing() {
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\p").expect("first");
    let first = cfg.snapshot();
    register_with(&cfg, "D:\\data", "C:\\p").expect("second");
    assert_eq!(cfg.snapshot(), first);
    assert_eq!(cfg.count(), SPECS.len());
}

#[test]
fn a_saved_value_survives_registering() {
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\p").expect("first");
    cfg.set("ui", "general", "ui-scale", Value::Int(150))
        .expect("set");
    register_with(&cfg, "D:\\data", "C:\\p").expect("again");
    assert_eq!(
        cfg.value("ui", "general", "ui-scale").unwrap(),
        Value::Int(150)
    );
}

#[test]
fn group_lists_one_groups_settings_in_table_order() {
    let names: Vec<&str> = group("global", "screen-saver-mode")
        .map(|s| s.name)
        .collect();
    assert_eq!(names.first(), Some(&"enabled"));
    assert_eq!(names.len(), 12);
    assert!(group("nope", "nothing").next().is_none());
}

#[test]
fn exposed_settings_are_listed_by_the_config() {
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\p").expect("registers");
    assert!(cfg.sections(true).contains(&"ui".to_owned()));
    assert!(cfg
        .entries("global", "general", true)
        .contains(&"minimize-to-tray".to_owned()));
    assert!(!cfg
        .entries("global", "general", true)
        .contains(&"log-level".to_owned()));
}

#[test]
fn show_whats_new_after_an_update_is_an_exposed_switch_that_is_on_by_default() {
    // 01 S204 (D-WN-CHANGELOG): the switch under Check for updates; on for new settings.
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\p").expect("registers");
    assert!(cfg
        .entries("global", "general", true)
        .contains(&"show-whats-new-after-update".to_owned()));
    assert_eq!(
        cfg.value("global", "general", "show-whats-new-after-update")
            .unwrap(),
        Value::Bool(true)
    );
}

#[test]
fn find_filters_pool_option_is_off_by_default() {
    // D-07-FIND-POOL-FILTER (07 S163): Device Map Options > Editing has the checkbox that makes
    // Press to find filter the pool; off by default, so the pool keeps its filter text.
    let cfg = config();
    register_with(&cfg, "D:\\data", "C:\\p").expect("registers");
    let name = "07-find-filters-pool";
    assert!(cfg
        .entries("device-mapping-editor", "editing", true)
        .contains(&name.to_owned()));
    let spec = group("device-mapping-editor", "editing")
        .find(|s| s.name == name)
        .expect("the table has the setting");
    assert!(matches!(spec.default, Def::Bool(false)), "off by default");
}

/// 09 S193 (D-VOICE-SETTINGS 9a): the old voice setting is gone with no migration, and Voice
/// Settings' five keys are registered with the contract's defaults and limits (section 4).
/// Fails on the old code: `action/text-to-speech/voice` was registered and no `voice/*` key.
#[test]
fn voice_settings_replace_the_old_voice_key() {
    let find = |section: &str, group: &str, name: &str| {
        SPECS
            .iter()
            .find(|s| s.section == section && s.group == group && s.name == name)
    };
    assert!(find("action", "text-to-speech", "voice").is_none());
    let engine = find("voice", "general", "engine").expect("engine");
    assert!(matches!(engine.default, Def::Text("windows")));
    assert_eq!(
        engine.properties,
        "{\"valid_options\": [\"windows\", \"piper\", \"kokoro\", \"edge\"]}"
    );
    assert!(matches!(
        find("voice", "general", "voice").expect("voice").default,
        Def::Text("")
    ));
    let speed = find("voice", "general", "speed").expect("speed");
    assert!(matches!(speed.default, Def::Float(f) if f == 1.0));
    assert_eq!(speed.properties, "{\"min\": 0.5, \"max\": 2.0}");
    let volume = find("voice", "general", "volume").expect("volume");
    assert!(matches!(volume.default, Def::Int(100)));
    let confirmed = find("voice", "general", "online-confirmed").expect("confirmed");
    assert!(matches!(confirmed.default, Def::Bool(false)));
    assert!(
        !confirmed.expose,
        "the one-time confirm is never shown as a row"
    );
}

/// Gripe 89: a new History folder is used only after a restart, and the row says so. Fails on
/// the old text, which ended after the sentence about the old folder.
#[test]
fn the_history_folder_row_says_it_takes_effect_on_the_next_start() {
    let spec = SPECS
        .iter()
        .find(|s| (s.section, s.group, s.name) == ("global", "files", "history-folder"))
        .expect("the History folder setting");
    assert!(spec
        .description
        .ends_with("Takes effect on the next start."));
}

/// Options › Logs (01 S248): the four log settings are registered with the numbers the one
/// owner of log rotation holds (`log_file::limits`), and the trace's own size key is gone (the
/// trace size is `global/logs/trace-max-mb`). Fails on the old code: there was no `logs` group
/// and the trace kept `debug/trace/max-mb`.
#[test]
fn the_logs_settings_are_the_log_rotation_owners_numbers() {
    use crate::log_file::limits::{GROUP, SECTION, SETTINGS};
    let listed: Vec<&Spec> = group(SECTION, GROUP).collect();
    assert_eq!(listed.len(), SETTINGS.len());
    for (spec, setting) in listed.iter().zip(SETTINGS) {
        assert_eq!(spec.name, setting.name);
        assert_eq!(spec.kind, PropertyType::Int, "{}", spec.name);
        assert_eq!(default_json(spec), json!(setting.default), "{}", spec.name);
        assert_eq!(
            properties_json(spec),
            json!({"min": setting.low, "max": setting.high}),
            "{}",
            spec.name
        );
        assert!(spec.expose, "{} is an Options row", spec.name);
    }
    assert!(!SPECS
        .iter()
        .any(|s| (s.section, s.group, s.name) == ("debug", "trace", "max-mb")));
    // A saved value in range is read.
    let config = config();
    register_with(&config, "D", "P").expect("registered");
    config
        .set(SECTION, GROUP, "copies", Value::Int(3))
        .expect("set");
    let limits = crate::log_file::Limits::from_config(&config);
    assert_eq!((limits.max_bytes, limits.copies), (1024 * 1024, 3));
}

/// Options › Logs (01 S248): a saved Logs value outside its range is never used. Each of the
/// four is set out of range in the program's settings, and the readers give the defaults (1 MB
/// and one older copy; crash dumps 5; trace 5 MB), not a clamped value. Fails if `pick` clamps
/// instead of defaulting (for example `copies` 99 would read as 10).
#[test]
fn a_saved_value_out_of_range_reads_as_the_default() {
    use crate::log_file::limits::{crash_dumps_kept, CRASH_DUMPS, GROUP, SECTION, TRACE_MAX_MB};
    let config = config();
    register_with(&config, "D", "P").expect("registered");
    for (name, value) in [
        ("copies", 99),
        ("max-mb", 0),
        ("trace-max-mb", 5000),
        ("crash-dumps", 0),
    ] {
        config
            .set(SECTION, GROUP, name, Value::Int(value))
            .expect("set");
    }
    let limits = crate::log_file::Limits::from_config(&config);
    assert_eq!((limits.max_bytes, limits.copies), (1024 * 1024, 1));
    assert_eq!(crash_dumps_kept(&config), 5);
    assert_eq!(TRACE_MAX_MB.read(&config), 5);
    assert_eq!(CRASH_DUMPS.read(&config), 5);
}
