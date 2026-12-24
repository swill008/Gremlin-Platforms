// SPDX-License-Identifier: GPL-3.0-only

//! The plan before inserting a flow and the red marks (contract D 5.3): 16 S194-S197, 08 S149,
//! 09 S200, 10 S69, S83; D-Q1 a, D-Q9 a, D-Q11 b, D-Q12 a. Every test but the pin
//! (`the_moved_line_builders_answer_as_before`) fails on the old code by not compiling (no
//! `plan_flow`, no `lacks`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::action_library::{FlowLevel, FlowOscTarget, OpenEnd, SavedFlow};
use crate::device_pack::{
    read_zip, KnownDevice, LiveDevice, OscIdent, PackImport, PackStore, PackWorld, Pictures,
};
use crate::event::InputType;
use crate::flow::{Lane, Place};
use crate::flow_insert::lacks::lacks;
use crate::flow_insert::plan::{plan_flow, FlowPlan};
use crate::flow_insert::plan_facts::PlanFacts;
use crate::flow_insert::{InsertAt, InsertChoices};
use crate::library_copy::support::Dir;
use crate::library_copy::{Choices, Onto, PackPort};
use crate::modules::UUID_OSC;
use crate::profile_model::{Controls, InputKey, LoadContext, ProfileModel};
use crate::profile_xml::{parse_element, Element};
use crate::stores::PackMembers;

type Doc = Map<String, Value>;

/// The stick a flow is dropped on.
const STICK: &str = "97b77b40-07d8-11f0-8028-444553540000";
/// Another stick a box can name.
const THROTTLE: &str = "12345678-1234-1234-1234-1234567890ab";

// ---- the program's two ports, faked ----------------------------------------------------------

/// The Logical Device's and OSC's files and the output drivers.
#[derive(Default)]
struct World {
    vjoys: Vec<i64>,
    logical: Vec<(InputType, i64)>,
    osc: Vec<(InputType, i64)>,
    targets: Vec<Doc>,
}

impl PackWorld for World {
    fn logical_by_uid(&self, _uid: &str) -> bool {
        false
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        self.logical.contains(&(kind, number))
    }
    fn logical_create(
        &self,
        _kind: InputType,
        _number: i64,
        _uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        Err("not in a plan".to_owned())
    }
    fn logical_remove(&self, _uid: &str) {}
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        _uid: Option<&str>,
        kind: InputType,
        number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        let here = self.osc.contains(&(kind, number));
        (here.then(|| (kind.name().to_owned(), number)), None)
    }
    fn osc_create(&self, _row: &Doc) -> Option<String> {
        None
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn logical_delete(&self, _kind: InputType, _number: i64) {}
    fn osc_row_of_uid(&self, _uid: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, _uid: &str) {}
    fn osc_targets(&self) -> Vec<Doc> {
        self.targets.clone()
    }
    fn osc_target_add(&self, _target: &Doc) -> Result<(), String> {
        Err("not in a plan".to_owned())
    }
    fn osc_target_remove(&self, _id: &str) {}
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        self.vjoys.contains(&number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        format!("Key {ident}")
    }
}

/// The module store: the live vJoys and the devices this PC knows. Nothing is written.
#[derive(Default)]
struct Store {
    live: Vec<LiveDevice>,
    known: Vec<KnownDevice>,
}

fn refused() -> io::Error {
    io::Error::other("not in a plan")
}

