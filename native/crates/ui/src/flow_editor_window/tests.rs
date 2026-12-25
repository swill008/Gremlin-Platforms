// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's rules over a fake program side (no Qt). Every test fails on the
//! code before stage 1's wave 2: there was no Binding Flow Editor window and no module.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::event::InputType;
use gremlin_core::flow::{self, FlowGraph, Lane, Place};
use gremlin_core::modules::{Claim, Direction, GateSources, InputGate, Module};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::path_record::{
    BindingReason, ClaimStep, PathRecord, PathStep, Reason, TakenConnection,
};
use gremlin_core::wiring::{BindingId, ObserverId, Observers, RunObserver};
use serde_json::{json, Map, Value};

use super::*;
use crate::action_editor_backend::box_values::ValueFacts;
use crate::backends::flow_editor::{
    FlowEditorEnv, FlowRunState, LiveNews, LiveSink, SetupControl, SetupDevice, SetupSource, Stamp,
};
use crate::binding_pages::live_follow::FollowState;

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1 (Default) → Tempo: short → Key A, long → Key A (two boxes of one name); X Axis
/// (Default) → Response Curve; Button 2 (Combat, a child of Default) → Smart Toggle.
pub(super) const PROFILE: &str = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s1">
                <behavior>button</behavior>
                <connect id="c1" to="t1"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>axis</input-type>
            <mode>Default</mode>
            <input-id>1</input-id>
            <binding id="s2">
                <behavior>axis</behavior>
                <connect id="c2" to="rc1"/>
            </binding>
        </input>
        <input>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <input-type>button</input-type>
            <mode>Combat</mode>
            <input-id>2</input-id>
            <binding id="s3">
                <behavior>button</behavior>
                <connect id="c5" to="st1"/>
            </binding>
        </input>
    </inputs>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library>
        <action id="t1" type="tempo">
            <property type="float"><name>threshold</name><value>0.75</value></property>
            <property type="string"><name>activate-on</name><value>press</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
            <connect id="c3" point="short" to="k1"/>
            <connect id="c4" point="long" to="k2"/>
        </action>
        <action id="k1" type="map-to-keyboard">
            <input>
                <property type="int"><name>scan-code</name><value>30</value></property>
                <property type="bool"><name>is-extended</name><value>False</value></property>
            </input>
            <property type="string"><name>action-label</name><value>Key A</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
        </action>
        <action id="k2" type="map-to-keyboard">
            <input>
                <property type="int"><name>scan-code</name><value>30</value></property>
                <property type="bool"><name>is-extended</name><value>False</value></property>
            </input>
            <property type="string"><name>action-label</name><value>Key A</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
        </action>
        <action id="rc1" type="response-curve">
            <control-points>
                <property type="point2d"><name>point</name><value>-1.0,-1.0</value></property>
                <property type="point2d"><name>point</name><value>1.0,1.0</value></property>
            </control-points>
            <property type="string"><name>curve-type</name><value>CubicSpline</value></property>
            <property type="bool"><name>symmetric</name><value>True</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
        <action id="st1" type="smart-toggle">
            <property type="activation-mode"><name>activation-mode</name><value>both</value></property>
        </action>
    </library>
    <modes>
        <mode>Default</mode>
        <mode parent="Default">Combat</mode>
    </modes>
    <scripts/>
    <devices>
        <device>
            <device-id>11111111-1111-4111-8111-111111111111</device-id>
            <device-name>Stick</device-name>
        </device>
    </devices>
</profile>
"#;

/// A hub that delivers nothing (the rules are told notices directly).
struct QuietHub;

impl NoticeHub for QuietHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

/// The program side: one open profile, a Run that can be switched on, one device.
pub(super) struct Fake {
    model: Mutex<ProfileModel>,
    running: Arc<AtomicBool>,
    mode: Mutex<String>,
    source: SetupSource,
    announced: AtomicU32,
    panels: Mutex<Map<String, Value>>,
    observers: Observers,
    paused: AtomicBool,
    facts: Option<Arc<dyn UsageFacts + Send + Sync>>,
    /// The live view's clock (16 S107's quick tap): moved only by `step`.
    clock: VirtualClock,
    /// What the in-place editors read; a test sets the facts it needs.
    pub(super) value_facts: Mutex<ValueFacts>,
    /// Options "Input highlighting" (on, as the program's default).
    pub(super) highlighting: AtomicBool,
    /// Something holds input highlighting (Calibration, Listen).
    pub(super) held: AtomicBool,
    /// Options › Switch the Map to the Control You Move (on, as the program's default).
    pub(super) follow_switch: AtomicBool,
    /// The one owner of control names (LG19); a test that renames sets it.
    pub(super) names: Mutex<Option<Arc<crate::backends::hardware_layout::ControlNames>>>,
}

impl Fake {
    /// `f` over the open profile's model, as the program does with no editor window open.
    pub(super) fn with_model<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> T {
        f(&mut self.model.lock().unwrap())
    }

    /// The profile runs (or not).
    pub(super) fn set_running(&self, running: bool) {
        self.running.store(running, Ordering::SeqCst);
    }

    /// The live view's clock now, as the Run's thread stamps a record it makes.
    pub(super) fn stamp(&self) -> Stamp {
        Stamp::of(&self.clock)
    }

    /// Moves the live view's clock on.
    pub(super) fn step(&self, by: Duration) {
        self.clock.step(by);
    }
}

/// A Run observer that hears nothing (the rules are handed news directly).
struct Quiet(#[allow(dead_code, reason = "held as the window's sink")] LiveSink);

impl RunObserver for Quiet {}

impl FlowEditorEnv for Fake {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        f(&mut self.model.lock().unwrap());
        true
    }
    fn profile_file(&self) -> String {
        "Flight.xml".to_owned()
    }
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.facts.clone()
    }
    fn run_state(&self) -> FlowRunState {
        FlowRunState {
            running: self.running.load(Ordering::SeqCst),
            paused: self.paused.load(Ordering::SeqCst),
            mode: self.mode.lock().unwrap().clone(),
        }
    }
    fn follow_state(&self) -> FollowState {
        FollowState {
            input_highlighting: self.highlighting.load(Ordering::SeqCst),
            suspended: self.held.load(Ordering::SeqCst),
            runtime_active: self.running.load(Ordering::SeqCst),
        }
    }
    fn follow_switch(&self) -> bool {
        self.follow_switch.load(Ordering::SeqCst)
    }
    fn set_follow_switch(&self, on: bool) {
        self.follow_switch.store(on, Ordering::SeqCst);
    }
    fn setup_source(&self) -> SetupSource {
        self.source.clone()
    }
    fn panel_state(&self, id: &str) -> Map<String, Value> {
        self.panels
            .lock()
            .unwrap()
            .get(id)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    }
    fn set_panel_state(&self, id: &str, state: &Value) -> bool {
        self.panels
            .lock()
            .unwrap()
            .insert(id.to_owned(), state.clone());
        true
    }
    fn reset_panels(&self, ids: &[&str]) {
        self.panels
            .lock()
            .unwrap()
            .retain(|k, _| !ids.contains(&k.as_str()));
    }
    fn announce(&self) {
        self.announced.fetch_add(1, Ordering::SeqCst);
    }
    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::new(QuietHub)
    }
    fn watch(&self, sink: LiveSink) -> ObserverId {
        self.observers.add(Arc::new(Quiet(sink)))
    }
    fn unwatch(&self, id: ObserverId) {
        self.observers.remove(id);
    }
    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(self.clock.clone())
    }
    fn value_facts(&self) -> ValueFacts {
        self.value_facts.lock().unwrap().clone()
    }
    fn control_names(&self) -> Option<Arc<crate::backends::hardware_layout::ControlNames>> {
        self.names.lock().unwrap().clone()
    }
}

