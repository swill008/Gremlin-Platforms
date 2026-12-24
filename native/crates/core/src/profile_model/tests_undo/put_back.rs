// SPDX-License-Identifier: GPL-3.0-only

//! What a step names and puts back: the modes whose bindings reach its boxes, a page's Discard, no loose connection (05 S40; 16 S90), an unfinished box, the program-driven capture (13 S188) and a box put back as another object.

use super::*;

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

/// 16 S90; 05 S40, S39: Undo never leaves a connection to a box that isn't there. A box the
/// control API connected to after the step that added it stays, with the connection; a
/// connection a step would put back to a box the API deleted since is not put back. Each
/// refused step stays: "Add b" plays once the API's connection to b is taken back, and
/// "Disconnect" still can't (c is gone). Fails on the old code: each refused step was dropped.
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
    assert_eq!(lists(&m), kept);
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add b"), "it stays");
    // The API's connection to b taken back: "Add b" plays.
    assert!(remove_connection(&mut m.doc.library[0], "ab"));
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("b").is_none());
    let kept = lists(&m);
    assert_eq!(m.binding_undo(), refused, "Disconnect: c is gone");
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Disconnect"),
        "it stays"
    );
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

/// 13 S70, S188; 16 S91, as the lead scoped it (B1): the control API journal's Undo and Redo
/// (`play_journal_change`, as `api_journal.rs` plays a step) take away only what the step
/// itself took away, or a box a mode delete pruned out of it. The API step connects d to c, a box
/// from outside the step (in the profile, held by nothing before it): its Undo takes the
/// connection away and leaves c as it was before the step; its Redo puts the connection back.
/// Fails on 96dcbbfb3's let-go: the Undo took c away too.
#[test]
fn an_api_undo_leaves_a_box_from_outside_the_step_as_it_was() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("d"));
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    m.group_mut(STICK).push(one);
    m.sync();
    // c comes from outside the step: in the profile, held by nothing.
    m.doc.library.push(a_box("c"));
    let ((), mut change) = m.capture_change(|m| {
        add_connection(&mut m.doc.library[0], "d-c", OUT, "c", None);
    });
    let to = |m: &ProfileModel| -> Vec<String> {
        connections_of(m.doc.action("d").unwrap())
            .into_iter()
            .map(|c| c.to)
            .collect()
    };
    assert_eq!(m.play_journal_change(&mut change, true), Ok(()));
    assert!(to(&m).is_empty());
    assert_eq!(
        m.doc.action("c").cloned(),
        Some(a_box("c")),
        "as before the step"
    );
    assert_eq!(m.play_journal_change(&mut change, false), Ok(()));
    assert_eq!(to(&m), ["c"]);
}

/// B1, the API variant of the regression (review-undo-four F2b): the person connects d to c,
/// then the API disconnects s2 from c (one journal step). The person's Undo takes d's connection
/// away and leaves c (no mode delete pruned it), so the API's Undo, which puts s2's connection
/// back, plays. Fails on 96dcbbfb3's let-go: the person's Undo took c, and the API's Undo was
/// refused for good.
#[test]
fn an_api_step_that_reconnects_a_box_still_plays_after_the_person_s_undo() {
    let mut m = ProfileModel::new();
    m.doc.library.extend([a_box("d"), a_box("c")]);
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    let two = Input {
        bindings: vec![a_start("s2", &["c"])],
        ..an_input(2, "Default", "two")
    };
    m.group_mut(STICK).extend([one, two]);
    m.sync();
    m.record_step(
        StepPlace::FlowEditor,
        StepKind::Wiring,
        "Connect d to c",
        |m| {
            add_connection(&mut m.doc.library[0], "d-c", OUT, "c", None);
            Ok(())
        },
    )
    .unwrap();
    let (done, mut api) = m.capture_change(|m| m.disconnect("s2-c"));
    done.unwrap();
    assert_eq!(m.binding_undo(), MODEL);
    assert!(m.doc.action("c").is_some(), "c stays");
    assert_eq!(m.play_journal_change(&mut api, true), Ok(()));
    let start = &m.inputs().nth(1).unwrap().bindings[0];
    let to: Vec<&str> = start.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(to, ["c"], "s2 connects to c again");
}

/// The lead's shape (an API bindings.add of d -> c plus c, then undo with scope api): the step
/// adds c and d's connection to it together, so c is one of the change's own boxes. Undo takes
/// both away and Redo puts both back. A pin: it passes on the code before too, because the
/// change itself holds c (the journal's Undo always took it away).
#[test]
fn an_api_undo_of_an_added_box_and_its_connection_takes_both_and_redo_puts_both_back() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("d"));
    let one = Input {
        bindings: vec![a_start("s1", &["d"])],
        ..an_input(1, "Default", "one")
    };
    m.group_mut(STICK).push(one);
    m.sync();
    let ((), mut change) = m.capture_change(|m| {
        m.doc.library.push(a_box("c"));
        add_connection(&mut m.doc.library[0], "d-c", OUT, "c", None);
    });
    assert_eq!(m.play_journal_change(&mut change, true), Ok(()));
    assert!(connections_of(m.doc.action("d").unwrap()).is_empty());
    assert!(m.doc.action("c").is_none());
    assert_eq!(m.play_journal_change(&mut change, false), Ok(()));
    assert_eq!(connections_of(m.doc.action("d").unwrap()).len(), 1);
    assert!(m.doc.action("c").is_some());
}

/// N6 (review-undo-four): a refused write's rollback (`play_change`: the API's and the plugin
/// Applier's) gives a box it had taken away back as the same object, with its generation, as
/// `record_step`'s own rollback does (U2-1): the write never happened. Fails on the code before:
/// `play_change` played an Undo, so the box came back as a new object.
#[test]
fn a_refused_write_s_rollback_gives_a_box_back_its_object_generation() {
    let mut m = ProfileModel::new();
    m.doc.library.push(a_box("a"));
    m.new_object("a");
    let had = m.object_generation("a");
    let ((), change) = m.capture_change(|m| m.delete_action("a"));
    assert!(m.doc.action("a").is_none());
    assert_eq!(m.play_change(&change, true), Ok(()));
    assert!(m.doc.action("a").is_some());
    assert_eq!(m.object_generation("a"), had);
}
