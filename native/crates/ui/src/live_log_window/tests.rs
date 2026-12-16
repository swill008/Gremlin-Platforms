// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader rules against golden.json: what the real Python models
//! (`testdata/frozen_live_debug.py`, a copy of `gremlin/ui/live_debug.py`) did for the same
//! scripted scenarios over fakes (`testdata/gen_golden.py` rewrites the file).

use super::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const GOLDEN: &str = include_str!("testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("golden.json")
}

#[derive(Default)]
struct State {
    files: HashMap<String, (Vec<u8>, i64)>,
    feed: Vec<FeedEntry>,
    feed_calls: Vec<String>,
    cfg: HashMap<String, Value>,
    cfg_writes: Vec<Value>,
    running: bool,
    flushes: u64,
    clock: i64,
    errors: Vec<String>,
    handler: bool,
    im_on: bool,
    im_version: i64,
    im_entries: Vec<(bool, String)>,
}

#[derive(Default)]
struct Fake {
    state: Mutex<State>,
}

fn base(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or("").to_string()
}

impl LogEnv for Fake {
    fn logs_dir(&self) -> String {
        "LOGS".into()
    }
    fn activity_path(&self) -> String {
        join("LOGS", "logs.txt")
    }
    fn stat(&self, path: &str) -> Option<Stamp> {
        let st = self.state.lock().unwrap();
        st.files
            .get(&base(path))
            .map(|(bytes, m)| (bytes.len() as u64, *m))
    }
    fn is_file(&self, path: &str) -> bool {
        self.state.lock().unwrap().files.contains_key(&base(path))
    }
    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>> {
        let st = self.state.lock().unwrap();
        st.files
            .get(&base(path))
            .map(|(bytes, _)| bytes[offset as usize..].to_vec())
    }
    fn write_text(&self, path: &str, text: &str) -> bool {
        let mut st = self.state.lock().unwrap();
        st.clock += 1;
        let m = st.clock;
        st.files.insert(base(path), (text.as_bytes().to_vec(), m));
        true
    }
    fn local_file(&self, _url: &str) -> String {
        String::new()
    }
    fn load_choice(&self, name: &str) -> String {
        let st = self.state.lock().unwrap();
        match st.cfg.get(&format!("live-log-{name}")) {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        }
    }
    fn save_choice(&self, name: &str, value: &str) {
        let mut st = self.state.lock().unwrap();
        st.cfg
            .insert(format!("live-log-{name}"), json!(value.to_string()));
        st.cfg_writes
            .push(json!([format!("live-log-{name}"), value]));
    }
    fn start_empty(&self) -> bool {
        let st = self.state.lock().unwrap();
        matches!(st.cfg.get("live-start-empty"), Some(Value::Bool(true)))
    }
    fn set_start_empty(&self, value: bool) {
        let mut st = self.state.lock().unwrap();
        st.cfg.insert("live-start-empty".into(), json!(value));
        st.cfg_writes.push(json!(["live-start-empty", value]));
    }
    fn logging_on(&self) -> bool {
        let st = self.state.lock().unwrap();
        st.cfg.get("log-level") != Some(&json!("Off"))
    }
    fn profile_running(&self) -> bool {
        self.state.lock().unwrap().running
    }
    fn hms(&self) -> String {
        "12:34:56".into()
    }
    fn feed_last_seq(&self) -> u64 {
        self.state.lock().unwrap().feed.last().map_or(0, |e| e.seq)
    }
    fn feed_start(&self) {
        self.state.lock().unwrap().feed_calls.push("start".into());
    }
    fn feed_stop(&self) {
        self.state.lock().unwrap().feed_calls.push("stop".into());
    }
    fn feed_entries_after(&self, seq: u64) -> Vec<FeedEntry> {
        let st = self.state.lock().unwrap();
        st.feed.iter().filter(|e| e.seq > seq).cloned().collect()
    }
    fn feed_clear(&self) {
        let mut st = self.state.lock().unwrap();
        st.feed_calls.push("clear".into());
        st.feed.clear();
    }
    fn truncate_through_handler(&self, _key: &str, path: &str) -> bool {
        let mut st = self.state.lock().unwrap();
        if st.handler {
            st.files.insert(base(path), (Vec::new(), 1));
        }
        st.handler
    }
    fn write_empty(&self, path: &str) {
        let mut st = self.state.lock().unwrap();
        st.clock += 1;
        let m = st.clock;
        st.files.insert(base(path), (Vec::new(), m));
    }
    fn activity_flush(&self) {
        self.state.lock().unwrap().flushes += 1;
    }
    fn activity_empty(&self, path: &str) -> bool {
        self.write_empty(path);
        true
    }
    fn log_error(&self, text: &str) {
        self.state.lock().unwrap().errors.push(text.to_string());
    }
}

