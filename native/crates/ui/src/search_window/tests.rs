// SPDX-License-Identifier: GPL-3.0-only

//! The Search window rules against saved answers of the old program's `SearchModel`: `testdata/expected.json` is
//! its state after each operation, saved answers, kept by hand; first recorded over a
//! stand-in index and fakes for what the program supplies. The same operations run here over
//! the same fakes and every state must be equal (rows, counts, hints, status, filters,
//! recent, suggestions, remembered state, clipboard, refused boxes).

use super::*;
use gremlin_core::search_query::{self, Labels, NoLabels};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

const EXPECTED: &str = include_str!("testdata/expected.json");
const INDEX_EXPECTED: &str = include_str!("../../../core/src/search_index/testdata/expected.json");

/// The fakes: what the scenario's `config` and `config` ops set.
struct Fake {
    inner: Mutex<FakeState>,
    labels: NoLabels,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            inner: Mutex::new(FakeState::default()),
            labels: NoLabels,
        }
    }
}

#[derive(Default)]
struct FakeState {
    rows: Vec<Arc<WindowRow>>,
    status: Option<IndexStatus>,
    state: Value,
    plugged: HashMap<String, bool>,
    /// Devices that aren't plugged in but have a module here (D-OFFLINE-EDIT).
    modules: HashSet<String>,
    device_names: HashMap<String, String>,
    parents: HashMap<String, Vec<String>>,
    edit: String,
    saved: Map<String, Value>,
    clip: Vec<String>,
    rebuilt: usize,
}

fn rows_of(value: &Value) -> Vec<Arc<WindowRow>> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Arc::new(WindowRow::from_json(r).unwrap()))
        .collect()
}

fn status_of(value: &Value) -> IndexStatus {
    IndexStatus {
        state: value["state"].as_str().unwrap().to_owned(),
        done: value["done"].as_i64().unwrap(),
        total: value["total"].as_i64().unwrap(),
        unreadable: value["unreadable"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p[0].as_str().unwrap().to_owned(),
                    p[1].as_str().unwrap().to_owned(),
                )
            })
            .collect(),
    }
}

impl Fake {
    fn set_config(&self, config: &Value) {
        let mut st = self.inner.lock().unwrap();
        if let Some(map) = config["plugged"].as_object() {
            st.plugged = map
                .iter()
                .map(|(k, v)| (k.clone(), v.as_bool().unwrap()))
                .collect();
        }
        if let Some(list) = config["modules"].as_array() {
            st.modules = list
                .iter()
                .filter_map(|g| g.as_str().map(str::to_owned))
                .collect();
        }
        if let Some(map) = config["device_names"].as_object() {
            st.device_names = map
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                .collect();
        }
        if let Some(map) = config["parents"].as_object() {
            st.parents = map
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        v.as_array()
                            .unwrap()
                            .iter()
                            .map(|m| m.as_str().unwrap().to_owned())
                            .collect(),
                    )
                })
                .collect();
        }
        if let Some(edit) = config["edit"].as_str() {
            st.edit = edit.to_owned();
        }
        if config.get("rows").is_some() {
            st.rows = rows_of(&config["rows"]);
        }
        if config.get("status").is_some() {
            st.status = Some(status_of(&config["status"]));
        }
    }

    fn edit(&self) -> Result<(), EditFailure> {
        let st = self.inner.lock().unwrap();
        match st.edit.as_str() {
            "ok" | "" => Ok(()),
            "generic" => Err(None),
            other => Err(Some(other.split_once(':').unwrap().1.to_owned())),
        }
    }
}

