// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity backend held to `testdata/expected.json` (what the old program
//! `_SensitivityBackend` answered, asked of the page and logged, step by step; saved answers kept by hand).
//!
//! All 59 steps run through the backend: the reads, the settings-dialog checks, the Precision
//! button, the Advanced curves' editors, trace, and the 10 writes (`save_write`,
//! `remove_write`). After each write the settings of the boxes it made are compared with those
//! in the profile text the old program saved (the layout of the boxes is the new program's:
//! connections, not lists), so the reads that follow are checked over the profile the Rust
//! writes made. The golden's page asks are what the write asks of the page: the page takes no
//! part in the step now (no `orderedItems`, no `applyEdit`), and the settings dialog is the
//! profile's, not the page's pane (no `canDelete`, `paneDirty`, `endPane`).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, Lane};
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::{CreateEnv, DraftId, InputKey, ProfileModel};
use gremlin_core::profile_xml::{parse_element, Element, Node};
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use super::*;
use crate::action_editor_backend::fields::set_label;
use crate::action_editors::curve::Curve;
use crate::backends::layout_profile::test_world::{python_ids, ScenarioFacts, TestWorld};

const GOLDEN: &str = include_str!("testdata/expected.json");

type Log = Arc<Mutex<Vec<String>>>;

/// The page of the golden's generator (`FakeLayout`): every ask is logged as
/// `name(json args)`.
struct FakePage {
    log: Log,
    guid: String,
    mode: String,
    stick: String,
    items: Vec<Value>,
}

impl FakePage {
    fn ask(&self, name: &str, args: &[Value]) {
        let text = serde_json::to_string(&Value::Array(args.to_vec())).unwrap_or_default();
        lock(&self.log).push(format!("{name}({text})"));
    }
}

impl SensitivityPage for FakePage {
    fn item_info(&self, key: &str) -> String {
        self.ask("itemInfo", &[json!(key)]);
        self.items
            .iter()
            .find(|item| {
                key == format!(
                    "parent:{}:{}",
                    item["kind"].as_str().unwrap_or_default(),
                    item["id"]
                )
            })
            .map_or_else(String::new, Value::to_string)
    }

    fn device_uuid(&self) -> String {
        self.ask("deviceUuid", &[]);
        self.guid.clone()
    }

    fn layout_state(&self) -> String {
        self.ask("layoutState", &[]);
        json!({"mode": self.mode}).to_string()
    }

    fn ordered_items(&self) -> String {
        self.ask("orderedItems", &[]);
        Value::Array(self.items.clone()).to_string()
    }

    fn device_name(&self) -> String {
        self.stick.clone()
    }
}

/// The detached editors' data in memory, handles counting from 100 as the old program's did.
struct FakeEditors {
    next: Mutex<u64>,
    data: Mutex<BTreeMap<u64, (Curve, [f64; 4])>>,
}

impl DetachedEditors for FakeEditors {
    fn open(&self, _id: String, curve: Curve, deadzone: [f64; 4]) -> Handle {
        let mut next = lock(&self.next);
        let handle = *next;
        *next += 1;
        lock(&self.data).insert(handle, (curve, deadzone));
        handle
    }

    fn data(&self, handle: Handle) -> Option<(Curve, [f64; 4])> {
        lock(&self.data).get(&handle).cloned()
    }

    fn close(&self, handle: Handle) {
        lock(&self.data).remove(&handle);
    }
}

/// The editor objects: only what the generator's `FakeEditor` logged.
struct FakeViews {
    log: Log,
}

impl EditorViews for FakeViews {
    fn open(&self, _handle: Handle, color: &str) -> usize {
        let mut log = lock(&self.log);
        log.push(format!("editor.setCurveColor({color})"));
        log.push("editor.setShowUnchanged(True)".to_owned());
        0
    }

    fn dispose(&self, handle: Handle) {
        lock(&self.log).push(format!("editor.dispose({handle})"));
    }
}

/// The program as the generator had it: the open profile of a [`TestWorld`], no stick
/// names, nothing held down, the log lines kept, the announcements counted.
struct FakeWorld {
    inner: Arc<TestWorld>,
    lines: Log,
    traces: Log,
    /// Every `announce` (16 S120), in number.
    announced: AtomicUsize,
    /// The world knows no name for any stick (the one rule has nothing: S151).
    unnamed: bool,
}

impl OpenProfile for FakeWorld {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.inner.with(f);
    }

    fn announce(&self) {
        self.announced.fetch_add(1, Ordering::SeqCst);
    }
}

impl LayoutWorld for FakeWorld {
    fn editing_locked(&self) -> bool {
        self.inner.editing_locked()
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.inner.facts()
    }