impl PackStore for Store {
    fn match_known_device(&self, name: &str, guid: &str) -> Option<KnownDevice> {
        self.known
            .iter()
            .find(|k| (!guid.is_empty() && k.guid == guid) || (!name.is_empty() && k.name == name))
            .cloned()
    }
    fn live_devices(&self) -> Vec<LiveDevice> {
        self.live.clone()
    }
    fn unplugged_limits(&self, _guid: &str) -> Option<Controls> {
        None
    }
    fn module_file(&self, _name: &str, _guid: &str) -> PathBuf {
        PathBuf::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> io::Result<PathBuf> {
        Err(refused())
    }
    fn damage_of(&self, _path: &Path) -> String {
        String::new()
    }
    fn damage_state(&self, _path: &Path) -> crate::module_file_io::DamageState {
        crate::module_file_io::DamageState::default()
    }
    fn replace(&self, _path: &Path, _data: &[u8], _who: &str, _force: bool) -> io::Result<()> {
        Err(refused())
    }
    fn delete_path(&self, _path: &Path) -> io::Result<()> {
        Err(refused())
    }
    fn put_picture_at(&self, _dest: &Path, _data: &[u8]) -> io::Result<()> {
        Err(refused())
    }
    fn archive_stamp(&self) -> String {
        String::new()
    }
    fn folder_name_for(&self, shown: &str) -> String {
        shown.to_owned()
    }
    fn device_kind(&self, _guid: &str, _name: &str) -> String {
        String::new()
    }
    fn photo_key_matches(&self, _data: &[u8], _doc: &Doc, _base: &Path) -> bool {
        false
    }
    fn write_device_photo(&self, _base: &Path, _data: &[u8]) -> io::Result<()> {
        Err(refused())
    }
    fn known_devices(&self) -> Vec<KnownDevice> {
        self.known.clone()
    }
    fn makes_device_photo(&self, _doc: &Doc) -> bool {
        false
    }
    fn stage_images(&self, _files: &Pictures) -> HashMap<String, String> {
        HashMap::new()
    }
    fn id_key(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
    fn dir_of_id(&self, _key: &str) -> Option<PathBuf> {
        None
    }
    fn device_dir(&self, _name: &str, _guid: &str) -> PathBuf {
        PathBuf::new()
    }
    fn shown_name_of(&self, name: &str, _guid: &str) -> String {
        name.to_owned()
    }
    fn existing_device_folder(&self, _name: &str, _guid: &str, _key: &str) -> Option<PathBuf> {
        None
    }
    fn new_device_folder(
        &self,
        _name: &str,
        _guid: &str,
        _key: &str,
        _existing: Option<&Path>,
    ) -> io::Result<(PathBuf, Option<PathBuf>)> {
        Err(refused())
    }
    fn write_file(&self, _path: &Path, _data: &[u8]) -> io::Result<()> {
        Err(refused())
    }
    fn dirs_changed(&self) {}
}

/// A PC with these vJoys (8 buttons, 2 axes and 1 hat each) and the Throttle known by name.
fn pc(vjoys: &[i64]) -> (World, Store) {
    let world = World {
        vjoys: vjoys.to_vec(),
        ..World::default()
    };
    let store = Store {
        live: vjoys
            .iter()
            .map(|n| LiveDevice {
                guid: format!("{n:08x}-0000-4000-8000-0000000000aa"),
                button_count: 8,
                hat_count: 1,
                axis_count: 2,
                axis_indices: vec![1, 2],
                is_virtual: true,
                vjoy_id: *n,
            })
            .collect(),
        known: vec![KnownDevice {
            name: "Throttle".to_owned(),
            guid: THROTTLE.to_owned(),
            connected: true,
        }],
    };
    (world, store)
}

fn target(id: &str, name: &str, host: &str, port: i64) -> Doc {
    json!({"id": id, "name": name, "host": host, "port": port})
        .as_object()
        .cloned()
        .unwrap()
}

// ---- boxes, flows and profiles ---------------------------------------------------------------

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn action(id: &str, tag: &str, inside: &str) -> String {
    format!("<action id=\"{id}\" type=\"{tag}\">{inside}</action>")
}

fn vjoy_box(id: &str, vjoy: i64, kind: &str, number: i64) -> String {
    let inside = prop("int", "vjoy-device-id", &vjoy.to_string())
        + &prop("string", "vjoy-input-type", kind)
        + &prop("int", "vjoy-input-id", &number.to_string());
    action(id, "map-to-vjoy", &inside)
}

/// A Condition whose one test is **current mode is** these modes.
fn mode_test(id: &str, modes: &[&str]) -> String {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    let test =
        prop("string", "condition-type", "current_mode") + &format!("<modes>{modes}</modes>");
    action(id, "condition", &format!("<condition>{test}</condition>"))
}

fn change_mode(id: &str, to: &str) -> String {
    let inside = prop("string", "change-type", "Switch")
        + &format!("<target-mode>{}</target-mode>", prop("string", "name", to));
    action(id, "change-mode", &inside)
}

fn logical_box(id: &str, kind: &str, number: i64) -> String {
    let inside = prop("string", "logical-input-type", kind)
        + &prop("int", "logical-input-id", &number.to_string());
    action(id, "map-to-logical-device", &inside)
}

/// A Condition on an input of `device` (OSC's, or a stick's).
fn input_test(id: &str, device: &str, kind: &str, number: i64) -> String {
    let input = prop("string", "device-guid", device)
        + &prop("string", "input-type", kind)
        + &prop("int", "input-id", &number.to_string());
    let test = prop("string", "condition-type", "joystick") + &format!("<input>{input}</input>");
    action(id, "condition", &format!("<condition>{test}</condition>"))
}

fn send_osc(id: &str, to: &str, name: &str) -> String {
    let inside = prop("string", "target", to)
        + &prop("string", "target-name", name)
        + &prop("string", "address", "/gear");
    action(id, "send-osc", &inside)
}

fn keys_box(id: &str) -> String {
    action(id, "map-to-keyboard", "")
}

fn sound_box(id: &str, path: &str) -> String {
    action(id, "play-sound", &prop("string", "filename", path))
}

fn program_box(id: &str, path: &str) -> String {
    let inside = prop("string", "executable", path) + &prop("string", "arguments", "--quiet");
    action(id, "run-command", &inside)
}

fn element(block: &str) -> Element {
    parse_element(block).unwrap_or_else(|e| panic!("{e}: {block}"))
}

fn flow(name: &str, blocks: &[String], osc_targets: Vec<FlowOscTarget>) -> SavedFlow {
    let boxes: Vec<Element> = blocks.iter().map(|b| element(b)).collect();
    let first = boxes[0].attribute("id").unwrap_or_default().to_owned();
    SavedFlow {
        name: name.to_owned(),
        description: String::new(),
        level: FlowLevel::Simple,
        boxes,
        open_ends: vec![OpenEnd { n: 1, to: first }],
        osc_targets,
        osc_inputs: Vec::new(),
        stick: None,
        texts: None,
    }
}

fn uuid(prefix: u32, n: usize) -> String {
    format!("{prefix:08x}-0000-4000-8000-{n:012x}")
}

/// A profile with these modes ((name, parent)) and, for each use, a button of the stick in
/// that mode whose start connects to a Map to vJoy box sending to (vjoy, kind, number).
fn profile(modes: &[(&str, Option<&str>)], uses: &[(&str, i64, &str, i64)]) -> ProfileModel {
    let modes: String = modes
        .iter()
        .map(|(name, parent)| match parent {
            Some(p) => format!("<mode parent=\"{p}\">{name}</mode>"),
            None => format!("<mode>{name}</mode>"),
        })
        .collect();
    let mut inputs = String::new();
    let mut library = String::new();
    for (n, (mode, vjoy, kind, number)) in uses.iter().enumerate() {
        let (start, connection, target) = (uuid(0x5, n), uuid(0xc, n), uuid(0xa, n));
        inputs.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>{mode}</mode><input-id>{}</input-id><binding id=\"{start}\"><behavior>button</behavior><connect id=\"{connection}\" to=\"{target}\"/></binding></input>",
            20 + n
        ));
        library.push_str(&vjoy_box(&target, *vjoy, kind, *number));
    }
    ProfileModel::load(
        &format!(
            "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes>{modes}</modes><library>{library}</library><inputs>{inputs}</inputs></profile>"
        ),
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn default_only() -> ProfileModel {
    profile(&[("Default", None)], &[])
}

fn chart() -> InsertAt {
    InsertAt::Chart {
        lane: Lane {
            mode: "Default".to_owned(),
            binding: None,
        },
        place: Place { x: 400, y: 80 },
    }
}

fn on_button(number: i64) -> InsertAt {
    InsertAt::Control {
        key: InputKey::new(STICK, InputType::JoystickButton, number, "Default"),
    }
}

fn plan_with(
    flow: &SavedFlow,
    model: &ProfileModel,
    (world, store): &(World, Store),
    at: &InsertAt,
    choices: &InsertChoices,
) -> FlowPlan {
    let facts = PlanFacts::gather(flow, world, store);
    plan_flow(flow, model, &facts, at, choices)
}

fn planned(flow: &SavedFlow, model: &ProfileModel, pc: &(World, Store), at: &InsertAt) -> FlowPlan {
    plan_with(flow, model, pc, at, &InsertChoices::default())
}

/// The registry with Change Mode and Condition declaring the modes their settings name, as the
/// actions crate's own readers do (`change_mode::target_modes`, `mode_test::modes_named`).
fn with_mode_kinds<R>(f: impl FnOnce() -> R) -> R {
    fn targets(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            if e.tag == "target-mode" {
                out.extend(crate::wiring::property_text(e, "name"));
            }
            stack.extend(e.elements());
        }
        out
    }
    fn tested(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            let test = e.tag == "condition"
                && crate::wiring::property_text(e, "condition-type").as_deref()
                    == Some("current_mode");
            if test {
                let modes = e.child("modes").into_iter().flat_map(Element::elements);
                out.extend(modes.filter_map(Element::text).map(|m| m.trim().to_owned()));
            }
            stack.extend(e.elements());
        }
        out
    }
    let declarations = crate::action_registry::all()
        .iter()
        .cloned()
        .map(|mut d| {
            d.modes = match d.tag {
                "change-mode" => Some(targets),
                "condition" => Some(tested),
                _ => d.modes,
            };
            d
        })
        .collect();
    crate::action_registry::with_declarations(declarations, f)
}

