// SPDX-License-Identifier: GPL-3.0-only

//! The editor's library insert over the fake program side of `flow_editor_window::tests`, A's
//! store over a temporary folder (built-ins only) and a fake [`FlowInsertWorld`] (contract D
//! 5.4). Every test fails on the core stack f8c8078d3: the editor had no library insert there
//! (`insert_item` refused every name that isn't a Plain action with "No Plain action is named
//! <name>.", `check_insert` the same, and there was no `insert_library_item`, `from_setup` or red
//! mark of a missing mode), so this module doesn't build there.
//!
//! G3 (question 61, the user 2026-12-24: "insert at once with sensible defaults"): the tests
//! marked G3 or "Fails on ff881a065" also fail there, where the same insert answered
//! `{"asked": "Before you insert '<name>'"}` and changed nothing until the box's Insert.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{ActionLibrary, FlowLevel, OpenEnd, SavedFlow};
use gremlin_core::clock::VirtualClock;
use gremlin_core::file_refs::Places;
use gremlin_core::flow::{FlowGraph, Place};
use gremlin_core::flow_insert::outside::MadeOutside;
use gremlin_core::flow_insert::plan::FlowPlan;
use gremlin_core::flow_insert::plan_facts::{Doc, PlanFacts};
use gremlin_core::flow_insert::InsertChoices;
use gremlin_core::library_copy::MissingLogical;
use gremlin_core::profile_model::{PageRestore, ProfileModel};
use gremlin_core::profile_xml::{parse_element, Element};
use serde_json::{json, Value};

use super::super::tests::{editor, fake, parsed, set_running, Fake, STICK};
use super::super::FlowEditor;
use crate::backends::flow_editor::FlowEditorEnv;
use crate::backends::flow_insert::FlowInsertWorld;

/// A folder under the system's temporary folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("gremlin-flow-insert-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program side of the insert: the store, this PC's vJoys, the Logical Device inputs, OSC
/// inputs and OSC targets it lacks, and a record of what `make_outside`, `take_back` and the page
/// restore were handed.
struct World {
    _dir: TempDir,
    store: Arc<ActionLibrary>,
    vjoys: Vec<i64>,
    missing_logical: Mutex<Vec<MissingLogical>>,
    /// The OSC inputs OSC's file lacks, the targets a Create would add, and those the flow
    /// can't bring.
    osc_missing: Mutex<Vec<Doc>>,
    osc_targets_new: Mutex<Vec<Doc>>,
    osc_targets_lost: Mutex<Vec<String>>,
    /// The choices of every plan `make_outside` was handed.
    choices: Mutex<Vec<InsertChoices>>,
    /// `make_outside` refuses with this.
    refuse: Mutex<Option<String>>,
    /// Run inside `make_outside` (a test starts the Run there).
    on_make: Mutex<Option<Box<dyn Fn() + Send>>>,
    made: Mutex<Vec<MadeOutside>>,
    taken_back: Mutex<Vec<MadeOutside>>,
    restored: Arc<Mutex<Vec<Value>>>,
    note: Mutex<Option<String>>,
}