/// The address the tests give the control box dialog's model (no Qt object is made).
const CONTROL_MODEL: usize = 41;

/// The control box dialog's model tells the profile it holds edits, as `report_held` does.
fn hold_control_edits(env: &Fake, held: bool) {
    env.model
        .lock()
        .unwrap()
        .set_held_edits(CONTROL_MODEL as u64, held);
}

fn control(kind: InputType, index: u32, label: &str) -> SetupControl {
    SetupControl {
        input_type: kind,
        index,
        label: label.to_owned(),
    }
}

fn fake_with(controls: Vec<SetupControl>) -> Arc<Fake> {
    fake_on(PROFILE, controls, None)
}

/// The program side with `profile` open and these facts.
pub(super) fn fake_on(
    profile: &str,
    controls: Vec<SetupControl>,
    facts: Option<Arc<dyn UsageFacts + Send + Sync>>,
) -> Arc<Fake> {
    // The stick's input module claims exactly the controls it is given.
    let source = SetupSource {
        gate: gate_claiming(STICK, &controls),
        devices: vec![SetupDevice {
            guid: STICK.to_owned(),
            name: "Stick".to_owned(),
            plugged: true,
            controls,
        }],
        logical: Vec::new(),
        outputs: Vec::new(),
    };
    fake_from(profile, source, facts)
}

/// The input gate of one stick whose input module claims exactly `claimed` (03 S13).
pub(super) fn gate_claiming(guid: &str, claimed: &[SetupControl]) -> InputGate {
    let mut claim = Claim::default();
    for c in claimed {
        match c.input_type {
            InputType::JoystickAxis => claim.axes.insert(c.index),
            InputType::JoystickHat => claim.hats.insert(c.index),
            _ => claim.buttons.insert(c.index),
        };
    }
    let module = Module {
        slug: "stick".to_owned(),
        dir: PathBuf::new(),
        name: "Stick".to_owned(),
        bound_guid: guid.to_owned(),
        direction: Direction::Source,
        claim,
        calibration: BTreeMap::new(),
        folder_id: String::new(),
    };
    InputGate::build(&[module], &GateSources::default())
}

/// The program side with `profile` open, this Setup source and these facts.
pub(super) fn fake_from(
    profile: &str,
    source: SetupSource,
    facts: Option<Arc<dyn UsageFacts + Send + Sync>>,
) -> Arc<Fake> {
    crate::binding_pages::testkit::ensure_registry();
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::load(profile, None, &LoadContext::default()).expect("loads");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let lock = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || lock.load(Ordering::SeqCst))));
    Arc::new(Fake {
        model: Mutex::new(model),
        running,
        mode: Mutex::new(String::new()),
        source,
        announced: AtomicU32::new(0),
        panels: Mutex::new(Map::new()),
        value_facts: Mutex::default(),
        observers: Observers::new(),
        paused: AtomicBool::new(false),
        facts,
        clock: VirtualClock::new(UNIX_EPOCH + Duration::from_secs(1_000_000), Duration::ZERO),
        highlighting: AtomicBool::new(true),
        held: AtomicBool::new(false),
        follow_switch: AtomicBool::new(true),
        names: Mutex::default(),
    })
}

pub(super) fn fake() -> Arc<Fake> {
    fake_with(vec![
        control(InputType::JoystickAxis, 1, "X Axis"),
        control(InputType::JoystickButton, 1, "Button 1"),
        control(InputType::JoystickButton, 2, "Button 2"),
        control(InputType::JoystickButton, 3, "Button 3"),
    ])
}

pub(super) fn editor(env: &Arc<Fake>) -> FlowEditor {
    FlowEditor::new(Arc::clone(env) as Arc<dyn FlowEditorEnv>)
}

pub(super) fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

/// The fake profile starts or stops running (the insert tests switch it).
pub(super) fn set_running(env: &Fake, on: bool) {
    env.running.store(on, Ordering::SeqCst);
}

/// The lights of the control whose event came last, in the window's `lights_json` (each control
/// has its own, the newest last, D-16-LIGHTS-PER-CONTROL); `null` when nothing is lit.
pub(super) fn newest(ed: &FlowEditor) -> Value {
    parsed(&ed.lights_json())["controls"]
        .as_array()
        .and_then(|c| c.last())
        .cloned()
        .unwrap_or_default()
}

fn undo_label(env: &Fake) -> Option<String> {
    env.model.lock().unwrap().binding_undo_label()
}

/// 3.14's status bar texts (16 S57, S63, S66): the zoom, what is shown, the mode, the last
/// change, "Editing: …" while a dialog is open, the running note and Running / Stopped.
#[test]
fn status_texts_of_3_14() {
    let env = fake();
    let mut ed = editor(&env);
    let status = parsed(&ed.status_json());
    assert_eq!(status["view"], "View 100%");
    assert_eq!(
        status["shown"],
        "Showing: everything (1 device, 2 modes, 3 bindings)"
    );
    assert_eq!(status["mode"], "Mode Default");
    assert_eq!(status["last"], "");
    assert_eq!(status["run_word"], "Stopped");
    assert!(status.get("running_note").is_none());

    assert_eq!(super::tests_leaders::draw(&mut ed, "t1", "short", "k2"), "");
    let status = parsed(&ed.status_json());
    assert_eq!(
        status["last"],
        "Last change: Draw leader Tempo › short → Key A"
    );
    assert_eq!(ed.undo_text(), "Undo Draw leader Tempo › short → Key A");

    ed.set_zoom(250);
    assert_eq!(parsed(&ed.status_json())["view"], "View 250%");
    ed.set_zoom(9000);
    assert_eq!(ed.zoom_percent(), 400);

    assert_eq!(ed.show_control(STICK, "button 1", ""), "");
    assert_eq!(
        parsed(&ed.status_json())["shown"],
        "Showing: Stick · Button 1"
    );
    // 93 a: a device row opens its device view (a click only selects, 92 a).
    assert_eq!(ed.open_view(&format!("{STICK}/"), (0, 0)), "");
    assert_eq!(
        parsed(&ed.status_json())["shown"],
        "Showing: Stick (3 controls)"
    );

    ed.edit_box("k1");
    assert_eq!(
        parsed(&ed.status_json())["editing"],
        "Editing: Key A (OK is one Undo step)"
    );
    ed.box_cancel(ed_draft(&ed));

    env.running.store(true, Ordering::SeqCst);
    *env.mode.lock().unwrap() = "Combat".to_owned();
    let status = parsed(&ed.status_json());
    assert_eq!(status["run_word"], "Running");
    assert_eq!(status["running_note"], "The profile is running.");
    assert_eq!(status["mode"], "Mode Combat");
    assert_eq!(ed.title(), "Binding Flow Editor - Flight.xml");
}

