// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's Rust backend: its calls against what the old program's OscLayoutBackend answered
//! (`test/golden_files/osc_page_backend_expected.json`, saved answers, kept by hand: six walks of 100 steps over OSC's rows and file), the
//! pass-through ports, the hub's notices, journey j11's random walk over the real owners and
//! the races (`walk.rs`, `races.rs`).
//!
//! The rig is the real rows owner over the real file owner over a module store in memory; the
//! program's other owners are fakes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::VirtualClock;
use gremlin_core::error::Result as CoreResult;
use gremlin_core::event::InputType;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::osc_device::{DevicePorts, DeviceState, OscDevice};
use gremlin_core::osc_files::{OscFiles, OscFilesHooks, OscResult};
use gremlin_core::owners::{Doc, FileOwner, ModuleStoreOwner, OscFilesOwner};
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use serde_json::{json, Value};

use super::*;
use crate::backends::osc_feedback::{LogicalControls, RustOscFeedbackBackend, VjoyIds};
use crate::backends::test_support::FakeClipboard;
use crate::binding_pages::testkit::{FakePage, Log};
use gremlin_core::modules::UUID_OSC;

mod races;
mod walk;

// -- the rig -----------------------------------------------------------------------------------

/// The module store: one document in memory (`None`: no file yet).
#[derive(Default)]
pub(super) struct MemStore {
    pub doc: Mutex<Option<Doc>>,
}

impl FileOwner for MemStore {
    fn owner_name(&self) -> &'static str {
        "memory store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for MemStore {
    fn read_path(&self, _path: &Path) -> Doc {
        lock(&self.doc).clone().unwrap_or_default()
    }
    fn update_path(
        &self,
        _path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        _who: &str,
        _report: bool,
    ) -> CoreResult<bool> {
        let mut held = lock(&self.doc);
        let mut doc = held.clone().unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        *held = Some(doc);
        Ok(true)
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> CoreResult<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> CoreResult<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

/// `uuid.uuid4().hex` of the generator: 32 hex digits counting from 1.
fn id_text(n: &AtomicU64) -> String {
    format!("{:032x}", n.fetch_add(1, Ordering::SeqCst) + 1)
}

struct Hooks {
    ids: Arc<AtomicU64>,
}

impl OscFilesHooks for Hooks {
    fn path(&self) -> OscResult<PathBuf> {
        Ok(PathBuf::from("osc-page-test/OSC/module.json"))
    }
    fn write_path(&self) -> OscResult<PathBuf> {
        self.path()
    }
    fn trace_on(&self) -> OscResult<bool> {
        Ok(false)
    }
    fn trace(&self, _text: &str, _warning: Option<bool>) -> OscResult<()> {
        Ok(())
    }
    fn new_id(&self) -> OscResult<String> {
        Ok(id_text(&self.ids))
    }
}

/// A hub that keeps the notices sent, as the golden shows them.
#[derive(Default)]
pub(super) struct RecHub {
    pub sent: Mutex<Vec<Value>>,
}

impl RecHub {
    pub fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *lock(&self.sent))
    }
}

impl NoticeHub for RecHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, _origin: Origin) {
        let shown = match &notice {
            Notice::Plain(topic) => json!([topic.name()]),
            Notice::ShowError { message, details } => json!(["showError", message, details]),
            Notice::ShowNotification { title, text } => {
                json!(["showNotification", title, text])
            }
            other => json!([format!("{other:?}")]),
        };
        lock(&self.sent).push(shown);
    }
}

#[derive(Default)]
pub(super) struct Ports {
    pub actions_on: Mutex<Vec<(InputType, i64)>>,
    pub traffic: Mutex<Vec<(String, String)>>,
}

impl DevicePorts for Ports {
    fn has_actions(&self, input_type: InputType, input_id: i64) -> bool {
        lock(&self.actions_on).contains(&(input_type, input_id))
    }
    fn traffic(&self) -> Vec<(String, String)> {
        lock(&self.traffic).clone()
    }
    fn pc_addresses(&self) -> Vec<String> {
        Vec::new()
    }
}

