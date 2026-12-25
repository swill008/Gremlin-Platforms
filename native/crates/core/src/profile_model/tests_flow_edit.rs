// SPDX-License-Identifier: GPL-3.0-only

//! The model's edits of boxes and connections (16 S1, S2, S6-S9, S15, S20, S21, S23, S24, S44,
//! S96; 04 S14, S44, S46, S49, S70, S71, S76; 05 S46-S48, S144, S164; 13 S72, S188). Every test
//! fails on the old code: a binding held a Root whose lists held the actions, there were no
//! connections, lanes or places, and none of these operations existed (`add_binding` made a Root,
//! `release` deleted what lost its last user, `set_behavior` took an input and an index).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::refusal::Refusal;
use super::validity::{ActionRules, CreateCtx, CreateEnv};
use super::*;
use crate::action_registry::{self, ActionDeclaration, Heading, Points};
use crate::event::InputType;
use crate::flow::{self, FlowGraph, Lane, Place, OUT};
use crate::profile_xml::{parse_element, Binding, Element, Input, Mode, Node};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const DEFAULT: &str = "Default";

fn a_box(id: &str, kind: &str) -> Element {
    let mut b = Element::new("action");
    b.set_attribute("id", id);
    b.set_attribute("type", kind);
    b
}

/// A box with one integer setting.
fn with_setting(mut b: Element, name: &str, value: &str) -> Element {
    b.children
        .push(Node::Element(actions::property("int", name, value)));
    b
}

/// The box `b` with a connection `id` from `point` to `to`, last on its point.
fn connected(mut b: Element, id: &str, point: &str, to: &str) -> Element {
    flow::add_connection(&mut b, id, point, to, None);
    b
}

fn in_lane(mut b: Element, mode: &str, binding: Option<&str>) -> Element {
    let lane = Lane {
        mode: mode.to_owned(),
        binding: binding.map(str::to_owned),
    };
    flow::set_lane(&mut b, Some(lane));
    b
}

/// A start working as `behavior`, its connections `(id, to)` in order.
fn start(id: &str, behavior: &str, to: &[(&str, &str)]) -> Binding {
    Binding {
        id: id.to_owned(),
        behavior: behavior.to_owned(),
        virtual_button: None,
        note: String::new(),
        plugin_command: None,
        place: None,
        gate_places: crate::flow::GatePlaces::default(),
        size: crate::flow::SavedSize::default(),
        gate_sizes: crate::flow::GateSizes::default(),
        gate_leaders: crate::flow::GateLeaders::default(),
        connections: to
            .iter()
            .zip(1u32..)
            .map(|((connection, to), order)| flow::BoxConnection {
                id: (*connection).to_owned(),
                from: id.to_owned(),
                point: OUT.to_owned(),
                to: (*to).to_owned(),
                order,
                look: flow::LeaderLook::default(),
            })
            .collect(),
    }
}

fn input(kind: &str, n: i64, mode: &str, starts: Vec<Binding>) -> Input {
    Input {
        device_id: STICK.to_owned(),
        input_type: kind.to_owned(),
        mode: mode.to_owned(),
        input_id: n.to_string(),
        osc_uid: None,
        bindings: starts,
        action_name: String::new(),
    }
}

fn key(kind: InputType, n: i64) -> InputKey {
    InputKey::new(STICK, kind, n, DEFAULT)
}

/// A model of these inputs and boxes, with the modes Default and Combat; new ids are `new-1`,
/// `new-2`...
fn model(inputs: Vec<Input>, boxes: Vec<Element>) -> ProfileModel {
    let mut m = ProfileModel::new();
    m.doc.modes.push(Mode {
        name: "Combat".to_owned(),
        parent: None,
    });
    for item in inputs {
        let device = item.device_id.clone();
        m.group_mut(&device).push(item);
    }
    m.doc.library = boxes;
    m.sync();
    let mut n = 0;
    m.set_id_source(move || {
        n += 1;
        format!("new-{n}")
    });
    m
}

fn ids(m: &ProfileModel) -> Vec<&str> {
    m.doc
        .library
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect()
}

fn lane(m: &ProfileModel, id: &str) -> Option<Lane> {
    m.action(id).and_then(flow::lane_of)
}

fn laned(mode: &str, binding: &str) -> Option<Lane> {
    Some(Lane {
        mode: mode.to_owned(),
        binding: Some(binding.to_owned()),
    })
}

/// The connections leaving a start or box: (id, point, to, order).
fn outs(m: &ProfileModel, from: &str) -> Vec<(String, String, String, u32)> {
    let graph = m.flow_graph();
    graph
        .outs(from)
        .into_iter()
        .map(|c| (c.id.clone(), c.point.clone(), c.to.clone(), c.order))
        .collect()
}

fn refused(sentence: &str) -> Refusal {
    Refusal(sentence.to_owned())
}