fn ed_draft(ed: &FlowEditor) -> u64 {
    match ed.dialog() {
        Some(Dialog::Box { draft, .. }) => draft.number(),
        _ => 0,
    }
}

/// 16 S159, S160: Fits follows the shown control; a click switches it off and it stays off
/// while other controls are picked, until the second click.
#[test]
fn fits_follows_the_shown_control_and_the_toggle_holds_across_picks() {
    let env = fake();
    let mut ed = editor(&env);
    let library = parsed(&ed.library_json());
    assert_eq!(
        library["fits"],
        json!({"text": "Fits: any control", "on": false})
    );

    ed.show_control(STICK, "axis 1", "");
    let library = parsed(&ed.library_json());
    assert_eq!(library["fits"]["text"], "Fits: X Axis (an axis)");
    assert_eq!(library["fits"]["on"], true);
    let rows = library["groups"][0]["rows"].as_array().unwrap().clone();
    assert!(!rows.is_empty());
    for row in &rows {
        let tag = row["tag"].as_str().unwrap();
        assert!(
            gremlin_core::action_registry::accepts(tag, InputType::JoystickAxis),
            "{tag}"
        );
    }
    assert_eq!(
        library["groups"][0]["title"],
        format!("Plain actions ({})", rows.len())
    );

    ed.fits_toggle();
    assert_eq!(
        parsed(&ed.library_json())["fits"]["text"],
        "Fits: any control"
    );
    ed.show_control(STICK, "button 1", "");
    assert_eq!(
        parsed(&ed.library_json())["fits"]["text"],
        "Fits: any control"
    );
    ed.fits_toggle();
    assert_eq!(
        parsed(&ed.library_json())["fits"]["text"],
        "Fits: Button 1 (a button)"
    );
}

/// 16 S156: Plain actions lists its rows under the kind headings in the Add Action Menu's order
/// (Map to, Axis and Hat, Logic and Timing, Other), with Fits on or off.
#[test]
fn plain_actions_rows_come_under_their_headings_with_or_without_fits() {
    use crate::action_editors::offered::HEADING_ORDER;
    let env = fake();
    let mut ed = editor(&env);
    let order_of = |library: &Value| -> Vec<String> {
        library["groups"][0]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["heading"].as_str().unwrap().to_owned())
            .collect()
    };
    let titles: Vec<&str> = HEADING_ORDER.iter().map(|h| h.title()).collect();
    for fits_on in [false, true] {
        if fits_on {
            ed.show_control(STICK, "button 1", "");
        }
        let library = parsed(&ed.library_json());
        let headings = order_of(&library);
        assert!(!headings.is_empty());
        // Every row has a heading, and the headings never go back: each heading's rows are together.
        let mut seen: Vec<&str> = Vec::new();
        for h in &headings {
            assert!(titles.contains(&h.as_str()), "{h}");
            if seen.last() != Some(&h.as_str()) {
                assert!(!seen.contains(&h.as_str()), "{h} is split: {headings:?}");
                seen.push(h);
            }
        }
        let positions: Vec<usize> = seen
            .iter()
            .map(|h| titles.iter().position(|t| t == h).unwrap())
            .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{seen:?}");
    }
}

/// 16 S153 (Plain actions, stage 1): Find matches a row's shown name or its one-line "what it
/// does", in any case. A pin, not a fix: it passes on 29b0aca2b. Checkpoint C's dry run (F2)
/// expected "repeat" to find Wait and Macro, but no kind's line has that word (S153's
/// "repeat" example is a built-in flow, stage 2); a word only in Wait's line finds Wait alone.
#[test]
fn find_matches_the_name_or_the_one_line_what_it_does() {
    let env = fake();
    let mut ed = editor(&env);
    let names = |ed: &FlowEditor| -> Vec<String> {
        parsed(&ed.library_json())["groups"][0]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let all = names(&ed).len();
    assert!(all > 2);
    // Wait's line: "Waits, then continues, once or several times."
    ed.library_filter("SEVERAL");
    assert_eq!(names(&ed), ["Wait"]);
    // Macro's line: "Plays a recorded sequence of key presses, button presses and pauses."
    ed.library_filter("sequence");
    assert_eq!(names(&ed), ["Macro"]);
    // A name word still finds its row.
    ed.library_filter("macro");
    assert_eq!(names(&ed), ["Macro"]);
    let library = parsed(&ed.library_json());
    assert_eq!(library["groups"][0]["title"], "Plain actions (1)");
    ed.library_filter("repeat");
    assert!(names(&ed).is_empty());
    ed.library_filter("");
    assert_eq!(names(&ed).len(), all);
}

/// 16 S80 (R3): a refused connection is not made, sets `refusal` and makes no step;
/// `check_connection` gives the same sentence and sets nothing.
#[test]
fn a_refusing_call_sets_refusal_and_check_connection_does_not() {
    let env = fake();
    let mut ed = editor(&env);
    let checked = ed.check_connection("s1", "", "rc1");
    assert!(checked.starts_with("Not connected:"), "{checked}");
    assert_eq!(ed.refusal(), "");
    let before = undo_label(&env);
    let announced = env.announced.load(Ordering::SeqCst);
    let said = super::tests_leaders::draw(&mut ed, "s1", "out", "rc1");
    assert_eq!(said, checked);
    assert_eq!(ed.refusal(), said);
    assert_eq!(undo_label(&env), before, "no step");
    assert_eq!(env.announced.load(Ordering::SeqCst), announced);
    // A point that must be named (13 S172): a free input end with no point to fit.
    let free = json!({"from_box": "t1", "to_x": 900, "to_y": 40}).to_string();
    assert_eq!(ed.draw_leader(&free), "Name the point: short, long.");
    // A good one is one step, and clears the refusal.
    assert_eq!(super::tests_leaders::draw(&mut ed, "t1", "long", "k1"), "");
    assert_eq!(ed.refusal(), "");
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Draw leader Tempo › long → Key A")
    );
    assert!(env.announced.load(Ordering::SeqCst) > announced, "R6");
}

/// 16 S84, S93: Undo is greyed while a settings dialog is open, and while the profile is
/// running unless the newest step is a move.
#[test]
fn undo_is_greyed_while_settings_are_open_and_while_running_unless_newest_is_a_move() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(super::tests_leaders::draw(&mut ed, "t1", "long", "k1"), "");
    assert!(ed.can_undo());
    let opened = parsed(&ed.edit_box("k1"));
    let form = gremlin_core::action_registry::get("map-to-keyboard").map(|d| d.form);
    assert_eq!(opened["form"], json!(form.unwrap()));
    assert!(ed.settings_open());
    assert!(!ed.can_undo(), "settings open");
    assert_eq!(ed.box_cancel(ed_draft(&ed)), "");
    assert!(ed.can_undo());

    env.running.store(true, Ordering::SeqCst);
    assert!(!ed.can_undo(), "the newest step is wiring");
    assert_eq!(
        super::tests_leaders::draw(&mut ed, "t1", "short", "k2"),
        "The profile is running."
    );
    env.running.store(false, Ordering::SeqCst);

    let place = ed.saved_now("k1").unwrap();
    assert_eq!(ed.move_box("k1", place.x + 40, place.y), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move Key A"));
    env.running.store(true, Ordering::SeqCst);
    assert!(ed.can_undo(), "a move undoes while running");
    assert_eq!(ed.undo(), "");
    assert!(!ed.can_undo(), "the wiring step under it waits");
}

