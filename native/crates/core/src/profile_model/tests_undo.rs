// SPDX-License-Identifier: GPL-3.0-only

//! The one Undo list (16 S84, S88-S91, S93, S96; 04 S48, S49, S103; 05 S35-S37, S40; 06 S83;
//! 13 S188): the Binding Flow Editor's and the binding pages' steps in one list, the lock's place
//! pass, the settings dialog's wait, the mode rules, and the capture the program-driven lists keep.
//! The edits are made on the model's own lists inside `record_step`, so the tests hold whichever
//! operations the editor runs through it. Every test fails on the old code: the profile had no
//! Undo list of its own (`record_step`, `binding_undo`, `push_page_step`, `capture_change` and
//! `Refusal` didn't exist). `undo_that_puts_back_an_unfinished_box_keeps_the_profile_loadable`
//! pins 05 S40 (the writer's rule) and passes on the code before the Undo list's fixes too.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::refusal::{Refusal, PROFILE_RUNNING};
use super::undo_list::{
    PagePart, PageRestore, StepKind, StepPlace, UndoOutcome, BINDING_UNDO_STEPS, CANT_PUT_BACK,
};
use super::*;
use crate::flow::xml::{
    add_connection, connections_of, lane_of, place_of, remove_connection, set_lane, set_place,
};
use crate::flow::{BoxConnection, Lane, Place, OUT};
use crate::profile_xml::Binding;
use crate::sync::lock;

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const THROTTLE: &str = "22222222-2222-4222-8222-222222222222";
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

/// A binding start `id` connected to `to`, in that order.
fn a_start(id: &str, to: &[&str]) -> Binding {
    let connections = to
        .iter()
        .zip(1u32..)
        .map(|(to, order)| BoxConnection {
            id: format!("{id}-{to}"),
            from: id.to_owned(),
            point: OUT.to_owned(),
            to: (*to).to_owned(),
            order,
        })
        .collect();
    Binding {
        id: id.to_owned(),
        behavior: "button".to_owned(),
        virtual_button: None,
        note: String::new(),
        plugin_command: None,
        place: None,
        connections,
    }
}

/// The stick, as a Device Bindings page step names the device whose layout it is.
fn stick() -> Option<String> {
    Some(STICK.to_owned())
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

/// A page's part of a step naming `modes`, on a page with one layout.
fn layout(modes: &[&str], before: Value, after: Value) -> PagePart {
    PagePart {
        device: None,
        modes: modes.iter().map(|m| (*m).to_owned()).collect(),
        before,
        after,
    }
}

/// A Change Mode box switching to `mode`.
fn change_mode(mode: &str) -> Element {
    parse_element(&format!(
        r#"<action id="cm" type="change-mode"><target-mode><property type="string"><name>name</name><value>{mode}</value></property></target-mode></action>"#
    ))
    .unwrap()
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
    let flat = |groups: &[(String, Vec<Input>)]| -> Vec<Input> {
        groups.iter().flat_map(|(_, items)| items.clone()).collect()
    };
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(lists(&m), before);
    assert_eq!(
        m.doc.inputs,
        flat(&before.0),
        "the document follows the lists"
    );
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(lists(&m), after);
    assert_eq!(
        m.doc.inputs,
        flat(&after.0),
        "the document follows the lists"
    );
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
        stick(),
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
    m.push_page_step(
        place,
        stick(),
        "Rename",
        Vec::new(),
        json!(1),
        json!(2),
        false,
    );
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
        stick(),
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
    m.push_page_step(
        place,
        None,
        "Rename",
        modes,
        before.clone(),
        after.clone(),
        false,
    );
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
    m.push_page_step(
        place,
        None,
        "Move key A",
        Vec::new(),
        json!(1),
        json!(2),
        false,
    );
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
        None,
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

/// 04 S48: Undo never puts an input or a box back into a mode that is gone, and says the mode
/// isn't in the profile; the profile stays as it is. (`delete_mode` drops the steps that name
/// the mode, 16 S91; this is the guard behind that, for a mode gone without the drop.)
#[test]
fn undo_never_puts_an_input_back_into_a_deleted_mode() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.group_mut(STICK).push(an_input(1, "Combat", "fire"));
    m.doc.library.push(in_lane("box", "Combat"));
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete box", |m| {
        m.doc.library.clear();
        Ok(())
    })
    .unwrap();
    m.record_step(StepPlace::DeviceBindings, StepKind::Wiring, "Delete", |m| {
        m.groups[0].1.clear();
        Ok(())
    })
    .unwrap();
    m.doc.modes.retain(|mode| mode.name != "Combat");
    let gone: std::result::Result<Option<UndoOutcome>, Refusal> = Err(Refusal(
        "The mode 'Combat' isn't in the profile.".to_owned(),
    ));
    assert_eq!(m.binding_undo(), gone, "the input");
    assert!(m.input(&key(1, "Combat")).is_none());
    assert_eq!(m.binding_undo(), gone, "the box in Combat's lane");
    assert!(m.doc.library.is_empty());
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
        None,
        "Rename group",
        Vec::new(),
        json!("a"),
        json!("b"),
        false,
    );
    let (off, on) = (json!({"feedback": false}), json!({"feedback": true}));
    m.push_page_step(
        osc,
        None,
        "Feedback",
        Vec::new(),
        off.clone(),
        on.clone(),
        true,
    );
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

