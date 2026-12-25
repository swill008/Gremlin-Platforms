// SPDX-License-Identifier: GPL-3.0-only

//! The gates drawn once (16 S70-S73, S75, S107, S109; the central box, D-6) through the window's
//! real chart path: `FlowEditor::chart_json`, `lights_json`, `select_area`, `align` and
//! `move_box`, over a fake program side with a profile of its own (the Stage 1 fake of
//! `tests.rs`, with the profile made per test). A central box is drawn only for a gate the
//! person joined (the user, 2026-12-24), so the tests of its drawing open a profile whose
//! `<flow-layout>` joins every gate (`JOIN_ALL`, placed by the rules); `tests_central_optin.rs`
//! checks the choice itself. Only the window's existing calls are used, so every test compiles
//! on the code before the central box; each fails there (no lane has `central`, every binding
//! has its own gates, nothing is drawn shifted while paused, every reason is on the Mode gate),
//! except the guard `a_lane_with_one_binding_draws_todays_gates`, which passes there on purpose.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::flow::{self, Place};
use gremlin_core::flow_layout::{BOX, COLUMN};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::path_record::{BindingReason, ClaimStep, PathRecord, Reason};
use gremlin_core::wiring::{BindingId, ObserverId, Observers, RunObserver};
use serde_json::{json, Map, Value};

use super::FlowEditor;
use crate::action_editor_backend::box_values::ValueFacts;
use crate::backends::flow_editor::{
    FlowEditorEnv, FlowRunState, LiveNews, LiveSink, SetupSource, Stamp,
};

pub(super) const STICK: &str = "11111111-1111-4111-8111-111111111111";
pub(super) const THROTTLE: &str = "22222222-2222-4222-8222-222222222222";

/// One binding: its start's id, device, mode and button. It connects to a Map to Keyboard box
/// `k<id>` labelled "Key <id>".
#[derive(Clone, Copy)]
pub(super) struct Path(
    pub(super) &'static str,
    pub(super) &'static str,
    pub(super) &'static str,
    pub(super) u32,
);

/// Buttons 1-6 of the stick in Default, s1-s6.
pub(super) const SIX: [Path; 6] = [
    Path("s1", STICK, "Default", 1),
    Path("s2", STICK, "Default", 2),
    Path("s3", STICK, "Default", 3),
    Path("s4", STICK, "Default", 4),
    Path("s5", STICK, "Default", 5),
    Path("s6", STICK, "Default", 6),
];

/// Every Mode and Claim gate of both modes and devices joined, placed by the rules (no x, y).
pub(super) const JOIN_ALL: &str = r#"
    <flow-layout>
        <central-box id="jm-default" mode="Default" gate="mode"/>
        <central-box id="jc-default-stick" mode="Default" gate="claim" device="11111111-1111-4111-8111-111111111111"/>
        <central-box id="jc-default-throttle" mode="Default" gate="claim" device="22222222-2222-4222-8222-222222222222"/>
        <central-box id="jm-combat" mode="Combat" gate="mode"/>
        <central-box id="jc-combat-stick" mode="Combat" gate="claim" device="11111111-1111-4111-8111-111111111111"/>
    </flow-layout>"#;

/// The profile of `paths`, with the modes Default and Combat (a child of Default) and the two
/// devices Stick and Throttle, and `layout` (a `<flow-layout>`, or "") after the devices.
pub(super) fn profile_with(paths: &[Path], layout: &str) -> String {
    let mut inputs = String::new();
    let mut library = String::new();
    for Path(id, device, mode, button) in paths {
        inputs.push_str(&format!(
            r#"
        <input>
            <device-id>{device}</device-id>
            <input-type>button</input-type>
            <mode>{mode}</mode>
            <input-id>{button}</input-id>
            <binding id="{id}">
                <behavior>button</behavior>
                <connect id="c{id}" to="k{id}"/>
            </binding>
        </input>"#
        ));
        library.push_str(&format!(
            r#"
        <action id="k{id}" type="map-to-keyboard">
            <input>
                <property type="int"><name>scan-code</name><value>30</value></property>
                <property type="bool"><name>is-extended</name><value>False</value></property>
            </input>
            <property type="string"><name>action-label</name><value>Key {id}</value></property>
            <property type="activation-mode"><name>activation-mode</name><value>press</value></property>
        </action>"#
        ));
    }
    format!(
        r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>{inputs}
    </inputs>
    <settings>
        <startup-mode>Last Active</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library>{library}
    </library>
    <modes>
        <mode>Default</mode>
        <mode parent="Default">Combat</mode>
    </modes>
    <scripts/>
    <devices>
        <device>
            <device-id>{STICK}</device-id>
            <device-name>Stick</device-name>
        </device>
        <device>
            <device-id>{THROTTLE}</device-id>
            <device-name>Throttle</device-name>
        </device>
    </devices>{layout}
</profile>
"#
    )
}