fn output_json(plan: &FlowPlan) -> Value {
    plan.before_json()["outputs"].clone()
}

// ---- the pin: the moved line builders answer as before (D-Q1 a) -------------------------------
// Passes on the old code by design: it reads the four builders only through the pack's own
// public plan (`PackImport::plan_wires` and `PackPort::plan_wires`), which exist before and
// after the move, and pins their answers.

const PIN_LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;
const PIN_MODULE: &str = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;

fn pin_pack() -> Vec<u8> {
    let children = [
        logical_box(&uuid(0xb1, 1), "button", 3),
        input_test(&uuid(0xb1, 2), UUID_OSC, "button", 5),
        send_osc(&uuid(0xb1, 3), "t1", "Desk"),
        send_osc(&uuid(0xb1, 4), "t2", "Mixer"),
        send_osc(&uuid(0xb1, 5), "t3", "Lost"),
        input_test(&uuid(0xb1, 6), THROTTLE, "button", 2),
    ];
    let connects: String = (1..=children.len())
        .map(|n| {
            format!(
                "<connect id=\"{}\" point=\"out\" to=\"{}\"/>",
                uuid(0xcc, n),
                uuid(0xb1, n)
            )
        })
        .collect();
    let holder = action(&uuid(0xb0, 0), "smart-toggle", &connects);
    let input = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"{}\"><behavior>button</behavior><connect id=\"{}\" to=\"{}\"/></binding></input>",
        uuid(0x55, 0),
        uuid(0xcd, 0),
        uuid(0xb0, 0)
    );
    let mut actions = vec![holder];
    actions.extend(children);
    let wires = json!({
        "modes": [{"name": "Default", "inputs": [input]}],
        "actions": actions,
        "tree": {"Default": ""},
        "oscTargets": [{"id": "t2", "name": "Mixer", "host": "10.0.0.5", "port": 9000}],
    })
    .to_string();
    let members = [
        ("gmap.json", PIN_LABEL.to_owned()),
        ("module.json", PIN_MODULE.to_owned()),
        ("bindings/wires.json", wires),
    ];
    PackMembers {
        members: members
            .iter()
            .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
            .collect(),
    }
    .write()
    .unwrap()
}

