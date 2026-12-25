// SPDX-License-Identifier: GPL-3.0-only

//! BINDING-FLOW stage 1, the Device Pack carries boxes, connections (with their order) and
//! places (16 S97; 08 S69, S124, S148, S55): export writes them, an import gives every
//! taken id a new one and keeps the rest, importing the same file twice or after a box was
//! moved changes nothing, and Restore Import takes the starts and boxes back. A child of
//! `tests`, for its rig.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(dead_code, reason = "the fixture is shared by the tests of this file")]

use super::*;
use crate::device_zip::tests::{Env, BRACED, LEFT, LEFT_ID};
use crate::device_zip::{collect_wires, gmap_members, GmapOptions};
use crate::flow::xml::place_of;
use crate::flow::FlowGraph;
use crate::flow_layout::{self, LayoutInput, Shown, LEFT as MAP_LEFT, TOP};
use crate::profile_model::LoadContext;
use crate::profile_xml::read;
use crate::stores::PackMembers;
use std::collections::{HashMap, HashSet};

// ---- the one profile every test here sends through a path --------------------------------
//
// Button 1 has a fork (its start connects to Tempo, then to the shared Map to vJoy) and the
// Tempo's long point has two connections (so their order matters); Tempo's short point goes
// to a Wait box that connects back to the Tempo (a loop through a Wait); the Map to vJoy
// box on Button 1's start is shared with Button 2 (a join); every box is placed.

const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// One copy of the profile: `tag` begins every id (so two copies share none), `shift` moves
/// every place, `places` false leaves them out, `swapped` puts the Tempo's two long
/// connections the other way round, `k_button` is the vJoy button of the shared box.
#[derive(Clone, Copy)]
struct Flow {
    tag: char,
    shift: i32,
    places: bool,
    swapped: bool,
    k_button: u32,
}

const FLOW: Flow = Flow {
    tag: 'a',
    shift: 0,
    places: true,
    swapped: false,
    k_button: 1,
};

fn uid(tag: char, n: u32) -> String {
    format!("{tag}0000000-0000-4000-8000-{n:012}")
}

fn cid(tag: char, n: u32) -> String {
    format!("{tag}1111111-0000-4000-8000-{n:012}")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn at(f: Flow, x: i32, y: i32) -> String {
    if f.places {
        format!("<place x=\"{}\" y=\"{}\"/>", x + f.shift, y + f.shift)
    } else {
        String::new()
    }
}

/// The ids of the boxes of a copy: (start of Button 1, start of Button 2, Tempo, Wait, the
/// shared Map to vJoy, the second Map to vJoy).
fn ids(f: Flow) -> [String; 6] {
    [1, 2, 11, 12, 13, 14].map(|n| uid(f.tag, n))
}

/// The two `<input>` blocks and the four `<action>` blocks of a copy.
fn flow_parts(f: Flow) -> (Vec<String>, Vec<String>) {
    let [s1, s2, t, w, k, k2] = ids(f);
    let c = |n: u32| cid(f.tag, n);
    let long_a = format!("<connect id=\"{}\" point=\"long\" to=\"{k}\"/>", c(5));
    let long_b = format!("<connect id=\"{}\" point=\"long\" to=\"{k2}\"/>", c(6));
    let (first, second) = if f.swapped {
        (long_b, long_a)
    } else {
        (long_a, long_b)
    };
    let input = |number: u32, binding: String| {
        format!(
            "<input><device-id>{OWN}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{number}</input-id>{binding}</input>"
        )
    };
    let inputs = vec![
        input(
            1,
            format!(
                "<binding id=\"{s1}\"><behavior>button</behavior><note>Fire</note>{}\
                 <connect id=\"{}\" to=\"{t}\"/><connect id=\"{}\" to=\"{k}\"/></binding>",
                at(f, 0, 120),
                c(1),
                c(2)
            ),
        ),
        input(
            2,
            format!(
                "<binding id=\"{s2}\"><behavior>button</behavior>\
                 <connect id=\"{}\" to=\"{k}\"/></binding>",
                c(3)
            ),
        ),
    ];
    let vjoy = |id: &str, button: u32, place: String| {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}{place}</action>",
            prop("int", "vjoy-device-id", "1"),
            prop("input_type", "vjoy-input-type", "button"),
            prop("int", "vjoy-input-id", &button.to_string()),
        )
    };
    let actions = vec![
        format!(
            "<action id=\"{t}\" type=\"tempo\">{}<connect id=\"{}\" point=\"short\" to=\"{w}\"/>\
             {first}{second}</action>",
            at(f, 40, 120),
            c(4)
        ),
        format!(
            "<action id=\"{w}\" type=\"wait\">{}{}{}{}<connect id=\"{}\" point=\"out\" to=\"{t}\"/></action>",
            prop("int", "wait-ms", "200"),
            prop("string", "repeat-mode", "hold"),
            prop("int", "repeat-count", "2"),
            at(f, 220, 120),
            c(7)
        ),
        vjoy(&k, f.k_button, at(f, 400, 60)),
        vjoy(&k2, 2, at(f, 400, 180)),
    ];
    (inputs, actions)
}

