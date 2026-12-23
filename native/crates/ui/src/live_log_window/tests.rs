// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader rules against golden.json: what the old program models
//! (the old program's Live Log) did for the same
//! scripted scenarios over fakes (the file is kept by hand).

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

/// The signal events as names and the document edits as the old program's recorded steps.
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
    // The old program: textDocument() raised before the view or any signal was touched.
    assert!(log.take_events().is_empty());
    assert_eq!(
        fake.state.lock().unwrap().errors,
        ["refresh raised: gone: the log view was already deleted"]
    );
    // The row was still taken into what is shown (the old program extended shown first).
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
        ["refresh raised: bad value: the log file is not valid text (byte 2 can't be read)"]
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

/// 01 S146 (4): the Trace tab's list keeps its width and whether it is folded, with the
/// window's other choices; a width out of range reads as the default (0).
#[test]
fn the_trace_list_width_and_fold_are_kept() {
    let fake = Arc::new(Fake::default());
    let mut log = DebugLog::new(fake.clone());
    assert_eq!(log.trace_list(), (0, false));
    log.save_trace_list(452, true);
    assert_eq!(log.trace_list(), (452, true));
    assert_eq!(
        fake.state.lock().unwrap().cfg_writes,
        [
            json!(["live-log-traceWidth", "452"]),
            json!(["live-log-traceFolded", "1"])
        ]
    );
    log.save_trace_list(-5, false);
    assert_eq!(DebugLog::new(fake.clone()).trace_list(), (452, false));
    fake.state
        .lock()
        .unwrap()
        .cfg
        .insert("live-log-traceWidth".into(), json!("99999"));
    assert_eq!(DebugLog::new(fake).trace_list(), (0, false));
}