#[test]
fn the_moved_line_builders_answer_as_before() {
    let (mut world, store) = pc(&[1]);
    world.targets = vec![target("h1", "desk", "10.0.0.9", 8001)];
    let import = PackImport::new(&store, &world);
    let bytes = pin_pack();
    let loaded = read_zip(&bytes).unwrap_or_else(|e| panic!("{e}"));
    let chosen: HashSet<String> = ["wire:Default".to_owned()].into_iter().collect();
    let plan = import.plan_wires(&loaded, &chosen, None);
    assert_eq!(plan.actions.len(), 7, "every box is reached");
    assert_eq!(
        plan.missing_logical,
        vec![("button".to_owned(), 3, String::new())]
    );
    assert_eq!(
        Value::Array(plan.missing_osc.into_iter().map(Value::Object).collect()),
        json!([{"uid": null, "type": "button", "id": 5, "label": ""}])
    );
    assert_eq!(
        plan.osc_target_moves,
        BTreeMap::from([("t1".to_owned(), "h1".to_owned())])
    );
    assert_eq!(
        Value::Array(plan.osc_targets.into_iter().map(Value::Object).collect()),
        json!([{"id": "t2", "name": "Mixer", "host": "10.0.0.5", "port": 9000}])
    );
    assert_eq!(plan.lost_osc_targets, ["Lost"]);
    assert_eq!(plan.other_devices, [THROTTLE]);
    let dir = Dir::new();
    let path = dir.path("pin.gmap");
    std::fs::write(&path, &bytes).unwrap();
    let choices = Choices::default();
    let onto = Onto {
        guid: STICK,
        choices: &choices,
        keep_links: false,
        keep_places: false,
    };
    let wired = PackPort::plan_wires(
        &import,
        &path,
        &["wire:Default".to_owned()],
        None,
        &onto,
        None,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(wired.other_devices, ["Throttle"]);
    assert_eq!(
        wired.missing_logical,
        vec![("button".to_owned(), 3, String::new())]
    );
    assert_eq!(wired.osc_targets, ["Mixer"]);
    assert_eq!(wired.osc_inputs, [""]);
}

// ---- S194, S195: the outputs --------------------------------------------------------------------

/// S194, 10 S83: vJoy 1 is here and nothing of the profile sends to it: no box.
#[test]
fn a_flow_with_nothing_to_choose_needs_no_box() {
    let flow = flow("Press", &[vjoy_box("b1", 1, "button", 1)], vec![]);
    let model = profile(&[("Default", None)], &[("Default", 1, "button", 2)]);
    let plan = planned(&flow, &model, &pc(&[1, 2]), &chart());
    assert!(!plan.needs_choice(), "{plan:?}");
    assert_eq!(
        output_json(&plan),
        json!([{"name": "vJoy 1", "actions": 1, "here": true, "to": "vJoy 1", "choices": [],
                "shared": 0, "inUse": 0}])
    );
}

/// S195: vJoy 4 isn't on this PC; Send them to offers the vJoys nothing uses first (the
/// profile uses vJoy 1), and the first of them is chosen.
#[test]
fn a_vjoy_this_pc_lacks_needs_a_choice_unused_first() {
    let flow = flow("Press", &[vjoy_box("b1", 4, "button", 1)], vec![]);
    let model = profile(&[("Default", None)], &[("Default", 1, "button", 7)]);
    let plan = planned(&flow, &model, &pc(&[1, 2, 3]), &chart());
    assert!(plan.needs_choice());
    assert_eq!(
        output_json(&plan),
        json!([{"name": "vJoy 4", "actions": 1, "here": false, "to": "vJoy 2",
                "choices": ["vJoy 2", "vJoy 3", "vJoy 1"], "shared": 0, "inUse": 0}])
    );
    // The user's pick is kept, and the plan's lines follow it.
    let choices = InsertChoices {
        outputs: BTreeMap::from([("vJoy 4".to_owned(), "vJoy 3".to_owned())]),
        ..InsertChoices::default()
    };
    let picked = plan_with(&flow, &model, &pc(&[1, 2, 3]), &chart(), &choices);
    assert_eq!(picked.outputs[0].to, "vJoy 3");
}

/// S195, D-Q11 b: vJoy 1 button 1 is used by another action of the profile, in Default and
/// again with the use only in another mode: in use either way, the flow's own vJoy chosen
/// first. A use of another button of vJoy 1 is not "in use".
#[test]
fn an_output_the_profile_uses_needs_a_choice_with_the_flows_vjoy_first() {
    let flow = flow("Press", &[vjoy_box("b1", 1, "button", 1)], vec![]);
    let modes = [("Default", None), ("Combat", Some("Default"))];
    for mode in ["Default", "Combat"] {
        let model = profile(&modes, &[(mode, 1, "button", 1)]);
        let plan = planned(&flow, &model, &pc(&[1, 2]), &chart());
        assert!(plan.needs_choice(), "used in {mode}");
        assert_eq!(
            output_json(&plan),
            json!([{"name": "vJoy 1", "actions": 1, "here": true, "to": "vJoy 1",
                    "choices": ["vJoy 2", "vJoy 1"], "shared": 0, "inUse": 1}]),
            "used in {mode}"
        );
    }
    let model = profile(&modes, &[("Combat", 1, "button", 2)]);
    let plan = planned(&flow, &model, &pc(&[1, 2]), &chart());
    assert_eq!(plan.outputs[0].in_use, 0);
    assert!(!plan.needs_choice());
}

// ---- S196: the modes ----------------------------------------------------------------------------

/// S196: a Condition tests Landing, which the profile lacks: listed, made under Default, and
/// Create is selected at first; with no Default the line says it is made at the top.
#[test]
fn a_mode_the_flow_tests_that_the_profile_lacks_needs_a_choice() {
    with_mode_kinds(|| {
        let flow = flow(
            "By mode",
            &[mode_test("b1", &["Default", "Landing"])],
            vec![],
        );
        let plan = planned(&flow, &default_only(), &pc(&[1]), &chart());
        assert_eq!(plan.tests_modes, ["Landing"]);
        assert!(plan.needs_choice());
        let first = plan.first_choices();
        assert_eq!(first.make_modes, ["Landing"]);
        let plan = plan_with(&flow, &default_only(), &pc(&[1]), &chart(), &first);
        assert_eq!(
            plan.before_json()["testsModes"],
            json!([{"mode": "Landing", "create": true, "under": "Default"}])
        );
        let cleared = plan_with(
            &flow,
            &default_only(),
            &pc(&[1]),
            &chart(),
            &InsertChoices::default(),
        );
        assert_eq!(cleared.before_json()["testsModes"][0]["create"], false);
        let no_default = profile(&[("Flight", None)], &[]);
        let plan = planned(&flow, &no_default, &pc(&[1]), &chart());
        assert_eq!(plan.tests_modes, ["Default", "Landing"]);
        assert_eq!(plan.before_json()["testsModes"][0]["under"], "");
    });
}

/// 08 S149, 05 S93: a Change Mode to a mode the profile lacks is no reason to ask.
#[test]
fn a_change_mode_target_the_profile_lacks_is_not_a_reason() {
    with_mode_kinds(|| {
        let flow = flow("Go", &[change_mode("b1", "Landing")], vec![]);
        // The registry names the target (the hook is in place), yet the plan doesn't list it.
        assert_eq!(action_registry_modes(&flow.boxes[0]), ["Landing"]);
        let plan = planned(&flow, &default_only(), &pc(&[1]), &chart());
        assert!(plan.tests_modes.is_empty());
        assert!(!plan.needs_choice());
    });
}

fn action_registry_modes(action: &Element) -> Vec<String> {
    crate::action_registry::modes_named(action)
}

// ---- S197, 09 S200: Logical Device and OSC --------------------------------------------------------

/// S197, 09 S200, D-Q9 a: a Logical Device input, an OSC input and an OSC target the profile
/// lacks each ask, with Create; the target is made from the flow's own row. A target here
/// under another id with the same name asks nothing: the boxes are pointed at it.
#[test]
fn a_missing_logical_input_osc_input_or_osc_target_needs_a_choice() {
    let pc = pc(&[1]);
    let model = default_only();
    let logical = flow("L", &[logical_box("b1", "button", 3)], vec![]);
    let plan = planned(&logical, &model, &pc, &chart());
    assert!(plan.needs_choice());
    assert_eq!(plan.before_json()["missingLogical"], json!(["Button 3"]));
    assert_eq!(plan.first_choices().make_logical, ["Button 3"]);

    let osc = flow("O", &[input_test("b1", UUID_OSC, "button", 5)], vec![]);
    let plan = planned(&osc, &model, &pc, &chart());
    assert!(plan.needs_choice());
    assert_eq!(
        plan.before_json()["addsOsc"],
        json!({"inputs": ["Button 5"], "targets": []})
    );
    assert_eq!(plan.first_choices().make_osc_inputs, ["Button 5"]);

    let row = FlowOscTarget {
        id: "t9".to_owned(),
        name: "Mixer".to_owned(),
        host: "10.0.0.5".to_owned(),
        port: 9000,
    };
    let sends = flow("S", &[send_osc("b1", "t9", "Mixer")], vec![row]);
    let plan = planned(&sends, &model, &pc, &chart());
    assert!(plan.needs_choice());
    assert_eq!(
        plan.before_json()["addsOsc"],
        json!({"inputs": [], "targets": ["Mixer"]})
    );
    assert_eq!(plan.first_choices().make_osc_targets, ["t9"]);
    assert!(plan
        .facts
        .does
        .contains(&"Sends to a network address: 10.0.0.5, port 9000 (Send OSC)".to_owned()));

    let (mut world, store) = (
        World {
            vjoys: vec![1],
            ..World::default()
        },
        Store::default(),
    );
    world.targets = vec![target("h1", "MIXER", "10.0.0.9", 8001)];
    let plan = plan_with(
        &sends,
        &model,
        &(world, store),
        &chart(),
        &InsertChoices::default(),
    );
    assert!(!plan.needs_choice(), "{plan:?}");
    assert_eq!(
        plan.osc_target_moves,
        BTreeMap::from([("t9".to_owned(), "h1".to_owned())])
    );
    assert!(plan
        .facts
        .does
        .contains(&"Sends to a network address: 10.0.0.9, port 8001 (Send OSC)".to_owned()));
}

/// D-Q9 a, 09 S200: a target the profile lacks and the flow has no row for is one the flow
/// can't bring: listed, with nothing to Create.
#[test]
fn an_osc_target_with_no_row_is_one_the_flow_cant_bring() {
    let flow = flow("S", &[send_osc("b1", "t7", "Desk")], vec![]);
    let plan = planned(&flow, &default_only(), &pc(&[1]), &chart());
    assert!(plan.osc_targets.is_empty());
    assert_eq!(plan.lost_osc_targets, ["Desk"]);
    assert!(plan.needs_choice());
    let json = plan.before_json();
    assert_eq!(json["lostOscTargets"], json!(["Desk"]));
    assert_eq!(json["addsOsc"]["targets"], json!([]));
    assert!(plan.first_choices().make_osc_targets.is_empty());
}

// ---- S197, 08 S149: what arrives without a question ----------------------------------------------

/// S197, 08 S149: keys, a network address, a sound and a program ask nothing, yet the box lists
/// them when it opens (here for a vJoy this PC lacks): "Types keys", the address, the sound
/// (not on this PC) and the program with Link....
#[test]
fn keys_addresses_sounds_and_programs_ask_nothing_but_are_listed() {
    let (mut world, store) = pc(&[1]);
    world.targets = vec![target("h1", "Desk", "10.0.0.9", 8001)];
    let pc = (world, store);
    let quiet = [
        keys_box("b1"),
        send_osc("b2", "h1", "Desk"),
        sound_box("b3", "C:\\Sounds\\boom.wav"),
        program_box("b4", "C:\\Games\\tool.exe"),
    ];
    let model = default_only();
    let plan = planned(&flow("Quiet", &quiet, vec![]), &model, &pc, &on_button(4));
    assert!(!plan.needs_choice(), "{plan:?}");
    let mut loud = quiet.to_vec();
    loud.push(vjoy_box("b5", 4, "button", 1));
    let plan = planned(&flow("Loud", &loud, vec![]), &model, &pc, &on_button(4));
    assert!(plan.needs_choice());
    assert_eq!(
        plan.before_json()["facts"],
        json!({
            "links": [{"kind": "program", "path": "C:\\Games\\tool.exe", "arguments": "--quiet",
                       "inputs": ["Button 4 in Default"]}],
            "does": [
                "Types keys: Button 4 in Default",
                "Sends to a network address: 10.0.0.9, port 8001 (Send OSC)",
                "Plays a sound: C:\\Sounds\\boom.wav (not on this PC)",
            ],
        })
    );
    // Dropped on empty chart, the lines name no control.
    let plan = plan_flow(
        &flow("Loud", &loud, vec![]),
        &model,
        &PlanFacts::gather(&flow("Loud", &loud, vec![]), &pc.0, &pc.1),
        &chart(),
        &InsertChoices::default(),
    );
    assert_eq!(plan.facts.does[0], "Types keys");
    assert!(plan.facts.links[0].inputs.is_empty());
}

/// The vJoy controls the vJoy here lacks are said, as an import says them (08 S139).
#[test]
fn controls_this_vjoy_lacks_are_listed() {
    let flow = flow("Big", &[vjoy_box("b1", 1, "button", 30)], vec![]);
    let plan = planned(&flow, &default_only(), &pc(&[1]), &chart());
    assert_eq!(
        plan.facts.does,
        ["vJoy 1 here doesn't have Button 30. Actions that send to it do nothing."]
    );
    assert!(!plan.needs_choice());
}

/// S197, detail 3.10 c: the closing line counts the boxes and names the control; with nothing
/// connected it names none.
#[test]
fn the_closing_line_counts_the_boxes_and_names_the_control() {
    let boxes = [
        vjoy_box("b1", 1, "button", 1),
        vjoy_box("b2", 1, "button", 2),
        keys_box("b3"),
    ];
    let flow = flow("Toggle by mode", &boxes, vec![]);
    let model = default_only();
    let onto = planned(&flow, &model, &pc(&[1]), &on_button(4));
    let json = onto.before_json();
    assert_eq!(json["title"], "Before you insert \"Toggle by mode\"");
    assert_eq!(json["whose"], "profile");
    assert_eq!(
        json["closing"],
        "Inserting only adds: copies of the flow's 3 boxes, connected to Button 4 where you \
         dropped it. Nothing in your profile is replaced. One Undo takes the whole insert back."
    );
    let dropped = planned(&flow, &model, &pc(&[1]), &chart());
    assert_eq!(
        dropped.closing(),
        "Inserting only adds: copies of the flow's 3 boxes, where you dropped it. Nothing in \
         your profile is replaced. One Undo takes the whole insert back."
    );
}

/// 08 S149: no whole-device lines for a flow (no mode counts, no map pictures, no backup): the
/// box's keys are Copy's plus the insert's own, and Copy's "makes modes" stays empty.
#[test]
fn whole_device_lines_are_never_shown_for_a_flow() {
    with_mode_kinds(|| {
        let boxes = [
            mode_test("b1", &["Landing"]),
            vjoy_box("b2", 4, "button", 1),
        ];
        let plan = planned(
            &flow("F", &boxes, vec![]),
            &default_only(),
            &pc(&[1]),
            &chart(),
        );
        let json = plan.before_json();
        let keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "title",
                "whose",
                "facts",
                "outputs",
                "missingLogical",
                "makesModes",
                "addsOsc",
                "otherDevices",
                "refused",
                "testsModes",
                "lostOscTargets",
                "closing"
            ]
        );
        assert_eq!(json["makesModes"], json!([]));
        assert_eq!(json["facts"]["does"], json!([]));
    });
}