/// The Chain as the actions crate declares it, with its points from `steps` (core's golden
/// table can't carry the function).
fn chain_declaration() -> ActionDeclaration {
    fn steps(settings: &Element) -> Vec<String> {
        let count = settings
            .elements()
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("steps"))
            .and_then(|p| p.child("value"))
            .and_then(Element::text)
            .and_then(|t| t.trim().parse::<u32>().ok())
            .unwrap_or(1);
        (1..=count).map(|n| n.to_string()).collect()
    }
    ActionDeclaration {
        tag: "chain",
        name: "Chain",
        short_name: "",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::FromSettings {
            set: "steps",
            names: steps,
        },
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "",
        form: "",
        icon: "",
        modes: None,
        box_values: &[],
    }
}

/// 16 S6, S7, S24, S80; 05 S144, S164: each refusal of a connection, in the contract's words.
#[test]
fn each_refusal_of_a_connection_has_its_sentence() {
    let mut m = model(
        vec![
            input("axis", 1, DEFAULT, vec![start("s-axis", "axis", &[])]),
            input(
                "button",
                2,
                DEFAULT,
                vec![start("s-btn", "button", &[("k1", "vjoy")])],
            ),
        ],
        vec![
            a_box("tempo", "tempo"),
            a_box("vjoy", "map-to-vjoy"),
            connected(a_box("c1", "condition"), "k2", "true", "c2"),
            a_box("c2", "condition"),
        ],
    );
    assert_eq!(
        m.connect("tempo", "short", "tempo"),
        Err(refused("Not connected: a box can't connect to itself."))
    );
    assert_eq!(
        m.connect("s-axis", OUT, "tempo"),
        Err(refused(
            "Not connected: Tempo takes a button, and X Axis is an axis."
        ))
    );
    assert_eq!(
        m.connect("s-axis", OUT, "vjoy"),
        Err(refused(
            "Not connected: Map to vJoy already gets a button, and X Axis is an axis."
        ))
    );
    assert_eq!(
        m.connect("c2", "false", "c1"),
        Err(refused(
            "Not connected: that would make a loop without a Wait box."
        ))
    );
    assert_eq!(
        m.check_connection("c2", "false", "c1"),
        Err(refused(
            "Not connected: that would make a loop without a Wait box."
        ))
    );
    assert!(m.check_connection("s-btn", OUT, "tempo").is_ok());
}

/// 16 S6: a box takes the type of what reaches it, so a connection that would change what
/// reaches a box further on to a type its other connections don't bring is refused too.
#[test]
fn a_connection_that_mixes_types_further_on_is_refused() {
    let mut m = model(
        vec![
            input("axis", 1, DEFAULT, vec![start("s-axis", "axis", &[])]),
            input(
                "button",
                2,
                DEFAULT,
                vec![start("s-btn", "button", &[("k1", "cond")])],
            ),
        ],
        vec![
            in_lane(
                connected(a_box("curve", "response-curve"), "k2", OUT, "cond"),
                DEFAULT,
                None,
            ),
            a_box("cond", "condition"),
        ],
    );
    assert_eq!(
        m.connect("s-axis", OUT, "curve"),
        Err(refused(
            "Not connected: Condition already gets a button, and Response Curve is an axis."
        ))
    );
}

/// 16 S6, S80: a refused connection changes nothing and makes no edit.
#[test]
fn a_refused_connection_changes_nothing() {
    let mut m = model(
        vec![input("axis", 1, DEFAULT, vec![start("s1", "axis", &[])])],
        vec![a_box("tempo", "tempo")],
    );
    let before = (m.groups.clone(), m.doc.library.clone(), m.own_edit_count());
    assert!(m.connect("s1", OUT, "tempo").is_err());
    assert!(m.connect("s1", OUT, "nothing").is_err());
    assert_eq!(
        (m.groups.clone(), m.doc.library.clone(), m.own_edit_count()),
        before
    );
}

/// 16 S9; 04 S71; 05 S47: deleting a box removes it and its connections; the boxes after it
/// stay, each with the lane of the binding that reached it (04 S14).
#[test]
fn deleting_a_box_removes_its_connections_and_keeps_the_boxes_after_with_a_lane() {
    let tempo = connected(
        connected(a_box("tempo", "tempo"), "k2", "short", "toggle"),
        "k3",
        "long",
        "key",
    );
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo")])],
        )],
        vec![
            tempo,
            a_box("toggle", "smart-toggle"),
            a_box("key", "map-to-keyboard"),
        ],
    );
    m.delete_boxes(&["tempo"], &[]).unwrap();
    assert_eq!(ids(&m), ["toggle", "key"]);
    assert!(outs(&m, "s1").is_empty());
    assert_eq!(lane(&m, "toggle"), laned(DEFAULT, "s1"));
    assert_eq!(lane(&m, "key"), laned(DEFAULT, "s1"));
    // A start is not a box: deleting it this way does nothing.
    m.delete_boxes(&["s1"], &[]).unwrap();
    assert_eq!(m.starts_of(&key(InputType::JoystickButton, 1)), ["s1"]);
}