impl SearchBackend for Fake {
    fn rows(&self) -> Vec<Arc<WindowRow>> {
        self.inner.lock().unwrap().rows.clone()
    }
    fn status(&self) -> Option<IndexStatus> {
        self.inner.lock().unwrap().status.clone()
    }
    fn labels(&self) -> &dyn Labels {
        &self.labels
    }
    fn load_state(&self) -> Value {
        self.inner.lock().unwrap().state.clone()
    }
    fn save_state(&self, state: &Value) {
        let mut st = self.inner.lock().unwrap();
        for (k, v) in state.as_object().unwrap() {
            st.saved.insert(k.clone(), v.clone());
        }
    }
    fn set_clipboard(&self, text: &str) {
        self.inner.lock().unwrap().clip.push(text.to_owned());
    }
    fn can_open(&self, row: &WindowRow) -> bool {
        let st = self.inner.lock().unwrap();
        st.modules.contains(&row.device_guid)
            || st.plugged.get(&row.device_guid).copied().unwrap_or(true)
    }
    fn device_name(&self, guid: &str) -> Option<String> {
        let st = self.inner.lock().unwrap();
        Some(st.device_names.get(guid).cloned().unwrap_or_default())
    }
    fn parent_modes(&self, mode: &str) -> Vec<String> {
        let st = self.inner.lock().unwrap();
        st.parents.get(mode).cloned().unwrap_or_default()
    }
    fn describe(&self, row: &WindowRow) -> String {
        format!("{}/{}/{}", row.action_tag, row.input_label, row.mode)
    }
    fn remove_binding(&self, _row: &WindowRow) -> Result<(), EditFailure> {
        self.edit()
    }
    fn change_vjoy_target(
        &self,
        _: &WindowRow,
        _: i64,
        _: &str,
        _: i64,
    ) -> Result<(), EditFailure> {
        self.edit()
    }
    fn can_undo(&self) -> bool {
        false
    }
    fn undo(&self) -> UndoOutcome {
        UndoOutcome::Nothing { ended: false }
    }
    fn rebuild_open(&self) {
        self.inner.lock().unwrap().rebuilt += 1;
    }
}

fn arg_str(op: &Value) -> &str {
    op["arg"].as_str().unwrap()
}

fn arg_bool(op: &Value) -> bool {
    op["arg"].as_bool().unwrap()
}

/// Runs one operation; returns what the old program call returned (`null` for none).
fn run_op(win: &mut SearchWindow, be: &Fake, op: &Value, refused: &mut Vec<Value>) -> Value {
    let row = op["row"].as_i64().unwrap_or(-1);
    let mut note = |r: Option<Refused>| {
        if let Some(r) = r {
            refused.push(json!([r.title, r.text]));
        }
    };
    match op["op"].as_str().unwrap() {
        "type" => {
            win.set_text(be, arg_str(op));
            win.search(be);
        }
        "set_text" => {
            win.set_text(be, arg_str(op));
        }
        "search" => {
            win.search(be);
        }
        "add_recent" => {
            win.add_recent(be);
        }
        "clear_recent" => {
            win.clear_recent(be);
        }
        "matchCase" => {
            win.set_toggle(be, 0, arg_bool(op));
        }
        "wholeWord" => {
            win.set_toggle(be, 1, arg_bool(op));
        }
        "regex" => {
            win.set_toggle(be, 2, arg_bool(op));
        }
        "suggestionsOn" => {
            win.set_suggestions_on(be, arg_bool(op));
        }
        "detailOpen" => {
            win.set_detail_open(be, arg_bool(op));
        }
        "lookIn" => {
            win.set_look_in(be, arg_str(op));
        }
        "filter" => {
            win.set_filter(be, op["name"].as_str().unwrap(), arg_bool(op));
        }
        "clear_filters" => {
            win.clear_filters(be);
        }
        "sort" => {
            win.set_sort(op["column"].as_str().unwrap(), is_descending(&op["order"]));
        }
        "toggle_fold" => {
            win.toggle_fold(row);
        }
        "fold_all" => {
            win.fold_all(arg_bool(op));
        }
        "apply_hint" => {
            win.apply_hint(be, arg_str(op));
        }
        "search_for" => {
            win.search_for(be, arg_str(op));
        }
        "search_for_target" => {
            win.search_for_target(be, row);
        }
        "detail" => return Value::Object(win.detail(be, row)),
        "get" => {
            let mut plain = win.plain(row);
            if plain.get("rowKind").is_some_and(|k| k != "result") {
                plain.remove("highlights");
            }
            return Value::Object(plain);
        }
        "copy_text" => return json!(win.copy_text(be, row)),
        "fixes" => return win.fixes(row),
        "remove_question" => return json!(win.remove_question(be, row)),
        "remove_binding" => {
            let (done, _, r) = win.remove_binding(be, row);
            note(r);
            return json!(done);
        }
        "change_target_of" => return win.change_target_of(row),
        "change_target" => {
            let (done, _, r) = win.change_target(
                be,
                row,
                op["vjoy"].as_i64().unwrap(),
                op["kind"].as_str().unwrap(),
                op["control"].as_i64().unwrap(),
            );
            note(r);
            return json!(done);
        }
        "open_message" => return json!(win.open_message(be, row)),
        "prefixes" => return SearchWindow::prefixes(),
        "index_changed" => {
            win.on_index_changed(be);
        }
        "config" => be.set_config(op),
        "heard" => {
            win.listening = true;
            win.osc_hooked = false;
            let heard = Heard {
                is_key: op["key"].as_bool().unwrap(),
                label: op["label"].as_str().unwrap().to_owned(),
                device: op["device"].as_str().unwrap().to_owned(),
            };
            win.on_listened(be, &[heard]);
        }
        "heard_empty" => {
            win.listening = true;
            win.on_listened(be, &[]);
        }
        "osc" => {
            win.listening = true;
            win.on_osc(be, arg_str(op));
        }
        "listen_off" => win.listening = false,
        "listen_start" => {
            win.listen(arg_bool(op));
        }
        "listen_stop" => {
            win.stop_listen();
        }
        other => panic!("unknown op {other}"),
    }
    Value::Null
}

