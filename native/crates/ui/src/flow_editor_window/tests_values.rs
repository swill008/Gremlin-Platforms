// SPDX-License-Identifier: GPL-3.0-only

//! Editing a box's values right on the chart (16 S83-S92, S324-S328; contract 5.4), through the
//! window's own calls over the real path: a fake program side whose one profile is the editors'
//! backend's too (the test port), so every change goes through a box draft, the kind's own
//! write and one step on the one Undo list. Every test fails on the code before EDIT-RULES:
//! there was no `value_set`, `value_edit` or shared path.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::flow_insert::outside::OutsideState;
use gremlin_core::flow_insert::shared_edit::{SharedChange, SharedEdit};
use gremlin_core::notices::{Notice, NoticeHub, Topic};
use gremlin_core::profile_model::{LoadContext, PageRestore, ProfileModel, StepPlace};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::ObserverId;
use serde_json::{json, Map, Value};

use super::tests::{fake, parsed, Fake};
use super::FlowEditor;
use crate::action_editor_backend::box_values::ValueFacts;
use crate::action_editor_backend::send_osc::{self, OscTarget, OscWorld};
use crate::action_editor_backend::tests::FakeWorld;
use crate::action_editor_backend::RustEditorBackend;
use crate::backends::flow_editor::{FlowEditorEnv, FlowRunState, LiveSink, SetupSource};
use crate::backends::flow_shared::{self, SharedItemsWorld};
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::ProfilePort;

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn osc(id: &str, address: &str, max: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"send-osc\">{}{}{}{}{}{}{}</action>",
        prop("string", "target", "t1"),
        prop("string", "target-name", "Mixer"),
        prop("string", "address", address),
        prop("string", "values", "[]"),
        prop("float", "input-min", "0.0"),
        prop("float", "input-max", max),
        prop("activation-mode", "activation-mode", "both"),
    )
}

fn start(kind: &str, n: u32, mode: &str, id: &str, behavior: &str, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(i, t)| format!("<connect id=\"{id}-c{i}\" to=\"{t}\"/>"))
        .collect();
    format!(
        "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id><binding id=\"{id}\"><behavior>{behavior}</behavior>{connects}\
         </binding></input>"
    )
}

/// Buttons 1-3 each run one Send OSC box (targets t1 "Mixer"; addresses /mixer/fader1, /b,
/// /c; Max 1.0, 1.0, 5.0); Button 4 runs a Change Mode to Combat; Button 5 runs a Map to
/// vJoy; the X Axis (Default) runs two boxes; Button 6 has no box. Modes Default and Combat.
pub(super) fn profile() -> String {
    let inputs = [
        start("button", 1, "Default", "s1", "button", &["osc1"]),
        start("button", 2, "Default", "s2", "button", &["osc2"]),
        start("button", 3, "Default", "s3", "button", &["osc3"]),
        start("button", 4, "Default", "s4", "button", &["cm1"]),
        start("button", 5, "Default", "s5", "button", &["vj1"]),
        start("axis", 1, "Default", "s6", "axis", &["vj2", "vj3"]),
        start("button", 6, "Default", "s7", "button", &[]),
    ]
    .concat();
    let vjoy = |id: &str| {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}</action>",
            prop("int", "vjoy-id", "1"),
            prop("int", "vjoy-input-id", "6"),
            prop("activation-mode", "activation-mode", "both"),
        )
    };
    let change_mode = format!(
        "<action id=\"cm1\" type=\"change-mode\">{}<target-mode>{}</target-mode>{}</action>",
        prop("string", "change-type", "Switch"),
        prop("string", "name", "Combat"),
        prop("activation-mode", "activation-mode", "press"),
    );
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs>\
         <settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source></settings><library>{}{}{}{change_mode}{}{}{}\
         </library><modes><mode>Default</mode><mode parent=\"Default\">Combat</mode></modes>\
         <scripts/><devices><device><device-id>{STICK}</device-id><device-name>Test Stick</device-name>\
         </device></devices></profile>",
        osc("osc1", "/mixer/fader1", "1.0"),
        osc("osc2", "/b", "1.0"),
        osc("osc3", "/c", "5.0"),
        vjoy("vj1"),
        vjoy("vj2"),
        vjoy("vj3"),
    )
}