/// 16 S8; 13 S188: disconnecting the last connection into a box keeps both boxes, the one it led
/// to with its lane; a connection that reaches it again takes the lane away.
#[test]
fn disconnecting_the_last_connection_into_a_box_keeps_it_with_its_lane() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo")])],
        )],
        vec![
            connected(a_box("tempo", "tempo"), "k2", "short", "key"),
            a_box("key", "map-to-keyboard"),
        ],
    );
    m.disconnect("k1").unwrap();
    assert_eq!(ids(&m), ["tempo", "key"]);
    assert_eq!(lane(&m, "tempo"), laned(DEFAULT, "s1"));
    assert_eq!(lane(&m, "key"), None, "the box after it is still reached");
    m.connect("s1", OUT, "tempo").unwrap();
    assert_eq!(lane(&m, "tempo"), None);
    assert_eq!(
        m.disconnect("gone"),
        Err(refused("There is no connection gone."))
    );
}

/// 16 S9; 04 S14; contract 3.1: deleting a parked box (one with a lane) leaves the box after it
/// in that lane, with its mode and binding, never in another mode's lane, so removing that
/// binding still takes it.
#[test]
fn deleting_a_lane_box_keeps_the_box_after_it_in_that_lane() {
    let mut m = model(
        vec![input(
            "button",
            7,
            DEFAULT,
            vec![start("s7", "button", &[])],
        )],
        vec![
            in_lane(
                connected(a_box("parked", "smart-toggle"), "k1", OUT, "after"),
                DEFAULT,
                Some("s7"),
            ),
            a_box("after", "map-to-keyboard"),
        ],
    );
    m.delete_boxes(&["parked"], &[]).unwrap();
    assert_eq!(ids(&m), ["after"]);
    assert_eq!(lane(&m, "after"), laned(DEFAULT, "s7"));
    m.remove_start("s7").unwrap();
    assert!(ids(&m).is_empty(), "the binding's lane box goes with it");
}

/// 04 S14; 16 S24: a connection back into a parked Wait box from the box only it reaches makes a
/// loop nothing else reaches: the Wait box keeps its lane, so neither box is lost at the next
/// save. A start that reaches it takes the lane away.
#[test]
fn a_loop_back_into_a_parked_box_keeps_its_lane() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[])],
        )],
        vec![
            in_lane(
                connected(a_box("wait", "wait"), "k1", OUT, "cond"),
                DEFAULT,
                Some("s1"),
            ),
            a_box("cond", "condition"),
        ],
    );
    m.connect("cond", "true", "wait").unwrap();
    assert_eq!(lane(&m, "wait"), laned(DEFAULT, "s1"));
    assert_eq!(lane(&m, "cond"), None);
    let text = m.xml_text();
    assert!(
        text.contains("id=\"wait\"") && text.contains("id=\"cond\""),
        "{text}"
    );
    m.connect("s1", OUT, "wait").unwrap();
    assert_eq!(lane(&m, "wait"), None);
}

/// 04 S14; 16 S69 (B-7, M3-3): a start that reaches a parked loop through the box after its Wait
/// box takes the Wait box's lane away too, so the loop goes with the binding that reaches it
/// (drawn in its band), and both boxes are still saved. Fails on the old code: only the lane of
/// the box connected to was looked at, so the Wait box kept s1's lane.
#[test]
fn a_start_that_reaches_a_parked_loop_through_another_box_takes_its_lane() {
    let mut m = model(
        vec![
            input("button", 1, DEFAULT, vec![start("s1", "button", &[])]),
            input("button", 2, DEFAULT, vec![start("s2", "button", &[])]),
        ],
        vec![
            in_lane(
                connected(a_box("wait", "wait"), "k1", OUT, "cond"),
                DEFAULT,
                Some("s1"),
            ),
            connected(a_box("cond", "condition"), "k2", "true", "wait"),
        ],
    );
    m.connect("s2", OUT, "cond").unwrap();
    assert_eq!(lane(&m, "wait"), None, "s2 reaches it through cond");
    assert_eq!(lane(&m, "cond"), None);
    let text = m.xml_text();
    assert!(
        text.contains("id=\"wait\"") && text.contains("id=\"cond\""),
        "{text}"
    );
    // A second connection inside the loop reaches the Wait box only from itself: the lane stays.
    let mut parked = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[])],
        )],
        vec![
            in_lane(
                connected(a_box("wait", "wait"), "k1", OUT, "cond"),
                DEFAULT,
                Some("s1"),
            ),
            connected(a_box("cond", "condition"), "k2", "true", "wait"),
        ],
    );
    parked.connect("wait", OUT, "cond").unwrap();
    assert_eq!(lane(&parked, "wait"), laned(DEFAULT, "s1"));
    assert_eq!(lane(&parked, "cond"), None);
}

