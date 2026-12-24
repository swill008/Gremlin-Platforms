// SPDX-License-Identifier: GPL-3.0-only

//! The Health window rules against saved answers of the old program's `HealthModel`: `testdata/expected.json` is
//! its state after each operation (with the signals it emitted, in order), saved answers, kept by hand; first recorded over a stand-in index and the old health module, and fakes for
//! what the program supplies. The same operations run here over the same fakes and every
//! state must be equal (rows and their roles, checks and counts, status, picked lines,
//! clipboard, edits made, Undo state, refused boxes, signals).

use super::*;
use std::collections::{HashMap, HashSet};

const EXPECTED: &str = include_str!("testdata/expected.json");

#[derive(Clone)]
struct Record {
    name: String,
    done: bool,
}

#[derive(Default)]
struct FakeState {
    rows: Vec<Arc<WindowRow>>,
    findings: HashMap<String, Vec<HealthFinding>>,
    raising: HashSet<String>,
    counts_fail: bool,
    /// Devices that have a module here (D-OFFLINE-EDIT).
    modules: HashSet<String>,
    device_names: HashMap<String, String>,
    refuse_on: i64,
    refuse_generic: bool,
    refuse_undo: String,
    refuse_undo_at: i64,
    unsaved: bool,
    edits: Vec<Value>,
    undo_calls: i64,
    clip: Vec<String>,
    rebuilt: usize,
    unfollow: usize,
    groups: Vec<Vec<Record>>,
    pending: Vec<Record>,
    profile: i64,
    undo_profile: i64,
}

/// The fakes: what the scenario's `config` and `config` ops set.
struct Fake {
    inner: Mutex<FakeState>,
}

/// The key the old program fake finds a row's findings by.
fn fkey(row: &WindowRow) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}",
        row.source,
        row.source_path,
        row.device_guid,
        row.mode,
        row.input_label,
        row.binding_index,
        row.path.join("/")
    )
}

impl Fake {
    fn new(config: &Value, rows: &Value) -> Fake {
        let fake = Fake {
            inner: Mutex::new(FakeState {
                refuse_on: -1,
                refuse_undo_at: -1,
                unsaved: true,
                profile: 1,
                ..FakeState::default()
            }),
        };
        fake.set_rows(rows);
        fake.set_config(config);
        fake
    }