#[test]
fn activity_log_line_ends_read_like_python_text_mode() {
    // The old program: `path.read_text(encoding="utf-8")` gives "\n" for "\r\n" and "\r".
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

/// The window opens on a saved log (the user's: about 910 KB, the Run going). The open
/// reads only the file's end and the Debug view is drawn once: the model layer sends each
/// step's signals through `signals_once`, and every `changed` redraws the whole view (a
/// big log took most of a second each time; 2.5 s to open on the user's PC, 2026-12-21).
/// Old code: there was no `signals_once`; the restore step sent `changed` three times
/// (the Run check, the read, the restored Show level), each one a full draw.
#[test]
fn opening_a_big_saved_log_reads_its_end_and_draws_it_once() {
    let fake = Arc::new(Fake::default());
    {
        let mut st = fake.state.lock().unwrap();
        let text: String = (0..50_000)
            .map(|i| format!("2026-12-01 10:00:00 INFO line {i}\n"))
            .collect();
        assert!(text.len() as u64 > 2 * TAIL_BYTES);
        st.files.insert("system.log".into(), (text.into_bytes(), 7));
        st.cfg.insert("live-log-file".into(), json!("system"));
        st.cfg.insert("live-log-level".into(), json!("All"));
        st.running = true;
    }
    let mut log = DebugLog::new(fake.clone());
    log.attach_view(true);
    // DialogLiveLog.qml's open: restoreChoices, then refresh.
    log.restore_choices();
    let restore = log.take_events();
    log.refresh();
    let refresh = log.take_events();
    let draws = |events: Vec<Event>| {
        signals_once(events)
            .iter()
            .filter(|e| **e == Event::Changed)
            .count()
    };
    assert!(
        restore.iter().filter(|e| **e == Event::Changed).count() > 1,
        "the rules still report each change (the golden file pins them)"
    );
    assert_eq!(
        draws(restore) + draws(refresh),
        1,
        "the Debug view is drawn once"
    );
    // Only the end of the file was read: the last lines, not all 50,000.
    assert!(log.truncated());
    let total = log.total_count();
    assert!(
        total > 0 && (total as u64) * 30 <= TAIL_BYTES,
        "{total} entries"
    );
    assert!(log.shown_text().ends_with("line 49999"));
}

#[test]
fn signals_once_keeps_document_edits_and_the_last_of_each_signal() {
    let append = Event::DocAppend {
        had: true,
        html: "<p>x</p>".into(),
    };
    assert_eq!(
        signals_once(vec![
            Event::Changed,
            Event::CountsChanged,
            Event::Changed,
            Event::CountsChanged,
        ]),
        [Event::Changed, Event::CountsChanged]
    );
    // Live's rows: the edits come before the signals that follow them, as before.
    let live = vec![
        Event::Changed,
        append.clone(),
        Event::DocDrop(2),
        Event::Appended,
        Event::CountsChanged,
    ];
    assert_eq!(signals_once(live.clone()), live);
    // A signal on each side of a document edit is sent both times.
    assert_eq!(
        signals_once(vec![Event::Changed, append.clone(), Event::Changed]),
        [Event::Changed, append, Event::Changed]
    );
}

/// The window's open draws each view through its model's signal only; the view on a tab
/// that isn't shown waits until the tab shows. Old code: `Component.onCompleted` drew the
/// Debug and Input Monitor views again after their models had already drawn them.
#[test]
fn the_window_open_does_not_draw_the_views_a_second_time() {
    let qml = include_str!("../../../../../qml/DialogLiveLog.qml");
    let start = qml
        .find("Component.onCompleted: {")
        .expect("DialogLiveLog.qml's Component.onCompleted");
    let end = start + qml[start..].find("\n    }").expect("its end");
    let open = &qml[start..end];
    assert!(open.contains("_debug.restoreChoices()"), "{open}");
    for view in [
        "_debugView.show(",
        "_monitorView.show(",
        "_configView.show(",
    ] {
        assert!(
            !open.contains(view),
            "the open draws {view} itself:\n{open}"
        );
    }
    let view = &qml[qml.find("component LogView:").expect("LogView")..];
    assert!(view.contains("if (!_area.visible && _area.source) {"));
    assert!(view.contains("_area.show(_area.source())"));
}

/// The Debug view's document as its paragraphs (one per row), edited the way the model
/// layer edits it: `changed` draws the whole `html` again, the document edits change it in
/// place. Returns how many whole draws there were.
fn play(doc: &mut Vec<String>, log: &DebugLog, events: &[Event]) -> usize {
    fn paragraphs(html: &str) -> Vec<String> {
        html.split_inclusive("</p>").map(str::to_string).collect()
    }
    let mut draws = 0;
    for event in events {
        match event {
            Event::Changed => {
                *doc = paragraphs(&log.html());
                draws += 1;
            }
            Event::DocAppend { html, .. } => doc.extend(paragraphs(html)),
            Event::DocDrop(n) => {
                doc.drain(..*n);
            }
            _ => {}
        }
    }
    draws
}

fn grow(fake: &Fake, file: &str, lines: &[String]) {
    let mut st = fake.state.lock().unwrap();
    st.clock += 1;
    let clock = st.clock;
    let entry = st.files.entry(file.into()).or_default();
    for line in lines {
        entry.0.extend_from_slice(line.as_bytes());
    }
    entry.1 = 1_000 + clock;
}

/// What a freshly opened window shows for the files as they are now (a whole draw).
fn drawn_fresh(fake: &Arc<Fake>, file: &str) -> Vec<String> {
    let mut fresh = DebugLog::new(fake.clone());
    fresh.attach_view(true);
    fresh.set_file(file);
    fresh.refresh();
    let mut doc = Vec::new();
    let events = signals_once(fresh.take_events());
    play(&mut doc, &fresh, &events);
    doc
}

/// While a Run logs, the Debug tab's file grows every few hundred milliseconds. Each
/// refresh adds the new rows to the view's document (and drops the oldest once the file
/// is past the 512 KB shown), instead of drawing all ~2,300 rows again (about 0.6 s each,
/// "Not responding" in the user's trace, 2026-12-21). The rows end up exactly what a whole
/// draw of the final file shows. Old code: every refresh that read new lines sent
/// `changed`, a whole draw, and no document edits.
#[test]
fn a_growing_log_file_adds_rows_to_the_view_instead_of_drawing_it_again() {
    let line = |i: usize| {
        let level = ["INFO", "WARNING", "ERROR", "DEBUG"][i % 4];
        format!("2026-12-01 10:00:00 {level} line {i} <&> padding padding padding\n")
    };
    // A small file (all of it shown) and a big one (only its end shown, so the top drops).
    for (file, start) in [("user.log", 40usize), ("system.log", 9_000)] {
        let fake = Arc::new(Fake::default());
        grow(&fake, file, &(0..start).map(line).collect::<Vec<_>>());
        let key = file.trim_end_matches(".log");
        let mut log = DebugLog::new(fake.clone());
        log.attach_view(true);
        log.set_file(key);
        log.refresh();
        let mut doc = Vec::new();
        let events = signals_once(log.take_events());
        assert_eq!(play(&mut doc, &log, &events), 1, "{file}: the first draw");
        let mut next = start;
        let (mut appends, mut drops) = (0, 0);
        for _ in 0..10 {
            grow(&fake, file, &(next..next + 3).map(line).collect::<Vec<_>>());
            next += 3;
            log.refresh();
            let events = signals_once(log.take_events());
            assert_eq!(
                play(&mut doc, &log, &events),
                0,
                "{file}: a whole draw: {events:?}"
            );
            appends += events
                .iter()
                .filter(|e| matches!(e, Event::DocAppend { .. }))
                .count();
            drops += events
                .iter()
                .filter(|e| matches!(e, Event::DocDrop(_)))
                .count();
            assert!(events.contains(&Event::Appended), "{file}: {events:?}");
            assert_eq!(doc.len(), log.shown_count() as usize, "{file}");
        }
        assert_eq!(appends, 10, "{file}: one append per refresh");
        // Only the big file's end is shown: its oldest rows drop off the top.
        assert_eq!(log.truncated(), file == "system.log", "{file}");
        assert_eq!(drops > 0, log.truncated(), "{file}: {drops} drops");
        assert_eq!(
            doc,
            drawn_fresh(&fake, key),
            "{file}: the rows a whole draw shows"
        );
        assert!(log.shown_text().contains(&format!("line {} ", next - 1)));
    }
}

/// A file that was cut, rotated or replaced, or a Show change, draws the whole view once.
#[test]
fn a_cut_or_replaced_log_file_draws_the_view_once() {
    let fake = Arc::new(Fake::default());
    let rows = |from: usize, to: usize| -> Vec<String> {
        (from..to)
            .map(|i| format!("2026-12-01 10:00:00 INFO row {i}\n"))
            .collect()
    };
    grow(&fake, "system.log", &rows(0, 30));
    let mut log = DebugLog::new(fake.clone());
    log.attach_view(true);
    log.refresh();
    let mut doc = Vec::new();
    let events = signals_once(log.take_events());
    play(&mut doc, &log, &events);
    // Rotated: a new, shorter file in its place.
    fake.state.lock().unwrap().files.remove("system.log");
    grow(&fake, "system.log", &rows(100, 105));
    log.refresh();
    let events = signals_once(log.take_events());
    assert_eq!(play(&mut doc, &log, &events), 1, "{events:?}");
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::DocAppend { .. } | Event::DocDrop(_))));
    assert_eq!(doc, drawn_fresh(&fake, "system"));
    // A row in the middle changed (the file was written over): a whole draw.
    {
        let mut st = fake.state.lock().unwrap();
        let text: String = rows(100, 105).concat().replace("row 102", "row 999");
        st.files
            .insert("system.log".into(), (text.into_bytes(), 5_000));
    }
    log.refresh();
    let events = signals_once(log.take_events());
    assert_eq!(play(&mut doc, &log, &events), 1, "{events:?}");
    assert_eq!(doc, drawn_fresh(&fake, "system"));
    // The file grows while Show is changed: the Show change draws it all.
    grow(&fake, "system.log", &rows(200, 202));
    log.set_level("Warning");
    log.refresh();
    let events = signals_once(log.take_events());
    assert!(play(&mut doc, &log, &events) >= 1, "{events:?}");
}