    fn input_name(&self, device: &str, kind: InputType, id: i64) -> Option<String> {
        self.inner.input_name(device, kind, id)
    }

    fn show_notification(&self, title: &str, text: &str) {
        self.inner.show_notification(title, text);
    }

    fn actions_changed(&self) {
        self.inner.actions_changed();
    }

    fn active_mode(&self) -> String {
        self.inner.active_mode()
    }

    fn paused(&self) -> bool {
        self.inner.paused()
    }

    fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
        self.inner.logical_uids()
    }
}

impl SensitivityWorld for FakeWorld {
    fn shown_name(&self, _device: &str) -> Option<String> {
        (!self.unnamed).then(|| "Unknown Joystick".to_owned())
    }

    fn key_name(&self, scan: i64, extended: bool) -> String {
        match (scan, extended) {
            (30, false) => "A".to_owned(),
            _ => String::new(),
        }
    }

    fn button_state(&self, _device: &str, _input_id: i64, _switched: bool) -> bool {
        false
    }

    fn key_state(&self, _scan: i64, _extended: bool, _switched: bool) -> bool {
        false
    }

    fn log_info(&self, text: &str) {
        lock(&self.lines).push(format!("INFO: {text}"));
    }

    fn window_trace(&self, text: &str) {
        lock(&self.traces).push(text.to_owned());
    }
}

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("the golden file")
}

/// The profile before the first read: what the generator had after adding the four actions to
/// X Axis (its root's list is the start's four connections now, in order). The Dual Axis
/// Deadzone is an unfinished box, as it was there. Ids count from 100 as the generator's new
/// ones did.
pub(super) fn start_world(golden: &Value, tags: &[&str]) -> Arc<TestWorld> {
    let guid = golden["guid"].as_str().unwrap_or_default();
    let mode = golden["mode"].as_str().unwrap_or_default();
    // The kinds' names and points, as the program installs them at its start.
    crate::binding_pages::testkit::ensure_registry();
    let world = TestWorld::empty();
    world.set_facts(ScenarioFacts::from_spec(
        &json!({}),
        &json!({"30,False": "A"}),
    ));
    let key = InputKey::new(guid, InputType::JoystickAxis, 1, mode);
    world.run_model(|model| {
        let start = model
            .add_start(&key, InputType::JoystickAxis)
            .expect("the start");
        let lane = Lane {
            mode: mode.to_owned(),
            binding: Some(start.clone()),
        };
        for tag in tags {
            let id = model
                .add_box(
                    tag,
                    InputType::JoystickAxis,
                    lane.clone(),
                    None,
                    &CreateEnv::default(),
                )
                .expect("the box");
            model.connect(&start, "out", &id).expect("the connection");
        }
        // New ids must not meet the made ones (the settings are compared, not the ids).
        python_ids(model, 100);
    });
    world
}

/// The four actions of the generator's setup, in the root's order.
pub(super) const SETUP: [&str; 4] = [
    "description",
    "axis-delta",
    "dual-axis-deadzone",
    "split-axis",
];

/// An element's settings as text for comparing: the tag, the attributes but the box's id, and
/// the children (the lists, places, connections and lanes of a box left out), each as text,
/// sorted: the same settings in any order and any layout are the same text.
fn settings_text(element: &Element, top: bool) -> String {
    let mut attributes: Vec<String> = element
        .attributes
        .iter()
        .filter(|(name, _)| !(top && name == "id"))
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    attributes.sort();
    let mut children: Vec<String> = element
        .children
        .iter()
        .filter_map(|node| match node {
            Node::Element(e)
                if top
                    && (e.tag.ends_with("actions")
                        || matches!(e.tag.as_str(), "place" | "connect" | "lane")) =>
            {
                None
            }
            Node::Element(e) => Some(settings_text(e, false)),
            Node::Text(text) => Some(text.trim().to_owned()).filter(|t| !t.is_empty()),
        })
        .collect();
    children.sort();
    format!(
        "<{} {}>{}</{}>",
        element.tag,
        attributes.join(" "),
        children.join(""),
        element.tag
    )
}

/// The window's kinds of box.
fn is_piece(element: &Element) -> bool {
    matches!(
        element.attribute("type"),
        Some("axis-sensitivity" | "response-curve" | "condition")
    )
}

/// The settings of every one of the window's boxes in an open profile, sorted: a box made twice
/// is listed twice, so a count that changes fails.
fn pieces_of(world: &TestWorld) -> Vec<String> {
    let mut all: Vec<String> = world
        .run_model(|model| {
            model
                .library()
                .iter()
                .filter(|a| is_piece(a))
                .map(|a| settings_text(a, true))
                .collect()
        })
        .expect("a profile");
    all.sort();
    all
}

