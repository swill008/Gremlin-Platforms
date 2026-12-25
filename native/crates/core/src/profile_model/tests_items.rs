// SPDX-License-Identifier: GPL-3.0-only

//! The places of the chart's items that are not boxes (D-16-MOVE-ANY; 16 S72, S74, S96, S97):
//! a start's gates and a mode lane's inherited chip. A move of either is one Undo step that
//! marks the profile changed, its place is saved with its binding or its lane, it follows a mode
//! rename and goes and comes back with a mode delete, and History and `profile.diff` skip it.
//! Every test fails on the old code: `move_boxes` ignored a `<start>/mode` or `inherited/<mode>`
//! id, so nothing moved, no step was made and the saved text did not change.

use super::*;
use crate::flow::{GatePlaces, Place};

/// Button 1 (Default) → Smart Toggle; Combat inherits from Default.
const PROFILE: &str = r#"<profile version="17"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><inputs><input>
<device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>
<mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="b1"/></binding></input></inputs>
<settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
<library><action id="b1" type="smart-toggle"/></library>
<modes><mode>Default</mode><mode parent="Default">Combat</mode></modes></profile>"#;

fn model() -> ProfileModel {
    let mut model = ProfileModel::load(PROFILE, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    model
}

fn gates(model: &ProfileModel) -> GatePlaces {
    model.document().inputs[0].bindings[0].gate_places
}

fn moved(model: &mut ProfileModel, label: &str, places: &[(&str, Place)]) {
    model
        .record_step(StepPlace::FlowEditor, StepKind::Move, label, |m| {
            m.move_boxes(places)
        })
        .unwrap();
}

const AWAY: Place = Place { x: 230, y: 20 };

/// 16 S96: a gate's move is one Undo step that marks the profile changed and saves the place
/// with its binding; Undo puts it back; a gate moved back home keeps no place.
#[test]
fn a_gate_move_is_one_undo_step_saved_with_its_binding() {
    let mut m = model();
    assert!(!m.has_unsaved_changes());
    moved(&mut m, "Move Mode gate", &[("s1/mode", AWAY)]);
    assert_eq!(gates(&m).mode, Some(AWAY));
    assert_eq!(gates(&m).claim, None);
    assert_eq!(m.binding_undo_label().as_deref(), Some("Move Mode gate"));
    assert!(m.has_unsaved_changes(), "a move marks the profile changed");
    assert!(m
        .xml_text()
        .contains(r#"<place gate="mode" x="230" y="20"/>"#));
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(gates(&m), GatePlaces::default());
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(gates(&m).mode, Some(AWAY));
    let box_w = crate::flow_layout::BOX.w;
    let home = crate::flow_layout::gate_home(crate::flow::Gate::Mode, box_w, box_w);
    moved(&mut m, "Move Mode gate", &[("s1/mode", home)]);
    assert_eq!(gates(&m).mode, None, "at home it keeps no place");
}

/// 16 S74, S96: the inherited chip's move is one Undo step saved with its lane; a mode rename
/// carries it; a mode delete takes it and putting the mode back brings it back.
#[test]
fn a_chip_move_is_saved_with_its_lane_and_follows_the_mode() {
    let mut m = model();
    moved(&mut m, "Move inherited chip", &[("inherited/Combat", AWAY)]);
    assert_eq!(m.document().lane_places.get("Combat"), Some(&AWAY));
    assert!(m
        .xml_text()
        .contains(r#"<place mode="Combat" x="230" y="20"/>"#));
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert!(m.document().lane_places.is_empty());
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    m.rename_mode("Combat", "Fight").unwrap();
    assert_eq!(m.document().lane_places.get("Fight"), Some(&AWAY));
    assert_eq!(m.document().lane_places.get("Combat"), None);
    // Undo of the move still finds it under the new name.
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert!(m.document().lane_places.is_empty());
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    let memo = m.delete_mode("Fight").unwrap();
    assert!(m.document().lane_places.is_empty());
    m.restore_mode(&memo).unwrap();
    assert_eq!(m.document().lane_places.get("Fight"), Some(&AWAY));
}

/// 16 S97, S98: a save in which only a gate's or a chip's place changed records nothing in
/// History, and `profile.diff` names no difference.
#[test]
fn history_and_diff_skip_a_gate_or_chip_move() {
    let mut m = model();
    let before = m.xml_text();
    moved(
        &mut m,
        "Move 2 boxes",
        &[("s1/claim", AWAY), ("inherited/Combat", AWAY)],
    );
    let after = m.xml_text();
    assert_ne!(before, after);
    assert!(crate::history_profile::only_places_changed(
        Some(&before),
        &after
    ));
    let diff = crate::profile_diff::diff_texts(&before, &after).unwrap();
    assert!(
        diff.differences_json().is_empty(),
        "{:?}",
        diff.differences_json()
    );
}

fn button_3(mode: &str) -> InputKey {
    InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        crate::event::InputType::JoystickButton,
        3,
        mode,
    )
}

/// 16 S63, S97 (D-16-FREE-CONTROL): a control put on the chart with no binding is a free
/// control box: one Undo step, saved as a layout entry with no binding, and History and
/// `profile.diff` record nothing for it; it follows a mode rename and goes and comes back with
/// a mode delete. Fails on the old code: there was no free control box.
#[test]
fn a_free_control_box_is_one_step_saved_with_no_binding() {
    let mut m = model();
    let before = m.xml_text();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Place Button 3",
        |m| m.place_free_control(&button_3("Default"), AWAY),
    )
    .unwrap();
    assert_eq!(m.binding_undo_label().as_deref(), Some("Place Button 3"));
    assert_eq!(
        m.free_control_of(&button_3("Default")).map(|f| f.place),
        Some(AWAY)
    );
    assert!(m.starts_of(&button_3("Default")).is_empty(), "no binding");
    let after = m.xml_text();
    assert!(crate::history_profile::only_places_changed(
        Some(&before),
        &after
    ));
    let back = ProfileModel::load(&after, None, &LoadContext::default()).unwrap();
    assert_eq!(back.document().free_controls, m.document().free_controls);
    assert_eq!(back.document().inputs, m.document().inputs);
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert!(m.document().free_controls.is_empty());
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    m.rename_mode("Default", "Ground").unwrap();
    assert!(m.free_control_of(&button_3("Ground")).is_some());
    // A binding of that control replaces its free box.
    m.add_start(&button_3("Ground"), crate::event::InputType::JoystickButton)
        .unwrap();
    assert!(m.document().free_controls.is_empty());
}
