// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page against saved answers of the old program's `OscLayoutModel` (golden.json, saved
//! answers, first recorded over an old copy; the pane's props trimmed by the user's answer 3 a):
//! OSC's inputs and their settings lines, the layout, the filters and Patterns, live values and
//! follow, Send Test, Edit Settings, Feedback rows and their form's editor, step by step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gremlin_core::event::InputType;
use serde_json::{json, Map, Value};

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::control_layout::{Event, PageError, ProfileAccess, Res, Row, RowChange};
use crate::binding_pages::hardware_layout::normalize;
use crate::binding_pages::keyboard_layout::KeyLayout;
use crate::binding_pages::testkit::{event_line, run_engine_op, FakePage, Golden, Log};
use crate::osc_feedback_window::Arg;
use gremlin_core::py_repr::format_g as num;

mod walk;

struct OFake {
    base: FakePage,
    log: Log,
    /// The layouts the fake backend's restore kept for the page to write (B1).
    restored: Rc<RefCell<Vec<Value>>>,
    rows: RefCell<Vec<Value>>,
    layout: RefCell<Value>,
    names: RefCell<Value>,
    feedback: RefCell<Vec<Value>>,
    targets: RefCell<Vec<Value>>,
    live: RefCell<Map<String, Value>>,
    presses: RefCell<Vec<String>>,
    now: Cell<f64>,
    seen: RefCell<Vec<String>>,
    serial: Cell<i64>,
    label: RefCell<String>,
    delay: Cell<i64>,
    ids: Cell<i64>,
    update_errors: Value,
    has_actions: Vec<String>,
    action_inputs: Vec<(String, String)>,
    actions: Vec<(String, String)>,
    logical: Vec<(String, String)>,
    vjoy: Vec<i64>,
    new_row: Value,
    templates: Value,
    highlight: Cell<bool>,
    suspend: Cell<bool>,
    running: Cell<bool>,
    send_ok: Cell<bool>,
    write_fails: Cell<bool>,
    companion_fails: Cell<bool>,
    nested: Cell<bool>,
    notices: RefCell<Vec<OscNotice>>,
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_object()
        .map(|o| {
            o.iter()
                .map(|(k, n)| (k.clone(), n.as_str().unwrap().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// `json.dumps(v, sort_keys=True, separators=(",", ":"))`.
fn js(v: &Value) -> String {
    fn canon(v: &Value) -> Value {
        match v {
            Value::Object(o) => {
                let mut keys: Vec<&String> = o.keys().collect();
                keys.sort();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), canon(&o[k])))
                        .collect(),
                )
            }
            Value::Array(a) => Value::Array(a.iter().map(canon).collect()),
            other => other.clone(),
        }
    }
    canon(v).to_string()
}

impl OFake {
    fn new(sc: &Value, log: Log) -> Self {
        let mut base_sc = sc.clone();
        base_sc["guid"] = json!(gremlin_core::modules::UUID_OSC);
        let base = FakePage::new(&base_sc, log.clone());
        // The backend's once-registered restore (B1): it can't write OSC's file under the
        // lock, so it keeps the layout for the page.
        let restored: Rc<RefCell<Vec<Value>>> = Rc::default();
        let kept = restored.clone();
        *base.restore_hook.borrow_mut() = Some(Box::new(move |memo: &Value| {
            kept.borrow_mut().push(memo.clone());
        }));
        Self {
            base,
            log,
            restored,
            rows: RefCell::new(sc["osc_inputs"].as_array().cloned().unwrap()),
            layout: RefCell::new(sc["layout"].clone()),
            names: RefCell::new(sc["names"].clone()),
            feedback: RefCell::new(sc["feedback"].as_array().cloned().unwrap()),
            targets: RefCell::new(sc["targets"].as_array().cloned().unwrap()),
            live: RefCell::new(sc["live"].as_object().cloned().unwrap()),
            presses: RefCell::new(Vec::new()),
            now: Cell::new(sc["now"].as_f64().unwrap()),
            seen: RefCell::new(
                sc["seen"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap().to_owned())
                    .collect(),
            ),
            serial: Cell::new(0),
            label: RefCell::new(String::new()),
            delay: Cell::new(sc["delay"].as_i64().unwrap()),
            ids: Cell::new(0),
            update_errors: sc.get("update_errors").cloned().unwrap_or(json!({})),
            has_actions: sc
                .get("has_actions")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_str().unwrap().to_owned()).collect())
                .unwrap_or_default(),
            action_inputs: pairs(&sc["action_inputs"]),
            actions: pairs(&sc["actions"]),
            logical: pairs(&sc["logical"]),
            vjoy: sc["vjoy_ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect(),
            new_row: sc["new_row"].clone(),
            templates: sc["templates"].clone(),
            highlight: Cell::new(sc.get("highlight").and_then(Value::as_bool).unwrap_or(true)),
            suspend: Cell::new(false),
            running: Cell::new(false),
            send_ok: Cell::new(sc.get("send_ok").and_then(Value::as_bool).unwrap_or(true)),
            write_fails: Cell::new(false),
            companion_fails: Cell::new(false),
            nested: Cell::new(false),
            notices: RefCell::new(Vec::new()),
        }
    }
    fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }
    fn input_of(d: &Value) -> OscInput {
        let f = |k: &str| d[k].as_f64().unwrap();
        let t = |k: &str| d[k].as_str().unwrap().to_owned();
        OscInput {
            uid: t("uid"),
            input_type: if d["kind"] == "axis" {
                InputType::JoystickAxis
            } else {
                InputType::JoystickButton
            },
            input_id: d["id"].as_i64().unwrap(),
            label: t("label"),
            mode: t("mode"),
            source: d["source"].as_i64().unwrap(),
            range_min: f("range_min"),
            range_max: f("range_max"),
            enc_format: t("enc_format"),
            enc_output: t("enc_output"),
            enc_step: f("enc_step"),
            enc_accel: t("enc_accel"),
            delay_ms: d["delay_ms"].as_i64(),
            cmd_mode: t("cmd_mode"),
            data: d["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect(),
            trigger: d["trigger"].as_bool().unwrap(),
            invert: d["invert"].as_bool().unwrap(),
            deadzone: (
                d["deadzone"][0].as_f64().unwrap(),
                d["deadzone"][1].as_f64().unwrap(),
            ),
            is_pattern: d["is_pattern"].as_bool().unwrap(),
        }
    }
    fn row(&self, uid: &str) -> Option<Value> {
        self.rows.borrow().iter().find(|d| d["uid"] == uid).cloned()
    }
}