#[derive(Default)]
pub(super) struct Controls(pub Mutex<Vec<Doc>>);

impl LogicalControls for Controls {
    fn controls(&self) -> Vec<Doc> {
        lock(&self.0).clone()
    }
}

#[derive(Default)]
pub(super) struct Vjoy(pub Mutex<Vec<i64>>);

impl VjoyIds for Vjoy {
    fn ids(&self) -> Result<Vec<i64>, String> {
        Ok(lock(&self.0).clone())
    }
}

#[derive(Default)]
pub(super) struct Stateful(pub Mutex<Option<Vec<(String, String)>>>);

impl StatefulActions for Stateful {
    fn actions(&self) -> Option<Vec<(String, String)>> {
        lock(&self.0).clone()
    }
}

#[derive(Default)]
pub(super) struct ProfileInputs(pub RefCell<Vec<OscInputActions>>);

impl OscProfileActions for ProfileInputs {
    fn osc_inputs(&self) -> Vec<OscInputActions> {
        self.0.borrow().clone()
    }
}

/// OSC's live state and Send Test: what was set, what was sent.
#[derive(Default)]
pub(super) struct Runtime {
    pub live: Mutex<BTreeMap<String, LiveState>>,
    pub pressed: Mutex<Vec<String>>,
    pub sent: Mutex<Vec<(String, String, Option<f64>)>>,
}

impl OscRuntime for Runtime {
    fn live(&self, uid: &str) -> Option<LiveState> {
        lock(&self.live).get(uid).cloned()
    }
    fn take_press(&self, uid: &str) -> bool {
        let mut pressed = lock(&self.pressed);
        let before = pressed.len();
        pressed.retain(|p| p != uid);
        pressed.len() != before
    }
    fn send_test(&self, uid: &str, kind: &str, value: Option<f64>) -> bool {
        lock(&self.sent).push((uid.to_owned(), kind.to_owned(), value));
        true
    }
}

/// A timer set: its milliseconds and what it runs.
pub(super) type Timer = (u64, Box<dyn FnOnce()>);

pub(super) struct Env {
    pub follow: Cell<FollowState>,
    pub timers: RefCell<Vec<Timer>>,
}

impl OscPageEnv for Env {
    fn follow_state(&self) -> FollowState {
        self.follow.get()
    }
    fn after(&self, ms: u64, job: Box<dyn FnOnce()>) {
        self.timers.borrow_mut().push((ms, job));
    }
}

/// What a test holds.
pub(super) struct Rig {
    pub parts: OscPageParts,
    pub backend: RustOscBackend<FakePage>,
    pub device: Arc<OscDevice>,
    pub files: Arc<dyn OscFilesOwner>,
    pub store: Arc<MemStore>,
    pub hub: Arc<RecHub>,
    pub ports: Arc<Ports>,
    pub controls: Arc<Controls>,
    pub vjoy: Arc<Vjoy>,
    pub stateful: Arc<Stateful>,
    pub inputs: Rc<ProfileInputs>,
    pub runtime: Arc<Runtime>,
    pub env: Rc<Env>,
    pub clipboard: Arc<FakeClipboard>,
    pub clock: Arc<VirtualClock>,
    pub queue: EventQueue,
    pub notices: Notices,
}

impl Rig {
    /// The same page over another profile (PG-P's `RustLayoutProfile` over its test world).
    pub fn backend_over<P: ProfileAccess>(&self, profile: P) -> RustOscBackend<P> {
        // The caller keeps the backend's restore on `profile` first, as the program does (B1).
        install(
            &self.parts,
            profile,
            self.queue.clone(),
            self.notices.clone(),
        )
    }

    pub fn new() -> Self {
        Self::over(Arc::new(RecHub::default()))
    }

    pub fn over(rec: Arc<RecHub>) -> Self {
        let hub: Arc<dyn NoticeHub> = rec.clone();
        let page = json!({"guid": UUID_OSC, "groups": [], "items": [], "inputs": []});
        Self::build(rec, hub, &page)
    }