/// 13 S72; 05 S48, S126: removing a binding takes the boxes only it reaches, the box parked in
/// its lane among them, and keeps a box another binding reaches.
#[test]
fn remove_start_removes_the_boxes_only_it_reaches_and_keeps_a_shared_box() {
    let mut m = model(
        vec![
            input(
                "button",
                1,
                DEFAULT,
                vec![start("s1", "button", &[("k1", "toggle")])],
            ),
            input(
                "button",
                2,
                DEFAULT,
                vec![start("s2", "button", &[("k2", "shared")])],
            ),
        ],
        vec![
            connected(a_box("toggle", "smart-toggle"), "k3", OUT, "shared"),
            a_box("shared", "map-to-vjoy"),
            in_lane(a_box("parked", "map-to-keyboard"), DEFAULT, Some("s1")),
        ],
    );
    m.remove_start("s1").unwrap();
    assert_eq!(ids(&m), ["shared"]);
    assert!(m.starts_of(&key(InputType::JoystickButton, 1)).is_empty());
    assert_eq!(outs(&m, "s2").len(), 1);
    assert_eq!(m.users_of("shared"), [key(InputType::JoystickButton, 2)]);
}

/// 04 S71: dropping inputs removes their starts as `remove_start` does; nothing else goes.
#[test]
fn drop_inputs_keeps_a_box_another_input_reaches() {
    let mut m = model(
        vec![
            input(
                "button",
                1,
                DEFAULT,
                vec![start("s1", "button", &[("k1", "own"), ("k2", "shared")])],
            ),
            input(
                "button",
                2,
                DEFAULT,
                vec![start("s2", "button", &[("k3", "shared")])],
            ),
        ],
        vec![
            a_box("own", "map-to-keyboard"),
            a_box("shared", "map-to-vjoy"),
        ],
    );
    m.drop_inputs(STICK, &[key(InputType::JoystickButton, 1)]);
    assert_eq!(ids(&m), ["shared"]);
    assert!(m.input(&key(InputType::JoystickButton, 1)).is_none());
}

/// 13 S72; 04 S76: a start's place among its input's starts is its `n`.
#[test]
fn move_start_changes_n() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![
                start("s1", "button", &[]),
                start("s2", "button", &[]),
                start("s3", "button", &[]),
            ],
        )],
        Vec::new(),
    );
    let k = key(InputType::JoystickButton, 1);
    m.move_start("s3", 1).unwrap();
    assert_eq!(m.starts_of(&k), ["s3", "s1", "s2"]);
    let graph = FlowGraph::of(m.document());
    let n: Vec<(&str, u32)> = graph
        .starts()
        .iter()
        .map(|s| (s.start.as_str(), s.n))
        .collect();
    assert_eq!(n, [("s3", 1), ("s1", 2), ("s2", 3)]);
    m.move_start("s3", 9).unwrap();
    assert_eq!(m.starts_of(&k), ["s1", "s2", "s3"]);
}

/// 16 S15: Duplicate copies the box's settings and none of its connections or its place.
#[test]
fn duplicate_copies_settings_and_no_connections() {
    let mut tempo = connected(
        with_setting(a_box("tempo", "tempo"), "duration", "300"),
        "k2",
        "short",
        "key",
    );
    flow::set_place(&mut tempo, Some(Place { x: 40, y: 80 }));
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo")])],
        )],
        vec![tempo.clone(), a_box("key", "map-to-keyboard")],
    );
    let copy = m.duplicate_box("tempo").unwrap();
    assert_eq!(copy, "new-1");
    let made = m.action(&copy).unwrap();
    assert_eq!(
        flow::settings_of(made).children,
        flow::settings_of(&tempo).children
    );
    assert!(flow::connections_of(made).is_empty());
    assert_eq!(flow::place_of(made), None);
    assert_eq!(lane(&m, &copy), laned(DEFAULT, "s1"));
    assert_eq!(m.action("tempo"), Some(&tempo));
    assert_eq!(m.input_type_of(&copy), Some(InputType::JoystickButton));
}

/// LG17 78 a: Paste Here makes an independent copy of each copied box at its place with its
/// size, in the lane given, nothing connected, as Duplicate does. Fails on the old code: there
/// was no `paste_boxes`.
#[test]
fn paste_makes_copies_at_their_places_with_their_sizes_in_the_lane() {
    let tempo = connected(
        with_setting(a_box("tempo", "tempo"), "duration", "300"),
        "k2",
        "short",
        "key",
    );
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo")])],
        )],
        vec![tempo.clone(), a_box("key", "map-to-keyboard")],
    );
    let size = flow::SavedSize {
        w: Some(300),
        h: None,
    };
    let copies = [PastedBox {
        settings: tempo.clone(),
        place: Place { x: 500, y: 700 },
        size,
        input: Some(InputType::JoystickButton),
    }];
    let lane = Lane {
        mode: DEFAULT.to_owned(),
        binding: None,
    };
    let made = m.paste_boxes(&copies, &lane).unwrap();
    assert_eq!(made, ["new-1"]);
    let copy = m.action("new-1").unwrap();
    assert_eq!(
        flow::settings_of(copy).children,
        flow::settings_of(&tempo).children
    );
    assert!(flow::connections_of(copy).is_empty());
    assert_eq!(flow::place_of(copy), Some(Place { x: 500, y: 700 }));
    assert_eq!(flow::size_of(copy), size);
    assert_eq!(flow::lane_of(copy), Some(lane));
    assert_eq!(m.input_type_of("new-1"), Some(InputType::JoystickButton));
    assert_eq!(
        m.action("tempo"),
        Some(&tempo),
        "the copied box stays as it was"
    );
}

