// SPDX-License-Identifier: GPL-3.0-only

//! A profile change and a page's layout in one step (`record_step_with_page`), and the Discard of one device's layout.

use super::*;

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

/// 06 S83; 16 S90; 05 S39: a combined step plays nothing when one half can't be put back. When
/// its page has no restore the profile is left as it is and the step is dropped (contract 3.5).
/// When its input was changed since, the restore isn't called and the step stays, so it plays
/// once the outside change is taken back. Fails on the old code: the second step was dropped
/// too.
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
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add a"), "dropped");
    let seen = Arc::new(Mutex::new(Vec::new()));
    m.set_page_restore(keyboard, Some(restore_into(&seen)));
    add_key(&mut m, 2);
    "api".clone_into(&mut m.groups[0].1[1].action_name);
    assert_eq!(m.binding_undo(), cant, "changed since");
    assert!(lock(&seen).is_empty());
    let name = m.input(&key(2, "Default")).map(|i| i.action_name.clone());
    assert_eq!(name.as_deref(), Some("api"));
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Add key"),
        "it stays"
    );
    "key".clone_into(&mut m.groups[0].1[1].action_name);
    assert_eq!(m.binding_undo(), page(keyboard));
    assert!(m.input(&key(2, "Default")).is_none());
    assert_eq!(*lock(&seen), [json!(2)]);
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
