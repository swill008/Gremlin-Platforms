// SPDX-License-Identifier: GPL-3.0-only

//! The pages on the profile's one Undo list (3.5; 16 S88-S91; 05 S35-S37; 09 S26, S131): a page
//! step and an editor step undo in time order from either place, a page step comes back through
//! the page's restore, a Delete is one step, a page's file read again forgets its own steps, and
//! Undo greys while a settings dialog is open or the profile runs. Every test here fails on
//! today's code: the page kept its own Undo list (no `step_place`, `push_page_step`,
//! `set_page_restore`, `undo_state`, `edit_step`), and the rows had no `paths` or `hover`.

use std::cell::RefCell;
use std::rc::Rc;

use gremlin_core::profile_model::{StepKind, StepPlace};
use serde_json::json;

use super::*;
use crate::binding_pages::testkit::Log;

fn page() -> ControlLayout<FakePage> {
    let setup = golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(FakePage::new(&setup, log));
    m.rebuild();
    m
}

/// The editor's own step: a connection made in the Binding Flow Editor on the same profile.
fn editor_connects(m: &mut ControlLayout<FakePage>) {
    let key = InputKey {
        device: m.page.guid.clone(),
        kind: InputType::JoystickButton,
        id: 2,
        mode: "Default".into(),
    };
    m.page
        .edit_step(
            StepPlace::FlowEditor,
            StepKind::Wiring,
            "Add connection Tempo (short) \u{2192} Smart Toggle",
            None,
            &mut |edits| {
                edits.remove_starts(&key)?;
                Ok(())
            },
        )
        .unwrap();
}

fn starts_of(m: &ControlLayout<FakePage>, id: i64) -> usize {
    let key = InputKey {
        device: m.page.guid.clone(),
        kind: InputType::JoystickButton,
        id,
        mode: "Default".into(),
    };
    m.page.start_count(&key)
}

/// 16 S88, S89: a page rename and then an editor connection; Ctrl+Z on the page takes the
/// editor's step first (its label says where it was made), then the rename.
#[test]
fn a_page_rename_and_an_editor_connection_undo_in_time_order() {
    let mut m = page();
    m.set_user_name("parent:button:3", "Gear").unwrap();
    editor_connects(&mut m);
    assert_eq!(starts_of(&m, 2), 0);
    assert_eq!(
        m.undo_tip(),
        "Undo Add connection Tempo (short) \u{2192} Smart Toggle (Binding Flow Editor)"
    );
    m.undo().unwrap();
    assert_eq!(starts_of(&m, 2), 2, "the editor's step went first");
    assert_eq!(m.item_for("parent:button:3").unwrap().second_name, "Gear");
    assert_eq!(m.undo_tip(), "Undo Rename Button 3");
    m.undo().unwrap();
    assert_eq!(m.item_for("parent:button:3").unwrap().second_name, "");
    // The editor shows the page's step with where it was made.
    let shown = m.page.undo_state(StepPlace::FlowEditor);
    assert_eq!(
        shown.redo_label.as_deref(),
        Some("Rename Button 3 (Device Bindings)")
    );
}