/// 08 S117 through the moved builder: another stick a box names is listed by name; the stick
/// the flow is dropped on is not another device.
#[test]
fn other_devices_are_named_but_not_the_one_dropped_on() {
    let boxes = [
        input_test("b1", THROTTLE, "button", 2),
        input_test("b2", STICK, "button", 3),
    ];
    let flow = flow("Both", &boxes, vec![]);
    let plan = planned(&flow, &default_only(), &pc(&[1]), &on_button(4));
    assert_eq!(plan.other_devices, ["Throttle"]);
    assert!(!plan.needs_choice());
    let plan = plan_with(
        &flow,
        &default_only(),
        &pc(&[1]),
        &chart(),
        &InsertChoices::default(),
    );
    assert_eq!(plan.other_devices.len(), 2);
}

/// The user's Q3 a, 08 S120: dropped on a control, the copy moves open end 1's stick to the
/// control's, so the plan doesn't call it another device; on empty chart it keeps its id and
/// stays listed. A third stick is always another device.
#[test]
fn the_flows_own_stick_is_no_other_device_once_dropped_on_a_control() {
    let third = "abcdef01-2345-4678-9abc-def012345678";
    let boxes = [
        input_test("b1", THROTTLE, "button", 2),
        input_test("b2", third, "button", 1),
    ];
    let mut flow = flow("Own stick", &boxes, vec![]);
    flow.stick = Some("{12345678-1234-1234-1234-1234567890AB}".to_owned());
    let onto = planned(&flow, &default_only(), &pc(&[1]), &on_button(4));
    assert_eq!(onto.other_devices, [third]);
    let dropped = planned(&flow, &default_only(), &pc(&[1]), &chart());
    assert_eq!(dropped.other_devices, ["Throttle", third]);
}