/// 04 S49; 16 S93: a "move" that changed more than places, made while the profile is stopped, is
/// kept as a wiring step, so its Undo waits for the profile to stop like any other edit's.
#[test]
fn a_move_that_changes_more_than_places_waits_while_running() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let running = lock_of(&mut m);
    m.record_step(StepPlace::FlowEditor, StepKind::Move, "Tidy", |m| {
        set_place(&mut m.doc.library[0], Some(Place { x: 1, y: 2 }));
        m.doc.library[0].set_attribute("gain", "2");
        Ok(())
    })
    .unwrap();
    let tidied = lists(&m);
    running.store(true, Ordering::SeqCst);
    assert!(!m.can_binding_undo());
    assert_eq!(m.binding_undo(), Err(Refusal::running()));
    assert_eq!(lists(&m), tidied);
    running.store(false, Ordering::SeqCst);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.doc.library[0].attribute("gain"), None);
}

/// 16 S89, S134: one gesture is one step, even when an edit it runs records a step itself
/// (Insert: add a box and connect it): Undo takes back all of it and leaves no step behind.
#[test]
fn a_step_inside_a_step_is_one_step() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let before = lists(&m);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Insert b", |m| {
        add(m, a_box("b"));
        add_connection(&mut m.doc.library[0], "ab", OUT, "b", None);
        Ok(())
    })
    .unwrap();
    let after = lists(&m);
    assert_eq!(m.binding_undo_label().as_deref(), Some("Insert b"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(lists(&m), before);
    assert!(
        !m.can_binding_undo(),
        "the inner edit made no step of its own"
    );
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(lists(&m), after);
}

/// 16 S91; 04 S46: a step names the modes whose bindings reach the boxes it changed, so a
/// settings step on a box a Combat binding reaches goes with Combat, and one on a box a Default
/// binding reaches stays. The delete takes c (only the Combat binding reaches it, 04 S46), so the
/// step on c goes with it (U2-4: a step goes when the delete takes a box it changes).
#[test]
fn a_step_on_a_box_names_the_modes_whose_bindings_reach_it() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.doc.library.extend([a_box("d"), a_box("c")]);
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["c"])],
        ..an_input(2, "Combat", "two")
    };
    m.group_mut(STICK).extend([one, two]);
    m.sync();
    for (at, label) in [(0, "Edit d"), (1, "Edit c")] {
        m.record_step(StepPlace::FlowEditor, StepKind::Settings, label, |m| {
            m.doc.library[at].set_attribute("gain", "2");
            Ok(())
        })
        .unwrap();
    }
    m.delete_mode("Combat").unwrap();
    assert!(m.doc.action("c").is_none());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Edit d"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), Ok(None));
}

/// 06 S83: a page's own steps go on its Discard and when its file is read again; the editor's
/// and the other pages' steps stay, and "Undone: …" no longer names a step that went.
#[test]
fn a_page_s_steps_go_on_its_discard() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (logical, bindings) = (StepPlace::LogicalDevice, StepPlace::DeviceBindings);
    m.set_page_restore(logical, Some(restore_into(&seen)));
    m.set_page_restore(bindings, Some(restore_into(&seen)));
    m.push_page_step(
        logical,
        None,
        "Rename A",
        Vec::new(),
        json!(1),
        json!(2),
        false,
    );
    add(&mut m, a_box("a"));
    m.push_page_step(
        logical,
        None,
        "Rename C",
        Vec::new(),
        json!(3),
        json!(4),
        false,
    );
    m.push_page_step(
        bindings,
        stick(),
        "Rename B",
        Vec::new(),
        json!(5),
        json!(6),
        false,
    );
    assert_eq!(m.binding_undo(), page(bindings));
    assert_eq!(m.binding_undo(), page(logical));
    assert_eq!(m.last_change().as_deref(), Some("Undone: Rename C"));
    m.forget_page_steps(logical, None);
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add a"));
    assert_eq!(m.binding_redo_label().as_deref(), Some("Rename B"));
    assert_eq!(m.last_change().as_deref(), Some("Last change: Add a"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), Ok(None));
}