/// LG17 79 a: Paste Settings gives each box of the same kind the copied box's settings with its
/// own label kept; a box of another kind, the box copied from and a box that already has them
/// are left out. Fails on the old code: there was no `pasted_settings`.
#[test]
fn pasted_settings_keep_each_label_and_skip_other_kinds_and_unchanged_boxes() {
    let labelled = |id: &str, scan: &str, label: &str| {
        let mut b = with_setting(a_box(id, "map-to-keyboard"), "scan-code", scan);
        b.children.push(Node::Element(actions::property(
            "string",
            "action-label",
            label,
        )));
        b
    };
    let m = model(
        vec![],
        vec![
            labelled("a", "30", "Key A"),
            labelled("b", "31", "Key B"),
            labelled("c", "30", "Key C"),
            with_setting(a_box("t", "tempo"), "scan-code", "31"),
        ],
    );
    let held = m.action("a").unwrap().clone();
    let out = m.pasted_settings(&held, &["a", "b", "c", "t"]);
    assert_eq!(out.len(), 1, "only b changes: {out:?}");
    let (id, settings) = &out[0];
    assert_eq!(id, "b");
    let written = flow::with_settings(m.action("b").unwrap(), settings);
    assert_eq!(
        crate::action_write::read_string(&written, "action-label").as_deref(),
        Some("Key B")
    );
    assert_eq!(
        crate::action_write::raw_value(
            crate::action_write::first_property(&written, "scan-code"),
            &["int"]
        )
        .flatten()
        .as_deref(),
        Some("30")
    );
}

/// 16 S21; 04 S76: Move Earlier on the first connection of a point changes nothing; Move Later
/// swaps it with the next, on a start and on a box's point.
#[test]
fn move_earlier_on_the_first_connection_is_a_no_op() {
    let tempo = connected(
        connected(a_box("tempo", "tempo"), "k3", "short", "a"),
        "k4",
        "short",
        "b",
    );
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo"), ("k2", "a")])],
        )],
        vec![
            tempo,
            a_box("a", "map-to-keyboard"),
            a_box("b", "map-to-keyboard"),
        ],
    );
    let edits = m.own_edit_count();
    m.move_connection("k1", true).unwrap();
    m.move_connection("k3", true).unwrap();
    assert_eq!(m.own_edit_count(), edits);
    m.move_connection("k1", false).unwrap();
    let starts: Vec<(String, u32)> = outs(&m, "s1").into_iter().map(|c| (c.0, c.3)).collect();
    assert_eq!(starts, [("k2".to_owned(), 1), ("k1".to_owned(), 2)]);
    m.move_connection("k4", true).unwrap();
    let short: Vec<(String, u32)> = outs(&m, "tempo").into_iter().map(|c| (c.0, c.3)).collect();
    assert_eq!(short, [("k4".to_owned(), 1), ("k3".to_owned(), 2)]);
}

/// 16 S20: a new connection is numbered last on its point, `connect_at` puts it where asked, and
/// the numbers close up when one goes.
#[test]
fn connections_are_numbered_on_their_point_and_close_up() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[])],
        )],
        vec![
            a_box("a", "map-to-keyboard"),
            a_box("b", "map-to-keyboard"),
            a_box("c", "map-to-keyboard"),
        ],
    );
    let first = m.connect("s1", OUT, "a").unwrap();
    let second = m.connect("s1", OUT, "b").unwrap();
    let third = m.connect_at("s1", OUT, "c", 1).unwrap();
    let order = |m: &ProfileModel| -> Vec<(String, u32)> {
        outs(m, "s1").into_iter().map(|c| (c.2, c.3)).collect()
    };
    assert_eq!(
        order(&m),
        [
            ("c".to_owned(), 1),
            ("a".to_owned(), 2),
            ("b".to_owned(), 3)
        ]
    );
    m.disconnect(&first).unwrap();
    assert_eq!(order(&m), [("c".to_owned(), 1), ("b".to_owned(), 2)]);
    assert_eq!((second.as_str(), third.as_str()), ("new-2", "new-3"));
}