/// The settings of the window's boxes in the old program's saved profile text (the golden's
/// `xml`, its library without its lists), sorted: the layout of the boxes is not part of it. The
/// old program made the pieces once and gave every selected axis the same ones.
fn pieces_of_saved(xml: &str) -> Vec<String> {
    let profile = parse_element(xml).expect("the saved profile");
    let mut all: Vec<String> = profile
        .child("library")
        .map(|library| {
            library
                .elements()
                .filter(|a| is_piece(a))
                .map(|a| settings_text(a, true))
                .collect()
        })
        .unwrap_or_default();
    all.sort();
    all
}

/// The axes that have the window's pieces: the starts that reach one.
fn axes_with_pieces(world: &TestWorld) -> usize {
    world
        .run_model(|model| {
            let graph = FlowGraph::of(model.document());
            graph
                .starts()
                .iter()
                .filter(|s| {
                    graph.reach(&[s.start.as_str()]).iter().any(|id| {
                        matches!(
                            graph.kind(id),
                            Some("axis-sensitivity" | "response-curve" | "condition")
                        )
                    })
                })
                .count()
        })
        .expect("a profile")
}

/// What the replay's boxes are connected as, which a set of settings cannot show (05 S156): no
/// piece is reached from two starts (each selected axis has its own), a Condition has one
/// connection on `true` and one on `false`, to a curve piece each, and every curve piece of a
/// start sends to the same outputs, in the same order.
fn check_wiring(world: &TestWorld, what: &str) {
    world
        .run_model(|model| {
            let graph = FlowGraph::of(model.document());
            let curve =
                |id: &str| matches!(graph.kind(id), Some("axis-sensitivity" | "response-curve"));
            for start in graph.starts() {
                let reached = graph.reach(&[start.start.as_str()]);
                let mut outputs: Option<Vec<String>> = None;
                for id in &reached {
                    let kind = graph.kind(id).unwrap_or_default();
                    if matches!(kind, "axis-sensitivity" | "response-curve" | "condition") {
                        let from = graph.starts_reaching(id).len();
                        assert_eq!(from, 1, "{what}: {kind} is reached from {from} starts");
                    }
                    if kind == "condition" {
                        for point in ["true", "false"] {
                            let out = graph.out(id, point);
                            assert_eq!(out.len(), 1, "{what}: one connection on {point}");
                            assert!(curve(&out[0].to), "{what}: {point} goes to a curve piece");
                        }
                    }
                    if curve(id) {
                        let outs: Vec<String> =
                            graph.out(id, "out").iter().map(|c| c.to.clone()).collect();
                        match &outputs {
                            Some(first) => assert_eq!(first, &outs, "{what}: the pieces' outputs"),
                            None => outputs = Some(outs),
                        }
                    }
                }
            }
        })
        .expect("a profile");
}

/// What a page's dialog is doing while a step runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    /// No settings dialog is open.
    None,
    /// One is open and nothing is changed in it.
    Clean,
    /// One is open with edits not applied.
    Edited,
}

struct Rig {
    backend: SensitivityRust,
    world: Arc<FakeWorld>,
    log: Log,
    /// The open dialog's draft.
    draft: Mutex<Option<DraftId>>,
}

/// An editor's handle is the old program's counter, its address a Qt pointer: compared as numbers.
fn scrub(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                if key == "address" || key == "handle" {
                    assert!(v.is_u64(), "{key} is a number");
                    *v = json!(0);
                } else {
                    scrub(v);
                }
            }
        }
        Value::Array(list) => list.iter_mut().for_each(scrub),
        _ => {}
    }
}

/// The backend over the generator's X Axis with `tags` connected from its start.
fn rig_with(golden: &Value, tags: &[&str]) -> Rig {
    let inner = start_world(golden, tags);
    let log: Log = Arc::default();
    let world = Arc::new(FakeWorld {
        inner,
        lines: Arc::default(),
        traces: Arc::default(),
        announced: AtomicUsize::new(0),
        unnamed: false,
    });
    let editors = Arc::new(FakeEditors {
        next: Mutex::new(100),
        data: Mutex::default(),
    });
    let backend = SensitivityRust::new(world.clone(), editors);
    let page = Arc::new(FakePage {
        log: log.clone(),
        guid: golden["guid"].as_str().unwrap_or_default().to_owned(),
        mode: golden["mode"].as_str().unwrap_or_default().to_owned(),
        stick: golden["stick"].as_str().unwrap_or_default().to_owned(),
        items: golden["items"].as_array().cloned().unwrap_or_default(),
    });
    backend.set_page(1, Some(page));
    backend.set_views(1, Some(Arc::new(FakeViews { log: log.clone() })));
    Rig {
        backend,
        world,
        log,
        draft: Mutex::new(None),
    }
}