fn flow_xml(f: Flow) -> String {
    let (inputs, actions) = flow_parts(f);
    format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
         <modes><mode>Default</mode></modes><inputs>{}</inputs><library>{}</library></profile>",
        inputs.concat(),
        actions.concat()
    )
}

/// A version 17 profile with no bindings.
fn empty_v17() -> &'static str {
    "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
     <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
     <modes><mode>Default</mode></modes><inputs/><library/></profile>"
}

/// What a profile's boxes, connections (with their order) and places say, with no id in it:
/// a start is named by its control, a box by its kind and place. Two copies with other ids
/// have the same shape; a lost place, connection or order changes it.
#[derive(Debug, PartialEq, Eq)]
struct Shape {
    boxes: Vec<String>,
    connections: Vec<(String, String, String, u32)>,
}

fn shape(text: &str) -> Shape {
    shape_moved(text, 0, 0)
}

/// [`shape`] with every place `dx` right and `dy` lower: the shape an incoming flow has once it
/// lands there (16 S97, D-16-NO-BANDS: the block keeps its shape and moves as one).
fn shape_moved(text: &str, dx: i32, dy: i32) -> Shape {
    let profile = read(text).unwrap_or_else(|e| panic!("{e}"));
    let graph = FlowGraph::of(&profile);
    let mut label: HashMap<String, String> = HashMap::new();
    for input in &profile.inputs {
        for binding in &input.bindings {
            let place = binding
                .place
                .map_or_else(String::new, |p| format!("@{},{}", p.x + dx, p.y + dy));
            label.insert(
                binding.id.clone(),
                format!("start {}{place}", input.input_id),
            );
        }
    }
    for element in &profile.library {
        let place = place_of(element).map_or_else(
            || "@none".to_owned(),
            |p| format!("@{},{}", p.x + dx, p.y + dy),
        );
        label.insert(
            element.attribute("id").unwrap_or_default().to_owned(),
            format!("{}{place}", element.attribute("type").unwrap_or_default()),
        );
    }
    let mut connections: Vec<(String, String, String, u32)> = label
        .keys()
        .flat_map(|id| graph.outs(id))
        .map(|c| {
            (
                label[&c.from].clone(),
                c.point.clone(),
                label[&c.to].clone(),
                c.order,
            )
        })
        .collect();
    connections.sort();
    let mut boxes: Vec<String> = label.values().cloned().collect();
    boxes.sort();
    Shape { boxes, connections }
}

/// The fixture has what its tests rely on (so an empty shape can't pass for a match).
fn check_fixture_shape(shape: &Shape) {
    assert_eq!(shape.boxes.len(), 6, "{shape:?}");
    assert_eq!(shape.connections.len(), 7, "{shape:?}");
    let has = |from: &str, point: &str, to: &str, order: u32| {
        let want = (from.to_owned(), point.to_owned(), to.to_owned(), order);
        assert!(shape.connections.contains(&want), "{want:?} in {shape:?}");
    };
    has("start 1@0,120", "out", "tempo@40,120", 1);
    has("start 1@0,120", "out", "map-to-vjoy@400,60", 2);
    has("start 2", "out", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "short", "wait@220,120", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,180", 2);
    has("wait@220,120", "out", "tempo@40,120", 1);
}

// ---- the pack ----------------------------------------------------------------------------

/// A file as the program's own import reads it: Button 1 and Button 2 of the fixture.
fn flow_pack(f: Flow) -> Vec<u8> {
    let (inputs, actions) = flow_parts(f);
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": inputs}],
        "actions": actions,
        "tree": {"Default": ""},
    })
    .to_string();
    simple_pack(SIMPLE_MODULE, &wires)
}