/// 04 S49: while the profile is running every edit is refused with "The profile is running."
/// except a move of boxes, which goes through and gives the box its place (16 S96).
#[test]
fn every_edit_but_a_move_is_refused_while_the_profile_is_running() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "key")])],
        )],
        vec![
            a_box("key", "map-to-keyboard"),
            a_box("other", "map-to-keyboard"),
        ],
    );
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let before = (m.groups.clone(), m.doc.library.clone());
    let k = key(InputType::JoystickButton, 1);
    assert_eq!(m.connect("s1", OUT, "other"), Err(Refusal::running()));
    assert_eq!(m.disconnect("k1"), Err(Refusal::running()));
    assert_eq!(m.delete_boxes(&["key"], &[]), Err(Refusal::running()));
    assert_eq!(m.duplicate_box("key"), Err(Refusal::running()));
    assert_eq!(
        m.add_start(&k, InputType::JoystickButton),
        Err(Refusal::running())
    );
    assert_eq!(m.remove_start("s1"), Err(Refusal::running()));
    assert_eq!(m.move_start("s1", 1), Err(Refusal::running()));
    assert_eq!(m.set_note("s1", "Fire"), Err(Refusal::running()));
    assert_eq!(m.move_connection("k1", true), Err(Refusal::running()));
    assert_eq!((m.groups.clone(), m.doc.library.clone()), before);
    let place = Place { x: 10, y: 20 };
    m.move_boxes(&[("key", place), ("s1", place)]).unwrap();
    assert_eq!(m.action("key").and_then(flow::place_of), Some(place));
    assert_eq!(m.input(&k).unwrap().bindings[0].place, Some(place));
}

/// 16 S23: each point with its number of connections, in the kind's order; the Chain's points
/// come from its `steps`.
#[test]
fn points_of_counts_each_point() {
    let tempo = connected(
        connected(
            connected(a_box("tempo", "tempo"), "k2", "short", "a"),
            "k3",
            "short",
            "a",
        ),
        "k4",
        "long",
        "a",
    );
    let m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "tempo")])],
        )],
        vec![tempo, a_box("a", "map-to-keyboard")],
    );
    assert_eq!(
        m.points_of("tempo"),
        [("short".to_owned(), 2), ("long".to_owned(), 1)]
    );
    assert_eq!(m.points_of("s1"), [(OUT.to_owned(), 1)]);
    assert_eq!(m.points_of("a"), Vec::<(String, u32)>::new());
    action_registry::with_declarations(vec![chain_declaration()], || {
        let chain = connected(
            with_setting(a_box("chain", "chain"), "steps", "3"),
            "k5",
            "2",
            "a",
        );
        let m = model(Vec::new(), vec![chain, a_box("a", "map-to-keyboard")]);
        assert_eq!(
            m.points_of("chain"),
            [
                ("1".to_owned(), 0),
                ("2".to_owned(), 1),
                ("3".to_owned(), 0)
            ]
        );
    });
}

/// 16 S23: settings with fewer steps take the connections of the steps that went with them; the
/// box they led to stays with its lane.
#[test]
fn settings_with_fewer_steps_remove_the_connections_of_the_steps_that_went() {
    action_registry::with_declarations(vec![chain_declaration()], || {
        let chain = connected(
            connected(
                with_setting(a_box("chain", "chain"), "steps", "3"),
                "k2",
                "1",
                "a",
            ),
            "k3",
            "3",
            "b",
        );
        let mut m = model(
            vec![input(
                "button",
                1,
                DEFAULT,
                vec![start("s1", "button", &[("k1", "chain")])],
            )],
            vec![
                chain,
                a_box("a", "map-to-keyboard"),
                a_box("b", "map-to-keyboard"),
            ],
        );
        let fewer = with_setting(a_box("chain", "chain"), "steps", "2");
        m.set_box_settings("chain", &fewer).unwrap();
        let left: Vec<String> = outs(&m, "chain").into_iter().map(|c| c.0).collect();
        assert_eq!(left, ["k2"]);
        assert_eq!(lane(&m, "b"), laned(DEFAULT, "s1"));
        assert_eq!(ids(&m), ["chain", "a", "b"]);
    });
}

