// SPDX-License-Identifier: GPL-3.0-only

//! The person's central boxes on the one Undo list (16 S70, S88, S96; the user, 2026-12-24:
//! "Right-clicking a Mode or Claim gate offers Make a Central Box ... Right-clicking the central
//! box offers Split into Gates, which puts them back. Your choice is saved with the profile's
//! layout"): each of Make, Split and a move is one step, Undo and Redo play it, it runs while the
//! profile runs (layout only, 04 S49), and a mode rename takes the box's lane along. Old code:
//! `join_gate`, `split_gate` and `move_joined` don't exist, so these fail to build on it.

use super::*;
use crate::flow_layout::GateKind;

fn joined_ids(m: &ProfileModel) -> Vec<String> {
    m.joined_gates().into_iter().map(|j| j.id).collect()
}

fn model() -> ProfileModel {
    let mut m = ProfileModel::new();
    let mut next = 0;
    m.set_id_source(move || {
        next += 1;
        format!("j{next}")
    });
    m
}

#[test]
fn make_split_and_move_are_one_step_each_and_undo_plays_them() {
    let mut m = model();
    let at = Place { x: 200, y: -14 };
    let id = m
        .record_step(
            StepPlace::FlowEditor,
            StepKind::Move,
            "Make a Central Box",
            |m| m.join_gate("Default", GateKind::Mode, None, at),
        )
        .unwrap();
    assert_eq!(id, "j1");
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Make a Central Box")
    );
    let moved = Place { x: 260, y: 30 };
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Move,
        "Move Central Box",
        |m| m.move_joined("j1", moved),
    )
    .unwrap();
    assert_eq!(m.joined_gates()[0].place, Some(moved));
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Move,
        "Split into Gates",
        |m| m.split_gate("j1"),
    )
    .unwrap();
    assert!(m.joined_gates().is_empty());
    assert_eq!(m.doc.flow_layout, None);

    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.joined_gates()[0].place, Some(moved));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.joined_gates()[0].place, Some(at));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.joined_gates().is_empty());
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(joined_ids(&m), ["j1"]);
}

#[test]
fn a_central_box_is_made_and_moved_while_the_profile_runs() {
    let mut m = model();
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Move,
        "Make a Central Box",
        |m| {
            m.join_gate(
                "Default",
                GateKind::Claim,
                Some(STICK),
                Place { x: 1, y: 2 },
            )
        },
    )
    .unwrap();
    assert_eq!(m.joined_gates()[0].device.as_deref(), Some(STICK));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.joined_gates().is_empty());
}

#[test]
fn a_gate_is_joined_once_and_only_a_mode_or_claim_gate() {
    let mut m = model();
    let at = Place { x: 0, y: 0 };
    m.join_gate("Default", GateKind::Mode, None, at).unwrap();
    assert_eq!(
        m.join_gate("Default", GateKind::Mode, None, at),
        Err(Refusal(
            "These paths already pass one central box.".to_owned()
        ))
    );
    assert!(m.join_gate("Default", GateKind::Pause, None, at).is_err());
    assert!(m.join_gate("Default", GateKind::Claim, None, at).is_err());
    assert!(m.join_gate("Gone", GateKind::Mode, None, at).is_err());
    assert!(m.split_gate("nope").is_err());
    assert!(m.move_joined("nope", at).is_err());
    assert_eq!(joined_ids(&m), ["j1"]);
}

#[test]
fn a_mode_rename_takes_its_central_boxes_along_and_its_undo_still_plays() {
    let mut m = model();
    m.add_mode("Combat").unwrap();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Move,
        "Make a Central Box",
        |m| m.join_gate("Combat", GateKind::Mode, None, Place { x: 0, y: 0 }),
    )
    .unwrap();
    m.rename_mode("Combat", "Fight").unwrap();
    assert_eq!(m.joined_gates()[0].mode, "Fight");
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.joined_gates().is_empty());
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.joined_gates()[0].mode, "Fight");
}

/// 16 S72 (question 37 a: "a move of the selection moves it"): `move_boxes` takes a central box
/// by its item id `central/<id>` with the other items, as one step, while the profile runs
/// (layout only), and Undo puts both back; an id no central box has changes nothing. Fails on
/// a7e14ab94: `central/j1` was a box's id there, so the box moved and the central box stayed.
#[test]
fn a_central_box_moves_with_the_selection_in_one_step() {
    let mut m = model();
    add(&mut m, a_box("k1"));
    let at = Place { x: 200, y: -14 };
    m.join_gate("Default", GateKind::Mode, None, at).unwrap();
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    let (box_to, central_to) = (Place { x: 40, y: 60 }, Place { x: 240, y: 26 });
    let central = crate::flow::central_id("j1");
    m.record_step(StepPlace::FlowEditor, StepKind::Move, "Move 2 boxes", |m| {
        m.move_boxes(&[("k1", box_to), (central.as_str(), central_to)])
    })
    .unwrap();
    assert_eq!(m.joined_gates()[0].place, Some(central_to));
    assert_eq!(crate::flow::place_of(&m.doc.library[0]), Some(box_to));
    assert_eq!(m.binding_undo_label().as_deref(), Some("Move 2 boxes"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.joined_gates()[0].place, Some(at));
    assert_eq!(crate::flow::place_of(&m.doc.library[0]), None);
    let edits = m.edits;
    m.move_boxes(&[("central/nope", central_to)]).unwrap();
    assert_eq!(m.edits, edits);
    assert_eq!(m.joined_gates()[0].place, Some(at));
}