/// Send OSC's one target, as the OSC device file would list it.
struct OneTarget;

impl OscWorld for OneTarget {
    fn targets(&self) -> Vec<OscTarget> {
        vec![OscTarget {
            id: "t1".to_owned(),
            name: "Mixer".to_owned(),
            host: "192.168.1.20".to_owned(),
            port: "9000".to_owned(),
        }]
    }
    fn cant_send_text(&self, _: &str, _: &str) -> String {
        String::new()
    }
}

/// The program side for the in-place edits: the window's profile is the test port's, the same
/// one the editors' backend writes through; a Run is the port's lock (the profile's own too).
pub(super) struct Env {
    pub port: Arc<FakePort>,
    base: Arc<Fake>,
    pub facts: Mutex<ValueFacts>,
    pub backend: Arc<RustEditorBackend>,
    pub announced: AtomicU32,
    /// The Options menu's settings as the program would keep them (G10).
    pub options: Mutex<Map<String, Value>>,
}

impl Env {
    pub(super) fn set_running(&self, on: bool) {
        *self.port.locked.lock().unwrap() = on;
    }

    pub(super) fn with<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
        let mut f = Some(f);
        let mut out = None;
        self.port
            .with_profile(&mut |m| out = f.take().map(|f| f(m)));
        out.expect("a profile")
    }

    pub(super) fn undo_label(&self) -> Option<String> {
        self.with(|m| m.binding_undo_label())
    }
}

impl FlowEditorEnv for Env {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        self.port.with_profile(f)
    }
    fn profile_file(&self) -> String {
        "Flight.xml".to_owned()
    }
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    fn run_state(&self) -> FlowRunState {
        FlowRunState {
            running: *self.port.locked.lock().unwrap(),
            paused: false,
            mode: String::new(),
        }
    }
    fn follow_state(&self) -> crate::binding_pages::live_follow::FollowState {
        self.base.follow_state()
    }
    fn follow_switch(&self) -> bool {
        self.base.follow_switch()
    }
    fn set_follow_switch(&self, on: bool) {
        self.base.set_follow_switch(on);
    }
    fn setup_source(&self) -> SetupSource {
        self.base.setup_source()
    }
    fn panel_state(&self, id: &str) -> Map<String, Value> {
        self.base.panel_state(id)
    }
    fn set_panel_state(&self, id: &str, state: &Value) -> bool {
        self.base.set_panel_state(id, state)
    }
    fn reset_panels(&self, ids: &[&str]) {
        self.base.reset_panels(ids);
    }
    fn announce(&self) {
        self.announced.fetch_add(1, Ordering::SeqCst);
    }
    fn hub(&self) -> Arc<dyn NoticeHub> {
        self.base.hub()
    }
    fn watch(&self, sink: LiveSink) -> ObserverId {
        self.base.watch(sink)
    }
    fn unwatch(&self, id: ObserverId) {
        self.base.unwatch(id);
    }
    fn value_facts(&self) -> ValueFacts {
        self.facts.lock().unwrap().clone()
    }
    fn editor_backend(&self) -> Option<Arc<RustEditorBackend>> {
        Some(Arc::clone(&self.backend))
    }
    fn option(&self, name: &str) -> Option<Value> {
        self.options.lock().unwrap().get(name).cloned()
    }
    fn set_option(&self, name: &str, value: &Value) -> bool {
        self.options
            .lock()
            .unwrap()
            .insert(name.to_owned(), value.clone());
        true
    }
}