/// 16 S6; 05 S164: a box works as what reaches it, through each point's type.
#[test]
fn input_type_of_is_what_reaches_the_box() {
    let mut m = model(
        vec![
            input(
                "axis",
                1,
                DEFAULT,
                vec![start("s-axis", "axis", &[("k1", "curve")])],
            ),
            input(
                "button",
                2,
                DEFAULT,
                vec![start("s-btn", "button", &[("k2", "tempo")])],
            ),
            input(
                "hat",
                1,
                DEFAULT,
                vec![start("s-hat", "hat", &[("k3", "hat")])],
            ),
        ],
        vec![
            connected(a_box("curve", "response-curve"), "k4", OUT, "cond"),
            a_box("cond", "condition"),
            connected(a_box("tempo", "tempo"), "k5", "long", "vjoy"),
            a_box("vjoy", "map-to-vjoy"),
            connected(a_box("hat", "hat-buttons"), "k6", "North", "toggle"),
            a_box("toggle", "smart-toggle"),
            a_box("alone", "map-to-keyboard"),
        ],
    );
    assert_eq!(m.input_type_of("s-axis"), Some(InputType::JoystickAxis));
    assert_eq!(m.input_type_of("cond"), Some(InputType::JoystickAxis));
    assert_eq!(m.input_type_of("tempo"), Some(InputType::JoystickButton));
    assert_eq!(m.input_type_of("vjoy"), Some(InputType::JoystickButton));
    assert_eq!(m.input_type_of("toggle"), Some(InputType::JoystickButton));
    assert_eq!(m.input_type_of("alone"), None);
    m.made_types.insert("alone".to_owned(), InputType::Keyboard);
    assert_eq!(m.input_type_of("alone"), Some(InputType::Keyboard));
}

/// 04 S70; 05 S46: changing Treat as removes the start's connections (the UI asks first) and
/// gives the binding the virtual button it needs; the boxes stay in its lane.
#[test]
fn set_behavior_removes_the_start_s_connections_and_keeps_the_boxes() {
    let mut m = model(
        vec![input(
            "axis",
            1,
            DEFAULT,
            vec![start("s1", "axis", &[("k1", "curve")])],
        )],
        vec![a_box("curve", "response-curve")],
    );
    m.set_behavior("s1", InputType::JoystickButton).unwrap();
    let binding = m.input(&key(InputType::JoystickAxis, 1)).unwrap().bindings[0].clone();
    assert_eq!(binding.behavior, "button");
    assert!(binding.connections.is_empty());
    assert_eq!(
        binding.virtual_button,
        default_virtual_button(InputType::JoystickAxis)
    );
    assert_eq!(lane(&m, "curve"), laned(DEFAULT, "s1"));
    m.set_note("s1", "Fire").unwrap();
    assert_eq!(
        m.input(&key(InputType::JoystickAxis, 1)).unwrap().bindings[0].note,
        "Fire"
    );
}