/// `fnmatch.fnmatchcase` for `*` and `?`.
fn glob(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => (0..=text.len()).any(|n| glob(rest, &text[n..])),
        Some(('?', rest)) => !text.is_empty() && glob(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && glob(rest, &text[1..]),
    }
}

fn pattern_check(text: &str, allow: bool) -> String {
    if text.contains('!') {
        "bad pattern".into()
    } else if !allow && text.contains(['*', '?']) {
        "no patterns here".into()
    } else {
        String::new()
    }
}

impl ProfileAccess for OFake {
    forward_profile!(base);
}

impl OscBackend for OFake {
    fn take_restored(&mut self) -> Vec<Value> {
        std::mem::take(&mut *self.restored.borrow_mut())
    }
    fn take_notices(&self) -> Vec<OscNotice> {
        std::mem::take(&mut *self.notices.borrow_mut())
    }
    fn event(&self, event: &Event) {
        self.put(event_line(event));
    }
    fn rows_changed(&self, change: RowChange) {
        let line = event_line(&change.event());
        match change {
            RowChange::Changed { roles, .. } if !roles.is_empty() => {
                let names: Vec<String> = crate::binding_pages::control_layout::ROLES
                    .iter()
                    .map(|r| (*r).to_owned())
                    .chain(extra_defaults().into_iter().map(|(n, _)| n))
                    .collect();
                let shown: Vec<&str> = roles
                    .iter()
                    .map(|r| {
                        names[(r - crate::binding_pages::control_layout::USER_ROLE - 1) as usize]
                            .as_str()
                    })
                    .collect();
                self.put(format!("{line}[{}]", shown.join(",")));
            }
            _ => self.put(line),
        }
    }
    fn osc_event(&self, event: &OscEvent) {
        self.put(match event {
            OscEvent::FeedbackMessageChanged => "feedbackMessageChanged".into(),
            OscEvent::FeedbackEditorChanged => "feedbackEditorChanged".into(),
            OscEvent::StampChanged => "stampChanged".into(),
            OscEvent::FollowInput(k) => format!("followInput|{k}"),
        });
    }
    fn inputs(&self) -> Vec<OscInput> {
        self.rows.borrow().iter().map(Self::input_of).collect()
    }
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String> {
        self.inputs()
            .into_iter()
            .find(|r| r.input_type == kind && r.input_id == id)
            .map(|r| r.uid)
    }
    fn layout(&self) -> (KeyLayout, Vec<(String, String)>) {
        let l = self.layout.borrow();
        let strs = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| a.iter().map(|x| x.as_str().unwrap().to_owned()).collect())
                .unwrap_or_default()
        };
        let raw = KeyLayout {
            groups: strs(&l["groups"]),
            order: strs(&l["order"]),
            group_of: pairs(&l["group_of"]),
        };
        (normalize(&raw), pairs(&self.names.borrow()))
    }
    fn set_layout(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        let doc = json!({
            "groups": layout.groups,
            "order": layout.order,
            "group_of": Value::Object(layout.group_of.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
        });
        let names = Value::Object(names.iter().map(|(k, v)| (k.clone(), json!(v))).collect());
        self.put(format!("set_layout({},{})", js(&doc), js(&names)));
        *self.layout.borrow_mut() = doc;
        *self.names.borrow_mut() = names;
    }
    fn rows_dict(&self) -> Value {
        Value::Array(self.rows.borrow().clone())
    }
    fn load_rows(&mut self, rows: &Value) {
        self.put(format!("load_rows({})", js(rows)));
        *self.rows.borrow_mut() = rows.as_array().cloned().unwrap_or_default();
        self.put("mark_dirty".into());
    }
    fn delete_row(&mut self, uid: &str) {
        self.put(format!("delete_row({uid})"));
        self.rows.borrow_mut().retain(|d| d["uid"] != uid);
    }
    fn stored_feedback(&self) -> Vec<Value> {
        self.feedback.borrow().clone()
    }
    fn read_feedback(&self) -> Vec<Value> {
        self.feedback.borrow().clone()
    }
    fn write_feedback(&mut self, rows: &[Value]) -> Result<(), String> {
        if self.write_fails.get() {
            return Err("disk full".into());
        }
        self.put(format!(
            "write_feedback({FEEDBACK_WHO},{})",
            js(&Value::Array(rows.to_vec()))
        ));
        *self.feedback.borrow_mut() = rows.to_vec();
        Ok(())
    }
    fn read_targets(&self) -> Vec<Value> {
        self.targets.borrow().clone()
    }
    fn clean_row(&self, row: &Value) -> Value {
        row.clone()
    }
    fn new_id(&self) -> String {
        self.ids.set(self.ids.get() + 1);
        format!("new{}", self.ids.get())
    }
    fn new_row(&self) -> Value {
        self.new_row.clone()
    }
    fn action_inputs(&self) -> Vec<(String, String)> {
        if self.base.profile {
            self.action_inputs.clone()
        } else {
            Vec::new()
        }
    }
    fn stateful_labels(&self) -> Vec<(String, String)> {
        if self.base.profile {
            self.actions.clone()
        } else {
            Vec::new()
        }
    }
    fn logical_names(&self) -> Vec<(String, String)> {
        self.logical.clone()
    }
    fn vjoy_ids(&self) -> Vec<i64> {
        self.vjoy.clone()
    }
    fn check_pattern(&self, address: &str) -> String {
        pattern_check(address, false)
    }
    fn companion_target(&self) -> Result<String, String> {
        let found = self
            .targets
            .borrow()
            .iter()
            .find(|t| t["companion"] == true)
            .map(|t| t["id"].as_str().unwrap().to_owned());
        if let Some(id) = found {
            return Ok(id);
        }
        if self.companion_fails.get() {
            return Err("no companion".into());
        }
        self.put(format!("ensure_companion_target({FEEDBACK_WHO})"));
        self.targets.borrow_mut().push(json!({
            "id": "companion", "name": "Companion", "host": "127.0.0.1", "port": 12321,
            "companion": true
        }));
        Ok("companion".into())
    }
    fn template_row(&self, kind: &str, target_id: &str) -> Result<Value, String> {
        let found = &self.templates[kind];
        if let Some(why) = found.as_str() {
            return Err(why.to_owned());
        }
        let mut row = found.clone();
        row["target"] = json!(target_id);
        Ok(row)
    }
    fn live(&self, uid: &str) -> Option<Value> {
        self.live.borrow().get(uid).cloned()
    }
    fn take_press(&self, uid: &str) -> bool {
        let mut p = self.presses.borrow_mut();
        let found = p.iter().position(|u| u == uid);
        if let Some(i) = found {
            p.remove(i);
        }
        found.is_some()
    }
    fn now(&self) -> f64 {
        self.now.get()
    }
    fn seen_addresses(&self) -> Vec<String> {
        self.seen.borrow().clone()
    }
    fn seen_matching(&self, address: &str, seen: Option<&[String]>) -> Vec<String> {
        let text = gremlin_core::pytext::strip(address);
        if text.is_empty() || text.contains('!') {
            return Vec::new();
        }
        let own;
        let seen = match seen {
            Some(s) => s,
            None => {
                own = self.seen.borrow().clone();
                &own
            }
        };
        let pat: Vec<char> = text.chars().collect();
        if text.contains(['*', '?']) {
            seen.iter()
                .filter(|a| glob(&pat, &a.chars().collect::<Vec<_>>()))
                .cloned()
                .collect()
        } else {
            seen.iter()
                .filter(|a| {
                    gremlin_core::pytext::casefold(a) == gremlin_core::pytext::casefold(text)
                })
                .cloned()
                .collect()
        }
    }
    fn last_edit(&self) -> (i64, String) {
        (self.serial.get(), self.label.borrow().clone())
    }
    fn emit_modified(&self) {
        self.put("emit_modified".into());
    }
    fn highlighting_free(&self) -> bool {
        self.highlight.get() && !self.suspend.get() && !self.running.get()
    }
    fn update_settings(&mut self, uid: &str, settings: &Value) -> String {
        self.put(format!("update_settings({uid},{})", js(settings)));
        if let Some(why) = self.update_errors[uid].as_str().filter(|w| !w.is_empty()) {
            return why.to_owned();
        }
        let mut rows = self.rows.borrow_mut();
        let Some(row) = rows.iter_mut().find(|d| d["uid"] == uid) else {
            return "That input no longer exists.".into();
        };
        for (key, value) in settings.as_object().unwrap() {
            match key.as_str() {
                "address" => row["label"] = json!(value.as_str().unwrap_or("")),
                "deadzone_low" => row["deadzone"][0] = value.clone(),
                "deadzone_high" => row["deadzone"][1] = value.clone(),
                "invert" | "mode" | "trigger" | "delay_ms" | "range_min" | "range_max" => {
                    row[key] = value.clone();
                }
                _ => {}
            }
        }
        if self.nested.get() {
            self.notices.borrow_mut().push(OscNotice::Modified);
        }
        String::new()
    }
    fn has_actions(&self, uid: &str) -> bool {
        self.has_actions.iter().any(|u| u == uid)
    }
    fn settings_of(&self, uid: &str) -> Value {
        let d = self.row(uid).unwrap();
        json!({
            "mode": d["mode"], "cmd_mode": d["cmd_mode"], "data": d["data"],
            "source": d["source"], "range_min": d["range_min"], "range_max": d["range_max"],
            "trigger": d["trigger"], "delay_ms": d["delay_ms"],
            "enc_format": d["enc_format"], "enc_step": d["enc_step"],
            "enc_output": d["enc_output"], "enc_accel": d["enc_accel"],
            "invert": d["invert"], "deadzone_low": d["deadzone"][0],
            "deadzone_high": d["deadzone"][1],
        })
    }
    fn companion_text(&self, uid: &str) -> String {
        format!(
            "companion for {}",
            self.row(uid).unwrap()["label"].as_str().unwrap()
        )
    }
    fn copy_text(&self, text: &str) {
        self.put(format!("copy_text({text})"));
    }
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool {
        let shown = value.map_or_else(|| "-".to_owned(), gremlin_core::py_repr::float_repr);
        self.put(format!("send_test({uid},{kind},{shown})"));
        self.send_ok.get()
    }
    fn release_delay_ms(&self) -> i64 {
        self.delay.get()
    }
    fn schedule_release(&self, _uid: &str, ms: i64) {
        self.put(format!("schedule_release({ms})"));
    }
    fn address_error(&self, address: &str) -> String {
        pattern_check(address, true)
    }
    fn setting_keys(&self) -> Vec<String> {
        [
            "mode",
            "cmd_mode",
            "data",
            "source",
            "range_min",
            "range_max",
            "trigger",
            "delay_ms",
            "enc_format",
            "enc_step",
            "enc_output",
            "enc_accel",
        ]
        .map(String::from)
        .to_vec()
    }
    fn shaping_keys(&self) -> Vec<String> {
        ["invert", "deadzone_low", "deadzone_high"]
            .map(String::from)
            .to_vec()
    }
}