fn model_of(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &LoadContext::default()).unwrap_or_else(|e| panic!("{e}"))
}

fn matches_in(texts: &[&str], what: &str) -> usize {
    texts.iter().map(|t| t.matches(what).count()).sum()
}

fn strings_of(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// 08 S148: an export puts the starts with their connections, the boxes with their connections
/// and the places into `bindings/wires.json`, each box once even when two controls reach it.
/// Fails on the old code: wires.json lists a root action with an id list for each input, and
/// has no `<connect>` or `<place>` at all.
#[test]
fn an_export_writes_boxes_connections_and_places_into_the_wires() {
    let model = model_of(&flow_xml(FLOW));
    let wires = collect_wires(&model, LEFT_ID, None, &Env::new());
    let inputs = strings_of(&wires["modes"][0]["inputs"]);
    let actions = strings_of(&wires["actions"]);
    assert_eq!(inputs.len(), 2, "{wires}");
    assert_eq!(actions.len(), 4, "the shared box is written once: {wires}");
    assert!(inputs.iter().all(|i| i.contains("<binding id=")), "{wires}");
    let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let actions: Vec<&str> = actions.iter().map(String::as_str).collect();
    // Two connections leave Button 1's start, one Button 2's; four leave the boxes.
    assert_eq!(matches_in(&inputs, "<connect"), 3, "{wires}");
    assert_eq!(matches_in(&actions, "<connect"), 4, "{wires}");
    // The four boxes and Button 1's start are placed.
    assert_eq!(matches_in(&actions, "<place"), 4, "{wires}");
    assert_eq!(matches_in(&inputs, "<place"), 1, "{wires}");
    assert_eq!(
        matches_in(&actions, concat!("<action", "-id>")),
        0,
        "no id list: {wires}"
    );
}

/// Every `id` attribute of a saved profile text (starts, boxes and connections), in file order.
fn ids_of(text: &str) -> Vec<String> {
    text.split(" id=\"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap_or_default().to_owned())
        .collect()
}

/// The y of the next free row below everything `profile` draws (`Laid::next_row`): where an
/// incoming block's top lands (D-16-NO-BANDS).
fn next_free_row(profile: &ProfileModel) -> i32 {
    let doc = profile.document();
    let graph = FlowGraph::of(doc);
    let placed = flow_layout::places_of(doc);
    let lanes = flow_layout::lanes_of(doc);
    flow_layout::lay_out(&LayoutInput {
        graph: &graph,
        modes: profile.mode_list(),
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
        heights: &Default::default(),
        sizes: &Default::default(),
        central: &[],
        grid: None,
        preset: crate::flow_layout::Preset::LeftToRight,
        unbound: false,
    })
    .next_row(None)
    .y
}

/// Two profiles' shapes as one: what a profile holding both flows has.
fn both(a: &Shape, b: &Shape) -> Shape {
    let mut boxes: Vec<String> = a.boxes.iter().chain(&b.boxes).cloned().collect();
    boxes.sort();
    let mut connections: Vec<(String, String, String, u32)> = a
        .connections
        .iter()
        .chain(&b.connections)
        .cloned()
        .collect();
    connections.sort();
    Shape { boxes, connections }
}

/// 08 S69, S124, S148, S68: the whole way, export then import. The file written from the open
/// profile (collect, build, zip) imports onto another stick of a profile whose Left stick still
/// holds every one of the file's ids: each start, box and connection the import adds gets a new
/// id (its own is taken, S69), the new connections lead to the new boxes, and the flow has the
/// same boxes, the same connections in the same order and the same places relative to each other
/// (the block lands below everything from the left edge, 16 S97, D-16-NO-BANDS). Fails on the old code: the old reader finds
/// no list in a version 17 file.
#[test]
fn an_exported_file_imports_with_new_ids_and_the_same_flow() {
    let source = flow_xml(FLOW);
    check_fixture_shape(&shape(&source));
    let wires = collect_wires(&model_of(&source), LEFT_ID, None, &Env::new());
    let members = gmap_members(
        &Env::new(),
        LEFT,
        BRACED,
        Some(&wires),
        &GmapOptions::default(),
    )
    .unwrap();
    let pack = PackMembers { members }.write().unwrap();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    // The Left stick keeps its copy, with the file's ids, its boxes elsewhere on the canvas: a
    // connection the import left leading to one of them would carry that box's place.
    let here = flow_xml(Flow {
        shift: 1000,
        ..FLOW
    });
    let mut profile = model_of(&here);
    let row = next_free_row(&profile);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let got = profile.xml_text();
    // The file's places are its profile's world points (16 S97, D-16-NO-BANDS): the whole flow
    // moves as one block so its top (the box at y 60) is on the next free row below everything
    // here and its left (the start at x 0) on the left edge, every offset the same.
    assert_eq!(
        shape(&got),
        both(&shape(&here), &shape_moved(&source, MAP_LEFT, row - 60))
    );
    // Ids: each one in the profile once; the file's are the Left stick's only, so all 13 the
    // import added (2 starts, 4 boxes, 7 connections) are new.
    let mut old_ids: HashSet<String> = ids(FLOW).into_iter().collect();
    old_ids.extend((1..=7).map(|n| cid('a', n)));
    let all = ids_of(&got);
    let unique: HashSet<&String> = all.iter().collect();
    assert_eq!(unique.len(), all.len(), "an id is used twice: {got}");
    assert_eq!(all.len(), 26, "{got}");
    let added: Vec<&String> = all.iter().filter(|id| !old_ids.contains(*id)).collect();
    assert_eq!(added.len(), 13, "{got}");
    // The Right stick's starts are new, and reach only new boxes: four, each once.
    let read_back = read(&got).unwrap();
    let right = RIGHT.trim_matches(['{', '}']).to_lowercase();
    let starts: Vec<&str> = read_back
        .inputs
        .iter()
        .filter(|i| i.device_id.eq_ignore_ascii_case(&right))
        .flat_map(|i| i.bindings.iter().map(|b| b.id.as_str()))
        .collect();
    assert_eq!(starts.len(), 2, "{got}");
    assert!(starts.iter().all(|s| !old_ids.contains(*s)), "{starts:?}");
    let reached = FlowGraph::of(&read_back).reach(&starts);
    assert_eq!(reached.len(), 4, "{reached:?}");
    assert!(
        reached.iter().all(|b| !old_ids.contains(b)),
        "a connection leads to the Left stick's box: {reached:?}"
    );
    // The first note came with its start.
    let fire = read_back
        .inputs
        .iter()
        .find(|i| i.device_id.eq_ignore_ascii_case(&right) && i.input_id == "1")
        .unwrap();
    assert_eq!(fire.bindings[0].note, "Fire");
}

/// 08 S3, S148 and 16 S97: importing the same file twice, or onto a profile whose boxes were
/// moved since, would change nothing (places and ids are no difference); a different order of
/// the connections on one point does (the same connection ids, in the other order). Fails
/// without the decision that "nothing would change" skips places: `profile_parts` compared
/// them, so the moved box counted as a change. The decision (08 S15 and 16 S97 say places are
/// left out of every comparison; 08 S116's "change nothing" is read that way) was taken as
/// recommended overnight 2026-12-24 and awaits the user's confirmation.
#[test]
fn the_same_file_again_is_unchanged_even_when_a_box_moved() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let bytes = flow_pack(FLOW);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = model_of(empty_v17());
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let saved = profile.xml_text();
    let again = |text: &str| {
        let reloaded = model_of(text);
        imp.preview_import(&path, "Right stick", &sel, RIGHT, Some(&reloaded))
            .unwrap()["unchanged"]
            .clone()
    };
    assert_eq!(again(&saved), Value::Bool(true), "same file, new ids");
    // The profile's Tempo long connections the other way round: a change.
    let (swapped_inputs, swapped_actions) = flow_parts(Flow {
        swapped: true,
        ..FLOW
    });
    let swapped = format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
         <modes><mode>Default</mode></modes><inputs>{}</inputs><library>{}</library></profile>",
        swapped_inputs
            .concat()
            .replace(OWN, "12345678-1234-1234-1234-1234567890ab"),
        swapped_actions.concat()
    );
    assert_eq!(again(&swapped), Value::Bool(false), "the order is a change");
    // The block landed from the left edge (D-16-NO-BANDS): the file's x 400 and 40 are here
    // `MAP_LEFT` further right.
    let moved = saved
        .replace(&format!("x=\"{}\"", 400 + MAP_LEFT), "x=\"431\"")
        .replace(&format!("x=\"{}\"", 40 + MAP_LEFT), "x=\"77\"");
    assert_ne!(moved, saved, "the places are in the saved text");
    assert_eq!(again(&moved), Value::Bool(true), "a moved box is no change");
}