/// The env over [`profile`]; with Send OSC's target listed in the facts.
pub(super) fn env() -> Arc<Env> {
    crate::binding_pages::testkit::ensure_registry();
    let mut model = ProfileModel::load(&profile(), None, &LoadContext::default()).expect("loads");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({"priorities": {}}),
        trace_on: Mutex::new(false),
    });
    let backend = Arc::new(RustEditorBackend::new(port.clone(), world));
    send_osc::register(&backend, Arc::new(OneTarget));
    let target = json!({"id": "t1", "name": "Mixer", "host": "192.168.1.20", "port": 9000});
    let facts = ValueFacts {
        osc_targets: vec![target.as_object().cloned().unwrap_or_default()],
        ..ValueFacts::default()
    };
    Arc::new(Env {
        port,
        base: fake(),
        facts: Mutex::new(facts),
        backend,
        announced: AtomicU32::new(0),
        options: Mutex::new(Map::new()),
    })
}

pub(super) fn editor(env: &Arc<Env>) -> FlowEditor {
    FlowEditor::new(Arc::clone(env) as Arc<dyn FlowEditorEnv>)
}

/// A value's shown text, read back through the window's own `value_edit` (then cancelled).
pub(super) fn shown(ed: &mut FlowEditor, box_id: &str, key: &str) -> String {
    let answer = parsed(&ed.value_edit(box_id, key));
    ed.value_cancel();
    answer["text"].as_str().unwrap_or_default().to_owned()
}

fn set(ed: &mut FlowEditor, box_id: &str, key: &str, to: Value) -> String {
    ed.value_set(box_id, key, &to, false)
}

/// 16 S86, S324: one value changed is one step named for its box and value; Undo puts the old
/// value back and Redo the new. Fails on the old code: no `value_set`.
#[test]
fn one_value_change_is_one_undo_step_named_for_it() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(set(&mut ed, "osc1", "address", json!("/a")), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit Send OSC: Address"));
    assert_eq!(shown(&mut ed, "osc1", "address"), "/a");
    assert_eq!(ed.undo(), "");
    assert_eq!(shown(&mut ed, "osc1", "address"), "/mixer/fader1");
    assert_eq!(ed.redo(), "");
    assert_eq!(shown(&mut ed, "osc1", "address"), "/a");
    assert!(!ed.settings_open(), "the one-value draft is closed");
}

/// 05 S24: the same value again makes no step. Fails on the old code: no `value_set`.
#[test]
fn an_unchanged_value_makes_no_step() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(set(&mut ed, "osc1", "address", json!("/mixer/fader1")), "");
    assert_eq!(env.undo_label(), None);
}

/// 3.10 a, l: Esc changes nothing; a value its write refuses changes nothing either, and its
/// draft is discarded. Fails on the old code: no `value_edit`, `value_cancel` or `value_set`.
#[test]
fn esc_and_a_refusal_change_nothing() {
    let env = env();
    let mut ed = editor(&env);
    let opened = parsed(&ed.value_edit("osc1", "max"));
    assert_eq!(opened["editor"], "number");
    assert!(ed.open_value().is_some());
    assert_eq!(ed.value_cancel(), "");
    assert!(ed.open_value().is_none());
    assert_eq!(ed.value_cancel(), super::values::NO_VALUE_OPEN);

    let refused = set(&mut ed, "osc1", "max", json!("not a number"));
    assert!(!refused.is_empty(), "a bad number is refused");
    assert_eq!(env.undo_label(), None);
    assert!(!ed.settings_open(), "the draft is discarded");
    assert_eq!(shown(&mut ed, "osc1", "max"), "1.00");

    let unknown = parsed(&set(&mut ed, "osc1", "colour", json!("red")));
    assert_eq!(unknown["code"], "bad_args");
    assert!(unknown["error"].as_str().unwrap().contains("address"));
    let missing = parsed(&set(&mut ed, "nobox", "max", json!(1.0)));
    assert_eq!(missing["code"], "not_found");
}

