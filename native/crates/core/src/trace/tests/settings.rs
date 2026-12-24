// SPDX-License-Identifier: GPL-3.0-only

//! The trace's settings: the old trace module's register_options, _load, _save and keep_on.

use super::*;

fn saved(config: &Config, name: &str) -> Setting {
    config.value("debug", "trace", name).unwrap()
}

fn text(config: &Config, name: &str) -> String {
    match saved(config, name) {
        Setting::Text(t) => t,
        other => panic!("{other:?}"),
    }
}

/// `register_options`: every trace setting, with its type, initial value and range.
#[test]
fn every_trace_setting_is_registered_as_python_does() {
    let (t, clock, dir) = make("opts");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    for (name, initial) in [
        ("ticks", "{}"),
        ("out-of-step", "[]"),
        ("hidhide", ""),
        ("screen-saver-mode", ""),
        ("osc", "[]"),
        ("window", ""),
        ("timing", ""),
        ("memory", "[]"),
        ("qt-categories", "[]"),
        ("rows", "[]"),
    ] {
        assert_eq!(
            config.data_type("debug", "trace", name).unwrap(),
            PropertyType::String
        );
        assert_eq!(
            saved(&config, name),
            Setting::Text(initial.into()),
            "{name}"
        );
        assert!(!config.expose("debug", "trace", name).unwrap());
    }
    assert!(
        !config.exists("debug", "trace", "max-mb"),
        "the size is an option of Logs now"
    );
    assert_eq!(saved(&config, "axis-rate"), Setting::Float(10.0));
    let props = config.properties("debug", "trace", "axis-rate").unwrap();
    assert_eq!(
        (props["min"].as_f64(), props["max"].as_f64()),
        (Some(0.1), Some(50.0))
    );
    assert_eq!(
        config.value("global", "trace", "keep-on").unwrap(),
        Setting::Bool(false)
    );
    assert_eq!(
        config.description("debug", "trace", "ticks").unwrap(),
        "Trace: selected controls per device."
    );
    assert_eq!(
        config.description("global", "trace", "keep-on").unwrap(),
        "Keep tracing on after a restart."
    );
}

/// Every change is saved as
/// `json.dumps(sort_keys=True)` text, and a fresh start reads it back.
#[test]
fn ticks_persist_in_config() {
    let (t, clock, dir) = make("persist");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    let other: DeviceKey = 0xa7c3_e91b_4d2f_4e18_9b06_2f8c_1d5a_6e70;
    t.set_tick(DEV, Kind::Axis, 3, true);
    t.set_device(other, true);
    t.set_oos(DEV, true);
    t.set_hidhide(true);
    t.set_screen_saver(true);
    t.set_window(true);
    t.set_timing(true);
    t.set_osc(OscArea::Output, true);
    t.set_osc(OscArea::Receive, true);
    t.set_response(ResponsePart::Devices, true);
    t.set_response(ResponsePart::DeviceMaps, true);
    assert_eq!(
        text(&config, "response-times"),
        "[\"device-maps\", \"devices\"]"
    );
    assert_eq!(
        text(&config, "ticks"),
        "{\"00000000-0000-0000-0000-000000000007\": {\"all\": false, \"axis\": [3], \
             \"button\": [], \"hat\": []}, \"a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70\": \
             {\"all\": true, \"axis\": [], \"button\": [], \"hat\": []}}"
    );
    assert_eq!(
        text(&config, "out-of-step"),
        "[\"00000000-0000-0000-0000-000000000007\"]"
    );
    assert_eq!(text(&config, "hidhide"), "on");
    assert_eq!(text(&config, "osc"), "[\"receive\", \"output\"]");
    // A fresh start reads them back.
    let (u, _c, _d) = make("persist2");
    u.attach_config(Arc::clone(&config));
    assert!(u.ticked(DEV, Kind::Axis, 3));
    assert!(!u.ticked(DEV, Kind::Axis, 4));
    assert!(u.ticked(other, Kind::Hat, 1));
    assert!(u.oos_ticked(DEV));
    assert!(
        u.hidhide_ticked() && u.screen_saver_ticked() && u.window_ticked() && u.timing_ticked()
    );
    assert_eq!(u.osc_ticked(), vec![OscArea::Receive, OscArea::Output]);
    assert_eq!(
        u.response_ticked(),
        vec![ResponsePart::DeviceMaps, ResponsePart::Devices]
    );
    assert_eq!(u.device_ticks(DEV).axis, BTreeSet::from([3]));
    u.set_device(other, false);
    assert!(!u.ticked(other, Kind::Hat, 1));
    assert!(!u.enabled(), "never saved on");
    assert!(!text(&config, "ticks").contains("a7c3e91b"));
    // The rows by name, and OSC all-on / all-off.
    u.set_category("osc", true);
    assert_eq!(
        text(&config, "osc"),
        "[\"receive\", \"inputs\", \"output\", \"feedback\", \"setup\"]"
    );
    u.set_category("osc/inputs", false);
    u.set_category("hidhide", false);
    assert_eq!(text(&config, "hidhide"), "");
}