impl MonitorEnv for Fake {
    fn enabled(&self) -> bool {
        self.state.lock().unwrap().im_on
    }
    fn set_enabled(&self, on: bool) {
        self.state.lock().unwrap().im_on = on;
    }
    fn version(&self) -> i64 {
        self.state.lock().unwrap().im_version
    }
    fn entries(&self) -> Vec<(bool, String)> {
        self.state.lock().unwrap().im_entries.clone()
    }
    fn clear(&self) {
        let mut st = self.state.lock().unwrap();
        st.im_entries.clear();
        st.im_version += 1;
    }
    fn profile_running(&self) -> bool {
        self.state.lock().unwrap().running
    }
}

/// The scenario ops that change the fake environment; false when `op` is not one of them.
fn env_op(fake: &Fake, op: &[Value]) -> bool {
    let name = op[0].as_str().unwrap();
    let mut st = fake.state.lock().unwrap();
    match name {
        "write" => {
            let m = op[3].as_i64().unwrap();
            st.files.insert(
                op[1].as_str().unwrap().into(),
                (op[2].as_str().unwrap().as_bytes().to_vec(), m),
            );
        }
        "write_repeat" => {
            let line = op[2]
                .as_str()
                .unwrap()
                .repeat(op[3].as_u64().unwrap() as usize);
            st.files.insert(
                op[1].as_str().unwrap().into(),
                (line.into_bytes(), op[4].as_i64().unwrap()),
            );
        }
        "delete" => {
            st.files.remove(op[1].as_str().unwrap());
        }
        "feed" => {
            for row in op[1].as_array().unwrap() {
                let seq = st.feed.last().map_or(0, |e| e.seq) + 1;
                st.feed.push(FeedEntry {
                    rank: row[0].as_i64().unwrap() as i32,
                    source: row[1].as_str().unwrap().into(),
                    text: row[2].as_str().unwrap().into(),
                    seq,
                });
            }
        }
        "feed_gen" => {
            for i in 0..op[2].as_u64().unwrap() {
                let seq = st.feed.last().map_or(0, |e| e.seq) + 1;
                st.feed.push(FeedEntry {
                    rank: 1,
                    source: "System".into(),
                    text: format!("{} {i}", op[1].as_str().unwrap()),
                    seq,
                });
            }
        }
        "running" => st.running = op[1].as_bool().unwrap(),
        "cfg" => {
            let key = op[1].as_array().unwrap();
            let last = key.last().unwrap().as_str().unwrap();
            st.cfg.insert(last.to_string(), op[2].clone());
        }
        "im_add" => {
            let row = op[1].as_array().unwrap();
            st.im_entries
                .push((row[0] == "ran", row[1].as_str().unwrap().into()));
            st.im_version += 1;
        }
        _ => return false,
    }
    true
}

fn trim(text: &str, brief: bool) -> Value {
    if !brief {
        return json!(text);
    }
    let chars: Vec<char> = text.chars().collect();
    let head: String = chars.iter().take(120).collect();
    let tail: String = chars[chars.len().saturating_sub(120)..].iter().collect();
    json!([chars.len(), head, tail])
}

/// The signal events as names and the document edits as Python's recorded steps.
fn split_events(events: Vec<Event>, brief: bool) -> (Vec<Value>, Vec<Value>) {
    let (mut signals, mut doc) = (Vec::new(), Vec::new());
    for event in events {
        match event {
            Event::Changed => signals.push(json!("changed")),
            Event::Appended => signals.push(json!("appended")),
            Event::CountsChanged => signals.push(json!("countsChanged")),
            Event::TextChanged => signals.push(json!("textChanged")),
            Event::DocAppend { had, html } => doc.push(json!(["append", had, trim(&html, brief)])),
            Event::DocDrop(n) => doc.push(json!(["drop", n])),
        }
    }
    (signals, doc)
}

