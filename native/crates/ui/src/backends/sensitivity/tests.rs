// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity backend held to `testdata/expected.json` (what the old program
//! `_SensitivityBackend` answered, asked of the page and logged, step by step; saved answers kept by hand).
//!
//! All 59 steps run through the backend: the reads, the open pane, the Precision button, the
//! Advanced curves' editors, trace, and the 10 writes (`save_write`, `remove_write`), whose
//! profile is compared with the XML the golden recorded after each, so the reads that follow
//! are checked over the profile the Rust writes made.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use super::*;
use crate::action_editors::curve::Curve;
use crate::backends::layout_profile::test_world::{
    load_context, python_ids, ScenarioFacts, TestWorld,
};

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
    can_delete: Mutex<BTreeSet<String>>,
    dirty: Mutex<bool>,
}

thread_local! {
    /// The page's pending edit (an `Rc`: the page model is main-thread only).
    static PENDING: std::cell::RefCell<Option<PendingEdit>> = const { std::cell::RefCell::new(None) };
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

    fn can_delete(&self, key: &str) -> bool {
        self.ask("canDelete", &[json!(key)]);
        !lock(&self.can_delete).contains(key)
    }

    fn pane_dirty(&self) -> bool {
        self.ask("paneDirty", &[]);
        *lock(&self.dirty)
    }

    fn end_pane(&self) {
        self.ask("endPane", &[]);
    }

    /// The generator's page ran the pending edit inside `applyEdit`.
    fn apply_edit(&self, key: &str, label: &str) -> bool {
        self.ask("applyEdit", &[json!(key), json!(label)]);
        let edit = PENDING.with(|p| p.borrow().clone());
        edit.is_some_and(|edit| edit().is_ok())
    }

    fn set_pending_edit(&self, edit: Option<PendingEdit>) {
        PENDING.with(|p| *p.borrow_mut() = edit);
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
/// names, nothing held down, the log lines kept.
struct FakeWorld {
    inner: Arc<TestWorld>,
    lines: Log,
    traces: Log,
    /// The world knows no name for any stick (the one rule has nothing: S151).
    unnamed: bool,
}

impl OpenProfile for FakeWorld {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.inner.with(f);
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

/// The profile before the first read: what the generator had after adding the four actions.
fn start_xml(golden: &Value) -> String {
    golden["scenarios"][0]["steps"]
        .as_array()
        .and_then(|steps| steps.iter().find(|s| s["name"] == "read"))
        .and_then(|s| s["xml"].as_str())
        .expect("the first read's profile")
        .to_owned()
}

/// The old program's Dual Axis Deadzone on the axis was unfinished (no sticks chosen), so its save
/// left it out while the Root still listed it. The profile the backend read in the old program had
/// it: the same action is put back (it stays out of the saved text here too).
const MISSING: &str = r#"        <action id="00000000-0000-4000-8000-000000000004" type="dual-axis-deadzone">
            <output1-actions/>
            <output2-actions/>
            <property type="string">
                <name>action-label</name>
                <value>Dual Axis Deadzone</value>
            </property>
            <property type="activation-mode">
                <name>activation-mode</name>
                <value>disallowed</value>
            </property>
        </action>
"#;

fn whole(xml: &str) -> String {
    let xml = xml.trim_start_matches('\u{feff}');
    if xml.contains("id=\"00000000-0000-4000-8000-000000000004\"") {
        return xml.to_owned();
    }
    xml.replacen("    </library>", &format!("{MISSING}    </library>"), 1)
}

fn model_of(xml: &str) -> ProfileModel {
    ProfileModel::load(&whole(xml), None, &load_context())
        .unwrap_or_else(|e| panic!("the golden's profile: {e}"))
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

struct Rig {
    backend: SensitivityRust,
    page: Arc<FakePage>,
    world: Arc<FakeWorld>,
    log: Log,
}

fn rig(golden: &Value, xml: &str) -> Rig {
    let inner = TestWorld::from_xml(&whole(xml));
    // New ids must not meet the loaded ones (the ids are compared by order of appearance).
    inner.run_model(|model| python_ids(model, 100));
    inner.set_facts(ScenarioFacts::from_spec(
        &json!({}),
        &json!({"30,False": "A"}),
    ));
    let log: Log = Arc::default();
    let world = Arc::new(FakeWorld {
        inner,
        lines: Arc::default(),
        traces: Arc::default(),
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
        can_delete: Mutex::default(),
        dirty: Mutex::new(false),
    });
    backend.set_page(1, Some(page.clone()));
    backend.set_views(1, Some(Arc::new(FakeViews { log: log.clone() })));
    Rig {
        backend,
        page,
        world,
        log,
    }
}

/// What the generator did to its fake page before a step (`layout.can_delete`,
/// `layout.pane_dirty`).
fn page_before(page: &FakePage, step: usize) {
    let axis_1 = "parent:axis:1".to_owned();
    match step {
        7 => {
            lock(&page.can_delete).insert(axis_1);
        }
        8 | 52 => {
            *lock(&page.dirty) = true;
            lock(&page.can_delete).insert(axis_1);
        }
        10 => *lock(&page.dirty) = false,
        11 | 53 => {
            lock(&page.can_delete).clear();
            *lock(&page.dirty) = false;
        }
        _ => {}
    }
}

#[test]
fn the_golden_replays_over_the_backend() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let start = start_xml(&golden);
    let rig = rig(&golden, &start);
    assert_eq!(
        rig.world.inner.xml().trim_start_matches('\u{feff}'),
        start.trim_start_matches('\u{feff}'),
        "the start profile reads back as it was written"
    );
    let mut compared = 0;
    for (index, step) in steps.iter().enumerate() {
        let name = step["name"].as_str().unwrap_or_default();
        let what = format!("step {index} {name} {}", step["args"]);
        page_before(&rig.page, index);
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
            // The write made the profile the old program saved (ids by order of first appearance).
            assert_eq!(
                write::tests::normalised(&rig.world.inner.xml()),
                write::tests::normalised(xml),
                "{what}: the profile"
            );
        }
        compared += 1;
    }
    // All 59 steps, the 10 of Save and Remove included, run through the backend.
    assert_eq!(steps.len(), 59);
    assert_eq!(compared, 59);
}

/// CHECK-BC finding C (SMOKE2): saving the Sensitivity window again makes new pieces (the
/// action the axis had is replaced), so an Axis Sensitivity the user labelled "Label sens
/// <23>" comes back as "Normal" under a new id. The old program does the same (`_new_piece` labels
/// the new action "Normal"; the old program's run: label "Label sens <23>" and id 0c7ad942 before,
/// "Normal" and id 972f31fa after, output range 60). Matches the old program.
#[test]
fn saving_again_replaces_a_relabelled_sensitivity_with_normal_as_python_does() {
    let golden = golden();
    let steps = golden["scenarios"][0]["steps"].as_array().expect("steps");
    let args = steps[16]["args"].as_array().expect("save args").clone();
    let first = rig(&golden, &start_xml(&golden));
    first
        .backend
        .call(1, "save_write", args.clone())
        .expect("first save");
    let written = first.world.inner.xml();
    assert_eq!(written.matches("type=\"axis-sensitivity\"").count(), 1);
    let relabelled = written.replacen(
        "<value>Normal</value>",
        "<value>Label sens &lt;23&gt;</value>",
        1,
    );
    assert!(relabelled.contains("Label sens"));
    let second = rig(&golden, &relabelled);
    second
        .backend
        .call(1, "save_write", args)
        .expect("second save");
    let saved = second.world.inner.xml();
    assert!(!saved.contains("Label sens"), "{saved}");
    assert_eq!(saved.matches("type=\"axis-sensitivity\"").count(), 1);
    assert!(saved.contains("<value>Normal</value>"));
}

#[test]
fn trace_lines_go_to_the_window_trace() {
    let golden = golden();
    let rig = rig(&golden, &start_xml(&golden));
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
    let rig = rig(&golden, &start_xml(&golden));
    let error = rig.backend.call(1, "nonsense", vec![]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no such part: the Sensitivity window's backend has no call 'nonsense'"
    );
}

#[test]
fn without_a_page_nothing_is_present_and_no_pane_blocks() {
    let golden = golden();
    let rig = rig(&golden, &start_xml(&golden));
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
fn the_button_condition_is_what_python_wrote() {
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
        let model = model_of(steps[step]["xml"].as_str().expect("xml"));
        let ours = button.condition_element(works);
        let written = model
            .library()
            .iter()
            .filter(|a| a.attribute("type") == Some("condition"))
            .find(|a| a.child("condition") == Some(&ours))
            .unwrap_or_else(|| panic!("step {step}: no Condition tests {button:?} as {works}"));
        assert_eq!(Button::from_condition(written), Some(button), "step {step}");
    }
}

#[test]
fn idents_are_json_text_as_python_writes_them() {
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

/// The old program's `AxisSensitivityData._from_xml`: an unknown shape or gentle end reads as the
/// default and out-of-range numbers are set to the nearest end (S151). A profile file can
/// hold any text, so the read applies the same rules.
#[test]
fn an_axis_sensitivity_in_the_file_reads_as_python_loads_it() {
    use crate::action_editor_backend::fields::set_property;
    let golden = golden();
    let rig = rig(&golden, &start_xml(&golden));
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
    let rig = rig(&golden, &start_xml(&golden));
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
    let rig = rig(&golden, &start_xml(&golden));
    let world = Arc::new(FakeWorld {
        inner: rig.world.inner.clone(),
        lines: Arc::default(),
        traces: Arc::default(),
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