// ---- D-Q12 a: the red marks ---------------------------------------------------------------------

/// S196, S197, 09 S200, D-Q12 a: each of the five sentences (words table D19-D23), and none for
/// a box that names nothing missing (a Change Mode target is no reason, 08 S149).
#[test]
fn a_box_naming_a_missing_mode_or_input_is_marked_red() {
    with_mode_kinds(|| {
        let boxes: Vec<Element> = [
            mode_test("b1", &["Default", "Landing"]),
            logical_box("b2", "button", 3),
            input_test("b3", UUID_OSC, "button", 5),
            send_osc("b4", "t9", "Mixer"),
            sound_box("b5", "C:\\Sounds\\boom.wav"),
            vjoy_box("b6", 1, "button", 1),
            mode_test("b7", &["Default"]),
            change_mode("b8", "Landing"),
            send_osc("b9", "h1", "Desk"),
        ]
        .iter()
        .map(|b| element(b))
        .collect();
        let (mut world, store) = pc(&[1]);
        world.targets = vec![target("h1", "Desk", "10.0.0.9", 8001)];
        let facts = PlanFacts::gather_boxes(&boxes, &[], &world, &store);
        let model = default_only();
        let marks: Vec<Option<String>> = boxes.iter().map(|b| lacks(b, &model, &facts)).collect();
        let want = [
            Some("The mode Landing isn't in this profile. Add it, or change the test."),
            Some("The Logical Device has no Button 3."),
            Some("OSC has no input Button 5."),
            Some("OSC has no target Mixer."),
            Some("The sound C:\\Sounds\\boom.wav isn't on this PC."),
            None,
            None,
            None,
            None,
        ];
        let want: Vec<Option<String>> = want.iter().map(|w| w.map(str::to_owned)).collect();
        assert_eq!(marks, want);
        // An OSC input named by its address in OSC's rows reads by it.
        let mut named = facts.clone();
        named.osc_missing[0].insert("label".into(), "/fader/1".into());
        assert_eq!(
            lacks(&boxes[2], &model, &named).as_deref(),
            Some("OSC has no input /fader/1.")
        );
        // Made here, they are no longer red.
        let world = World {
            vjoys: vec![1],
            logical: vec![(InputType::JoystickButton, 3)],
            osc: vec![(InputType::JoystickButton, 5)],
            targets: vec![target("t9", "Mixer", "10.0.0.5", 9000)],
        };
        let facts = PlanFacts::gather_boxes(&boxes, &[], &world, &store);
        let mut with_landing = default_only();
        with_landing.add_mode("Landing").unwrap();
        let marks: Vec<Option<String>> = boxes[..4]
            .iter()
            .map(|b| lacks(b, &with_landing, &facts))
            .collect();
        assert_eq!(marks, [None, None, None, None]);
    });
}

