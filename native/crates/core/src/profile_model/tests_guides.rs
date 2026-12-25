// SPDX-License-Identifier: GPL-3.0-only

//! The Flow Editor's ruler guides in the profile (16 S339; D-16-NO-BANDS, answer 16 a: saved
//! with the profile's layout like box places, a guide move is an Undo step and History skips
//! it). Every test fails on the old code: the profile had no guides (`set_guides`,
//! `Profile::guides` and the `<place guide>` entries did not exist).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::*;
use crate::flow::grid::{Axis, Guides};

/// Button 1 (Default) → Smart Toggle, written as the program writes it.
const PROFILE: &str = r#"<profile version="17"><inputs><input>
<device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>
<mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="b1"/></binding></input></inputs>
<settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
<library><action id="b1" type="smart-toggle"/></library>
<modes><mode>Default</mode></modes></profile>"#;

fn model() -> ProfileModel {
    let mut model = ProfileModel::load(PROFILE, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    model
}

fn two_guides() -> Guides {
    Guides::default().added(Axis::X, 400).added(Axis::Y, 160)
}

fn set(model: &mut ProfileModel, label: &str, guides: Guides) {
    model
        .record_step(StepPlace::FlowEditor, StepKind::Move, label, |m| {
            m.set_guides(guides)
        })
        .unwrap();
}

/// A profile with guides writes them as layout entries after the inputs and reads them back.
#[test]
fn guides_are_saved_with_the_layout_and_read_back() {
    let mut m = model();
    set(&mut m, "Add Guide", two_guides());
    let text = m.xml_text();
    let inputs_end = text.find("</inputs>").unwrap();
    let x = text.find(r#"<place guide="x" x="400"/>"#).unwrap();
    let y = text.find(r#"<place guide="y" y="160"/>"#).unwrap();
    assert!(x < y && y < inputs_end, "{text}");
    let back = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    assert_eq!(back.guides(), &two_guides());
    assert_eq!(back.document().inputs, m.document().inputs);
    assert!(
        back.document().free_controls.is_empty(),
        "a guide is no free box"
    );
}

/// A profile saved before guides existed loads with none and is written as it was.
#[test]
fn a_profile_with_no_guides_loads_and_writes_unchanged() {
    let m = model();
    assert!(m.guides().is_empty());
    let text = m.xml_text();
    assert!(!text.contains("guide"), "{text}");
    let again = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    assert_eq!(again.xml_text(), text);
}

/// A guide made, moved or taken away is one Move step that marks the profile changed; Undo
/// puts the guides back as they were and Redo again; the same guides make no step.
#[test]
fn a_guide_change_is_one_undo_step() {
    let mut m = model();
    set(&mut m, "Add Guide", two_guides());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Add Guide"));
    assert!(m.has_unsaved_changes(), "a guide marks the profile changed");
    let moved = two_guides().moved(Axis::X, 0, 480).unwrap();
    set(&mut m, "Move Guide", moved.clone());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Move Guide"));
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.guides(), &two_guides());
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert!(m.guides().is_empty());
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.guides(), &moved);
    let label = m.binding_undo_label();
    set(&mut m, "Move Guide", moved);
    assert_eq!(m.binding_undo_label(), label, "no change, no step");
}

/// 04 S49: a guide is a place, so it changes while the profile is running.
#[test]
fn a_guide_changes_while_the_profile_is_running() {
    let mut m = model();
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    m.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    set(&mut m, "Add Guide", two_guides());
    assert_eq!(m.guides(), &two_guides());
}

/// History skips a guide change: a save of only guides records nothing, a save with a guide
/// change and a binding change records the binding alone (no "Changed the modes" or other
/// section), and `profile.diff` names no difference.
#[test]
fn history_and_diff_skip_a_guide_change() {
    let mut m = model();
    let before = m.xml_text();
    set(&mut m, "Add Guide", two_guides());
    let after = m.xml_text();
    assert_ne!(before, after);
    assert!(crate::history_profile::only_places_changed(
        Some(&before),
        &after
    ));
    let diff = crate::profile_diff::diff_texts(&before, &after).unwrap();
    assert!(
        diff.differences_json().is_empty(),
        "{:?}",
        diff.differences_json()
    );
    let edited = after.replace("smart-toggle", "tempo");
    let names = |_: &str, held: &str| held.to_owned();
    let found = crate::history_profile::changes(Some(&before), &edited, &names);
    let kinds: Vec<&str> = found.iter().map(|c| c.kind.as_str()).collect();
    assert_eq!(kinds, vec!["input"], "{found:?}");
}