impl FlowInsertWorld for World {
    fn library(&self) -> Option<Arc<ActionLibrary>> {
        Some(Arc::clone(&self.store))
    }
    fn facts(&self, _: &SavedFlow) -> PlanFacts {
        PlanFacts {
            vjoys: self.vjoys.clone(),
            missing_logical: self.missing_logical.lock().unwrap().clone(),
            osc_missing: self.osc_missing.lock().unwrap().clone(),
            osc_targets_new: self.osc_targets_new.lock().unwrap().clone(),
            osc_targets_lost: self.osc_targets_lost.lock().unwrap().clone(),
            ..PlanFacts::default()
        }
    }
    fn box_facts(&self, _: &[Element]) -> PlanFacts {
        PlanFacts {
            vjoys: self.vjoys.clone(),
            ..PlanFacts::default()
        }
    }
    fn make_outside(&self, plan: &FlowPlan) -> Result<MadeOutside, String> {
        self.choices.lock().unwrap().push(plan.choices.clone());
        if let Some(run) = self.on_make.lock().unwrap().as_ref() {
            run();
        }
        let refuse = self.refuse.lock().unwrap().clone();
        if let Some(sentence) = refuse {
            return Err(sentence);
        }
        let made = MadeOutside {
            logical: plan
                .choices
                .make_logical
                .iter()
                .map(|name| json!({"label": name, "uid": "uid-3"}))
                .collect(),
            ..MadeOutside::default()
        };
        self.made.lock().unwrap().push(made.clone());
        Ok(made)
    }
    fn take_back(&self, made: &MadeOutside) {
        self.taken_back.lock().unwrap().push(made.clone());
    }
    fn restore(&self) -> PageRestore {
        let seen = Arc::clone(&self.restored);
        Box::new(move |state: &Value| seen.lock().unwrap().push(state.clone()))
    }
    fn take_note(&self) -> Option<String> {
        self.note.lock().unwrap().take()
    }
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!(r#"<property type="{kind}"><name>{name}</name><value>{value}</value></property>"#)
}

fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

fn tempo(id: &str, short: &str, long: &str) -> Element {
    element(&format!(
        r#"<action id="{id}" type="tempo">{}{}<place x="0" y="60"/><connect id="{id}c1" point="short" to="{short}"/><connect id="{id}c2" point="long" to="{long}"/></action>"#,
        prop("float", "threshold", "0.5"),
        prop("string", "activate-on", "release"),
    ))
}

fn vjoy(id: &str, device: i64, button: i64) -> Element {
    element(&format!(
        r#"<action id="{id}" type="map-to-vjoy">{}{}{}</action>"#,
        prop("int", "vjoy-device-id", &device.to_string()),
        prop("string", "vjoy-input-type", "button"),
        prop("int", "vjoy-input-id", &button.to_string()),
    ))
}

/// A Condition whose one test is **current mode is** these modes.
fn mode_test(id: &str, modes: &[&str]) -> Element {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    element(&format!(
        r#"<action id="{id}" type="condition">{}<condition>{}<modes>{modes}</modes></condition></action>"#,
        prop("string", "logical-operator", "any"),
        prop("string", "condition-type", "current_mode")
    ))
}

/// The same Condition with no `logical-operator`: its settings can't be read (the Condition's
/// writer needs the operator), so it is a truly unreadable box (16 S5).
fn mode_test_without_operator(id: &str, modes: &[&str]) -> Element {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    element(&format!(
        r#"<action id="{id}" type="condition"><condition>{}<modes>{modes}</modes></condition></action>"#,
        prop("string", "condition-type", "current_mode")
    ))
}

/// Is the box `id` one of Health's unreadable boxes (16 S5, `health::boxes`)?
fn unreadable(env: &Fake, id: &str) -> bool {
    on_model(env, |m| {
        let rules = m.rules().expect("the action rules are installed");
        gremlin_core::health::boxes::unreadable_boxes(m.document(), rules).contains(id)
    })
}

/// The mark the chart gives box `id`.
fn mark_of(ed: &FlowEditor, id: &str) -> Value {
    parsed(&ed.chart_json())["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .map(|b| b["mark"].clone())
        .unwrap()
}

fn flow(name: &str, boxes: Vec<Element>, open_ends: &[(u32, &str)]) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: String::new(),
        level: FlowLevel::Simple,
        boxes,
        open_ends: open_ends
            .iter()
            .map(|(n, to)| OpenEnd {
                n: *n,
                to: (*to).to_owned(),
            })
            .collect(),
        stick: None,
        osc_targets: Vec::new(),
        osc_inputs: Vec::new(),
        texts: None,
    }
}

