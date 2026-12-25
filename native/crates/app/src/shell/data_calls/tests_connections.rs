// SPDX-License-Identifier: GPL-3.0-only

//! BINDING-FLOW stage 1, the control API carries boxes, connections (with their order) and
//! places (13 S71, S72, S150, S187, S188; 16 S97): one profile with a fork, a join, a Wait loop,
//! a shared box and placed boxes goes through `bindings.list`, `bindings.get`, `bindings.connect`,
//! `bindings.disconnect` with Undo and Redo, `bindings.move`, the compare `profile.diff` runs,
//! `profile.export` with `profile.import` and the profile's own text. Built through the model
//! (the contract's operations, 3.5), read and driven through the control API's own dispatch, as
//! `tests.rs` does. Every test fails on today's code: the starts, boxes, connections and places
//! don't exist (the model's `add_start`, `add_box`, `connect`, and the shapes of `bindings.get`).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use gremlin_core::flow::xml::place_of;
use gremlin_core::flow::{FlowGraph, Lane, Place};
use gremlin_core::profile_diff::diff_texts;
use gremlin_core::profile_model::CreateEnv;
use gremlin_core::profile_xml::read;

use super::tests::{desk, Desk, STICK};
use super::*;

/// The ids of what `build` made.
struct Built {
    s1: String,
    s2: String,
    tempo: String,
    wait: String,
    shared: String,
    second: String,
}

/// Button 1's start connects to a Tempo and then to a Map to vJoy (a fork); the Tempo's short
/// point goes to a Wait that connects back to the Tempo (a loop through a Wait), its long point to
/// that Map to vJoy and then to a second one (two connections on one point: their order matters);
/// Button 2's start connects to the first Map to vJoy too (the shared box, a join). Every box
/// is placed.
fn build(desk: &Desk) -> Built {
    desk.with(|m| {
        let env = CreateEnv {
            vjoy_first: Some((1, Some(1))),
            ..CreateEnv::default()
        };
        let lane = || Lane {
            mode: "Default".to_owned(),
            binding: None,
        };
        let key = |n: i64| InputKey::new(STICK, InputType::JoystickButton, n, "Default");
        let s1 = m.add_start(&key(1), InputType::JoystickButton).unwrap();
        let s2 = m.add_start(&key(2), InputType::JoystickButton).unwrap();
        let mut boxed = |kind: &str, x: i32, y: i32| {
            m.add_box(
                kind,
                InputType::JoystickButton,
                lane(),
                Some(Place { x, y }),
                &env,
            )
            .unwrap()
        };
        let tempo = boxed("tempo", 40, 120);
        let wait = boxed("wait", 220, 120);
        let shared = boxed("map-to-vjoy", 400, 60);
        let second = boxed("map-to-vjoy", 400, 180);
        m.connect(&s1, "out", &tempo).unwrap();
        m.connect(&s1, "out", &shared).unwrap();
        m.connect(&s2, "out", &shared).unwrap();
        m.connect(&tempo, "short", &wait).unwrap();
        m.connect(&tempo, "long", &shared).unwrap();
        m.connect(&tempo, "long", &second).unwrap();
        m.connect(&wait, "out", &tempo).unwrap();
        Built {
            s1,
            s2,
            tempo,
            wait,
            shared,
            second,
        }
    })
}

/// What a profile's boxes, connections (with their order) and places say, with no id in it.
#[derive(Debug, PartialEq, Eq)]
struct Shape {
    boxes: Vec<String>,
    connections: Vec<(String, String, String, u32)>,
}

fn shape(text: &str) -> Shape {
    shape_moved(text, 0, 0)
}