/// 16 S90; 05 S40: Undo never leaves a connection to a box that isn't there. A box the control
/// API connected to after the step that added it stays, with the connection; a connection a step
/// would put back to a box the API deleted since is not put back.
#[test]
fn undo_leaves_no_connection_to_a_box_that_isn_t_there() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("a"), a_box("x"), a_box("c")]);
    add_connection(&mut m.doc.library[1], "xc", OUT, "c", None);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Disconnect", |m| {
        assert!(remove_connection(&mut m.doc.library[1], "xc"));
        Ok(())
    })
    .unwrap();
    add(&mut m, a_box("b"));
    // The control API: a connects to the new box b, and c is deleted.
    add_connection(&mut m.doc.library[0], "ab", OUT, "b", None);
    m.doc.library.retain(|b| b.attribute("id") != Some("c"));
    let kept = lists(&m);
    let refused: std::result::Result<Option<UndoOutcome>, Refusal> =
        Err(Refusal(CANT_PUT_BACK.to_owned()));
    assert_eq!(m.binding_undo(), refused, "Add b: a connects to b");
    assert_eq!(m.binding_undo(), refused, "Disconnect: c is gone");
    assert_eq!(lists(&m), kept);
}

/// 05 S40: Undo never makes the profile unloadable: an unfinished box the real delete took is put
/// back whole by Undo, with the start's connection to it, and the saved file leaves it out with
/// its connections and opens with nothing to tell. This pins 05 S40 (the writer's rule, which the
/// Undo list did not change); it does not fail on the code before the Undo list's fixes. It can
/// fail: with the writer keeping unfinished boxes, the saved file holds `u` (job 61, U-9).
#[test]
fn undo_that_puts_back_an_unfinished_box_keeps_the_profile_loadable() {
    let mut rules = ActionRules::new();
    rules.register("merge-axis", "Merge Axis", |_| {
        vec!["Choose the second axis.".to_owned()]
    });
    let mut m = ProfileModel::new();
    m.set_rules(Some(Arc::new(rules)));
    let mut unfinished = a_box("u");
    unfinished.set_attribute("type", "merge-axis");
    m.doc.library.extend([a_box("c"), unfinished]);
    let fire = Input {
        bindings: vec![a_start("s", &["c", "u"])],
        ..an_input(1, "Default", "fire")
    };
    m.group_mut(STICK).push(fire);
    m.sync();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete u", |m| {
        m.delete_action("u");
        Ok(())
    })
    .unwrap();
    assert!(m.doc.action("u").is_none());
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("u").is_some());
    let ends = |m: &ProfileModel| -> Vec<String> {
        let start = &m.inputs().next().unwrap().bindings[0];
        start.connections.iter().map(|c| c.to.clone()).collect()
    };
    assert_eq!(
        ends(&m),
        ["c", "u"],
        "the step holds the box and its connection"
    );
    let opened = ProfileModel::load(&m.xml_text(), None, &LoadContext::default()).unwrap();
    assert!(
        opened.load_warnings().is_empty(),
        "{:?}",
        opened.load_warnings()
    );
    assert!(opened.doc.action("u").is_none());
    assert_eq!(ends(&opened), ["c"]);
}

/// 16 S90; 13 S188: the program-driven lists' capture (the control API's journal, the plugin
/// Applier) is no step of the person's list, even when the change runs an edit that records one.
/// Played back it puts back exactly what it touched, both ways; it waits while the profile is
/// running, and is refused once one of them was changed since.
#[test]
fn a_captured_change_is_no_step_and_plays_back_and_forth() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let before = lists(&m);
    let ((), change) = m.capture_change(|m| {
        m.doc.library[0].set_attribute("gain", "2");
        add(m, a_box("b"));
    });
    let after = lists(&m);
    assert!(!change.is_empty());
    assert!(
        !m.can_binding_undo(),
        "the API's change is not the person's step"
    );
    assert_eq!(m.play_change(&change, true), Ok(()));
    assert_eq!(lists(&m), before);
    assert_eq!(m.play_change(&change, false), Ok(()));
    assert_eq!(lists(&m), after);
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    assert_eq!(m.play_change(&change, true), Err(Refusal::running()));
    running.store(false, Ordering::SeqCst);
    m.doc.library[1].set_attribute("by", "person");
    let refused: std::result::Result<(), Refusal> = Err(Refusal(CANT_PUT_BACK.to_owned()));
    assert_eq!(m.play_change(&change, true), refused);
    assert_eq!(m.doc.library[1].attribute("by"), Some("person"));
}