/// 3.4 (C-3's red frame): `value_check` answers "" for a typed text that is right and the owner's
/// sentence for one that isn't, as the in-place editor and `flowEditor.box.value.check` read it, a
/// shared value too; it changes nothing. Fails on the old code: it answered `{"ok": ...}` JSON,
/// which both readers took as no refusal, so a bad value was never named.
#[test]
fn a_typed_value_check_is_empty_or_the_owners_sentence() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.value_check("osc1", "max", "0.5"), "");
    let bad = ed.value_check("osc1", "max", "not a number");
    assert!(
        !bad.is_empty() && serde_json::from_str::<Value>(&bad).is_err(),
        "{bad}"
    );
    assert_eq!(env.undo_label(), None);
    assert_eq!(shown(&mut ed, "osc1", "max"), "1.00");
    with_shared(|_| {
        let ed = editor(&env);
        assert_eq!(
            ed.value_check("osc1", "target_address", "10.0.0.1:9100"),
            ""
        );
        let bad = ed.value_check("osc1", "target_address", "not an address");
        assert!(
            !bad.is_empty() && serde_json::from_str::<Value>(&bad).is_err(),
            "{bad}"
        );
    });
    assert_eq!(env.undo_label(), None);
}

/// 16 S92: while the profile runs nothing is edited in place; the list still answers (13 S169).
/// Fails on the old code: no `value_set`, `value_edit` or `value_choices`.
#[test]
fn nothing_is_edited_while_running() {
    let env = env();
    let mut ed = editor(&env);
    env.set_running(true);
    assert_eq!(
        set(&mut ed, "osc1", "address", json!("/a")),
        "The profile is running."
    );
    assert_eq!(
        parsed(&ed.value_edit("osc1", "address"))["refused"],
        "The profile is running."
    );
    assert!(ed.open_value().is_none());
    let choices = parsed(&ed.value_choices("cm1", "target"));
    assert!(choices["choices"].is_array(), "{choices}");
    env.set_running(false);
    assert_eq!(shown(&mut ed, "osc1", "address"), "/mixer/fader1");
}

/// The fake owner of the shared items: it answers each edit's two sides and counts every call
/// of the one restore it gives.
struct SharedFake {
    edits: Mutex<u32>,
    restored: Arc<Mutex<Vec<Value>>>,
}

fn target_state(host: &str, port: i64) -> OutsideState {
    OutsideState::from_json(&json!({"oscTargets": {"t1": {
        "id": "t1", "name": "Mixer", "host": host, "port": port
    }}}))
}

impl SharedItemsWorld for SharedFake {
    fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String> {
        *self.edits.lock().unwrap() += 1;
        match edit {
            SharedEdit::OscTargetAddress { host, port, .. } => Ok(SharedChange {
                before: target_state("192.168.1.20", 9000),
                after: target_state(host, *port),
            }),
            SharedEdit::LogicalName { .. } => Err("not in this test".to_owned()),
        }
    }
    fn restore(&self) -> PageRestore {
        let restored = Arc::clone(&self.restored);
        Box::new(move |state: &Value| restored.lock().unwrap().push(state.clone()))
    }
}

/// The shared world is the program's one: the tests that install it run one at a time.
static SHARED: Mutex<()> = Mutex::new(());

fn with_shared(test: impl FnOnce(&SharedFake)) {
    let _one = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let world = Arc::new(SharedFake {
        edits: Mutex::new(0),
        restored: Arc::new(Mutex::new(Vec::new())),
    });
    flow_shared::install(Arc::clone(&world) as Arc<dyn SharedItemsWorld>);
    test(&world);
    flow_shared::uninstall();
}