/// The backend over the generator's setup: X Axis with its four actions.
fn rig(golden: &Value) -> Rig {
    rig_with(golden, &SETUP)
}

impl Rig {
    /// A settings dialog of the open profile in the given state (05 S156): a draft of the
    /// first box, changed or not.
    fn dialog(&self, state: Dialog) {
        let mut draft = lock(&self.draft);
        self.world.inner.run_model(|model| {
            if let Some(open) = draft.take() {
                model.discard_box_draft(open);
            }
            if state == Dialog::None {
                return;
            }
            let id = model
                .library()
                .first()
                .and_then(|a| a.attribute("id"))
                .map(str::to_owned)
                .expect("a box to open");
            let open = model.open_box_draft(&id).expect("the draft");
            if state == Dialog::Edited {
                let mut settings = model.draft_settings(open).cloned().expect("the settings");
                set_label(&mut settings, "Edited in the dialog");
                model.set_draft_settings(open, settings);
            }
            *draft = Some(open);
        });
    }
}

/// What the generator did to its fake page before a step (`layout.can_delete`,
/// `layout.pane_dirty`): a settings dialog of the profile is open, with edits or not.
fn page_before(rig: &Rig, step: usize) {
    match step {
        7 | 10 => rig.dialog(Dialog::Clean),
        8 | 52 => rig.dialog(Dialog::Edited),
        11 | 53 => rig.dialog(Dialog::None),
        _ => {}
    }
}

#[test]
fn the_golden_replays_over_the_backend() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let rig = rig(&golden);
    let mut compared = 0;
    for (index, step) in steps.iter().enumerate() {
        let name = step["name"].as_str().unwrap_or_default();
        let what = format!("step {index} {name} {}", step["args"]);
        page_before(&rig, index);
        lock(&rig.log).clear();
        lock(&rig.world.lines).clear();
        let args = step["args"].as_array().cloned().unwrap_or_default();
        let got = rig.backend.call(1, name, args);
        match (&got, step.get("answer"), step.get("error")) {
            (Ok(answer), Some(want), None) => {
                let (mut got, mut want) = (answer.clone(), want.clone());
                scrub(&mut got);
                scrub(&mut want);
                assert_eq!(got, want, "{what}: answer");
            }
            (Err(error), None, Some(want)) => assert_eq!(&error.to_string(), want, "{what}: error"),
            other => panic!("{what}: {other:?}"),
        }
        let asked: Vec<Value> = lock(&rig.log).iter().map(|l| json!(l)).collect();
        assert_eq!(
            Value::Array(asked),
            step["layout"],
            "{what}: what the page was asked"
        );
        let lines: Vec<String> = lock(&rig.world.lines).clone();
        let wanted: Vec<String> = step["log"]
            .as_array()
            .map(|all| {
                all.iter()
                    .filter_map(Value::as_str)
                    .filter(|l| l.starts_with("INFO: Sensitivity:"))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(lines, wanted, "{what}: INFO Sensitivity lines");
        if let Some(xml) = step["xml"].as_str().filter(|_| name.ends_with("_write")) {
            // The write made the pieces the old program saved: the same settings, but each
            // selected axis has its own copy of them (answer 2 a: one step per axis; a shared
            // box would send one axis's value to the other axis's outputs), so the count is the
            // old set once per axis. The layout of the boxes is the new program's.
            let axes = axes_with_pieces(&rig.world.inner);
            let mut wanted: Vec<String> = Vec::new();
            for _ in 0..axes {
                wanted.extend(pieces_of_saved(xml));
            }
            wanted.sort();
            assert_eq!(pieces_of(&rig.world.inner), wanted, "{what}");
            check_wiring(&rig.world.inner, &what);
        }
        compared += 1;
    }
    // All 59 steps, the 10 of Save and Remove included, run through the backend.
    assert_eq!(steps.len(), 59);
    assert_eq!(compared, 59);
}

/// The action label of a box.
fn label_of(element: &Element) -> String {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("action-label"))
        .and_then(|p| p.child("value").and_then(Element::text))
        .unwrap_or_default()
}

