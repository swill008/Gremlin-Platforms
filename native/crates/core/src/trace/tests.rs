// SPDX-License-Identifier: GPL-3.0-only

//! The tracer: its file, categories, ticks and the lines it writes.

use super::*;
use crate::clock::VirtualClock;
use std::sync::atomic::AtomicUsize;

/// Response Times measures the program's start, so the tracer is in use before the program
/// knows its logs folder: trace.log must be written all the same.
#[test]
fn a_tracer_used_before_it_knows_its_folder_writes_its_file() {
    let dir = temp_dir("late_folder");
    let t = Tracer::new(Arc::new(SystemClock), None);
    t.timed("start.services", || {});
    assert!(t.file_path().is_none());
    assert!(t.take_folder(dir.clone()));
    assert!(!t.take_folder(dir.join("other")), "only once");
    t.set_enabled(true);
    t.event("after the folder");
    t.file_sync();
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    assert!(text.contains("after the folder"), "{text}");
    assert!(t.file_size() > 0);
    // A tracer that was on before it got its folder writes from then on.
    let late = temp_dir("late_folder_on");
    let t = Tracer::new(Arc::new(SystemClock), None);
    t.set_enabled(true);
    assert!(t.take_folder(late.clone()));
    t.event("second");
    t.file_sync();
    let text = std::fs::read_to_string(late.join(FILE_NAME)).unwrap();
    assert!(text.contains("second"), "{text}");
}

const T0: Duration = Duration::from_millis(1_700_000_000_123);
const DEV: DeviceKey = 7;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_trace_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn make(name: &str) -> (Tracer, VirtualClock, PathBuf) {
    let dir = temp_dir(name);
    let clock = VirtualClock::new(UNIX_EPOCH + T0, Duration::from_secs(1000));
    let tracer =
        Tracer::new(Arc::new(clock.clone()), Some(dir.clone())).with_offset(UtcOffset::UTC);
    (tracer, clock, dir)
}

fn tuple(l: &Line) -> (&str, &str, &str, &str, bool) {
    (&l.stamp, &l.control, &l.point, &l.detail, l.warning)
}

