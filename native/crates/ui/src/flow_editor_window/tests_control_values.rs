// SPDX-License-Identifier: GPL-3.0-only

//! The control box's values edited on the chart (16 S85, 05 S46; contract 3.11, 5.4's control
//! rows), over the real path of [`super::tests_values`]' env. Every test fails on the code
//! before EDIT-RULES: there was no `control_values` and no `value_set`.

use gremlin_core::event::InputType;
use serde_json::json;

use super::tests_values::{editor, env, shown};
use super::ControlEdits;

/// 3.11: a Note changed on the box is one step "Edit <control>: Note"; Undo puts the old Note
/// back.
#[test]
fn a_note_change_is_one_step() {
    let env = env();
    env.with(|m| m.set_note("s3", "old")).expect("a note");
    let mut ed = editor(&env);
    assert_eq!(ed.value_set("s3", "note", &json!("gear"), false), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit Button 3: Note"));
    assert_eq!(shown(&mut ed, "s3", "note"), "gear");
    assert_eq!(ed.undo(), "");
    assert_eq!(shown(&mut ed, "s3", "note"), "old");
}

/// 05 S46, S85: a Treat as change on a start with connections is refused with the question's
/// own text until it is confirmed; then one step removes the connections and keeps the boxes;
/// Undo puts them back.
#[test]
fn treat_as_with_connections_needs_confirm() {
    let env = env();
    let mut ed = editor(&env);
    let connections = |env: &super::tests_values::Env| {
        env.with(|m| {
            gremlin_core::flow::FlowGraph::of(m.document())
                .outs("s6")
                .len()
        })
    };
    assert_eq!(connections(&env), 2);
    assert_eq!(
        ed.value_set("s6", "treat_as", &json!("button"), false),
        "Changing how this input is treated removes the 2 connections it has now."
    );
    assert_eq!(env.undo_label(), None);
    assert_eq!(connections(&env), 2);

    assert_eq!(ed.value_set("s6", "treat_as", &json!("button"), true), "");
    assert_eq!(connections(&env), 0);
    assert_eq!(
        env.with(|m| m.input_type_of("s6")),
        Some(InputType::JoystickButton)
    );
    assert!(
        env.with(|m| m.document().action("vj2").is_some() && m.document().action("vj3").is_some())
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(connections(&env), 2);
}

/// 3.10 p, 16 S84: with the control box's own window open its values are not edited in place
/// (the window comes to the front); another box's value still edits.
#[test]
fn its_own_window_open_refuses_in_place() {
    let env = env();
    let mut ed = editor(&env);
    assert!(!ed.edit_box("s3").is_empty());
    ed.take_out();
    assert_eq!(
        ed.value_set("s3", "note", &json!("gear"), false),
        "The control's settings are open."
    );
    assert!(ed
        .take_out()
        .iter()
        .any(|o| matches!(o, super::Out::OpenSettings(_))));
    assert_eq!(ed.value_set("osc1", "address", &json!("/z"), false), "");
    assert!(
        ed.settings_open(),
        "Undo still waits for the open window (16 S84)"
    );
}

/// 3.11 step 3: the window's OK and the in-place change write through one `write_control`,
/// so the same edit gives the same profile.
#[test]
fn the_window_and_the_box_write_alike() {
    let by_window = env();
    let mut ed = editor(&by_window);
    assert!(!ed.edit_box("s3").is_empty());
    let edits = ControlEdits {
        note: Some("gear".to_owned()),
        ..ControlEdits::default()
    };
    assert_eq!(ed.box_ok_control(edits), "");

    let in_place = env();
    let mut ed = editor(&in_place);
    assert_eq!(ed.value_set("s3", "note", &json!("gear"), false), "");
    assert_eq!(by_window.port.xml(), in_place.port.xml());
}

/// S3: a typed Activate between value reaches `control_write` as the number EDIT-VALUES' own
/// `control_check` reads from the text; a word is refused with its sentence and changes nothing.
/// Fails on the old code: the text went into `control_write` as a string, which reads no number.
#[test]
fn a_typed_activate_between_is_read_by_the_values_owner() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.value_set("s6", "treat_as", &json!("button"), true), "");
    let steps = env.undo_label();
    assert_ne!(
        ed.value_set("s6", "between_low", &json!("not a number"), false),
        ""
    );
    assert_eq!(env.undo_label(), steps, "a refusal makes no step");
    assert_eq!(ed.value_set("s6", "between_low", &json!("0.25"), false), "");
    assert_ne!(env.undo_label(), steps, "the typed text made its step");
}