/// Built-in 0: "Short / long press" (Tempo into vJoy 1 buttons 1 and 2; nothing to ask).
fn press() -> SavedFlow {
    flow(
        "Short / long press",
        vec![tempo("b1", "b2", "b3"), vjoy("b2", 1, 1), vjoy("b3", 1, 2)],
        &[(1, "b1")],
    )
}

/// Built-in 1: "Toggle by mode" (a Condition that tests Landing, which the profile lacks).
fn toggle_by_mode() -> SavedFlow {
    flow(
        "Toggle by mode",
        vec![mode_test("b1", &["Default", "Landing"])],
        &[(1, "b1")],
    )
}

/// Built-in 2: "Axis curve (gentle center)" (an axis flow).
fn curve() -> SavedFlow {
    flow(
        "Axis curve (gentle center)",
        vec![element(r#"<action id="b1" type="response-curve"/>"#)],
        &[(1, "b1")],
    )
}

/// Built-in 3: "Far vJoy" (sends to vJoy 4, which this PC lacks).
fn far_vjoy() -> SavedFlow {
    flow("Far vJoy", vec![vjoy("b1", 4, 3)], &[(1, "b1")])
}

fn world_with(built_ins: Vec<SavedFlow>) -> Arc<World> {
    let dir = TempDir::new();
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
        Duration::from_secs(100),
    );
    let store = ActionLibrary::new(
        dir.0.join("action library"),
        "2.0.7".to_owned(),
        Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
        built_ins,
        Arc::new(|_: &str| {}),
        Arc::new(|| {}),
        Arc::new(clock),
    );
    Arc::new(World {
        _dir: dir,
        store: Arc::new(store),
        vjoys: vec![1, 2],
        missing_logical: Mutex::new(Vec::new()),
        osc_missing: Mutex::new(Vec::new()),
        osc_targets_new: Mutex::new(Vec::new()),
        osc_targets_lost: Mutex::new(Vec::new()),
        choices: Mutex::new(Vec::new()),
        refuse: Mutex::new(None),
        on_make: Mutex::new(None),
        made: Mutex::new(Vec::new()),
        taken_back: Mutex::new(Vec::new()),
        restored: Arc::new(Mutex::new(Vec::new())),
        note: Mutex::new(None),
    })
}

fn world() -> Arc<World> {
    world_with(vec![press(), toggle_by_mode(), curve(), far_vjoy()])
}

/// The editor over the fake profile with the library world installed.
fn insert_editor(env: &Arc<Fake>, world: &Arc<World>) -> FlowEditor {
    let mut ed = editor(env);
    ed.set_insert_world(Some(Arc::clone(world) as Arc<dyn FlowInsertWorld>));
    ed
}

fn on_model<T>(env: &Fake, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
    let mut f = Some(f);
    let mut out = None;
    env.with_profile(&mut |m| out = f.take().map(|f| f(m)));
    out.unwrap()
}

fn box_count(env: &Fake) -> usize {
    on_model(env, |m| m.document().library.len())
}

fn undo_label(env: &Fake) -> Option<String> {
    on_model(env, |m| m.binding_undo_label())
}

/// The vJoy box `id` sends to (`vjoy-device-id`).
fn vjoy_of(env: &Fake, id: &str) -> Option<String> {
    on_model(env, |m| {
        gremlin_core::action_write::read_text_of(
            m.document().action(id).unwrap(),
            "vjoy-device-id",
            &["int"],
        )
    })
}

/// The boxes of an insert's answer, in its order.
fn boxes_of(answer: &Value) -> Vec<String> {
    serde_json::from_value(answer["boxes"].clone()).unwrap_or_default()
}

/// S194, S198, 13 S177: a flow with nothing to choose goes in at once, connected to the
/// control's box it is dropped on, as one step "Insert <name>"; one Undo takes it all back.
#[test]
fn a_flow_with_nothing_to_ask_is_one_step_and_one_undo_takes_it_back() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    let answer = parsed(&ed.insert_item("Short / long press", None, "s1"));
    let boxes: Vec<String> = serde_json::from_value(answer["boxes"].clone()).unwrap();
    assert_eq!(boxes.len(), 3, "{answer}");
    assert_eq!(answer["box"], json!(boxes[0]));
    assert_eq!(box_count(&env), before + 3);
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Insert Short / long press")
    );
    // Open end 1 is connected from Button 1's binding (S192).
    let reached = on_model(&env, |m| {
        FlowGraph::of(m.document()).starts_reaching(&boxes[0])
    });
    assert_eq!(
        reached.iter().map(|s| s.start.as_str()).collect::<Vec<_>>(),
        ["s1"]
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(box_count(&env), before);
}