/// [`shape`] with every place `dy` lower: the shape an incoming flow has once it lands `dy` lower
/// (16 S97: the block keeps its shape and moves as one).
fn shape_moved(text: &str, dx: i32, dy: i32) -> Shape {
    let profile = read(text).unwrap_or_else(|e| panic!("{e}"));
    let graph = FlowGraph::of(&profile);
    let mut label: HashMap<String, String> = HashMap::new();
    for input in &profile.inputs {
        for binding in &input.bindings {
            label.insert(binding.id.clone(), format!("start {}", input.input_id));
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

/// The built profile has what the tests rely on (so an empty shape can't pass for a match).
fn check_built(shape: &Shape) {
    assert_eq!(shape.boxes.len(), 6, "{shape:?}");
    assert_eq!(shape.connections.len(), 7, "{shape:?}");
    let has = |from: &str, point: &str, to: &str, order: u32| {
        let want = (from.to_owned(), point.to_owned(), to.to_owned(), order);
        assert!(shape.connections.contains(&want), "{want:?} in {shape:?}");
    };
    has("start 1", "out", "tempo@40,120", 1);
    has("start 1", "out", "map-to-vjoy@400,60", 2);
    has("start 2", "out", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "short", "wait@220,120", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,180", 2);
    has("wait@220,120", "out", "tempo@40,120", 1);
}

/// The ids of the boxes a `bindings.get` answer connects from `from` at `point`, in order.
fn leaving(got: &Value, from: &str, point: &str) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = got["connections"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["from"]["box"] == from && c["from"]["point"] == point)
        .map(|c| {
            (
                c["order"].as_u64().unwrap(),
                c["to"]["box"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

/// 13 S71, S72: the binding rows are starts, and `bindings.get` names each box (with its kind,
/// its settings and its place) and each connection (from a box's point, to a box, with its
/// order). Fails on the old code: `bindings.get` has a `tree`, no `boxes` or `connections`.
#[test]
fn bindings_list_and_get_show_starts_boxes_connections_order_and_places() {
    let desk = desk();
    let b = build(&desk);
    check_built(&shape(&desk.xml()));
    let list = desk.ok("bindings.list", json!({"device": STICK}));
    assert_eq!(list["count"], 2, "{list}");
    let rows = list["bindings"].as_array().unwrap();
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [b.s1.as_str(), b.s2.as_str()]);
    // `actions` names every box the binding reaches (13 S71): Tempo, Wait and both Maps.
    assert_eq!(rows[0]["actions"].as_array().unwrap().len(), 4);
    assert_eq!(rows[1]["actions"].as_array().unwrap().len(), 1);

    let got = desk.ok("bindings.get", json!({"id": b.s1}));
    let boxes = got["boxes"].as_array().unwrap();
    let mut kinds: Vec<&str> = boxes.iter().map(|x| x["kind"].as_str().unwrap()).collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        ["map-to-vjoy", "map-to-vjoy", "tempo", "wait"],
        "{got}"
    );
    for x in boxes {
        for gone in ["parent", "selector", "index"] {
            assert!(x.get(gone).is_none(), "{gone} is gone: {x}");
        }
    }
    let tempo = boxes.iter().find(|x| x["id"] == b.tempo.as_str()).unwrap();
    assert_eq!(tempo["place"], json!({"x": 40, "y": 120}), "{tempo}");
    assert_eq!(got["connections"].as_array().unwrap().len(), 6, "{got}");
    assert_eq!(
        leaving(&got, &b.tempo, "long"),
        [(1, b.shared.clone()), (2, b.second.clone())]
    );
    assert_eq!(leaving(&got, &b.tempo, "short"), [(1, b.wait.clone())]);
    assert_eq!(leaving(&got, &b.wait, "out"), [(1, b.tempo.clone())]);
    assert_eq!(
        leaving(&got, &b.s1, "out"),
        [(1, b.tempo.clone()), (2, b.shared.clone())]
    );
    // The shared box is in Button 2's answer too, with only its own connection.
    let two = desk.ok("bindings.get", json!({"id": b.s2}));
    assert_eq!(two["boxes"].as_array().unwrap().len(), 1, "{two}");
    assert_eq!(leaving(&two, &b.s2, "out"), [(1, b.shared.clone())]);
}

/// 13 S187, S188: `bindings.connect` with an order puts the connection there and numbers the
/// rest after it; `bindings.disconnect` takes it off, and Undo and Redo put back exactly what the
/// call changed, the box nothing reaches any more included. Fails on the old code: neither call
/// exists, and the journal's put-back releases a box nothing reaches.
#[test]
fn disconnect_and_connect_keep_the_order_and_undo_keeps_the_box() {
    let desk = desk();
    let b = build(&desk);
    let before = desk.ok("bindings.get", json!({"id": b.s1}));
    let long = before["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["from"]["box"] == b.tempo.as_str() && c["from"]["point"] == "long" && c["order"] == 1
        })
        .unwrap()["id"]
        .clone();
    // The first long connection goes: the second is number 1.
    desk.ok("bindings.disconnect", json!({"id": long}));
    let after = desk.ok("bindings.get", json!({"id": b.s1}));
    assert_eq!(leaving(&after, &b.tempo, "long"), [(1, b.second.clone())]);
    // Joined again first, it is number 1 and the other 2 (the order asked for).
    let made = desk.ok(
        "bindings.connect",
        json!({"from": b.tempo, "point": "long", "to": b.shared, "order": 1}),
    );
    assert!(made["id"].is_string(), "{made}");
    let again = desk.ok("bindings.get", json!({"id": b.s1}));
    assert_eq!(
        leaving(&again, &b.tempo, "long"),
        [(1, b.shared.clone()), (2, b.second.clone())]
    );
    check_built(&shape(&desk.xml()));
    // Undo takes the connect back, then the disconnect: the answer is the first one, ids and all.
    desk.ok("undo", json!({}));
    desk.ok("undo", json!({}));
    assert_eq!(desk.ok("bindings.get", json!({"id": b.s1})), before);
    // A box nothing reaches stays through Undo and Redo (13 S188).
    let lonely = before["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["to"]["box"] == b.second.as_str())
        .unwrap()["id"]
        .clone();
    desk.ok("bindings.disconnect", json!({"id": lonely}));
    assert!(desk.xml().contains(b.second.as_str()), "the box stays");
    desk.ok("undo", json!({}));
    assert!(desk.xml().contains(b.second.as_str()));
    desk.ok("redo", json!({"scope": "api"}));
    assert!(
        desk.xml().contains(b.second.as_str()),
        "and stays after Redo"
    );
}

/// 16 S6, S7, S24, S80; 13 S187: a connection the model refuses is refused with the sentence and
/// the code `refused`, the same words the editor shows, and writes nothing. Fails on the old
/// code: no `bindings.connect`.
#[test]
fn connect_refuses_with_the_editors_words_and_changes_nothing() {
    let desk = desk();
    let b = build(&desk);
    let before = desk.xml();
    let answer = desk.call("bindings.connect", json!({"from": b.wait, "to": b.wait}));
    assert_eq!(answer["ok"], false, "{answer}");
    assert_eq!(answer["code"], "refused");
    assert_eq!(
        answer["error"],
        "Not connected: a box can't connect to itself."
    );
    assert_eq!(desk.xml(), before);
    assert_eq!(
        desk.ok("undo.list", json!({}))["api"]["undo"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "a refusal makes no step"
    );
}

/// 04 S49, 13 S72, 13 S58 (4): while the profile is running, no connection is made or taken off
/// (`not_ready`, the sentence that begins "The profile is running."; the API's refusal for
/// running is `not_ready`, only a refusal the model gives is `refused`), and boxes can still be
/// moved, which `bindings.get` then shows: its `place` is the saved place (question 16 a)),
/// the very numbers `move_boxes` took. Fails on the old code: no connections, no `move_boxes`.
#[test]
fn while_the_profile_runs_wiring_is_refused_and_a_move_goes_through() {
    let desk = desk();
    let b = build(&desk);
    let connection = desk.ok("bindings.get", json!({"id": b.s2}))["connections"][0]["id"].clone();
    desk.running.store(true, Ordering::SeqCst);
    let refused = desk.call(
        "bindings.connect",
        json!({"from": b.tempo, "point": "long", "to": b.wait}),
    );
    let said = |answer: &Value| {
        answer["error"]
            .as_str()
            .unwrap()
            .starts_with("The profile is running.")
    };
    assert!(said(&refused), "{refused}");
    assert_eq!(refused["code"], "not_ready");
    let refused = desk.call("bindings.disconnect", json!({"id": connection}));
    assert!(said(&refused), "{refused}");
    assert_eq!(refused["code"], "not_ready");
    desk.with(|m| m.move_boxes(&[(b.tempo.as_str(), Place { x: 90, y: 95 })]))
        .unwrap();
    desk.running.store(false, Ordering::SeqCst);
    let got = desk.ok("bindings.get", json!({"id": b.s1}));
    let tempo = got["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == b.tempo.as_str())
        .unwrap()
        .clone();
    assert_eq!(tempo["place"], json!({"x": 90, "y": 95}));
}

/// 16 S97, 13 S150: what `profile.diff` and `history.diff` run (`diff_texts`) names a changed
/// connection but never a moved box. Fails on the old code: it skips only `id`, so a place is a
/// difference, and it reads no connections.
#[test]
fn the_diff_sees_a_connection_and_ignores_a_moved_box() {
    let desk = desk();
    let b = build(&desk);
    let before = desk.xml();
    desk.with(|m| {
        m.move_boxes(&[
            (b.tempo.as_str(), Place { x: 1, y: 2 }),
            (b.wait.as_str(), Place { x: 3, y: 4 }),
        ])
    })
    .unwrap();
    let moved = desk.xml();
    assert_ne!(moved, before, "the places are in the text");
    let diff = diff_texts(&before, &moved).unwrap();
    assert!(diff.differences.is_empty(), "{:?}", diff.differences);
    let second_long = desk.with(|m| leaving_id(m, &b));
    desk.with(|m| m.move_connection(&second_long, true))
        .unwrap();
    let reordered = desk.xml();
    let diff = diff_texts(&moved, &reordered).unwrap();
    assert!(!diff.differences.is_empty(), "the order is a difference");
    assert!(
        diff.differences.iter().all(|d| !d.path.contains("place")),
        "{:?}",
        diff.differences
    );
}

/// The id of the Tempo's second long connection (the one `move_connection(.., true)` puts first).
fn leaving_id(model: &ProfileModel, b: &Built) -> String {
    let profile = read(&model.xml_text()).unwrap();
    let graph = FlowGraph::of(&profile);
    graph.out(&b.tempo, "long")[1].id.clone()
}

/// 13 S72, 04 S76: `bindings.move` orders a control's starts only; a `parent` or `selector` is
/// `bad_args` and says what it takes. A second start on Button 1 moves ahead of the first, and
/// the rows follow. Fails on the old code: it moves an action to a parent.
#[test]
fn bindings_move_orders_starts_and_refuses_a_parent() {
    let desk = desk();
    let b = build(&desk);
    let key = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
    let extra = desk
        .with(|m| m.add_start(&key, InputType::JoystickButton))
        .unwrap();
    let order = |desk: &Desk| -> Vec<String> {
        desk.ok("bindings.list", json!({"device": STICK}))["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["input"]["id"] == 1)
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(order(&desk), [b.s1.clone(), extra.clone()]);
    desk.with(|m| m.move_start(&extra, 1)).unwrap();
    assert_eq!(order(&desk), [extra.clone(), b.s1.clone()]);
    assert_eq!(
        desk.code(
            "bindings.move",
            json!({"id": extra, "to": 0, "parent": b.tempo, "selector": "short"})
        ),
        "bad_args"
    );
}

/// 13 S72: the words of a move count places from 1 ("place 1" is the first) while `to` counts
/// from 0. Fails on the old code: `to: 0` said "to place 0".
#[test]
fn bindings_move_says_places_from_one() {
    let desk = desk();
    let b = build(&desk);
    let key = InputKey::new(STICK, InputType::JoystickButton, 1, "Default");
    let extra = desk
        .with(|m| m.add_start(&key, InputType::JoystickButton))
        .unwrap();
    let first = desk.ok("bindings.move", json!({"id": extra, "to": 0}));
    assert!(first["text"].as_str().unwrap().ends_with("to place 1"));
    let second = desk.ok("bindings.move", json!({"id": b.s1, "to": 1}));
    assert!(second["text"].as_str().unwrap().ends_with("to place 2"));
}

/// 16 S97, 08 S124: the profile's own text and the files carry the flow. The text read back writes
/// the same boxes, connections in the same order and places; `profile.export` writes it and
/// `profile.import` into another profile adds both controls with the same flow. Fails on the old
/// code: the starts and boxes can't be made, and the import reads the old lists.
#[test]
fn export_and_import_carry_the_flow() {
    let desk = desk();
    build(&desk);
    let source = desk.xml();
    check_built(&shape(&source));
    let path = desk.dir.0.join("flow.xml");
    desk.ok(
        "profile.export",
        json!({"path": path.display().to_string()}),
    );
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(shape(&String::from_utf8_lossy(&bytes[3..])), shape(&source));
    let other = super::tests::desk();
    // The import leaves out inputs whose device is not in the open profile, so give it the stick.
    other
        .with(|m| {
            let k = InputKey::new(STICK, InputType::JoystickButton, 9, "Default");
            m.add_start(&k, InputType::JoystickButton)
        })
        .unwrap();
    let before = other.ok("bindings.list", json!({}))["count"].clone();
    let added = other.ok(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(added["added"], 2, "{added}");
    // The file's places are its profile's world points (16 S97, D-16-NO-BANDS): the flow moves as
    // one block below everything here (the stick's start is laid out on the first row) from the
    // left edge, so every box moves by the same amount.
    let corner = |text: &str| {
        let places: Vec<Place> = read(text)
            .unwrap()
            .library
            .iter()
            .filter_map(place_of)
            .collect();
        (
            places.iter().map(|p| p.x).min().unwrap(),
            places.iter().map(|p| p.y).min().unwrap(),
        )
    };
    let (was, now) = (corner(&source), corner(&other.xml()));
    use gremlin_core::flow_layout::{BOX, LEFT, TOP, UNDER_ROW};
    assert!(now.1 >= TOP + BOX.h + UNDER_ROW, "{now:?}");
    assert!(now.0 >= LEFT, "{now:?}");
    assert_eq!(
        shape(&other.xml()),
        shape_moved(&source, now.0 - was.0, now.1 - was.1)
    );
    // Undo takes the whole import back in one step.
    other.ok("undo", json!({}));
    assert_eq!(other.ok("bindings.list", json!({}))["count"], before);
}