/// While the view holds its redraws (text selected, or its tab not shown) its document is
/// never edited: a file's new rows go through `changed`, which the view holds as before.
#[test]
fn a_held_debug_view_is_redrawn_not_edited() {
    let fake = Arc::new(Fake::default());
    grow(
        &fake,
        "system.log",
        &["2026-12-01 10:00:00 INFO a\n".to_string()],
    );
    let mut log = DebugLog::new(fake.clone());
    log.attach_view(true);
    log.refresh();
    let _ = log.take_events();
    log.set_view_held(true);
    grow(
        &fake,
        "system.log",
        &["2026-12-01 10:00:01 INFO b\n".to_string()],
    );
    log.refresh();
    assert_eq!(
        signals_once(log.take_events()),
        [Event::Changed, Event::CountsChanged]
    );
    log.set_view_held(false);
    grow(
        &fake,
        "system.log",
        &["2026-12-01 10:00:02 INFO c\n".to_string()],
    );
    log.refresh();
    let events = log.take_events();
    assert!(!events.contains(&Event::Changed), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::DocAppend { .. })));
}

#[test]
fn rows_moved_on_finds_the_kept_rows() {
    let rows =
        |names: &[&str]| -> Vec<Entry> { names.iter().map(|n| (1, n.to_string())).collect() };
    let abc = rows(&["a", "b", "c"]);
    assert_eq!(
        rows_moved_on(&abc, &rows(&["a", "b", "c", "d"])),
        Some((0, 3))
    );
    assert_eq!(
        rows_moved_on(&abc, &rows(&["b", "c", "d", "e"])),
        Some((1, 2))
    );
    assert_eq!(rows_moved_on(&abc, &abc), Some((0, 3)));
    assert_eq!(rows_moved_on(&abc, &rows(&["c"])), Some((2, 1)));
    // Nothing kept, a changed row, an empty side: a whole draw.
    assert_eq!(rows_moved_on(&abc, &rows(&["d", "e"])), None);
    assert_eq!(rows_moved_on(&abc, &rows(&["a", "x", "c", "d"])), None);
    assert_eq!(rows_moved_on(&abc, &[]), None);
    assert_eq!(rows_moved_on(&[], &abc), None);
    // Repeated rows: any fit gives the same rows.
    let aaa = rows(&["a", "a", "a"]);
    assert_eq!(
        rows_moved_on(&aaa, &rows(&["a", "a", "a", "a"])),
        Some((0, 3))
    );
}