/// A box Undo or Redo puts back over a box of another type is another object, as `put_input`
/// makes it (Search's fix keys what it set aside by object); a settings step keeps the object.
#[test]
fn a_box_put_back_as_another_type_is_a_new_object() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Replace a", |m| {
        m.doc.library[0].set_attribute("type", "tempo");
        Ok(())
    })
    .unwrap();
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit a", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        Ok(())
    })
    .unwrap();
    let tempo = m.object_generation("a");
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(
        m.object_generation("a"),
        tempo,
        "a settings step keeps the object"
    );
    assert_eq!(m.binding_undo(), MODEL);
    let curve = m.object_generation("a");
    assert_ne!(curve, tempo);
    assert_eq!(m.binding_redo(), MODEL);
    assert_ne!(m.object_generation("a"), curve);
}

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

/// U-25 (U2-7; job 61 item 6): a Redo that can't be played drops the step that was undone last,
/// so "Undone: …" names no other step: the newest change is the Undo list's. Fails on the old
/// code: it said "Undone: Add c".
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
    assert_eq!(m.binding_redo_label().as_deref(), Some("Add c"));
    assert_eq!(m.last_change().as_deref(), Some("Last change: Add a"));
}

// ---- a profile change and a page's layout in one step (`record_step_with_page`) -------------
// Each test fails on the old code: there was no `record_step_with_page` or `PagePart`, so a
// page's Delete made two steps.

/// 16 S88, S89; 09 S26: a page's Delete changes its layout and the profile in one gesture: one
/// step, undone and redone whole from the page or from the editor, the page's half put back
/// through its restore after the profile's.
#[test]
fn a_combined_step_is_one_undo_from_either_place() {
    let mut m = ProfileModel::new();
    m.group_mut(STICK).push(an_input(1, "Default", "fire"));
    m.sync();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (editor, bindings) = (StepPlace::FlowEditor, StepPlace::DeviceBindings);
    m.set_page_restore(bindings, Some(restore_into(&seen)));
    let before = lists(&m);
    let (shown, gone) = (json!({"rows": ["Button 1"]}), json!({"rows": []}));
    let part = layout(&[], shown.clone(), gone.clone());
    let label = "Delete Button 1";
    let answer = m.record_step_with_page(bindings, StepKind::Wiring, label, part, |m| {
        m.groups[0].1.clear();
        Ok(3)
    });
    assert_eq!(answer, Ok(3));
    let after = lists(&m);
    let elsewhere = "Delete Button 1 (Device Bindings)";
    assert_eq!(m.binding_undo_label_in(bindings).as_deref(), Some(label));
    assert_eq!(m.binding_undo_label_in(editor).as_deref(), Some(elsewhere));
    // Ctrl+Z on the page: both halves.
    assert_eq!(m.binding_undo(), page(bindings));
    assert_eq!(lists(&m), before);
    assert_eq!(*lock(&seen), std::slice::from_ref(&shown));
    assert!(!m.can_binding_undo(), "one step");
    // Ctrl+Y, then Ctrl+Z in the editor: the same step, whole.
    assert_eq!(m.binding_redo_label_in(editor).as_deref(), Some(elsewhere));
    assert_eq!(m.binding_redo(), page(bindings));
    assert_eq!(lists(&m), after);
    assert_eq!(
        m.last_change_in(editor),
        Some(format!("Last change: {elsewhere}"))
    );
    assert_eq!(m.binding_undo(), page(bindings));
    assert_eq!(lists(&m), before);
    assert_eq!(*lock(&seen), [shown.clone(), gone, shown]);
}

/// 06 S83; 16 S90: a combined step plays nothing when one half can't be put back: its page has
/// no restore (the profile is left as it is), or its input was changed since (the restore isn't
/// called). The step is dropped and the older ones stay.
#[test]
fn a_combined_step_plays_nothing_when_a_half_cant_be_put_back() {
    let mut m = ProfileModel::new();
    add(&mut m, a_box("a"));
    let keyboard = StepPlace::Keyboard;
    let add_key = |m: &mut ProfileModel, n: i64| {
        let part = layout(&[], json!(n), json!(n + 1));
        m.record_step_with_page(keyboard, StepKind::Wiring, "Add key", part, |m| {
            m.group_mut(STICK).push(an_input(n, "Default", "key"));
            Ok(())
        })
        .unwrap();
    };
    let cant: std::result::Result<Option<UndoOutcome>, Refusal> =
        Err(Refusal(CANT_PUT_BACK.to_owned()));
    add_key(&mut m, 1);
    assert_eq!(m.binding_undo(), cant, "no restore");
    assert!(m.input(&key(1, "Default")).is_some());
    let seen = Arc::new(Mutex::new(Vec::new()));
    m.set_page_restore(keyboard, Some(restore_into(&seen)));
    add_key(&mut m, 2);
    "api".clone_into(&mut m.groups[0].1[1].action_name);
    assert_eq!(m.binding_undo(), cant, "changed since");
    assert!(lock(&seen).is_empty());
    let name = m.input(&key(2, "Default")).map(|i| i.action_name.clone());
    assert_eq!(name.as_deref(), Some("api"));
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add a"));
}