    /// The rig the walk uses: the page golden's own scenario for the profile (inputs with
    /// actions, modes), OSC's rows and feedback rows in the real owners.
    pub fn walking() -> Self {
        let golden: Value = serde_json::from_str(include_str!(
            "../../binding_pages/osc_layout/testdata/golden.json"
        ))
        .expect("the page golden reads");
        let mut page = golden["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == "layout_edits_and_undo")
            .unwrap()["setup"]
            .clone();
        page["guid"] = json!(UUID_OSC);
        let rec = Arc::new(RecHub::default());
        let hub: Arc<dyn NoticeHub> = rec.clone();
        let mut rig = Self::build(rec, hub, &page);
        rig.backend.load_rows(&json!([
            {"uid": "u1", "type": "button", "id": 1, "label": "/fire"},
            {"uid": "u2", "type": "button", "id": 2, "label": "/btn/*"},
            {"uid": "u3", "type": "button", "id": 3, "label": "/data", "cmd_mode": "data", "data": ["a", "b"]},
            {"uid": "u4", "type": "button", "id": 4, "label": "/enc", "mode": "encoder"},
            {"uid": "u5", "type": "axis", "id": 1, "label": "/throttle", "mode": "axis"},
        ]));
        rig.backend
            .write_feedback(&[
                json!({"source": {"kind": "osc_input", "input": "u1"}, "target": "reply", "address": "/fb/one"}),
                json!({"source": {"kind": "mode"}, "target": "reply", "address": "/gremlin/mode"}),
            ])
            .unwrap();
        rig.hub.take();
        rig.device.mark_saved();
        rig
    }

    /// The rig over another hub (a real one for the notices' tests); `rec` stays empty then.
    pub fn build(rec: Arc<RecHub>, hub: Arc<dyn NoticeHub>, page: &Value) -> Self {
        let ids = Arc::new(AtomicU64::new(0));
        let rows_ids = Arc::clone(&ids);
        let state = DeviceState::new(Arc::new(move || id_text(&rows_ids)));
        let store = Arc::new(MemStore::default());
        let files: Arc<dyn OscFilesOwner> = Arc::new(
            OscFiles::new(
                store.clone(),
                Arc::clone(&hub),
                Arc::new(Hooks { ids: ids.clone() }),
            )
            .with_rows(state.clone()),
        );
        let clock = Arc::new(VirtualClock::starting_now());
        let tracer = Tracer::new(clock.clone(), None);
        let ports = Arc::new(Ports::default());
        let device = Arc::new(OscDevice::new(
            state,
            files.clone(),
            Arc::clone(&hub),
            tracer.clone(),
            ports.clone(),
        ));
        let controls = Arc::new(Controls::default());
        let vjoy = Arc::new(Vjoy::default());
        let stateful = Arc::new(Stateful::default());
        let feedback: Arc<dyn FeedbackBackend> = Arc::new(RustOscFeedbackBackend::new(
            files.clone(),
            controls.clone(),
            vjoy.clone(),
            stateful.clone(),
            tracer,
            Arc::new(Vec::new),
        ));
        let inputs = Rc::new(ProfileInputs::default());
        let runtime = Arc::new(Runtime::default());
        let env = Rc::new(Env {
            follow: Cell::new(FollowState {
                input_highlighting: true,
                suspended: false,
                runtime_active: false,
            }),
            timers: RefCell::default(),
        });
        let clipboard = Arc::new(FakeClipboard::default());
        let parts = OscPageParts {
            device: device.clone(),
            files: files.clone(),
            feedback,
            runtime: runtime.clone(),
            actions: inputs.clone(),
            stateful: stateful.clone(),
            env: env.clone(),
            clock: clock.clone(),
            clipboard: clipboard.clone(),
            redraw: crate::binding_pages::page_restore::RedrawNotice::new(),
        };
        let queue = EventQueue::new();
        let notices: Notices = Rc::default();
        let log: Log = Rc::default();
        let page = FakePage::new(page, log);
        // The program's wiring (app install.rs): the place's restore is the backend's (B1).
        page.keep_backend_restore(&restore_maker(
            Arc::clone(&parts.device),
            Arc::clone(&parts.files),
            parts.redraw.clone(),
        ));
        let backend = install(&parts, page, queue.clone(), notices.clone());
        Self {
            backend,
            parts,
            device,
            files,
            store,
            hub: rec,
            ports,
            controls,
            vjoy,
            stateful,
            inputs,
            runtime,
            env,
            clipboard,
            clock,
            queue,
            notices,
        }
    }
}

// -- the golden ----------------------------------------------------------------------------------

fn golden() -> Value {
    gremlin_core::pyjson::parse(include_str!(
        "../../../../../../test/golden_files/osc_page_backend_expected.json"
    ))
    .expect("the golden file reads")
}

/// Every number as a float (the old program's `1` and `1.0` are the same value).
fn flat(v: &Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().map_or(Value::Null, |f| json!(f)),
        Value::Array(a) => Value::Array(a.iter().map(flat).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), flat(v))).collect()),
        other => other.clone(),
    }
}