/// The boxes of a kind in the open profile, as their labels.
fn labels_of(world: &TestWorld, tag: &str) -> Vec<String> {
    world
        .run_model(|model| {
            model
                .library()
                .iter()
                .filter(|a| a.attribute("type") == Some(tag))
                .map(label_of)
                .collect()
        })
        .expect("a profile")
}

/// CHECK-BC finding C (SMOKE2): saving the Sensitivity window again makes new pieces (the
/// action the axis had is replaced), so an Axis Sensitivity the user labelled "Label sens
/// <23>" comes back as "Normal" as a new box. The old program does the same (`_new_piece` labels
/// the new action "Normal"; the old program's run: label "Label sens <23>" and id 0c7ad942 before,
/// "Normal" and id 972f31fa after, output range 60). Matches the old program.
#[test]
fn saving_again_replaces_a_relabelled_sensitivity_with_normal() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let args = steps[16]["args"].as_array().expect("save args").clone();
    let rig = rig(&golden);
    rig.backend
        .call(1, "save_write", args.clone())
        .expect("first save");
    assert_eq!(labels_of(&rig.world.inner, "axis-sensitivity"), ["Normal"]);
    rig.world.inner.run_model(|model| {
        let id = model
            .library()
            .iter()
            .find(|a| a.attribute("type") == Some("axis-sensitivity"))
            .and_then(|a| a.attribute("id").map(str::to_owned))
            .expect("the written Axis Sensitivity");
        model.edit_action(&id, |action| set_label(action, "Label sens <23>"));
    });
    assert_eq!(
        labels_of(&rig.world.inner, "axis-sensitivity"),
        ["Label sens <23>"]
    );
    rig.backend
        .call(1, "save_write", args)
        .expect("second save");
    assert_eq!(labels_of(&rig.world.inner, "axis-sensitivity"), ["Normal"]);
}

#[test]
fn trace_lines_go_to_the_window_trace() {
    let golden = golden();
    let rig = rig(&golden);
    rig.backend
        .call(1, "trace", vec![json!(["one", "two"])])
        .expect("trace");
    rig.backend
        .call(
            1,
            "trace_opened",
            vec![json!("Sensitivity \u{2014} Test Stick \u{b7} X Axis")],
        )
        .expect("trace_opened");
    assert_eq!(
        *lock(&rig.world.traces),
        vec!["one", "two", "opened: Test Stick X Axis"]
    );
}

#[test]
fn an_unknown_call_is_an_error_naming_the_call() {
    let golden = golden();
    let rig = rig(&golden);
    let error = rig.backend.call(1, "nonsense", vec![]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no such part: the Sensitivity window's backend has no call 'nonsense'"
    );
}

#[test]
fn without_a_page_nothing_is_present_and_no_dialog_blocks() {
    let golden = golden();
    let rig = rig(&golden);
    rig.backend.set_page(1, None);
    assert_eq!(
        rig.backend
            .call(1, "item_present", vec![json!("parent:axis:1")]),
        Ok(json!(false))
    );
    assert_eq!(
        rig.backend
            .call(1, "pane_block", vec![json!(["parent:axis:1"])]),
        Ok(json!({"blocked": false, "held": []}))
    );
    assert_eq!(
        rig.backend.call(1, "read", vec![json!("parent:axis:1")]),
        Ok(json!({"parsed": true, "item": false}))
    );
}

#[test]
fn the_button_condition_is_what_the_saved_answers_hold() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    // Step 29: a stick button, held; step 37: a key, held; step 31: a stick button, switched.
    for (step, button, works) in [
        (
            29,
            Button::Stick {
                device: "11111111-1111-4111-8111-111111111111".into(),
                input_id: 1,
            },
            "held",
        ),
        (
            31,
            Button::Stick {
                device: "11111111-1111-4111-8111-111111111111".into(),
                input_id: 1,
            },
            "switched",
        ),
        (
            37,
            Button::Key {
                scan: 30,
                extended: false,
            },
            "held",
        ),
    ] {
        // The old program's saved text, read as it is: its Condition's test is the same
        // element whatever the boxes' layout.
        let saved = parse_element(steps[step]["xml"].as_str().expect("xml")).expect("the profile");
        let ours = settings_text(&button.condition_element(works), false);
        let written = saved
            .child("library")
            .into_iter()
            .flat_map(Element::elements)
            .filter(|a| a.attribute("type") == Some("condition"))
            .find(|a| {
                a.child("condition")
                    .is_some_and(|c| settings_text(c, false) == ours)
            })
            .unwrap_or_else(|| panic!("step {step}: no Condition tests {button:?} as {works}"));
        assert_eq!(Button::from_condition(written), Some(button), "step {step}");
    }
}

