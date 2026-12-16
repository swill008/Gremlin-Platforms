// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab rules against golden.json: what the real Python models
//! (`testdata/frozen_trace_model.py`, a copy of `gremlin/ui/trace_model.py`) did for the same
//! scripted scenarios over a fake `gremlin.trace` (`testdata/gen_golden.py` rewrites the file).
//!
//! NOTE: golden.json was EXTENDED BY HAND for the Response Times row (gripe 16): the "response"
//! tree rows and the "Response Times" point were added to the expected tree and Points lists
//! without running `gen_golden.py`, because the frozen Python model has no such row. Running the
//! generator again would drop them; add them to the generator first.

use super::*;
use gremlin_core::references::control_word;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Mutex;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("golden.json")
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[derive(Default)]
struct State {
    enabled: bool,
    since: Option<f64>,
    now: f64,
    notice: String,
    lines: Vec<Line>,
    version: i64,
    size: u64,
    main: bool,
    /// `None`: no older copy; `Some(None)`: there, but its size can't be read.
    older: Option<Option<u64>>,
    max_mb: i64,
    axis_rate: f64,
    keep_on: bool,
    ticks: HashMap<String, Ticks>,
    oos: BTreeSet<String>,
    hidhide: bool,
    ss: bool,
    window: bool,
    timing: bool,
    osc: BTreeSet<String>,
    clear_error: String,
    devices: Vec<Device>,
    targets: HashMap<String, HashMap<(String, i32), String>>,
    calls: Vec<Value>,
    fired: bool,
}

struct Fake {
    state: Mutex<State>,
}

impl Fake {
    fn new() -> Fake {
        Fake {
            state: Mutex::new(State {
                now: 1000.0,
                max_mb: 5,
                axis_rate: 10.0,
                ..State::default()
            }),
        }
    }
}

fn line_of(v: &Value) -> Line {
    (
        str_of(&v[0]).into(),
        str_of(&v[1]).into(),
        str_of(&v[2]).into(),
        str_of(&v[3]).into(),
        v[4].as_bool().unwrap(),
    )
}