fn input_json(row: &OscInput) -> Value {
    json!({
        "uid": row.uid,
        "kind": if row.input_type == InputType::JoystickAxis { "axis" } else { "button" },
        "id": row.input_id,
        "label": row.label,
        "mode": row.mode,
        "source": row.source,
        "range_min": row.range_min,
        "range_max": row.range_max,
        "enc_format": row.enc_format,
        "enc_output": row.enc_output,
        "enc_step": row.enc_step,
        "enc_accel": row.enc_accel,
        "delay_ms": row.delay_ms,
        "cmd_mode": row.cmd_mode,
        "data": row.data,
        "trigger": row.trigger,
        "invert": row.invert,
        "deadzone": [row.deadzone.0, row.deadzone.1],
        "is_pattern": row.is_pattern,
    })
}

fn pairs_json(pairs: &[(String, String)]) -> Value {
    Value::Array(pairs.iter().map(|(a, b)| json!([a, b])).collect())
}

fn text(v: &Value) -> &str {
    v.as_str().expect("text")
}

fn pairs_of(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|p| (text(&p[0]).to_owned(), text(&p[1]).to_owned()))
        .collect()
}

fn kind_of_word(word: &str) -> InputType {
    if word == "axis" {
        InputType::JoystickAxis
    } else {
        InputType::JoystickButton
    }
}