#[test]
fn idents_are_json_text_as_the_saved_answers_hold_them() {
    assert_eq!(
        Button::Stick {
            device: "11111111-1111-4111-8111-111111111111".into(),
            input_id: 1
        }
        .ident(),
        "[\"button\", \"11111111-1111-4111-8111-111111111111\", 1, null]"
    );
    assert_eq!(
        Button::Key {
            scan: 30,
            extended: true
        }
        .ident(),
        "[\"key\", null, null, [30, true]]"
    );
}

/// The saved rules of `AxisSensitivityData._from_xml`: an unknown shape or gentle end reads as the
/// default and out-of-range numbers are set to the nearest end (S151). A profile file can
/// hold any text, so the read applies the same rules.
#[test]
fn an_axis_sensitivity_in_the_file_reads_with_the_saved_rules() {
    use crate::action_editor_backend::fields::set_property;
    let golden = golden();
    let rig = rig(&golden);
    // Step 16 of the golden: the window writes a Basic Axis Sensitivity on X.
    let write = &golden["scenarios"][0]["steps"][16];
    assert_eq!(write["name"], "save_write");
    let args = write["args"].as_array().cloned().expect("args");
    assert_eq!(rig.backend.call(1, "save_write", args), Ok(json!(true)));
    let touched = rig
        .world
        .inner
        .run_model(|model| {
            let id = model
                .library()
                .iter()
                .find(|a| a.attribute("type") == Some("axis-sensitivity"))
                .and_then(|a| a.attribute("id").map(str::to_owned))
                .expect("the written Axis Sensitivity");
            model.edit_action(&id, |action| {
                set_property(action, "shape", "string", "bogus");
                set_property(action, "gentle-end", "string", "bogus");
                set_property(action, "curvature", "int", "500");
                set_property(action, "output-range", "int", "5");
            })
        })
        .flatten();
    assert!(touched.is_some());
    let answer = rig
        .backend
        .call(1, "read", vec![json!("parent:axis:1")])
        .expect("read");
    assert_eq!(
        answer["normal"],
        json!({"kind": "basic", "shape": "center", "gentle_end": "start",
               "curvature": 100, "output_range": 10})
    );
    // Words that are known stay.
    rig.world.inner.run_model(|model| {
        let id = model
            .library()
            .iter()
            .find(|a| a.attribute("type") == Some("axis-sensitivity"))
            .and_then(|a| a.attribute("id").map(str::to_owned))
            .expect("the Axis Sensitivity");
        model.edit_action(&id, |action| {
            set_property(action, "shape", "string", "one-end");
            set_property(action, "gentle-end", "string", "end");
            set_property(action, "curvature", "int", "-500");
            set_property(action, "output-range", "int", "500");
        });
    });
    let answer = rig
        .backend
        .call(1, "read", vec![json!("parent:axis:1")])
        .expect("read");
    assert_eq!(
        answer["normal"],
        json!({"kind": "basic", "shape": "one-end", "gentle_end": "end",
               "curvature": -100, "output_range": 100})
    );
}

/// The old program's `_sens_data` and `_fill` keep an infinite coordinate in the curve (probed with
/// the program's own `spline` classes: Piecewise Linear, Cubic Spline and Bezier all
/// give the point back as it was); `_sens_adv` then sends it as "inf" / "-inf".
#[test]
fn an_infinite_coordinate_stays_in_an_advanced_curve() {
    for adv in [
        json!({"deadzone": [-1.0, 0.0, 0.0, 1.0], "kind": "PiecewiseLinear",
               "points": [[-1.0, -1.0], [0.0, "inf"], [1.0, 1.0]], "symmetric": false}),
        json!({"deadzone": [-1.0, 0.0, 0.0, 1.0], "kind": "CubicSpline",
               "points": [[-1.0, -1.0], [0.0, "-inf"], [1.0, 1.0]], "symmetric": false}),
        json!({"deadzone": [-1.0, 0.0, 0.0, 1.0], "kind": "CubicBezierSpline",
               "points": [[-1.0, -1.0], [-0.5, "inf"], [-0.2, "-inf"], [0.0, 0.0],
                          [0.2, 0.1], [0.6, 0.9], [1.0, 1.0]], "symmetric": false}),
    ] {
        let (curve, deadzone) = read::curve_of_adv(&adv).expect("the curve");
        assert_eq!(read::adv_of_curve(&curve, &deadzone), adv);
    }
}