/// 13 S170 (2.1 `box_named`): a label two boxes share is `bad_args` naming their ids; an
/// unknown one is `not_found`; one box by its label or its id answers its id.
#[test]
fn a_shared_label_is_bad_args_naming_the_ids() {
    let env = fake();
    let ed = editor(&env);
    assert_eq!(
        parsed(&ed.box_named("Key A")),
        json!({"error": "2 boxes are named Key A: k1, k2.", "code": "bad_args"})
    );
    assert_eq!(
        parsed(&ed.box_named("Nothing")),
        json!({"error": "No box is named Nothing.", "code": "not_found"})
    );
    assert_eq!(parsed(&ed.box_named("Tempo")), json!({"box": "t1"}));
    assert_eq!(parsed(&ed.box_named("k2")), json!({"box": "k2"}));
    assert_eq!(parsed(&ed.box_named("s1")), json!({"box": "s1"}));
}

/// 13 S171, 16 S96 (2.1 `move_box`, USER 16 a): moving a selected box moves the rest of the
/// selection by the same offset, in saved units (points on the world plane), as one step; an
/// unselected box moves alone.
#[test]
fn moving_a_selected_box_moves_the_selection_as_one_step() {
    let env = fake();
    let mut ed = editor(&env);
    let saved = |ed: &FlowEditor, id: &str| ed.saved_now(id).unwrap();
    let (k1, k2, t1) = (saved(&ed, "k1"), saved(&ed, "k2"), saved(&ed, "t1"));
    ed.select_box("k1", false);
    ed.select_box("k2", true);
    assert_eq!(ed.move_box("k1", k1.x + 30, k1.y + 8), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move 2 boxes"));
    let model = env.model.lock().unwrap();
    let place = |id: &str| flow::place_of(model.document().action(id).unwrap());
    assert_eq!(
        place("k1"),
        Some(gremlin_core::flow::Place {
            x: k1.x + 30,
            y: k1.y + 8
        })
    );
    assert_eq!(
        place("k2"),
        Some(gremlin_core::flow::Place {
            x: k2.x + 30,
            y: k2.y + 8
        })
    );
    assert_eq!(place("t1"), None, "not selected, not moved");
    drop(model);
    // The chart draws a box at its saved place (D-16-WORLD-CANVAS).
    let chart = parsed(&ed.chart_json());
    let k1_json = chart["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == "k1")
        .unwrap()
        .clone();
    assert_eq!(k1_json["place"], json!({"x": k1.x + 30, "y": k1.y + 8}));
    // An unselected box moves alone, one step of its own.
    assert_eq!(ed.move_box("t1", t1.x, t1.y + 80), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move Tempo"));
    assert_eq!(ed.undo(), "");
    assert_eq!(ed.undo(), "");
    let model = env.model.lock().unwrap();
    assert_eq!(flow::place_of(model.document().action("k1").unwrap()), None);
}

/// 05 S29, S30 (B-15): a renamed mode keeps the dialog open, told again with its draft and
/// its new title; another profile loaded under it closes it with no sentence.
#[test]
fn a_renamed_mode_keeps_the_dialog_and_retitles_it() {
    let env = fake();
    let mut ed = editor(&env);
    let opened = parsed(&ed.edit_box("st1"));
    ed.take_out();
    ed.on_notice(&Notice::ModeRenamed {
        old: "Combat".to_owned(),
        new: "Dogfight".to_owned(),
    });
    assert!(ed.settings_open());
    let told: Vec<Out> = ed.take_out();
    let Some(Out::OpenSettings(again)) = told.first() else {
        panic!("{told:?}");
    };
    let again = parsed(again);
    assert_eq!(again["draft"], opened["draft"]);
    assert_eq!(again["mode"], "Dogfight");
    assert_eq!(
        again["title"],
        "Smart Toggle · Stick · Button 2 · Mode Dogfight"
    );

    let other = ProfileModel::load(PROFILE, None, &LoadContext::default()).unwrap();
    *env.model.lock().unwrap() = other;
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert!(!ed.settings_open());
    assert_eq!(ed.refusal(), "");
    assert!(ed.take_out().contains(&Out::CloseSettings));
}

/// 05 S62: a box that connections from two bindings reach shows "Shared with …" naming the
/// other control in its settings dialog's answer; a box one binding reaches has none. On the
/// old code the answer had no `shared_with`.
#[test]
fn a_box_two_bindings_reach_says_shared_with_the_other() {
    let env = fake();
    let mut ed = editor(&env);
    let alone = parsed(&ed.edit_box("st1"));
    assert_eq!(alone["shared_with"], "");
    assert_eq!(ed.box_cancel(alone["draft"].as_u64().unwrap()), "");
    assert_eq!(super::tests_leaders::draw(&mut ed, "s1", "", "st1"), "");
    let opened = parsed(&ed.edit_box("st1"));
    assert_eq!(
        opened["shared_with"],
        "Shared with Stick Button 2 (Combat). OK changes it for every input that uses it."
    );
}

/// 16 S21: Move Earlier on the first connection of a point and Move Later on the last say
/// why and make no Undo step; a middle one moves. On the old code both answered "" and an
/// Undo step was made.
#[test]
fn a_first_or_last_connection_says_why_and_makes_no_undo_step() {
    let env = fake();
    let mut ed = editor(&env);
    // Button 1's start now has two connections on its one point: c1 (to Tempo), then the new one.
    assert_eq!(super::tests_leaders::draw(&mut ed, "s1", "", "st1"), "");
    assert_eq!(
        ed.connection_move_reason("c1", true),
        "It is already the first connection."
    );
    assert_eq!(ed.connection_move_reason("c1", false), "");
    assert_eq!(ed.connection_move_reason("nope", true), "");
    let before = undo_label(&env);
    assert_eq!(ed.move_earlier("c1"), "It is already the first connection.");
    assert_eq!(
        undo_label(&env),
        before,
        "no Undo step for a move that moves nothing"
    );
    assert_eq!(ed.move_later("c1"), "");
    assert_ne!(undo_label(&env), before);
    assert_eq!(
        ed.connection_move_reason("c1", false),
        "It is already the last connection."
    );
}

/// 16 S21 (changed 2026-12-24, Move Earlier/Later at the ends a): a control box's Move Earlier
/// on the control's first binding in its mode and Move Later on its last are refused with "It
/// is already the first binding." / "It is already the last binding." and make no Undo step; a
/// move that can be made is. Fails on the old code: both answered "" (ran: true, no change).
#[test]
fn a_first_or_last_binding_is_refused_with_its_reason_and_no_undo_step() {
    let env = fake();
    let mut ed = editor(&env);
    // Button 1 (Default) gets a second binding: s1 first, the new one last.
    let made = parsed(&ed.add_binding(STICK, "button 1", "Default", "", ""));
    let second = made["binding"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    let before = undo_label(&env);
    assert_eq!(
        ed.move_binding("s1", true),
        "It is already the first binding."
    );
    assert_eq!(
        ed.move_binding(&second, false),
        "It is already the last binding."
    );
    assert_eq!(
        undo_label(&env),
        before,
        "no Undo step for a move that moves nothing"
    );
    assert_eq!(ed.move_binding("s1", false), "");
    assert_ne!(undo_label(&env), before);
    assert_eq!(
        ed.move_binding("s1", false),
        "It is already the last binding."
    );
}

/// 16 S21: the reason the menu and `flowEditor.binding.moveEarlier/Later` grey the items with,
/// counted among the control's bindings in its mode; "" where the move can be made and for an
/// unknown start. A control with one binding is both first and last.
#[test]
fn the_binding_move_reason_names_the_first_and_the_last() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(
        ed.binding_move_reason("s1", true),
        "It is already the first binding."
    );
    assert_eq!(
        ed.binding_move_reason("s1", false),
        "It is already the last binding."
    );
    let made = parsed(&ed.add_binding(STICK, "button 1", "Default", "", ""));
    let second = made["binding"].as_str().unwrap().to_owned();
    assert_eq!(ed.binding_move_reason("s1", false), "");
    assert_eq!(ed.binding_move_reason(&second, true), "");
    assert_eq!(
        ed.binding_move_reason(&second, false),
        "It is already the last binding."
    );
    assert_eq!(ed.binding_move_reason("nope", true), "");
}

/// 2.1: every panel id the editor keeps is one of `options::FLOW_PANELS`, so the Device
/// Mapping Editor's Reset Panels keeps it; the editor's own Reset Panels puts back its two
/// panels and leaves the Keyboard Shortcuts pin.
#[test]
fn the_editors_panel_ids_are_the_flow_panels() {
    for (_, id) in PANELS {
        assert!(FLOW_PANELS.contains(&id), "{id}");
    }
    let env = fake();
    let mut ed = editor(&env);
    for panel in ["setup", "library", "shortcuts"] {
        assert_eq!(ed.set_panel_state(panel, r#"{"width": 333}"#), "");
    }
    ed.reset_panels();
    assert_eq!(ed.panel_state("setup"), "{}");
    assert_eq!(ed.panel_state("library"), "{}");
    assert_eq!(parsed(&ed.panel_state("shortcuts")), json!({"width": 333}));
}

/// R4, 04 S14 (D-16-NO-BANDS, answer 13 a; new test 3): a Plain action dropped on empty canvas
/// belongs to the status bar's mode (here Default: no Run, the first mode) and to no binding
/// until it is connected, even dropped on the row of Combat's Button 2; its saved place is the
/// point it was dropped at (D-16-WORLD-CANVAS). Fails on d30865f7a: it went in the band under
/// the point, Combat, with Button 2's binding.
#[test]
fn a_box_dropped_on_empty_canvas_is_in_the_current_mode_with_no_binding() {
    let env = fake();
    let mut ed = editor(&env);
    let band_top = ed.with_chart(|c| c.laid.places["s3"].y).unwrap();
    let made = parsed(&ed.insert_item(
        "Map to Keyboard",
        Some(Place {
            x: 700,
            y: band_top + 10,
        }),
        "",
    ));
    let id = made["box"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    let model = env.model.lock().unwrap();
    let action = model.document().action(&id).unwrap();
    assert_eq!(
        flow::lane_of(action),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: None
        })
    );
    assert_eq!(
        flow::place_of(action),
        Some(flow::Place {
            x: 700,
            y: band_top + 10
        })
    );
    assert_eq!(
        model.binding_undo_label().as_deref(),
        Some("Insert Map to Keyboard")
    );
    drop(model);

    // While the profile is running nothing is inserted (16 S199).
    env.running.store(true, Ordering::SeqCst);
    assert_eq!(
        parsed(&ed.insert_item("Map to Keyboard", Some(Place { x: 700, y: 20 }), "")),
        json!({"refused": "The profile is running."})
    );
    // An item that doesn't fit (16 S190).
    env.running.store(false, Ordering::SeqCst);
    assert_eq!(
        ed.check_insert("Response Curve", "s1"),
        "Response Curve doesn't fit Button 1: it takes an axis."
    );
    assert_eq!(ed.check_insert("Map to Keyboard", "s1"), "");
}

/// 13 S174 (D-16-NO-BANDS: "a point is any world point"): `flowEditor.box.add {x, y}` at a given
/// point, left of the origin or above it too, makes the box there, in the status bar's mode and in
/// no binding, connected to nothing; no point (None) still lays the box out after the shown
/// control's first binding. Replaces the refusal "That point isn't on the chart." (no such point
/// now). Fails on d30865f7a: the two points were refused.
#[test]
fn a_box_added_at_any_world_point_is_placed_there() {
    let env = fake();
    let mut ed = editor(&env);
    ed.show_control(STICK, "button 1", "");
    for (x, y) in [(-40, 100), (200, -10)] {
        let made = parsed(&ed.add_box("map-to-keyboard", Some(Place { x, y }), ""));
        let id = made["box"]
            .as_str()
            .unwrap_or_else(|| panic!("({x}, {y}): {made}"));
        let model = env.model.lock().unwrap();
        let action = model.document().action(id).unwrap();
        assert_eq!(flow::place_of(action), Some(flow::Place { x, y }));
        assert_eq!(
            flow::lane_of(action),
            Some(Lane {
                mode: "Default".to_owned(),
                binding: None
            })
        );
        assert!(FlowGraph::of(model.document()).ins(id).is_empty());
    }
    // No point: laid out after the shown control's first binding (wave 2 question 12 a).
    let made = parsed(&ed.add_box("map-to-keyboard", None, ""));
    let id = made["box"].as_str().unwrap_or_else(|| panic!("{made}"));
    let model = env.model.lock().unwrap();
    let ins = FlowGraph::of(model.document()).ins(id).to_vec();
    assert_eq!(ins.len(), 1);
    assert_eq!(ins[0].from, "s1");
}

fn record(raw: f64, step_box: &str, runs: u32) -> PathRecord {
    PathRecord {
        device: STICK.to_owned(),
        device_name: "Stick".to_owned(),
        control: "button 1".to_owned(),
        raw,
        claim: ClaimStep::Free,
        mode: "Default".to_owned(),
        bindings: vec![BindingReason {
            binding: BindingId {
                device: STICK.to_owned(),
                control: "button 1".to_owned(),
                mode: "Default".to_owned(),
                n: 1,
            },
            ran: true,
            why: Reason::Ran,
        }],
        steps: vec![PathStep {
            binding: 1,
            box_id: step_box.to_owned(),
            kind: "tempo".to_owned(),
            name: "Tempo".to_owned(),
            came_in_on: Some("c1".to_owned()),
            took: vec![TakenConnection {
                connection: "c3".to_owned(),
                point: "short".to_owned(),
            }],
            stop: None,
            value_in: None,
            value_out: None,
            runs,
            us: 20,
        }],
        round: None,
        actions: vec!["Tempo".to_owned()],
        outputs: Vec::new(),
        steps_us: vec![("Tempo".to_owned(), 20)],
    }
}

/// 16 S107, S108, S111-S113: a control's newest record replaces its lights (a release too,
/// half a second or more after its press: the quick tap is `lights::tests`); a box run three
/// times says "×3"; a lit connection's tip names its step and time; a stop clears the lights,
/// and nothing lights while the profile is stopped.
#[test]
fn lights_keep_only_the_newest_record() {
    let env = fake();
    let mut ed = editor(&env);
    ed.live(LiveNews::Path(record(1.0, "t1", 1)), env.stamp());
    assert_eq!(ed.lights_json(), "{}", "not running: no lights (16 S113)");

    env.running.store(true, Ordering::SeqCst);
    ed.live(LiveNews::Path(record(1.0, "t1", 3)), env.stamp());
    let lights = newest(&ed);
    assert_eq!(lights["event"], "press");
    assert_eq!(lights["boxes"][0], json!({"id": "s1"}));
    assert_eq!(lights["boxes"][1]["count"], "×3");
    assert_eq!(
        lights["connections"][0]["tip"],
        "Button 1 → Tempo · 0.02 ms"
    );
    assert_eq!(
        lights["status"],
        "Last press: Button 1 in 0.02 ms end to end"
    );

    // 16 S112: the whole input's measured time, to three decimals under 0.01 ms (where it went,
    // named by the row chips' owner: `lights::tests`).
    let mut quick = record(1.0, "t1", 1);
    quick.steps_us = vec![("Tempo".to_owned(), 20), ("total".to_owned(), 4)];
    ed.live(LiveNews::Path(quick), env.stamp());
    assert_eq!(
        newest(&ed)["status"],
        "Last press: Button 1 in 0.004 ms end to end"
    );

    env.step(Duration::from_millis(600));
    ed.live(LiveNews::Path(record(0.0, "t1", 1)), env.stamp());
    let lights = newest(&ed);
    assert_eq!(lights["event"], "release");
    assert!(lights["boxes"][1].get("count").is_none(), "only the newest");
    assert_eq!(
        parsed(&ed.lights_json())["controls"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "one control, one set of lights"
    );
    assert_eq!(
        parsed(&ed.status_json())["last"],
        "Last release: Button 1 in 0.02 ms end to end"
    );

    ed.live(LiveNews::Stopped, env.stamp());
    assert_eq!(ed.lights_json(), "{}");
    assert!(ed.take_out().contains(&Out::Lights));
}

/// View › Fade Highlights (16 S107, D-16-LIGHTS-PER-CONTROL; the user, 2026-12-24: "lets make an
/// option at the top row for fading highlights. I want to disable that 2 second fade."): on when
/// the window opens, switched off and on by its rule; QML reads it to fade each control's lights
/// or keep them until its next event. Fails on c06d2e475: there was no such setting.
#[test]
fn fade_highlights_is_on_at_first_and_can_be_switched_off() {
    let env = fake();
    let mut ed = editor(&env);
    assert!(ed.fade_highlights());
    assert_eq!(ed.set_fade_highlights(false), "");
    assert!(!ed.fade_highlights());
    assert_eq!(ed.set_fade_highlights(true), "");
    assert!(ed.fade_highlights());
}

/// 16 S105, S112 (D-16-AXIS-ONE-RULE): the editor's axis decision is the program's one
/// `Significance` (the rule Listen and the Device Bindings page use), not a rule of its own.
/// Fails on the old code: there was no `axis_significant`; the editor counted an axis by
/// a percentage of its own.
#[test]
fn the_editors_axis_decision_is_the_programs_significance() {
    use crate::input_listener::significance;
    use gremlin_core::event::{Event, InputId, InputType, InputValue};
    let env = fake();
    let ed = editor(&env);
    let device = "{AXIS-ONE-RULE-0000-0000-0000-000000000001}";
    let same = |v: f64| {
        let e = Event::new(
            InputType::JoystickAxis,
            InputId::Index(2),
            device,
            InputValue::Axis(v),
        );
        significance::program().should_process(&e, std::time::Duration::from_secs(1))
    };
    // First value seen: only starts the record.
    assert!(!ed.axis_significant(device, 2, 0.0));
    // A small wobble does not count.
    assert!(!ed.axis_significant(device, 2, 0.1));
    // More than a third of its travel does.
    assert!(ed.axis_significant(device, 2, 0.6));
    // The editor and any other user share one record: the 0.6 is now the last seen value,
    // so the same reading asked another way is not a new move.
    assert!(!same(0.6));
    // A negative index is no axis.
    assert!(!ed.axis_significant(device, -1, 1.0));
}

/// 04 S46, 05 S29 (B-22): deleting the mode of the open dialog closes it, discards its draft
/// and says so.
#[test]
fn a_deleted_mode_closes_its_settings_dialog() {
    let env = fake();
    let mut ed = editor(&env);
    let opened = parsed(&ed.edit_box("st1"));
    assert_eq!(opened["mode"], "Combat");
    assert_eq!(
        opened["title"],
        "Smart Toggle · Stick · Button 2 · Mode Combat"
    );
    ed.take_out();
    ed.on_notice(&Notice::ModeDeleted("Combat".to_owned()));
    assert!(!ed.settings_open());
    assert_eq!(
        ed.refusal(),
        "The mode Combat was deleted, so its action editor closed."
    );
    assert!(ed.take_out().contains(&Out::CloseSettings));
    assert!(!env.model.lock().unwrap().settings_have_edits());
    assert!(
        ed.can_undo() || undo_label(&env).is_none(),
        "settings no longer open"
    );
}

/// 13 S124, S162: a shown name two controls share is `bad_args` naming them; an unknown one
/// is `not_found`; a name any case finds its control.
#[test]
fn show_control_names_a_shared_name_as_bad_args() {
    let env = fake_with(vec![
        control(InputType::JoystickButton, 1, "Trigger"),
        control(InputType::JoystickButton, 2, "Trigger"),
        control(InputType::JoystickAxis, 1, "X Axis"),
    ]);
    let mut ed = editor(&env);
    assert_eq!(
        parsed(&ed.show_control(STICK, "trigger", "")),
        json!({"error": "2 controls on Stick are called trigger: button 1, button 2.", "code": "bad_args"})
    );
    assert_eq!(
        parsed(&ed.show_control(STICK, "button 9", "")),
        json!({"error": "No control button 9 on Stick.", "code": "not_found"})
    );
    assert_eq!(ed.show_control(STICK, "x axis", "Default"), "");
    assert_eq!(
        *ed.view(),
        View::Control {
            device: STICK.to_owned(),
            control: "axis 1".to_owned()
        }
    );
}

/// 16 S63, USER 6 a): a picked control with no binding is drawn pending; `add_binding` with
/// `kind` makes the binding and its box as one step.
#[test]
fn a_new_binding_and_its_box_are_one_step() {
    let env = fake();
    let mut ed = editor(&env);
    ed.show_control(STICK, "button 3", "Default");
    let chart = parsed(&ed.chart_json());
    let pending: Vec<&Value> = chart["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["pending"] == true)
        .collect();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["control"]["control"], "button 3");

    let made = parsed(&ed.add_binding(STICK, "button 3", "Default", "", "macro"));
    let start = made["binding"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    assert_eq!(undo_label(&env).as_deref(), Some("Insert Macro"));
    let model = env.model.lock().unwrap();
    let graph = FlowGraph::of(model.document());
    assert_eq!(graph.outs(&start).len(), 1);
    drop(model);
    assert_eq!(ed.undo(), "");
    let model = env.model.lock().unwrap();
    assert!(FlowGraph::of(model.document())
        .starts()
        .iter()
        .all(|s| s.start != start));
}

/// USER 1 a): the control box dialog's held edits are written at OK as one step "Edit
/// <control>"; Undo is greyed while it is open; Cancel writes nothing.
#[test]
fn the_control_box_dialog_writes_its_edits_at_ok() {
    let env = fake();
    let mut ed = editor(&env);
    let opened = parsed(&ed.edit_box("s1"));
    assert_eq!(opened["form"], CONTROL_FORM);
    assert_eq!(opened["draft"], 0);
    assert!(ed.take_out().contains(&Out::MakeControlModel));
    assert!(!ed.can_undo());
    ed.set_control_model(CONTROL_MODEL);
    hold_control_edits(&env, true);
    assert!(ed.settings_have_edits());
    let edits = ControlEdits {
        note: Some("Fire".to_owned()),
        ..ControlEdits::default()
    };
    assert_eq!(ed.box_ok_control(edits), "");
    assert!(!ed.settings_open());
    assert!(
        !env.model.lock().unwrap().settings_have_edits(),
        "the dialog's held edits go with it"
    );
    assert_eq!(undo_label(&env).as_deref(), Some("Edit Button 1"));
    let model = env.model.lock().unwrap();
    let note = model
        .document()
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .find(|b| b.id == "s1")
        .map(|b| b.note.clone());
    assert_eq!(note.as_deref(), Some("Fire"));
}

/// 16 S69, S74, S46: lanes in Manage Modes' order with their titles; the child's lane shows
/// the inherited chip; boxes carry their names and points; a point with one connection shows
/// no number.
#[test]
fn the_chart_names_modes_boxes_and_points() {
    let env = fake();
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    assert_eq!(chart["layout"]["box"], json!({"w": 160, "h": 56}));
    assert_eq!(chart["layout"]["zoom"], json!({"min": 10, "max": 400}));
    // D-16-NO-BANDS: no band titles; each control box has its mode's tag.
    assert_eq!(chart["modes"][0]["mode"], "Default");
    assert_eq!(chart["modes"][1]["mode"], "Combat");
    assert!(chart["modes"][0].get("title").is_none(), "{chart}");
    assert_eq!(chart["bindings"][0]["tag"], "Default");
    assert_eq!(chart["bindings"][2]["tag"], "Combat");
    assert_eq!(
        chart["modes"][1]["inherited"]["text"],
        "Button 1, X Axis · inherited from Default"
    );
    // The user, question 43 a: "they run <parent>'s paths" ("above" dropped, D-16-NO-BANDS).
    assert_eq!(
        chart["modes"][1]["inherited"]["sub"],
        "they run Default's paths"
    );
    let tempo = chart["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == "t1")
        .unwrap()
        .clone();
    assert_eq!(tempo["name"], "Tempo");
    // 16 S67: the settings line is the settings, never the box's name again.
    assert_eq!(box_lines::joined_text(&tempo), "750 ms · press");
    assert_eq!(
        tempo["points"],
        json!([
            {"name": "short", "label": "short", "number_shown": false},
            {"name": "long", "label": "long", "number_shown": false}
        ])
    );
}

/// USER 1 a), REV-W2-EDBACK should-fix 3 (the lead's (c)): held edits are the open profile's
/// (`ProfileModel::set_held_edits`), never a process-wide list: one editor's held edits never
/// show in another profile's editor.
#[test]
fn two_editors_never_see_each_others_held_edits() {
    let (first_env, second_env) = (fake(), fake());
    let mut first = editor(&first_env);
    let second = editor(&second_env);
    first.edit_box("s1");
    first.set_control_model(CONTROL_MODEL);
    hold_control_edits(&first_env, true);
    assert!(first.settings_have_edits());
    assert!(!second.settings_have_edits());
    assert_eq!(first.box_cancel(0), "");
    assert!(!first.settings_have_edits(), "Cancel drops them");
}

/// REV should-fix 1: a record asks only for the lights; the rest of the window (`changed`) is
/// read again only for a stop. Fails on the old code: `live` asked for everything each time.
#[test]
fn a_record_asks_only_for_the_lights() {
    let env = fake();
    let mut ed = editor(&env);
    env.running.store(true, Ordering::SeqCst);
    ed.chart_json();
    assert!(!ed.live(LiveNews::Path(record(1.0, "t1", 1)), env.stamp()));
    assert!(ed.take_out().contains(&Out::Lights));
    assert!(!ed.live(LiveNews::Path(record(0.0, "t1", 1)), env.stamp()));
    assert!(ed.live(LiveNews::Stopped, env.stamp()));
}

/// REV should-fix 5 (16 S70, S73, S75): during a Run the gates follow a mode switch (a Change
/// Mode action) and a Pause, which no notice reports: the record that comes after asks for the
/// whole window, and the chart is made for the new state. Fails on the old code: the cached
/// chart kept the old gates.
#[test]
fn the_gates_follow_a_mode_switch_and_pause_during_a_run() {
    let env = fake();
    let mut ed = editor(&env);
    env.running.store(true, Ordering::SeqCst);
    *env.mode.lock().unwrap() = "Default".to_owned();
    let chart = parsed(&ed.chart_json());
    // 16 S95 (D-16-NO-BANDS: a mode has no "active" field; its Mode gates say it).
    let mode_gate = |chart: &Value, n: usize| chart["bindings"][n]["gates"]["mode"]["text"].clone();
    assert_eq!(mode_gate(&chart, 0), "active", "{chart}");
    assert_eq!(chart["bindings"][2]["start"], "s3");
    assert_eq!(mode_gate(&chart, 2), "not active", "{chart}");
    // 16 S75: no Pause gate while the profile runs (the key is left out).
    assert!(chart["bindings"][0]["gates"]["pause"].is_null(), "{chart}");

    *env.mode.lock().unwrap() = "Combat".to_owned();
    env.paused.store(true, Ordering::SeqCst);
    assert!(
        ed.live(LiveNews::Path(record(1.0, "t1", 1)), env.stamp()),
        "the whole window moves"
    );
    let chart = parsed(&ed.chart_json());
    assert_eq!(
        mode_gate(&chart, 0),
        "active (inherited by Combat)",
        "{chart}"
    );
    assert_eq!(mode_gate(&chart, 2), "active", "{chart}");
    assert_eq!(
        chart["bindings"][0]["gates"]["pause"],
        json!({"text": "paused", "state": "not active"})
    );
    assert!(
        !ed.live(LiveNews::Path(record(0.0, "t1", 1)), env.stamp()),
        "same state: lights only"
    );
}

/// 16 S75 (checkpoint C F7b): a Pause or Resume with no press (`run.pause`, `run.resume`)
/// comes as `RunState` news; with the chart already made for the other state it asks for the
/// whole window and the chart is made with the Pause gates, and Resume takes them away; the
/// same state again asks for nothing. Fails on 29b0aca2b: there was no run-state news, and the
/// chart drawn kept its old gates until something else read it again.
#[test]
fn a_pause_with_no_press_redraws_the_gates() {
    let env = fake();
    let mut ed = editor(&env);
    env.running.store(true, Ordering::SeqCst);
    let chart = parsed(&ed.chart_json());
    assert_eq!(chart["bindings"][0]["gates"]["pause"], Value::Null);

    env.paused.store(true, Ordering::SeqCst);
    assert!(
        ed.live(LiveNews::RunState, env.stamp()),
        "the whole window moves"
    );
    let chart = parsed(&ed.chart_json());
    assert_eq!(
        chart["bindings"][0]["gates"]["pause"],
        json!({"text": "paused", "state": "not active"})
    );
    assert!(
        !ed.live(LiveNews::RunState, env.stamp()),
        "same state: nothing"
    );

    env.paused.store(false, Ordering::SeqCst);
    assert!(
        ed.live(LiveNews::RunState, env.stamp()),
        "Resume moves it back"
    );
    let chart = parsed(&ed.chart_json());
    assert_eq!(chart["bindings"][0]["gates"]["pause"], Value::Null);
}

/// REV should-fix 4: one name for a control in the whole window: the Logical Device's first
/// axis reads "X Axis" (`references::input_label`, the rule the Setup tree's env uses) in the
/// status bar, and `show_control` finds it by that name. Fails on the old code: the window's
/// own words said "Axis 1" (`control_word`).
#[test]
fn one_name_for_a_control_everywhere() {
    let env = fake();
    let mut ed = editor(&env);
    let logical = gremlin_core::device_class::UUID_LOGICAL_DEVICE;
    assert_eq!(ed.show_control(logical, "axis 1", ""), "");
    assert_eq!(
        parsed(&ed.status_json())["shown"],
        "Showing: Logical Device · X Axis"
    );
    assert_eq!(
        setup::control_label(
            chart::Known {
                facts: None,
                run: FlowRunState::default(),
                values: Default::default(),
                text: Default::default(),
                wraps: Default::default(),
                names: None,
            }
            .facts(),
            logical,
            InputType::JoystickAxis,
            1
        ),
        "X Axis"
    );
}

/// REV should-fix 6 (13 S171, USER 16 a): a box the view doesn't draw moves to the saved place
/// it is given, alone. Fails on the old code: "No box is named rc1." for a box that exists.
#[test]
fn moving_a_box_the_view_doesnt_draw() {
    let env = fake();
    let mut ed = editor(&env);
    ed.show_control(STICK, "button 1", "");
    assert!(!ed.with_chart(|c| c.drawn.contains("rc1")).unwrap());
    assert_eq!(ed.move_box("rc1", 100, 20), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move Response Curve"));
    let model = env.model.lock().unwrap();
    assert_eq!(
        flow::place_of(model.document().action("rc1").unwrap()),
        Some(gremlin_core::flow::Place { x: 100, y: 20 })
    );
    drop(model);
    assert_eq!(ed.move_box("nothing", 1, 1), "No box is named nothing.");
    assert_eq!(ed.refusal(), "No box is named nothing.");
}

/// REV nit 2 (R3): a refusing call sets `refusal` as it answers the sentence.
#[test]
fn refused_looks_set_refusal_too() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("nothing", false), "No box is named nothing.");
    assert_eq!(ed.refusal(), "No box is named nothing.");
    assert_eq!(ed.setup_filter("some", ""), "No filter some.");
    assert_eq!(ed.refusal(), "No filter some.");
    assert_eq!(ed.box_cancel(7), "No settings dialog 7 is open.");
    assert_eq!(ed.refusal(), "No settings dialog 7 is open.");
}

/// 05 S26 (EDFRAME's leave guard): a settings dialog has edits while the control box dialog
/// holds some (USER 1 a) or an open box draft differs from its box; with neither it has none.
/// Fails on the old code: there was no `settings_have_edits`.
#[test]
fn settings_have_edits_counts_held_edits_and_box_drafts() {
    let env = fake();
    let mut ed = editor(&env);
    assert!(!ed.settings_have_edits(), "nothing open");

    ed.edit_box("s1");
    assert!(
        !ed.settings_have_edits(),
        "the control box dialog holds nothing yet"
    );
    ed.set_control_model(CONTROL_MODEL);
    hold_control_edits(&env, true);
    assert!(ed.settings_have_edits(), "held control box edits");
    assert_eq!(ed.box_cancel(0), "");
    assert!(!ed.settings_have_edits());

    let draft = parsed(&ed.edit_box("k1"))["draft"].as_u64().unwrap();
    assert!(!ed.settings_have_edits(), "a draft as its box is");
    {
        let mut model = env.model.lock().unwrap();
        let id = gremlin_core::profile_model::DraftId::from_number(draft);
        let mut settings = model.draft_settings(id).unwrap().clone();
        settings.set_attribute("changed", "yes");
        model.set_draft_settings(id, settings);
    }
    assert!(ed.settings_have_edits(), "a box draft with edits");
    assert_eq!(ed.box_cancel(draft), "");
    assert!(!ed.settings_have_edits());
}

/// 16 S5: a box of a known kind whose settings can't be read (a Tempo whose threshold is gone)
/// is drawn with an error mark saying so; the boxes that are read have none. Fails on the old
/// code: the chart had no such mark.
#[test]
fn a_box_whose_settings_cant_be_read_is_marked() {
    let env = fake();
    env.model.lock().unwrap().edit_action("t1", |a| {
        a.children.retain(|n| {
            !matches!(n, gremlin_core::profile_xml::Node::Element(e)
                if e.tag == "property"
                    && e.child("name").and_then(|n| n.text()).as_deref() == Some("threshold"))
        });
    });
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let mark = |id: &str| {
        chart["boxes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == id)
            .unwrap()
            .get("mark")
            .cloned()
    };
    assert_eq!(
        mark("t1"),
        Some(json!({
            "kind": "error",
            "text": "This box's settings can't be read, so the profile doesn't run it."
        }))
    );
    assert_eq!(mark("k1"), None);
}

/// NOBANDS-NEG-DROP (13 S174; the user, 2026-12-24 19:50: "A box dropped above or left of the
/// map's start goes to the next free row instead of where you dropped it. Everything else lands
/// where you drop it."): a point with both coordinates below 0 is a point like any other, kept
/// where it was dropped, from a drop (`insert_item`) and from `box.add`; only no point (`None`)
/// is laid out. Fails on 0013c4124: both coordinates below 0 meant "no point" (the kept (-1, -1)
/// convention), so the box went to the next free row.
#[test]
fn a_point_above_and_left_of_the_start_is_kept_not_laid_out() {
    let env = fake();
    let mut ed = editor(&env);
    for (name, at) in [
        ("drop", Place { x: -120, y: -80 }),
        ("an explicit (-1, -1)", Place { x: -1, y: -1 }),
    ] {
        let made = parsed(&ed.insert_item("Map to Keyboard", Some(at), ""));
        let id = made["box"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: {made}"))
            .to_owned();
        let model = env.model.lock().unwrap();
        assert_eq!(
            flow::place_of(model.document().action(&id).unwrap()),
            Some(at),
            "{name}"
        );
    }
    let made = parsed(&ed.add_box("map-to-keyboard", Some(Place { x: -120, y: -80 }), ""));
    let id = made["box"].as_str().unwrap_or_else(|| panic!("{made}"));
    let model = env.model.lock().unwrap();
    assert_eq!(
        flow::place_of(model.document().action(id).unwrap()),
        Some(Place { x: -120, y: -80 })
    );
}
