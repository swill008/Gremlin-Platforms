// SPDX-License-Identifier: GPL-3.0-only

//! The Undo list while the profile runs and while a settings dialog is open (04 S49, S103; 16 S84, S93, S96).

use super::*;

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