/// 08 S79, S80: Restore Import takes the starts, boxes and connections the import made back,
/// and the profile is as it was. The profile names the Right stick already, so no `<devices>`
/// entry is added: the entry an import adds for a stick the profile never named stays after
/// Restore Import today, an open gap (RF5-RESTORE-DEVICE-ENTRY, 08 section 10) this test does
/// not cover. Fails on the old code: it removes by the old lists.
#[test]
fn restore_import_takes_the_starts_boxes_and_connections_back() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let named = empty_v17().replace(
        "<devices/>",
        "<devices><device><device-id>12345678-1234-1234-1234-1234567890ab</device-id>\
         <device-name>Right stick</device-name></device></devices>",
    );
    let mut profile = model_of(&named);
    let before = profile.xml_text();
    let mut undo = ImportUndo::new();
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        &flow_pack(FLOW),
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_ne!(profile.xml_text(), before);
    // The fixture's flow, landed as one block at the top left of the empty profile (D-16-NO-BANDS).
    let landed = flow_xml(FLOW);
    check_fixture_shape(&shape(&landed));
    assert_eq!(
        shape(&profile.xml_text()),
        shape_moved(&landed, MAP_LEFT, TOP - 60)
    );
    let done = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
    assert!(done.ok, "{}", done.error);
    assert_eq!(
        profile.xml_text(),
        before,
        "no start, box or connection is left"
    );
}