/// 16 S325, answer 2 (3.7): a shared target's address is changed once, by its owner, in memory,
/// as one step with a page part on the FlowEditor's restore; Undo puts it back through that
/// restore. Fails on the old code: no shared path.
#[test]
fn a_shared_target_change_changes_every_box_and_is_in_memory() {
    with_shared(|world| {
        let env = env();
        let mut ed = editor(&env);
        let opened = parsed(&ed.value_edit("osc1", "target_address"));
        assert_eq!(opened["shared"]["item"], "oscTarget", "{opened}");
        assert_eq!(opened["shared"]["usedBy"], 3, "{opened}");
        assert_eq!(
            set(&mut ed, "osc1", "target_address", json!("10.0.0.2:9001")),
            ""
        );
        assert_eq!(*world.edits.lock().unwrap(), 1);
        assert_eq!(
            env.undo_label().as_deref(),
            Some("Edit Mixer: Target address")
        );
        assert_eq!(ed.undo(), "");
        let restored = world.restored.lock().unwrap().clone();
        assert_eq!(restored, vec![target_state("192.168.1.20", 9000).to_json()]);
        // The boxes' own settings never changed: the item is one item outside the profile.
        assert_eq!(shown(&mut ed, "osc2", "address"), "/b");
    });
}

/// 6.1: one restore per place, the newest stands; an earlier page step (an insert's) and the
/// edit's step both play back through the one restore the world gives. Fails on the old code:
/// no shared path registers the world's restore.
#[test]
fn the_restore_registered_is_the_inserts_restore() {
    with_shared(|world| {
        let env = env();
        let mut ed = editor(&env);
        let insert_before = json!({"oscTargets": {"t9": null}});
        let insert_after = json!({"oscTargets": {"t9": {"id": "t9"}}});
        env.with(|m| {
            m.set_page_restore(StepPlace::FlowEditor, Some(world.restore()));
            m.push_page_step(
                StepPlace::FlowEditor,
                None,
                "Insert Mixer flow",
                Vec::new(),
                insert_before.clone(),
                insert_after,
                false,
            );
        });
        assert_eq!(
            set(&mut ed, "osc1", "target_address", json!("10.0.0.2:9001")),
            ""
        );
        assert_eq!(ed.undo(), "");
        assert_eq!(ed.undo(), "");
        let restored = world.restored.lock().unwrap().clone();
        assert_eq!(
            restored,
            vec![target_state("192.168.1.20", 9000).to_json(), insert_before]
        );
    });
}

/// 3.4, question 4 a: New Mode... makes the mode at the top and picks it, one step; one Undo
/// takes both back. Fails on the old code: no `value_set`.
#[test]
fn new_mode_is_one_step_with_the_box() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(set(&mut ed, "cm1", "target", json!({"new": "Patrol"})), "");
    assert_eq!(env.undo_label().as_deref(), Some("New mode Patrol"));
    let modes = env.with(|m| {
        m.mode_list()
            .iter()
            .map(|mode| (mode.name.clone(), mode.parent.clone()))
            .collect::<Vec<_>>()
    });
    assert!(modes.contains(&("Patrol".to_owned(), None)), "{modes:?}");
    assert!(shown(&mut ed, "cm1", "target").contains("Patrol"));
    assert_eq!(ed.undo(), "");
    let names = env.with(|m| {
        m.mode_list()
            .iter()
            .map(|m| m.name.clone())
            .collect::<Vec<_>>()
    });
    assert!(!names.contains(&"Patrol".to_owned()), "{names:?}");
    assert!(shown(&mut ed, "cm1", "target").contains("Combat"));
}

/// 3.10 m, 04 S40: a taken name (any capitals) and an empty one are refused in Manage Modes'
/// words; nothing changes. Fails on the old code: no `value_set`.
#[test]
fn new_mode_refuses_a_taken_or_empty_name() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(
        set(&mut ed, "cm1", "target", json!({"new": "combat"})),
        "That name is taken."
    );
    assert_eq!(
        set(&mut ed, "cm1", "target", json!({"new": "  "})),
        "A mode needs a name."
    );
    assert_eq!(env.undo_label(), None);
    assert_eq!(env.with(|m| m.mode_list().len()), 2);
}

