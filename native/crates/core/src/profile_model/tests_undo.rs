// SPDX-License-Identifier: GPL-3.0-only

//! The one Undo list (16 S84, S88-S91, S93, S96; 04 S48, S49, S103; 05 S35-S37, S40; 06 S83):
//! the Binding Flow Editor's and the binding pages' steps in one list, the lock's place pass, the
//! settings dialog's wait and the mode rules. The edits are made on the model's own lists inside
//! `record_step`, so the tests hold whichever operations the editor runs through it. Every test
//! fails on the old code: the profile had no Undo list of its own (`record_step`, `binding_undo`,
//! `push_page_step` and `Refusal` didn't exist).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::refusal::{Refusal, PROFILE_RUNNING};
use super::undo_list::{
    PageRestore, StepKind, StepPlace, UndoOutcome, BINDING_UNDO_STEPS, CANT_PUT_BACK,
};
use super::*;
use crate::flow::xml::{lane_of, place_of, set_lane, set_place};
use crate::flow::{Lane, Place};
use crate::sync::lock;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const MODEL: std::result::Result<Option<UndoOutcome>, Refusal> = Ok(Some(UndoOutcome::Model));

/// A box of the library.
fn a_box(id: &str) -> Element {
    let mut b = Element::new("action");
    b.set_attribute("id", id);
    b.set_attribute("type", "response-curve");
    b
}

/// A box no connection reaches, in `mode`'s lane.
fn in_lane(id: &str, mode: &str) -> Element {
    let mut b = a_box(id);
    let lane = Lane {
        mode: mode.to_owned(),
        binding: None,
    };
    set_lane(&mut b, Some(lane));
    b
}

/// The stick's button `n` in `mode`, named `name`.
fn an_input(n: i64, mode: &str, name: &str) -> Input {
    Input {
        device_id: STICK.to_owned(),
        input_type: "button".to_owned(),
        mode: mode.to_owned(),
        input_id: n.to_string(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: name.to_owned(),
    }
}

fn key(n: i64, mode: &str) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, mode)
}

/// Adds a box as one step of the editor, named "Add <id>".
fn add(m: &mut ProfileModel, b: Element) {
    let label = format!("Add {}", b.attribute("id").unwrap_or_default());
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, &label, |m| {
        m.doc.library.push(b);
        Ok(())
    })
    .unwrap();
}

fn ids(m: &ProfileModel) -> Vec<&str> {
    m.doc
        .library
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect()
}

/// The lists a step changes: the inputs per device and the library.
fn lists(m: &ProfileModel) -> (Vec<(String, Vec<Input>)>, Vec<Element>) {
    (m.groups.clone(), m.doc.library.clone())
}

/// The edit lock, turned on while a Run would go.
fn lock_of(m: &mut ProfileModel) -> Arc<AtomicBool> {
    let running = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    running
}

/// A page's restore that keeps what it is given.
fn restore_into(seen: &Arc<Mutex<Vec<Value>>>) -> PageRestore {
    let seen = Arc::clone(seen);
    Box::new(move |state: &Value| lock(&seen).push(state.clone()))
}

fn page(place: StepPlace) -> std::result::Result<Option<UndoOutcome>, Refusal> {
    Ok(Some(UndoOutcome::Page { place }))
}

#[test]
fn a_refusal_reads_as_its_sentence() {
    assert_eq!(Refusal::running().to_string(), "The profile is running.");
    assert_eq!(Refusal::running(), Refusal(PROFILE_RUNNING.to_owned()));
}

#[test]
fn each_place_has_its_window_s_name() {
    let places = [
        StepPlace::FlowEditor,
        StepPlace::DeviceBindings,
        StepPlace::Keyboard,
        StepPlace::LogicalDevice,
        StepPlace::Osc,
    ];
    assert_eq!(
        places.map(StepPlace::words),
        [
            "Binding Flow Editor",
            "Device Bindings",
            "Keyboard",
            "Logical Device",
            "OSC"
        ]
    );
}

/// 16 S91: the list keeps the newest 50 steps; the oldest goes.
#[test]
fn fifty_one_steps_keep_the_newest_fifty() {
    let mut m = ProfileModel::new();
    for n in 0..=BINDING_UNDO_STEPS {
        add(&mut m, a_box(&format!("box-{n}")));
    }
    for _ in 0..BINDING_UNDO_STEPS {
        assert_eq!(m.binding_undo(), MODEL);
    }
    assert!(!m.can_binding_undo());
    assert_eq!(m.binding_undo(), Ok(None));
    assert_eq!(ids(&m), ["box-0"]);
}

/// 16 S91: a new change clears Redo.
#[test]
fn a_new_step_clears_redo() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    add(&mut m, a_box("b"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_redo_label().as_deref(), Some("Add b"));
    add(&mut m, a_box("c"));
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_redo_label(), None);
    assert_eq!(m.binding_redo(), Ok(None));
    assert_eq!(ids(&m), ["a", "c"]);
}

