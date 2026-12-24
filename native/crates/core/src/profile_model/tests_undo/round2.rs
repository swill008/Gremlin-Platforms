// SPDX-License-Identifier: GPL-3.0-only

//! Job 61, the wave 0 fixes, round 2: a mode delete keeps a playable step, the loose-connection check, a rollback's object generation, the side tables a step carries, "Undone:" after a failed Redo.

use super::*;

// ---- job 61: the wave 0 fixes, round 2 (each test fails on bf/stage1 with W2-CORE) ----------

/// 04 S46; U2-4 (job 61 item 2): deleting a mode keeps a step while every box it changes is
/// still there, and drops only its parts for the deleted mode. The box x is reached from a
/// Default start and a Combat start, so the delete of Combat keeps it; the step that edited x and
/// renamed the Combat input stays, and Undo and Redo play its part on x. Fails on the old code:
/// the step named Combat and was dropped.
#[test]
fn a_step_on_a_box_two_modes_reach_survives_deleting_one_mode() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.doc.library.push(a_box("x"));
    let one = Input {
        bindings: vec![a_start("s1", &["x"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["x"])],
        ..an_input(2, "Combat", "two")
    };
    m.group_mut(STICK).extend([one, two]);
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit x", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        m.group_mut(STICK)[1].action_name = "fire".to_owned();
        Ok(())
    })
    .unwrap();
    m.delete_mode("Combat").unwrap();
    assert!(
        m.doc.action("x").is_some(),
        "04 S46: the Default start reaches x"
    );
    assert_eq!(m.binding_undo_label().as_deref(), Some("Edit x"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.doc.action("x").unwrap().attribute("gain"), None);
    assert_eq!(m.inputs().count(), 1, "the Combat input is not put back");
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.doc.action("x").unwrap().attribute("gain"), Some("2"));
}

/// U-8 (U2-2, U2-6; job 61 item 3): Undo refuses only for a connection the play adds to a box
/// that isn't there, not for one the box already holds. Fails on the old code: a's own `a -> z`
/// (z missing) refused the step and dropped it.
#[test]
fn undo_plays_for_a_box_that_already_holds_a_connection_to_a_missing_box() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    add_connection(&mut m.doc.library[0], "az", OUT, "z", None);
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit a", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        Ok(())
    })
    .unwrap();
    assert_eq!(m.binding_undo(), MODEL);
    let a = m.doc.action("a").unwrap();
    assert_eq!(a.attribute("gain"), None);
    let to: Vec<String> = connections_of(a).into_iter().map(|c| c.to).collect();
    assert_eq!(to, ["z"], "the connection it held stays as it is");
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.doc.action("a").unwrap().attribute("gain"), Some("2"));
}

/// U2-1 (job 61 item 4): a refused edit never happened, so a box its rollback puts back gets back
/// the object generation it had, whether the edit deleted it or replaced it by another object.
/// Fails on the old code: the box put back where none was became a new object.
#[test]
fn a_rolled_back_edit_gives_its_boxes_back_their_object_generation() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    m.new_object("a");
    let had = m.object_generation("a");
    let refusal = Refusal("Not connected.".to_owned());
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete a", |m| {
        m.delete_action("a");
        Err::<(), _>(refusal.clone())
    });
    assert_eq!(answer, Err(refusal.clone()));
    assert!(m.doc.action("a").is_some());
    assert_eq!(m.object_generation("a"), had, "a delete rolled back");
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Replace a", |m| {
        m.doc.library[0].set_attribute("type", "tempo");
        m.new_object("a");
        Err::<(), _>(refusal.clone())
    });
    assert_eq!(answer, Err(refusal));
    assert_eq!(
        m.doc.action("a").unwrap().attribute("type"),
        Some("response-curve")
    );
    assert_eq!(m.object_generation("a"), had, "a replacement rolled back");
}

/// U-12 (U2-12; job 61 item 6): a step carries what the model keeps beside the library for each
/// box it changes: the input type a box was made with comes and goes with the box on Undo and
/// Redo, and a refused edit leaves none behind. Fails on the old code: the copy's type stayed
/// after Undo and after the rollback.
#[test]
fn a_step_carries_the_input_type_a_box_was_made_with() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    m.made_types.insert("a".to_owned(), InputType::JoystickAxis);
    let copy = m
        .record_step(
            StepPlace::FlowEditor,
            StepKind::Wiring,
            "Duplicate a",
            |m| m.duplicate_box("a"),
        )
        .unwrap();
    assert_eq!(m.behavior_of(&copy), Some(InputType::JoystickAxis));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action(&copy).is_none());
    assert_eq!(
        m.behavior_of(&copy),
        None,
        "Undo takes the copy's type with it"
    );
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.behavior_of(&copy), Some(InputType::JoystickAxis));
    let refusal = Refusal("Not connected.".to_owned());
    let mut made = String::new();
    let answer = m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Duplicate a",
        |m| {
            made = m.duplicate_box("a")?;
            Err::<(), _>(refusal.clone())
        },
    );
    assert_eq!(answer, Err(refusal));
    assert!(m.doc.action(&made).is_none());
    assert_eq!(
        m.behavior_of(&made),
        None,
        "the refused copy leaves no type"
    );
}

/// U-25 (U2-7; job 61 item 6), with 05 S39: a Redo that can't be played stays, so the step undone
/// last is still the Redo top and "Undone: …" still names it, no other step; once what blocks it
/// goes, it plays. (Before 05 S39 was followed the step was dropped, and "Undone:" had to be
/// cleared: that clearing stays for a dropped step, a page part whose page has no restore.)
/// Fails on the old code: the refused Redo step was dropped and the Redo top was "Add c".
#[test]
fn after_a_failed_redo_undone_names_no_other_step() {
    let mut m = ProfileModel::new();
    for id in ["a", "b", "c"] {
        add(&mut m, a_box(id));
    }
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.last_change().as_deref(), Some("Undone: Add b"));
    // Outside the list: a box b again, so "Add b" can't be played.
    m.doc.library.push(a_box("b"));
    assert_eq!(m.binding_redo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    assert_eq!(m.binding_redo_label().as_deref(), Some("Add b"), "it stays");
    assert_eq!(m.last_change().as_deref(), Some("Undone: Add b"));
    m.doc.library.retain(|b| b.attribute("id") != Some("b"));
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.binding_redo_label().as_deref(), Some("Add c"));
}