/// G3, 16 S194, S196, S198: a flow that tests a mode the profile lacks goes in at once with the
/// mode made under Default (the plan's own pick, every Create selected), nothing asked; one Undo
/// takes the boxes and the mode back. Fails on ff881a065: the insert answered `asked`, made no
/// box and no mode.
#[test]
fn a_flow_testing_a_missing_mode_goes_in_at_once_with_the_mode_made() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    let answer = parsed(&ed.insert_item("Toggle by mode", None, "s1"));
    assert!(answer["box"].is_string(), "{answer}");
    assert!(answer.get("asked").is_none(), "{answer}");
    assert_eq!(box_count(&env), before + 1);
    assert!(on_model(&env, |m| m.mode_exists("Landing")));
    assert_eq!(undo_label(&env).as_deref(), Some("Insert Toggle by mode"));
    // Another insert goes in at once too (no open box answers it again).
    let again = parsed(&ed.insert_item("Short / long press", None, "s1"));
    assert_eq!(boxes_of(&again).len(), 3, "{again}");
    assert_eq!(ed.undo(), "");
    assert_eq!(ed.undo(), "");
    assert_eq!(box_count(&env), before);
    assert!(!on_model(&env, |m| m.mode_exists("Landing")));
}

/// 13 S177, D-Q8 a: the API's own choices: `create` true makes the tested mode under Default,
/// false leaves the test as it is (S196); `sendTo` sends an output where it says.
#[test]
fn send_to_and_create_insert_at_once() {
    for create in [true, false] {
        let env = fake();
        let world = world();
        let mut ed = insert_editor(&env, &world);
        let answer =
            parsed(&ed.insert_library_item("Toggle by mode", None, "s1", None, Some(create)));
        assert!(answer["box"].is_string(), "{create}: {answer}");
        assert_eq!(on_model(&env, |m| m.mode_exists("Landing")), create);
    }
    // sendTo moves a vJoy this PC lacks (S195).
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let answer =
        parsed(&ed.insert_library_item("Far vJoy", None, "s1", Some("vJoy 4=vJoy 2"), None));
    let id = answer["box"].as_str().unwrap().to_owned();
    assert_eq!(vjoy_of(&env, &id).as_deref(), Some("2"));
    // A sendTo that isn't "from=to" pairs is bad_args (W3).
    assert_eq!(
        parsed(&ed.insert_library_item("Far vJoy", None, "s1", Some("vJoy 2"), None)),
        json!({"error": "sendTo takes pairs like vJoy 4=vJoy 1, joined by commas.", "code": "bad_args"})
    );
}

/// G3, 16 S195, S198: a vJoy this PC lacks goes in at once, sent to the plan's pick (this PC's
/// vJoys the profile doesn't use first: vJoy 1 here), nothing asked; one Undo takes the box back.
/// Fails on ff881a065: the insert answered `asked` and made no box (and the box's Insert, left as
/// it opened, kept vJoy 4).
#[test]
fn a_vjoy_this_pc_lacks_goes_in_at_once_sent_to_the_plans_pick() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    let answer = parsed(&ed.insert_item("Far vJoy", None, "s1"));
    let id = answer["box"].as_str().expect("inserted at once").to_owned();
    assert_eq!(vjoy_of(&env, &id).as_deref(), Some("1"));
    assert_eq!(box_count(&env), before + 1);
    assert_eq!(undo_label(&env).as_deref(), Some("Insert Far vJoy"));
    assert_eq!(ed.undo(), "");
    assert!(on_model(&env, |m| m.document().action(&id).is_none()));
    assert_eq!(box_count(&env), before);
}