/// The window opened for a whole device (05 S155, to-do 159 answer 2a): `axes` lists every
/// axis of the page in its order with a dot (`has`) on the ones holding the window's pieces;
/// buttons are left out. Fails on the old code: there was no `axes` call (it raised
/// `AttributeError`).
#[test]
fn axes_lists_the_device_s_axes_with_the_dot_on_saved_ones() {
    let golden = golden();
    let rig = rig(&golden);
    let before = rig.backend.call(1, "axes", vec![]).expect("axes");
    assert_eq!(
        before,
        json!([
            {"key": "parent:axis:1", "name": "X Axis", "has": false},
            {"key": "parent:axis:2", "name": "Y Axis", "has": false},
            {"key": "parent:axis:3", "name": "Z Axis", "has": false},
        ])
    );
    // Step 16 of the golden: the window writes a Basic Axis Sensitivity on X.
    let write = &golden["scenarios"][0]["steps"][16];
    assert_eq!(write["name"], "save_write");
    let args = write["args"].as_array().cloned().expect("args");
    let written: Vec<String> = args[0]
        .as_array()
        .expect("keys")
        .iter()
        .filter_map(|k| k.as_str().map(str::to_owned))
        .collect();
    assert_eq!(rig.backend.call(1, "save_write", args), Ok(json!(true)));
    let after = rig.backend.call(1, "axes", vec![]).expect("axes");
    let rows = after.as_array().expect("rows");
    assert_eq!(rows.len(), 3);
    for row in rows {
        let key = row["key"].as_str().expect("key");
        assert_eq!(
            row["has"],
            json!(written.iter().any(|k| k == key)),
            "{key}: {after}"
        );
    }
    // No page: no axes.
    rig.backend.set_page(1, None);
    assert_eq!(rig.backend.call(1, "axes", vec![]), Ok(json!([])));
}

/// 02 S151: a stick no name is known for shows its id (the rule's last step), not an
/// "Unknown Joystick" of the button's own. Fails on the old code, which said "Unknown Joystick".
#[test]
fn stick_button_without_a_name_shows_its_id() {
    let golden = golden();
    let rig = rig(&golden);
    let world = Arc::new(FakeWorld {
        inner: rig.world.inner.clone(),
        lines: Arc::default(),
        traces: Arc::default(),
        announced: AtomicUsize::new(0),
        unnamed: true,
    });
    let button = Button::Stick {
        device: "03357ca0-a6e3-11f1-8001-444553540000".to_owned(),
        input_id: 3,
    };
    let text = button.name(&*world);
    assert!(
        text.starts_with("03357ca0-a6e3-11f1-8001-444553540000 - "),
        "{text}"
    );
    assert!(!text.contains("Unknown Joystick"), "{text}");
}

/// 05 S156: the write is refused while a settings dialog has edits, with the one sentence, and
/// nothing is written or announced; the dialog's edits applied or dropped (nothing open), the
/// same Save goes through. The fact is the profile's (`settings_have_edits`), for any axis.
/// Fails on the old code: the refusal read the page's `canDelete` and `paneDirty`, and the
/// write did not check at all.
#[test]
fn save_is_refused_while_a_settings_dialog_has_edits() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let args = steps[16]["args"].as_array().expect("save args").clone();
    let keys = json!(["parent:axis:1"]);
    let rig = rig(&golden);
    let before = pieces_of(&rig.world.inner);
    let boxes_before = rig.world.inner.run_model(|m| m.library().len());

    // A dialog open and unchanged: nothing is held.
    rig.dialog(Dialog::Clean);
    assert_eq!(
        rig.backend.call(1, "pane_holds", vec![keys.clone()]),
        Ok(json!(false))
    );
    // A dialog with edits: the axis is held, the sentence is logged, the write is refused.
    rig.dialog(Dialog::Edited);
    assert_eq!(
        rig.backend.call(1, "pane_holds", vec![keys.clone()]),
        Ok(json!(true))
    );
    assert_eq!(
        rig.backend.call(1, "pane_block", vec![keys]),
        Ok(json!({"blocked": true, "held": ["parent:axis:1"]}))
    );
    assert_eq!(
        *lock(&rig.world.lines),
        vec!["INFO: Sensitivity: not written: Close the action editor on this axis first."]
    );
    assert_eq!(
        rig.backend.call(1, "save_write", args.clone()),
        Err(EditorError::Refused(
            "Close the action editor on this axis first.".to_owned()
        ))
    );
    assert_eq!(pieces_of(&rig.world.inner), before, "nothing was written");
    assert_eq!(
        rig.world.inner.run_model(|m| m.library().len()),
        boxes_before
    );
    assert_eq!(rig.world.announced.load(Ordering::SeqCst), 0);
    assert_eq!(
        rig.world
            .inner
            .run_model(|m| m.binding_undo_label())
            .flatten(),
        None,
        "no step was made"
    );
    // The dialog gone: the same Save is written, as one announced step.
    rig.dialog(Dialog::None);
    assert_eq!(rig.backend.call(1, "save_write", args), Ok(json!(true)));
    assert_eq!(rig.world.announced.load(Ordering::SeqCst), 1);
    assert_eq!(
        rig.world
            .inner
            .run_model(|m| m.binding_undo_label())
            .flatten(),
        Some("Sensitivity of X Axis".to_owned())
    );
}