impl TraceEnv for Fake {
    fn enabled(&self) -> bool {
        self.state.lock().unwrap().enabled
    }
    fn set_enabled(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_enabled", on]));
        st.enabled = on;
        st.since = if on { Some(st.now) } else { None };
        st.fired = true;
    }
    fn since(&self) -> Option<f64> {
        self.state.lock().unwrap().since
    }
    fn now(&self) -> f64 {
        self.state.lock().unwrap().now
    }
    fn local_hms(&self, t: f64) -> String {
        format!("T{t:.0}")
    }
    fn notice(&self) -> String {
        self.state.lock().unwrap().notice.clone()
    }
    fn clear_notice(&self) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["clear_notice"]));
        st.notice.clear();
    }
    fn file_size(&self) -> u64 {
        self.state.lock().unwrap().size
    }
    fn file_path(&self) -> String {
        "LOGS/trace.log".into()
    }
    fn main_is_file(&self) -> bool {
        self.state.lock().unwrap().main
    }
    fn older_is_file(&self) -> bool {
        self.state.lock().unwrap().older.is_some()
    }
    fn older_size(&self) -> Option<u64> {
        self.state.lock().unwrap().older.flatten()
    }
    fn max_mb(&self) -> i64 {
        self.state.lock().unwrap().max_mb
    }
    fn axis_rate(&self) -> f64 {
        self.state.lock().unwrap().axis_rate
    }
    fn version(&self) -> i64 {
        self.state.lock().unwrap().version
    }
    fn lines(&self) -> Vec<Line> {
        self.state.lock().unwrap().lines.clone()
    }
    fn keep_on(&self) -> bool {
        self.state.lock().unwrap().keep_on
    }
    // Response Times (gripe 16): golden.json carries its rows (all unticked); no scenario
    // ticks them, so they only answer.
    fn response_ticked(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_response(&self, _part: &str, _on: bool) {}
    fn set_response_all(&self, _on: bool) {}
    fn set_keep_on(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_keep_on", on]));
        st.keep_on = on;
    }
    fn connected_devices(&self) -> Vec<Device> {
        self.state.lock().unwrap().devices.clone()
    }
    fn targets(&self, device: &str) -> HashMap<(String, i32), String> {
        self.state
            .lock()
            .unwrap()
            .targets
            .get(device)
            .cloned()
            .unwrap_or_default()
    }
    fn device_ticks(&self, device: &str) -> Ticks {
        self.state
            .lock()
            .unwrap()
            .ticks
            .get(device)
            .cloned()
            .unwrap_or_default()
    }
    fn oos_ticked(&self, device: &str) -> bool {
        self.state.lock().unwrap().oos.contains(device)
    }
    fn hidhide_ticked(&self) -> bool {
        self.state.lock().unwrap().hidhide
    }
    fn screen_saver_ticked(&self) -> bool {
        self.state.lock().unwrap().ss
    }
    fn window_ticked(&self) -> bool {
        self.state.lock().unwrap().window
    }
    fn timing_ticked(&self) -> bool {
        self.state.lock().unwrap().timing
    }
    fn osc_ticked(&self) -> Vec<String> {
        let st = self.state.lock().unwrap();
        OSC_AREAS
            .iter()
            .filter(|(a, _)| st.osc.contains(*a))
            .map(|(a, _)| a.to_string())
            .collect()
    }
    fn set_device(&self, device: &str, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_device", device, on]));
        let row = st.ticks.entry(device.into()).or_default();
        row.all = on;
        if !on {
            row.axis.clear();
            row.button.clear();
            row.hat.clear();
        }
    }
    fn set_tick(&self, device: &str, kind: &str, index: i32, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_tick", device, kind, index, on]));
        let row = st.ticks.entry(device.into()).or_default();
        let set = match kind {
            "axis" => &mut row.axis,
            "button" => &mut row.button,
            _ => &mut row.hat,
        };
        if on {
            set.insert(index);
        } else {
            set.remove(&index);
        }
    }
    fn set_oos(&self, device: &str, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_oos", device, on]));
        if on {
            st.oos.insert(device.into());
        } else {
            st.oos.remove(device);
        }
    }
    fn set_hidhide(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_hidhide", on]));
        st.hidhide = on;
    }
    fn set_screen_saver(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_screen_saver", on]));
        st.ss = on;
    }
    fn set_window(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_window", on]));
        st.window = on;
    }
    fn set_timing(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_timing", on]));
        st.timing = on;
    }
    fn set_osc(&self, area: &str, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_osc", area, on]));
        if on {
            st.osc.insert(area.into());
        } else {
            st.osc.remove(area);
        }
    }
    fn set_osc_all(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_osc_all", on]));
        st.osc = if on {
            OSC_AREAS.iter().map(|(a, _)| a.to_string()).collect()
        } else {
            BTreeSet::new()
        };
    }
    fn clear_view(&self) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["clear_view"]));
        st.lines.clear();
        st.version += 1;
    }
    fn clear_file(&self) -> String {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["clear_file"]));
        if !st.clear_error.is_empty() {
            return st.clear_error.clone();
        }
        st.lines.clear();
        st.version += 1;
        st.size = 0;
        st.main = false;
        st.older = None;
        String::new()
    }
    fn set_max_mb(&self, text: &str) -> String {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_max_mb", text]));
        match text.parse::<i64>() {
            Err(_) => "Max size must be a whole number of MB.".into(),
            Ok(n) if !(1..=1000).contains(&n) => "Max size must be 1 to 1000 MB.".into(),
            Ok(n) => {
                st.max_mb = n;
                String::new()
            }
        }
    }
    fn set_axis_rate(&self, text: &str) -> String {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_axis_rate", text]));
        match text.parse::<f64>() {
            Err(_) => "Axis lines must be a number per second.".into(),
            Ok(r) if !(0.1..=50.0).contains(&r) => {
                "Axis lines must be 0.1 to 50 per second.".into()
            }
            Ok(r) => {
                st.axis_rate = r;
                String::new()
            }
        }
    }
}

