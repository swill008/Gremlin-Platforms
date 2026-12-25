// SPDX-License-Identifier: GPL-3.0-only

//! What is unbound and what the view of one control draws of it (16 S63; the user, 2026-12-25,
//! 64 a, 69 a): `unbound.rs`'s one definition, and the walk's use of it. Old code: the view of
//! one control drew a box in no binding only when it had a `<lane>` and nothing led into it, and
//! no code listed the unbound items, so these fail on it.

use std::collections::HashMap;

use super::*;
use crate::flow::FreeControl;
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;

fn button(n: u32, start: &str, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .map(|to| format!(r#"<connect id="{start}-{to}" to="{to}"/>"#))
        .collect();
    format!(
        "<input><device-id>{DEV}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>{connects}\
         </binding></input>"
    )
}

/// A box with its connections to the boxes `to` and, when given, its `<lane>`.
fn node(id: &str, kind: &str, to: &[&str], lane: Option<&str>) -> String {
    let connects: String = to
        .iter()
        .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
        .collect();
    let lane = lane
        .map(|mode| format!(r#"<lane mode="{mode}"/>"#))
        .unwrap_or_default();
    format!(r#"<action id="{id}" type="{kind}">{connects}{lane}</action>"#)
}

fn profile(boxes: &[String]) -> Profile {
    let mut profile = read(&format!(
        r#"<profile version="17"><inputs>{}{}</inputs><library>{}</library><modes>{MODES}</modes></profile>"#,
        button(1, "s1", &["a"]),
        button(2, "s2", &["theirs"]),
        boxes.concat()
    ))
    .unwrap();
    profile.free_controls.push(free(OTHER, "9"));
    profile
}

fn free(device: &str, id: &str) -> FreeControl {
    FreeControl {
        device_id: device.to_owned(),
        input_type: "button".to_owned(),
        input_id: id.to_owned(),
        mode: "Default".to_owned(),
        place: Place { x: 700, y: 64 },
        size: crate::flow::SavedSize::default(),
    }
}

/// Button 1 into `a`; button 2 into `theirs`; the unbound ones: `lone` (a Combat lane box),
/// `head` into `tail` (a flow with no control), a Wait loop `w1` <-> `w2` with no way in.
fn boxes() -> Vec<String> {
    vec![
        node("a", "map-to-vjoy", &[], None),
        node("theirs", "map-to-vjoy", &[], None),
        node("lone", "map-to-vjoy", &[], Some("Combat")),
        node("tail", "map-to-vjoy", &[], None),
        node("head", "smart-toggle", &["tail"], Some("Default")),
        node("w1", "wait", &["w2"], None),
        node("w2", "wait", &["w1"], None),
    ]
}

struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    sizes: HashMap<BoxId, crate::flow::SavedSize>,
}

impl Chart {
    fn new() -> Self {
        let profile = profile(&boxes());
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            sizes: HashMap::new(),
            profile,
        }
    }

    fn one_control(&self, unbound: bool) -> Laid {
        let shown = Shown::Control {
            device: DEV.to_owned(),
            control: "button 1".to_owned(),
        };
        lay_out(&LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown,
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &self.heights,
            sizes: &self.sizes,
            central: &[],
            grid: None,
            preset: Preset::LeftToRight,
            unbound,
        })
    }
}

fn ids(laid: &Laid) -> Vec<&str> {
    let mut ids: Vec<&str> = laid.places.keys().map(String::as_str).collect();
    ids.sort_unstable();
    ids
}

/// The definition: no start reaches a box (a lone box, a flow with no control, a loop with no
/// way in), and every free control box is listed by its item id.
#[test]
fn unbound_is_every_box_no_start_reaches_and_every_free_control_box() {
    let chart = Chart::new();
    let found = unbound::unbound(&chart.graph, &chart.profile);
    assert_eq!(found.boxes, ["lone", "tail", "head", "w1", "w2"]);
    assert_eq!(found.free, [format!("free/{OTHER}/button/9/Default")]);
}

/// A flow is one group, its head first (the box nothing leads into); a loop's head is its first
/// box; a lone box is a group of one. Groups follow the order of their first box.
#[test]
fn a_group_is_the_unbound_boxes_joined_to_each_other_head_first() {
    let chart = Chart::new();
    let found = unbound::unbound(&chart.graph, &chart.profile);
    let groups = unbound::groups(&chart.graph, &found);
    assert_eq!(
        groups,
        [vec!["lone"], vec!["head", "tail"], vec!["w1", "w2"]]
    );
}

/// 69 a: with Show Unbound Items off the view of one control draws its own paths only, a box
/// nothing reaches included (the old rule drew a lane box nothing led into).
#[test]
fn the_view_of_one_control_leaves_unbound_boxes_out_when_the_option_is_off() {
    let laid = Chart::new().one_control(false);
    assert_eq!(ids(&laid), ["a", "s1"]);
}

/// 69 a: with it on, every unbound box is drawn too (heads first, each with what it reaches,
/// then a loop with no way in), another control's path is still left out, and a box goes in its
/// lane's mode (the first when it names none).
#[test]
fn the_view_of_one_control_draws_every_unbound_box_when_the_option_is_on() {
    let laid = Chart::new().one_control(true);
    assert_eq!(ids(&laid), ["a", "head", "lone", "s1", "tail", "w1", "w2"]);
    let mode_of = |id: &str| laid.members.get(id).map(|m| m.mode);
    assert_eq!(mode_of("lone"), Some(1), "its lane's mode, Combat");
    assert_eq!(mode_of("head"), Some(0));
    assert_eq!(mode_of("w1"), Some(0), "no lane: the first mode");
    assert!(laid.members["head"].binding.is_none());
    assert!(laid.members["tail"].binding.is_none());
}

/// The drawn boxes of a flow keep the walk's depth: the head, then what it reaches.
#[test]
fn an_unbound_flow_is_drawn_left_to_right_from_its_head() {
    let laid = Chart::new().one_control(true);
    assert!(laid.places["tail"].x > laid.places["head"].x);
    assert_eq!(laid.places["tail"].y, laid.places["head"].y);
}

/// 69 a: Show Unbound Items also keeps the free control boxes of every other control in the
/// view of one control; off, only the control's own.
#[test]
fn the_view_of_one_control_keeps_every_free_control_box_only_with_the_option() {
    let chart = Chart::new();
    assert!(chart
        .one_control(true)
        .free
        .keys()
        .any(|id| id.contains(OTHER)));
    assert!(chart.one_control(false).free.is_empty());
}
