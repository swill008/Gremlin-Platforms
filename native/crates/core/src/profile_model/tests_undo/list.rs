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

/// 16 S90; 05 S39: a change made outside the list (the control API, a plugin) is no step, and
/// Ctrl+Z doesn't take it back: a step whose box was changed since is refused, leaves the box as
/// it is, and stays ("That change couldn't be put back."), so it plays once the outside change is
/// taken back. A change to another box doesn't stop a step. Fails on the old code: the refused
/// step was dropped.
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
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"), "it stays");
    assert_eq!(m.binding_undo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    // The outside change taken back: the step plays.
    m.doc.library[1].attributes.retain(|(name, _)| name != "by");
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(ids(&m), ["a", "api"]);
    assert_eq!(m.binding_undo(), MODEL);
    assert_eq!(ids(&m), ["api"]);
}

// ---- F4 (cdiag-d5): a step blocked by the API's change stays, and plays after the API's undo --

/// The button's start and, when `to` is given, its box `o`.
fn a_bound_button(m: &mut ProfileModel, to: &[&str]) {
    let one = Input {
        bindings: vec![a_start("s1", to)],
        ..an_input(3, "Default", "one")
    };
    m.group_mut(STICK).push(one);
    m.sync();
}

/// The API's `bindings.set` on box `id`, captured as the journal keeps it.
fn api_set(m: &mut ProfileModel, id: &str) -> ModelChange {
    let ((), change) = m.capture_change(|m| {
        let at = m
            .doc
            .library
            .iter()
            .position(|b| b.attribute("id") == Some(id));
        m.doc.library[at.unwrap()].set_attribute("keys", "118");
    });
    change
}

/// F4, shape 1 (flowEditor.box.add after the start, then an API bindings.set on the new box):
/// the editor's Undo is refused (the box was changed since, 16 S90) and the step stays (05 S39);
/// after undo with scope api the editor's Undo takes the insert back and the box goes. Fails on
/// the old code: the refused step was dropped, so the second Undo had nothing to take back and
/// the box stayed.
#[test]
fn an_added_box_the_api_changed_comes_out_after_the_api_s_undo() {
    let mut m = ProfileModel::new();
    a_bound_button(&mut m, &[]);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Insert", |m| {
        m.doc.library.push(a_box("k"));
        m.group_mut(STICK)[0].bindings[0] = a_start("s1", &["k"]);
        Ok(())
    })
    .unwrap();
    let mut api = api_set(&mut m, "k");
    assert_eq!(m.binding_undo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Insert"),
        "it stays"
    );
    assert_eq!(
        m.play_journal_change(&mut api, true),
        Ok(()),
        "undo with scope api"
    );
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("k").is_none(), "the insert is taken back");
    assert!(m.inputs().next().unwrap().bindings[0]
        .connections
        .is_empty());
}

/// F4, shape 2 (flowEditor.flow.insert between the start and its box o, then an API
/// bindings.set on the inserted box): the same, and the start leads to o again. Fails on the old
/// code: the refused step was dropped and the inserted box stayed between them.
#[test]
fn an_inserted_box_the_api_changed_comes_out_after_the_api_s_undo() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("o"));
    a_bound_button(&mut m, &["o"]);
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Insert", |m| {
        let mut k = a_box("k");
        add_connection(&mut k, "k-o", OUT, "o", None);
        m.doc.library.push(k);
        m.group_mut(STICK)[0].bindings[0] = a_start("s1", &["k"]);
        Ok(())
    })
    .unwrap();
    let mut api = api_set(&mut m, "k");
    assert_eq!(m.binding_undo(), Err(Refusal(CANT_PUT_BACK.to_owned())));
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Insert"),
        "it stays"
    );
    assert_eq!(
        m.play_journal_change(&mut api, true),
        Ok(()),
        "undo with scope api"
    );
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("k").is_none());
    let start = &m.inputs().next().unwrap().bindings[0];
    let to: Vec<&str> = start.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(to, ["o"]);
}

// ---- the name guard: every pusher of a new step names it ---------------------------------------

/// Whether `f` panics (a debug build's refusal).
fn refused_in_debug(f: impl FnOnce()) -> bool {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err()
}

/// The one push of a new step refuses an empty (or blank) name in a debug build, from each
/// pusher a page or window reaches (record_step, record_step_with_page, push_page_step), and
/// a named step still goes on the list (the logical page's setLinks pushed "", review of the
/// page side: "Undo ", "Last change: "). Fails on the old code: each pusher took the empty name.
#[cfg(debug_assertions)]
#[test]
fn every_pusher_refuses_a_step_with_no_name_in_debug() {
    let fresh = || {
        let mut m = ProfileModel::new();
        m.doc.library.push(a_box("a"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        m.set_page_restore(StepPlace::LogicalDevice, Some(restore_into(&seen)));
        m
    };
    for name in ["", "  "] {
        let mut m = fresh();
        let edit = |m: &mut ProfileModel| {
            m.doc.library[0].set_attribute("gain", "2");
            Ok(())
        };
        assert!(
            refused_in_debug(|| {
                let _ = m.record_step(StepPlace::FlowEditor, StepKind::Settings, name, edit);
            }),
            "record_step {name:?}"
        );
        let mut m = fresh();
        assert!(
            refused_in_debug(|| {
                let part = layout(&[], json!(1), json!(2));
                let _ = m.record_step_with_page(
                    StepPlace::LogicalDevice,
                    StepKind::Wiring,
                    name,
                    part,
                    edit,
                );
            }),
            "record_step_with_page {name:?}"
        );
        let mut m = fresh();
        assert!(
            refused_in_debug(|| {
                m.push_page_step(
                    StepPlace::LogicalDevice,
                    None,
                    name,
                    Vec::new(),
                    json!(1),
                    json!(2),
                    false,
                );
            }),
            "push_page_step {name:?}"
        );
    }
    let mut m = fresh();
    m.push_page_step(
        StepPlace::LogicalDevice,
        None,
        "Link",
        Vec::new(),
        json!(1),
        json!(2),
        false,
    );
    assert_eq!(m.binding_undo_label().as_deref(), Some("Link"));
}