/// G3, 16 S195: an output the profile already sends to goes in at once on the flow's own vJoy
/// (the "already in use" warning is dropped); one Undo takes only that copy back. Fails on
/// ff881a065: the second insert answered `asked` and made no box.
#[test]
fn an_output_already_in_use_goes_in_at_once_on_the_flows_own_vjoy() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    assert_eq!(
        boxes_of(&parsed(&ed.insert_item("Short / long press", None, "s1"))).len(),
        3
    );
    // vJoy 1's buttons 1 and 2 are now used by the first copy.
    let again = parsed(&ed.insert_item("Short / long press", None, "s1"));
    let boxes = boxes_of(&again);
    assert_eq!(boxes.len(), 3, "{again}");
    let sent: Vec<String> = boxes.iter().filter_map(|id| vjoy_of(&env, id)).collect();
    assert_eq!(sent, ["1", "1"]);
    assert_eq!(box_count(&env), before + 6);
    assert_eq!(ed.undo(), "");
    assert_eq!(box_count(&env), before + 3);
}

/// S189, S192: Use in Flow Editor with one control shown connects it, making its binding when
/// it has none (S146); with everything shown it lands in the current mode's lane, unconnected.
#[test]
fn use_in_flow_editor_connects_the_shown_control_else_uses_the_current_modes_lane() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    assert_eq!(ed.show_control(STICK, "button 3", ""), "");
    let first = parsed(&ed.insert_item("Short / long press", None, ""))["box"]
        .as_str()
        .unwrap()
        .to_owned();
    let reached = on_model(&env, |m| {
        FlowGraph::of(m.document()).starts_reaching(&first)
    });
    assert_eq!(reached.len(), 1);
    assert_eq!(reached[0].mode, "Default");

    assert_eq!(ed.show_everything(), "");
    // vJoy 1's buttons 1 and 2 are now used by the first copy: it goes in at once, on the
    // flow's own vJoy (S195).
    let free = parsed(&ed.insert_item("Short / long press", None, ""))["box"]
        .as_str()
        .unwrap()
        .to_owned();
    let (reached, lane) = on_model(&env, |m| {
        let graph = FlowGraph::of(m.document());
        (
            graph.starts_reaching(&free),
            graph.lane(&free).map(|l| l.mode.clone()),
        )
    });
    assert!(reached.is_empty());
    assert_eq!(lane.as_deref(), Some("Default"));
}

/// S190, S200: an axis flow on a button's box is refused with S190's sentence, by the drop
/// highlight's check and by the insert, and nothing changes.
#[test]
fn a_flow_that_doesnt_fit_is_refused_by_the_check_and_the_insert() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let sentence = "Axis curve (gentle center) doesn't fit Button 1: it takes an axis.";
    assert_eq!(
        ed.check_insert("Axis curve (gentle center)", "s1"),
        sentence
    );
    assert_eq!(ed.check_insert("Axis curve (gentle center)", "s2"), "");
    assert_eq!(ed.check_insert("Axis curve (gentle center)", ""), "");
    let before = box_count(&env);
    assert_eq!(
        parsed(&ed.insert_item("Axis curve (gentle center)", None, "s1")),
        json!({"refused": sentence})
    );
    assert_eq!(ed.refusal(), sentence);
    assert_eq!(box_count(&env), before);
    assert_eq!(undo_label(&env), None);
}