/// One backend call with the arguments the golden gives, the answer as the golden shows it.
fn call(rig: &mut Rig, step: &[Value]) -> Value {
    let name = text(&step[0]);
    let a = &step[1..];
    let b = &mut rig.backend;
    match name {
        "inputs" => Value::Array(b.inputs().iter().map(input_json).collect()),
        "uid_of" => json!(b.uid_of(kind_of_word(text(&a[0])), a[1].as_i64().unwrap())),
        "layout" => {
            let (layout, names) = b.layout();
            json!([
                layout.groups,
                layout.order,
                pairs_json(&layout.group_of),
                pairs_json(&names),
            ])
        }
        "set_layout" => {
            let layout = KeyLayout {
                groups: a[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| text(v).to_owned())
                    .collect(),
                order: a[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| text(v).to_owned())
                    .collect(),
                group_of: pairs_of(&a[2]),
            };
            b.set_layout(&layout, &pairs_of(&a[3]));
            Value::Null
        }
        "rows_dict" => b.rows_dict(),
        "load_rows" => {
            b.load_rows(&gremlin_core::pyjson::parse(text(&a[0])).unwrap());
            Value::Null
        }
        "delete_row" => {
            b.delete_row(text(&a[0]));
            Value::Null
        }
        "stored_feedback" => Value::Array(b.stored_feedback()),
        "read_feedback" => Value::Array(b.read_feedback()),
        "write_feedback" => {
            let rows = gremlin_core::pyjson::parse(text(&a[0])).unwrap();
            match b.write_feedback(rows.as_array().unwrap()) {
                Ok(()) => json!({"ok": null}),
                Err(why) => json!({"err": why}),
            }
        }
        "read_targets" => Value::Array(b.read_targets()),
        "clean_row" => b.clean_row(&gremlin_core::pyjson::parse(text(&a[0])).unwrap()),
        "new_id" => json!(b.new_id()),
        "new_row" => b.new_row(),
        "action_inputs" => pairs_json(&b.action_inputs()),
        "stateful_labels" => pairs_json(&b.stateful_labels()),
        "logical_names" => pairs_json(&b.logical_names()),
        "vjoy_ids" => json!(b.vjoy_ids()),
        "check_pattern" => json!(b.check_pattern(text(&a[0]))),
        "address_error" => json!(b.address_error(text(&a[0]))),
        "companion_target" => match b.companion_target() {
            Ok(id) => json!({"ok": id}),
            Err(why) => json!({"err": why}),
        },
        "template_row" => match b.template_row(text(&a[0]), text(&a[1])) {
            Ok(row) => json!([true, row]),
            Err(why) => json!([false, why]),
        },
        "seen_addresses" => json!(b.seen_addresses()),
        "seen_matching" => {
            let seen: Option<Vec<String>> = a[1]
                .as_array()
                .map(|l| l.iter().map(|v| text(v).to_owned()).collect());
            json!(b.seen_matching(text(&a[0]), seen.as_deref()))
        }
        "last_edit" => {
            let (serial, label) = b.last_edit();
            json!([serial, label])
        }
        "emit_modified" => {
            b.emit_modified();
            Value::Null
        }
        "update_settings" => json!(b.update_settings(
            text(&a[0]),
            &gremlin_core::pyjson::parse(text(&a[1])).unwrap()
        )),
        "has_actions" => json!(b.has_actions(text(&a[0]))),
        "settings_of" => b.settings_of(text(&a[0])),
        "companion_text" => json!(b.companion_text(text(&a[0]))),
        "release_delay_ms" => json!(b.release_delay_ms()),
        "setting_keys" => json!(b.setting_keys()),
        "shaping_keys" => json!(b.shaping_keys()),
        other => panic!("unknown call {other}"),
    }
}

/// The program's own change the walk made between calls.
fn harness(rig: &mut Rig, step: &Value) {
    let what = text(&step["harness"][0]);
    let value = &step["harness"][1];
    match what {
        "traffic" => {
            *lock(&rig.ports.traffic) = value
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (text(&p[0]).to_owned(), text(&p[1]).to_owned()))
                .collect();
        }
        "server" => {
            rig.files
                .write_server(value.as_object().unwrap(), "gen")
                .unwrap();
        }
        "targets" => {
            let list: Vec<Doc> = value
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t.as_object().unwrap().clone())
                .collect();
            rig.files.write_targets(&list, "gen").unwrap();
        }
        "profile" => {
            let ports = &step["ports"];
            *rig.inputs.0.borrow_mut() = ports["walk"]
                .as_array()
                .unwrap()
                .iter()
                .map(|w| OscInputActions {
                    kind: kind_of_word(text(&w[0])),
                    id: w[1].as_i64().unwrap(),
                    actions: w[2]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| text(v).to_owned())
                        .collect(),
                })
                .collect();
            *lock(&rig.ports.actions_on) = ports["actions_on"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (kind_of_word(text(&p[0])), p[1].as_i64().unwrap()))
                .collect();
            *lock(&rig.stateful.0) = Some(pairs_of(&value["stateful"]));
        }
        "logical" => {
            *lock(&rig.controls.0) = value
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c.as_object().unwrap().clone())
                .collect();
        }
        "vjoy" => {
            *lock(&rig.vjoy.0) = value
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
        }
        other => panic!("unknown harness {other}"),
    }
}

/// What the rows, the edit note and OSC's file hold.
fn state_of(rig: &Rig) -> (Value, Value, Value) {
    let d = &rig.device;
    let rows = json!({
        "inputs": d.to_dict()["inputs"],
        "dirty": d.dirty(),
        "layout": Value::Object(d.layout()),
        "names": Value::Object(d.names()),
        "unreadable": d.unreadable().iter().map(|(i, e)| json!([i, e])).collect::<Vec<_>>(),
        "warnings": d.load_warnings(),
    });
    let file = lock(&rig.store.doc)
        .clone()
        .map_or(Value::Null, Value::Object);
    let (serial, label) = d.last_edit();
    (rows, file, json!([serial, label]))
}