/// A hub that delivers nothing (the rules are told notices directly).
struct QuietHub;

impl NoticeHub for QuietHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

/// A Run observer that hears nothing (the rules are handed news directly).
struct Quiet(#[allow(dead_code, reason = "held as the window's sink")] LiveSink);

impl RunObserver for Quiet {}

/// The program side: one open profile, a Run that can be switched on and paused, the mode the
/// gates read.
pub(super) struct Env {
    pub(super) model: Mutex<ProfileModel>,
    pub(super) running: Arc<AtomicBool>,
    pub(super) paused: AtomicBool,
    mode: Mutex<String>,
    observers: Observers,
}

impl FlowEditorEnv for Env {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        f(&mut self.model.lock().unwrap());
        true
    }
    fn profile_file(&self) -> String {
        "Gates.xml".to_owned()
    }
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        None
    }
    fn run_state(&self) -> FlowRunState {
        FlowRunState {
            running: self.running.load(Ordering::SeqCst),
            paused: self.paused.load(Ordering::SeqCst),
            mode: self.mode.lock().unwrap().clone(),
        }
    }
    fn follow_state(&self) -> crate::binding_pages::live_follow::FollowState {
        crate::binding_pages::live_follow::FollowState {
            input_highlighting: true,
            suspended: false,
            runtime_active: false,
        }
    }
    fn follow_switch(&self) -> bool {
        true
    }
    fn set_follow_switch(&self, _: bool) {}
    fn setup_source(&self) -> SetupSource {
        SetupSource::default()
    }
    fn panel_state(&self, _: &str) -> Map<String, Value> {
        Map::new()
    }
    fn set_panel_state(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn reset_panels(&self, _: &[&str]) {}
    fn announce(&self) {}
    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::new(QuietHub)
    }
    fn watch(&self, sink: LiveSink) -> ObserverId {
        self.observers.add(Arc::new(Quiet(sink)))
    }
    fn unwatch(&self, id: ObserverId) {
        self.observers.remove(id);
    }
    fn value_facts(&self) -> ValueFacts {
        ValueFacts::default()
    }
}

/// The fake program with the profile of `paths` open, every gate joined, the gates read for
/// `mode`.
fn env_of(paths: &[Path], mode: &str) -> Arc<Env> {
    env_with(paths, mode, JOIN_ALL)
}

/// The fake program with the profile of `paths` and `layout` open, the gates read for `mode`.
pub(super) fn env_with(paths: &[Path], mode: &str, layout: &str) -> Arc<Env> {
    crate::binding_pages::testkit::ensure_registry();
    let running = Arc::new(AtomicBool::new(false));
    let mut model = ProfileModel::load(&profile_with(paths, layout), None, &LoadContext::default())
        .expect("loads");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let lock = Arc::clone(&running);
    model.set_edit_lock(Some(Box::new(move || lock.load(Ordering::SeqCst))));
    Arc::new(Env {
        model: Mutex::new(model),
        running,
        paused: AtomicBool::new(false),
        mode: Mutex::new(mode.to_owned()),
        observers: Observers::new(),
    })
}

pub(super) fn editor(env: &Arc<Env>) -> FlowEditor {
    FlowEditor::new(Arc::clone(env) as Arc<dyn FlowEditorEnv>)
}

pub(super) fn chart_of(ed: &FlowEditor) -> Value {
    serde_json::from_str(&ed.chart_json()).expect("JSON")
}