fn env_op(fake: &Fake, op: &[Value]) -> bool {
    let mut st = fake.state.lock().unwrap();
    match str_of(&op[0]) {
        "devices" => {
            st.devices = op[1]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| Device {
                    uid: str_of(&d[0]).into(),
                    name: str_of(&d[1]).into(),
                    axes: d[2]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| {
                            let n = a.as_i64().unwrap();
                            (n as i32, control_word("", "axis", &n.to_string()))
                        })
                        .collect(),
                    buttons: d[3].as_i64().unwrap() as i32,
                    hats: d[4].as_i64().unwrap() as i32,
                })
                .collect();
        }
        "targets" => {
            let map = op[2]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    let (kind, index) = k.split_once(':').unwrap();
                    (
                        (kind.to_string(), index.parse().unwrap()),
                        str_of(v).to_string(),
                    )
                })
                .collect();
            st.targets.insert(str_of(&op[1]).into(), map);
        }
        "lines" => {
            st.lines
                .extend(op[1].as_array().unwrap().iter().map(line_of));
            st.version += 1;
        }
        "lines_set" => {
            st.lines = op[1].as_array().unwrap().iter().map(line_of).collect();
            st.version += 1;
        }
        "file" => {
            let spec = op[1].as_object().unwrap();
            if let Some(v) = spec.get("main") {
                st.main = v.as_bool().unwrap();
            }
            if let Some(v) = spec.get("size") {
                st.size = v.as_u64().unwrap();
            }
            if let Some(v) = spec.get("older") {
                st.older = match v {
                    Value::Null => None,
                    Value::String(_) => Some(None),
                    n => Some(Some(n.as_u64().unwrap())),
                };
            }
        }
        "env" => match (str_of(&op[1]), &op[2]) {
            ("now", v) => st.now = v.as_f64().unwrap(),
            ("notice", v) => st.notice = str_of(v).into(),
            ("size", v) => st.size = v.as_u64().unwrap(),
            ("axis_rate", v) => st.axis_rate = v.as_f64().unwrap(),
            ("clear_error", v) => st.clear_error = str_of(v).into(),
            other => panic!("{other:?}"),
        },
        "fire" => st.fired = true,
        _ => return false,
    }
    true
}

fn model_op(prefix: &str, op: &ModelOp) -> Value {
    match op {
        ModelOp::DataChanged { first, last } => json!([format!("{prefix}.data"), first, last]),
        ModelOp::Remove { first, last } => json!([format!("{prefix}.remove"), first, last]),
        ModelOp::Insert { first, last } => json!([format!("{prefix}.insert"), first, last]),
        ModelOp::Reset => json!([format!("{prefix}.reset")]),
    }
}

fn view_state(view: &TraceView) -> Value {
    let tree: Vec<Value> = view
        .tree()
        .rows()
        .iter()
        .map(|r| {
            json!([
                r.kind, r.text, r.target, r.check, r.count, r.expanded, r.device, r.control,
                r.index
            ])
        })
        .collect();
    let lines: Vec<Value> = view
        .lines()
        .rows
        .iter()
        .map(|r| json!([r.0, r.1, r.2, r.3, r.4]))
        .collect();
    json!({
        "tracing": view.tracing(), "keepOn": view.keep_on(), "sinceText": view.since_text(),
        "notice": view.notice(), "hidhide": view.hidhide(), "deviceCount": view.device_count(),
        "controlCount": view.control_count(), "lineCount": view.line_count(),
        "shownCount": view.shown_count(), "fileText": view.file_text(),
        "fileDetail": view.file_detail(), "hasFile": view.has_file(),
        "clearError": view.clear_error(), "maxMbChoices": view.max_mb_choices(),
        "maxMbText": view.max_mb_text(), "maxMb": view.max_mb(),
        "maxMbError": view.max_mb_error(), "axisRateChoices": view.axis_rate_choices(),
        "axisRateText": view.axis_rate_text(), "axisRateError": view.axis_rate_error(),
        "pointNames": view.point_names(), "points": view.points(),
        "pointsText": view.points_text(), "find": view.find(),
        "warningsOnly": view.warnings_only(), "tree": tree, "lines": lines,
    })
}