fn debug_state(log: &mut DebugLog, brief: bool) -> Value {
    json!({
        "file": log.file(), "level": log.level(), "find": log.find(), "live": log.live(),
        "startEmpty": log.start_empty(), "session": log.session(),
        "path": base(&log.path()), "shownCount": log.shown_count(),
        "totalCount": log.total_count(), "exists": log.exists(),
        "truncated": log.truncated(), "tailKilobytes": log.tail_kilobytes(),
        "loggingOn": log.logging_on(), "running": log.running(),
        "html": trim(&log.html(), brief),
    })
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn debug_log_matches_python() {
    let golden = golden();
    for scenario in golden["debug"].as_array().unwrap() {
        let name = str_of(&scenario["name"]);
        let brief = scenario["brief"].as_bool().unwrap();
        let fake = Arc::new(Fake::default());
        let mut log = DebugLog::new(fake.clone());
        for (n, (op, step)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["steps"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            let mut result = Value::Null;
            if env_op(&fake, op) {
            } else {
                match str_of(&op[0]) {
                    "attach" => log.attach_view(true),
                    "set" => match (str_of(&op[1]), &op[2]) {
                        ("file", v) => log.set_file(str_of(v)),
                        ("level", v) => log.set_level(str_of(v)),
                        ("find", v) => log.set_find(str_of(v)),
                        ("warningColor", v) => log.set_warning_color(str_of(v)),
                        ("errorColor", v) => log.set_error_color(str_of(v)),
                        ("dividerColor", v) => log.set_divider_color(str_of(v)),
                        ("live", v) => log.set_live(v.as_bool().unwrap()),
                        ("startEmpty", v) => log.set_start_empty(v.as_bool().unwrap()),
                        other => panic!("{other:?}"),
                    },
                    "refresh" => log.refresh(),
                    "loadWhole" => log.load_whole(),
                    "showFile" => log.show_file(),
                    "clearView" => log.clear_view(),
                    "clear" => log.clear(),
                    "restore" => result = json!({"tab": log.restore_choices()}),
                    "saveTab" => log.save_tab(op[1].as_i64().unwrap() as i32),
                    "copyShown" => result = json!(log.shown_text()),
                    "saveTo" => {
                        let name = str_of(&op[1]);
                        let ok = log.save_to(&join("LOGS", name));
                        let text = {
                            let st = fake.state.lock().unwrap();
                            st.files
                                .get(name)
                                .map(|(b, _)| String::from_utf8_lossy(b).into_owned())
                                .unwrap_or_default()
                        };
                        result = json!([ok, if ok { text } else { String::new() }]);
                    }
                    other => panic!("{other}"),
                }
            }
            let (signals, doc) = split_events(log.take_events(), brief);
            let at = format!("{name} step {n} {op:?}");
            assert_eq!(json!(signals), step["events"], "events: {at}");
            assert_eq!(json!(doc), step["doc"], "doc: {at}");
            assert_eq!(debug_state(&mut log, brief), step["state"], "state: {at}");
            assert_eq!(result, step["result"], "result: {at}");
            let (writes, calls) = {
                let mut st = fake.state.lock().unwrap();
                (
                    std::mem::take(&mut st.cfg_writes),
                    std::mem::take(&mut st.feed_calls),
                )
            };
            assert_eq!(json!(writes), step["cfg"], "cfg writes: {at}");
            assert_eq!(json!(calls), step["feed"], "feed calls: {at}");
        }
    }
}

#[test]
fn live_log_matches_python() {
    let golden = golden();
    for scenario in golden["live_log"].as_array().unwrap() {
        let name = str_of(&scenario["name"]);
        let fake = Arc::new(Fake::default());
        let mut log = LiveLog::new(fake.clone());
        for (n, (op, step)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["steps"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            if !env_op(&fake, op) {
                match str_of(&op[0]) {
                    "refresh" => log.refresh(),
                    "clear" => log.clear(),
                    other => panic!("{other}"),
                }
            }
            let (signals, _) = split_events(log.take_events(), false);
            let at = format!("{name} step {n}");
            assert_eq!(json!(signals), step["events"], "events: {at}");
            assert_eq!(json!(log.text()), step["text"], "text: {at}");
            assert_eq!(json!(base(&log.path())), step["path"], "path: {at}");
            let flushes = fake.state.lock().unwrap().flushes;
            assert_eq!(json!(flushes), step["flushes"], "flushes: {at}");
        }
    }
}

#[test]
fn input_monitor_matches_python() {
    let golden = golden();
    for scenario in golden["monitor"].as_array().unwrap() {
        let name = str_of(&scenario["name"]);
        let fake = Arc::new(Fake::default());
        let mut mon = InputMonitor::new(fake.clone());
        for (n, (op, step)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["steps"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            if !env_op(&fake, op) {
                match str_of(&op[0]) {
                    "set" => match (str_of(&op[1]), &op[2]) {
                        ("monitoring", v) => mon.set_monitoring(v.as_bool().unwrap()),
                        ("find", v) => mon.set_find(str_of(v)),
                        ("showUnbound", v) => mon.set_show_unbound(v.as_bool().unwrap()),
                        ("mutedColor", v) => mon.set_muted_color(str_of(v)),
                        other => panic!("{other:?}"),
                    },
                    "refresh" => mon.refresh(),
                    "clear" => mon.clear(),
                    other => panic!("{other}"),
                }
            }
            let (signals, _) = split_events(mon.take_events(), false);
            let at = format!("{name} step {n}");
            assert_eq!(json!(signals), step["events"], "events: {at}");
            let state = json!({
                "monitoring": mon.monitoring(), "find": mon.find(),
                "showUnbound": mon.show_unbound(), "mutedColor": mon.muted_color(),
                "running": mon.running(), "shownCount": mon.shown_count(),
                "totalCount": mon.total_count(), "html": mon.html(),
            });
            assert_eq!(state, step["state"], "state: {at}");
            assert_eq!(json!(mon.shown_text()), step["copy"], "copy: {at}");
        }
    }
}

fn pairs(v: &Value) -> Vec<Entry> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| (e[0].as_i64().unwrap() as i32, str_of(&e[1]).to_string()))
        .collect()
}

fn as_json(entries: &[Entry]) -> Value {
    json!(entries
        .iter()
        .map(|(r, t)| json!([r, t]))
        .collect::<Vec<_>>())
}

#[test]
fn entry_helpers_match_python() {
    let golden = golden();
    let pure = &golden["pure"];
    for case in pure["entries"].as_array().unwrap() {
        let got = debug_entries(str_of(&case["text"]));
        assert_eq!(
            as_json(&got),
            case["entries"],
            "entries of {:?}",
            case["text"]
        );
    }
    for case in pure["filter"].as_array().unwrap() {
        let got = filter_entries(
            &pairs(&case["entries"]),
            str_of(&case["level"]),
            str_of(&case["find"]),
        );
        assert_eq!(as_json(&got), case["result"], "filter {case}");
    }
    for case in pure["tagged"].as_array().unwrap() {
        let got = tagged(&pairs(&case["entries"]), "Qt");
        assert_eq!(as_json(&got), case["result"]);
    }
    let colors = Colors {
        warn: "#w".into(),
        error: "#e".into(),
        divider: "#d".into(),
        muted: "#m".into(),
    };
    for case in pure["html"].as_array().unwrap() {
        assert_eq!(
            json!(html_rows(&pairs(&case["rows"]), &colors)),
            case["result"]
        );
    }
    for case in pure["merged"].as_array().unwrap() {
        let files: Vec<(String, String)> = case["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), str_of(v).to_string()))
            .collect();
        assert_eq!(as_json(&merged_entries(&files)), case["result"]);
    }
    for case in pure["tag_source"].as_array().unwrap() {
        assert_eq!(json!(tag_source(str_of(&case["text"]))), case["result"]);
    }
}

#[test]
fn splitlines_matches_python_rules() {
    assert_eq!(splitlines("a\r\nb\rc\nd"), ["a", "b", "c", "d"]);
    assert_eq!(splitlines("a\n"), ["a"]);
    assert_eq!(splitlines("a\n\nb"), ["a", "", "b"]);
    assert_eq!(
        splitlines("a\u{2028}b\u{85}c\u{0b}d\u{0c}e"),
        ["a", "b", "c", "d", "e"]
    );
    assert!(splitlines("").is_empty());
}

#[test]
fn clear_uses_the_handler_when_it_has_the_file_open() {
    let fake = Arc::new(Fake::default());
    {
        let mut st = fake.state.lock().unwrap();
        st.handler = true;
        st.files.insert(
            "system.log".into(),
            (b"2026-12-01 10:00:00 INFO x\n".to_vec(), 5),
        );
    }
    let mut log = DebugLog::new(fake.clone());
    log.refresh();
    assert_eq!(log.total_count(), 1);
    log.clear();
    assert_eq!(log.total_count(), 0);
    assert!(fake.state.lock().unwrap().files["system.log"].0.is_empty());
}

#[test]
fn live_rows_for_a_deleted_debug_view_log_python_s_raise_and_stop_the_step() {
    let fake = Arc::new(Fake::default());
    let mut log = DebugLog::new(fake.clone());
    log.attach_view(true);
    log.set_live(true);
    log.refresh();
    let _ = log.take_events();
    fake.state.lock().unwrap().feed.push(FeedEntry {
        rank: 1,
        source: "system".into(),
        text: "new line".into(),
        seq: 1,
    });
    log.set_view_deleted(true);
    log.refresh();
    // Python: textDocument() raised before the view or any signal was touched.
    assert!(log.take_events().is_empty());
    assert_eq!(
        fake.state.lock().unwrap().errors,
        [format!("refresh raised: {VIEW_DELETED}")]
    );
    // The row was still taken into what is shown (Python extended `_shown` first).
    assert!(log.shown_text().contains("new line"));
}

#[test]
fn undecodable_activity_log_logs_the_python_error_and_keeps_the_text() {
    let fake = Arc::new(Fake::default());
    fake.state
        .lock()
        .unwrap()
        .files
        .insert("logs.txt".into(), (vec![b'a', b'b', 0xff, b'c'], 3));
    let mut log = LiveLog::new(fake.clone());
    log.refresh();
    assert_eq!(log.text(), "");
    assert!(log.take_events().is_empty());
    assert_eq!(
        fake.state.lock().unwrap().errors,
        ["refresh raised: UnicodeDecodeError: 'utf-8' codec can't decode byte 0xff in position 2: invalid start byte"]
    );
}

#[test]
fn tab_number_is_read_like_python_int() {
    let tab = |saved: &str| {
        let fake = Arc::new(Fake::default());
        fake.state
            .lock()
            .unwrap()
            .cfg
            .insert("live-log-tab".into(), json!(saved));
        DebugLog::new(fake).restore_choices()
    };
    assert_eq!(tab(" 2 "), 2);
    assert_eq!(tab("+3"), 3);
    assert_eq!(tab("1_0"), 0); // 10: out of range
    assert_eq!(tab("-1"), 0);
    assert_eq!(tab("1__0"), 0);
    assert_eq!(tab("x"), 0);
    assert_eq!(tab(""), 0);
}

#[test]
fn activity_log_line_ends_read_like_python_text_mode() {
    // Python: `path.read_text(encoding="utf-8")` gives "\n" for "\r\n" and "\r".
    let fake = Arc::new(Fake::default());
    fake.state
        .lock()
        .unwrap()
        .files
        .insert("logs.txt".into(), (b"a\r\nb\rc\n".to_vec(), 3));
    let mut log = LiveLog::new(fake.clone());
    log.refresh();
    assert_eq!(log.text(), "a\nb\nc\n");
    assert_eq!(log.take_events(), [Event::TextChanged]);
}

/// Tags in the Find box (01 S141): whole words, all of them, with the typed text loose.
#[test]
fn find_takes_tags() {
    let entries: Vec<Entry> = vec![
        (1, "Button 5 pressed on Gladiator".into()),
        (1, "Button 15 pressed on Gladiator".into()),
    ];
    let count = |find: &str| filter_entries(&entries, "All", find).len();
    assert_eq!(count("button"), 2);
    assert_eq!(count("Button 5\u{1}"), 1);
    assert_eq!(count("Gladiator\u{1}butt"), 2);
    assert_eq!(count("Gladiator\u{1}axis"), 0);
}