/// 16 S89, S80; 04 S49: a gesture that changed only the page's layout is a page step; a refused
/// one makes no step and puts the profile back; while the profile is running it is refused
/// before it runs; a Move given with a page part is kept as a wiring step.
#[test]
fn a_combined_step_with_only_a_layout_change_is_a_page_step() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let osc = StepPlace::Osc;
    m.set_page_restore(osc, Some(restore_into(&seen)));
    let part = layout(&[], json!("a"), json!("b"));
    m.record_step_with_page(osc, StepKind::Wiring, "Rename group", part, |_| Ok(()))
        .unwrap();
    let before = lists(&m);
    let refusal = Refusal("Not deleted.".to_owned());
    let part = layout(&[], json!("b"), json!("c"));
    let answer = m.record_step_with_page(osc, StepKind::Wiring, "Delete", part, |m| {
        m.doc.library.push(a_box("half"));
        Err::<(), _>(refusal.clone())
    });
    assert_eq!(answer, Err(refusal));
    assert_eq!(lists(&m), before);
    assert_eq!(m.binding_undo_label().as_deref(), Some("Rename group"));
    let running = lock_of(&mut m);
    running.store(true, Ordering::SeqCst);
    let mut ran = false;
    let part = layout(&[], json!(1), json!(2));
    let answer = m.record_step_with_page(osc, StepKind::Move, "Move", part, |_| {
        ran = true;
        Ok(())
    });
    assert_eq!(answer, Err(Refusal::running()));
    assert!(!ran);
    running.store(false, Ordering::SeqCst);
    let part = layout(&[], json!("b"), json!("c"));
    m.record_step_with_page(osc, StepKind::Move, "Tidy", part, |m| {
        set_place(&mut m.doc.library[0], Some(Place { x: 1, y: 2 }));
        Ok(())
    })
    .unwrap();
    running.store(true, Ordering::SeqCst);
    assert!(!m.can_binding_undo(), "kept as a wiring step");
    running.store(false, Ordering::SeqCst);
    assert_eq!(m.binding_undo(), page(osc));
    assert_eq!(m.binding_undo(), page(osc));
    assert_eq!(*lock(&seen), [json!("b"), json!("a")]);
}

/// 06 S83; 16 S91; 04 S46 (U2-4, job 61 item 2): a page's Discard drops the page's half of a
/// combined step and keeps the profile's, and so does a mode delete: the page part that names the
/// deleted mode goes and the profile part stays while the boxes it changes are still there. One
/// rule for both halves, so no profile change the person could still undo is lost (the lead,
/// job 61 Q3). Fails on the old code: "Add b" went whole with Combat.
#[test]
fn a_page_s_discard_keeps_the_profile_half_of_a_combined_step() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let logical = StepPlace::LogicalDevice;
    m.set_page_restore(logical, Some(restore_into(&seen)));
    for (id, modes) in [("a", &[][..]), ("b", &["Combat"][..])] {
        let part = layout(modes, json!(1), json!(2));
        m.record_step_with_page(logical, StepKind::Wiring, &format!("Add {id}"), part, |m| {
            m.doc.library.push(a_box(id));
            Ok(())
        })
        .unwrap();
    }
    m.forget_mode_in_binding_steps("Combat");
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"));
    assert_eq!(m.binding_undo(), MODEL, "its page part went with Combat");
    assert!(lock(&seen).is_empty());
    assert_eq!(ids(&m), ["a"]);
    assert_eq!(m.binding_redo(), MODEL);
    m.forget_page_steps(logical, None);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(
        m.binding_undo(),
        MODEL,
        "the Discard took Add a's page part"
    );
    assert!(lock(&seen).is_empty());
    assert!(ids(&m).is_empty());
}