/// 13 S58 (4), 05 S21, 15 S9, 16 S85: a control box dialog that keeps its changes until OK is a
/// box settings dialog with edits not applied, so the Save is refused while it holds edits and
/// goes through once they are dropped. Fails on the old code: the window read only the box
/// drafts (`box_drafts_have_edits`), so held control box edits were never seen.
#[test]
fn save_is_refused_while_a_control_box_dialog_holds_edits() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let args = steps[16]["args"].as_array().expect("save args").clone();
    let keys = json!(["parent:axis:1"]);
    let rig = rig(&golden);
    let before = pieces_of(&rig.world.inner);

    rig.world.inner.run_model(|m| m.set_held_edits(41, true));
    assert_eq!(
        rig.backend.call(1, "pane_holds", vec![keys.clone()]),
        Ok(json!(true))
    );
    assert_eq!(
        rig.backend.call(1, "save_write", args.clone()),
        Err(EditorError::Refused(
            "Close the action editor on this axis first.".to_owned()
        ))
    );
    assert_eq!(pieces_of(&rig.world.inner), before, "nothing was written");
    assert_eq!(rig.world.announced.load(Ordering::SeqCst), 0);

    // The dialog's edits dropped (Cancel, or the dialog closed): the same Save is written.
    rig.world.inner.run_model(|m| m.set_held_edits(41, false));
    assert_eq!(
        rig.backend.call(1, "pane_holds", vec![keys]),
        Ok(json!(false))
    );
    assert_eq!(rig.backend.call(1, "save_write", args), Ok(json!(true)));
    assert_eq!(rig.world.announced.load(Ordering::SeqCst), 1);
}

/// 05 S157 (kept): a Response Curve alone on the axis, made some other way, is read as the
/// Normal curve (Advanced), with the boxes after it left out; there is no Precision.
#[test]
fn a_foreign_response_curve_alone_is_read_as_the_normal_curve() {
    use crate::action_editor_backend::response_curve::write_data;
    let golden = golden();
    let rig = rig_with(&golden, &[]);
    let (curve, deadzone) = read::curve_of_adv(&json!({
        "deadzone": [-0.9, -0.05, 0.05, 0.9], "kind": "PiecewiseLinear",
        "points": [[-1.0, -1.0], [0.0, 0.5], [1.0, 1.0]], "symmetric": false,
    }))
    .expect("the curve");
    rig.world.inner.run_model(|model| {
        let key = InputKey::new(
            golden["guid"].as_str().unwrap_or_default(),
            InputType::JoystickAxis,
            1,
            golden["mode"].as_str().unwrap_or_default(),
        );
        let start = model.starts_of(&key)[0].clone();
        let lane = Lane {
            mode: key.mode.clone(),
            binding: Some(start.clone()),
        };
        let add = |model: &mut ProfileModel, tag: &str| {
            model
                .add_box(
                    tag,
                    InputType::JoystickAxis,
                    lane.clone(),
                    None,
                    &CreateEnv::default(),
                )
                .expect("the box")
        };
        let curve_box = add(model, "response-curve");
        let split = add(model, "split-axis");
        let mut settings = model
            .action(&curve_box)
            .map(gremlin_core::flow::settings_of)
            .expect("the box");
        write_data(&mut settings, Some(&curve), &deadzone);
        model
            .set_box_settings(&curve_box, &settings)
            .expect("its settings");
        // The start's first connection is the curve; the Split Axis follows its out point.
        model.connect(&start, "out", &curve_box).expect("the curve");
        model
            .connect(&curve_box, "out", &split)
            .expect("the output");
    });
    let answer = rig
        .backend
        .call(1, "read", vec![json!("parent:axis:1")])
        .expect("read");
    assert_eq!(answer["has"], json!(true));
    assert_eq!(answer["normal"]["kind"], json!("advanced"));
    assert_eq!(answer["normal"]["adv"]["kind"], json!("PiecewiseLinear"));
    assert_eq!(answer["precision"], Value::Null);
    assert_eq!(answer["button"], Value::Null);
    assert_eq!(answer["left_out"], json!(["Split Axis"]));
}