/// 13 S176, S124 (D17, D18): a key names its item even when its name is shared; a shared name
/// is bad_args listing the keys; a name that names nothing is not_found, for the insert and for
/// the check.
#[test]
fn keys_names_and_names_that_match_nothing_or_several() {
    let env = fake();
    let world = world_with(vec![press(), press()]);
    let mut ed = insert_editor(&env, &world);
    let several = json!({
        "error": "2 items are called Short / long press: builtIn:0, builtIn:1.",
        "code": "bad_args",
    });
    assert_eq!(
        parsed(&ed.insert_item("Short / long press", None, "s1")),
        several
    );
    assert!(parsed(&ed.insert_item("builtIn:1", None, "s1"))["box"].is_string());
    let plain = parsed(&ed.insert_item("plain:map-to-keyboard", None, "s1"));
    let id = plain["box"].as_str().unwrap().to_owned();
    assert_eq!(
        on_model(&env, |m| m
            .document()
            .action(&id)
            .and_then(|a| a.attribute("type").map(str::to_owned))),
        Some("map-to-keyboard".to_owned())
    );
    let missing = "Nothing in the Action Library is called Nothing here.";
    assert_eq!(
        parsed(&ed.insert_item("Nothing here", None, "")),
        json!({"error": missing, "code": "not_found"})
    );
    assert_eq!(ed.check_insert("Nothing here", ""), missing);
}

/// S204, 13 S172 (D15): a Setup control onto a box connects its first binding (made when it has
/// none) as one step "Connect <control> to <box>"; one that doesn't fit is refused with S190's
/// sentence.
#[test]
fn from_setup_connects_a_control_and_refuses_one_that_doesnt_fit() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let tempo = parsed(&ed.insert_item("Short / long press", Some(Place { x: 700, y: 300 }), ""))
        ["box"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(on_model(&env, |m| FlowGraph::of(m.document())
        .starts_reaching(&tempo)
        .is_empty()));
    let refusal = "Tempo doesn't fit X Axis: it takes a button.";
    assert_eq!(ed.check_from_setup(STICK, "axis 1", &tempo), refusal);
    assert_eq!(
        parsed(&ed.from_setup(STICK, "axis 1", &tempo)),
        json!({"refused": refusal})
    );
    assert_eq!(ed.check_from_setup(STICK, "button 3", &tempo), "");
    assert_eq!(ed.from_setup(STICK, "button 3", &tempo), "");
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Connect Button 3 to Tempo")
    );
    let reached = on_model(&env, |m| {
        FlowGraph::of(m.document()).starts_reaching(&tempo)
    });
    assert_eq!(reached.len(), 1);
    assert_eq!(ed.undo(), "");
    assert!(on_model(&env, |m| FlowGraph::of(m.document())
        .starts_reaching(&tempo)
        .is_empty()));
}

/// S199, S147, 13 S172: while the profile is running the insert, its check and the Setup
/// connection are refused with "The profile is running.", and nothing changes.
#[test]
fn insert_and_from_setup_are_refused_while_running() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    set_running(&env, true);
    let running = json!({"refused": "The profile is running."});
    let before = box_count(&env);
    assert_eq!(
        parsed(&ed.insert_item("Short / long press", None, "s1")),
        running
    );
    assert_eq!(
        ed.check_insert("Short / long press", "s1"),
        "The profile is running."
    );
    assert_eq!(parsed(&ed.from_setup(STICK, "button 3", "t1")), running);
    assert_eq!(box_count(&env), before);
}

/// S196, S197 (D-Q12 a, D19): after an insert with Create cleared, the box that tests the
/// missing mode is marked red on the chart with the core's reason; once the mode is made the
/// mark goes.
#[test]
fn a_test_of_a_missing_mode_is_marked_red() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let id = parsed(&ed.insert_library_item("Toggle by mode", None, "s1", None, Some(false)))
        ["box"]
        .as_str()
        .unwrap()
        .to_owned();
    let mark = |ed: &FlowEditor| {
        parsed(&ed.chart_json())["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == id.as_str())
            .map(|b| b["mark"].clone())
            .unwrap()
    };
    assert_eq!(
        mark(&ed),
        json!({"kind": "error", "text": "The mode Landing isn't in this profile. Add it, or change the test."})
    );
    on_model(&env, |m| m.add_mode("Landing").unwrap());
    ed.refresh();
    assert_eq!(mark(&ed), Value::Null);
}

