// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab rules against golden.json: what the old program models
//! (the old program's Trace model) did for the same
//! scripted scenarios over a fake of the old trace module (the file is kept by hand).
//!
//! NOTE: golden.json was EXTENDED BY HAND for the Response Times row (gripe 16): the "response"
//! tree rows and the "Response Times" point were added to the expected tree and Points lists
//! because the old program model had no such row. golden.json is kept by hand. The same was
//! done for the rows of 01 S225 (2026-12-22): every tree has the two new Response Times parts
//! ("0 of 9") and the seven rows last (all cleared), every Points list the seven names after
//! Memory, and each tree "data" change ends nine rows further on. And for the feature tour
//! (2026-12-23, D-TOUR-2026-12-23): the rows' shown names lost their notes (now tool tips,
//! 01 S146 (4)), the Out-of-step row reads "Out-of-step check", "(one older copy kept)" left
//! the file text, Points shows a count (S149 (1)), the Max size fields left the view (S149 (3);
//! the harness now sets the size on the fake directly, as Options › Logs would) and Show Trace
//! File's steps went (S149 (4)). The three snapshot cases changed only their line about the
//! Trace tab ("Selected on the Trace tab: ...", S185 (2), (3)), their inputs the one device
//! count and each selected row's own label.
//! The old model's `hasFile` became `canClear` (Clear Log empties trace.log only, S149 (5)): on
//! while trace.log is there and not empty, as the view's own rule reads it at each refresh. Of
//! the old `hasFile` values only switch_and_status steps 20 and 21 changed (trace.log missing,
//! only trace.log.1 there: nothing to clear).
//! And the one device count (S149 (2), S185 (3)): a plugged-in stick counts while it has any
//! trace setting, its Out-of-step check included, so the tree scenario's steps 22-24 (dev-a
//! cleared but its Out-of-step check still on) count 3 devices, not 2. The fake asks a real
//! tracer which devices have trace settings and how they count (`State::tracer`), so it holds
//! no copy of the trace's rule.

use super::*;
use gremlin_core::clock::SystemClock;
use gremlin_core::references::control_word;
use gremlin_core::trace::{DeviceKey, Kind, Row, Tracer};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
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
    memory: BTreeSet<String>,
    qt_categories: BTreeSet<String>,
    qt_outside: bool,
    rows: BTreeSet<String>,
    clear_error: String,
    /// The finished Clear Log's result, not taken yet (`take_clear_result`).
    cleared: Option<String>,
    /// Clear Log is left running: its result comes when the test says (the writer is busy).
    clear_later: bool,
    devices: Vec<Device>,
    targets: HashMap<String, HashMap<(String, i32), String>>,
    calls: Vec<Value>,
    fired: bool,
}

impl State {
    /// The fake's writer did the Clear Log it was asked for.
    fn finish_clear(&mut self) {
        if !self.clear_error.is_empty() {
            self.cleared = Some(self.clear_error.clone());
            return;
        }
        self.lines.clear();
        self.version += 1;
        self.size = 0;
        self.main = false;
        self.older = None;
        self.cleared = Some(String::new());
    }

    /// The fake's settings held by a real tracer, each uid with a key of its own (`uids[n]` is
    /// key `n + 1`): which devices have trace settings and how they count is the trace's own
    /// rule (`Tracer::settings_devices`, `Tracer::device_counts`), never a copy of it here.
    fn tracer(&self) -> (Tracer, Vec<String>) {
        let tracer = Tracer::new(Arc::new(SystemClock), None);
        let mut uids: Vec<String> = self.ticks.keys().chain(self.oos.iter()).cloned().collect();
        uids.sort();
        uids.dedup();
        for (n, uid) in uids.iter().enumerate() {
            let key = n as DeviceKey + 1;
            if let Some(ticks) = self.ticks.get(uid) {
                if ticks.all {
                    tracer.set_device(key, true);
                }
                for (kind, set) in [
                    (Kind::Axis, &ticks.axis),
                    (Kind::Button, &ticks.button),
                    (Kind::Hat, &ticks.hat),
                ] {
                    for index in set.iter().filter_map(|i| u32::try_from(*i).ok()) {
                        tracer.set_tick(key, kind, index, true);
                    }
                }
            }
            if self.oos.contains(uid) {
                tracer.set_oos(key, true);
            }
        }
        (tracer, uids)
    }
}