type Model = ControlLayout<OscPage<OFake>>;

fn golden() -> Golden {
    Golden::new(
        include_str!("testdata/golden.json"),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/binding_pages/osc_layout/testdata/golden.json"
        ),
    )
}

fn arg(v: &Value) -> Arg {
    match v {
        Value::Bool(b) => Arg::flag(*b),
        Value::String(s) => Arg::text(s),
        other => Arg::text(&other.to_string()),
    }
}

fn run_op(m: &mut Model, op: &Value) -> Res<Value> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    let list = |i: usize| -> Vec<String> {
        args[i]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    };
    let unit = Ok(Value::Null);
    match name {
        "feedback_changed" => {
            m.on_feedback_changed();
            unit
        }
        "logical_changed" => {
            m.on_logical_changed();
            unit
        }
        "osc_modified" => {
            m.on_osc_modified();
            unit
        }
        "file_read" => {
            m.on_file_read();
            unit
        }
        "live" => {
            let uid = a(0);
            m.page
                .b
                .live
                .borrow_mut()
                .insert(uid.clone(), op["state"].clone());
            if op.get("press").and_then(Value::as_bool) == Some(true) {
                m.page.b.presses.borrow_mut().push(uid.clone());
            }
            m.on_live(&uid);
            unit
        }
        "set_osc" => {
            let b = &m.page.b;
            for (k, v) in op["osc"].as_object().unwrap() {
                match k.as_str() {
                    "suspend" => b.suspend.set(v.as_bool().unwrap()),
                    "running" => b.running.set(v.as_bool().unwrap()),
                    "highlight" => b.highlight.set(v.as_bool().unwrap()),
                    "now" => b.now.set(v.as_f64().unwrap()),
                    "send_ok" => b.send_ok.set(v.as_bool().unwrap()),
                    "write_fails" => b.write_fails.set(v.as_bool().unwrap()),
                    "companion_fails" => b.companion_fails.set(v.as_bool().unwrap()),
                    "nested" => b.nested.set(v.as_bool().unwrap()),
                    "seen" => {
                        *b.seen.borrow_mut() = v
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|x| x.as_str().unwrap().to_owned())
                            .collect();
                    }
                    other => panic!("unknown osc state {other}"),
                }
            }
            unit
        }
        "edit_note" => {
            let b = &m.page.b;
            b.serial.set(b.serial.get() + 1);
            *b.label.borrow_mut() = op["label"].as_str().unwrap().to_owned();
            unit
        }
        "poke_row" => {
            let uid = a(0);
            let mut rows = m.page.b.rows.borrow_mut();
            let row = rows.iter_mut().find(|d| d["uid"] == uid.as_str()).unwrap();
            for (k, v) in op["fields"].as_object().unwrap() {
                row[k] = v.clone();
            }
            unit
        }
        "poke_feedback" => {
            *m.page.b.feedback.borrow_mut() = op["rows"].as_array().unwrap().clone();
            unit
        }
        "set_state" => {
            if let Some(v) = op["state"].get("locked").and_then(Value::as_bool) {
                m.page.b.base.state.locked = v;
            }
            unit
        }
        "profile_changed" => {
            m.on_profile();
            unit
        }
        "cant_send" => {
            m.on_cant_send();
            unit
        }
        "undo" => m.undo().map(|()| Value::Null),
        "redo" => m.redo().map(|()| Value::Null),
        "lastSeenText" => Ok(json!(last_seen_text(
            args[0].as_f64().unwrap(),
            m.page.b.now()
        ))),
        "keyOfUid" => Ok(json!(m.key_of_uid(&a(0)))),
        "addressOf" => Ok(json!(m.address_of(&a(0)))),
        "kindOf" => Ok(json!(m.kind_of(&a(0)))),
        "matchesSeen" => Ok(json!(m.matches_seen(&a(0)))),
        "addressError" => Ok(json!(m.address_error(&arg(&args[0])))),
        "isFeedbackKey" => Ok(json!(m.is_feedback_key(&a(0)))),
        "setPatternsOnly" => {
            m.set_patterns_only(args[0].as_bool().unwrap());
            unit
        }
        "sendTest" => Ok(json!(m.send_test(&a(0), &a(1), args[2].as_f64().unwrap()))),
        "changeAddress" => m.change_address(&a(0), &a(1)).map(|v| json!(v)),
        "editSettingsFor" => Ok(m.edit_settings_for(&list(0))),
        "applySettings" => m.apply_settings(&list(0), &args[1]).map(|v| json!(v)),
        "setInverted" => m
            .set_inverted(&a(0), args[1].as_bool().unwrap())
            .map(|v| json!(v)),
        "copyForCompanion" => Ok(json!(m.copy_for_companion(&a(0)))),
        "clearAll" => m.clear_all().map(|()| Value::Null),
        "addFeedback" => m.add_feedback(&a(0)).map(|v| json!(v)),
        "addCompanionFeedback" => m.add_companion_feedback(&a(0), &a(1)).map(|v| json!(v)),
        "setFeedbackEnabled" => m
            .set_feedback_enabled(&a(0), args[1].as_bool().unwrap())
            .map(|v| json!(v)),
        "duplicateFeedback" => m.duplicate_feedback(&a(0)).map(|v| json!(v)),
        "deleteFeedback" => m.delete_feedback(&a(0)).map(|v| json!(v)),
        "beginFeedback" => Ok(m.begin_feedback(&a(0))),
        "setFeedbackField" => m
            .set_feedback_field(&a(0), &arg(&args[1]))
            .map(|v| json!(v))
            .map_err(|e| PageError::BadValue(e.detail().to_owned())),
        "feedbackDirty" => Ok(json!(m.feedback_dirty())),
        "commitFeedback" => m.commit_feedback().map(|v| json!(v)),
        "discardFeedback" => {
            m.discard_feedback();
            unit
        }
        "endFeedback" => {
            m.end_feedback();
            unit
        }
        other => run_engine_op(m, other, &args).unwrap_or_else(|| panic!("unknown op {other}")),
    }
}