/// 16 S89; 05 S40: Undo puts back exactly the inputs and boxes the step changed, each in its
/// place in its list, and Redo the change again: the lists read as they did, so the profile
/// saves and loads as it did.
#[test]
fn undo_and_redo_put_back_inputs_and_boxes_in_their_places() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("a"), a_box("b"), a_box("c")]);
    m.group_mut(STICK)
        .extend([an_input(1, "Default", "one"), an_input(2, "Default", "two")]);
    m.sync();
    let before = lists(&m);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete b", |m| {
        m.doc.library.remove(1);
        m.doc.library[1].set_attribute("gain", "2");
        m.doc.library.push(a_box("d"));
        let items = &mut m.groups[0].1;
        items.remove(0);
        "renamed".clone_into(&mut items[0].action_name);
        items.push(an_input(3, "Default", "three"));
        Ok(())
    })
    .unwrap();
    let after = lists(&m);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(lists(&m), before);
    assert_eq!(m.doc.inputs.len(), 2, "the document follows the lists");
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(lists(&m), after);
}

/// 16 S80: a refused edit makes no step, and whatever it changed is put back.
#[test]
fn a_refused_edit_makes_no_step_and_changes_nothing() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let before = lists(&m);
    let refusal = Refusal("Not connected: a box can't connect to itself.".to_owned());
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Connect", |m| {
        m.doc.library[0].set_attribute("half", "done");
        Err::<(), _>(refusal.clone())
    });
    assert_eq!(answer, Err(refusal));
    assert_eq!(lists(&m), before);
    assert!(!m.can_binding_undo());
}

/// 06 S83: a change to nothing records no step, from the editor or from a page.
#[test]
fn a_change_to_nothing_makes_no_step() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        m.doc.library[0]
            .attributes
            .retain(|(name, _)| name != "gain");
        Ok(7)
    });
    assert_eq!(answer, Ok(7));
    let same = json!({"name": "Fire"});
    m.push_page_step(
        StepPlace::DeviceBindings,
        "Rename Button 3",
        vec!["Default".to_owned()],
        same.clone(),
        same,
        false,
    );
    assert!(!m.can_binding_undo());
    assert_eq!(m.last_change(), None);
}

/// 05 S37: another profile opened starts with no steps.
#[test]
fn another_profile_opened_starts_with_no_steps() {
    let mut m = ProfileModel::new();
    let place = StepPlace::DeviceBindings;
    m.push_page_step(place, "Rename", Vec::new(), json!(1), json!(2), false);
    assert!(m.can_binding_undo());
    let opened = ProfileModel::load(&m.xml_text(), None, &LoadContext::default()).unwrap();
    assert!(!opened.can_binding_undo());
    assert_eq!(opened.last_change(), None);
}

/// 16 S88, S66; 05 S35: the editor and the pages share one list: Ctrl+Z in either takes back
/// the newest step from either, and a label says where it was made when the other shows it.
#[test]
fn the_editor_and_the_pages_share_one_list() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    m.set_page_restore(StepPlace::DeviceBindings, Some(restore_into(&seen)));
    let connection = "Add connection Tempo (short) → Smart Toggle";
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, connection, |m| {
        m.doc.library.push(a_box("a"));
        Ok(())
    })
    .unwrap();
    let (fire, shoot) = (json!("Fire"), json!("Shoot"));
    let (editor, bindings) = (StepPlace::FlowEditor, StepPlace::DeviceBindings);
    m.push_page_step(
        bindings,
        "Rename Button 3",
        Vec::new(),
        fire.clone(),
        shoot,
        false,
    );
    let renamed = "Rename Button 3 (Device Bindings)";
    assert_eq!(m.binding_undo_label_in(editor).as_deref(), Some(renamed));
    assert_eq!(
        m.binding_undo_label_in(bindings).as_deref(),
        Some("Rename Button 3")
    );
    let last = m.last_change_in(editor);
    assert_eq!(last, Some(format!("Last change: {renamed}")));
    // Ctrl+Z in the editor takes back the page's change...
    assert_eq!(m.binding_undo(), page(bindings));
    assert_eq!(*lock(&seen), [fire]);
    let last = m.last_change_in(editor);
    assert_eq!(last, Some(format!("Undone: {renamed}")));
    assert_eq!(m.binding_redo_label().as_deref(), Some("Rename Button 3"));
    // ... and on the page the editor's.
    let shown = format!("{connection} (Binding Flow Editor)");
    assert_eq!(m.binding_undo_label_in(bindings), Some(shown));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(ids(&m).is_empty());
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(m.last_change(), Some(format!("Last change: {connection}")));
}

