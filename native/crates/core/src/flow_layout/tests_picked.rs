// SPDX-License-Identifier: GPL-3.0-only

//! The Overview with parts unchecked (`Shown::Picked`; 16 S62, S63; the View pass, 2026-12-25,
//! 89 a-99 a): the view of everything less the unchecked devices, controls and modes, with
//! Unbound and each of its mode groups by their own checks. Old code had no `Shown::Picked` (the
//! views were everything, one control or device, and a hover picture), so no view could leave a
//! device, a control or a mode out of the whole map: every test here fails to build on it, and
//! the behaviour each one pins (what an unchecked part leaves out) did not exist.

use std::collections::HashMap;

use super::*;
use crate::flow::FreeControl;
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";
/// `OTHER` and `DEV` as another file may spell them (compared with `normalize_uuid`).
const OTHER_BRACED: &str = "{22222222-2222-4222-8222-222222222222}";
const DEV_URN: &str = "urn:uuid:11111111-1111-4111-8111-111111111111";
const MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;

fn button(device: &str, n: u32, mode: &str, start: &str, to: &str) -> String {
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"{start}-{to}\" to=\"{to}\"/></binding></input>"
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

/// `DEV` button 1 into `a` and `OTHER` button 2 into `theirs` in Default, `DEV` button 3 into
/// `c` in Combat (which runs Default's two as inherited); the unbound ones: `lone` (a Combat lane
/// box), `head` into `tail` (a Default flow with no control), a Wait loop `w1` <-> `w2` with no
/// lane (listed under the first mode, Default); and `OTHER` button 9's free control box in
/// Default.
fn profile() -> Profile {
    let boxes = [
        node("a", "map-to-vjoy", &[], None),
        node("theirs", "map-to-vjoy", &[], None),
        node("c", "map-to-vjoy", &[], None),
        node("lone", "map-to-vjoy", &[], Some("Combat")),
        node("tail", "map-to-vjoy", &[], None),
        node("head", "smart-toggle", &["tail"], Some("Default")),
        node("w1", "wait", &["w2"], None),
        node("w2", "wait", &["w1"], None),
    ];
    let mut profile = read(&format!(
        r#"<profile version="17"><inputs>{}{}{}</inputs><library>{}</library><modes>{MODES}</modes></profile>"#,
        button(DEV, 1, "Default", "s1", "a"),
        button(OTHER, 2, "Default", "s2", "theirs"),
        button(DEV, 3, "Combat", "s3", "c"),
        boxes.concat()
    ))
    .unwrap();
    profile.free_controls.push(FreeControl {
        device_id: OTHER.to_owned(),
        input_type: "button".to_owned(),
        input_id: "9".to_owned(),
        mode: "Default".to_owned(),
        place: Place { x: 700, y: 64 },
        size: SavedSize::default(),
    });
    profile
}

struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    sizes: HashMap<BoxId, SavedSize>,
}

impl Chart {
    fn new() -> Self {
        let profile = profile();
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            sizes: HashMap::new(),
            profile,
        }
    }

    fn input(&self, shown: Shown, unbound: bool) -> LayoutInput<'_> {
        LayoutInput {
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
        }
    }

    fn picked(&self, picked: Picked, unbound: bool) -> Laid {
        lay_out(&self.input(Shown::Picked(picked), unbound))
    }
}

fn ids(laid: &Laid) -> Vec<&str> {
    let mut ids: Vec<&str> = laid.places.keys().map(String::as_str).collect();
    ids.sort_unstable();
    ids
}

fn strings(of: &[&str]) -> Vec<String> {
    of.iter().map(|text| (*text).to_owned()).collect()
}

/// 95 a: nothing unchecked (Unbound checked) draws what the view of everything draws, every item
/// where the view of everything puts it.
#[test]
fn the_overview_with_nothing_unchecked_draws_the_view_of_everything() {
    let chart = Chart::new();
    let everything = lay_out(&chart.input(Shown::Everything, true));
    let picked = chart.picked(Picked::default(), true);
    assert_eq!(picked.places, everything.places);
    assert_eq!(picked.members, everything.members);
    assert_eq!(picked.gates, everything.gates);
    assert_eq!(picked.free, everything.free);
    assert_eq!(picked.modes, everything.modes);
}