/// A saved text that is not JSON is skipped and logged, one row at a time: every good row is
/// read, and the next save never writes the defaults over the rows that were not read; a saved
/// rate out of range is the first choice.
#[test]
fn a_bad_saved_text_skips_only_that_row_and_is_never_written_over() {
    let (t, clock, dir) = make("bad");
    let config = config_in(&dir, &clock);
    register_options(&config).unwrap();
    let set = |name: &str, v: Setting| config.set("debug", "trace", name, v).unwrap();
    set(
        "ticks",
        Setting::Text(r#"{"00000000-0000-0000-0000-000000000009": {"axis": [1]}}"#.into()),
    );
    set("out-of-step", Setting::Text("not json".into()));
    set("hidhide", Setting::Text("on".into()));
    set("osc", Setting::Text(r#"["receive"]"#.into()));
    set("axis-rate", Setting::Float(75.0));
    t.attach_config(Arc::clone(&config));
    assert!(t.ticked(9, Kind::Axis, 1), "read before the bad text");
    assert!(t.hidhide_ticked(), "read after it too");
    assert_eq!(
        t.osc_ticked(),
        vec![OscArea::Receive],
        "and every later row"
    );
    assert!(!t.oos_ticked(9));
    assert!((t.axis_rate() - 10.0).abs() < f64::EPSILON);
    // The next save (any tick) leaves the row that was not read as it was saved.
    t.set_tick(9, Kind::Axis, 2, true);
    assert_eq!(text(&config, "out-of-step"), "not json");
    assert!(
        text(&config, "ticks").contains('2'),
        "the rows read are saved"
    );
    // Good values are used.
    set("axis-rate", Setting::Float(2.5));
    let (u, _c, _d) = make("bad2");
    u.attach_config(config);
    assert!((u.axis_rate() - 2.5).abs() < f64::EPSILON);
}

/// `set_axis_rate`: saved and applied; a refusal changes nothing. The trace size is the
/// option `logs/trace-max-mb`: read each time, the first choice when it is missing or bad.
#[test]
fn the_axis_rate_is_saved_and_the_size_is_the_logs_option() {
    let (t, clock, dir) = make("sizes");
    let config = config_in(&dir, &clock);
    register_trace_size(&config);
    t.attach_config(Arc::clone(&config));
    assert_eq!(t.max_mb(), 5);
    config
        .set("global", "logs", "trace-max-mb", Setting::Int(25))
        .unwrap();
    assert_eq!(t.max_mb(), 25);
    config
        .set("global", "logs", "trace-max-mb", Setting::Int(5000))
        .unwrap();
    assert_eq!(t.max_mb(), 5, "out of range: the first choice");
    assert_eq!(t.set_axis_rate(0.12345), "");
    assert_eq!(saved(&config, "axis-rate"), Setting::Float(0.123));
    assert!((t.axis_rate() - 0.123).abs() < f64::EPSILON);
    assert_eq!(t.set_axis_rate(60.0), AXIS_RATE_TEXT);
    assert_eq!(saved(&config, "axis-rate"), Setting::Float(0.123));
}

/// 01 S248 (after-checkpoint question 7 a): the Trace options' old saved Max size
/// (`debug/trace/max-mb`) is not read: trace.log starts at the Options › Logs value (default
/// 5 MB), nothing is carried over, and the start's tidy removes the old setting like any other
/// no option registers. There is no one-time code for it. Passes on the code before this
/// change (it already read only the Logs option); it fails on the trace that read its size
/// from `debug/trace/max-mb` (here 25) and on a carry-over.
#[test]
fn a_saved_trace_size_from_the_old_key_is_dropped() {
    let (t, clock, dir) = make("old_size");
    std::fs::create_dir_all(&dir).unwrap();
    let old = serde_json::json!({"debug": {"trace": {"max-mb": {
        "data_type": "int", "expose": false, "properties": {}, "value": "25"
    }}}});
    std::fs::write(dir.join("configuration.json"), old.to_string()).unwrap();
    let config = config_in(&dir, &clock);
    assert_eq!(
        saved(&config, "max-mb"),
        Setting::Int(25),
        "the old file is read"
    );
    register_trace_size(&config);
    t.attach_config(Arc::clone(&config));
    assert_eq!(t.max_mb(), 5, "the Options › Logs default, not the old 25");
    assert_eq!(
        config.value("global", "logs", "trace-max-mb").unwrap(),
        Setting::Int(5),
        "nothing is carried over"
    );
    config.purge_unused("2.0.7").unwrap();
    assert!(!config.exists("debug", "trace", "max-mb"));
    assert_eq!(t.max_mb(), 5);
    let _ = std::fs::remove_dir_all(dir);
}

/// LOCK-FIX (LOCK-AUDIT item 2): `set_keep_on` saves with the Tracer lock let go. The old
/// `if let Some(config) = self.state().config.clone()` kept the lock for the whole body
/// (edition 2021), so the settings' change hook writing a trace line waited on it on the
/// same thread: the thread never ended and the 5 s wait failed.
#[test]
fn set_keep_on_with_a_tracing_change_hook_does_not_deadlock() {
    let (t, clock, dir) = make("keep_hook");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    t.set_screen_saver(true);
    t.set_enabled(true);
    let hooked = t.clone();
    config.use_on_change(Some(Arc::new(move || {
        hooked.screen_saver("settings changed", false, None);
    })));
    let worker = t.clone();
    let handle = crate::threads::start("keep-on-lock-test", move || worker.set_keep_on(true), None)
        .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "set_keep_on ran the change hook under the Tracer lock (deadlock)"
    );
    config.use_on_change(None);
    assert!(t.keep_on());
    assert!(t.lines().iter().any(|l| l.detail == "settings changed"));
}

/// Keep-on restores tracing at start, and the keep-on setting
/// is never recorded in History.
#[test]
fn keep_on_restores_tracing_at_start() {
    let (t, clock, dir) = make("keep");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    t.register_snapshot("Demo", || vec!["Demo: a".to_owned()]);
    t.restore_at_start();
    assert!(!t.enabled());
    t.set_keep_on(true);
    assert!(t.keep_on());
    assert_eq!(
        config.value("global", "trace", "keep-on").unwrap(),
        Setting::Bool(true)
    );
    t.restore_at_start();
    assert!(t.enabled());
    assert!(t.lines().iter().any(|l| l.detail == "State (tracing on)"));
    // Already on: the snapshot is written again, reason "start".
    t.restore_at_start();
    assert!(t.lines().iter().any(|l| l.detail == "State (start)"));
    // A tracer without settings has no Keep tracing on.
    let (u, _c, _d) = make("keep2");
    assert!(!u.keep_on());
    // Not in History: the setting is exposed nowhere and `keep-on` is on its blocklist, so
    // a change of it is no History entry (config.rs `history_leaves_out_...`).
    assert!(!config.expose("global", "trace", "keep-on").unwrap());
}