#[test]
fn every_call_gives_python_s_answer_rows_notices_file_and_edit_note() {
    let golden = golden();
    let mut calls = 0;
    for (name, steps) in golden.as_object().unwrap() {
        let mut rig = Rig::new();
        for (at, step) in steps.as_array().unwrap().iter().enumerate() {
            let here = format!("{name} step {at}");
            if step.get("harness").is_some() {
                harness(&mut rig, step);
            } else {
                let args = step["call"].as_array().unwrap();
                let got = call(&mut rig, args);
                let want = if args[0] == "inputs" {
                    Value::Array(
                        step["answer"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter_map(OscInput::from_json)
                            .map(|r| input_json(&r))
                            .collect(),
                    )
                } else {
                    step["answer"].clone()
                };
                assert_eq!(flat(&got), flat(&want), "{here}: {args:?} answer");
                calls += 1;
            }
            let (rows, file, edit) = state_of(&rig);
            assert_eq!(flat(&rows), flat(&step["state"]), "{here}: rows");
            assert_eq!(flat(&file), flat(&step["file"]), "{here}: OSC's file");
            assert_eq!(edit, step["edit"], "{here}: the edit note");
            assert_eq!(
                Value::Array(rig.hub.take()),
                step["notices"],
                "{here}: notices"
            );
        }
    }
    assert!(calls > 500, "the golden has calls: {calls}");
}

// -- what is not the old program's own answer ---------------------------------------------------------------

fn row_json(label: &str) -> Value {
    json!({"uid": "u1", "type": "button", "label": label})
}

#[test]
fn live_is_the_runtime_s_state_in_python_s_shape() {
    let rig = Rig::new();
    lock(&rig.runtime.live).insert(
        "u1".into(),
        LiveState {
            value: Some("0.5".into()),
            axis: Some(0.5),
            pressed: None,
            last_seen: 12.5,
            synthetic: true,
        },
    );
    let b = &rig.backend;
    assert_eq!(
        b.live("u1"),
        Some(
            json!({"value": "0.5", "axis": 0.5, "pressed": null, "last_seen": 12.5, "synthetic": true})
        )
    );
    assert_eq!(b.live("nope"), None);
    assert_eq!(b.live(""), None, "no uid, no question");
    lock(&rig.runtime.pressed).push("u1".into());
    assert!(b.take_press("u1"));
    assert!(!b.take_press("u1"), "the mark is cleared");
    assert!(b.send_test("u1", "press", None));
    assert!(b.send_test("u1", "value", Some(0.25)));
    assert_eq!(
        *lock(&rig.runtime.sent),
        vec![
            ("u1".to_owned(), "press".to_owned(), None),
            ("u1".to_owned(), "value".to_owned(), Some(0.25)),
        ]
    );
}

#[test]
fn now_is_the_clock_s_seconds_since_the_epoch() {
    let rig = Rig::new();
    let first = rig.backend.now();
    assert!(first > 1.0e9, "seconds since 1970: {first}");
    let _ = rig.clock.step(std::time::Duration::from_millis(1500));
    assert!((rig.backend.now() - first - 1.5).abs() < 1e-6);
}

#[test]
fn the_release_is_scheduled_for_at_least_a_millisecond_and_sends_a_release() {
    let rig = Rig::new();
    rig.backend.schedule_release("u1", 0);
    rig.backend.schedule_release("u2", 250);
    let jobs: Vec<_> = rig.env.timers.borrow_mut().drain(..).collect();
    assert_eq!(jobs.iter().map(|(ms, _)| *ms).collect::<Vec<_>>(), [1, 250]);
    assert!(
        lock(&rig.runtime.sent).is_empty(),
        "nothing before the time"
    );
    for (_, job) in jobs {
        job();
    }
    assert_eq!(
        *lock(&rig.runtime.sent),
        vec![
            ("u1".to_owned(), "release".to_owned(), None),
            ("u2".to_owned(), "release".to_owned(), None),
        ]
    );
}

#[test]
fn highlighting_is_free_unless_it_is_off_held_or_a_run_is_active() {
    let rig = Rig::new();
    let set = |h: bool, s: bool, r: bool| {
        rig.env.follow.set(FollowState {
            input_highlighting: h,
            suspended: s,
            runtime_active: r,
        });
        rig.backend.highlighting_free()
    };
    assert!(set(true, false, false));
    assert!(!set(false, false, false));
    assert!(!set(true, true, false));
    assert!(!set(true, false, true));
}

#[test]
fn copy_text_puts_text_on_the_clipboard_and_leaves_it_for_no_text() {
    let rig = Rig::new();
    rig.backend.copy_text("");
    assert!(lock(&rig.clipboard.0).is_empty());
    rig.backend.copy_text("Companion: Generic OSC");
    assert_eq!(*lock(&rig.clipboard.0), ["Companion: Generic OSC"]);
}

#[test]
fn a_row_with_no_text_uid_is_left_out_as_the_python_adapter_left_it() {
    let mut rig = Rig::new();
    rig.backend.load_rows(&json!([row_json("/a")]));
    assert_eq!(rig.backend.inputs().len(), 1);
    rig.backend
        .load_rows(&json!([{"uid": 7, "type": "button", "label": "/n"}]));
    assert_eq!(rig.device.rows().len(), 1, "the row is there");
    assert!(rig.backend.inputs().is_empty(), "the page does not get it");
}

#[test]
fn stateful_labels_keep_the_first_label_of_an_id_and_none_without_a_profile() {
    let rig = Rig::new();
    assert!(rig.backend.stateful_labels().is_empty());
    *lock(&rig.stateful.0) = Some(vec![
        ("a".into(), "First".into()),
        ("b".into(), "B".into()),
        ("a".into(), "Second".into()),
    ]);
    assert_eq!(
        rig.backend.stateful_labels(),
        [("a".into(), "First".into()), ("b".into(), "B".into())]
    );
}

#[test]
fn action_inputs_name_the_input_of_each_action_the_first_input_wins() {
    let mut rig = Rig::new();
    rig.backend.load_rows(&json!([
        {"uid": "u1", "type": "button", "id": 1, "label": "/a"},
        {"uid": "u2", "type": "axis", "id": 1, "label": "/b", "mode": "axis"},
    ]));
    *rig.inputs.0.borrow_mut() = vec![
        OscInputActions {
            kind: InputType::JoystickButton,
            id: 1,
            actions: vec!["x".into(), "y".into()],
        },
        OscInputActions {
            kind: InputType::JoystickAxis,
            id: 1,
            actions: vec!["y".into(), "z".into()],
        },
        OscInputActions {
            kind: InputType::JoystickButton,
            id: 9,
            actions: vec!["w".into()],
        },
    ];
    assert_eq!(
        rig.backend.action_inputs(),
        [
            ("x".into(), "u1".into()),
            ("y".into(), "u1".into()),
            ("z".into(), "u2".into()),
        ],
        "an input the rows lack is skipped"
    );
}

#[test]
fn a_notice_kept_while_a_step_runs_is_given_once() {
    let rig = Rig::new();
    rig.notices.borrow_mut().push(OscNotice::FileRead);
    rig.notices.borrow_mut().push(OscNotice::Live("u1".into()));
    assert_eq!(
        rig.backend.take_notices(),
        [OscNotice::FileRead, OscNotice::Live("u1".into())]
    );
    assert!(rig.backend.take_notices().is_empty());
}

#[test]
fn the_page_s_signals_go_into_the_models_queue_in_order() {
    let rig = Rig::new();
    rig.backend.osc_event(&OscEvent::StampChanged);
    rig.backend
        .osc_event(&OscEvent::FollowInput("osc:u1".into()));
    rig.backend.osc_event(&OscEvent::FeedbackMessageChanged);
    assert_eq!(rig.queue.len(), 3);
}

#[test]
fn follow_tells_the_model_what_the_hub_says_on_the_main_thread() {
    let (hub, main) = crate::backends::test_support::hub();
    let hub: Arc<dyn NoticeHub> = hub;
    let told: Arc<Mutex<Vec<OscNotice>>> = Arc::default();
    let sink = {
        let told = Arc::clone(&told);
        Arc::new(move |n: OscNotice| lock(&told).push(n))
    };
    let ids = super::follow(&hub, sink);
    assert_eq!(ids.len(), 4);
    for topic in [
        Topic::OscDeviceModified,
        Topic::OscFeedbackChanged,
        Topic::OscDeviceReloaded,
        Topic::LogicalDeviceModified,
        Topic::OscServerSettingsChanged,
    ] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    main.run_pending();
    assert_eq!(
        *lock(&told),
        [
            OscNotice::Modified,
            OscNotice::FeedbackChanged,
            OscNotice::FileRead,
            OscNotice::LogicalChanged,
        ],
        "in order, the server's settings are not this page's"
    );
}

#[test]
fn a_failed_write_comes_back_as_its_text_and_a_failed_read_as_the_default() {
    let mut rig = Rig::new();
    let failing = crate::backends::osc_test_files::Files::from(&json!({}));
    *lock(&failing.write_fails) = true;
    *lock(&failing.read_fails) = Some(gremlin_core::osc_files::OscError::Hook("no file".into()));
    rig.backend.files = failing;
    let why = rig
        .backend
        .write_feedback(&[json!({"address": "/a"})])
        .unwrap_err();
    assert!(why.contains("disk full"), "{why}");
    assert!(rig.backend.read_feedback().is_empty());
    assert!(rig.backend.read_targets().is_empty());
    assert!(rig.backend.stored_feedback().is_empty());
    assert_eq!(rig.backend.new_id(), "id");
    assert_eq!(rig.backend.release_delay_ms(), 0);
    assert!(rig.backend.companion_target().is_err());
}

#[test]
fn the_page_edits_without_a_row_give_nothing_and_do_not_panic() {
    let mut rig = Rig::new();
    assert_eq!(rig.backend.settings_of("nope"), json!({}));
    assert_eq!(rig.backend.companion_text("nope"), "");
    assert!(!rig.backend.has_actions("nope"));
    rig.backend.delete_row("nope");
    assert!(
        rig.backend
            .update_settings("nope", &json!({"mode": "axis"}))
            != "x"
    );
}

/// B1: an Undo or Redo of an OSC page step lands in OSC's owners through the backend's restore,
/// with no page loaded, and the redraw notice goes out once. Fails on the code before the
/// follow-up: only a page registered a restore, so an unloaded page's step was lost.
#[test]
fn the_backend_puts_a_page_step_back_into_osc_s_owners_with_no_page() {
    let rig = Rig::walking();
    let device = Arc::clone(rig.backend.device());
    let uid = rig.backend.inputs()[0].uid.clone();
    let notice = crate::binding_pages::page_restore::RedrawNotice::new();
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = Arc::clone(&told);
    notice.listen(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    let mut restore = restore_maker(device, Arc::clone(&rig.files), notice)();
    restore(&json!({
        "rows": rig.backend.rows_dict(),
        "feedback": Value::Array(rig.backend.stored_feedback()),
        "groups": ["Pads"],
        "order": [uid],
        "group_of": {uid.clone(): "Pads"},
        "names": {uid.clone(): "Mine"},
    }));
    let (layout, names) = rig.backend.layout();
    let key = format!("osc:{uid}");
    assert!(layout.groups.contains(&"Pads".to_owned()), "{layout:?}");
    assert!(
        layout.group_of.contains(&(key.clone(), "Pads".to_owned())),
        "{layout:?}"
    );
    assert!(names.contains(&(key, "Mine".to_owned())), "{names:?}");
    assert_eq!(told.load(Ordering::SeqCst), 1, "the notice went out once");
}