fn snapshot(win: &SearchWindow, be: &Fake, refused: &[Value]) -> Value {
    let st = be.inner.lock().unwrap();
    let rows: Vec<Value> = (0..win.row_count() as i64)
        .map(|i| {
            let mut plain = win.plain(i);
            // The old program's headings had no matched letters (01 S159, gripe 42).
            if plain["rowKind"] != "result" {
                plain.remove("highlights");
            }
            Value::Object(plain)
        })
        .collect();
    json!({
        "rows": rows,
        "resultCount": win.result_count(),
        "profileCount": win.profile_count(),
        "didYouMean": win.did_you_mean(),
        "hints": win.nothing_found_hints().iter().map(|h| json!({"text": h.text, "action": h.action})).collect::<Vec<_>>(),
        "nothingText": win.nothing_found_text(),
        "queryError": win.query_error(),
        "statusText": win.status_text(),
        "unreadable": win.unreadable().iter().map(|(p, r)| json!({"path": p, "reason": r})).collect::<Vec<_>>(),
        "filters": win.filters(),
        "recent": win.recent,
        "suggestions": win.suggestions(),
        "text": win.text,
        "matchCase": win.case,
        "wholeWord": win.word,
        "regex": win.regex,
        "suggestionsOn": win.suggestions_on,
        "lookIn": win.look_in,
        "detailOpen": win.detail_open,
        "listening": win.listening(),
        "heardText": win.heard_text(),
        "listenError": win.listen_error(),
        "saved": st.saved,
        "clip": st.clip,
        "refused": refused,
    })
}

/// Compares two states, naming the first thing that differs.
fn same(what: &str, got: &Value, want: &Value) {
    if got == want {
        return;
    }
    if let (Some(g), Some(w)) = (got.as_object(), want.as_object()) {
        for (key, w_value) in w {
            let g_value = g.get(key).unwrap_or(&Value::Null);
            if g_value != w_value {
                if key == "rows" {
                    let (gr, wr) = (g_value.as_array().unwrap(), w_value.as_array().unwrap());
                    for (i, (a, b)) in gr.iter().zip(wr).enumerate() {
                        if a != b {
                            panic!("{what}: row {i}\n got {a}\nwant {b}");
                        }
                    }
                    panic!("{what}: {} rows, want {}", gr.len(), wr.len());
                }
                panic!("{what}: {key}\n got {g_value}\nwant {w_value}");
            }
        }
    }
    panic!("{what}:\n got {got}\nwant {want}");
}