/// 15 S10: a binding's link to the plugin command it came from is plain data: set, saved and
/// cleared as one edit each (the same link again is none), refused for a start that isn't there
/// and while the profile is running. Fails on the old code: there was no `set_plugin_command`.
#[test]
fn set_plugin_command_sets_and_clears_a_start_s_link() {
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "key")])],
        )],
        vec![a_box("key", "map-to-keyboard")],
    );
    let k = key(InputType::JoystickButton, 1);
    let link = |m: &ProfileModel| m.input(&k).unwrap().bindings[0].plugin_command.clone();
    let edits = m.own_edit_count();
    m.set_plugin_command("s1", Some("elite:fire")).unwrap();
    assert_eq!(link(&m).as_deref(), Some("elite:fire"));
    assert!(m.xml_text().contains(r#"plugin-command="elite:fire""#));
    m.set_plugin_command("s1", Some("elite:fire")).unwrap();
    assert_eq!(
        m.own_edit_count(),
        edits + 1,
        "the same link again is no edit"
    );
    m.set_plugin_command("s1", None).unwrap();
    assert_eq!(link(&m), None);
    assert!(!m.xml_text().contains("plugin-command"));
    assert_eq!(
        m.set_plugin_command("gone", Some("elite:fire")),
        Err(refused("There is no box or binding gone."))
    );
    m.set_edit_lock(Some(Box::new(|| true)));
    assert_eq!(
        m.set_plugin_command("s1", Some("elite:fire")),
        Err(Refusal::running())
    );
    assert_eq!(link(&m), None);
}

/// 16 S44; 04 S44; 05 S71: a mode rename reaches the mode test and the lane, in the library and
/// in a copy of a box.
#[test]
fn a_mode_rename_reaches_a_mode_test_and_a_lane() {
    let cond = parse_element(
        r#"<action id="cond" type="condition"><condition><property type="string"><name>condition-type</name><value>current_mode</value></property><modes><mode>Default</mode><mode>Combat</mode></modes></condition></action>"#,
    )
    .unwrap();
    let mut m = model(
        Vec::new(),
        vec![
            cond.clone(),
            in_lane(a_box("parked", "map-to-keyboard"), "Combat", None),
        ],
    );
    m.rename_mode_in_mode_tests("Combat", "Attack");
    let text = actions::et_tostring(m.action("cond").unwrap());
    assert!(
        text.contains("<mode>Default</mode><mode>Attack</mode>"),
        "{text}"
    );
    assert_eq!(
        lane(&m, "parked").map(|l| l.mode),
        Some("Attack".to_owned())
    );
    let mut copy = cond;
    assert!(actions::rename_mode_in_box(&mut copy, "Combat", "Attack"));
    assert!(!actions::rename_mode_in_box(&mut copy, "Combat", "Attack"));
}

/// 16 S44; 04 S46: a deleted mode leaves the mode tests, a test left with no mode is named, and
/// the boxes in its lane go with it.
#[test]
fn a_deleted_mode_leaves_the_tests_and_takes_its_lane() {
    let test = |id: &str, modes: &str| {
        parse_element(&format!(
            r#"<action id="{id}" type="condition"><condition><property type="string"><name>condition-type</name><value>current_mode</value></property><modes>{modes}</modes></condition></action>"#
        ))
        .unwrap()
    };
    let mut m = model(
        vec![input(
            "button",
            1,
            DEFAULT,
            vec![start("s1", "button", &[("k1", "both")])],
        )],
        vec![
            in_lane(test("only", "<mode>Combat</mode>"), DEFAULT, None),
            test("both", "<mode>Default</mode><mode>Combat</mode>"),
            in_lane(
                connected(a_box("parked", "smart-toggle"), "k2", OUT, "after"),
                "Combat",
                None,
            ),
            a_box("after", "map-to-keyboard"),
        ],
    );
    assert_eq!(m.forget_mode_in_mode_tests("Combat"), ["only"]);
    assert_eq!(ids(&m), ["only", "both"]);
    let text = actions::et_tostring(m.action("both").unwrap());
    assert!(
        text.contains("<modes><mode>Default</mode></modes>"),
        "{text}"
    );
}

/// 16 S134; 05 S164: Insert makes the box for what the point passes and connects it last; a kind
/// that doesn't take it is refused before any box is made; a template that can't be made here
/// refuses with its reason.
#[test]
fn add_box_after_makes_the_box_for_the_point_and_leaves_nothing_when_refused() {
    fn curve(ctx: &mut CreateCtx<'_>) -> Option<Element> {
        Some(a_box(&ctx.next_id(), "response-curve"))
    }
    fn vjoy(ctx: &mut CreateCtx<'_>) -> Option<Element> {
        ctx.env.vjoy_first?;
        Some(a_box(&ctx.next_id(), "map-to-vjoy"))
    }
    let mut rules = ActionRules::new();
    rules.register("response-curve", "Response Curve", |_| Vec::new());
    rules.register_template("response-curve", curve);
    rules.register("map-to-vjoy", "Map to vJoy", |_| Vec::new());
    rules.register_template("map-to-vjoy", vjoy);
    let mut m = model(
        vec![input(
            "axis",
            1,
            DEFAULT,
            vec![start("s1", "axis", &[("k1", "first")])],
        )],
        vec![a_box("first", "map-to-keyboard")],
    );
    m.set_rules(Some(Arc::new(rules)));
    let env = CreateEnv::default();
    let library = m.doc.library.clone();
    assert_eq!(
        m.add_box_after("s1", OUT, "tempo", &env),
        Err(refused(
            "Not connected: Tempo takes a button, and X Axis is an axis."
        ))
    );
    assert_eq!(
        m.add_box(
            "map-to-vjoy",
            InputType::JoystickAxis,
            Lane {
                mode: DEFAULT.to_owned(),
                binding: None
            },
            None,
            &env
        ),
        Err(refused("No vJoy device is set up as an output."))
    );
    assert_eq!(m.doc.library, library);
    let (made, connection) = m.add_box_after("s1", OUT, "response-curve", &env).unwrap();
    assert_eq!(
        m.action(&made).and_then(|a| a.attribute("type")),
        Some("response-curve")
    );
    assert_eq!(
        outs(&m, "s1")
            .last()
            .map(|c| (c.0.clone(), c.2.clone(), c.3)),
        Some((connection, made.clone(), 2))
    );
    assert_eq!(m.input_type_of(&made), Some(InputType::JoystickAxis));
    assert_eq!(lane(&m, &made), None);
}

/// 04 S68, 16 S85 (answer 9): a new binding is a start, last among the input's starts, with the
/// virtual button Treat as needs; no Root is made.
#[test]
fn add_start_makes_a_start_last_among_the_input_s_starts() {
    let mut m = model(
        vec![input("axis", 1, DEFAULT, vec![start("s1", "axis", &[])])],
        Vec::new(),
    );
    let k = key(InputType::JoystickAxis, 1);
    let made = m.add_start(&k, InputType::JoystickButton).unwrap();
    assert_eq!(m.starts_of(&k), ["s1".to_owned(), made.clone()]);
    let binding = &m.input(&k).unwrap().bindings[1];
    assert_eq!(binding.behavior, "button");
    assert_eq!(
        binding.virtual_button,
        default_virtual_button(InputType::JoystickAxis)
    );
    assert!(m.doc.library.is_empty());
    let other = key(InputType::JoystickButton, 7);
    let fresh = m.add_start(&other, InputType::JoystickButton).unwrap();
    assert_eq!(m.starts_of(&other), [fresh]);
    assert_eq!(m.points_of(&made), [(OUT.to_owned(), 0)]);
}