/// One mode's part of the chart (D-16-NO-BANDS: the chart has one flat `bindings` and one flat
/// `central` list, each entry with its `mode`): `{mode, bindings, central}`, as a lane was.
pub(super) fn lane(chart: &Value, mode: &str) -> Value {
    let index = chart["modes"]
        .as_array()
        .into_iter()
        .flatten()
        .position(|m| m["mode"] == mode)
        .unwrap_or_else(|| panic!("no mode {mode}: {chart}"));
    let of = |list: &str| -> Vec<Value> {
        chart[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["mode"] == index)
            .cloned()
            .collect()
    };
    json!({"mode": mode, "bindings": of("bindings"), "central": of("central")})
}

/// The lane's gates drawn once of this kind.
pub(super) fn gates<'a>(lane: &'a Value, kind: &str) -> Vec<&'a Value> {
    lane["central"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["kind"] == kind)
        .collect()
}

/// The lane's one gate drawn once of this kind.
pub(super) fn only<'a>(lane: &'a Value, kind: &str) -> &'a Value {
    let found = gates(lane, kind);
    assert_eq!(found.len(), 1, "one {kind} gate drawn once: {lane}");
    found[0]
}

pub(super) fn bindings(lane: &Value) -> Vec<&Value> {
    lane["bindings"].as_array().into_iter().flatten().collect()
}

pub(super) fn binding<'a>(lane: &'a Value, start: &str) -> &'a Value {
    bindings(lane)
        .into_iter()
        .find(|b| b["start"] == start)
        .unwrap_or_else(|| panic!("no binding {start}: {lane}"))
}

/// The gate's row of `start`.
pub(super) fn row<'a>(gate: &'a Value, start: &str) -> &'a Value {
    gate["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["start"] == start)
        .unwrap_or_else(|| panic!("no row {start}: {gate}"))
}