/// 16 S5 with S196, S197 (the merge guard, box/trial9-merge): a Condition that names a missing
/// mode, its settings whole, is not one of Health's unreadable boxes; its mark is the missing
/// mode's reason.
#[test]
fn a_missing_mode_is_its_own_reason_not_an_unreadable_box() {
    let env = fake();
    let world = world();
    let mut ed = insert_editor(&env, &world);
    let id = parsed(&ed.insert_library_item("Toggle by mode", None, "s1", None, Some(false)))
        ["box"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!unreadable(&env, &id), "a missing mode is not unreadable");
    assert_eq!(
        mark_of(&ed, &id),
        json!({"kind": "error", "text": "The mode Landing isn't in this profile. Add it, or change the test."})
    );
}

/// 16 S5 (the merge guard, box/trial9-merge): a box whose settings can't be read (a Condition
/// with no operator) is still one of Health's unreadable boxes and is marked with the
/// unreadable sentence, before any other reason (here its missing mode).
#[test]
fn a_truly_unreadable_box_is_still_marked_unreadable() {
    let env = fake();
    let world = world_with(vec![flow(
        "Toggle by mode, no operator",
        vec![mode_test_without_operator("b1", &["Default", "Landing"])],
        &[(1, "b1")],
    )]);
    let mut ed = insert_editor(&env, &world);
    let answer = parsed(&ed.insert_library_item(
        "Toggle by mode, no operator",
        None,
        "s1",
        None,
        Some(false),
    ));
    let id = answer["box"].as_str().expect("a box").to_owned();
    assert!(unreadable(&env, &id), "the box is unreadable");
    assert_eq!(
        mark_of(&ed, &id),
        json!({"kind": "error", "text": gremlin_core::health::boxes::UNREADABLE_WHY})
    );
}

/// G3, 16 S197, S198, 09 S200, D-Q2 a, D-Q10 a: a Logical Device input the flow names and the
/// profile lacks is made at once (in memory, the world's part), nothing asked, and it rides on
/// the one step "Insert <name>" as the FlowEditor page part: Undo hands the restore "made":
/// false, Redo "made": true, and a Redo's note shows. Fails on ff881a065: the insert answered
/// `asked` and nothing was made until the box's Insert.
#[test]
fn a_missing_input_goes_in_at_once_made_on_the_insert_step_as_its_page_part() {
    let env = fake();
    let world = world();
    world
        .missing_logical
        .lock()
        .unwrap()
        .push(("button".to_owned(), 3, "uid-3".to_owned()));
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    let answer = parsed(&ed.insert_item("Short / long press", None, "s1"));
    assert!(answer["box"].is_string(), "{answer}");
    assert_eq!(
        *world.made.lock().unwrap(),
        [MadeOutside {
            logical: vec![json!({"label": "Button 3", "uid": "uid-3"})],
            ..MadeOutside::default()
        }]
    );
    assert_eq!(box_count(&env), before + 3);
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Insert Short / long press")
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(box_count(&env), before);
    *world.note.lock().unwrap() =
        Some("Button 3 was taken, so the input came back as Button 4.".to_owned());
    assert_eq!(ed.redo(), "");
    assert_eq!(box_count(&env), before + 3);
    let restored = world.restored.lock().unwrap().clone();
    assert_eq!(restored.len(), 2, "{restored:?}");
    // The page part's general shape (D-OWNERS v2, OutsideState): each made item by its uid, not
    // there on Undo, as made on Redo.
    assert_eq!(restored[0]["logical"], json!({"uid-3": null}));
    assert_eq!(
        restored[1]["logical"],
        json!({"uid-3": {"label": "Button 3", "uid": "uid-3"}})
    );
    assert_eq!(
        ed.refusal(),
        "Button 3 was taken, so the input came back as Button 4."
    );
}

