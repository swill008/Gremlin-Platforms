// SPDX-License-Identifier: GPL-3.0-only

//! The list itself: its size, Redo, the steps put back in their places, refused and empty edits, another profile, one list for the editor and the pages, page steps and their restores, a change made outside the list.

use super::*;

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
