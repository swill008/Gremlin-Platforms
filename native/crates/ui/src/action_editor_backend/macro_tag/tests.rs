// SPDX-License-Identifier: GPL-3.0-only

//! Macro's calls of the editors' backend: the saved answers in `testdata/macro.json`,
//! replayed over [`MacroTag`] and a fake [`MacroWorld`] (a fake keyboard layout, fixed
//! clocks and lists, a fake input source: nothing reads input and no hook runs), plus what
//! the golden file can't hold (steps kept as saved, the recorder's threads, an editor
//! deleted while recording).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use gremlin_core::error::GremlinError;
use gremlin_core::keys::{KeyLayout, KeyTables};

use super::*;
use crate::action_editor_backend::tests::{replay_with, FakeWorld};
use crate::action_editor_backend::{EditorWorld, RustEditorBackend};
use crate::profile_qml::with_open;

const WORLD: &str = "macro-world";

/// The layout the generator patched in: scan codes of 100 and over have no key; the virtual
/// code is `0x20 + scan` (`+ 0x80` when extended); its text is `K<code>`.
struct FakeLayout;

impl KeyLayout for FakeLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        let low = value & 0xFF;
        if low >= 100 {
            0xFF
        } else {
            0x20 + low + if value > 0xFF { 0x80 } else { 0 }
        }
    }

    fn virtual_to_scan(&self, _virtual_code: u32) -> u32 {
        0
    }

    fn vk_key_scan(&self, _character: char) -> i16 {
        -1
    }

    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        Some(format!("k{virtual_code}"))
    }
}

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Answers {
    ld_first: Option<(String, i64, Value)>,
    osc: Vec<(String, String, String)>,
    claimed: Option<(i64, String, i64)>,
}

/// The fixed world (the generator's fakes) with a queue standing in for the Qt thread.
pub(super) struct FakeMacroWorld {
    world: Arc<dyn EditorWorld>,
    answers: Mutex<Answers>,
    tables: Mutex<KeyTables>,
    mono: AtomicU64,
    mono_ns: AtomicU64,
    holders: AtomicU64,
    posted: Mutex<VecDeque<Job>>,
    invoked: Mutex<Vec<(Handle, String, Vec<Value>)>>,
    alive: AtomicBool,
    orphans: Mutex<Vec<(Handle, String, Value)>>,
    listeners: Mutex<Vec<(String, Handle)>>,
    idents: Mutex<HashMap<u64, (String, i64)>>,
}

impl FakeMacroWorld {
    fn new(world: Arc<dyn EditorWorld>) -> Self {
        Self {
            world,
            answers: Mutex::new(Answers::default()),
            tables: Mutex::new(KeyTables::new()),
            mono: AtomicU64::new(0),
            mono_ns: AtomicU64::new(0),
            holders: AtomicU64::new(0),
            posted: Mutex::new(VecDeque::new()),
            invoked: Mutex::new(Vec::new()),
            alive: AtomicBool::new(true),
            orphans: Mutex::new(Vec::new()),
            listeners: Mutex::new(Vec::new()),
            idents: Mutex::new(HashMap::new()),
        }
    }

    fn note(&self, text: &str) {
        self.world.trace(WORLD, text);
    }

    fn set_state(&self, state: &Value) {
        let mut a = lock(&self.answers);
        a.ld_first = state["ld_first"].as_array().map(|f| {
            (
                f[0].as_str().unwrap().to_owned(),
                f[1].as_i64().unwrap(),
                f[2].clone(),
            )
        });
        a.osc = state["osc"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r[0].as_str().unwrap().to_owned(),
                    r[1].as_str().unwrap().to_owned(),
                    r[2].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        a.claimed = state["claimed"].as_array().map(|c| {
            (
                c[0].as_i64().unwrap(),
                c[1].as_str().unwrap().to_owned(),
                c[2].as_i64().unwrap(),
            )
        });
    }

    /// Runs what was posted to the "Qt thread".
    fn drain(&self) -> usize {
        let mut n = 0;
        loop {
            let job = lock(&self.posted).pop_front();
            match job {
                Some(job) => {
                    job();
                    n += 1;
                }
                None => return n,
            }
        }
    }
}

/// The old program's `repr` of a configuration value.
fn py_repr(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "True" } else { "False" }.to_owned(),
        Value::Array(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::String(s) => format!("'{s}'"),
        other => other.to_string(),
    }
}