/// 16 S88: a page step undone calls that page's restore with its `before`, and Redo with its
/// `after`.
#[test]
fn a_page_step_plays_through_its_page_restore() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let place = StepPlace::LogicalDevice;
    m.set_page_restore(place, Some(restore_into(&seen)));
    let (before, after) = (json!({"name": "Fire"}), json!({"name": "Shoot"}));
    let modes = vec!["Default".to_owned()];
    m.push_page_step(place, "Rename", modes, before.clone(), after.clone(), false);
    assert_eq!(m.binding_undo(), page(place));
    assert_eq!(m.binding_redo(), page(place));
    assert_eq!(*lock(&seen), [before, after]);
}

/// 16 S88; 06 S83: a page step whose page has no restore (none registered, or let go) is
/// dropped and logged; the profile is left as it is and the older steps stay.
#[test]
fn a_page_step_with_no_restore_is_dropped() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    m.set_page_restore(StepPlace::Keyboard, Some(restore_into(&seen)));
    m.set_page_restore(StepPlace::Keyboard, None);
    let place = StepPlace::Keyboard;
    m.push_page_step(place, "Move key A", Vec::new(), json!(1), json!(2), false);
    assert_eq!(m.binding_undo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    assert!(lock(&seen).is_empty());
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add a"));
    assert_eq!(ids(&m), ["a"]);
}

/// 16 S90; 06 S83: a change made outside the list (the control API, a plugin) is no step, and
/// Ctrl+Z doesn't take it back: a step whose box was changed since is dropped and leaves the
/// box as it is. A change to another box doesn't stop a step.
#[test]
fn a_change_made_outside_the_list_is_not_taken_back() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    add(&mut m, a_box("b"));
    m.doc.library[1].set_attribute("by", "api");
    m.doc.library.push(a_box("api"));
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"));
    assert_eq!(m.binding_undo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    assert_eq!(m.doc.library[1].attribute("by"), Some("api"));
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(ids(&m), ["b", "api"]);
}

/// 16 S91; 04 S46: a step that names a deleted mode (an input of it, a box in its lane, a page
/// step naming it) goes from Undo and Redo; the others stay.
#[test]
fn a_step_naming_a_deleted_mode_is_dropped() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    add(&mut m, in_lane("kept", "Default"));
    m.record_step(
        StepPlace::DeviceBindings,
        StepKind::Settings,
        "Rename",
        |m| {
            m.group_mut(STICK).push(an_input(1, "Combat", "fire"));
            Ok(())
        },
    )
    .unwrap();
    add(&mut m, in_lane("combat", "Combat"));
    let modes = vec!["Combat".to_owned()];
    m.push_page_step(
        StepPlace::Keyboard,
        "Move key A",
        modes,
        json!(1),
        json!(2),
        false,
    );
    add(&mut m, in_lane("redo", "Combat"));
    assert_eq!(m.binding_undo(), MODEL);
    m.forget_mode_in_binding_steps("Combat");
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add kept"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), Ok(None));
    assert_eq!(ids(&m), ["combat"]);
}

/// 04 S48: Undo never puts an input back into a mode that is gone; the profile stays as it is.
#[test]
fn undo_never_puts_an_input_back_into_a_deleted_mode() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.group_mut(STICK).push(an_input(1, "Combat", "fire"));
    m.sync();
    m.record_step(StepPlace::DeviceBindings, StepKind::Wiring, "Delete", |m| {
        m.groups[0].1.clear();
        Ok(())
    })
    .unwrap();
    m.delete_mode("Combat").unwrap();
    assert_ne!(m.binding_undo(), MODEL);
    assert!(m.input(&key(1, "Combat")).is_none());
    assert!(!m.can_binding_undo());
}

/// 04 S44: the steps follow a renamed mode, so Undo still finds the input and the box, and the
/// step names the new mode.
#[test]
fn the_steps_follow_a_renamed_mode() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.doc.library.push(in_lane("box", "Combat"));
    m.group_mut(STICK).push(an_input(1, "Combat", "fire"));
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        "shoot".clone_into(&mut m.groups[0].1[0].action_name);
        Ok(())
    })
    .unwrap();
    // The rename as the model makes it: the inputs by `rename_mode`, every box by one change.
    let rename_box = |b: &mut Element| {
        if lane_of(b).is_some_and(|lane| lane.mode == "Combat") {
            let lane = Lane {
                mode: "Air".to_owned(),
                binding: None,
            };
            set_lane(b, Some(lane));
        }
    };
    m.rename_mode("Combat", "Air").unwrap();
    rename_box(&mut m.doc.library[0]);
    m.rename_mode_in_binding_steps("Combat", "Air", &rename_box);
    assert_eq!(m.binding_undo(), MODEL);
    let name = m.input(&key(1, "Air")).map(|i| i.action_name.as_str());
    assert_eq!(name, Some("fire"));
    assert_eq!(m.doc.library[0].attribute("gain"), None);
    assert_eq!(
        lane_of(&m.doc.library[0]).map(|l| l.mode).as_deref(),
        Some("Air")
    );
    m.forget_mode_in_binding_steps("Combat");
    assert!(m.can_binding_redo());
    m.forget_mode_in_binding_steps("Air");
    assert!(!m.can_binding_redo());
}