fn row_json(m: &Model, row: &Row) -> Value {
    let mut map = Map::new();
    for name in m.role_names() {
        if let Some(v) = row.get(&name) {
            map.insert(name, v);
        }
    }
    Value::Object(map)
}

fn props(m: &Model) -> Value {
    let keys: Vec<String> = (-1..=m.row_count() as i64).map(|i| m.key_at(i)).collect();
    let live = m.page.live_count() as i64;
    json!({
        "canUndo": m.can_undo(), "canRedo": m.can_redo(), "lastChange": m.last_change(),
        "undone": m.undone(), "undoTip": m.undo_tip(), "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(), "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(), "groups": m.groups(), "mode": m.mode(),
        "selected": m.selected(), "keys": keys,
        "rowCount": m.row_count(),
        "feedbackMessage": m.page.feedback_message(),
        "feedbackEditor": m.page.editor_json(),
        "stamp": m.page.stamp(),
        "feedbackDirty": m.feedback_dirty(),
        "kinds": (-1..live + 1).map(|i| m.page.kind_at(i)).collect::<Vec<_>>(),
        "values": (-1..live + 1).map(|i| json!(m.page.value_at(i))).collect::<Vec<_>>(),
    })
}

#[test]
fn the_osc_page_matches_the_saved_answers_step_by_step() {
    let mut g = golden();
    let mut steps_run = 0;
    for (si, sc) in g.scenarios().iter().enumerate() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(OscPage::new(OFake::new(&sc["setup"], log.clone())));
        m.rebuild();
        log.borrow_mut().clear();
        let mut last = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
        for (n, step) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} {}", step["op"]);
            log.borrow_mut().clear();
            let result = run_op(&mut m, &step["op"]);
            g.result(&at, si, n, &result);
            let events: Vec<String> = log.borrow().clone();
            g.events(&at, si, n, &events);
            log.borrow_mut().clear();
            // The properties the old program recorded (a subset of the page's).
            let got = props(&m);
            let recorded: serde_json::Map<String, Value> = step["props"]
                .as_object()
                .unwrap()
                .keys()
                .map(|k| (k.clone(), got[k].clone()))
                .collect();
            g.field(&at, si, n, "props", Value::Object(recorded));
            log.borrow_mut().clear();
            let rows = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
            g.rows(&at, si, n, &rows, &last);
            last = rows;
            steps_run += 1;
        }
    }
    g.finish();
    assert!(
        steps_run > 200,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn texts() {
    assert_eq!(num(0.5), "0.5");
    assert_eq!(num(-0.0), "-0");
    assert_eq!(feedback_key("a"), "feedback:a");
    assert_eq!(feedback_id("feedback:a"), "a");
    assert_eq!(feedback_id("parent:button:1"), "");
    assert_eq!(pattern_line(1), "Pattern \u{b7} 1 address seen");
    assert_eq!(pattern_line(2), "Pattern \u{b7} 2 addresses seen");
}

/// S141, D-OSC-ROW-NUMBERS: every input row shows its live value and last seen at its right
/// end; before any message a button reads "Released · last seen: never" (today's page showed
/// nothing until a message came).
#[test]
fn every_input_row_has_its_live_line_released_and_never_before_a_message() {
    let setup = golden().data["scenarios"][0]["setup"].clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(OscPage::new(OFake::new(&setup, log)));
    m.rebuild();
    // No message yet: a button reads Released; an axis (and an encoder to an axis) has no value.
    assert_eq!(m.live_line("u3"), "Released  \u{b7}  last seen: never");
    assert_eq!(m.live_line("u5"), "last seen: never");
    assert_eq!(m.live_line("a2"), "last seen: never");
    // After a message (now 1000): the value, then "last seen N ago"; Send Test is marked.
    assert_eq!(m.live_line("u1"), "Pressed  \u{b7}  last seen 5 s ago");
    assert_eq!(
        m.live_line("u2"),
        "Released (test)  \u{b7}  last seen 1 min ago"
    );
    assert_eq!(m.live_line("a1"), "0.46  \u{b7}  last seen 15 min ago");
    assert_eq!(m.live_line("nobody"), "");
}

/// 09 S131, S155, S156; 04 S49: a Feedback row's add is a step on the one Undo list that
/// passes the edit lock, so it is made, undone and redone while the profile is running; a
/// layout step is not. Fails on today's code: the page kept its own list and marked the step
/// `feedback_only` after the fact.
#[test]
fn an_osc_feedback_step_undoes_while_running() {
    let setup = golden().data["scenarios"][3]["setup"].clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(OscPage::new(OFake::new(&setup, log)));
    m.rebuild();
    m.page.b.base.state.locked = true;
    m.add_group("Pads").unwrap();
    assert!(!m.can_undo(), "a layout step is refused while running");
    let key = m.add_feedback("parent:button:1").unwrap();
    assert!(!key.is_empty(), "the feedback row was added while running");
    let rows = |m: &Model| m.page.b.read_feedback().len();
    let added = rows(&m);
    assert!(m.can_undo(), "the feedback step passes the lock");
    m.undo().unwrap();
    assert_eq!(rows(&m), added - 1, "Undo took the row back while running");
    assert!(m.can_redo());
    m.redo().unwrap();
    assert_eq!(rows(&m), added);
}