impl MacroWorld for FakeMacroWorld {
    fn joystick_label(&self, guid: &str, input_type: &str, input_id: i64) -> String {
        format!("Joy {} {input_type} {input_id}", &guid[..8])
    }

    fn logical_uid(&self, input_type: &str, input_id: i64) -> Option<String> {
        Some(format!("ld-{input_type}-{input_id}"))
    }

    fn logical_ident(&self, uid: &str) -> Option<(String, i64)> {
        let rest = uid.strip_prefix("ld-")?;
        let (t, id) = rest.split_once('-')?;
        Some((t.to_owned(), id.parse().ok()?))
    }

    fn logical_first(&self) -> Option<(String, i64, Value)> {
        lock(&self.answers).ld_first.clone()
    }

    fn osc_rows(&self) -> Vec<(String, String, String)> {
        lock(&self.answers).osc.clone()
    }

    fn first_claimed(&self) -> Option<(i64, String, i64)> {
        lock(&self.answers).claimed.clone()
    }

    fn key(&self, scan: u32, extended: bool) -> Result<String, String> {
        let found = lock(&self.tables).key_from_code(&FakeLayout, scan, extended);
        match found {
            Ok(key) => Ok(key.name().to_owned()),
            Err(GremlinError::Keyboard(text)) => Err(text.into_string()),
            Err(other) => Err(other.to_string()),
        }
    }

    fn clock_monotonic(&self) -> f64 {
        100.0 + 0.5 * (self.mono.fetch_add(1, Ordering::Relaxed) + 1) as f64
    }

    fn clock_monotonic_ns(&self) -> i64 {
        1_000_000_000 * (self.mono_ns.fetch_add(1, Ordering::Relaxed) as i64 + 1)
    }

    fn record_settings(&self) -> (f64, f64) {
        (0.05, 0.01)
    }

    fn record_defaults(&self) -> (Vec<String>, bool) {
        (vec!["axis".into(), "button".into(), "hat".into()], false)
    }

    fn new_holder(&self) -> String {
        format!(
            "record-{}",
            self.holders.fetch_add(1, Ordering::Relaxed) + 1
        )
    }

    fn config_set(&self, name: &str, value: Value) {
        self.note(&format!("config.set {name}={}", py_repr(&value)));
    }

    fn highlight(&self, hold: bool, holder: &str) {
        let what = if hold { "hold" } else { "release" };
        self.note(&format!("highlight.{what} {holder}"));
    }

    fn listener(&self, connect: bool, kind: &str, handle: Handle) {
        let what = if connect { "connect" } else { "disconnect" };
        self.note(&format!("listener.{what} {kind}"));
        let mut l = lock(&self.listeners);
        if connect {
            l.push((kind.to_owned(), handle));
        } else if let Some(at) = l.iter().position(|(k, h)| k == kind && *h == handle) {
            l.remove(at);
        }
    }

    fn mouse_hook(&self, acquire: bool) {
        self.note(if acquire {
            "mouse_hook.acquire"
        } else {
            "mouse_hook.release"
        });
    }

    fn osc_recorder(&self, add: bool, _handle: Handle) {
        self.note(if add {
            "osc.add_recorder"
        } else {
            "osc.remove_recorder"
        });
    }

    fn identifier_make(&self, parent: u64, input_type: &str, input_id: Option<i64>) -> u64 {
        let address = 5000 + parent;
        lock(&self.idents).insert(address, (input_type.to_owned(), input_id.unwrap_or(0)));
        address
    }

    fn identifier_fields(&self, address: u64) -> Option<(String, i64)> {
        lock(&self.idents).get(&address).cloned()
    }

    fn post(&self, job: Job) {
        lock(&self.posted).push_back(job);
    }