fn expected() -> Value {
    serde_json::from_str(EXPECTED).unwrap()
}

fn start(scenario: &Value) -> (SearchWindow, Fake) {
    let be = Fake::default();
    {
        let mut st = be.inner.lock().unwrap();
        st.rows = rows_of(&scenario["rows"]);
        st.status = Some(status_of(&scenario["status"]));
        st.state = scenario["state"].clone();
        st.edit = "ok".into();
    }
    be.set_config(&scenario["config"]);
    let mut win = SearchWindow::new(&be);
    win.run(&be);
    win.commit();
    (win, be)
}

#[test]
fn every_scenario_matches_the_python_model() {
    let data = expected();
    let scenarios = data["scenarios"].as_array().unwrap();
    assert!(scenarios.len() >= 10);
    let mut steps = 0;
    for scenario in scenarios {
        let name = scenario["name"].as_str().unwrap();
        let (mut win, be) = start(scenario);
        let mut refused: Vec<Value> = Vec::new();
        same(
            &format!("{name}: initial"),
            &snapshot(&win, &be, &refused),
            &scenario["initial"],
        );
        for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let what = format!("{name}: step {i} {op}");
            let ret = run_op(&mut win, &be, op, &mut refused);
            win.commit();
            assert_eq!(ret, step["ret"], "{what}: return value");
            same(&what, &snapshot(&win, &be, &refused), &step["after"]);
            // The model hands out each cell by role id: every role must agree with `get`.
            for row in 0..win.row_count() {
                let plain = win.plain(row as i64);
                for name in ROLES {
                    let id = role_id(name).unwrap();
                    assert_eq!(
                        win.data(row, id).as_ref(),
                        plain.get(name),
                        "{what}: {name}"
                    );
                }
            }
            steps += 1;
        }
    }
    assert!(steps > 300, "{steps} steps");
}

/// D-OFFLINE-EDIT (03 S150, 01 S195). Fails on the old code: Open's message came for every
/// device that isn't plugged in, module or not; now only a device with no module has it.
#[test]
fn open_works_for_an_unplugged_device_with_a_module_and_says_so_for_one_without() {
    let data = expected();
    let mut checked = 0;
    for scenario in data["scenarios"].as_array().unwrap() {
        let (mut win, be) = start(scenario);
        let mut refused: Vec<Value> = Vec::new();
        for step in scenario["steps"].as_array().unwrap() {
            let op = &step["op"];
            let asks =
                op["op"] == "open_message" && step["ret"].as_str().is_some_and(|m| !m.is_empty());
            if asks {
                let row = op["row"].as_i64().unwrap();
                let guids: Vec<String> = be
                    .inner
                    .lock()
                    .unwrap()
                    .rows
                    .iter()
                    .map(|r| r.device_guid.clone())
                    .collect();
                be.set_config(&json!({ "modules": guids }));
                assert_eq!(win.open_message(&be, row), "", "with a module here");
                be.set_config(&json!({ "modules": [] }));
                assert_eq!(win.open_message(&be, row), step["ret"], "with none");
                checked += 1;
            }
            run_op(&mut win, &be, op, &mut refused);
            win.commit();
        }
    }
    assert!(
        checked > 0,
        "no scenario asks Open about an unplugged device"
    );
}