    fn set_rows(&self, rows: &Value) {
        let mut st = self.inner.lock().unwrap();
        st.rows = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| Arc::new(WindowRow::from_json(r).unwrap()))
            .collect();
        for (data, row) in rows.as_array().unwrap().iter().zip(st.rows.clone()) {
            let key = fkey(&row);
            let found: Vec<HealthFinding> = data["_findings"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .map(|f| HealthFinding {
                            check: f[0].as_str().unwrap().to_owned(),
                            why: f[1].as_str().unwrap().to_owned(),
                            fix: f[2].as_str().unwrap().to_owned(),
                            detail: String::new(),
                            path: String::new(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            st.findings.insert(key.clone(), found);
            if data["_raise"].as_bool().unwrap_or(false) {
                st.raising.insert(key);
            }
        }
    }

    fn set_config(&self, config: &Value) {
        let mut st = self.inner.lock().unwrap();
        if let Some(rows) = config.get("rows") {
            drop(st);
            self.set_rows(rows);
            st = self.inner.lock().unwrap();
        }
        if let Some(list) = config["modules"].as_array() {
            st.modules = list
                .iter()
                .filter_map(|g| g.as_str().map(str::to_owned))
                .collect();
        }
        if let Some(v) = config["counts_fail"].as_bool() {
            st.counts_fail = v;
        }
        if let Some(map) = config["device_names"].as_object() {
            st.device_names = map
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                .collect();
        }
        if let Some(v) = config["refuse_on"].as_i64() {
            st.refuse_on = v;
        }
        if let Some(v) = config["refuse_generic"].as_bool() {
            st.refuse_generic = v;
        }
        if let Some(v) = config["refuse_undo"].as_str() {
            st.refuse_undo = v.to_owned();
        }
        if let Some(v) = config["refuse_undo_at"].as_i64() {
            st.refuse_undo_at = v;
        }
        if let Some(v) = config["unsaved"].as_bool() {
            st.unsaved = v;
        }
    }

    fn new_profile(&self) {
        self.inner.lock().unwrap().profile += 1;
    }
}

impl FakeState {
    fn live(&self) -> bool {
        !self.groups.is_empty() && self.profile == self.undo_profile && self.unsaved
    }

    fn try_undo(&mut self, record: &mut Record) -> Result<(), EditFailure> {
        let attempt = self.undo_calls;
        self.undo_calls += 1;
        if attempt == self.refuse_undo_at
            || (!self.refuse_undo.is_empty() && self.refuse_undo_at < 0)
        {
            return Err(if self.refuse_undo == "generic" {
                None
            } else {
                Some(self.refuse_undo.clone())
            });
        }
        record.done = true;
        self.edits.push(json!(["undo", record.name]));
        Ok(())
    }
}

impl HealthBackend for Fake {
    fn rows(&self) -> Vec<Arc<WindowRow>> {
        self.inner.lock().unwrap().rows.clone()
    }

    fn findings(&self, rows: &[Arc<WindowRow>]) -> Vec<Vec<HealthFinding>> {
        let st = self.inner.lock().unwrap();
        rows.iter()
            .map(|r| {
                let key = fkey(r);
                if st.raising.contains(&key) {
                    return Vec::new();
                }
                st.findings.get(&key).cloned().unwrap_or_default()
            })
            .collect()
    }

    fn counts(&self, rows: &[Arc<WindowRow>]) -> Option<BTreeMap<String, i64>> {
        let st = self.inner.lock().unwrap();
        if st.counts_fail || rows.iter().any(|r| st.raising.contains(&fkey(r))) {
            return None;
        }
        let mut total: BTreeMap<String, i64> = core_health::CHECKS
            .iter()
            .map(|c| ((*c).to_owned(), 0))
            .collect();
        for row in rows {
            for found in st.findings.get(&fkey(row)).into_iter().flatten() {
                *total.get_mut(&found.check).unwrap() += 1;
            }
        }
        Some(total)
    }

    fn set_clipboard(&self, text: &str) {
        self.inner.lock().unwrap().clip.push(text.to_owned());
    }

    fn device_name(&self, guid: &str) -> Option<String> {
        let st = self.inner.lock().unwrap();
        Some(st.device_names.get(guid).cloned().unwrap_or_default())
    }

    fn can_open(&self, guid: &str, _name: &str) -> bool {
        self.inner.lock().unwrap().modules.contains(guid)
    }

    fn describe(&self, row: &WindowRow) -> String {
        format!("{}/{}/{}", row.action_tag, row.input_label, row.mode)
    }

    fn remove_binding(&self, row: &WindowRow) -> Result<(), EditFailure> {
        let mut st = self.inner.lock().unwrap();
        let nth = st
            .edits
            .iter()
            .filter(|c| c[0].as_str() != Some("undo"))
            .count() as i64;
        if nth == st.refuse_on {
            return Err(if st.refuse_generic {
                None
            } else {
                Some(format!("{} is no longer in the profile.", row.input_label))
            });
        }
        st.edits.push(json!([
            "remove",
            row.input_label,
            row.binding_index,
            row.path
        ]));
        st.pending.push(Record {
            name: format!("remove {}", row.input_label),
            done: false,
        });
        Ok(())
    }

    fn change_vjoy_target(
        &self,
        row: &WindowRow,
        vjoy_id: i64,
        kind: &str,
        control: i64,
    ) -> Result<(), EditFailure> {
        let mut st = self.inner.lock().unwrap();
        st.edits
            .push(json!(["change", row.input_label, vjoy_id, kind, control]));
        st.pending.push(Record {
            name: format!("change {}", row.input_label),
            done: false,
        });
        Ok(())
    }

    fn link_file(&self, row: &WindowRow, path: &str) -> Result<(), EditFailure> {
        let mut st = self.inner.lock().unwrap();
        st.edits.push(json!(["link", row.input_label, path]));
        st.pending.push(Record {
            name: format!("link {}", row.input_label),
            done: false,
        });
        Ok(())
    }

    fn finish_edits(&self) {
        let mut st = self.inner.lock().unwrap();
        if st.pending.is_empty() {
            return;
        }
        if st.undo_profile != st.profile {
            st.groups.clear();
        }
        st.undo_profile = st.profile;
        let group = std::mem::take(&mut st.pending);
        st.groups.push(group);
    }

    fn can_undo(&self) -> bool {
        self.inner.lock().unwrap().live()
    }

    fn undo(&self) -> UndoOutcome {
        let mut st = self.inner.lock().unwrap();
        if !st.live() {
            if !st.groups.is_empty() {
                st.groups.clear();
                return UndoOutcome::Nothing { ended: true };
            }
            return UndoOutcome::Nothing { ended: false };
        }
        let mut group = st.groups.pop().unwrap();
        while let Some(last) = group.last().cloned() {
            let mut record = last;
            if let Err(why) = st.try_undo(&mut record) {
                if !record.done {
                    st.groups.push(group);
                }
                return UndoOutcome::Refused(why);
            }
            group.pop();
        }
        UndoOutcome::Done
    }

    fn rebuild_open(&self) {
        self.inner.lock().unwrap().rebuilt += 1;
    }

    fn follow(&self) {
        // The index is read again once (the fresh index).
        self.inner.lock().unwrap().rebuilt += 1;
    }

    fn unfollow(&self) {
        self.inner.lock().unwrap().unfollow += 1;
    }
}

fn sig_json(sig: &Sig) -> Value {
    match sig {
        Sig::LookIn => json!(["LookIn"]),
        Sig::Checks => json!(["Checks"]),
        Sig::Results => json!(["Results"]),
        Sig::Selection => json!(["Selection"]),
        Sig::Undo => json!(["Undo"]),
        Sig::Reset => json!(["Reset"]),
        Sig::SelectedData => json!(["SelectedData"]),
        Sig::Refused(r) => json!(["Refused", r.title, r.text]),
    }
}

/// The model's side of a change: the list commits where it resets; the signals as logged.
fn apply(win: &mut HealthWindow, changes: &Changes, log: &mut Vec<Value>) {
    for sig in &changes.signals {
        if *sig == Sig::Reset {
            win.commit();
        }
        log.push(sig_json(sig));
    }
}

fn snapshot(win: &HealthWindow, be: &Fake) -> Value {
    let rows: Vec<Value> = (0..win.row_count())
        .map(|i| Value::Object(win.plain(i as i64)))
        .collect();
    let st = be.inner.lock().unwrap();
    json!({
        "rows": rows,
        "lookIn": win.look_in,
        "checks": win.checks(),
        "problemCount": win.problem_count(),
        "profileCount": win.profile_count(),
        "statusText": win.status_text(),
        "selectedRows": win.selected_row_numbers(),
        "selectedCount": win.selected_count(),
        "canUndo": st.live(),
        "clip": st.clip,
        "edits": st.edits,
        "rebuilt": st.rebuilt,
        "undoDepth": st.groups.len(),
        "unfollow": st.unfollow,
    })
}

/// Runs one operation; returns what the old program call returned (`null` for none).
fn run_op(win: &mut HealthWindow, be: &Fake, op: &Value, log: &mut Vec<Value>) -> Value {
    let row = op["row"].as_i64().unwrap_or(-1);
    let arg_str = || op["arg"].as_str().unwrap().to_owned();
    let flag = |name: &str| op[name].as_bool().unwrap_or(false);
    let changes = match op["op"].as_str().unwrap() {
        "look_in" => win.set_look_in(be, &arg_str()),
        "set_check" => win.set_check(
            be,
            op["name"].as_str().unwrap(),
            op["arg"].as_bool().unwrap(),
        ),
        "toggle_fold" => win.toggle_fold(be, row),
        "select" => win.select(row, flag("ctrl"), flag("shift")),
        "clear_selection" => win.clear_selection(),
        "get" => return Value::Object(win.plain(row)),
        "why" => return win.why(row),
        "copy_text" => return json!(win.copy_text(be)),
        "open_message" => return json!(win.open_message(be, row)),
        "fixes" => return win.fixes(),
        "remove_question" => return json!(win.remove_question(be)),
        "change_target_start" => return win.change_target_start(),
        "remove_selected" => {
            let (done, changes) = win.remove_selected(be);
            apply(win, &changes, log);
            return json!(done);
        }
        "change_target" => {
            let (done, changes) = win.change_target(
                be,
                op["vjoy"].as_i64().unwrap(),
                op["kind"].as_str().unwrap(),
                op["control"].as_i64().unwrap(),
            );
            apply(win, &changes, log);
            return json!(done);
        }
        "undo" => {
            let (done, changes) = win.undo(be);
            apply(win, &changes, log);
            return json!(done);
        }
        "health_changed" => win.on_health_changed(be),
        "close" => win.close(be),
        "new_profile" => {
            be.new_profile();
            Changes::default()
        }
        "config" => {
            be.set_config(op);
            Changes::default()
        }
        other => panic!("unknown op {other}"),
    };
    apply(win, &changes, log);
    Value::Null
}

#[test]
fn the_window_matches_the_saved_answers() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut steps = 0;
    for scenario in expected["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let be = Fake::new(&scenario["config"], &scenario["rows"]);
        let mut win = HealthWindow::default();
        let mut log = Vec::new();
        let started = win.start(&be);
        apply(&mut win, &started, &mut log);
        assert_eq!(snapshot(&win, &be), scenario["initial"], "{name}: initial");
        for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            log.clear();
            let op = &step["op"];
            let ret = run_op(&mut win, &be, op, &mut log);
            let at = format!("{name}: step {i} {op}");
            assert_eq!(ret, step["ret"], "{at}: returned");
            assert_eq!(Value::Array(log.clone()), step["signals"], "{at}: signals");
            assert_eq!(snapshot(&win, &be), step["after"], "{at}: state");
            steps += 1;
        }
    }
    assert!(steps > 250, "{steps} steps");
}

/// D-OFFLINE-EDIT (03 S150, 01 S197). Fails on the old code: Open's message came for every
/// "Not plugged in" row, module or not; now only a device with no module has it.
#[test]
fn open_works_for_an_unplugged_device_with_a_module_and_says_so_for_one_without() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut checked = 0;
    for scenario in expected["scenarios"].as_array().unwrap() {
        let be = Fake::new(&scenario["config"], &scenario["rows"]);
        let mut win = HealthWindow::default();
        let mut log = Vec::new();
        let started = win.start(&be);
        apply(&mut win, &started, &mut log);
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
            log.clear();
            run_op(&mut win, &be, op, &mut log);
        }
    }
    assert!(
        checked > 0,
        "no scenario asks Open about an unplugged device"
    );
}

