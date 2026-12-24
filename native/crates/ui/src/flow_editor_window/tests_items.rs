// SPDX-License-Identifier: GPL-3.0-only

//! Every item on the chart can be selected and moved, and its place is kept (D-16-MOVE-ANY;
//! 16 S72, S74, S93, S96, S99, S100): a binding's gates and a lane's inherited chip as boxes
//! are, and an item laid out once stays where it was drawn when other items come, go or are
//! connected. Every test fails on the old code: a gate or chip id was "No box is named …", and
//! the automatic layout drew the boxes after an inserted one a row lower.

use std::collections::HashMap;

use gremlin_core::flow::{self, Gate, Place};
use gremlin_core::flow_layout::gate_home;
use gremlin_core::profile_xml::Profile;
use serde_json::json;

use super::tests::{editor, fake, parsed};
use super::FlowEditor;

fn doc(ed: &FlowEditor) -> Profile {
    ed.read(|m| m.document().clone()).unwrap()
}

fn gate_places(ed: &FlowEditor, start: &str) -> flow::GatePlaces {
    doc(ed)
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .find(|b| b.id == start)
        .unwrap()
        .gate_places
}

/// The drawn places of these items, by the chart last made.
fn drawn(ed: &FlowEditor, ids: &[&str]) -> HashMap<String, Place> {
    ed.with_chart(|c| {
        ids.iter()
            .map(|id| ((*id).to_owned(), c.laid.drawn_place(id).unwrap()))
            .collect()
    })
    .unwrap()
}

const AWAY: Place = Place { x: 230, y: 20 };

/// 16 S72, S96, S93: a gate takes a selection, its move is one Undo step that saves its place
/// with its binding (from the control's box), Undo puts it back, and it moves while the profile
/// runs too. The control API names it by its id.
#[test]
fn a_gate_is_selected_and_moved_as_one_step_saved_with_its_binding() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("s1/mode", false), "");
    assert_eq!(ed.selection().boxes, ["s1/mode"]);
    assert_eq!(ed.saved_now("s1/mode"), Some(gate_home(Gate::Mode)));
    assert_eq!(parsed(&ed.box_named("s1/mode")), json!({"box": "s1/mode"}));
    assert_eq!(parsed(&ed.box_named("s9/mode"))["code"], "not_found");
    assert_eq!(ed.move_box("s1/mode", AWAY.x, AWAY.y), "");
    assert_eq!(ed.undo_text(), "Undo Move Mode gate");
    assert_eq!(gate_places(&ed, "s1").mode, Some(AWAY));
    let start = drawn(&ed, &["s1"])["s1"];
    assert_eq!(
        drawn(&ed, &["s1/mode"])["s1/mode"],
        Place {
            x: start.x + AWAY.x,
            y: start.y + AWAY.y
        }
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(gate_places(&ed, "s1").mode, None);
    env.set_running(true);
    assert_eq!(ed.move_box("s1/mode", 420, -10), "", "moves while running (16 S93)");
    assert_eq!(gate_places(&ed, "s1").mode, Some(Place { x: 420, y: -10 }));
}

/// 16 S74, S96: a lane's inherited chip takes a selection and its move is saved with its lane.
#[test]
fn the_inherited_chip_is_selected_and_moved_with_its_lane() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("inherited/Combat", false), "");
    assert_eq!(ed.move_box("inherited/Combat", AWAY.x, AWAY.y), "");
    assert_eq!(ed.undo_text(), "Undo Move inherited chip");
    assert_eq!(doc(&ed).lane_places.get("Combat"), Some(&AWAY));
    assert_eq!(ed.undo(), "");
    assert!(doc(&ed).lane_places.is_empty());
}

/// 16 S100: Tidy Everything puts a moved gate back home as part of its one step; its Undo puts
/// the gate back where it was moved to.
#[test]
fn tidy_everything_puts_gates_home_and_undo_puts_them_back() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("s1/mode", AWAY.x, AWAY.y), "");
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(ed.undo_text(), "Undo Tidy Everything");
    assert_eq!(gate_places(&ed, "s1").mode, None, "home keeps no place");
    assert_eq!(ed.undo(), "");
    assert_eq!(gate_places(&ed, "s1").mode, Some(AWAY));
}

/// 16 S72: a gate can't be deleted: Delete on a selection that holds one deletes the boxes,
/// and the gate and its binding stay, the gate still selected; a gate's own Delete does
/// nothing.
#[test]
fn delete_on_a_selection_with_a_gate_keeps_the_gate() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("k1", false), "");
    assert_eq!(ed.select_box("s1/mode", true), "");
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(ed.undo_text(), "Undo Delete Key A");
    let profile = doc(&ed);
    assert!(profile.action("k1").is_none());
    assert!(profile.inputs.iter().any(|i| i.bindings.iter().any(|b| b.id == "s1")));
    assert_eq!(ed.selection().boxes, ["s1/mode"]);
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(ed.undo_text(), "Undo Delete Key A", "nothing to delete: no step");
    ed.delete_box("s1/mode");
    assert!(doc(&ed)
        .inputs
        .iter()
        .any(|i| i.bindings.iter().any(|b| b.id == "s1")));
}

/// 16 S99 (user, 2026-12-24: "i want to select the auto arrange, not for it to fire on its
/// own."): three boxes with no place are laid out once, when first shown, without marking the
/// profile changed; adding a fourth box (inserted after one of them: it goes just right of it)
/// and then a connection moves none of the three, and the next step keeps their places in the
/// profile.
#[test]
fn adding_a_box_or_a_connection_moves_none_of_the_shown_ones() {
    let env = fake();
    let mut ed = editor(&env);
    let three = ["t1", "k1", "k2"];
    ed.read(|m| m.mark_clean());
    let first = drawn(&ed, &three);
    assert!(
        !ed.read(|m| m.has_unsaved_changes()).unwrap(),
        "laying out marks nothing changed"
    );
    let made = parsed(&ed.add_box(
        "map-to-keyboard",
        -1,
        -1,
        r#"{"box": "t1", "point": "short"}"#,
    ));
    let new = made["box"].as_str().unwrap_or_else(|| panic!("{made}")).to_owned();
    assert_eq!(drawn(&ed, &three), first, "the insert moved a shown box");
    let beside = drawn(&ed, &[&new])[&new];
    assert_eq!(beside.x, first["t1"].x + gremlin_core::flow_layout::COLUMN);
    assert_eq!(ed.connect("s3", "", &new), "");
    assert_eq!(drawn(&ed, &three), first, "the connection moved a shown box");
    let profile = doc(&ed);
    for id in three {
        assert!(
            flow::place_of(profile.action(id).unwrap()).is_some(),
            "{id}'s first place is kept in the profile"
        );
    }
}