/// The key `State::tracer` gave a uid.
fn key_of(uids: &[String], uid: &str) -> Option<DeviceKey> {
    uids.iter()
        .position(|u| u == uid)
        .map(|n| n as DeviceKey + 1)
}

type Hook = Arc<dyn Fn() + Send + Sync>;

struct Fake {
    state: Mutex<State>,
    /// The change hooks: the trace calls them inside every setter; the fake does in the device
    /// setters, with the state free.
    hooks: Mutex<Vec<Hook>>,
    /// How many times the list was built (each build asks for the devices once).
    builds: AtomicUsize,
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
            hooks: Mutex::new(Vec::new()),
            builds: AtomicUsize::new(0),
        }
    }

    fn on_change(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.hooks.lock().unwrap().push(Arc::new(hook));
    }

    fn changed(&self) {
        let hooks = self.hooks.lock().unwrap().clone();
        for hook in hooks {
            hook();
        }
    }

    fn builds(&self) -> usize {
        self.builds.load(Ordering::SeqCst)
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
    // Response Times (gripe 16): golden.json carries its rows (all cleared); no scenario
    // ticks them, so they only answer.
    fn response_ticked(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_response(&self, _part: &str, _on: bool) {}
    fn set_response_all(&self, _on: bool) {}
    // Memory and Qt categories rows (01 S219): golden.json carries them cleared; the tests
    // below tick them.
    fn memory_ticked(&self) -> Vec<String> {
        let st = self.state.lock().unwrap();
        MEMORY_PARTS
            .iter()
            .filter(|(k, _)| st.memory.contains(*k))
            .map(|(k, _)| k.to_string())
            .collect()
    }
    fn set_memory(&self, part: &str, on: bool) {
        let mut st = self.state.lock().unwrap();
        if on {
            st.memory.insert(part.into());
        } else {
            st.memory.remove(part);
        }
    }
    fn set_memory_all(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.memory = if on {
            MEMORY_PARTS.iter().map(|(k, _)| k.to_string()).collect()
        } else {
            BTreeSet::new()
        };
    }
    fn qt_categories_ticked(&self) -> Vec<String> {
        let st = self.state.lock().unwrap();
        QT_CATEGORIES
            .iter()
            .filter(|(k, _)| st.qt_categories.contains(*k))
            .map(|(k, _)| k.to_string())
            .collect()
    }
    fn set_qt_category(&self, category: &str, on: bool) {
        let mut st = self.state.lock().unwrap();
        if on {
            st.qt_categories.insert(category.into());
        } else {
            st.qt_categories.remove(category);
        }
    }
    fn set_qt_categories_all(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.qt_categories = if on {
            QT_CATEGORIES.iter().map(|(k, _)| k.to_string()).collect()
        } else {
            BTreeSet::new()
        };
    }
    fn qt_rules_outside(&self) -> bool {
        self.state.lock().unwrap().qt_outside
    }
    // The seven rows of 01 S225: golden.json carries them cleared; the tests below tick them.
    fn rows_ticked(&self) -> Vec<String> {
        let st = self.state.lock().unwrap();
        Row::ALL
            .iter()
            .filter(|r| st.rows.contains(r.key()))
            .map(|r| r.key().to_string())
            .collect()
    }
    fn set_row(&self, row: &str, on: bool) {
        if Row::from_key(row).is_none() {
            return;
        }
        let mut st = self.state.lock().unwrap();
        if on {
            st.rows.insert(row.into());
        } else {
            st.rows.remove(row);
        }
    }
    fn set_keep_on(&self, on: bool) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["set_keep_on", on]));
        st.keep_on = on;
    }
    /// As the port gives them (in the port's order, plugged in first): a device not plugged in
    /// is listed while it has trace settings, by the trace's own rule.
    fn connected_devices(&self) -> Vec<Device> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        let st = self.state.lock().unwrap();
        let (tracer, uids) = st.tracer();
        let with = tracer.settings_devices();
        st.devices
            .iter()
            .filter(|d| d.connected || key_of(&uids, &d.uid).is_some_and(|k| with.contains(&k)))
            .cloned()
            .collect()
    }
    fn device_counts(&self, plugged: &[String]) -> DeviceCounts {
        let (tracer, uids) = self.state.lock().unwrap().tracer();
        let plugged: Vec<DeviceKey> = plugged.iter().filter_map(|p| key_of(&uids, p)).collect();
        tracer.device_counts(&plugged)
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
        {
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
        self.changed();
    }
    fn set_tick(&self, device: &str, kind: &str, index: i32, on: bool) {
        {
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
        self.changed();
    }
    fn set_oos(&self, device: &str, on: bool) {
        {
            let mut st = self.state.lock().unwrap();
            st.calls.push(json!(["set_oos", device, on]));
            if on {
                st.oos.insert(device.into());
            } else {
                st.oos.remove(device);
            }
        }
        self.changed();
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
    fn clear_file(&self) {
        let mut st = self.state.lock().unwrap();
        st.calls.push(json!(["clear_file"]));
        if !st.clear_later {
            st.finish_clear();
        }
    }
    fn take_clear_result(&self) -> Option<String> {
        self.state.lock().unwrap().cleared.take()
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

impl Fake {
    /// The trace size as Options › Logs sets it (no longer a Trace tab field).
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
                    connected: true,
                    last_seen: None,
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
        "notice": view.notice(), "hidhide": view.hidhide(),
        "deviceCount": view.tree().counts().plugged,
        "controlCount": view.control_count(), "lineCount": view.line_count(),
        "shownCount": view.shown_count(), "fileText": view.file_text(),
        "fileDetail": view.file_detail(), "canClear": view.can_clear(),
        "clearError": view.clear_error(), "axisRateChoices": view.axis_rate_choices(),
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
                    ("setMaxMb", Some(t), _) => {
                        // Options › Logs sets the size; the tab reads it at its next refresh.
                        fake.set_max_mb(&typed(str_of(t), "MB"));
                        view.refresh();
                    }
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

/// The Program section against the old program's three cases. Only the line about the Trace tab
/// changed: "Selected on the Trace tab: <the one device count>, <each selected row's own
/// label>" (01 S185 (2), (3)), from the count and the labels the program gives (was "Trace rows
/// selected: N device(s), ..." from five fixed rows).
#[test]
fn program_snapshot_matches_python() {
    let golden = golden();
    for case in golden["snapshot"].as_array().unwrap() {
        let c = &case["case"];
        let has_profile = c["has_profile"].as_bool().unwrap();
        let count = |kind: &str| c["devices"][kind].as_u64().unwrap() as usize;
        let info = ProgramInfo {
            version: str_of(&c["version"]).into(),
            build: str_of(&c["build"]).into(),
            profile_path: has_profile.then(|| c["fpath"].as_str().unwrap_or("").to_string()),
            run_hint: c["run_hint"].as_bool(),
            profile_running: has_profile && c["running_profile"].as_bool().unwrap(),
            log_when_not_responding: c["wnr"] == json!(true),
            log_level: c["level"].as_str().map(str::to_string),
            devices: DeviceCounts {
                plugged: count("plugged"),
                unplugged: count("unplugged"),
            },
            selected: c["selected"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| str_of(s).to_string())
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

/// The Memory and Qt categories rows (after the Response Times parts, before the rows of
/// 01 S225): `(kind, text, check, count, control)`.
fn memory_rows(view: &TraceView) -> Vec<(String, String, i32, String, String)> {
    rows_from(view, "memory")
        .into_iter()
        .take_while(|r| r.0 != "trace-row")
        .collect()
}

fn row(
    kind: &str,
    text: &str,
    check: i32,
    count: &str,
    control: &str,
) -> (String, String, i32, String, String) {
    (
        kind.into(),
        text.into(),
        check,
        count.into(),
        control.into(),
    )
}

#[test]
fn the_memory_and_qt_categories_rows_follow_the_picture() {
    let fake = Arc::new(Fake::new());
    let view = TraceView::new(fake);
    // Picture trace-tab-memory-and-qt-rows.png: both rows directly after the Response Times
    // parts, nothing selected.
    assert_eq!(
        memory_rows(&view),
        vec![
            row("memory", "Memory", 0, "0 of 4", ""),
            row("memory-part", "Process", 0, "", "process"),
            row("memory-part", "Windows", 0, "", "windows"),
            row("memory-part", "Breakdown", 0, "", "breakdown"),
            row("memory-part", "QML objects", 0, "", "qml-objects"),
            row("qt-categories", "Qt categories", 0, "0 of 2", ""),
            row("qt-category", "Memory", 0, "", "memory"),
            row("qt-category", "Speed", 0, "", "speed"),
        ]
    );
    let rows = view.tree().rows();
    let last_response = rows
        .iter()
        .rposition(|r| r.kind == "response-part")
        .unwrap();
    assert_eq!(rows[last_response + 1].kind, "memory");
}

#[test]
fn ticking_the_rows_changes_their_state_and_count() {
    let fake = Arc::new(Fake::new());
    let mut view = TraceView::new(fake);
    view.set_memory("windows", true);
    view.set_memory("qml-objects", true);
    view.set_qt_category("speed", true);
    let rows = memory_rows(&view);
    assert_eq!(rows[0], row("memory", "Memory", check(2, 4), "2 of 4", ""));
    assert_eq!(rows[2].2, 2);
    assert_eq!(rows[1].2, 0);
    assert_eq!(rows[4].2, 2);
    assert_eq!(
        rows[5],
        row("qt-categories", "Qt categories", check(1, 2), "1 of 2", "")
    );
    assert_eq!((rows[6].2, rows[7].2), (0, 2));
    view.set_memory_all(true);
    view.set_qt_categories_all(true);
    let rows = memory_rows(&view);
    assert_eq!((rows[0].2, rows[0].3.as_str()), (2, "4 of 4"));
    assert_eq!((rows[5].2, rows[5].3.as_str()), (2, "2 of 2"));
    view.set_memory_all(false);
    view.set_qt_categories_all(false);
    assert_eq!(memory_rows(&view)[0].3, "0 of 4");
}

#[test]
fn the_points_filter_has_memory_after_response_times() {
    let names: Vec<&str> = POINTS.iter().map(|(n, _)| *n).collect();
    let at = names.iter().position(|n| *n == "Response Times").unwrap();
    assert_eq!(names[at + 1], "Memory");
    assert_eq!(POINTS[at + 1].1, &["MEMORY"]);
}

#[test]
fn the_view_says_when_qt_rules_are_set_outside() {
    let fake = Arc::new(Fake::new());
    let view = TraceView::new(fake.clone());
    assert!(!view.qt_rules_outside());
    fake.state.lock().unwrap().qt_outside = true;
    assert!(view.qt_rules_outside());
}

/// The tree rows from the first row of `kind` on: `(kind, text, check, count, control)`.
fn rows_from(view: &TraceView, kind: &str) -> Vec<(String, String, i32, String, String)> {
    let rows = view.tree().rows();
    let from = rows.iter().position(|r| r.kind == kind).expect("row");
    rows[from..]
        .iter()
        .map(|r| {
            (
                r.kind.clone(),
                r.text.clone(),
                r.check,
                r.count.clone(),
                r.control.clone(),
            )
        })
        .collect()
}

#[test]
fn the_seven_rows_come_last_unticked_as_the_picture() {
    // 01 S225, picture trace-tab-future-rows.png: after the Qt categories row, one tick each,
    // their names only, nothing selected.
    let view = TraceView::new(Arc::new(Fake::new()));
    let after_qt = rows_from(&view, "qt-categories");
    assert_eq!(
        after_qt[3..],
        [
            row("trace-row", "API", 0, "", "api"),
            row("trace-row", "Redraws", 0, "", "redraws"),
            row("trace-row", "Path", 0, "", "path"),
            row("trace-row", "User actions", 0, "", "user-actions"),
            row("trace-row", "System", 0, "", "system"),
            row("trace-row", "Plugin activity", 0, "", "plugin-activity"),
            row("trace-row", "Files", 0, "", "files"),
        ]
    );
    assert_eq!(after_qt[2], row("qt-category", "Speed", 0, "", "speed"));
}

#[test]
fn ticking_one_of_the_seven_rows_ticks_that_row_only() {
    let fake = Arc::new(Fake::new());
    let mut view = TraceView::new(fake.clone());
    view.take_events();
    view.set_row("user-actions", true);
    view.set_row("files", true);
    view.set_row("nothing", true);
    assert_eq!(fake.rows_ticked(), ["user-actions", "files"]);
    let ticked: Vec<(String, i32)> = rows_from(&view, "trace-row")
        .into_iter()
        .map(|r| (r.4, r.2))
        .collect();
    assert_eq!(
        ticked,
        [
            ("api".to_string(), 0),
            ("redraws".to_string(), 0),
            ("path".to_string(), 0),
            ("user-actions".to_string(), 2),
            ("system".to_string(), 0),
            ("plugin-activity".to_string(), 0),
            ("files".to_string(), 2),
        ]
    );
    // The list is told the rows changed and the view is told something changed.
    let events = view.take_events();
    assert!(events.contains(&Event::Changed), "{events:?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Tree(ModelOp::DataChanged { .. }))),
        "{events:?}"
    );
    view.set_row("user-actions", false);
    view.set_row("files", false);
    assert!(rows_from(&view, "trace-row").iter().all(|r| r.2 == 0));
}

#[test]
fn the_response_times_row_has_the_two_new_ticks_after_live_log() {
    // 01 S225 (S229, S230): "0 of 9", Calls per window open and Startup after Live Log
    // (shown short, its note "(read and draw)" in the tool tip, S146 (4)).
    let view = TraceView::new(Arc::new(Fake::new()));
    let response = rows_from(&view, "response");
    assert_eq!(
        response[0],
        row("response", "Response Times", 0, "0 of 9", "")
    );
    assert_eq!(
        response[7..10],
        [
            row("response-part", "Live Log", 0, "", "live-log"),
            row(
                "response-part",
                "Calls per window open",
                0,
                "",
                "calls-per-window-open"
            ),
            row("response-part", "Startup", 0, "", "startup"),
        ]
    );
    assert_eq!(response[10].0, "memory");
    // The tree's parts are the trace owner's, in its order.
    let core: Vec<(&str, &str)> = gremlin_core::trace_response::Part::ALL
        .iter()
        .map(|p| (p.key(), p.name()))
        .collect();
    assert_eq!(RESPONSE_PARTS.to_vec(), core);
}

#[test]
fn the_points_menu_names_the_seven_rows_after_memory() {
    // 01 S225, picture trace-tab-future-rows.png: each new point by its row's name, after
    // Memory and before Out of step; each shows its row's point.
    let view = TraceView::new(Arc::new(Fake::new()));
    let names = view.point_names();
    let at = names.iter().position(|n| n == "Memory").unwrap();
    assert_eq!(
        names[at + 1..],
        [
            "API",
            "Redraws",
            "Path",
            "User actions",
            "System",
            "Plugin activity",
            "Files",
            "Out of step"
        ]
    );
    for (n, row) in Row::ALL.iter().enumerate() {
        assert_eq!(
            POINTS[at + 1 + n],
            (row.name(), &[row.point()][..]),
            "{row:?}"
        );
    }
    assert_eq!(view.points_text(), "All");
}

#[test]
fn each_new_points_choice_shows_and_hides_its_rows_lines() {
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.lines = Row::ALL
            .iter()
            .map(|r| {
                (
                    "12:00:00".to_string(),
                    "Main window".to_string(),
                    r.point().to_string(),
                    r.key().to_string(),
                    false,
                )
            })
            .collect();
        st.version = 1;
    }
    let mut view = TraceView::new(fake);
    view.refresh();
    assert_eq!(view.shown_count(), 7);
    for row in Row::ALL {
        view.set_point(row.name(), false);
        let shown: Vec<&str> = view.lines().rows.iter().map(|l| l.2.as_str()).collect();
        assert!(!shown.contains(&row.point()), "{row:?}: {shown:?}");
    }
    assert_eq!(view.shown_count(), 0);
    view.set_point("Redraws", true);
    let shown: Vec<&str> = view.lines().rows.iter().map(|l| l.2.as_str()).collect();
    assert_eq!(shown, ["FRAMES"]);
}

/// 01 S149 (5): Clear Log never waits for the trace's writer on the window's thread; the tab
/// shows the result at a refresh once the writer has done it (a failure in the tab, the lines
/// read again). Fails on the old code: the tab took the result from the call itself, so the
/// window's thread waited for the disk.
#[test]
fn clear_log_shows_its_result_when_the_writer_is_done() {
    let fake = Arc::new(Fake::new());
    {
        let mut st = fake.state.lock().unwrap();
        st.clear_later = true;
        st.clear_error = "trace.log: in use".into();
    }
    let mut view = TraceView::new(fake.clone());
    view.take_events();
    view.clear_file();
    assert_eq!(
        view.clear_error(),
        "",
        "nothing to show before the writer is done"
    );
    view.refresh();
    assert_eq!(view.clear_error(), "");
    fake.state.lock().unwrap().finish_clear();
    view.take_events();
    view.refresh();
    assert_eq!(view.clear_error(), "trace.log: in use");
    assert!(view.take_events().contains(&Event::Changed));
    // Shown once: the next refresh keeps it until it is dismissed.
    view.refresh();
    assert_eq!(view.clear_error(), "trace.log: in use");
    view.dismiss_clear_error();
    assert_eq!(view.clear_error(), "");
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

mod devices_follow;
#[cfg(feature = "qt_base")]
mod qt_model;
mod ring;
mod rows;
mod state_blocks;
