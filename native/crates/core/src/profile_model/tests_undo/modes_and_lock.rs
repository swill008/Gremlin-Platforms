// SPDX-License-Identifier: GPL-3.0-only

//! Modes and the edit lock: a deleted or renamed mode (16 S91; 04 S44, S46, S48), the running profile's lock (04 S49; 16 S93), the settings dialog's wait (16 S84) and a step inside a step (16 S89).

use super::*;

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
/// isn't in the profile; the profile stays as it is, and so does the step (05 S39), so it plays
/// once the mode is back. (`delete_mode` drops the steps that name the mode, 16 S91; this is the
/// guard behind that, for a mode gone without the drop.) Fails on the old code: the refused
/// steps were dropped.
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
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Delete"),
        "it stays"
    );
    assert_eq!(m.binding_undo(), gone, "still the input");
    assert!(m.doc.library.is_empty());
    // The mode back: both steps play.
    m.add_mode("Combat").unwrap();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.input(&key(1, "Combat")).is_some());
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("box").is_some(), "the box in Combat's lane");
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

/// F1 (c-regen-pages-check; the hardware page's "Delete actions of Fire" after Delete Mode
/// "Default"): a step that deleted a control's actions in mode M (its starts and the boxes only
/// they held, as the page's Delete actions plays `remove_start` on each) goes with M when M is
/// deleted, so no Undo puts them back into the deleted mode (16 S91: the parts that name it go,
/// a step left with no part goes).
#[test]
fn a_step_deleting_a_control_s_actions_goes_with_its_mode() {
    let mut m = ProfileModel::new();
    m.add_mode("Alt").unwrap();
    let mut a = a_box("a");
    add_connection(&mut a, "a-b", OUT, "b", None);
    m.doc.library.extend([a, a_box("b")]);
    let fire = Input {
        bindings: vec![a_start("s1", &["a"])],
        ..an_input(1, "Default", "Fire")
    };
    let other = Input {
        bindings: vec![a_start("s2", &["b"])],
        ..an_input(2, "Alt", "Other")
    };
    m.group_mut(STICK).extend([fire, other]);
    m.sync();
    m.record_step(
        StepPlace::DeviceBindings,
        StepKind::Wiring,
        "Delete actions of Fire",
        |m| {
            for start in m.starts_of(&key(1, "Default")) {
                m.remove_start(&start)?;
            }
            Ok(())
        },
    )
    .unwrap();
    assert!(m.doc.action("a").is_none(), "only Fire's start held a");
    assert!(m.can_binding_undo());
    m.delete_mode("Default").unwrap();
    assert!(!m.can_binding_undo(), "the step went with Default");
    assert_eq!(m.binding_undo(), Ok(None));
    assert!(m.input(&key(1, "Default")).is_none());
    assert!(m.doc.action("a").is_none());
}