#[test]
fn trace_view_matches_python() {
    let golden = golden();
    for scenario in golden["view"].as_array().unwrap() {
        let name = str_of(&scenario["name"]);
        let fake = Arc::new(Fake::new());
        let mut view = TraceView::new(fake.clone());
        let switch = TraceSwitch::new(fake.clone());
        view.take_events();
        for (n, (op, step)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["steps"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            let mut result = Value::Null;
            if !env_op(&fake, op) {
                match (str_of(&op[0]), op.get(1), op.get(2)) {
                    ("set", Some(name), Some(v)) => match str_of(name) {
                        "tracing" => view.set_tracing(v.as_bool().unwrap()),
                        "keepOn" => view.set_keep_on(v.as_bool().unwrap()),
                        "find" => view.set_find(str_of(v)),
                        "warningsOnly" => view.set_warnings_only(v.as_bool().unwrap()),
                        other => panic!("{other}"),
                    },
                    ("switch", Some(Value::String(what)), v) => {
                        if what == "on" {
                            switch.set_on(v.unwrap().as_bool().unwrap());
                        } else {
                            switch.toggle();
                        }
                    }
                    ("noticeLine", ..) => result = json!(view.notice_line()),
                    ("copyShown", ..) => result = json!(view.shown_text()),
                    ("showFile", ..) => result = json!(view.show_file_target()),
                    ("refresh", ..) => view.refresh(),
                    ("reloadTree", ..) => view.reload_tree(),
                    ("toggleOpen", Some(d), _) => view.toggle_open(str_of(d)),
                    ("setDevice", Some(d), Some(on)) => {
                        view.set_device(str_of(d), on.as_bool().unwrap())
                    }
                    ("setTick", ..) => view.set_tick(
                        str_of(&op[1]),
                        str_of(&op[2]),
                        op[3].as_i64().unwrap() as i32,
                        op[4].as_bool().unwrap(),
                    ),
                    ("setOutOfStep", Some(d), Some(on)) => {
                        view.set_out_of_step(str_of(d), on.as_bool().unwrap())
                    }
                    ("setHidhide", Some(on), _) => view.set_hidhide(on.as_bool().unwrap()),
                    ("setScreenSaver", Some(on), _) => view.set_screen_saver(on.as_bool().unwrap()),
                    ("setWindow", Some(on), _) => view.set_window(on.as_bool().unwrap()),
                    ("setTiming", Some(on), _) => view.set_timing(on.as_bool().unwrap()),
                    ("setOsc", Some(a), Some(on)) => view.set_osc(str_of(a), on.as_bool().unwrap()),
                    ("setOscAll", Some(on), _) => view.set_osc_all(on.as_bool().unwrap()),
                    ("setPoint", Some(p), Some(on)) => {
                        view.set_point(str_of(p), on.as_bool().unwrap())
                    }
                    ("dismissNotice", ..) => view.dismiss_notice(),
                    ("clearView", ..) => view.clear_view(),
                    ("clearFile", ..) => view.clear_file(),
                    ("dismissClearError", ..) => view.dismiss_clear_error(),
                    ("setMaxMb", Some(t), _) => view.set_max_mb_text(str_of(t)),
                    ("setAxisRate", Some(t), _) => view.set_axis_rate_text(str_of(t)),
                    other => panic!("{other:?}"),
                }
            }
            // The trace owner calls its hooks inside the setter that changed tracing.
            let mut events: Vec<Value> = Vec::new();
            let fired = std::mem::take(&mut fake.state.lock().unwrap().fired);
            if fired {
                view.switched();
            }
            for event in view.take_events() {
                events.push(match event {
                    Event::Changed => json!("view.changed"),
                    Event::LinesAdded => json!("linesAdded"),
                    Event::Tree(op) => model_op("tree", &op),
                    Event::Lines(op) => model_op("lines", &op),
                });
            }
            if fired {
                events.push(json!("switch.changed"));
            }
            let at = format!("{name} step {n} {op:?}");
            assert_eq!(json!(events), step["events"], "events: {at}");
            assert_eq!(view_state(&view), step["state"], "state: {at}");
            assert_eq!(result, step["result"], "result: {at}");
            let calls = std::mem::take(&mut fake.state.lock().unwrap().calls);
            assert_eq!(json!(calls), step["calls"], "calls: {at}");
            assert_eq!(json!(switch.on()), step["switch"], "switch: {at}");
        }
    }
}

#[test]
fn program_snapshot_matches_python() {
    let golden = golden();
    for case in golden["snapshot"].as_array().unwrap() {
        let c = &case["case"];
        let flags: Vec<&str> = c["flags"].as_array().unwrap().iter().map(str_of).collect();
        let has_profile = c["has_profile"].as_bool().unwrap();
        let info = ProgramInfo {
            version: str_of(&c["version"]).into(),
            build: str_of(&c["build"]).into(),
            profile_path: has_profile.then(|| c["fpath"].as_str().unwrap_or("").to_string()),
            run_hint: c["run_hint"].as_bool(),
            profile_running: has_profile && c["running_profile"].as_bool().unwrap(),
            log_when_not_responding: c["wnr"] == json!(true),
            log_level: c["level"].as_str().map(str::to_string),
            ticked_devices: c["devices"].as_u64().unwrap() as usize,
            hidhide: flags.contains(&"hidhide"),
            screen_saver: flags.contains(&"ss"),
            window: flags.contains(&"window"),
            timing: flags.contains(&"timing"),
            osc: c["osc"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| str_of(a).to_string())
                .collect(),
            keep_on: c["keep"].as_bool().unwrap(),
        };
        assert_eq!(json!(program_snapshot(&info)), case["lines"], "{c}");
    }
}

#[test]
fn texts_match_python() {
    let golden = golden();
    let pure = &golden["pure"];
    for row in pure["size"].as_array().unwrap() {
        assert_eq!(json!(size_text(row[0].as_u64().unwrap())), row[1], "{row}");
    }
    for row in pure["running"].as_array().unwrap() {
        assert_eq!(
            json!(running_text(row[0].as_f64().unwrap())),
            row[1],
            "{row}"
        );
    }
    for row in pure["check"].as_array().unwrap() {
        let (n, t) = (row[0].as_i64().unwrap(), row[1].as_i64().unwrap());
        assert_eq!(json!(check(n, t)), row[2], "{row}");
    }
}

#[test]
fn format_g_is_python_g() {
    assert_eq!(format_g(10.0), "10");
    assert_eq!(format_g(0.25), "0.25");
    assert_eq!(format_g(0.1), "0.1");
    assert_eq!(format_g(1234567.0), "1.23457e+06");
    assert_eq!(format_g(0.00001234), "1.234e-05");
    assert_eq!(format_g(100000.0), "100000");
    assert_eq!(format_g(0.0001), "0.0001");
    assert_eq!(format_g(999999.5), "1e+06");
}

#[test]
fn path_names_follow_pathlib() {
    assert_eq!(path_name("C:\\p\\My Profile.xml"), "My Profile.xml");
    assert_eq!(path_name("a/b/"), "b");
    assert_eq!(path_name("C:\\"), "");
}