/// 16 S63, S97 (D-16-FREE-CONTROL; the lead, 2026-12-24: "Free control boxes travel with Device
/// Library configurations and Device Packs"): a free control box of the stick travels with its
/// wires: export writes it in its mode with its place, an import puts it on the stick it imports
/// onto at its place (no binding is made for it), and Restore Import takes it away again. Its
/// size travels with its place (gates pass 31 a). Fails on the old code: the wires had no free
/// control boxes, so the import made none; on a9e14cddf the wires had no `w`.
#[test]
fn a_free_control_box_travels_with_its_device() {
    let source = flow_xml(FLOW).replace(
        "</inputs>",
        &format!(
            "<place device=\"{LEFT_ID}\" input-type=\"button\" input-id=\"3\" mode=\"Default\" \
             x=\"700\" y=\"64\" w=\"300\"/></inputs>"
        ),
    );
    let model = model_of(&source);
    assert_eq!(model.document().free_controls.len(), 1, "{source}");
    let wires = collect_wires(&model, LEFT_ID, None, &Env::new());
    assert_eq!(
        wires["modes"][0]["free"],
        serde_json::json!([{"inputType": "button", "inputId": "3", "x": 700, "y": 64, "w": 300}]),
        "{wires}"
    );
    let members = gmap_members(
        &Env::new(),
        LEFT,
        BRACED,
        Some(&wires),
        &GmapOptions::default(),
    )
    .unwrap();
    let pack = PackMembers { members }.write().unwrap();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let named = empty_v17().replace(
        "<devices/>",
        "<devices><device><device-id>12345678-1234-1234-1234-1234567890ab</device-id>\
         <device-name>Right stick</device-name></device></devices>",
    );
    let mut profile = model_of(&named);
    let before = profile.xml_text();
    let mut undo = ImportUndo::new();
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let right = RIGHT.trim_matches(['{', '}']).to_lowercase();
    let free = &profile.document().free_controls;
    assert_eq!(free.len(), 1, "{}", profile.xml_text());
    assert_eq!(
        crate::profile_model::normalize_uuid(&free[0].device_id),
        right
    );
    assert_eq!(
        (free[0].input_type.as_str(), free[0].input_id.as_str()),
        ("button", "3")
    );
    // It comes with the wires' block (16 S97, D-16-NO-BANDS: the flow's top, y 60, lands on the
    // empty profile's first row, `TOP`, and its left, x 0, on the left edge).
    assert_eq!(
        free[0].place,
        crate::flow::Place {
            x: 700 + MAP_LEFT,
            y: 64 + TOP - 60
        }
    );
    assert_eq!(
        free[0].size,
        crate::flow::SavedSize {
            w: Some(300),
            h: None
        }
    );
    assert!(
        profile
            .document()
            .inputs
            .iter()
            .all(|i| i.input_id.trim() != "3"),
        "no binding is made for it"
    );
    let done = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
    assert!(done.ok, "{}", done.error);
    assert!(profile.document().free_controls.is_empty());
    assert_eq!(profile.xml_text(), before);
}