/// Device Bindings' layout steps on two devices: a combined step and a page step each, then a
/// step of the stick's layout undone (in Redo). The page's restore keeps what it is given.
fn two_devices_steps(m: &mut ProfileModel, seen: &Arc<Mutex<Vec<Value>>>) {
    let bindings = StepPlace::DeviceBindings;
    m.set_page_restore(bindings, Some(restore_into(seen)));
    for (id, device) in [("a", STICK), ("b", THROTTLE)] {
        let part = PagePart {
            device: Some(device.to_owned()),
            ..layout(
                &[],
                json!(format!("{id} shown")),
                json!(format!("{id} gone")),
            )
        };
        m.record_step_with_page(
            bindings,
            StepKind::Wiring,
            &format!("Add {id}"),
            part,
            |m| {
                m.doc.library.push(a_box(id));
                Ok(())
            },
        )
        .unwrap();
    }
    for (device, label, n) in [
        (STICK, "Rename A", 1),
        (THROTTLE, "Rename B", 3),
        (STICK, "Move A", 5),
    ] {
        let (before, after, device) = (json!(n), json!(n + 1), Some(device.to_owned()));
        m.push_page_step(bindings, device, label, Vec::new(), before, after, false);
    }
    assert_eq!(m.binding_undo(), page(bindings));
    lock(seen).clear();
}

/// 06 S83; 16 S88: a Discard on Device Bindings of one device's held layout forgets only that
/// layout's steps: the other device's page steps stay, its combined step keeps both halves, and
/// the discarded device's combined step keeps its profile half. Fails on the old code: there was
/// no `PagePart::device` and `forget_page_steps` took the place only, so it forgot every device's
/// layout steps (Rename B and Add b's page half went with the stick's).
#[test]
fn a_discard_of_one_device_keeps_the_other_device_s_steps() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let bindings = StepPlace::DeviceBindings;
    two_devices_steps(&mut m, &seen);
    m.forget_page_steps(bindings, Some(STICK));
    assert!(!m.can_binding_redo(), "the stick's Move A went from Redo");
    assert_eq!(m.last_change().as_deref(), Some("Last change: Rename B"));
    assert_eq!(m.binding_undo(), page(bindings));
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"));
    assert_eq!(m.binding_undo(), page(bindings), "Add b: both halves");
    assert_eq!(ids(&m), ["a"]);
    assert_eq!(m.binding_undo(), MODEL, "Add a: its profile half");
    assert!(ids(&m).is_empty());
    assert_eq!(m.binding_undo(), Ok(None));
    assert_eq!(*lock(&seen), [json!(3), json!("b shown")]);
}

/// 06 S83: a Discard naming no device (the page's file read again) forgets every device's layout
/// steps; the combined steps keep their profile halves. Fails on the old code: `forget_page_steps`
/// took no device and `PagePart` had none, so this does not compile there.
#[test]
fn a_discard_of_no_device_forgets_every_device_s_steps() {
    let mut m = ProfileModel::new();
    let seen = Arc::new(Mutex::new(Vec::new()));
    two_devices_steps(&mut m, &seen);
    m.forget_page_steps(StepPlace::DeviceBindings, None);
    assert!(!m.can_binding_redo());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"));
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(m.binding_undo(), Ok(None));
    assert!(ids(&m).is_empty());
    assert!(lock(&seen).is_empty());
}

/// 04 S44: the public whole-box rename (`modes::rename_mode_in_whole_box`, which the user's own
/// rename hands the Undo list's copies and which the control API's journal uses) renames a
/// Change Mode target too, so a held step renamed with it lets Undo find the box as the rename
/// left it and put back its settings with the new target. No behaviour change: the function was
/// the private wrapper in `modes.rs` under another name, so on the old code this test does not
/// compile; API's `a_journal_steps_change_mode_target_follows_a_rename` is the one that fails.
#[test]
fn a_held_step_s_change_mode_target_follows_a_rename() {
    let mut m = ProfileModel::new();
    m.doc.library.push(change_mode("Combat"));
    m.record_step(StepPlace::FlowEditor, StepKind::Settings, "Edit", |m| {
        m.doc.library[0].set_attribute("gain", "2");
        Ok(())
    })
    .unwrap();
    let rename_box = |b: &mut Element| {
        modes::rename_mode_in_whole_box(b, "Combat", "Air");
    };
    rename_box(&mut m.doc.library[0]);
    m.rename_mode_in_binding_steps("Combat", "Air", &rename_box);
    assert_eq!(m.binding_undo(), MODEL);
    let text = actions::et_tostring(&m.doc.library[0]);
    assert!(text.contains("<value>Air</value>"), "{text}");
    assert_eq!(m.doc.library[0].attribute("gain"), None);
}