/// Live is on and, in one refresh, the Run starts or stops (or logging is switched on or
/// off) while new rows come in. The step's `changed` draws the whole view from rows that
/// already hold the new ones, so the step must not also add them to the document (or drop
/// rows a full view already dropped). Old code: `extend` sent `DocAppend` (and `DocDrop`)
/// after that `changed`, and the new rows showed twice until the next whole draw.
#[test]
fn live_rows_in_a_step_that_redraws_the_view_show_once() {
    fn feed(fake: &Fake, n: usize, what: &str) {
        let mut st = fake.state.lock().unwrap();
        for i in 0..n {
            let seq = st.feed.last().map_or(0, |e| e.seq) + 1;
            st.feed.push(FeedEntry {
                rank: [1, 2, 3][i % 3],
                source: "System".into(),
                text: format!("2026-12-01 10:00:00 INFO {what} {i}"),
                seq,
            });
        }
    }
    let whole = |log: &DebugLog| -> Vec<String> {
        let mut doc = Vec::new();
        play(&mut doc, log, &[Event::Changed]);
        doc
    };
    // A short session, and a full one (its oldest rows drop off the top in the same step).
    for before in [3usize, MAX_SESSION] {
        let fake = Arc::new(Fake::default());
        let mut log = DebugLog::new(fake.clone());
        log.attach_view(true);
        log.refresh();
        log.set_live(true);
        let mut doc = Vec::new();
        // Each model step (a slot call) delivers its own events.
        let events = signals_once(log.take_events());
        play(&mut doc, &log, &events);
        feed(&fake, before, "old");
        log.refresh();
        let events = signals_once(log.take_events());
        play(&mut doc, &log, &events);
        assert_eq!(doc, whole(&log), "{before}: the session drawn");
        type Change = (&'static str, fn(&mut State));
        let changes: [Change; 4] = [
            ("Run starts", |st| st.running = true),
            ("Run stops", |st| st.running = false),
            ("logging off", |st| {
                st.cfg.insert("log-level".into(), json!("Off"));
            }),
            ("logging on", |st| {
                st.cfg.remove("log-level");
            }),
        ];
        for (what, change) in changes {
            change(&mut fake.state.lock().unwrap());
            feed(&fake, 4, what);
            log.refresh();
            let events = signals_once(log.take_events());
            assert!(events.contains(&Event::Changed), "{what}: {events:?}");
            play(&mut doc, &log, &events);
            assert_eq!(doc.len(), log.shown.len(), "{before}, {what}: {events:?}");
            assert_eq!(
                doc,
                whole(&log),
                "{before}, {what}: the rows a whole draw shows"
            );
        }
        // Rows with nothing else changing still go into the document in place.
        feed(&fake, 2, "plain");
        log.refresh();
        let events = signals_once(log.take_events());
        assert!(!events.contains(&Event::Changed), "{before}: {events:?}");
        play(&mut doc, &log, &events);
        assert_eq!(doc, whole(&log), "{before}: plain rows");
    }
}