/// Review s2 finding 1, the lead: a drop on a Keyboard, Logical Device, OSC or vJoy control
/// leaves the stick ids alone, so the flow's own stick stays another device in the plan
/// (`flow::is_stick`, the copy's rule). Fails on the old plan, which hid it on any control.
#[test]
fn on_a_keyboard_logical_device_osc_or_vjoy_control_the_flows_own_stick_stays_listed() {
    use crate::device_class::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
    let vjoy = "44444444-4444-4444-8444-444444444444";
    let mut flow = flow(
        "Own stick",
        &[input_test("b1", THROTTLE, "button", 2)],
        vec![],
    );
    flow.stick = Some(THROTTLE.to_owned());
    let mut model = default_only();
    model.remember_device(vjoy, "vJoy Device");
    for (device, input_type) in [
        (UUID_KEYBOARD, InputType::Keyboard),
        (UUID_LOGICAL_DEVICE, InputType::JoystickButton),
        (UUID_OSC, InputType::JoystickButton),
        (vjoy, InputType::JoystickButton),
    ] {
        let at = InsertAt::Control {
            key: InputKey::new(device, input_type, 5, "Default"),
        };
        let plan = planned(&flow, &model, &pc(&[1]), &at);
        assert_eq!(plan.other_devices, ["Throttle"], "{device}");
    }
}