/// B1: a page step undone from the editor goes into the place's saved layout (here the fake
/// backend's own store) and sends the redraw notice; the loaded page's rows follow on the
/// notice's redraw.
#[test]
fn rename_step_restores_through_the_page_restore() {
    let mut m = page();
    let woken = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = woken.clone();
    m.page.redraw.listen(std::sync::Arc::new(move || {
        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    m.set_user_name("parent:button:3", "Gear").unwrap();
    let user_name = |m: &ControlLayout<FakePage>| {
        m.rows()
            .iter()
            .find(|r| r.key == "parent:button:3")
            .unwrap()
            .user_name
            .clone()
    };
    assert_eq!(user_name(&m), "Gear");
    // The editor's Ctrl+Z: the place's backend puts the layout back and sends the notice.
    m.page.undo().unwrap();
    assert_eq!(
        woken.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the page was told"
    );
    assert_eq!(user_name(&m), "Gear", "the rows wait for the redraw");
    m.redraw_saved().unwrap();
    assert_eq!(user_name(&m), "", "the rows were rebuilt");
}

/// 09 S26, 16 S88: deleting a row with bindings is ONE step, its layout and its profile part,
/// undone together from either place.
#[test]
fn a_combined_delete_is_one_step_from_either_place() {
    for from_editor in [false, true] {
        let mut m = page();
        let before = m.page.undo.pushed;
        m.delete_parents(&["parent:button:2".into()]).unwrap();
        assert_eq!(m.page.undo.pushed, before + 1, "one step");
        assert!(m.item_for("parent:button:2").is_none());
        assert_eq!(starts_of(&m, 2), 0);
        if from_editor {
            assert_eq!(
                m.page
                    .undo_state(StepPlace::FlowEditor)
                    .undo_label
                    .as_deref(),
                Some("Delete Button 2 (Device Bindings)")
            );
            m.page.undo().unwrap();
            m.redraw_saved().unwrap();
        } else {
            m.undo().unwrap();
        }
        assert!(m.item_for("parent:button:2").is_some(), "the row came back");
        assert_eq!(
            starts_of(&m, 2),
            2,
            "its bindings came back in the same Undo"
        );
        assert!(!m.can_undo());
    }
}

/// 06 S83, 09 S131: a page's file read again forgets its own steps; the profile's stay.
#[test]
fn discard_and_file_read_again_forget_the_pages_steps() {
    let mut m = page();
    editor_connects(&mut m);
    m.add_group("New").unwrap();
    assert_eq!(m.undo_tip(), "Undo New Group New");
    m.on_reloaded();
    assert_eq!(
        m.undo_tip(),
        "Undo Add connection Tempo (short) \u{2192} Smart Toggle (Binding Flow Editor)",
        "the page's step went, the editor's stayed"
    );
}

/// 05 S36, 16 S84, 04 S49: Undo greys while a settings dialog is open and while the profile is
/// running, unless the newest step passes the lock.
#[test]
fn undo_greys_while_a_settings_dialog_is_open_and_while_running() {
    let mut m = page();
    m.add_group("New").unwrap();
    assert!(m.can_undo());
    m.page.undo.settings_open = true;
    assert!(!m.can_undo(), "a settings dialog is open");
    m.undo().unwrap();
    assert!(m.page.groups.contains(&"New".to_owned()), "Undo waited");
    m.page.undo.settings_open = false;
    m.page.state.locked = true;
    assert!(!m.can_undo(), "the profile is running");
    // A step that passes the lock (an OSC feedback row's) undoes while running.
    m.apply_passing_lock("Turn Feedback On", |e| {
        e.page.groups.push("Feedback".into());
        Ok(())
    })
    .unwrap();
    assert!(m.can_undo());
    m.undo().unwrap();
    assert!(!m.page.groups.contains(&"Feedback".to_owned()));
}

/// 16 S120: the row's small paths follow every change, Undo included.
#[test]
fn the_paths_role_follows_an_undo() {
    crate::binding_pages::testkit::ensure_registry();
    let mut m = page();
    let row = |m: &ControlLayout<FakePage>| {
        m.rows()
            .iter()
            .find(|r| r.key == "parent:button:3")
            .unwrap()
            .clone()
    };
    assert_eq!(row(&m).paths["paths"], json!([]));
    let at = m
        .rows()
        .iter()
        .position(|r| r.key == "parent:button:3")
        .unwrap();
    assert_eq!(m.insert_item(at, "tempo"), "");
    assert_eq!(row(&m).paths["paths"].as_array().unwrap().len(), 1);
    assert_eq!(row(&m).hover["bindings"].as_array().unwrap().len(), 1);
    m.undo().unwrap();
    assert_eq!(row(&m).paths["paths"], json!([]));
    assert_eq!(row(&m).hover, json!({"bindings": []}));
}

/// 16 S124, 15 PLG-PANE-CHECK: the pages hold no action pane and no action rows.
#[test]
fn no_pane_in_the_pages() {
    for (file, text) in [
        ("qt_base.rs", include_str!("../../qt_base.rs")),
        ("control_layout.rs", include_str!("../../control_layout.rs")),
        ("rows_build.rs", include_str!("../rows_build.rs")),
    ] {
        for word in ["BeginPane", "mod pane;", "any_pane_has_edits", "\"child\""] {
            assert!(!text.contains(word), "{file} still holds {word}");
        }
    }
    let m = page();
    assert!(m.rows().iter().all(|r| r.row_kind != "child"));
}

/// A Delete's profile part is worked out by the page's hook before the step and played inside
/// it: the control's inputs in every mode go (09 S26).
#[test]
fn a_delete_plays_the_hooks_edits_inside_the_step() {
    let mut m = page();
    let log = m.page.log.clone();
    log.borrow_mut().clear();
    m.delete_parents(&["parent:button:1".into()]).unwrap();
    let lines: Vec<String> = log.borrow().clone();
    let dropped = lines.iter().position(|l| l == "profile.drop_inputs(2)");
    assert!(dropped.is_some(), "both modes' inputs dropped: {lines:?}");
    assert!(m
        .page
        .inputs
        .iter()
        .all(|i| i.id != 1 || i.kind != InputType::JoystickButton));
}
