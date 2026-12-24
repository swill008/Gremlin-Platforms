// SPDX-License-Identifier: GPL-3.0-only

//! What an imported action names goes with it (08 S117-S120, D-XI-FIXES): the faults 16, 17,
//! 20, 21, 26, 30, A5-8, A5-11 and A1-16 of `claude/audits/2026-12-17-export-import-check`.
//! A child of `tests`, for its rig.

use super::*;
use crate::logical_rows::{Ident, LogicalRows};

const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";
const RIGHT_ID: &str = "12345678-1234-1234-1234-1234567890ab";
const THIRD_ID: &str = "22222222-2222-2222-2222-222222222222";
const LOGICAL_ID: &str = "f0af472f-8e17-493b-a1eb-7333ee8543f2";
const CONTROL: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const AXIS: &str = "aaaaaaaa-0000-4000-8000-000000000002";
const MESSAGE: &str = "bbbbbbbb-0000-4000-8000-000000000001";
const ROOT: &str = "11111111-1111-4111-8111-111111111111";

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn id(n: usize) -> String {
    format!("33333333-3333-4333-8333-{n:012}")
}

fn action(n: usize, tag: &str, inside: &str) -> String {
    format!("<action id=\"{}\" type=\"{tag}\">{inside}</action>", id(n))
}

/// The box `input_block`'s starts connect to (a Smart Toggle), with a connection from its one
/// point to each of the first `count` boxes.
fn root_of(count: usize) -> String {
    let below: String = (0..count)
        .map(|n| {
            format!(
                "<connect id=\"c3333333-3333-4333-8333-{n:012}\" point=\"out\" to=\"{}\"/>",
                id(n)
            )
        })
        .collect();
    format!("<action id=\"{ROOT}\" type=\"smart-toggle\">{below}</action>")
}

fn kind_and_number(kind: &str, number: i64) -> String {
    prop("input_type", "input-type", kind) + &prop("int", "input-id", &number.to_string())
}

fn condition(n: usize, kind: &str, inside: &str) -> String {
    action(
        n,
        "condition",
        &format!(
            "<condition>{}{inside}</condition>",
            prop("string", "condition-type", kind)
        ),
    )
}

/// A Condition on Button 4 of a stick, or of OSC by its permanent id.
fn pressed_on(n: usize, device: &str, uid: &str) -> String {
    let mut state = prop("uuid", "device-guid", device) + &kind_and_number("button", 4);
    if !uid.is_empty() {
        state += &prop("string", "osc-uid", uid);
    }
    condition(n, "joystick", &format!("<input>{state}</input>"))
}

fn step(tag: &str, more: &str, inside: &str) -> String {
    format!("<macro-action type=\"{tag}\"{more}>{inside}</macro-action>")
}

fn axes(n: usize, tag: &str, first: (&str, &str, &str), second: (&str, &str, &str)) -> String {
    let axis = |which: &str, (device, kind, axis): (&str, &str, &str)| {
        prop("uuid", &format!("{which}-guid"), device) + &prop(kind, &format!("{which}-axis"), axis)
    };
    action(n, tag, &(axis("axis1", first) + &axis("axis2", second)))
}

fn vjoy(n: usize, number: i64) -> String {
    let device = prop("int", "vjoy-device-id", &number.to_string());
    action(n, "map-to-vjoy", &device)
}

fn change_mode(n: usize, name: &str) -> String {
    let target = format!(
        "<target-mode>{}</target-mode>",
        prop("string", "name", name)
    );
    let inside = prop("string", "change-type", "Switch") + &target;
    action(n, "change-mode", &inside)
}

fn send_osc(n: usize, target: &str, name: &str) -> String {
    let inside = prop("string", "target", target) + &prop("string", "target-name", name);
    action(n, "send-osc", &inside)
}

/// wires.json: Button 1 in each mode, all on one box ([`root_of`]) that connects to `actions`
/// (0, 1, 2...).
fn wires_in(modes: &[&str], actions: &[String]) -> Value {
    let mut blocks = vec![root_of(actions.len())];
    blocks.extend(actions.iter().cloned());
    let modes: Vec<Value> = modes
        .iter()
        .map(|m| serde_json::json!({"name": m, "inputs": [input_block("button", 1, m, OWN)]}))
        .collect();
    serde_json::json!({"modes": modes, "actions": blocks, "tree": {}})
}

fn wires(actions: &[String]) -> Value {
    wires_in(&["Default"], actions)
}