/// Review s2 finding 4, the lead: "Modes match case-blind in the plan's lacks, as the profile's
/// own mode check does" (`name_taken`, 04 S40): a flow testing "landing" in a profile with
/// "Landing" lacks nothing, and two spellings of one missing mode are listed once. Fails on the
/// old plan, which compared exactly.
#[test]
fn a_tested_mode_that_differs_only_in_capitals_is_the_profiles_own() {
    with_mode_kinds(|| {
        let model = profile(&[("Default", None), ("Landing", Some("Default"))], &[]);
        let lower = flow(
            "By mode",
            &[mode_test("b1", &["landing", "DEFAULT"])],
            vec![],
        );
        let plan = planned(&lower, &model, &pc(&[1]), &chart());
        assert!(plan.tests_modes.is_empty(), "{:?}", plan.tests_modes);
        assert!(!plan.needs_choice());
        let (world, store) = pc(&[1]);
        let facts = PlanFacts::gather_boxes(&lower.boxes, &[], &world, &store);
        assert_eq!(lacks(&lower.boxes[0], &model, &facts), None);
        let twice = flow(
            "Twice",
            &[
                mode_test("b1", &["Approach"]),
                mode_test("b2", &["approach"]),
            ],
            vec![],
        );
        let plan = planned(&twice, &model, &pc(&[1]), &chart());
        assert_eq!(plan.tests_modes, ["Approach"]);
    });
}

/// The lead (2026-12-24): "D-PLAN's gather passes it to missing_osc", so an insert's missing
/// OSC input carries the flow file's row (its address and settings) for its Create. Fails on
/// the old gather, which made a bare row (uid, type, id, label only).
#[test]
fn a_missing_osc_input_comes_with_the_flow_files_row() {
    let input = prop("string", "device-guid", UUID_OSC)
        + &prop("string", "input-type", "button")
        + &prop("int", "input-id", "5")
        + &prop("string", "osc-uid", "u-fader");
    let test = prop("string", "condition-type", "joystick") + &format!("<input>{input}</input>");
    let boxes = [action(
        "b1",
        "condition",
        &format!("<condition>{test}</condition>"),
    )];
    let mut osc = flow("Fader", &boxes, vec![]);
    let row = json!({"uid": "u-fader", "type": "button", "id": 5, "label": "/fader/1",
        "address": "/fader/1", "mode": "button"});
    osc.osc_inputs = vec![row.as_object().unwrap().clone()];
    let plan = planned(&osc, &default_only(), &pc(&[1]), &chart());
    assert_eq!(plan.osc_inputs.len(), 1, "{:?}", plan.osc_inputs);
    assert_eq!(Value::Object(plan.osc_inputs[0].clone()), row);
    assert!(plan.needs_choice());
}