/// 04 S49, S103; 16 S93, S96: while the profile is running a move of boxes is one step however
/// many boxes move, and Undo and Redo play it.
#[test]
fn a_move_is_one_step_and_plays_while_the_profile_is_running() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("a"), a_box("b")]);
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    let at = |x| Some(Place { x, y: 120 });
    m.record_step(StepPlace::FlowEditor, StepKind::Move, "Move 2 boxes", |m| {
        set_place(&mut m.doc.library[0], at(40));
        set_place(&mut m.doc.library[1], at(220));
        Ok(())
    })
    .unwrap();
    let moved = lists(&m);
    assert!(m.can_binding_undo());
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.library.iter().all(|b| place_of(b).is_none()));
    assert!(!m.can_binding_undo(), "one step for both boxes");
    assert!(m.can_binding_redo());
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(lists(&m), moved);
}

/// 04 S49; 16 S93: while the profile is running a wiring edit is refused with "The profile is
/// running." and doesn't run; Undo of a wiring step is refused too, and the step stays.
#[test]
fn a_wiring_step_is_refused_while_the_profile_is_running() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    let mut ran = false;
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add b", |m| {
        ran = true;
        m.doc.library.push(a_box("b"));
        Ok(())
    });
    assert_eq!(answer, Err(Refusal::running()));
    assert!(!ran);
    assert!(!m.can_binding_undo());
    assert_eq!(m.binding_undo(), Err(Refusal(PROFILE_RUNNING.to_owned())));
    assert_eq!(ids(&m), ["a"]);
    running.store(false, Ordering::SeqCst);
    assert_eq!(m.binding_undo(), MODEL);
    assert!(ids(&m).is_empty());
}

/// 04 S49: while the profile is running a "move" that changes more than places is refused and
/// put back: the lock lets only places through.
#[test]
fn a_move_that_changes_more_than_places_is_refused_while_running() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let before = lists(&m);
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    let answer = m.record_step(StepPlace::FlowEditor, StepKind::Move, "Tidy", |m| {
        set_place(&mut m.doc.library[0], Some(Place { x: 1, y: 2 }));
        m.doc.library[0].set_attribute("type", "tempo");
        Ok(())
    });
    assert_eq!(answer, Err(Refusal::running()));
    assert_eq!(lists(&m), before);
    assert!(!m.can_binding_undo());
}

/// 04 S49: the OSC page's feedback steps pass the lock: undone and redone while the profile is
/// running, while its other steps wait.
#[test]
fn an_osc_feedback_step_plays_while_the_profile_is_running() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let osc = StepPlace::Osc;
    m.set_page_restore(osc, Some(restore_into(&seen)));
    m.push_page_step(
        osc,
        "Rename group",
        Vec::new(),
        json!("a"),
        json!("b"),
        false,
    );
    let (off, on) = (json!({"feedback": false}), json!({"feedback": true}));
    m.push_page_step(osc, "Feedback", Vec::new(), off.clone(), on.clone(), true);
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    assert!(m.can_binding_undo());
    assert_eq!(m.binding_undo(), page(osc));
    assert!(!m.can_binding_undo());
    assert_eq!(m.binding_undo(), Err(Refusal::running()));
    assert!(m.can_binding_redo());
    assert_eq!(m.binding_redo(), page(osc));
    assert_eq!(*lock(&seen), [off, on]);
}

/// 16 S84; 05 S36: while a settings dialog is open Undo and Redo are greyed and do nothing; a
/// move of boxes is still recorded.
#[test]
fn undo_and_redo_wait_while_a_settings_dialog_is_open() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    add(&mut m, a_box("b"));
    assert_eq!(m.binding_undo(), MODEL);
    m.set_settings_open(true);
    assert!(!m.can_binding_undo());
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_undo(), Ok(None));
    assert_eq!(m.binding_redo(), Ok(None));
    assert_eq!(ids(&m), ["a"]);
    m.record_step(StepPlace::FlowEditor, StepKind::Move, "Move 1 box", |m| {
        set_place(&mut m.doc.library[0], Some(Place { x: 5, y: 5 }));
        Ok(())
    })
    .unwrap();
    assert_eq!(m.binding_undo_label().as_deref(), Some("Move 1 box"));
    m.set_settings_open(false);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), MODEL);
    assert!(ids(&m).is_empty());
}