/// 13 S7: a change names the inputs it changed and those whose starts reach a box it changed,
/// before or after, each once; an input reaching only boxes it left alone is not named. Fails on
/// the old code: there was no `ModelChange::inputs`.
#[test]
fn model_change_inputs_lists_a_reaching_input() {
    let mut m = ProfileModel::new();
    let mut c = a_box("c");
    add_connection(&mut c, "ce", OUT, "e", None);
    m.doc.library.extend([a_box("d"), c, a_box("e")]);
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["c"])],
        ..an_input(2, "Default", "two")
    };
    m.group_mut(STICK)
        .extend([one, two, an_input(3, "Default", "three")]);
    m.sync();
    let ((), change) = m.capture_change(|m| {
        "renamed".clone_into(&mut m.groups[0].1[2].action_name);
        // Two reaches e only before: c no longer connects to it.
        assert!(remove_connection(&mut m.doc.library[1], "ce"));
        m.doc.library[2].set_attribute("gain", "2");
    });
    assert_eq!(change.inputs(), [key(3, "Default"), key(2, "Default")]);
    let mut renamed = change.clone();
    renamed.rename_mode("Default", "Air", &|_: &mut Element| {});
    assert_eq!(renamed.inputs(), [key(3, "Air"), key(2, "Air")]);
}

/// 13 S7: an input that reaches a changed box only before the change (a deleted box) or only
/// after it (an added box) is named, the old profile's first; one reaching a box left alone is
/// not. None of them changed. Fails on the old code: there was no `ModelChange::inputs`; and a
/// `between` that read only one side would miss one of the two.
#[test]
fn model_change_inputs_lists_inputs_reaching_a_deleted_or_added_box() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("d"), a_box("e")]);
    let to = |n: i64, start: &str, target: &str| Input {
        bindings: vec![a_start(start, &[target])],
        ..an_input(n, "Default", "button")
    };
    m.group_mut(STICK)
        .extend([to(1, "s1", "d"), to(2, "s2", "f"), to(3, "s3", "e")]);
    m.sync();
    let ((), change) = m.capture_change(|m| {
        // One's start still connects to d, which is gone; two's to f, which comes.
        m.doc.library.remove(0);
        m.doc.library.push(a_box("f"));
    });
    assert_eq!(change.inputs(), [key(1, "Default"), key(2, "Default")]);
}

/// 3.5: a mode delete drops only the parts of a step that name the mode, side tables included: the
/// kept step, played again, writes no `made_types` entry for a box it no longer puts back. Fails
/// on the old code: the dropped box's entry stayed in the step and came back on Redo.
#[test]
fn a_kept_step_after_a_mode_delete_writes_no_side_table_entry_for_a_dropped_box() {
    let mut m = ProfileModel::new();
    m.add_mode("Combat").unwrap();
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Add two", |m| {
        m.doc.library.push(a_box("kept"));
        m.doc.library.push(in_lane("gone", "Combat"));
        m.made_types.insert("kept".to_owned(), InputType::Keyboard);
        m.made_types.insert("gone".to_owned(), InputType::Keyboard);
        Ok(())
    })
    .unwrap();
    m.forget_mode_in_binding_steps("Combat");
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.made_types.contains_key("kept"));
    m.made_types.remove("gone");
    assert_eq!(m.binding_redo(), MODEL);
    assert!(m.made_types.contains_key("kept"));
    assert!(!m.made_types.contains_key("gone"));
}

// ---- a step names the modes its boxes' settings name (16 S91, 04 S46) -----------------------
// Both tests fail on the old code: the step named only Default and stayed after Delete Mode.

/// The registry with Change Mode and Condition declaring the modes their settings name (the
/// actions crate's own readers are `change_mode::target_modes` and `mode_test::modes_named`).
fn with_mode_kinds<R>(f: impl FnOnce() -> R) -> R {
    fn targets(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            if e.tag == "target-mode" {
                out.extend(crate::wiring::property_text(e, "name"));
            }
            stack.extend(e.elements());
        }
        out
    }
    fn tested(action: &Element) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![action];
        while let Some(e) = stack.pop() {
            let test = e.tag == "condition"
                && crate::wiring::property_text(e, "condition-type").as_deref()
                    == Some("current_mode");
            if test {
                let modes = e.child("modes").into_iter().flat_map(Element::elements);
                out.extend(modes.filter_map(Element::text).map(|m| m.trim().to_owned()));
            }
            stack.extend(e.elements());
        }
        out
    }
    let declarations = crate::action_registry::all()
        .iter()
        .cloned()
        .map(|mut d| {
            d.modes = match d.tag {
                "change-mode" => Some(targets),
                "condition" => Some(tested),
                _ => d.modes,
            };
            d
        })
        .collect();
    crate::action_registry::with_declarations(declarations, f)
}