#[test]
fn checks_labels_links_and_roles_are_the_programs() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let checks: Vec<&str> = expected["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert_eq!(checks, core_health::CHECKS);
    for (name, label) in expected["labels"].as_object().unwrap() {
        assert_eq!(core_health::label(name), label.as_str().unwrap());
    }
    let links = expected["fix_links"].as_object().unwrap();
    assert_eq!(links.len(), FIX_LINKS.len());
    for (name, command) in FIX_LINKS {
        assert_eq!(links[name].as_str(), Some(command));
    }
    let roles_expected: Vec<&str> = expected["role_names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    assert_eq!(roles(), roles_expected);
}

#[test]
fn fix_text_links_the_places_it_names_and_escapes_the_rest() {
    assert_eq!(
        fix_html("Set it up in Tools \u{203a} Drivers & <go>."),
        "Set it up in <a href=\"tools.drivers\">Tools \u{203a} Drivers</a> &amp; &lt;go&gt;."
    );
    assert_eq!(fix_html(""), "");
}

#[test]
fn the_picked_line_as_text() {
    let row = WindowRow {
        source_name: "Elite".into(),
        device_name: "Stick".into(),
        mode: "Default".into(),
        input_label: "Button 2".into(),
        custom_name: "Gear".into(),
        text: "vJoy 3 Button 2".into(),
        targets: vec!["vJoy 3 Button 2".into(), "Key B".into()],
        ..WindowRow::default()
    };
    assert_eq!(
        row_line(&row, &["Gone.".into(), "Twice.".into()]),
        "Elite \u{203a} Stick \u{203a} Default \u{203a} Gear (Button 2): vJoy 3 Button 2 \u{2192} \
         vJoy 3 Button 2, Key B \u{b7} Gone. Twice."
    );
}

/// 01 S208: "Not linked" is a check of its own. The top line counts it by itself, the Why
/// panel gives the path as it came and Link…, and Link… is one change with one Undo. Fails on
/// the old code: there was no such check, no `detail`, no `canLink`, no `link_file`.
#[test]
fn a_file_waiting_to_be_linked_is_counted_by_itself_and_linked_with_one_undo() {
    let row = Arc::new(WindowRow {
        source: "open".into(),
        source_name: "shots".into(),
        source_path: "C:/p/shots.xml".into(),
        device_guid: "G".into(),
        device_name: "Test Stick".into(),
        mode: "Default".into(),
        input_label: "Button 20".into(),
        action_tag: "run-command".into(),
        ..WindowRow::default()
    });
    let be = Fake::new(&json!({}), &json!([]));
    {
        let mut st = be.inner.lock().unwrap();
        st.rows = vec![row.clone()];
        st.findings.insert(
            fkey(&row),
            vec![HealthFinding {
                check: "notLinked".into(),
                why: "Button 20 starts a program.".into(),
                fix: "You don't have to link it.".into(),
                detail: "<user>\\tools\\hello.exe --quiet".into(),
                path: "<user>\\tools\\hello.exe".into(),
            }],
        );
    }
    let mut win = HealthWindow::default();
    let mut log = Vec::new();
    let started = win.start(&be);
    apply(&mut win, &started, &mut log);
    assert_eq!(
        win.status_text(),
        "0 problems and 1 file not linked in 1 profile"
    );
    assert_eq!(win.problem_count(), 0);
    // Rows: the profile, the device, the line.
    let why = win.why(2);
    assert_eq!(why["findings"][0]["canLink"], json!(true));
    assert_eq!(
        why["findings"][0]["detail"],
        json!("<user>\\tools\\hello.exe --quiet")
    );
    assert_eq!(
        why["findings"][0]["path"],
        json!("<user>\\tools\\hello.exe")
    );
    assert!(!win.link_file(&be, 1, "C:\\x\\hello.exe").0, "a header");
    let (done, changes) = win.link_file(&be, 2, "C:\\x\\hello.exe");
    apply(&mut win, &changes, &mut log);
    assert!(done);
    assert_eq!(
        be.inner.lock().unwrap().edits,
        [json!(["link", "Button 20", "C:\\x\\hello.exe"])]
    );
    assert!(win.undo(&be).0, "one Undo takes the link back");
    assert_eq!(be.inner.lock().unwrap().edits.len(), 2);
}

#[test]
fn the_top_line_is_unchanged_when_nothing_waits_for_a_link() {
    let win = HealthWindow::default();
    assert_eq!(win.status_text(), "0 problems in 0 profiles");
}