fn file(wires: &Value, outputs: &[&str]) -> Vec<u8> {
    let wires = wires.to_string();
    let outputs: Vec<(String, String)> = outputs
        .iter()
        .map(|name| {
            let module = serde_json::json!({
                "device": name, "direction": "dest", "nodes": [],
                "claim": {"buttons": [1], "axes": [], "hats": []},
            });
            (format!("bindings/outputs/{name}.json"), module.to_string())
        })
        .collect();
    let mut members = vec![
        ("gmap.json", LABEL),
        ("module.json", SIMPLE_MODULE),
        ("bindings/wires.json", wires.as_str()),
    ];
    members.extend(outputs.iter().map(|(n, d)| (n.as_str(), d.as_str())));
    pack_bytes(&members)
}

/// The Logical Device's inputs, OSC's inputs and OSC's targets.
#[derive(Default)]
struct World {
    logical: Mutex<Vec<(InputType, i64, String)>>,
    osc: Mutex<Vec<Doc>>,
    targets: Mutex<Vec<Doc>>,
    refuse_targets: bool,
}

impl World {
    fn is_empty(&self) -> bool {
        lock(&self.logical).is_empty()
            && lock(&self.osc).is_empty()
            && lock(&self.targets).is_empty()
    }
}

impl PackWorld for World {
    fn logical_by_uid(&self, uid: &str) -> bool {
        lock(&self.logical).iter().any(|(_, _, u)| u == uid)
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        lock(&self.logical)
            .iter()
            .any(|(k, n, _)| *k == kind && *n == number)
    }
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        // As `LogicalRows::create`: the Logical Device has axes, buttons and hats only.
        if !matches!(
            kind,
            InputType::JoystickAxis | InputType::JoystickButton | InputType::JoystickHat
        ) {
            return Err("Key(\"there is no such control\")".to_owned());
        }
        let uid = uid.unwrap_or("made").to_owned();
        lock(&self.logical).push((kind, number, uid.clone()));
        Ok((uid, number))
    }
    fn logical_remove(&self, uid: &str) {
        lock(&self.logical).retain(|(_, _, u)| u != uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        _: InputType,
        _: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        let found = lock(&self.osc)
            .iter()
            .find(|r| r["uid"].as_str() == uid)
            .map(|r| (py_str(&r["type"]), r["id"].as_i64().unwrap()));
        (found, uid.map(str::to_owned))
    }
    /// As the program does: a row with no address can't be made.
    fn osc_create(&self, row: &Doc) -> Option<String> {
        row.get("address")?;
        lock(&self.osc).push(row.clone());
        row["uid"].as_str().map(str::to_owned)
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn logical_delete(&self, _: InputType, _: i64) {}
    fn osc_row_of_uid(&self, _: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, uid: &str) {
        lock(&self.osc).retain(|r| r["uid"].as_str() != Some(uid));
    }
    fn osc_targets(&self) -> Vec<Doc> {
        lock(&self.targets).clone()
    }
    fn osc_target_add(&self, target: &Doc) -> Result<(), String> {
        if self.refuse_targets {
            return Err("OSC's file can't be written.".into());
        }
        lock(&self.targets).push(target.clone());
        Ok(())
    }
    fn osc_target_remove(&self, id: &str) {
        lock(&self.targets).retain(|t| t["id"].as_str() != Some(id));
    }
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn vjoy_exists(&self, _: i64) -> bool {
        true
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        ident.to_owned()
    }
}

/// The file's selected pieces onto Right stick.
fn import(
    world: &World,
    pack: &[u8],
    selection: &Selection,
    profile: &mut ProfileModel,
) -> ApplyOutcome {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    PackImport::new(&store, world).apply_zip(
        pack,
        "Right stick",
        selection,
        Some(profile),
        false,
        RIGHT,
    )
}

/// Everything the profile's actions name, in library order.
fn named(profile: &ProfileModel) -> Vec<PackRef> {
    profile
        .library()
        .iter()
        .flat_map(|a| refs_of(&et_tostring(a)))
        .collect()
}

fn rows(v: Value) -> Vec<Doc> {
    let Value::Array(rows) = v else {
        panic!("not a list");
    };
    rows.iter()
        .map(|r| r.as_object().unwrap().clone())
        .collect()
}

#[track_caller]
fn says(out: &ApplyOutcome, text: &str) {
    assert!(out.ok, "{}", out.error);
    assert!(out.report.contains(text), "{}", out.report);
}

/// 16: on the old code each of the four kept the exporting stick's id, and nothing was said
/// of the other stick.
#[test]
fn an_action_that_names_the_exported_stick_names_the_target() {
    let own = (OWN, "int", "1");
    let on_own = prop("uuid", "device-guid", OWN) + &kind_and_number("button", 1);
    let actions = [
        axes(0, "merge-axis", own, (THIRD_ID, "int", "2")),
        axes(1, "dual-axis-deadzone", own, (OWN, "int", "2")),
        pressed_on(2, OWN, ""),
        action(3, "macro", &step("joystick", "", &on_own)),
    ];
    let mut profile = empty_profile();
    let out = import(
        &World::default(),
        &file(&wires(&actions), &[]),
        &selection(&["wire:Default"]),
        &mut profile,
    );
    says(&out, "Uses another device: Third stick.");
    let stick = |id: &str| PackRef::Stick(id.to_owned());
    assert_eq!(
        named(&profile),
        [RIGHT_ID, THIRD_ID, RIGHT_ID, RIGHT_ID, RIGHT_ID].map(stick)
    );
}

/// 17: on the old code only Map to vJoy moved. 26: no Map to Xbox did.
#[test]
fn every_action_follows_an_output_to_its_new_vjoy_or_pad() {
    let on_vjoy = prop("int", "vjoy-id", "1") + &kind_and_number("button", 3);
    let actions = [
        vjoy(0, 1),
        action(1, "macro", &step("vjoy", "", &on_vjoy)),
        condition(2, "vjoy", &on_vjoy),
        action(3, "map-to-xbox", &prop("int", "xbox-device-id", "2")),
    ];
    let mut profile = empty_profile();
    let out = import(
        &World::default(),
        &file(&wires(&actions), &["vJoy 1", "Xbox 360 2"]),
        &selection_for(
            &["wire:Default"],
            &[("vJoy 1", "vJoy 3"), ("Xbox 360 2", "Xbox 360 Controller")],
        ),
        &mut profile,
    );
    assert!(out.ok, "{}", out.error);
    let three = PackRef::Vjoy(3);
    assert_eq!(
        named(&profile),
        [three.clone(), three.clone(), three, PackRef::Xbox(1)]
    );
}

#[test]
fn xbox_outputs_are_known_by_name() {
    for (name, pad) in [
        ("Xbox 360 Controller", 1),
        ("Xbox 360 3", 3),
        ("xbox 2", 2),
        ("Xbox 9", 0),
        ("vJoy 2", 0),
        ("Throttle", 0),
    ] {
        assert_eq!(xbox_number(name), pad, "{name}");
    }
}

/// Decision 5: the old code put both outputs on the one vJoy.
#[test]
fn two_outputs_on_one_vjoy_are_refused_and_a_swap_is_not() {
    let pack = file(&wires(&[vjoy(0, 1), vjoy(1, 2)]), &["vJoy 1", "vJoy 2"]);
    let mut profile = empty_profile();
    let one: &[&str] = &["wire:Default"];
    let both: &[&str] = &["out:vJoy 1.checks", "out:vJoy 2.checks"];
    for items in [one, both] {
        let out = import(
            &World::default(),
            &pack,
            &selection_for(items, &[("vJoy 1", "vJoy 2")]),
            &mut profile,
        );
        assert!(!out.ok && out.files.is_empty() && out.wires.is_none());
        assert_eq!(
            out.error,
            "vJoy 1 and vJoy 2 can't both go onto vJoy 2. Choose another output for one of them."
        );
        assert_eq!(profile.inputs().count(), 0);
    }
    let out = import(
        &World::default(),
        &pack,
        &selection_for(
            &["wire:Default"],
            &[("vJoy 1", "vJoy 2"), ("vJoy 2", "vJoy 1")],
        ),
        &mut profile,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(named(&profile), [PackRef::Vjoy(2), PackRef::Vjoy(1)]);
}

/// Conditions, Macro steps and a Merge Axis on two Logical Device inputs and one OSC input.
fn on_internal_inputs() -> Vec<String> {
    let button_7 = kind_and_number("button", 7);
    let steps = step("logical-device", &format!(" uid=\"{CONTROL}\""), &button_7)
        + &step(
            "osc",
            &format!(" uid=\"{MESSAGE}\""),
            &prop("input_type", "input-type", "button"),
        );
    let on_logical = button_7 + &prop("string", "uid", CONTROL);
    vec![
        condition(0, "logical_device", &on_logical),
        action(1, "macro", &steps),
        axes(
            2,
            "merge-axis",
            (OWN, "int", "1"),
            (LOGICAL_ID, "uuid", AXIS),
        ),
        pressed_on(3, UUID_OSC, MESSAGE),
    ]
}

fn osc_row() -> Value {
    serde_json::json!([{
        "uid": MESSAGE, "type": "button", "id": 4, "label": "Lamp", "address": "/lamp",
    }])
}

/// 21: the old code looked only at Map to Logical Device and at the wires themselves, so
/// none of these was found, made or said.
#[test]
fn logical_and_osc_inputs_of_every_action_are_made() {
    let mut sent = wires(&on_internal_inputs());
    sent["osc"] = osc_row();
    let pack = file(&sent, &[]);
    let world = World::default();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let plan = PackImport::new(&store, &world).plan_wires(
        &read_zip(&pack).unwrap(),
        &HashSet::from(["wire:Default".to_owned()]),
        None,
    );
    assert_eq!(
        plan.missing_logical,
        [
            ("button".to_owned(), 7, CONTROL.to_owned()),
            // Named by its permanent id alone: a free number.
            ("axis".to_owned(), 1, AXIS.to_owned()),
        ]
    );
    assert_eq!(plan.missing_osc, rows(osc_row()));
    let mut sel = selection(&["wire:Default"]);
    sel.create_logical = true;
    let out = import(&world, &pack, &sel, &mut empty_profile());
    says(&out, "Added to the Logical Device: Button 7, Axis 1.");
    says(&out, "Added to OSC: Lamp.");
    let undo = out.wires.unwrap();
    assert_eq!(undo.logical, [CONTROL, AXIS]);
    assert_eq!(undo.osc, [MESSAGE]);
    // They are here now: nothing is made twice.
    let out = import(&world, &pack, &sel, &mut empty_profile());
    assert!(out.ok && !out.report.contains("Added to"));
}

/// 21: the old code said nothing of an OSC input the file has no row for.
#[test]
fn an_osc_input_that_cannot_be_made_is_said() {
    let out = import(
        &World::default(),
        &file(&wires(&[pressed_on(0, UUID_OSC, MESSAGE)]), &[]),
        &selection(&["wire:Default"]),
        &mut empty_profile(),
    );
    says(
        &out,
        "These actions use OSC inputs that aren't here, so they do nothing until you add them: \
         Button 4.",
    );
}

/// 20: the old code kept the exporting PC's target id and said nothing.
#[test]
fn a_send_osc_target_is_matched_by_id_then_name_or_added() {
    let panel = serde_json::json!({"id": "new", "name": "Panel", "host": "10.0.0.2", "port": 9000});
    let mut sent = wires(&[
        send_osc(0, "same", "Old name"),
        send_osc(1, "theirs", "lighting pc"),
        send_osc(2, "new", "Panel"),
        send_osc(3, "lost", "Gone"),
        send_osc(4, "reply", ""),
    ]);
    sent["oscTargets"] = serde_json::json!([
        {"id": "theirs", "name": "Lighting PC", "host": "10.0.0.1", "port": 8000},
        panel,
    ]);
    let here = serde_json::json!([
        {"id": "same", "name": "Renamed", "host": "h", "port": 1},
        {"id": "mine", "name": "Lighting PC", "host": "h", "port": 2},
    ]);
    let world = World {
        targets: Mutex::new(rows(here)),
        ..World::default()
    };
    let mut profile = empty_profile();
    let out = import(
        &world,
        &file(&sent, &[]),
        &selection(&["wire:Default"]),
        &mut profile,
    );
    says(&out, "Added to OSC's targets: Panel.");
    says(&out, "so it does nothing until you choose another: Gone.");
    let ids: Vec<String> = named(&profile)
        .into_iter()
        .filter_map(|r| match r {
            PackRef::OscTarget { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, ["same", "mine", "new", "lost"]);
    let targets = lock(&world.targets).clone();
    assert_eq!(targets.len(), 3);
    assert_eq!(Value::Object(targets[2].clone()), panel);
    assert_eq!(out.wires.unwrap().osc_targets, ["new"]);
}

/// The question tries the import on a copy: that must not add the target.
#[test]
fn looking_at_an_import_adds_no_osc_target() {
    let mut sent = wires(&[send_osc(0, "new", "Panel")]);
    sent["oscTargets"] =
        serde_json::json!([{"id": "new", "name": "Panel", "host": "10.0.0.2", "port": 9000}]);
    let (_held, pack) = write_pack_file(&file(&sent, &[]));
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = World::default();
    let preview = PackImport::new(&store, &world)
        .preview_import(
            &pack,
            "Right stick",
            &selection(&["wire:Default"]),
            RIGHT,
            Some(&empty_profile()),
        )
        .unwrap();
    assert_eq!(preview["unchanged"], Value::Bool(false));
    assert!(world.is_empty());
}

/// 30 (A1-4, A4-10): the old code left the OSC inputs, and the modes made before the one
/// that failed.
#[test]
fn a_wires_import_that_fails_leaves_nothing_behind() {
    let full = |modes: &[&str]| {
        let mut actions = on_internal_inputs();
        actions.push(send_osc(4, "new", "Panel"));
        let mut sent = wires_in(modes, &actions);
        sent["osc"] = osc_row();
        sent["oscTargets"] =
            serde_json::json!([{"id": "new", "name": "Panel", "host": "h", "port": 1}]);
        sent
    };
    // A wire whose first box is not in the file: the inputs can't be added.
    let mut bad_input = full(&["Default", "Combat"]);
    bad_input["modes"][1]["inputs"] =
        serde_json::json!([input_block("button", 2, "Combat", OWN).replace(ROOT, &id(99))]);
    // A mode with no name can't be made, after Combat was.
    let bad_mode = full(&["Default", "Combat", " "]);
    for (what, sent, refuse_targets) in [
        ("input", bad_input, false),
        ("mode", bad_mode, false),
        ("target", full(&["Default", "Combat"]), true),
    ] {
        let mut profile = empty_profile();
        let before = import(
            &World::default(),
            &file(&wires(&[vjoy(0, 5)]), &[]),
            &selection(&["wire:Default"]),
            &mut profile,
        );
        assert!(before.ok, "{what}: {}", before.error);
        let world = World {
            refuse_targets,
            ..World::default()
        };
        let mut sel = selection(&["wire:Default", "wire:Combat", "wire: "]);
        sel.create_logical = true;
        let out = import(&world, &file(&sent, &[]), &sel, &mut profile);
        assert!(!out.ok && out.wires.is_none(), "{what}: {}", out.report);
        let start = "The actions weren't imported, and your profile is unchanged.";
        assert!(out.error.starts_with(start), "{what}: {}", out.error);
        assert!(world.is_empty(), "{what}");
        // What was there is back.
        assert_eq!(profile.mode_names(), ["Default"], "{what}");
        assert_eq!(profile.inputs().count(), 1, "{what}");
        assert_eq!(named(&profile), [PackRef::Vjoy(5)], "{what}");
    }
}

/// A5-8: the old code left Change Mode on the file's spelling of a mode, and said nothing of
/// one that isn't here.
#[test]
fn change_mode_goes_to_the_modes_here() {
    let names = ["Landing", "Takeoff", "Taxi"];
    let actions = [0, 1, 2].map(|n| change_mode(n, names[n]));
    let mut profile = ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode><mode>landing</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let out = import(
        &World::default(),
        &file(&wires_in(&["Default", "Takeoff"], &actions), &[]),
        &selection(&["wire:Default", "wire:Takeoff"]),
        &mut profile,
    );
    says(
        &out,
        "Change Mode points to a mode that isn't in this profile: Taxi. Add that mode or choose another.",
    );
    assert_eq!(
        named(&profile),
        ["landing", "Takeoff", "Taxi"].map(|m| PackRef::Mode(m.to_owned()))
    );
}

/// A5-11: the old code listed the modes last to first.
#[test]
fn the_notes_list_the_modes_in_the_order_of_the_file() {
    let out = import(
        &World::default(),
        &file(&wires_in(&["Default", "Combat"], &[vjoy(0, 1)]), &[]),
        &selection(&["wire:Default", "wire:Combat"]),
        &mut empty_profile(),
    );
    assert_eq!(
        out.report,
        "Replaced the actions of Right stick in Default, Combat. 0 controls had actions there \
         before. Save the profile to keep the new ones.\nDefault: 1 action from the file.\nCombat: 1 action from \
         the file.\nAdded these modes to the profile: Combat."
    );
}

/// A1-16: the old code gave the second mode copies of its own.
#[test]
fn modes_imported_one_by_one_share_the_actions_they_share_in_the_file() {
    let mut profile = empty_profile();
    let mut go = |mode: &str, number: i64| {
        let sent = wires_in(&["Default", "Combat"], &[vjoy(0, number)]);
        let out = import(
            &World::default(),
            &file(&sent, &[]),
            &selection(&[mode]),
            &mut profile,
        );
        assert!(out.ok, "{}", out.error);
        // The boxes the starts connect to first.
        let roots: HashSet<String> = profile
            .inputs()
            .flat_map(|i| &i.bindings)
            .flat_map(|b| b.connections.iter().map(|c| c.to.clone()))
            .collect();
        (roots.len(), profile.library().len(), named(&profile))
    };
    assert_eq!(go("wire:Default", 1), (1, 2, vec![PackRef::Vjoy(1)]));
    assert_eq!(go("wire:Combat", 1), (1, 2, vec![PackRef::Vjoy(1)]));
    // An action that isn't the same any more is a new one, with the one above it.
    assert_eq!(
        go("wire:Combat", 2),
        (2, 4, vec![PackRef::Vjoy(1), PackRef::Vjoy(2)])
    );
}

/// An action another device uses is never shared with the one imported onto.
#[test]
fn an_import_onto_a_twin_gets_actions_of_its_own() {
    let pack = file(&wires(&[vjoy(0, 1)]), &[]);
    let mut profile = empty_profile();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    for (name, guid) in [("Third stick", THIRD), ("Right stick", RIGHT)] {
        let out = PackImport::new(&store, &NoWorld).apply_zip(
            &pack,
            name,
            &selection(&["wire:Default"]),
            Some(&mut profile),
            false,
            guid,
        );
        assert!(out.ok, "{}", out.error);
    }
    assert_eq!(profile.library().len(), 4);
}

// ---- Q3c C3: a Logical uid in capitals -------------------------------------------------------

const L1_CONDITION: &str = include_str!("../testdata/q3c/L1-wires-logical-uid-in-capitals.json");
const L1_MACRO: &str = include_str!("../testdata/q3c/L1-wires-macro-logical-uid-in-capitals.json");
const L0_LOWER: &str = include_str!("../testdata/q3c/L0-wires-logical-uid-lower.json");
/// The uid Q3c's L files name, in the case the program writes.
const L_UID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// The Logical uid as the profile's boxes hold it (the text, not the read reference).
fn uid_as_written(profile: &ProfileModel) -> String {
    let text: String = profile.library().iter().map(et_tostring).collect();
    let at = text
        .to_lowercase()
        .find(L_UID)
        .expect("the box names the uid");
    text[at..at + L_UID.len()].to_owned()
}

/// Fails on the old code: the import made the input with the uid in lower case while the box
/// kept the capitals, so the editor's lookup (`LogicalRows::resolve_reference`) and the Run's
/// (`wiring::LogicalDevice::resolve`), both exact, found no input, and the report still said
/// "Added". Now the box holds the uid in the one canonical (lower) case, so both find it.
#[test]
fn a_logical_uid_in_capitals_finds_the_input_the_import_made() {
    for (wires, form) in [
        (L1_CONDITION, "Condition"),
        (L1_MACRO, "Macro step"),
        (L0_LOWER, "control"),
    ] {
        let wires: Value = serde_json::from_str(wires).unwrap();
        let world = World::default();
        let mut sel = selection(&["wire:Default"]);
        sel.create_logical = true;
        let mut profile = empty_profile();
        let out = import(&world, &file(&wires, &[]), &sel, &mut profile);
        says(&out, "Added to the Logical Device: Button 7.");
        let (kind, number, made) = lock(&world.logical)[0].clone();
        assert_eq!(made, L_UID, "{form}");
        let written = uid_as_written(&profile);
        // The editor's lookup.
        let mut rows = LogicalRows::new(Arc::new(|| "fresh".to_owned()), Default::default());
        rows.create(kind, Some(number), None, "", "", Some(&made))
            .unwrap();
        assert_eq!(
            rows.resolve_reference(Some(&written), Some(kind), Some(number))
                .0,
            Some(Ident::new(kind, number)),
            "{form}"
        );
        // The Run's.
        let row = serde_json::json!({"type": "button", "id": number, "label": "", "uid": made});
        let (run, _) = crate::wiring::LogicalDevice::from_rows(&[row]);
        assert_eq!(run.resolve(&written, kind, 7), Some((kind, 7)), "{form}");
        assert_eq!(written, L_UID, "{form}: the box keeps another case");
    }
}

/// V2b (the lead: "Trim inside pack_refs::canonical_logical_uid"): a pack's Logical uid with
/// spaces around it. Fails on the old code: the import made the input with the trimmed uid
/// (`id_text` trims) and said "Added", while the box kept the spaces, so neither the editor's
/// lookup nor the Run's found it. Now the box holds the canonical form, so both find the input the
/// report says it added; a row in the file with spaces around its uid is found by it too.
#[test]
fn a_logical_uid_with_spaces_around_it_finds_the_input_the_import_made() {
    for padded in [format!("  {L_UID} "), format!(" {} ", L_UID.to_uppercase())] {
        let wires = L0_LOWER.replace(L_UID, &padded);
        let wires: Value = serde_json::from_str(&wires).unwrap();
        let world = World::default();
        let mut sel = selection(&["wire:Default"]);
        sel.create_logical = true;
        let mut profile = empty_profile();
        let out = import(&world, &file(&wires, &[]), &sel, &mut profile);
        says(&out, "Added to the Logical Device: Button 7.");
        let (kind, number, made) = lock(&world.logical)[0].clone();
        assert_eq!(made, L_UID, "{padded:?}");
        // The uid property's whole text, as the box holds it.
        let text: String = profile.library().iter().map(et_tostring).collect();
        let at = text
            .find("<name>uid</name><value>")
            .expect("the box names a uid")
            + 23;
        let written = text[at..at + text[at..].find("</value>").unwrap()].to_owned();
        // The editor's lookup, of the row as the import made it and as a file with spaces holds it.
        for row_uid in [made.clone(), padded.clone()] {
            let mut rows = LogicalRows::new(Arc::new(|| "fresh".to_owned()), Default::default());
            rows.load_dict(
                &serde_json::json!({"controls": [
                    {"type": "button", "id": number, "label": "", "uid": row_uid}
                ], "groups": []}),
                false,
            );
            assert_eq!(
                rows.resolve_reference(Some(&written), Some(kind), Some(number))
                    .0,
                Some(Ident::new(kind, number)),
                "{padded:?} / {row_uid:?}"
            );
            // The Run's.
            let row =
                serde_json::json!({"type": "button", "id": number, "label": "", "uid": row_uid});
            let (run, _) = crate::wiring::LogicalDevice::from_rows(&[row]);
            assert_eq!(
                run.resolve(&written, kind, 7),
                Some((kind, 7)),
                "{padded:?} / {row_uid:?}"
            );
        }
        assert_eq!(written, L_UID, "{padded:?}");
    }
}

/// C3 follow-up (the lead: "the 'same box already here?' check, a capitals pack box against a
/// lowered profile box"): the profile's box got its Logical uid in lower case when it came in;
/// the same file's box, still in capitals, is the same box, so a second mode imported from that
/// file shares it (A1-16) instead of bringing a copy.
#[test]
fn a_pack_box_in_capitals_is_the_same_as_the_lowered_box_here() {
    let on_logical = kind_and_number("button", 7) + &prop("string", "uid", &L_UID.to_uppercase());
    let sent = wires_in(
        &["Default", "Combat"],
        &[condition(0, "logical_device", &on_logical)],
    );
    let mut profile = empty_profile();
    for mode in ["wire:Default", "wire:Combat"] {
        let out = import(
            &World::default(),
            &file(&sent, &[]),
            &selection(&[mode]),
            &mut profile,
        );
        assert!(out.ok, "{}", out.error);
    }
    assert_eq!(uid_as_written(&profile), L_UID);
    // The root box and the Condition, once: the second mode shares them.
    assert_eq!(profile.library().len(), 2, "{:?}", profile.library());
}

// ---- Q3c C4: a Logical kind that isn't one ----------------------------------------------------

const L3_CONDITION: &str = include_str!("../testdata/q3c/L3-wires-logical-kind-unknown.json");
const L3_MACRO: &str = include_str!("../testdata/q3c/L3-wires-macro-logical-kind-unknown.json");

/// Fails on the old code: a Logical reference of a kind that isn't one was neither made nor
/// named; the report said only "Default: 1 action from the file.".
#[test]
fn a_logical_input_of_a_kind_that_is_not_one_is_named() {
    for (wires, form) in [(L3_CONDITION, "Condition"), (L3_MACRO, "Macro step")] {
        let wires: Value = serde_json::from_str(wires).unwrap();
        let world = World::default();
        let mut sel = selection(&["wire:Default"]);
        sel.create_logical = true;
        let out = import(&world, &file(&wires, &[]), &sel, &mut empty_profile());
        says(
            &out,
            "These actions use Logical Device inputs of a type the Logical Device doesn't \
             have, so they do nothing until you choose another input: Knob 7.",
        );
        assert!(!out.report.contains("Added to"), "{form}: {}", out.report);
        assert!(world.is_empty(), "{form}");
    }
}

/// L3's Condition and Macro step with their type taken out, and each of `strip` the form holds.
fn untyped_l3(strip: &[&str]) -> Vec<(Value, &'static str)> {
    let knob =
        r#"<property type=\"input_type\"><name>input-type</name><value>knob</value></property>"#;
    [(L3_CONDITION, "Condition"), (L3_MACRO, "Macro step")]
        .into_iter()
        .map(|(wires, form)| {
            let mut text = wires.to_owned();
            assert!(text.contains(knob), "{form}: the fixture names its type");
            for cut in std::iter::once(&knob).chain(strip) {
                text = text.replace(cut, "");
            }
            (serde_json::from_str(&text).unwrap(), form)
        })
        .collect()
}

/// The import of untyped L3 wires with Create missing on: what it said, and that it made nothing.
fn import_untyped(wires: &Value, form: &str) -> String {
    let world = World::default();
    let mut sel = selection(&["wire:Default"]);
    sel.create_logical = true;
    let out = import(&world, &file(wires, &[]), &sel, &mut empty_profile());
    assert!(out.ok, "{form}: {}", out.error);
    assert!(!out.report.contains("Added to"), "{form}: {}", out.report);
    assert!(
        !out.report
            .contains("of a type the Logical Device doesn't have"),
        "{form}: {}",
        out.report
    );
    assert!(world.is_empty(), "{form}");
    out.report
}

/// rv4-N6 (the lead's call, word for word): a Logical reference with NO type has its own line,
/// not C4's "of a type the Logical Device doesn't have". Fails on 868e66f6c: it was in C4's line
/// ("...doesn't have, so they do nothing until you choose another input: Input 7.").
#[test]
fn a_logical_input_with_no_type_is_named_in_its_own_line() {
    for (wires, form) in untyped_l3(&[]) {
        let report = import_untyped(&wires, form);
        assert!(
            report.contains(
                "These actions use Logical Device inputs with no type, so they do nothing until \
                 you choose another input: Input 7."
            ),
            "{form}: {report}"
        );
    }
}

/// rv4-N6: one with no type, no number and no uid is "an unnamed input". Fails on 868e66f6c: it
/// was named nowhere.
#[test]
fn a_logical_input_with_no_type_number_or_uid_is_an_unnamed_input() {
    let number = r#"<property type=\"int\"><name>input-id</name><value>7</value></property>"#;
    let uid_property =
        format!(r#"<property type=\"string\"><name>uid</name><value>{L_UID}</value></property>"#);
    let uid_attribute = format!(r#" uid=\"{L_UID}\""#);
    for (wires, form) in untyped_l3(&[number, &uid_property, &uid_attribute]) {
        let text = wires.to_string();
        assert!(
            !text.contains(L_UID) && !text.contains("<name>input-id</name>"),
            "{form}: {text}"
        );
        let report = import_untyped(&wires, form);
        assert!(
            report.contains(
                "These actions use Logical Device inputs with no type, so they do nothing until \
                 you choose another input: an unnamed input."
            ),
            "{form}: {report}"
        );
    }
}

/// C4 follow-up (the lead: "An LD reference of a real kind the LD has no controls of (key,
/// mouse, virtual-button) gets the same C4 sentence and is left out, and the rest of the wires
/// import goes on."). Fails on 2ed10b224: with Create missing on, the Logical Device refused to
/// make it, and the whole wires import failed with a technical text.
#[test]
fn a_logical_input_of_a_kind_the_logical_device_has_no_controls_of_is_named() {
    for (kind, shown) in [
        ("key", "Key 7"),
        ("mouse", "Mouse 7"),
        ("virtual-button", "Virtual-button 7"),
    ] {
        let on_logical = kind_and_number(kind, 7) + &prop("string", "uid", L_UID);
        let world = World::default();
        let mut sel = selection(&["wire:Default"]);
        sel.create_logical = true;
        let mut profile = empty_profile();
        let pack = file(
            &wires(&[condition(0, "logical_device", &on_logical), vjoy(1, 1)]),
            &[],
        );
        let out = import(&world, &pack, &sel, &mut profile);
        says(
            &out,
            &format!(
                "These actions use Logical Device inputs of a type the Logical Device doesn't \
                 have, so they do nothing until you choose another input: {shown}."
            ),
        );
        assert!(out.wires.is_some(), "{kind}: {}", out.report);
        assert!(!out.report.contains("Added to"), "{kind}: {}", out.report);
        assert!(world.is_empty(), "{kind}");
        // The rest of the wires went in: the root box, the Condition and the vJoy box.
        assert_eq!(profile.library().len(), 3, "{kind}");
    }
}