/// A step whose only part is a Change Mode box targeting Fight, made in Default, goes when Fight
/// is deleted: the part names Fight in its settings (the hardware layout's "Delete actions of
/// Button 1" after Delete Mode "Fight", cdiag-d1).
#[test]
fn a_step_on_a_change_mode_box_targeting_a_deleted_mode_goes() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let mut cm = change_mode("Fight");
        set_lane(
            &mut cm,
            Some(Lane {
                mode: "Default".to_owned(),
                binding: None,
            }),
        );
        m.doc.library.push(cm);
        m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Delete cm", |m| {
            m.delete_action("cm");
            Ok(())
        })
        .unwrap();
        assert!(m.can_binding_undo());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "the step's one part named Fight");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}

/// A step on a Condition whose **current mode is …** test names Fight goes when Fight is deleted
/// (the delete takes Fight out of the test, 04 S46, so the part could not be put back).
#[test]
fn a_step_on_a_condition_testing_a_deleted_mode_goes() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let condition = parse_element(
            "<action id=\"cond\" type=\"condition\"><condition><property type=\"string\">\
             <name>condition-type</name><value>current_mode</value></property><modes>\
             <mode>Fight</mode><mode>Default</mode></modes></condition>\
             <lane mode=\"Default\"/></action>",
        )
        .unwrap();
        m.doc.library.push(condition);
        m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "Edit cond",
            |m| {
                m.doc.library[0].set_attribute("gain", "2");
                Ok(())
            },
        )
        .unwrap();
        m.delete_mode("Fight").unwrap();
        assert!(m.doc.action("cond").is_some());
        assert!(!m.can_binding_undo(), "the step's one part named Fight");
    });
}

/// The shape of the hardware layout's "Delete actions of Button 1" (cdiag-d1): the step took the
/// Change Mode box targeting Fight and the start's connection to it. On Delete Mode "Fight" the
/// box part names Fight and goes, so the input part, whose Undo would put back a connection to
/// that box, goes with it, and the step with no part left goes (the lead, job 61 follow-up: part
/// by part, a step is kept only while what it puts back is there). Fails on the rule before: the
/// input part (Default) stayed, and its Undo was refused (CANT_PUT_BACK).
#[test]
fn an_input_part_connected_to_a_dropped_change_mode_box_goes_with_it() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        m.doc.library.push(change_mode("Fight"));
        let one = Input {
            bindings: vec![a_start("s1", &["cm"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete actions of Button 1",
            |m| {
                m.delete_action("cm");
                Ok(())
            },
        )
        .unwrap();
        assert!(m.inputs().next().unwrap().bindings[0]
            .connections
            .is_empty());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "both parts went with Fight");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}

/// The hardware layout's "Delete actions of Button 1" as D1 found it with the registry
/// installed: the step holds Button 1 (Default) and the boxes it deleted, a Double Tap whose
/// point leads to a Tempo and to a Change Mode box targeting Fight. On Delete Mode "Fight" the
/// Change Mode part goes (it names Fight), then the Double Tap and the input (they would connect
/// to it); the Tempo names no mode and connects to nothing, so it was kept. Undo would put back a
/// lone Tempo nothing holds, so it goes too and the step with it (the lead, job 61 follow-up: a
/// box part no kept part's start reaches goes). Fails on the rule before: the Tempo part stayed.
#[test]
fn a_lone_tempo_left_after_its_change_mode_and_input_go_takes_the_step_with_it() {
    with_mode_kinds(|| {
        let mut m = ProfileModel::new();
        m.add_mode("Fight").unwrap();
        let mut tempo = a_box("t");
        tempo.set_attribute("type", "tempo");
        let mut tap = a_box("dt");
        tap.set_attribute("type", "double-tap");
        add_connection(&mut tap, "dt-t", OUT, "t", None);
        add_connection(&mut tap, "dt-cm", OUT, "cm", None);
        m.doc.library.extend([tempo, tap, change_mode("Fight")]);
        let one = Input {
            bindings: vec![a_start("s1", &["dt"])],
            ..an_input(1, "Default", "one")
        };
        m.group_mut(STICK).push(one);
        m.sync();
        m.record_step(
            StepPlace::DeviceBindings,
            StepKind::Wiring,
            "Delete actions of Button 1",
            |m| {
                for id in ["t", "dt", "cm"] {
                    m.delete_action(id);
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(m.doc.library.is_empty());
        m.delete_mode("Fight").unwrap();
        assert!(!m.can_binding_undo(), "no lone Tempo is left to put back");
        assert_eq!(m.binding_undo(), Ok(None));
    });
}