/// An unchecked device leaves out its bindings, the boxes they reach, its free control boxes and
/// the inherited chip's names of its bindings; its device id may be spelled another way.
#[test]
fn an_unchecked_device_leaves_its_bindings_boxes_and_free_boxes_out() {
    let chart = Chart::new();
    let laid = chart.picked(
        Picked {
            devices: strings(&[OTHER_BRACED]),
            ..Picked::default()
        },
        true,
    );
    let shown = ids(&laid);
    assert!(!shown.contains(&"s2") && !shown.contains(&"theirs"));
    assert!(shown.contains(&"s1") && shown.contains(&"a") && shown.contains(&"s3"));
    assert!(laid.free.is_empty(), "OTHER's free control box is left out");
    let combat = laid.modes.iter().find(|m| m.mode == "Combat").unwrap();
    let names: Vec<&str> = combat.inherited.iter().map(|s| s.start.as_str()).collect();
    assert_eq!(names, ["s1"]);
}

/// An unchecked control leaves out that control only (its device's other controls stay).
#[test]
fn an_unchecked_control_leaves_only_that_control_out() {
    let chart = Chart::new();
    let laid = chart.picked(
        Picked {
            controls: vec![(DEV_URN.to_owned(), "button 1".to_owned())],
            ..Picked::default()
        },
        false,
    );
    assert_eq!(ids(&laid), ["c", "s2", "s3", "theirs"]);
}

/// 96 a: an unchecked mode is hidden in the Overview: its bindings, the boxes they reach, its
/// unbound items and its inherited chip; the mode keeps its place in the list (members index
/// it) and the other modes draw as before.
#[test]
fn an_unchecked_mode_leaves_its_bindings_unbound_items_and_chip_out() {
    let chart = Chart::new();
    let everything = lay_out(&chart.input(Shown::Everything, true));
    let combat_of = |laid: &Laid| laid.modes.iter().find(|m| m.mode == "Combat").cloned();
    assert!(combat_of(&everything).unwrap().inherited_place.is_some());
    let laid = chart.picked(
        Picked {
            modes: strings(&["Combat"]),
            ..Picked::default()
        },
        true,
    );
    let shown = ids(&laid);
    for gone in ["s3", "c", "lone"] {
        assert!(!shown.contains(&gone), "{gone} is in the unchecked mode");
    }
    for kept in ["s1", "a", "s2", "theirs", "head", "tail", "w1", "w2"] {
        assert_eq!(laid.places.get(kept), everything.places.get(kept), "{kept}");
    }
    assert_eq!(laid.modes.len(), everything.modes.len());
    let combat = combat_of(&laid).unwrap();
    assert!(combat.inherited.is_empty() && combat.inherited_place.is_none());
}

/// A free control box and the unbound boxes are unbound items: with Unbound unchecked the
/// Overview leaves them all out (the bindings stay).
#[test]
fn an_unchecked_unbound_leaves_every_unbound_item_out() {
    let laid = Chart::new().picked(Picked::default(), false);
    assert_eq!(ids(&laid), ["a", "c", "s1", "s2", "s3", "theirs"]);
    assert!(laid.free.is_empty());
}

/// Each mode group of Unbound by its own check: a group of boxes goes by the mode Setup lists it
/// under (its head's lane, else the first mode), a free control box by its own mode.
#[test]
fn an_unchecked_mode_group_of_unbound_leaves_that_modes_unbound_items_out() {
    let chart = Chart::new();
    let no_combat = chart.picked(
        Picked {
            unbound_modes: strings(&["Combat"]),
            ..Picked::default()
        },
        true,
    );
    let shown = ids(&no_combat);
    assert!(!shown.contains(&"lone"));
    for kept in ["head", "tail", "w1", "w2", "s3", "c"] {
        assert!(shown.contains(&kept), "{kept}");
    }
    assert_eq!(no_combat.free.len(), 1);
    let no_default = chart.picked(
        Picked {
            unbound_modes: strings(&["Default"]),
            ..Picked::default()
        },
        true,
    );
    let shown = ids(&no_default);
    for gone in ["head", "tail", "w1", "w2"] {
        assert!(!shown.contains(&gone), "{gone} is listed under Default");
    }
    assert!(shown.contains(&"lone") && shown.contains(&"s1"));
    assert!(no_default.free.is_empty(), "the free box is in Default");
}

/// Tidy Everything in the Overview with parts unchecked lays out the shown items only and starts
/// where they are drawn (the Control branch): an unchecked binding keeps its place.
#[test]
fn tidy_in_the_overview_with_parts_unchecked_leaves_the_hidden_items_alone() {
    let chart = Chart::new();
    let input = chart.input(
        Shown::Picked(Picked {
            devices: strings(&[OTHER]),
            ..Picked::default()
        }),
        true,
    );
    let tidied: Vec<BoxId> = tidy(&input, None).into_iter().map(|(id, _)| id).collect();
    assert!(tidied.iter().any(|id| id == "s1"));
    assert!(!tidied.iter().any(|id| id == "s2" || id == "theirs"));
}