#[test]
fn constants_match_python() {
    let data = expected();
    let c = &data["constants"];
    assert_eq!(c["debounce_ms"], DEBOUNCE_MS);
    assert_eq!(c["rebuild_ms"], REBUILD_MS);
    assert_eq!(c["recent_ms"], RECENT_MS);
    assert_eq!(c["recent_max"], RECENT_MAX);
    assert_eq!(c["state_name"], STATE_NAME);
    assert_eq!(c["look_in"], json!(LOOK_IN));
    let labels: Map<String, Value> = LOOK_IN
        .iter()
        .map(|n| (n.to_string(), json!(look_in_label(n).unwrap())))
        .collect();
    assert_eq!(c["look_in_labels"], Value::Object(labels));
    let kinds: Map<String, Value> = KIND_FILTERS
        .iter()
        .map(|(n, l)| (n.to_string(), json!(l)))
        .collect();
    assert_eq!(c["kind_filters"], Value::Object(kinds));
    assert_eq!(c["roles"], json!(ROLES));
    assert_eq!(
        c["row_fields"],
        json!(ROW_FIELDS.iter().map(|(a, b)| [a, b]).collect::<Vec<_>>())
    );
    assert_eq!(c["refused_title"], REFUSED_TITLE);
    assert_eq!(c["vjoy_tag"], VJOY_TAG);
    let prefixes: Vec<Value> = search_query::PREFIXES
        .iter()
        .map(|(n, _, d)| json!([n, d]))
        .collect();
    assert_eq!(c["prefixes"], Value::Array(prefixes));
    assert_eq!(role_id("rowKind"), Some(USER_ROLE + 1));
    assert_eq!(role_id("score"), Some(USER_ROLE + 30));
    assert_eq!(role_id("nope"), None);
}

#[test]
fn the_index_rows_read_the_same_as_python_rows() {
    // Rows as the core index writes them (the old program's field order and shapes): the window's
    // QML values equal them field for field.
    let data: Value = serde_json::from_str(INDEX_EXPECTED).unwrap();
    let mut seen = 0;
    for run in data["runs"].as_array().unwrap() {
        for row in run["rows"].as_array().unwrap() {
            let window = WindowRow::from_json(row).unwrap();
            for (field, _) in ROW_FIELDS {
                let mut want = row[field].clone();
                if field == "kinds" {
                    let mut kinds: Vec<Value> = want.as_array().unwrap().clone();
                    kinds.sort_by_key(|k| k.as_str().unwrap().to_owned());
                    want = Value::Array(kinds);
                }
                assert_eq!(window.qml(field), want, "{field}");
            }
            seen += 1;
        }
    }
    assert!(seen > 20, "{seen} rows");
}

#[test]
fn descending_follows_python() {
    assert!(is_descending(&json!(1)));
    assert!(is_descending(&json!(1.0)));
    assert!(is_descending(&json!(true)));
    assert!(is_descending(&json!("desc")));
    assert!(is_descending(&json!("descending")));
    assert!(!is_descending(&json!(0)));
    assert!(!is_descending(&json!(2)));
    assert!(!is_descending(&json!("asc")));
    assert!(!is_descending(&Value::Null));
}

#[test]
fn typing_arms_both_timers_and_a_toggle_searches_at_once() {
    let data = expected();
    let (mut win, be) = start(&data["scenarios"][0]);
    let changes = win.set_text(&be, "button");
    assert!(changes.text);
    assert_eq!(changes.debounce, Arm::Start);
    assert_eq!(changes.recent_timer, Arm::Start);
    assert!(!changes.reset, "nothing is searched until the wait ends");
    assert_eq!(win.set_text(&be, "button"), Changes::default());

    let changes = win.set_toggle(&be, 0, true);
    assert!(changes.toggles && changes.results && changes.reset);
    assert_eq!(changes.debounce, Arm::Stop);
    assert_eq!(win.set_toggle(&be, 0, true), Changes::default());
    assert_eq!(be.inner.lock().unwrap().saved["matchCase"], json!(true));

    let changes = win.add_recent(&be);
    assert!(changes.recent);
    assert_eq!(changes.recent_timer, Arm::Stop);
    assert_eq!(win.recent, vec!["button".to_string()]);
}