    fn invoke_editor(&self, handle: Handle, slot: &str, args: Vec<Value>) -> bool {
        lock(&self.invoked).push((handle, slot.to_owned(), args));
        self.alive.load(Ordering::Relaxed)
    }

    fn orphan_record(&self, handle: Handle, kind: &str, args: Value) {
        lock(&self.orphans).push((handle, kind.to_owned(), args));
    }
}

/// The tag and its world, made when the replay registers the tag.
type Fixture = Arc<Mutex<Option<(Arc<MacroTag>, Arc<FakeMacroWorld>)>>>;

fn entry_of(seed: &Value) -> Entry {
    if let Some(event) = seed.get("event") {
        Entry::Event(event.clone())
    } else {
        let o = seed["osc"].as_array().unwrap();
        Entry::Osc(
            o[0].as_str().unwrap().to_owned(),
            o[1].as_str().unwrap().to_owned(),
            o[2].clone(),
        )
    }
}

#[test]
fn macros_calls_answer_write_and_send_as_saved() {
    let fixture: Fixture = Arc::new(Mutex::new(None));
    let on_setup = Arc::clone(&fixture);
    let on_step = Arc::clone(&fixture);
    let calls = replay_with(
        include_str!("../testdata/macro.json"),
        move |backend: &RustEditorBackend| {
            let world = Arc::new(FakeMacroWorld::new(Arc::clone(&backend.world)));
            let tag = register(backend, world.clone());
            *lock(&on_setup) = Some((tag, world));
        },
        move |handle, step| {
            let guard = lock(&on_step);
            let (tag, world) = guard.as_ref().unwrap();
            let Some(pre) = step.get("pre") else { return };
            if let Some(state) = pre.get("state") {
                world.set_state(state);
            }
            if let Some(seed) = pre.get("seed") {
                tag.seed_event(handle, seed["token"].as_u64().unwrap(), entry_of(seed));
            }
        },
    );
    assert!(calls > 300, "only {calls} calls compared");
}

// ---- what the golden file can't hold ------------------------------------------------------------

use crate::profile_qml::fake::{self, FakePort};

/// A backend over the golden profile's macro, with the tag registered; (backend, port,
/// world, tag, the macro's editor).
fn macro_editor() -> (
    RustEditorBackend,
    Arc<FakePort>,
    Arc<FakeMacroWorld>,
    Arc<MacroTag>,
    Handle,
) {
    let model = fake::load("actions_all.xml");
    let port = Arc::new(FakePort::new(Some(model)));
    let editor_world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), editor_world.clone());
    let world = Arc::new(FakeMacroWorld::new(editor_world));
    let tag = register(&backend, world.clone());
    // The macro box of the golden profile, over a draft of its settings.
    let id = with_open(&*port, |m| {
        m.library()
            .iter()
            .find(|a| a.attribute("type") == Some("macro"))
            .and_then(|a| a.attribute("id").map(str::to_owned))
    })
    .flatten()
    .expect("the macro's box");
    let draft = with_open(&*port, |m| m.open_box_draft(&id).unwrap()).unwrap();
    let handle = backend.open_box_editor(draft).unwrap();
    (backend, port, world, tag, handle)
}