pub(super) fn numbers(gate: &Value) -> Vec<u64> {
    gate["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["number"].as_u64())
        .collect()
}

pub(super) fn row_starts(gate: &Value) -> Vec<&str> {
    gate["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["start"].as_str())
        .collect()
}

pub(super) fn box_of<'a>(chart: &'a Value, id: &str) -> &'a Value {
    chart["boxes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["id"] == id)
        .unwrap_or_else(|| panic!("no box {id}: {chart}"))
}

pub(super) fn place(v: &Value) -> Place {
    let n = |k: &str| {
        let n = v[k].as_i64().unwrap_or_else(|| panic!("no {k}: {v}"));
        i32::try_from(n).unwrap()
    };
    Place {
        x: n("x"),
        y: n("y"),
    }
}

fn saved(env: &Env, id: &str) -> Option<Place> {
    let model = env.model.lock().unwrap();
    flow::place_of(model.document().action(id).unwrap())
}

/// A press of the stick's button `button` whose Default binding did not run, for `why`.
fn not_run(button: u32, why: Reason) -> PathRecord {
    let control = format!("button {button}");
    PathRecord {
        device: STICK.to_owned(),
        device_name: "Stick".to_owned(),
        control: control.clone(),
        raw: 1.0,
        claim: ClaimStep::Free,
        mode: "Default".to_owned(),
        bindings: vec![BindingReason {
            binding: BindingId {
                device: STICK.to_owned(),
                control,
                mode: "Default".to_owned(),
                n: 1,
            },
            ran: false,
            why,
        }],
        steps: Vec::new(),
        round: None,
        actions: Vec::new(),
        outputs: Vec::new(),
        steps_us: vec![("total".to_owned(), 30)],
    }
}

/// The lights of `record`, heard during a Run: those of its control, the newest in the window's
/// `lights_json` (each control has its own, D-16-LIGHTS-PER-CONTROL).
fn lights_after(env: &Env, ed: &mut FlowEditor, record: PathRecord) -> Value {
    env.running.store(true, Ordering::SeqCst);
    ed.live(LiveNews::Path(record), Stamp::of(&*env.clock()));
    super::tests::newest(ed)
}

/// 16 S70, S71 (D-6; answers 1 and 5): six bindings of one device in a lane pass one Mode gate
/// and one Claim gate drawn once, each with six points numbered 1-6 top to bottom (2.3: 72 + 20
/// x 6 high); no binding keeps a Mode or Claim gate of its own, and each one's `through` names
/// both gates with the same number and points as its rows there. Fails on the old code: no lane
/// has `central`, and every binding has its own `gate_places.mode` and `.claim`.
#[test]
fn six_bindings_in_a_lane_draw_one_mode_and_one_claim_gate() {
    let env = env_of(&SIX, "Default");
    let chart = chart_of(&editor(&env));
    let default = &lane(&chart, "Default");
    let mode = only(default, "mode");
    let claim = only(default, "claim");
    for gate in [mode, claim] {
        assert_eq!(numbers(gate), [1, 2, 3, 4, 5, 6], "{gate}");
        assert_eq!(row_starts(gate), ["s1", "s2", "s3", "s4", "s5", "s6"]);
        assert_eq!(
            gate["size"],
            json!({"w": BOX.w, "h": 192, "saved": false}),
            "{gate}"
        );
    }
    assert_eq!(mode["title"], "Mode: Default");
    assert_eq!(mode["count"], "6 paths");
    assert_eq!(mode["gate"], 0);
    assert!(mode["device"].is_null(), "{mode}");
    assert_eq!(claim["title"], "Claim");
    assert_eq!(claim["device"], STICK);
    assert_eq!(claim["state"]["text"], "claimed: Stick");
    for b in bindings(default) {
        let start = b["start"].as_str().unwrap();
        let places = &b["gate_places"];
        assert!(
            places.get("mode").is_none() && places.get("claim").is_none(),
            "{b}"
        );
        let through = b["through"]
            .as_array()
            .unwrap_or_else(|| panic!("no through: {b}"));
        assert_eq!(through.len(), 2, "{b}");
        for (passed, gate) in through.iter().zip([mode, claim]) {
            let at = row(gate, start);
            assert_eq!(
                *passed,
                json!({
                    "kind": gate["kind"],
                    "gate": gate["gate"],
                    "number": at["number"],
                    "left": at["left"],
                    "right": at["right"],
                }),
                "{b}"
            );
        }
    }
}

/// 2.1 (guard): a lane that draws one binding keeps today's gates on its path: no `central`, its
/// own Mode and Claim places, no `through`. Passes on the old code on purpose.
#[test]
fn a_lane_with_one_binding_draws_todays_gates() {
    let env = env_of(&[Path("s1", STICK, "Default", 1)], "Default");
    let chart = chart_of(&editor(&env));
    let default = &lane(&chart, "Default");
    assert!(
        default["central"].as_array().is_some_and(Vec::is_empty),
        "{default}"
    );
    let b = binding(default, "s1");
    assert!(b["gate_places"].get("mode").is_some(), "{b}");
    assert!(b["gate_places"].get("claim").is_some(), "{b}");
    assert!(b.get("through").is_none(), "{b}");
}

/// 16 S70, S73 (answer 3; L7): while Combat, a child of Default, is current, Default's Mode gate
/// says what most of its paths have, "active (inherited by Combat)" for the five Combat
/// inherits, with the count of those five; Button 4, which Combat binds itself, says "4 · not
/// active" beside its point and on its tip's second line. Combat's one binding keeps its own
/// gates. Fails on the old code: no `central`.
#[test]
fn the_top_and_path_words_while_a_child_mode_is_current() {
    let mut paths = SIX.to_vec();
    paths.push(Path("x4", STICK, "Combat", 4));
    let env = env_of(&paths, "Combat");
    let chart = chart_of(&editor(&env));
    let default = &lane(&chart, "Default");
    let mode = only(default, "mode");
    assert_eq!(
        mode["state"],
        json!({"text": "active (inherited by Combat)", "state": "inherited"})
    );
    assert_eq!(mode["count"], "5 paths");
    assert_eq!(
        mode["tip"],
        "Mode: Default · active (inherited by Combat) · 5 paths"
    );
    let four = row(mode, "s4");
    assert_eq!(four["label"], "4 · not active", "{four}");
    assert_eq!(four["state"], "not active");
    assert_eq!(row(mode, "s3")["label"], "");
    assert_eq!(row(mode, "s3")["state"], "inherited");
    let tip = four["tip"].as_str().unwrap_or_default();
    assert!(tip.ends_with("\nMode: not active"), "{tip}");
    let combat = &lane(&chart, "Combat");
    assert!(
        combat["central"].as_array().is_some_and(Vec::is_empty),
        "{combat}"
    );
}

/// 16 S71 (answer 5; L1, L2): a lane's paths are drawn grouped by device, the devices in the
/// order of their first binding (A1, B1, A2, B2 draws A1, A2, B1, B2), numbered in that order on
/// every gate; each device with two or more paths gets a Claim gate of its own, which shows its
/// paths' lane numbers. Fails on the old code: no `central`, and the bands keep the profile's
/// order.
#[test]
fn two_devices_get_a_claim_gate_each_and_paths_grouped() {
    let env = env_of(
        &[
            Path("a1", STICK, "Default", 1),
            Path("b1", THROTTLE, "Default", 1),
            Path("a2", STICK, "Default", 2),
            Path("b2", THROTTLE, "Default", 2),
        ],
        "Default",
    );
    let chart = chart_of(&editor(&env));
    let default = &lane(&chart, "Default");
    let ys: Vec<i64> = ["a1", "a2", "b1", "b2"]
        .iter()
        .filter_map(|s| binding(default, s)["place"]["y"].as_i64())
        .collect();
    assert!(
        ys.len() == 4 && ys.windows(2).all(|w| w[0] < w[1]),
        "A's paths first, then B's: {ys:?}"
    );
    let mode = only(default, "mode");
    assert_eq!(row_starts(mode), ["a1", "a2", "b1", "b2"]);
    assert_eq!(numbers(mode), [1, 2, 3, 4]);
    let claims = gates(default, "claim");
    assert_eq!(claims.len(), 2, "{default}");
    let of = |device: &str| {
        *claims
            .iter()
            .find(|g| g["device"] == device)
            .unwrap_or_else(|| panic!("no Claim gate for {device}: {default}"))
    };
    let (stick, throttle) = (of(STICK), of(THROTTLE));
    assert_eq!(row_starts(stick), ["a1", "a2"]);
    assert_eq!(numbers(stick), [1, 2]);
    assert_eq!(stick["state"]["text"], "claimed: Stick");
    assert_eq!(row_starts(throttle), ["b1", "b2"]);
    assert_eq!(numbers(throttle), [3, 4]);
    assert_eq!(throttle["state"]["text"], "claimed: Throttle");
}

/// 2.7 (L12): a path's tip on a gate drawn once names its device, its control as its box names
/// it, the boxes its start connects to and the gates it passes; the same words on each gate it
/// passes once. Fails on the old code: no `central`.
#[test]
fn the_path_tip_names_where_it_goes() {
    let env = env_of(&SIX, "Default");
    let chart = chart_of(&editor(&env));
    let default = &lane(&chart, "Default");
    let three = row(only(default, "mode"), "s3");
    assert_eq!(
        three["tip"],
        "Stick · Button 3 → Key s3 (through Mode: Default and Claim)"
    );
    assert_eq!(row(only(default, "claim"), "s3")["tip"], three["tip"]);
}

/// 16 S75, S93 (answer 4, question 1 a; D-8; risk 1): while paused a Pause gate drawn once stands
/// after the Claim gate for the device's six paths, every action box is drawn one column further
/// right with no `origin` (13 S125, answer 3a: every place in the chart's data is a world point),
/// and a box moved while paused (the canvas sends its drawn point) saves the place it has
/// unpaused. Fails on the old code: no Pause entry in `central`; then (the world merge) a paused
/// box carried `origin {x: COLUMN}` and a move of its drawn point saved one column right.
#[test]
fn paused_draws_a_pause_gate_and_a_move_keeps_the_saved_place() {
    let env = env_of(&SIX, "Default");
    let mut ed = editor(&env);
    let before = ed.saved_now("ks3").expect("drawn");
    env.paused.store(true, Ordering::SeqCst);
    let chart = chart_of(&ed);
    let default = &lane(&chart, "Default");
    let pause = only(default, "pause");
    assert_eq!(numbers(pause), [1, 2, 3, 4, 5, 6], "{pause}");
    assert_eq!(pause["title"], "Pause");
    assert_eq!(pause["state"]["text"], "paused");
    assert_eq!(pause["device"], STICK);
    assert_eq!(
        row(pause, "s3")["tip"],
        "Stick · Button 3 → Key s3 (through Mode: Default, Claim and Pause)"
    );
    for b in bindings(default) {
        let kinds: Vec<&Value> = b["through"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| &t["kind"])
            .collect();
        assert_eq!(
            kinds,
            [&json!("mode"), &json!("claim"), &json!("pause")],
            "{b}"
        );
        assert!(b["gate_places"].get("pause").is_none(), "{b}");
    }
    for b in chart["boxes"].as_array().into_iter().flatten() {
        assert!(b.get("origin").is_none(), "{b}");
    }
    let k3 = box_of(&chart, "ks3");
    let drawn = place(&k3["place"]);
    assert_eq!(drawn.x, before.x + COLUMN, "{k3}");
    assert_eq!(ed.move_box("ks3", drawn.x, drawn.y + 8), "");
    assert_eq!(
        saved(&env, "ks3"),
        Some(Place {
            x: before.x,
            y: before.y + 8
        })
    );
}

/// 16 S109 (new text, L13): a binding held by the pause says so on the Pause gate, not the Mode
/// gate. Fails on the old code: `"gate": "mode"` for every reason (`lights.rs`).
#[test]
fn not_run_paused_is_on_the_pause_gate() {
    let env = env_of(&SIX, "Default");
    env.paused.store(true, Ordering::SeqCst);
    let mut ed = editor(&env);
    let lit = lights_after(&env, &mut ed, not_run(3, Reason::Paused));
    assert_eq!(
        lit["gates"],
        json!([{"start": "s3", "gate": "pause", "text": "not run: paused"}]),
        "{lit}"
    );
}

/// 16 S107, S109 (question 4 a; D-8): a binding that did not run lights up to the gate that held
/// it: its start is in `boxes` with the gate it was held at ("pause" for paused, "mode" for
/// another mode), and its connections stay grey. Fails on the old code: the start is left out
/// of `boxes`.
#[test]
fn a_binding_that_did_not_run_lights_up_to_the_gate_that_held_it() {
    let env = env_of(&SIX, "Default");
    env.paused.store(true, Ordering::SeqCst);
    let mut ed = editor(&env);
    let held = |lit: &Value, gate: &str| {
        lit["boxes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|b| *b == json!({"id": "s3", "held": gate}))
    };
    let lit = lights_after(&env, &mut ed, not_run(3, Reason::Paused));
    assert!(held(&lit, "pause"), "{lit}");
    assert_eq!(lit["connections"], json!([]), "{lit}");
    let other = Reason::AnotherMode {
        mode: "Combat".to_owned(),
    };
    let lit = lights_after(&env, &mut ed, not_run(3, other));
    assert!(held(&lit, "mode"), "{lit}");
    assert_eq!(lit["gates"][0]["gate"], "mode", "{lit}");
    assert_eq!(lit["connections"], json!([]), "{lit}");
}

/// 16 S82, S101 (risk 1; 2.9): while paused the band select and Align read the drawn places,
/// one column right, and Align saves the places it gives unpaused: (1) a band over where the
/// first box is drawn while paused selects exactly that box; (2) Align Left of the two boxes
/// saves the left box's unpaused x for both, and the chart draws each one column right of it.
/// Fails on the old code: nothing is drawn shifted, so the band 200 right of the box meets no
/// box and selects nothing, and the drawn x is the saved x.
#[test]
fn while_paused_select_area_and_align_use_the_drawn_places() {
    let env = env_of(
        &[
            Path("s1", STICK, "Default", 1),
            Path("s2", STICK, "Default", 2),
        ],
        "Default",
    );
    let mut ed = editor(&env);
    let first = ed.saved_now("ks1").expect("drawn");
    let second = ed.saved_now("ks2").expect("drawn");
    let drawn = place(&box_of(&chart_of(&ed), "ks1")["place"]);
    // The second box 100 to the right, so Align Left moves it.
    assert_eq!(ed.move_box("ks2", second.x + 100, second.y), "");
    env.paused.store(true, Ordering::SeqCst);

    assert_eq!(ed.select_area(drawn.x + COLUMN, drawn.y, BOX.w, BOX.h), "");
    let selected: Value = serde_json::from_str(&ed.selection_json()).expect("JSON");
    assert_eq!(selected["boxes"], json!(["ks1"]), "{selected}");

    ed.select_box("ks1", false);
    ed.select_box("ks2", true);
    assert_eq!(ed.align("left"), "");
    assert_eq!(saved(&env, "ks1"), Some(first));
    assert_eq!(
        saved(&env, "ks2"),
        Some(Place {
            x: first.x,
            y: second.y
        })
    );
    let chart = chart_of(&ed);
    for id in ["ks1", "ks2"] {
        assert_eq!(
            place(&box_of(&chart, id)["place"]).x,
            first.x + COLUMN,
            "{id}"
        );
    }
}