/// 16 S197, D-Q8 a: the API's `create` false makes nothing and the step has no page part; a
/// refusal of the world's maker makes no step and keeps nothing; a step refused after the maker
/// ran takes back what it made. Fails on ff881a065: the inserts without `create` answered
/// `asked` (the box opened) instead of the refusals.
#[test]
fn a_cleared_create_makes_nothing_and_a_refused_step_takes_back_what_was_made() {
    let env = fake();
    let world = world();
    world
        .missing_logical
        .lock()
        .unwrap()
        .push(("button".to_owned(), 3, "uid-3".to_owned()));
    let mut ed = insert_editor(&env, &world);
    let cleared = ed.insert_library_item("Short / long press", None, "s1", None, Some(false));
    assert!(parsed(&cleared)["box"].is_string(), "{cleared}");
    assert_eq!(*world.made.lock().unwrap(), [MadeOutside::default()]);
    assert_eq!(ed.undo(), "");
    assert!(world.restored.lock().unwrap().is_empty());

    *world.refuse.lock().unwrap() = Some("OSC's file couldn't be read.".to_owned());
    let before = box_count(&env);
    let label = undo_label(&env);
    assert_eq!(
        parsed(&ed.insert_item("Short / long press", None, "s1")),
        json!({"refused": "OSC's file couldn't be read."})
    );
    assert_eq!(ed.refusal(), "OSC's file couldn't be read.");
    assert_eq!(box_count(&env), before);
    assert_eq!(undo_label(&env), label);

    *world.refuse.lock().unwrap() = None;
    let running = Arc::clone(&env);
    *world.on_make.lock().unwrap() = Some(Box::new(move || set_running(&running, true)));
    assert_eq!(
        parsed(&ed.insert_item("Short / long press", None, "s1")),
        json!({"refused": "The profile is running."})
    );
    assert_eq!(box_count(&env), before);
    assert_eq!(
        *world.taken_back.lock().unwrap(),
        [MadeOutside {
            logical: vec![json!({"label": "Button 3", "uid": "uid-3"})],
            ..MadeOutside::default()
        }]
    );
}

/// G3, 16 S197, 09 S200: an OSC input and an OSC target the flow names and OSC's file lacks go in
/// at once with their Create selected (the plan's first choices: the input by its listed name,
/// the target by its id), and a target the flow can't bring asks nothing either; one Undo takes
/// the insert back. Fails on ff881a065: the insert answered `asked` and `make_outside` was never
/// handed a plan.
#[test]
fn missing_osc_items_go_in_at_once_with_their_create_selected() {
    let env = fake();
    let world = world();
    let row = |pairs: Value| match pairs {
        Value::Object(map) => map,
        _ => unreachable!(),
    };
    world
        .osc_missing
        .lock()
        .unwrap()
        .push(row(json!({"label": "Fader 1", "type": "axis", "id": 1})));
    world.osc_targets_new.lock().unwrap().push(row(
        json!({"id": "t9", "name": "Desk", "host": "127.0.0.1", "port": 9000}),
    ));
    world
        .osc_targets_lost
        .lock()
        .unwrap()
        .push("Lost".to_owned());
    let mut ed = insert_editor(&env, &world);
    let before = box_count(&env);
    let answer = parsed(&ed.insert_item("Short / long press", None, "s1"));
    assert_eq!(boxes_of(&answer).len(), 3, "{answer}");
    let handed = world.choices.lock().unwrap().clone();
    assert_eq!(handed.len(), 1, "{handed:?}");
    assert_eq!(handed[0].make_osc_inputs, ["Fader 1"]);
    assert_eq!(handed[0].make_osc_targets, ["t9"]);
    assert_eq!(ed.undo(), "");
    assert_eq!(box_count(&env), before);
}
