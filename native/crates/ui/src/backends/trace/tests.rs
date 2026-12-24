// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab backend over the real tracer (its settings in a temporary profile, its file
//! in a temporary logs folder, a virtual program clock). Expected values come from
//! the old trace backend over the old trace module
//! (saved answers, kept by hand).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Config;
use serde_json::Value as Json;
use time::UtcOffset;

use super::*;

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/trace_backend_expected.json");

fn golden() -> Json {
    serde_json::from_str(GOLDEN).expect("valid JSON")
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

struct Targets(Json);

impl TraceTargets for Targets {
    fn connected_devices(&self) -> Vec<Device> {
        self.0["devices"]
            .as_array()
            .expect("devices")
            .iter()
            .map(|d| Device {
                uid: s(&d[0]),
                name: s(&d[1]),
                axes: d[2]
                    .as_array()
                    .expect("axes")
                    .iter()
                    .filter_map(|a| a.as_i64().map(|n| (n as i32, format!("Axis {n}"))))
                    .collect(),
                buttons: d[3].as_i64().unwrap_or(0) as i32,
                hats: d[4].as_i64().unwrap_or(0) as i32,
                connected: true,
                last_seen: None,
            })
            .collect()
    }
    fn targets(&self, device: &str) -> HashMap<(String, i32), String> {
        self.0["targets"][device]
            .as_array()
            .map(|rows| {
                rows.iter()
                    .map(|r| ((s(&r[0]), r[1].as_i64().unwrap_or(0) as i32), s(&r[2])))
                    .collect()
            })
            .unwrap_or_default()
    }
}

struct Rig {
    base: PathBuf,
    backend: RustTraceBackend,
}

/// Clear Log through the backend: it returns at once, and the result comes when the trace's
/// writer has emptied the file (waited for here, bounded).
fn cleared(r: &Rig) -> String {
    r.backend.clear_file();
    let clock = gremlin_core::clock::SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(10);
    loop {
        if let Some(result) = r.backend.take_clear_result() {
            r.backend.tracer.file_sync();
            return result;
        }
        assert!(clock.monotonic() < deadline, "Clear Log gave no result");
        clock.sleep(Duration::from_millis(5));
    }
}

fn rig(tag: &str) -> Rig {
    let base = std::env::temp_dir().join(format!("tracebk_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let logs = base.join("logs");
    std::fs::create_dir_all(&logs).expect("logs");
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_250),
        Duration::ZERO,
    );
    let clock: Arc<dyn Clock> = Arc::new(clock);
    let tracer = Tracer::new(clock.clone(), Some(logs))
        .with_offset(UtcOffset::from_hms(5, 0, 0).expect("offset"));
    let config = Arc::new(Config::open(base.join("configuration.json"), clock.clone()));
    tracer.attach_config(config);
    let backend = RustTraceBackend::new(tracer, Arc::new(Targets(golden())), clock)
        .with_offset(Arc::new(|_| Some(5 * 3600)));
    Rig { base, backend }
}

fn mark(text: &str, base: &std::path::Path) -> String {
    text.replace(&base.display().to_string(), "<ROOT>")
}

/// The state the generator's `state()` recorded.
fn state(r: &Rig) -> Json {
    let b = &r.backend;
    // The writer thread has every line on disk and the numbers read (`path` waits for it).
    let _ = b.path();
    let lines: Vec<Json> = b
        .lines()
        .into_iter()
        .map(|l| serde_json::json!([l.0, l.1, l.2, l.3, l.4]))
        .collect();
    serde_json::json!({
        "enabled": b.enabled(), "since": b.since(), "max_mb": b.max_mb(),
        "axis_rate": b.axis_rate(), "keep_on": b.keep_on(), "file_size": b.file_size(),
        "main_is_file": b.main_is_file(), "older_is_file": b.older_is_file(),
        "older_size": b.older_size(), "notice": b.notice(),
        "file_path": mark(&b.path().display().to_string(), &r.base), "lines": lines,
        "hidhide": b.hidhide_ticked(), "screen_saver": b.screen_saver_ticked(),
        "window": b.window_ticked(), "timing": b.timing_ticked(), "osc": b.osc_ticked(),
    })
}

fn same(got: &Json, want: &Json, keys: &[&str], what: &str) {
    for k in keys {
        assert_eq!(got[*k], want[*k], "{what}: {k}");
    }
}

#[test]
fn a_fresh_tracer_and_the_clock_read_as_python_did() {
    let g = golden();
    let r = rig("initial");
    let got = state(&r);
    let want = &g["initial"];
    same(
        &got,
        want,
        &[
            "enabled",
            "since",
            "max_mb",
            "axis_rate",
            "keep_on",
            "file_size",
            "main_is_file",
            "older_is_file",
            "older_size",
            "notice",
            "file_path",
            "lines",
            "hidhide",
            "screen_saver",
            "window",
            "timing",
            "osc",
        ],
        "initial",
    );
    assert_eq!(r.backend.now(), 1_700_000_000.25);
    assert_eq!(r.backend.local_hms(1_700_000_000.25), s(&g["now"]["hms"]));
    let devices = r.backend.connected_devices();
    assert_eq!(devices.len(), 2);
    assert_eq!(devices[0].uid, s(&g["devices"][0][0]));
    assert_eq!(r.backend.targets(&devices[0].uid).len(), 2);
}

/// The trace size is no longer set here: it is the option `logs/trace-max-mb` on
/// Options › Logs (01 S149 (3), S248), so only Axis lines is typed on the Trace tab.
#[test]
fn axis_lines_accepts_and_refuses_the_same_texts() {
    let g = golden();
    let r = rig("sizes");
    for c in g["axis_rate"].as_array().expect("cases") {
        assert_eq!(
            r.backend.set_axis_rate(&s(&c["text"])),
            s(&c["result"]),
            "{c}"
        );
        assert_eq!(
            r.backend.axis_rate(),
            c["axis_rate"].as_f64().expect("rate"),
            "{c}"
        );
    }
}

#[test]
fn every_tick_and_switch_reads_back_as_python_did() {
    let g = golden();
    let r = rig("ticks");
    let (a, b) = (s(&g["devices"][0][0]), s(&g["devices"][1][0]));
    let ticks = |uid: &str| {
        let t = r.backend.device_ticks(uid);
        let sorted = |set: &HashSet<i32>| {
            let mut v: Vec<i32> = set.iter().copied().collect();
            v.sort_unstable();
            serde_json::json!(v)
        };
        serde_json::json!({
            "ticks": [t.all, sorted(&t.axis), sorted(&t.button), sorted(&t.hat)],
            "oos": r.backend.oos_ticked(uid),
        })
    };
    let bk = &r.backend;
    let steps = g["ticks"].as_array().expect("steps");
    assert_eq!(steps.len(), 25);
    for c in steps {
        match s(&c["step"]).as_str() {
            "set_device_on" => bk.set_device(&a, true),
            "set_tick_off_clears_all" => bk.set_tick(&a, "axis", 2, false),
            "set_tick_axis_1" => bk.set_tick(&a, "axis", 1, true),
            "set_tick_axis_3" => bk.set_tick(&a, "axis", 3, true),
            "set_tick_button_5" => bk.set_tick(&a, "button", 5, true),
            "set_tick_hat_0" => bk.set_tick(&a, "hat", 0, true),
            "set_tick_bad_kind" => bk.set_tick(&a, "wheel", 0, true),
            "set_tick_bad_device" => bk.set_tick("not a uuid", "axis", 0, true),
            "set_tick_b" => bk.set_tick(&b, "button", 1, true),
            "set_oos_a" => bk.set_oos(&a, true),
            "set_oos_bad" => bk.set_oos("nope", true),
            "set_device_off" => bk.set_device(&a, false),
            "set_oos_off" => bk.set_oos(&a, false),
            "set_hidhide" => bk.set_hidhide(true),
            "set_screen_saver" => bk.set_screen_saver(true),
            "set_window" => bk.set_window(true),
            "set_timing" => bk.set_timing(true),
            "set_osc_inputs" => bk.set_osc("inputs", true),
            "set_osc_receive" => bk.set_osc("receive", true),
            "set_osc_bad" => bk.set_osc("nothing", true),
            "set_osc_inputs_off" => bk.set_osc("inputs", false),
            "set_osc_all_on" => bk.set_osc_all(true),
            "set_osc_all_off" => bk.set_osc_all(false),
            "set_hidhide_off" => bk.set_hidhide(false),
            "keep_on" => bk.set_keep_on(true),
            other => unreachable!("{other}"),
        }
        let got = state(&r);
        assert_eq!(ticks(&a), c["a"], "{c}");
        assert_eq!(ticks(&b), c["b"], "{c}");
        assert_eq!(ticks("zzz"), c["bad"], "{c}");
        for k in [
            "hidhide",
            "screen_saver",
            "window",
            "timing",
            "osc",
            "keep_on",
        ] {
            assert_eq!(got[k], c["flags"][k], "{c}: {k}");
        }
    }
}

#[test]
fn turning_on_clearing_and_turning_off_write_the_same_lines_and_file() {
    let g = golden();
    let r = rig("view");
    let want = |step: &str| {
        g["view"]
            .as_array()
            .expect("view")
            .iter()
            .find(|v| s(&v["step"]) == step)
            .cloned()
            .expect("step")
    };
    let keys = [
        "enabled",
        "since",
        "file_size",
        "main_is_file",
        "older_is_file",
        "notice",
        "lines",
    ];
    r.backend.set_enabled(true);
    same(&state(&r), &want("on"), &keys, "on");
    r.backend.clear_view();
    assert!(r.backend.lines().is_empty());
    let result = cleared(&r);
    assert_eq!(result, s(&want("clear_file")["result"]));
    // An emptied trace.log starts with its date line (01 S149, after-checkpoint answer 11),
    // which the old version did not write; the rest of the file is what it wrote.
    let got = state(&r);
    let file = std::fs::read_to_string(r.backend.path()).expect("trace.log");
    let day = gremlin_core::trace::date_line("2023-11-15");
    let first = file.split_inclusive('\n').next().unwrap_or_default();
    assert_eq!(first.trim_end(), day, "the emptied file's first line");
    let with_date = |step: &str| {
        let mut w = want(step);
        let size = w["file_size"].as_u64().expect("file size") + first.len() as u64;
        w["file_size"] = Json::from(size);
        w
    };
    same(&got, &with_date("clear_file"), &keys, "clear_file");
    r.backend.clear_notice();
    assert_eq!(r.backend.notice(), "");
    r.backend.set_enabled(false);
    same(&state(&r), &with_date("off"), &keys, "off");
    assert!(r.backend.version() >= 0);
}

#[test]
fn the_response_times_parts_tick_through_the_backend_and_the_tree() {
    let r = rig("response-times");
    assert!(r.backend.response_ticked().is_empty());
    r.backend.set_response("device-maps", true);
    r.backend.set_response("nothing", true);
    assert_eq!(r.backend.response_ticked(), ["device-maps"]);
    r.backend.set_response_all(true);
    assert_eq!(
        r.backend.response_ticked(),
        [
            "device-maps",
            "windows-pages",
            "profiles-files",
            "devices",
            "device-answers",
            "lists-cards",
            "live-log",
            "calls-per-window-open",
            "startup"
        ]
    );
    r.backend.set_response_all(false);
    assert!(r.backend.response_ticked().is_empty());
}

#[test]
fn the_memory_and_qt_categories_rows_tick_through_the_backend() {
    let r = rig("memory-rows");
    assert!(r.backend.memory_ticked().is_empty());
    assert!(r.backend.qt_categories_ticked().is_empty());
    r.backend.set_memory("windows", true);
    r.backend.set_memory("nothing", true);
    assert_eq!(r.backend.memory_ticked(), ["windows"]);
    r.backend.set_memory_all(true);
    assert_eq!(
        r.backend.memory_ticked(),
        ["process", "windows", "breakdown", "qml-objects"]
    );
    r.backend.set_memory_all(false);
    assert!(r.backend.memory_ticked().is_empty());
    r.backend.set_qt_category("speed", true);
    r.backend.set_qt_category("nothing", true);
    assert_eq!(r.backend.qt_categories_ticked(), ["speed"]);
    r.backend.set_qt_categories_all(true);
    assert_eq!(r.backend.qt_categories_ticked(), ["memory", "speed"]);
    r.backend.set_qt_categories_all(false);
    assert!(r.backend.qt_categories_ticked().is_empty());
}

#[test]
fn the_seven_rows_tick_through_the_backend() {
    // 01 S225: cleared by default; selected by key on the tracer (which saves them, tested in
    // core::trace::rows::tests); an unknown key changes nothing.
    let r = rig("rows");
    assert!(r.backend.rows_ticked().is_empty());
    r.backend.set_row("system", true);
    r.backend.set_row("nothing", true);
    r.backend.set_row("api", true);
    assert_eq!(r.backend.rows_ticked(), ["api", "system"]);
    assert!(r.backend.tracer.row_ticked(Row::System));
    r.backend.set_row("system", false);
    assert_eq!(r.backend.rows_ticked(), ["api"]);
    assert!(!r.backend.tracer.row_ticked(Row::System));
}

#[test]
fn the_backend_reports_qt_rules_set_outside() {
    let r = rig("memory-outside");
    assert!(!r.backend.qt_rules_outside());
    r.backend.tracer.set_qt_rules_outside(true);
    assert!(r.backend.qt_rules_outside());
}

#[test]
fn a_file_that_cannot_be_emptied_says_which_and_why() {
    let r = rig("clearfail");
    let path = r.base.join("logs").join("trace.log");
    // A folder where the file should be.
    std::fs::create_dir_all(&path).expect("folder");
    let text = cleared(&r);
    assert!(text.starts_with(&path.display().to_string()), "{text}");
}

#[test]
fn ticks_set_from_many_threads_are_all_kept() {
    let g = golden();
    let r = Arc::new(rig("race"));
    let a = s(&g["devices"][0][0]);
    let mut handles = Vec::new();
    for n in 0..4 {
        let (r, a) = (r.clone(), a.clone());
        handles.push(
            gremlin_core::threads::start(
                &format!("trace race {n}"),
                move || {
                    for i in 0..50 {
                        r.backend.set_tick(&a, "button", n * 50 + i, true);
                        let _ = r.backend.device_ticks(&a);
                    }
                },
                None,
            )
            .expect("thread"),
        );
    }
    for h in handles {
        assert!(h.wait(Duration::from_secs(30)));
    }
    assert_eq!(r.backend.device_ticks(&a).button.len(), 200);
}

/// 01 S149 (2), S185 (3): the Trace tab counts devices the trace's one way
/// (`Tracer::device_counts`), the count the state snapshot writes: a plugged-in stick with only
/// its Out-of-step check counts, and a device with settings that is not plugged in counts as
/// not plugged in. Does not compile on the old code: `TraceEnv::device_counts` did not exist,
/// and the tab counted plugged-in sticks with a control selected, its own way.
#[test]
fn the_device_count_is_the_tracers_own() {
    let r = rig("counts");
    let alpha = "11111111-2222-3333-4444-555555555555".to_owned();
    r.backend.set_oos(&alpha, true);
    r.backend
        .set_device("99999999-2222-3333-4444-555555555555", true);
    assert_eq!(
        r.backend.device_counts(std::slice::from_ref(&alpha)),
        DeviceCounts {
            plugged: 1,
            unplugged: 1
        }
    );
    assert_eq!(
        r.backend.device_counts(&[]),
        DeviceCounts {
            plugged: 0,
            unplugged: 2
        }
    );
}