#[test]
fn an_edit_shows_the_results_again_and_a_refusal_names_why() {
    let data = expected();
    let (mut win, be) = start(&data["scenarios"][4]);
    win.set_text(&be, "t");
    win.set_look_in(&be, "this");
    win.commit();
    let rebuilt = be.inner.lock().unwrap().rebuilt;
    let (done, changes, refused) = win.remove_binding(&be, 2);
    assert!(done && refused.is_none());
    assert!(changes.undo && changes.results && changes.reset);
    assert_eq!(changes.rebuild_timer, Arm::Stop);
    assert_eq!(be.inner.lock().unwrap().rebuilt, rebuilt + 1);

    be.inner.lock().unwrap().edit = "error:Gone.".into();
    let (done, changes, refused) = win.remove_binding(&be, 2);
    assert!(!done);
    assert_eq!(changes, Changes::default());
    assert_eq!(
        refused,
        Some(Refused {
            title: "Can't change the binding",
            text: "Gone.".into()
        })
    );
    be.inner.lock().unwrap().edit = "generic".into();
    let (_, _, refused) = win.remove_binding(&be, 2);
    assert_eq!(refused.unwrap().text, REFUSED_GENERIC);
}

#[test]
fn undo_outcomes() {
    struct Undoing(UndoOutcome, Fake);
    impl SearchBackend for Undoing {
        fn rows(&self) -> Vec<Arc<WindowRow>> {
            self.1.rows()
        }
        fn status(&self) -> Option<IndexStatus> {
            None
        }
        fn labels(&self) -> &dyn Labels {
            self.1.labels()
        }
        fn load_state(&self) -> Value {
            json!({})
        }
        fn save_state(&self, _: &Value) {}
        fn set_clipboard(&self, _: &str) {}
        fn can_open(&self, _: &WindowRow) -> bool {
            true
        }
        fn device_name(&self, _: &str) -> Option<String> {
            None
        }
        fn parent_modes(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn describe(&self, _: &WindowRow) -> String {
            String::new()
        }
        fn remove_binding(&self, _: &WindowRow) -> Result<(), EditFailure> {
            Ok(())
        }
        fn change_vjoy_target(
            &self,
            _: &WindowRow,
            _: i64,
            _: &str,
            _: i64,
        ) -> Result<(), EditFailure> {
            Ok(())
        }
        fn can_undo(&self) -> bool {
            true
        }
        fn undo(&self) -> UndoOutcome {
            self.0.clone()
        }
        fn rebuild_open(&self) {}
    }
    let mut win = SearchWindow::default();
    let be = Undoing(UndoOutcome::Done, Fake::default());
    let (done, changes, refused) = win.undo(&be);
    assert!(done && changes.undo && changes.results && refused.is_none());
    let be = Undoing(UndoOutcome::Nothing { ended: true }, Fake::default());
    let (done, changes, _) = win.undo(&be);
    assert!(!done && changes.undo && !changes.results);
    let be = Undoing(UndoOutcome::Nothing { ended: false }, Fake::default());
    assert_eq!(win.undo(&be), (false, Changes::default(), None));
    let be = Undoing(
        UndoOutcome::Refused(Some("Running.".into())),
        Fake::default(),
    );
    let (done, changes, refused) = win.undo(&be);
    assert!(!done && changes.undo);
    assert_eq!(refused.unwrap().text, "Running.");
    // The status the index can't give: "building".
    assert_eq!(win.status_text(), "Indexing 0 of 0 profiles\u{2026}");
}

#[test]
fn listen_starts_hooks_and_stops() {
    let mut win = SearchWindow::default();
    let (start, changes) = win.listen(false);
    assert!(start.started && !start.hook_osc && changes.listen);
    assert_eq!(
        win.listen_error(),
        "OSC isn't listening, because Listen for OSC messages is off"
    );
    assert!(!win.listen(true).0.started);
    assert_eq!(
        win.stop_listen(),
        (
            false,
            Changes {
                listen: true,
                ..Changes::default()
            }
        )
    );
    assert_eq!(win.stop_listen(), (false, Changes::default()));
    let (start, _) = win.listen(true);
    assert!(start.hook_osc && win.listen_error().is_empty() && win.listening());
    assert!(win.stop_listen().0, "the OSC hook is taken off");
}

#[test]
fn heard_text_and_quotes() {
    assert_eq!(
        heard_text(true, "F5", "Keyboard"),
        ("F5".to_string(), "key:\"F5\"".to_string())
    );
    assert_eq!(
        heard_text(false, "Button 3", "T.16000M"),
        (
            "T.16000M Button 3".to_string(),
            "device:\"T.16000M\" \"Button 3\"".to_string()
        )
    );
    assert_eq!(quoted("a\"b"), "\"ab\"");
}

#[test]
fn state_round_trips_in_pythons_shape() {
    let be = Fake::default();
    let mut win = SearchWindow::new(&be);
    assert_eq!(
        win.state_value(),
        json!({
            "text": "", "matchCase": false, "wholeWord": false, "regex": false,
            "lookIn": "all", "filters": [], "suggestionsOn": false, "detailOpen": true,
            "recent": []
        })
    );
    win.load_state(&json!({"filters": ["osc", "key", "x"], "recent": ["a", 0, "", "b"]}));
    assert_eq!(win.state_value()["filters"], json!(["key", "osc"]));
    assert_eq!(win.state_value()["recent"], json!(["a", "b"]));
}

// ---- tags and matched letters (01 S141, S159, gripes 42 and 115)

fn two_sticks() -> Fake {
    let be = Fake::default();
    let row = |device: &str, label: &str| {
        Arc::new(WindowRow {
            source: "open".into(),
            source_name: "Glad tidings".into(),
            source_path: "p.xml".into(),
            device_guid: device.into(),
            device_name: device.into(),
            mode: "Default".into(),
            input_label: label.into(),
            ..WindowRow::default()
        })
    };
    be.inner.lock().unwrap().rows = vec![
        row("Gladiator", "Button 5"),
        row("Gladiator", "Button 15"),
        row("Pedals", "Button 5"),
    ];
    be
}

fn searched(be: &Fake, query: &str) -> SearchWindow {
    let mut win = SearchWindow::default();
    win.set_text(be, query);
    win.search(be);
    win.commit();
    win
}

#[test]
fn several_tags_must_all_match_exactly() {
    let be = two_sticks();
    assert_eq!(searched(&be, "Button 5").result_count(), 3);
    assert_eq!(searched(&be, "Button 5\u{1}").result_count(), 2);
    let win = searched(&be, "Gladiator\u{1}Button 5\u{1}");
    assert_eq!(win.result_count(), 1);
    assert_eq!(win.plain(2)["inputLabel"], json!("Button 5"));
}

#[test]
fn a_heading_names_its_matched_letters() {
    let be = two_sticks();
    let win = searched(&be, "glad");
    assert_eq!(win.plain(0)["highlights"], json!({"title": [[0, 4]]}));
    assert_eq!(win.plain(1)["highlights"], json!({"title": [[0, 4]]}));
    let win = searched(&be, "Button 5\u{1}");
    assert_eq!(win.plain(0)["highlights"], json!({}));
    assert_eq!(win.plain(2)["highlights"], json!({"inputLabel": [[0, 8]]}));
}

#[test]
fn messages_and_hints_read_the_tags_as_words() {
    let be = two_sticks();
    let mut win = searched(&be, "Gladiator\u{1}Pedls\u{1}");
    assert_eq!(
        win.nothing_found_text(),
        "Nothing found for 'Gladiator, Pedls' in All profiles."
    );
    assert_eq!(win.did_you_mean(), "", "a tag is exact: nothing is offered");
    win = searched(&be, "Button 5\u{1}Pedlas");
    assert_eq!(win.did_you_mean(), "Pedals");
    // The hint changes what was typed and keeps the tags.
    win.apply_hint(&be, "text:Pedals");
    assert_eq!(win.text, "Button 5\u{1}Pedals");
    assert_eq!(win.result_count(), 1);
}

#[test]
fn suggestions_are_for_the_typed_text() {
    let be = two_sticks();
    let mut win = searched(&be, "Button 5\u{1}");
    win.add_recent(&be);
    win.set_suggestions_on(&be, true);
    assert!(win.suggestions().is_empty(), "nothing is being typed");
    win.set_text(&be, "Button 5\u{1}Glad");
    assert!(win.suggestions().contains(&"Gladiator".to_owned()));
    win.set_text(&be, "Butt");
    assert!(win.suggestions().iter().all(|s| !s.contains('\u{1}')));
}