/// Lines made by the old program's trace module with the same steps (TZ=UTC, a fixed clock).
#[test]
fn lines_match_the_python_module() {
    let (t, clock, dir) = make("golden");
    t.set_tick(DEV, Kind::Axis, 1, true);
    t.set_tick(DEV, Kind::Button, 2, true);
    t.set_hidhide(true);
    t.set_osc(OscArea::Inputs, true);
    t.register_snapshot("Program", Vec::new);
    t.set_enabled(true);
    let step = |ms: u64| {
        clock.step(Duration::from_millis(ms));
    };
    step(500);
    t.raw(DEV, Kind::Button, 2, &Value::Button(true), None, || {
        "Stick Button 2".into()
    });
    step(10);
    let axis = |v: f64, raw: Option<&str>| {
        t.raw(DEV, Kind::Axis, 1, &Value::Axis(v), raw, || {
            "Stick Axis 1".into()
        });
    };
    axis(0.25, Some("16384"));
    step(10);
    axis(0.5, None);
    step(10);
    axis(0.75, None);
    step(200); // the flush timer fires: the stick is still
    t.wiring(DEV, Kind::Button, 2, "claimed by map", || {
        "Stick Button 2".into()
    });
    t.event("Profile started");
    t.hidhide("hidden", false);
    t.hidhide("failed", true);
    t.osc(OscArea::Inputs, "got /x 1", OscOpts::default());
    t.osc(OscArea::Receive, "ignored", OscOpts::default());
    step(100);
    t.warn(OUT_OF_STEP, "Stick", "out of step");
    step(86_400_000);
    t.event("next day");
    t.set_enabled(false);

    let lines = t.lines();
    let shown: Vec<_> = lines
        .iter()
        .filter(|l| l.control != STATE)
        .map(tuple)
        .collect();
    assert_eq!(
        shown,
        vec![
            ("22:13:20.123", "", "EVENT", "--- 2023-11-14 ---", false),
            ("22:13:20.123", "", "EVENT", "Tracing on", false),
            ("22:13:20.623", "Stick Button 2", "RAW", "pressed", false),
            (
                "22:13:20.633",
                "Stick Axis 1",
                "RAW",
                "raw 16384  calibrated +0.250",
                false
            ),
            (
                "22:13:20.743",
                "Stick Axis 1",
                "RAW",
                "+0.750  (1 values between)",
                false
            ),
            (
                "22:13:20.853",
                "Stick Button 2",
                "WIRING",
                "claimed by map",
                false
            ),
            ("22:13:20.853", "", "EVENT", "Profile started", false),
            ("22:13:20.853", "HidHide", "HIDHIDE", "hidden", false),
            ("22:13:20.853", "HidHide", "HIDHIDE", "failed", true),
            ("22:13:20.853", "OSC Inputs", "OSC", "got /x 1", false),
            ("22:13:20.953", "Stick", "OUT OF STEP", "out of step", true),
            ("22:13:20.953", "", "EVENT", "--- 2023-11-15 ---", false),
            ("22:13:20.953", "", "EVENT", "next day", false),
            ("22:13:20.953", "", "EVENT", "Tracing off", false),
        ]
    );
    t.file_sync();
    let file = std::fs::read_to_string(dir.join("trace.log")).unwrap();
    let file: Vec<&str> = file.lines().filter(|l| !l.contains("  State  ")).collect();
    assert_eq!(
        file,
        vec![
            "--- 2023-11-14 ---",
            "22:13:20.123  -  EVENT  Tracing on",
            "22:13:20.623  Stick Button 2  RAW  pressed",
            "22:13:20.633  Stick Axis 1  RAW  raw 16384  calibrated +0.250",
            "22:13:20.743  Stick Axis 1  RAW  +0.750  (1 values between)",
            "22:13:20.853  Stick Button 2  WIRING  claimed by map",
            "22:13:20.853  -  EVENT  Profile started",
            "22:13:20.853  HidHide  HIDHIDE  hidden",
            "22:13:20.853  HidHide  HIDHIDE  failed",
            "22:13:20.853  OSC Inputs  OSC  got /x 1",
            "22:13:20.953  Stick  OUT OF STEP  out of step",
            "--- 2023-11-15 ---",
            "22:13:20.953  -  EVENT  next day",
            "22:13:20.953  -  EVENT  Tracing off",
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn off_by_default_writes_nothing_and_opens_no_file() {
    let (t, _clock, dir) = make("off");
    t.set_device(DEV, true);
    t.set_hidhide(true);
    t.raw(DEV, Kind::Button, 1, &Value::Button(true), None, || {
        "x".into()
    });
    t.wiring(DEV, Kind::Button, 1, "claimed", || "x".into());
    t.event("Profile Start");
    t.warn(OUT_OF_STEP, "x", "y");
    t.hidhide("h", true);
    assert!(t.lines().is_empty());
    assert_eq!(t.notice(), "");
    assert!(!dir.join("trace.log").exists());
    assert!(!t.enabled());
    // The recent ring is kept whatever Tracing says, and writes no file.
    t.recent("Screen Saver Mode", "hello", None);
    assert_eq!(
        t.recent_lines(),
        vec!["22:13:20.123  Screen Saver Mode  hello"]
    );
    assert!(!dir.join("trace.log").exists());
}

#[test]
fn categories_switch_and_read_back() {
    let (t, _c, _d) = make("cats");
    let names: Vec<String> = t.categories().into_iter().map(|c| c.name).collect();
    assert_eq!(
        names,
        [
            "hidhide",
            "screen-saver-mode",
            "window",
            "timing",
            "osc",
            "osc/receive",
            "osc/inputs",
            "osc/output",
            "osc/feedback",
            "osc/setup",
            "response-times",
            "response-times/device-maps",
            "response-times/windows-pages",
            "response-times/profiles-files",
            "response-times/devices",
            "response-times/device-answers",
            "response-times/lists-cards",
            "response-times/live-log",
            "response-times/calls-per-window-open",
            "response-times/startup",
            "memory",
            "memory/process",
            "memory/windows",
            "memory/breakdown",
            "memory/qml-objects",
            "qt-categories",
            "qt-categories/memory",
            "qt-categories/speed",
            "api",
            "redraws",
            "path",
            "user-actions",
            "system",
            "plugin-activity",
            "files"
        ]
    );
    assert!(t.categories().iter().all(|c| !c.ticked));
    let changes = Arc::new(AtomicUsize::new(0));
    let seen = changes.clone();
    t.on_change(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    assert!(t.set_category("window", true));
    assert!(t.set_category("timing", true));
    assert_eq!(changes.load(Ordering::SeqCst), 2);
    assert!(t.set_category("osc/inputs", true));
    let ticked = |name: &str| {
        t.categories()
            .into_iter()
            .find(|c| c.name == name)
            .unwrap()
            .ticked
    };
    assert!(ticked("window") && ticked("timing") && ticked("osc/inputs"));
    assert!(!ticked("osc") && !ticked("osc/receive"));
    assert!(t.set_category("osc", true));
    assert!(ticked("osc") && ticked("osc/setup"));
    assert!(t.set_category("osc", false));
    assert!(!ticked("osc/inputs"));
    assert!(!t.set_category("nonsense", true));
    assert!(!t.set_category("osc/nonsense", true));
    // The rows only write while Tracing is on.
    t.window("Main", "opened");
    t.timing("slow", true);
    t.screen_saver("on", false, None);
    assert!(t.lines().is_empty());
    t.set_category("screen-saver-mode", true);
    t.set_enabled(true);
    t.window("Main", "opened");
    t.timing("slow", true);
    t.screen_saver("on", true, None);
    let lines = t.lines();
    let points: Vec<&str> = lines.iter().map(|l| l.point.as_str()).collect();
    assert_eq!(
        points[points.len() - 3..],
        ["WINDOW", "TIMING", "SCREEN SAVER"]
    );
    assert!(lines[lines.len() - 2].warning);
    assert_eq!(lines[lines.len() - 1].control, "Screen Saver Mode");
    assert_eq!(t.recent_lines().len(), 1);
}

/// Review nit 4 (finding 12): `trace.set` and `trace.on` reach the four plain rows by the keys
/// `categories` and the Trace tab take from `PlainRow`, so renaming a key in `PlainRow::key`
/// moves every one of them. The old `set_category` matched the four keys by hand: with a key
/// renamed it refused the row `categories` listed (mutation run: "window" renamed).
#[test]
fn the_plain_rows_switch_by_the_keys_categories_lists() {
    let (t, _c, _d) = make("plain_keys");
    let ticked = |key: &str| t.categories().into_iter().find(|c| c.name == key);
    for row in PlainRow::ALL {
        assert!(t.set_category(row.key(), true), "{row:?}");
        assert_eq!(ticked(row.key()).map(|c| c.ticked), Some(true), "{row:?}");
        assert_eq!(PlainRow::from_key(row.key()), Some(row));
    }
    assert_eq!(t.selected_labels().len(), PlainRow::ALL.len());
    for row in PlainRow::ALL {
        assert!(t.set_category(row.key(), false), "{row:?}");
        assert_eq!(ticked(row.key()).map(|c| c.ticked), Some(false), "{row:?}");
    }
    assert_eq!(PlainRow::from_key("osc"), None);
}

#[test]
fn ticks_round_trip_in_the_saved_json() {
    let (t, _c, _d) = make("ticks");
    let other: DeviceKey = 0xa7c3_e91b_4d2f_4e18_9b06_2f8c_1d5a_6e70;
    t.set_tick(DEV, Kind::Axis, 3, true);
    t.set_device(other, true);
    t.set_oos(DEV, true);
    let json = t.ticks_json();
    assert!(json.contains("00000000-0000-0000-0000-000000000007"));
    assert!(json.contains("a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"));
    let oos = t.oos_json();
    let (u, _c2, _d2) = make("ticks2");
    u.load_ticks_json(&json);
    u.load_oos_json(&oos);
    assert!(u.ticked(DEV, Kind::Axis, 3));
    assert!(!u.ticked(DEV, Kind::Axis, 4));
    assert!(u.ticked(other, Kind::Hat, 1));
    assert!(u.oos_ticked(DEV));
    assert_eq!(u.ticked_devices(), vec![DEV, other]);
    // Unticking the last control drops the device from the list.
    u.set_tick(DEV, Kind::Axis, 3, false);
    assert_eq!(u.ticked_devices(), vec![other]);
    // Bad entries are skipped.
    u.load_ticks_json(
        r#"{"nope": {}, "00000000-0000-0000-0000-000000000009": {"axis": [1, "x", -2]}}"#,
    );
    assert!(u.ticked(9, Kind::Axis, 1));
    u.load_ticks_json("not json");
    assert!(u.ticked_devices().is_empty());
}

#[test]
fn a_mouse_write_is_an_output_line_for_a_ticked_current_input() {
    let (t, _c, _d) = make("mouse-output");
    t.set_tick(DEV, Kind::Button, 1, true);
    t.set_enabled(true);
    let before = t.lines().len();
    // No current input, and an input that is not selected: nothing.
    t.output_text(
        "mouse Left button",
        "Mouse Left button = pressed · written",
        || "L Button 1".into(),
    );
    begin_input(DEV, Kind::Button, 2);
    t.output_text("mouse Left button", "unticked", || "L Button 2".into());
    assert_eq!(t.lines().len(), before);
    begin_input(DEV, Kind::Button, 1);
    t.output_text(
        "mouse Left button",
        "Mouse Left button = pressed · written",
        || "L Button 1".into(),
    );
    end_input();
    let line = t.lines().pop().unwrap();
    assert_eq!(line.point, OUTPUT);
    assert_eq!(line.control, "L Button 1");
    assert_eq!(line.detail, "Mouse Left button = pressed · written");
}

#[test]
fn output_follows_a_ticked_current_input() {
    let (t, _c, _d) = make("output");
    t.set_tick(DEV, Kind::Button, 1, true);
    t.set_enabled(true);
    let before = t.lines().len();
    // No current input: only the out-of-step value is recorded.
    t.output(
        &OutputWrite {
            vjoy_id: 1,
            kind: Kind::Axis,
            index: 2,
            value: &Value::Axis(0.5),
            name: "axis X",
            result: "written",
        },
        || "In".into(),
    );
    assert_eq!(t.lines().len(), before);
    assert_eq!(t.last_written(1, Kind::Axis, 2).unwrap().0, 0.5);
    begin_input(DEV, Kind::Button, 1);
    t.output(
        &OutputWrite {
            vjoy_id: 1,
            kind: Kind::Axis,
            index: 2,
            value: &Value::Axis(0.5),
            name: "axis X",
            result: "written",
        },
        || "Stick Button 1".into(),
    );
    t.output(
        &OutputWrite {
            vjoy_id: 1,
            kind: Kind::Button,
            index: 4,
            value: &Value::Button(true),
            name: "Button 4",
            result: "blocked: not claimed",
        },
        || "Stick Button 1".into(),
    );
    t.mouse("mouse motion set", || "Stick Button 1".into());
    t.action("Condition: true", || "Stick Button 1".into());
    end_input();
    t.output(
        &OutputWrite {
            vjoy_id: 1,
            kind: Kind::Axis,
            index: 2,
            value: &Value::Axis(0.1),
            name: "axis X",
            result: "written",
        },
        || "In".into(),
    );
    let lines = t.lines();
    let got: Vec<_> = lines[before..]
        .iter()
        .map(|l| (l.point.as_str(), l.detail.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("OUTPUT", "vJoy 1 axis X = +0.500 · written"),
            ("BLOCKED", "vJoy 1 Button 4 = True · blocked: not claimed"),
            ("OUTPUT", "mouse motion set"),
            ("OUTPUT", "Condition: true"),
        ]
    );
    assert_eq!(lines[before].control, "Stick Button 1");
    t.rested(&[1]);
    assert_eq!(t.last_written(1, Kind::Axis, 2).unwrap().0, 0.0);
    t.vjoy_keep_alive(2, 4.6);
    assert_eq!(
        t.lines().last().unwrap().detail,
        "vJoy 2 keep-alive reset (idle 5 s)"
    );
    assert_eq!(output_name(Kind::Axis, 3), "axis 3");
    assert_eq!(output_name(Kind::Hat, 1), "Hat 1");
}

#[test]
fn osc_input_outputs_are_traced_under_the_inputs_area() {
    let (t, clock, _d) = make("oscout");
    t.set_osc(OscArea::Inputs, true);
    t.set_enabled(true);
    begin_input(OSC_DEVICE, Kind::Button, 3);
    t.action("sent /a", || "unused".into());
    t.action("sent /a again", || "unused".into()); // inside the interval: held back
    clock.step(Duration::from_millis(300));
    t.action("sent /a third", || "unused".into());
    end_input();
    let lines = t.lines();
    let got: Vec<(&str, &str)> = lines
        .iter()
        .filter(|l| l.point == "OUTPUT")
        .map(|l| (l.control.as_str(), l.detail.as_str()))
        .collect();
    assert_eq!(got[0], ("OSC Button 3", "sent /a"));
    assert!(got
        .iter()
        .any(|(c, d)| *c == "OSC Button 3" && d.contains("sent /a third")));
}

#[test]
fn osc_rate_repeat_and_blocked_rules() {
    let (t, clock, _d) = make("osc");
    t.set_osc_all(true);
    t.set_enabled(true);
    let n = |t: &Tracer| t.lines().len();
    // A rate line: the second inside the interval is held and written by the flush.
    let rate = OscOpts {
        rate: true,
        key: Some("/x"),
        ..OscOpts::default()
    };
    t.osc(OscArea::Receive, "msg 1", rate);
    let after_first = n(&t);
    t.osc(OscArea::Receive, "msg 2", rate);
    t.osc(OscArea::Receive, "msg 3", rate);
    assert_eq!(n(&t), after_first);
    clock.step(Duration::from_millis(250));
    let last = t.lines().pop().unwrap();
    assert_eq!(last.detail, "msg 3  (1 message between)");
    assert_eq!(last.control, "OSC Receive");
    // A warning with a key: REPEAT_LIMIT lines, then one note, then nothing.
    let warn = OscOpts {
        warning: true,
        key: Some("k"),
        ..OscOpts::default()
    };
    let base = n(&t);
    for _ in 0..30 {
        t.osc(OscArea::Setup, "bad", warn);
    }
    let lines = t.lines();
    assert_eq!(lines.len() - base, 11);
    assert!(lines.last().unwrap().detail.ends_with(OSC_REPEAT_NOTE));
    assert!(lines.last().unwrap().warning);
    assert!(t.notice().starts_with("OSC Setup and files: bad"));
    t.osc_reset();
    t.osc(OscArea::Setup, "bad", warn);
    assert_eq!(t.lines().len() - base, 12);
    // A blocked line with a key is rate limited per key and reason, point BLOCKED.
    let blocked = OscOpts {
        blocked: true,
        key: Some("k"),
        ..OscOpts::default()
    };
    t.osc(OscArea::Output, "dropped", blocked);
    t.osc(OscArea::Output, "dropped", blocked);
    t.osc(OscArea::Output, "other reason", blocked);
    let tail: Vec<Line> = t.lines().into_iter().rev().take(2).collect();
    assert_eq!(tail[0].detail, "other reason");
    assert_eq!(tail[1].point, "BLOCKED");
    // An area that is not selected writes nothing.
    t.set_osc(OscArea::Feedback, false);
    let count = n(&t);
    t.osc(OscArea::Feedback, "nope", OscOpts::default());
    assert_eq!(n(&t), count);
}

#[test]
fn log_limited_stops_after_the_repeat_limit() {
    let (t, _c, _d) = make("limited");
    let mut shown = Vec::new();
    for _ in 0..15 {
        if let Some(text) = t.log_limited("system", "k", "same") {
            shown.push(text);
        }
    }
    assert_eq!(shown.len(), 11);
    assert_eq!(shown[10], format!("same  {LOG_REPEAT_NOTE}"));
    t.osc_reset();
    assert!(t.log_limited("system", "k", "same").is_some());
    assert!(t.log_limited("other", "k", "same").is_some());
}

#[test]
fn the_axis_rate_limit_and_setting() {
    let (t, clock, _d) = make("rate");
    t.set_tick(DEV, Kind::Axis, 1, true);
    assert_eq!(t.set_axis_rate(0.05), AXIS_RATE_TEXT);
    assert_eq!(t.set_axis_rate(51.0), AXIS_RATE_TEXT);
    assert_eq!(t.set_axis_rate(f64::NAN), AXIS_RATE_TEXT);
    assert_eq!(t.axis_rate(), 10.0);
    assert_eq!(t.set_axis_rate(2.0), "");
    assert_eq!(t.axis_rate(), 2.0);
    t.set_enabled(true);
    let axis = |v: f64| t.raw(DEV, Kind::Axis, 1, &Value::Axis(v), None, || "A".into());
    let raws = |t: &Tracer| t.lines().iter().filter(|l| l.point == "RAW").count();
    axis(0.1);
    clock.step(Duration::from_millis(300)); // inside the 0.5 s interval
    axis(0.2);
    let raw_lines = |t: &Tracer| -> Vec<String> {
        t.lines()
            .into_iter()
            .filter(|l| l.point == "RAW")
            .map(|l| l.detail)
            .collect()
    };
    assert_eq!(raw_lines(&t), ["+0.100"]);
    // The stick goes still for 100 ms: the held value is written once.
    clock.step(Duration::from_millis(100));
    assert_eq!(
        raw_lines(&t),
        ["+0.100", "+0.200  (last value; stick still)"]
    );
    assert_eq!(raws(&t), 2);
    // Past the interval a value is written at once, nothing held.
    clock.step(Duration::from_millis(600));
    axis(0.3);
    assert_eq!(raw_lines(&t).last().unwrap(), "+0.300");
    assert_eq!(t.last_raw(DEV, Kind::Axis, 1).unwrap().0, 0.3);
}

/// An axis's first value is written at once (01 S149: only values "in between" lines are held),
/// also on a clock that reads under one interval: the system clock's monotonic time starts at
/// the process's first read, so a test that traced first held its value forever. Fails on the
/// old code, which counted "no line yet" as a line at time zero.
#[test]
fn an_axis_first_value_is_written_at_once_on_a_clock_near_zero() {
    let clock = VirtualClock::new(UNIX_EPOCH + T0, Duration::from_millis(20));
    let t = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    t.set_tick(DEV, Kind::Axis, 1, true);
    t.set_enabled(true);
    t.raw(DEV, Kind::Axis, 1, &Value::Axis(0.5), None, || "A".into());
    let raws: Vec<String> = t
        .lines()
        .into_iter()
        .filter(|l| l.point == RAW)
        .map(|l| l.detail)
        .collect();
    assert_eq!(raws, ["+0.500"]);
}
// Fails on the old code: the ring had no running line number, so a reader could not
// follow it (`trace.read` after/next).
#[test]
fn lines_have_a_running_number_that_survives_a_clear_view() {
    let (t, _c, _d) = make("numbers");
    t.set_enabled(true);
    let base = t.added();
    t.event("one");
    t.event("two");
    t.event("three");
    let (rows, next, first) = t.lines_since(base, 10);
    let details: Vec<&str> = rows.iter().map(|(_, l)| l.detail.as_str()).collect();
    assert!(details.ends_with(&["one", "two", "three"]), "{details:?}");
    assert_eq!(next, t.added());
    assert!(first >= 1);
    // A limit stops early and `next` continues from the last returned number.
    let (one, next_one, _) = t.lines_since(base, 1);
    assert_eq!(one.len(), 1);
    assert_eq!(next_one, one[0].0);
    // The cursor survives a Clear View: only the lines after it come back.
    t.clear_view();
    t.event("four");
    let (after_clear, next, first) = t.lines_since(next_one, 10);
    assert_eq!(after_clear.len(), 1);
    assert_eq!(after_clear[0].1.detail, "four");
    assert_eq!(after_clear[0].0, t.added());
    assert_eq!(next, t.added());
    assert!(first > next_one + 1, "lines were lost to the clear");
    // Nothing new: the same cursor and no lines.
    let (none, again, _) = t.lines_since(next, 10);
    assert!(none.is_empty() && again == next);
}

#[test]
fn the_ring_is_bounded_and_the_version_moves() {
    let (t, _c, _d) = make("ring");
    t.set_enabled(true);
    let v = t.version();
    for i in 0..(MAX_LINES + 50) {
        t.event(&format!("line {i}"));
    }
    let lines = t.lines();
    assert_eq!(lines.len(), MAX_LINES);
    assert_eq!(
        lines.last().unwrap().detail,
        format!("line {}", MAX_LINES + 49)
    );
    assert!(t.version() > v);
    let v = t.version();
    t.clear_view();
    assert!(t.lines().is_empty() && t.version() > v);
    for i in 0..(RECENT_MAX + 5) {
        t.recent("c", &format!("r{i}"), None);
    }
    let recent = t.recent_lines();
    assert_eq!(recent.len(), RECENT_MAX);
    assert!(recent[0].ends_with("r5"));
}

#[test]
fn the_file_appends_rolls_over_and_clears() {
    let (t, _c, dir) = make("file");
    let path = dir.join("trace.log");
    assert_eq!(t.file_path().unwrap(), path);
    assert_eq!(t.max_mb(), 5, "no option yet: the first choice");
    let config = config_in(&dir, &_c);
    register_trace_size(&config);
    t.attach_config(Arc::clone(&config));
    assert_eq!(t.max_mb(), 5, "the option's default");
    t.set_enabled(true);
    t.event("first");
    t.set_enabled(false);
    t.file_sync();
    let size = t.file_size();
    assert!(size > 0);
    // A second run appends to the same file.
    t.set_enabled(true);
    t.event("second");
    t.file_sync();
    assert!(t.file_size() > size);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("first") && text.contains("second"));
    // A tiny limit rolls over into trace.log.1 (one backup).
    // The size is the option `logs/trace-max-mb` (a whole MB), read at each line.
    config
        .set("global", "logs", "trace-max-mb", Setting::Int(1))
        .unwrap();
    assert_eq!(t.max_mb(), 1);
    let filler = "x".repeat(20_000);
    for i in 0..60 {
        t.event(&format!("filler line number {i} {filler}"));
    }
    t.file_sync();
    let older = dir.join("trace.log.1");
    assert!(older.exists());
    assert!(t.file_size() < 1024 * 1024);
    assert!(!dir.join("trace.log.2").exists());
    // Clear: empties the file in place, leaves the older copy alone (01 S249), empties the view;
    // later lines start at the top.
    let older_before = std::fs::read(&older).unwrap();
    assert_eq!(t.clear_file(), Ok(()));
    assert_eq!(std::fs::read(&older).unwrap(), older_before);
    t.file_sync();
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.contains("Trace file cleared"));
    assert!(!after.contains("filler"));
    assert!(t
        .lines()
        .iter()
        .all(|l| l.detail == "Trace file cleared" || is_date_line(&l.detail)));
    t.event("again");
    t.file_sync();
    assert!(std::fs::read_to_string(&path)
        .unwrap()
        // The old program's text mode wrote CR LF on Windows (the Trace tab's golden).
        .ends_with(if cfg!(windows) {
            "EVENT  again\r\n"
        } else {
            "EVENT  again\n"
        }));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn snapshots_hooks_and_closing_lines() {
    let (t, _c, dir) = make("snap");
    t.register_snapshot("Program", || vec!["Profile: none".to_owned()]);
    t.register_snapshot("Broken", || panic!("provider failed"));
    t.set_enabled(true);
    let details: Vec<String> = t
        .lines()
        .iter()
        .filter(|l| l.control == STATE)
        .map(|l| l.detail.clone())
        .collect();
    assert_eq!(
        details,
        [
            "State (tracing on)",
            "Profile: none",
            "Broken: not available"
        ]
    );
    assert_eq!(
        t.snapshot_text(),
        "Profile: none
Broken: not available\n"
    );
    t.register_snapshot("Program", || vec!["Profile: x".to_owned()]);
    t.event("Profile started");
    let last = t.lines().pop().unwrap();
    assert_eq!(
        (last.control.as_str(), last.detail.as_str()),
        (STATE, "Profile: x")
    );
    // A closing hook runs while Tracing is still on.
    let tracer = t.clone();
    t.on_closing(move || tracer.timing_summary_for_test());
    t.set_timing(true);
    t.set_enabled(false);
    assert!(t.lines().iter().any(|l| l.detail == "closing summary"));
    assert!(!t.enabled());
    let _ = std::fs::remove_dir_all(dir);
}

impl Tracer {
    fn timing_summary_for_test(&self) {
        self.timing("closing summary", false);
    }
}

#[test]
fn uuid_text_and_date_lines() {
    assert_eq!(uuid_text(1), "00000000-0000-0000-0000-000000000001");
    assert_eq!(
        parse_uuid("{00000000-0000-0000-0000-000000000001}"),
        Some(1)
    );
    assert_eq!(parse_uuid("zz"), None);
    assert!(is_date_line("--- 2026-11-23 ---"));
    assert!(!is_date_line("--- 2026-1-23 ---"));
    assert!(!is_date_line("22:13:20.123  -  EVENT  x"));
    assert_eq!(date_line("2026-11-23"), "--- 2026-11-23 ---");
}

// --- the settings (the old trace module register_options, _load, _save, keep_on) ---

fn config_in(dir: &Path, clock: &VirtualClock) -> Arc<Config> {
    std::fs::create_dir_all(dir).unwrap();
    Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(clock.clone()),
    ))
}

/// Registers the trace size option the way the settings registry does (`global/logs/trace-max-mb`,
/// its range and default from its owner, `log_file::limits::TRACE_MAX_MB`, 01 S248).
fn register_trace_size(config: &Config) {
    let size = crate::log_file::limits::TRACE_MAX_MB;
    let mut range = serde_json::Map::new();
    range.insert("min".to_owned(), size.low.into());
    range.insert("max".to_owned(), size.high.into());
    config
        .register(
            crate::log_file::limits::SECTION,
            crate::log_file::limits::GROUP,
            size.name,
            PropertyType::Int,
            Setting::Int(size.default),
            "Trace file up to (MB).",
            range,
            false,
        )
        .unwrap();
}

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

/// A rollover that cannot move trace.log aside (another program holds it open) deletes
/// nothing: trace.log.1 stays as it was, the file keeps growing, and the next try waits
/// instead of repeating on every line.
#[cfg(windows)]
#[test]
fn a_rollover_that_cannot_move_the_file_deletes_nothing_and_backs_off() {
    use std::os::windows::fs::OpenOptionsExt;
    let (t, clock, dir) = make("stuck_rotation");
    let config = config_in(&dir, &clock);
    register_trace_size(&config);
    t.attach_config(Arc::clone(&config));
    config
        .set("global", "logs", "trace-max-mb", Setting::Int(1))
        .unwrap();
    t.set_enabled(true);
    t.event("first");
    t.file_sync();
    let older = dir.join("trace.log.1");
    std::fs::write(&older, "OLDER COPY").unwrap();
    // Holds trace.log open without allowing it to be moved (share read and write only).
    let _holder = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(dir.join(FILE_NAME))
        .unwrap();
    let filler = "x".repeat(20_000);
    for i in 0..120 {
        t.event(&format!("filler line number {i} {filler}"));
    }
    t.file_sync();
    assert_eq!(std::fs::read_to_string(&older).unwrap(), "OLDER COPY");
    assert!(t.file_size() > 1024 * 1024, "the file kept growing");
    assert_eq!(t.rotations(), 1, "one try, then it waits");
    // After the wait, with the file free, it rolls over.
    drop(_holder);
    clock.step(file_io::ROTATE_BACKOFF + Duration::from_secs(1));
    t.event("after the wait");
    t.file_sync();
    assert_eq!(t.rotations(), 2);
    assert!(std::fs::read_to_string(&older).unwrap().contains("filler"));
    let _ = std::fs::remove_dir_all(dir);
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

/// The Program section: while a Profile started or
/// stopped line is followed by the snapshot, `run_hint` says which; after it, none.
#[test]
fn run_hint_is_set_while_the_program_section_is_written() {
    let (t, _clock, _dir) = make("hint");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (probe, log) = (t.clone(), Arc::clone(&seen));
    t.register_snapshot("Program", move || {
        lock(&log).push(probe.run_hint());
        vec![format!("Program: {:?}", probe.run_hint())]
    });
    assert_eq!(t.run_hint(), None);
    t.set_enabled(true); // the snapshot at turning on: no hint
    t.event("Profile started (mode Default)");
    t.event("Profile stopped");
    t.event("Profile restarted");
    t.event("Some other line");
    assert_eq!(
        *lock(&seen),
        vec![None, Some(true), Some(false), Some(true)]
    );
    assert_eq!(t.run_hint(), None);
    let details: Vec<String> = t.lines().iter().map(|l| l.detail.clone()).collect();
    assert!(details.contains(&"Program: Some(false)".to_owned()));
    // Off: nothing is written and no hint is left behind.
    t.set_enabled(false);
    t.event("Profile started");
    assert_eq!(t.run_hint(), None);
}

/// Runs `f` on a thread (core threads.rs) and waits at most 5 s for it to end.
fn ends_within_5_s(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
    let handle = crate::threads::start(name, f, None).expect("the test thread starts");
    handle.wait(Duration::from_secs(5))
}

/// SSM-DEADLOCK (2026-12-13 freeze): the tracer calls snapshot providers with its state
/// lock free, so a provider may call the tracer back (`recent`, `clock`). The old code
/// called them under the lock: the provider's `recent` waited on the lock its own thread
/// held, the thread never ended and the 5 s wait failed.
#[test]
fn snapshot_providers_run_with_the_tracer_lock_free() {
    let (t, _clock, _dir) = make("provider-lock");
    let probe = t.clone();
    t.register_snapshot("Probe", move || {
        let _ = probe.clock();
        probe.recent("Probe", "provider called back", None);
        vec!["Probe: read".to_owned()]
    });
    let worker = t.clone();
    let ended = ends_within_5_s("trace-provider-lock-test", move || {
        worker.set_enabled(true); // write_snapshot
        worker.snapshot_changed("Probe");
        let _ = worker.snapshot_text();
    });
    assert!(
        ended,
        "a snapshot provider ran under the tracer's lock (deadlock)"
    );
    let details: Vec<String> = t.lines().iter().map(|l| l.detail.clone()).collect();
    // The old program's order: the State line, then the section's lines.
    let at = |text: &str| details.iter().position(|d| d == text);
    let head = at("State (Probe changed)").expect("the State line");
    assert_eq!(
        details.get(head + 1).map(String::as_str),
        Some("Probe: read")
    );
    assert_eq!(t.recent_lines().len(), 3);
}

/// The control-column label is the caller's code: it runs with the state lock free (the
/// same rule). The old code called it under the lock: the label's `recent_lines` waited on
/// the lock its own thread held and the 5 s wait failed.
#[test]
fn labels_run_with_the_tracer_lock_free() {
    let (t, _clock, _dir) = make("label-lock");
    t.set_tick(DEV, Kind::Button, 2, true);
    t.set_enabled(true);
    let worker = t.clone();
    let ended = ends_within_5_s("trace-label-lock-test", move || {
        let probe = worker.clone();
        let label = move || format!("Button 2 ({})", probe.recent_lines().len());
        worker.wiring(DEV, Kind::Button, 2, "pressed", label.clone());
        worker.raw(
            DEV,
            Kind::Button,
            2,
            &Value::Button(true),
            None,
            label.clone(),
        );
        begin_input(DEV, Kind::Button, 2);
        worker.action("branch taken", label);
        end_input();
    });
    assert!(ended, "a label ran under the tracer's lock (deadlock)");
    let wiring = t
        .lines()
        .into_iter()
        .filter(|l| l.control.starts_with("Button 2 ("));
    assert_eq!(wiring.count(), 3);
}

// --- every setter fires the change hook (01 S146, T23) ---

/// Every setter of the Trace tab's settings runs the `on_change` hooks, so an open tab
/// redraws for a change from anywhere (the API, Save Diagnostics' countdown). Fails on the old
/// code: device and control selections, Out-of-step, HidHide, Screen Saver Mode, Response Times,
/// OSC, the axis rate and Keep tracing on stayed silent.
#[test]
fn every_setter_fires_the_change_hook() {
    let (t, clock, dir) = make("hooks");
    let config = config_in(&dir, &clock);
    t.attach_config(config);
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    t.on_change(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    let silent = |name: &str, run: &dyn Fn()| {
        let before = count.load(Ordering::SeqCst);
        run();
        assert!(
            count.load(Ordering::SeqCst) > before,
            "{name} stayed silent"
        );
    };
    silent("set_tick", &|| t.set_tick(DEV, Kind::Axis, 1, true));
    silent("set_device", &|| t.set_device(DEV, true));
    silent("set_oos", &|| t.set_oos(DEV, true));
    silent("set_hidhide", &|| t.set_hidhide(true));
    silent("set_screen_saver", &|| t.set_screen_saver(true));
    silent("set_window", &|| t.set_window(true));
    silent("set_timing", &|| t.set_timing(true));
    silent("set_response", &|| {
        t.set_response(ResponsePart::ALL[0], true)
    });
    silent("set_response_all", &|| t.set_response_all(true));
    silent("set_osc", &|| t.set_osc(OscArea::Inputs, true));
    silent("set_osc_all", &|| t.set_osc_all(true));
    silent("set_memory", &|| t.set_memory(MemoryPart::ALL[0], true));
    silent("set_memory_all", &|| t.set_memory_all(true));
    silent("set_qt_category", &|| {
        t.set_qt_category(QtCategory::ALL[0], true)
    });
    silent("set_qt_categories_all", &|| t.set_qt_categories_all(true));
    silent("set_row", &|| t.set_row(Row::ALL[0], true));
    silent("set_axis_rate", &|| {
        assert_eq!(t.set_axis_rate(2.0), "");
    });
    silent("set_keep_on", &|| t.set_keep_on(true));
    // The same through the category names the API uses.
    for category in t.categories() {
        silent(&category.name, &|| {
            assert!(t.set_category(&category.name, !category.ticked));
        });
    }
}

/// A new setter cannot stay silent: every `pub fn set_*` of the files that hold the Trace tab's
/// settings ends with `run_hooks` (the Qt rules flag, which is no tab setting, and `set_category`, which calls the others, are
/// left out).
#[test]
fn no_setter_is_written_without_the_change_hook() {
    for (file, source) in [
        ("switches.rs", include_str!("switches.rs")),
        ("rows.rs", include_str!("rows.rs")),
        ("storage.rs", include_str!("storage.rs")),
    ] {
        for part in source.split("pub fn set_").skip(1) {
            let name: String = part.chars().take_while(|c| *c != '(').collect();
            if name == "qt_rules_outside" || name == "category" {
                continue;
            }
            // The body runs to the next public function (or the end of the impl).
            let body = part.split("\n    pub fn ").next().unwrap_or(part);
            assert!(
                body.contains("run_hooks"),
                "{file}: set_{name} does not run the change hooks"
            );
        }
    }
}

// --- what is selected, in words (01 S185) ---

/// Every row the category list names has a label in the snapshot line; a row that declares
/// itself in `categories()` but not in `selected_labels()` fails here. Fails on the old code:
/// the snapshot named five fixed rows and left out Out-of-step, Response Times, Memory, Qt
/// categories and the newer rows.
#[test]
fn every_row_names_itself_in_the_selected_labels() {
    let (t, _c, _d) = make("labels");
    assert!(t.selected_labels().is_empty());
    let categories = t.categories();
    let leaves = categories
        .iter()
        .filter(|c| {
            !categories
                .iter()
                .any(|o| o.name.starts_with(&format!("{}/", c.name)))
        })
        .count();
    for category in &categories {
        assert!(t.set_category(&category.name, true));
    }
    t.set_oos(DEV, true);
    let labels = t.selected_labels();
    assert_eq!(labels.len(), leaves + 1, "{labels:?}");
    assert!(labels.contains(&"Out-of-step check (1)".to_owned()));
    assert!(labels.contains(&"Path".to_owned()));
    assert!(labels.contains(&"Response Times: Devices".to_owned()));
    assert!(labels.contains(&"Memory: Process".to_owned()));
    assert!(labels.contains(&"Qt categories: Speed".to_owned()));
    assert!(labels.contains(&"OSC Inputs".to_owned()));
}

/// The device count has both kinds: a device with settings that is not plugged in counts as
/// "not plugged in" (the status bar said "0 devices" while the snapshot said 1). An
/// Out-of-step-only device counts too; clearing every setting removes it.
#[test]
fn the_device_count_says_plugged_in_and_not() {
    let (t, _c, _d) = make("counts");
    assert_eq!(t.device_counts(&[]), DeviceCounts::default());
    t.set_device(DEV, true);
    t.set_oos(DEV + 1, true);
    t.set_tick(DEV + 2, Kind::Button, 3, true);
    assert_eq!(t.settings_devices(), vec![DEV, DEV + 1, DEV + 2]);
    let counts = t.device_counts(&[DEV, DEV + 9]);
    assert_eq!(
        counts,
        DeviceCounts {
            plugged: 1,
            unplugged: 2
        }
    );
    assert_eq!(counts.text(), "1 plugged in · 2 not plugged in");
    t.set_device(DEV, false);
    t.set_oos(DEV + 1, false);
    t.set_tick(DEV + 2, Kind::Button, 3, false);
    assert!(t.settings_devices().is_empty());
}