/// A typed Macro call of the editor `h` (through the backend, as the editor makes it).
fn try_on<T>(
    backend: &RustEditorBackend,
    h: Handle,
    f: impl FnOnce(&CallCx<'_>, &MacroTag) -> Result<T, EditorError>,
) -> Result<T, EditorError> {
    backend
        .on_editor(h, |cx| f(cx, &*cx.backend.macro_tag()?))
        .map(|answer| answer.expect("the editor's binding is there"))
}

/// [`try_on`] that must succeed.
fn on<T>(
    backend: &RustEditorBackend,
    h: Handle,
    f: impl FnOnce(&CallCx<'_>, &MacroTag) -> Result<T, EditorError>,
) -> T {
    try_on(backend, h, f).unwrap_or_else(|e| panic!("{e}"))
}

/// A new step `create()` makes, with these fields set.
fn create(tag: &str, fields: Value) -> NewStep {
    NewStep::Create {
        tag: tag.to_owned(),
        fields: fields.as_object().unwrap().clone(),
    }
}

fn no_fields() -> StepFields {
    StepFields::new()
}

#[test]
fn a_step_kept_as_saved_reads_with_its_problem_and_can_be_moved_and_removed() {
    let (backend, _port, _world, _tag, h) = macro_editor();
    backend
        .on_editor(h, |cx| {
            cx.write_settings(|_, a| {
                let mut odd = Element::new("macro-action");
                odd.set_attribute("type", "teleport");
                a.children.push(Node::Element(odd));
                let mut bad = Element::new("macro-action");
                bad.set_attribute("type", "key");
                a.children.push(Node::Element(bad));
                Ok(())
            })
        })
        .unwrap();
    let keys = on(&backend, h, |cx, t| t.steps(cx));
    let n = keys.len();
    assert_eq!(keys[n - 2].1, "unreadable");
    let (_, odd) = on(&backend, h, |cx, t| t.step_read(cx, keys[n - 2].0));
    assert_eq!(
        odd["problem"],
        "Unknown step type 'teleport'. The program kept it as it was, and it does nothing."
    );
    let (_, bad) = on(&backend, h, |cx, t| t.step_read(cx, keys[n - 1].0));
    assert!(bad["problem"].as_str().unwrap().starts_with(
        "This key step can't be read: A property named 'scan-code' is missing. The program"
    ));
    // A write to a step kept as saved changes nothing in it.
    on(&backend, h, |cx, t| {
        t.step_write(cx, keys[n - 2].0, &no_fields())
    });
    let row = i64::try_from(n - 2).unwrap();
    on(&backend, h, |cx, t| t.remove(cx, row));
    let (after, _) = on(&backend, h, |cx, t| t.step_read(cx, keys[n - 2].0));
    assert_eq!(after, "unreadable");
    let held = backend.on_editor(h, |cx| cx.settings()).unwrap().unwrap();
    assert!(
        gremlin_core::profile_model::actions::et_tostring(&held).contains("type=\"key\""),
        "the unreadable key step stays as saved"
    );
}

#[test]
fn an_unfinished_step_is_marked_and_a_filled_in_one_is_not() {
    let (backend, _port, _world, _tag, h) = macro_editor();
    // The steps are the draft's until OK (05 S21, 16 S127): its settings hold the mark.
    let held = || {
        let settings = backend.on_editor(h, |cx| cx.settings()).unwrap().unwrap();
        gremlin_core::profile_model::actions::et_tostring(&settings)
    };
    let new = [create("key", json!({"key": null, "is_pressed": true}))];
    on(&backend, h, |cx, t| t.write(cx, &no_fields(), &new));
    let (made, _) = on(&backend, h, |cx, t| t.insert(cx, 0));
    assert!(held().contains("unfinished=\"true\""));
    let key = json!({"key": ["x", 30, false]});
    on(&backend, h, |cx, t| {
        t.step_write(cx, made, key.as_object().unwrap())
    });
    assert!(!held().contains("unfinished"));
    let (_, read) = on(&backend, h, |cx, t| t.step_read(cx, made));
    assert_eq!(read["key"], json!(["K62", 30, false]));
}

#[test]
fn an_editor_deleted_while_recording_keeps_its_record_and_the_other_editors_go() {
    let (backend, _port, world, tag, h) = macro_editor();
    // Opened: the settings were read.
    let init = on(&backend, h, |cx, t| Ok(t.init(cx)));
    assert_eq!(init.holder, "record-1");
    on(&backend, h, |cx, t| {
        t.orphaned(cx);
        Ok(())
    });
    backend.close_editor(h);
    assert!(backend.record(h).is_some(), "an orphan keeps its record");
    // Its listener still delivers: the editor is gone, so the world gets the record.
    world.alive.store(false, Ordering::Relaxed);
    tag.queue_event(h, json!({"kind": "key", "guid": "g", "synthetic": false, "scan": 30, "ext": false, "pressed": true}));
    assert_eq!(world.drain(), 1);
    let orphans = lock(&world.orphans).clone();
    assert_eq!(orphans.len(), 1);
    assert_eq!(orphans[0].1, "event");
    // An editor that was not recording goes with its state.
    let (backend, _port, world2, tag2, h2) = macro_editor();
    backend.close_editor(h2);
    assert!(backend.record(h2).is_none());
    world2.alive.store(false, Ordering::Relaxed);
    tag2.queue_event(h2, json!({"kind": "key", "guid": "g", "synthetic": false}));
    assert_eq!(world2.drain(), 1);
    assert!(lock(&world2.orphans).is_empty());
    assert!(lock(&world2.invoked).is_empty());
}

#[test]
fn the_logical_device_identifier_is_made_and_read_through_the_world() {
    let (backend, _port, _world, _tag, h) = macro_editor();
    let address = on(&backend, h, |_, t| {
        Ok(t.world().identifier_make(7, "axis", Some(3)))
    });
    let fields = on(&backend, h, |_, t| Ok(t.ident_fields(address)));
    assert_eq!(fields, Some(("axis".to_owned(), 3)));
    assert_eq!(on(&backend, h, |_, t| Ok(t.ident_fields(0))), None);
}

#[test]
fn events_queued_from_other_threads_reach_the_editor_in_order_on_the_qt_thread_only() {
    let (backend, _port, world, tag, h) = macro_editor();
    on(&backend, h, |cx, t| t.listener(cx, true, "keyboard"));
    let event = |scan: i64, synthetic: bool| {
        json!({"kind": "key", "guid": "g", "synthetic": synthetic, "scan": scan,
               "ext": false, "pressed": true})
    };
    let mut handles = Vec::new();
    for t in 0..4_i64 {
        let tag = Arc::clone(&tag);
        let started = gremlin_core::threads::start(
            &format!("ed-macro-test-{t}"),
            move || {
                for i in 0..25_i64 {
                    // A program-made event is not recorded.
                    tag.queue_event(h, event(t * 25 + i, i % 5 == 4));
                }
            },
            None,
        )
        .expect("thread");
        handles.push(started);
    }
    for handle in &handles {
        assert!(
            handle.wait(Duration::from_secs(10)),
            "a sender did not finish"
        );
    }
    // Nothing reached the editor before the Qt thread ran its queue.
    assert!(lock(&world.invoked).is_empty());
    assert_eq!(world.drain(), 80);
    let invoked = lock(&world.invoked).clone();
    assert_eq!(invoked.len(), 80);
    let mut tokens: Vec<u64> = invoked
        .iter()
        .map(|(_, _, a)| a[0].as_u64().unwrap())
        .collect();
    let sorted = {
        let mut s = tokens.clone();
        s.sort_unstable();
        s
    };
    assert_eq!(
        tokens, sorted,
        "tokens come in the order they were delivered"
    );
    tokens.dedup();
    assert_eq!(tokens.len(), 80, "every event has its own token");
    // Each queued event's token is gone once delivered (the editor took it or it was not
    // wanted), so a late macro_write for it fails as the old program's did.
    let late = [NewStep::Recorded { token: tokens[0] }];
    let late = try_on(&backend, h, |cx, t| t.write(cx, &no_fields(), &late));
    assert!(late.is_err());
}

#[test]
fn osc_events_are_delivered_as_numbers_and_taken_by_token() {
    let (backend, _port, world, tag, h) = macro_editor();
    tag.queue_osc(h, "osc-a", "axis", json!(0.5));
    tag.queue_osc(h, "osc-b", "button", json!(true));
    assert_eq!(world.drain(), 2);
    let invoked = lock(&world.invoked).clone();
    assert_eq!(invoked[0].1, "recordOsc");
    assert_eq!(
        invoked[0].2[1..],
        [json!("osc-a"), json!("axis"), json!(0.5)]
    );
    assert_eq!(
        invoked[1].2[1..],
        [json!("osc-b"), json!("button"), json!(1.0)]
    );
    let _ = backend;
}

#[test]
fn the_step_list_calls_note_no_edit_as_python_changed_the_list_unnoted() {
    // The old program's macro insert / macro remove / macro move only change the list.
    let (backend, port, _world, _tag, h) = macro_editor();
    let new = [
        create("pause", json!({"duration": 0.5})),
        create("pause", json!({"duration": 0.25})),
    ];
    on(&backend, h, |cx, t| t.write(cx, &no_fields(), &new));
    let edits = || crate::profile_qml::with_open(&*port, |m| m.edit_count()).unwrap();
    let before = edits();
    on(&backend, h, |cx, t| t.insert(cx, 0));
    on(&backend, h, |cx, t| t.insert(cx, 1));
    on(&backend, h, |cx, t| t.move_step(cx, 0, 2));
    on(&backend, h, |cx, t| t.remove(cx, 0));
    assert_eq!(edits(), before);
}

/// ERR-G5 double-log test: a macro lookup that raises `GremlinError` writes exactly one ERROR
/// line with its text (the old program's `GremlinError.__init__`). Fails on the old code, where the
/// raise was a bare error value and wrote none.
#[test]
fn a_macro_gremlin_error_logs_once_when_made() {
    crate::test_log::capture_logs();
    let raised = gremlin_error("errg5 unique macro lookup");
    assert!(matches!(raised, EditorError::Refused(_)));
    let n = crate::test_log::lines()
        .iter()
        .filter(|l| *l == "ERROR: errg5 unique macro lookup")
        .count();
    assert_eq!(n, 1);
}

/// FC-ACTIONS F4 (full check 2026-12-14): opening a pane that holds a Macro with a vJoy
/// button step logged about 15 `ERROR A property named 'axis-mode' is missing.` lines. A
/// button step has no axis mode: reading it (the pane's `macro_steps` and `step_read`) logs
/// nothing and the step reads as Absolute. Fails on the old code, where the button branch
/// read `axis-mode` through the shared reader, which logs the missing property when made.
#[test]
fn a_vjoy_button_step_is_read_without_an_axis_mode_error() {
    crate::test_log::capture_logs();
    let missing = "ERROR: A property named 'axis-mode' is missing.";
    let count = || {
        crate::test_log::lines()
            .iter()
            .filter(|l| *l == missing)
            .count()
    };
    let (backend, _port, _world, _tag, h) = macro_editor();
    backend
        .on_editor(h, |cx| {
            cx.write_settings(|_, a| {
                let mut step = Element::new("macro-action");
                step.set_attribute("type", "vjoy");
                for (kind, name, text) in [
                    ("int", "vjoy-id", "1"),
                    ("input_type", "input-type", "button"),
                    ("int", "input-id", "3"),
                    ("bool", "value", "True"),
                ] {
                    step.children
                        .push(Node::Element(gremlin_core::action_write::property_node(
                            kind, name, text,
                        )));
                }
                a.children.push(Node::Element(step));
                Ok(())
            })
        })
        .unwrap();
    let before = count();
    let keys = on(&backend, h, |cx, t| t.steps(cx));
    let (last, tag) = keys.last().unwrap().clone();
    assert_eq!(tag, "vjoy");
    let (_, read) = on(&backend, h, |cx, t| t.step_read(cx, last));
    assert_eq!(read["input_type"], "button");
    assert_eq!(read["axis_mode"], "absolute");
    assert_eq!(count(), before, "a button step logged a missing axis mode");
}

/// 16 S83: a dialog's edits count as nothing until OK. A step write and a macro write change the
/// draft and leave the profile's edit count where it was. Fails on the old code, which noted an
/// edit for each.
#[test]
fn a_macro_write_counts_no_edit_until_ok() {
    let (backend, port, _world, _tag, h) = macro_editor();
    let edits = || crate::profile_qml::with_open(&*port, |m| m.edit_count()).unwrap();
    let before = edits();
    let new = [create("pause", json!({"duration": 0.5}))];
    on(&backend, h, |cx, t| t.write(cx, &no_fields(), &new));
    on(&backend, h, |cx, t| t.insert(cx, 0));
    assert_eq!(edits(), before);
}