/// 3.10 h, 16 S84, S87, 05 S194: with the settings window open on a box, an in-place edit of it
/// is its own step, and the window's OK is then refused. Fails on the old code: no `value_set`.
#[test]
fn an_in_place_edit_makes_the_open_windows_ok_refused() {
    let env = env();
    let mut ed = editor(&env);
    let opened = parsed(&ed.edit_box("osc1"));
    let draft = opened["draft"].as_u64().expect("a draft");
    assert_eq!(set(&mut ed, "osc1", "address", json!("/a")), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit Send OSC: Address"));
    assert!(ed.settings_open(), "the window is still open");
    assert_eq!(
        ed.box_ok(draft),
        "This input was changed while its action editor was open."
    );
}

/// 05 S26, 3.10 l: the editor closing with a value open cancels it, with no question and
/// nothing changed. Fails on the old code: no value editor (and `closing` doesn't cancel it).
#[test]
fn an_open_value_is_cancelled_when_the_editor_closes() {
    let env = env();
    let mut ed = editor(&env);
    assert!(parsed(&ed.value_edit("osc1", "address"))["text"] == "/mixer/fader1");
    ed.closing();
    assert!(ed.open_value().is_none());
    assert_eq!(env.undo_label(), None);
    assert_eq!(shown(&mut ed, "osc1", "address"), "/mixer/fader1");
}

/// C-5 and C-8's status bar words. Fails on the old code: status.rs has no such text.
#[test]
fn the_status_bar_says_editing_box_and_value() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.value_edit("osc1", "max"))["value"], "max");
    assert_eq!(
        parsed(&ed.status_json())["editing"],
        "Editing: Send OSC · Max (Enter keeps it, Esc cancels; one Undo step)"
    );
    ed.value_cancel();
    for id in ["osc1", "osc2", "osc3"] {
        assert_eq!(ed.select_box(id, true), "");
    }
    assert_eq!(
        parsed(&ed.status_json())["selected"],
        "Selected: 3 boxes (Send OSC)"
    );
}

/// 05 S26, 3.10 l: a profileChanged that keeps the open value's box (the same profile, told
/// again) leaves the editor open. Fails on the old code: `on_notice` cancelled it on every
/// profileChanged.
#[test]
fn an_open_value_survives_a_profile_change_that_keeps_its_box() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.value_edit("osc1", "max"))["value"], "max");
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert_eq!(
        ed.open_value().map(|open| open.box_id.as_str()),
        Some("osc1")
    );
    assert_eq!(ed.value_set("osc1", "max", &json!(0.5), false), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit Send OSC: Max"));
}

/// 05 S26, 3.10 l: the open value's box goes (another window deleted it), and the profileChanged
/// that tells of it cancels the editor as Esc does. Its first half passes on the old code
/// (it cancelled every time); the box that stays fails there.
#[test]
fn an_open_value_is_cancelled_when_its_box_goes() {
    let env = env();
    let mut ed = editor(&env);
    let mut other = editor(&env);
    assert_eq!(parsed(&ed.value_edit("osc1", "max"))["value"], "max");
    assert_eq!(other.delete_box("osc1"), "");
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert!(ed.open_value().is_none());
    // Another box's editor is not touched by the deletion of a box it doesn't use.
    assert_eq!(parsed(&ed.value_edit("osc2", "max"))["value"], "max");
    assert_eq!(other.delete_box("osc3"), "");
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert!(ed.open_value().is_some());
}

/// 05 S26, 3.10 l: another profile opens (Load, New) while a value is open, even one that has
/// a box of the same id: the editor is cancelled as Esc does, nothing changed.
#[test]
fn an_open_value_is_cancelled_when_another_profile_opens() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.value_edit("osc1", "max"))["value"], "max");
    env.with(|m| {
        *m = ProfileModel::load(&profile(), None, &LoadContext::default()).expect("loads");
    });
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert!(ed.open_value().is_none());
    assert_eq!(env.undo_label(), None);
}
