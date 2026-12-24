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

mod lock_tests;
mod mode_and_change_tests;
mod page_step_tests;
mod round2_tests;
