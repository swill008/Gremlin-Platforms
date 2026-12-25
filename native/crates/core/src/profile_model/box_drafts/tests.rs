// SPDX-License-Identifier: GPL-3.0-only

//! The box drafts of a settings dialog (05 S21, S22, S24, S26, S27, S63; 16 S6, S23, S53, S84,
//! S87, S98; 13 S68). The model is built from a version 17 text straight from the file reader,
//! so the tests hold whatever the loader adds. Every test fails on the old code: a draft was a
//! pane's copy of a whole input (`open_draft`, `commit`), there were no box drafts
//! (`open_box_draft`, `commit_box_draft`, `box_drafts_have_edits`, `item_input`), and the
//! fingerprint held every attribute and child, places included.

use std::result::Result;

use super::*;
use crate::action_registry::{with_declarations, ActionDeclaration, Heading, Points};
use crate::flow::xml::{connections_of, lane_of, place_of};
use crate::flow::Place;
use crate::profile_model::refusal::PROFILE_RUNNING;
use crate::profile_model::undo_list::{StepKind, StepPlace};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const START_1: &str = "51000000-0000-4000-8000-000000000001";
const START_2: &str = "51000000-0000-4000-8000-000000000002";
const START_3: &str = "51000000-0000-4000-8000-000000000003";
const TEMPO: &str = "b0000000-0000-4000-8000-000000000001";
const VJOY: &str = "b0000000-0000-4000-8000-000000000002";
const SOUND: &str = "b0000000-0000-4000-8000-000000000003";
const LANED: &str = "b0000000-0000-4000-8000-000000000004";
const OTHER: &str = "b0000000-0000-4000-8000-000000000005";
const CHAIN: &str = "b0000000-0000-4000-8000-000000000006";

fn property(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn input(n: u32, starts: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{n}</input-id>{starts}</input>"
    )
}

fn start(id: &str, to: &[(&str, &str)]) -> String {
    let connects: String = to
        .iter()
        .map(|(connection, to)| format!("<connect id=\"{connection}\" to=\"{to}\"/>"))
        .collect();
    format!("<binding id=\"{id}\"><behavior>button</behavior>{connects}</binding>")
}

fn sound(id: &str, file: &str, rest: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"play-sound\">{}{}{rest}</action>",
        property("string", "action-label", ""),
        property("string", "filename", file)
    )
}

/// Button 1: its start to a Tempo (short to Map to vJoy, long to Play Sound) and a Play Sound in
/// its lane; button 2: its start to the same Map to vJoy; button 3: its start to a box of its own.
fn profile_text() -> String {
    let inputs = [
        input(1, &start(START_1, &[("c1", TEMPO)])),
        input(2, &start(START_2, &[("c2", VJOY)])),
        input(3, &start(START_3, &[("c3", OTHER)])),
    ]
    .concat();
    let tempo = format!(
        "<action id=\"{TEMPO}\" type=\"tempo\">{}{}<place x=\"220\" y=\"120\"/>\
         <connect id=\"c4\" point=\"short\" to=\"{VJOY}\"/>\
         <connect id=\"c5\" point=\"long\" to=\"{SOUND}\"/></action>",
        property("string", "action-label", "Fire"),
        property("float", "delay", "0.5"),
    );
    let vjoy = format!(
        "<action id=\"{VJOY}\" type=\"map-to-vjoy\">{}{}{}{}</action>",
        property("int", "vjoy-device-id", "1"),
        property("string", "vjoy-input-type", "button"),
        property("int", "vjoy-input-id", "5"),
        property("string", "action-label", ""),
    );
    let library = [
        tempo,
        vjoy,
        sound(SOUND, "x.wav", ""),
        sound(
            LANED,
            "y.wav",
            &format!("<lane mode=\"Default\" binding=\"{START_1}\"/>"),
        ),
        sound(OTHER, "z.wav", ""),
    ]
    .concat();
    full(&inputs, &library)
}

fn full(inputs: &str, library: &str) -> String {
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>{library}</library>\
         <modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    )
}

/// A model holding the profile exactly as the file reader gives it.
fn model_of(text: &str) -> ProfileModel {
    let profile = crate::profile_xml::read(text).unwrap();
    let mut m = ProfileModel::new();
    m.doc.library = profile.library;
    for input in profile.inputs {
        let device = input.device_id.clone();
        m.group_mut(&device).push(input);
    }
    m.sync();
    m
}

fn model() -> ProfileModel {
    model_of(&profile_text())
}

fn key(n: i64) -> InputKey {
    InputKey::new(STICK, InputType::JoystickButton, n, "Default")
}

/// `settings` with its property `name` set to `value`.
fn with_value(settings: &Element, name: &str, value: &str) -> Element {
    let mut out = settings.clone();
    for node in &mut out.children {
        let Node::Element(p) = node else { continue };
        if p.tag == "property" && p.child("name").and_then(Element::text).as_deref() == Some(name) {
            for inner in &mut p.children {
                if let Node::Element(v) = inner {
                    if v.tag == "value" {
                        v.set_text(value);
                    }
                }
            }
        }
    }
    out
}

fn value_of(m: &ProfileModel, id: &str, name: &str) -> String {
    m.doc
        .action(id)
        .unwrap()
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default()
}

/// The draft's settings with one property changed: the dialog's edit.
fn edit_draft(m: &mut ProfileModel, draft: DraftId, name: &str, value: &str) {
    let changed = with_value(m.draft_settings(draft).unwrap(), name, value);
    m.set_draft_settings(draft, changed);
}

fn outdated() -> Result<bool, Refusal> {
    Err(Refusal(DRAFT_OUTDATED.to_owned()))
}

#[test]
fn moving_boxes_while_a_draft_is_open_still_lets_ok_through() {
    // 16 S53, S98; 05 S194: a place is not part of what OK compares, and OK writes only settings.
    let mut m = model();
    let draft = m.open_box_draft(TEMPO).unwrap();
    edit_draft(&mut m, draft, "action-label", "Shoot");
    let moved = [
        (TEMPO, Place { x: 400, y: 80 }),
        (SOUND, Place { x: 600, y: 200 }),
    ];
    m.move_boxes(&moved).unwrap();
    assert_eq!(m.commit_box_draft(draft), Ok(true));
    assert_eq!(value_of(&m, TEMPO, "action-label"), "Shoot");
    let tempo = m.doc.action(TEMPO).unwrap();
    assert_eq!(place_of(tempo), Some(Place { x: 400, y: 80 }));
    assert_eq!(connections_of(tempo).len(), 2, "OK keeps the connections");
    assert!(m.draft_box(draft).is_none(), "OK closes the draft");
}

#[test]
fn a_change_elsewhere_to_the_boxs_inputs_refuses_ok() {
    // 16 S87; 05 S194: the same box changed from another window.
    let mut m = model();
    let draft = m.open_box_draft(TEMPO).unwrap();
    edit_draft(&mut m, draft, "action-label", "Shoot");
    let elsewhere = with_value(
        &flow::settings_of(m.doc.action(TEMPO).unwrap()),
        "delay",
        "0.8",
    );
    m.set_box_settings(TEMPO, &elsewhere).unwrap();
    assert_eq!(m.commit_box_draft(draft), outdated());
    assert_eq!(m.draft_box(draft), Some(TEMPO), "the dialog stays open");
    assert_eq!(value_of(&m, TEMPO, "action-label"), "Fire");

    // Another box the same input reaches.
    let mut m = model();
    let draft = m.open_box_draft(TEMPO).unwrap();
    edit_draft(&mut m, draft, "action-label", "Shoot");
    let elsewhere = with_value(
        &flow::settings_of(m.doc.action(SOUND).unwrap()),
        "filename",
        "other.wav",
    );
    m.set_box_settings(SOUND, &elsewhere).unwrap();
    assert_eq!(m.commit_box_draft(draft), outdated());

    // A box of an input that doesn't reach it: OK goes through.
    let mut m = model();
    let draft = m.open_box_draft(SOUND).unwrap();
    edit_draft(&mut m, draft, "filename", "new.wav");
    let elsewhere = with_value(
        &flow::settings_of(m.doc.action(OTHER).unwrap()),
        "filename",
        "w.wav",
    );
    m.set_box_settings(OTHER, &elsewhere).unwrap();
    assert_eq!(m.commit_box_draft(draft), Ok(true));
    assert_eq!(value_of(&m, SOUND, "filename"), "new.wav");
}

#[test]
fn ok_with_nothing_changed_makes_no_step_and_a_change_makes_one() {
    // 05 S22, S24: OK is one Undo step, and no step when nothing changed.
    let mut m = model();
    let draft = m.open_box_draft(TEMPO).unwrap();
    let ok = |m: &mut ProfileModel, d: DraftId| {
        m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "Edit Tempo",
            |m| m.commit_box_draft(d),
        )
    };
    assert_eq!(ok(&mut m, draft), Ok(false));
    assert_eq!(m.binding_undo_label(), None);
    assert!(m.draft_box(draft).is_none());

    let draft = m.open_box_draft(TEMPO).unwrap();
    edit_draft(&mut m, draft, "action-label", "Shoot");
    assert_eq!(ok(&mut m, draft), Ok(true));
    assert_eq!(m.binding_undo_label().as_deref(), Some("Edit Tempo"));
    m.binding_undo().unwrap();
    assert_eq!(value_of(&m, TEMPO, "action-label"), "Fire");
}

/// The Chain's points from its `steps` setting ("1".."n"), as `actions/chain.rs` declares them.
fn chain_steps(settings: &Element) -> Vec<String> {
    let steps = settings
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("steps"))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .and_then(|t| t.trim().parse::<u32>().ok())
        .unwrap_or(1);
    (1..=steps).map(|n| n.to_string()).collect()
}

fn chain_declaration() -> ActionDeclaration {
    ActionDeclaration {
        tag: "chain",
        name: "Chain",
        short_name: "",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::FromSettings {
            set: "steps",
            names: chain_steps,
        },
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Runs its steps in turn, one per press.",
        form: "action_plugins/chain/ChainAction.qml",
        icon: "",
        modes: None,
        box_values: &[],
    }
}

#[test]
fn fewer_chain_steps_remove_the_connections_of_the_steps_that_went_in_the_same_step() {
    // 16 S23: the commit removes the connections of the points that went; the box a removed
    // connection reached stays (16 S8, S9), and Undo puts it all back as one step.
    with_declarations(vec![chain_declaration()], || {
        let inputs = input(1, &start(START_1, &[("c1", CHAIN)]));
        let chain = format!(
            "<action id=\"{CHAIN}\" type=\"chain\">{}{}\
             <connect id=\"c2\" point=\"1\" to=\"{SOUND}\"/>\
             <connect id=\"c3\" point=\"2\" to=\"{SOUND}\"/>\
             <connect id=\"c4\" point=\"3\" to=\"{OTHER}\"/></action>",
            property("string", "action-label", ""),
            property("int", "steps", "3"),
        );
        let library = [chain, sound(SOUND, "x.wav", ""), sound(OTHER, "z.wav", "")].concat();
        let mut m = model_of(&full(&inputs, &library));
        let draft = m.open_box_draft(CHAIN).unwrap();
        edit_draft(&mut m, draft, "steps", "2");
        let done = m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "Edit Chain",
            |m| m.commit_box_draft(draft),
        );
        assert_eq!(done, Ok(true));
        let points: Vec<String> = connections_of(m.doc.action(CHAIN).unwrap())
            .into_iter()
            .map(|c| c.point)
            .collect();
        assert_eq!(points, ["1", "2"]);
        let other = m.doc.action(OTHER).expect("the box after stays");
        assert!(lane_of(other).is_some(), "with its lane");
        m.binding_undo().unwrap();
        let back = connections_of(m.doc.action(CHAIN).unwrap());
        assert_eq!(back.len(), 3, "one step: Undo puts every connection back");
        assert_eq!(value_of(&m, CHAIN, "steps"), "3");
    });
}

#[test]
fn has_edits_only_after_a_change_and_discard_leaves_the_profile_as_it_was() {
    // 13 S68 (`settings_open`); 05 S26, S27; 16 S84 (Undo and Redo wait while a dialog is open).
    let mut m = model();
    let before = m.xml_text();
    let first = m.open_box_draft(TEMPO).unwrap();
    let second = m.open_box_draft(SOUND).unwrap();
    assert!(first.number() >= 1);
    assert_eq!(DraftId::from_number(second.number()), second);
    assert!(m.settings_open);
    assert!(!m.box_drafts_have_edits());
    let same = m.draft_settings(first).unwrap().clone();
    m.set_draft_settings(first, same);
    assert!(!m.box_drafts_have_edits(), "the same settings are no edit");
    edit_draft(&mut m, first, "action-label", "Shoot");
    assert!(m.box_drafts_have_edits());
    assert_eq!(m.xml_text(), before, "nothing reaches the box until OK");
    m.discard_box_draft(first);
    assert!(!m.box_drafts_have_edits());
    assert!(m.settings_open, "another dialog is still open");
    m.discard_box_draft(second);
    assert!(!m.settings_open);
    assert_eq!(m.xml_text(), before);
    assert_eq!(m.draft_settings(first), None);
}

#[test]
fn item_input_of_a_box_draft_is_the_input_of_the_first_start_that_reaches_it() {
    // 16 S6: a box works as what reaches it; Map to vJoy is reached by button 1 (through the
    // Tempo) and button 2, and button 1's start comes first.
    let mut m = model();
    let draft = m.open_box_draft(VJOY).unwrap();
    let found = m.item_input(&ItemRef::Draft(draft)).unwrap();
    assert_eq!(found.input_id, "1");
    let laned = m.open_box_draft(LANED).unwrap();
    assert!(m.item_input(&ItemRef::Draft(laned)).is_none());
    let two = m.item_input(&ItemRef::Input(key(2))).unwrap();
    assert_eq!(two.bindings[0].id, START_2);
    m.discard_box_draft(draft);
    assert!(m.item_input(&ItemRef::Draft(draft)).is_none());
    assert_eq!(m.shared_with(VJOY, Some(&ItemRef::Input(key(1)))), [key(2)]);
}

#[test]
fn ok_is_refused_while_the_profile_is_running_and_the_dialog_stays_open() {
    // 04 S49: the one sentence; the draft is kept for after the Run.
    let mut m = model();
    let draft = m.open_box_draft(TEMPO).unwrap();
    edit_draft(&mut m, draft, "action-label", "Shoot");
    m.set_edit_lock(Some(Box::new(|| true)));
    assert_eq!(
        m.commit_box_draft(draft),
        Err(Refusal(PROFILE_RUNNING.to_owned()))
    );
    assert_eq!(m.draft_box(draft), Some(TEMPO));
    m.set_edit_lock(None);
    assert_eq!(m.commit_box_draft(draft), Ok(true));
}

#[test]
fn a_draft_of_no_box_or_a_closed_draft_is_refused() {
    let mut m = model();
    assert_eq!(
        m.open_box_draft(START_1),
        Err(Refusal(NO_BOX.to_owned())),
        "a start is not a box: its settings are edited at once"
    );
    let draft = m.open_box_draft(TEMPO).unwrap();
    m.discard_box_draft(draft);
    assert_eq!(
        m.commit_box_draft(draft),
        Err(Refusal(DRAFT_CLOSED.to_owned()))
    );
}

/// 13 S58 (4), S68; 05 S21; 15 S9; 16 S85: "a box's settings dialog has edits not applied" is
/// one fact, the model's: an open box draft with edits, or a control box dialog holding edits.
/// Fails on the old code: there was no `settings_have_edits` and no held store in the model
/// (the control box's held edits were an editor's flag the model never saw).
#[test]
fn settings_have_edits_counts_box_drafts_and_held_control_box_edits() {
    let mut m = model();
    assert!(!m.settings_have_edits(), "no dialog open");
    m.set_held_edits(7, true);
    assert!(m.settings_have_edits(), "a control box dialog holds edits");
    m.set_held_edits(9, true);
    m.set_held_edits(7, false);
    assert!(
        m.settings_have_edits(),
        "the other dialog still holds edits"
    );
    m.set_held_edits(9, false);
    assert!(!m.settings_have_edits(), "nothing held");
    m.set_held_edits(9, false);
    assert!(!m.settings_have_edits(), "clearing twice is no edit");
    let draft = m.open_box_draft(TEMPO).unwrap();
    assert!(!m.settings_have_edits(), "a draft as its box is");
    edit_draft(&mut m, draft, "action-label", "Shoot");
    assert!(m.settings_have_edits(), "a box draft with edits");
    m.set_held_edits(3, true);
    m.discard_box_draft(draft);
    assert!(m.settings_have_edits(), "the held edits outlive the draft");
    m.set_held_edits(3, false);
    assert!(!m.settings_have_edits());
}

/// 05 S36, 16 S84: Undo and Redo wait while a settings dialog is OPEN, edits or not: the model
/// says so (`settings_open`) for a draft with nothing changed in it, which is no edit
/// (`settings_have_edits`). Fails on the old code: the model had no `settings_open` to read.
#[test]
fn settings_open_is_true_while_a_dialog_is_open_with_no_edits() {
    let mut m = model();
    assert!(!m.settings_open());
    let draft = m.open_box_draft(TEMPO).unwrap();
    assert!(m.settings_open(), "a dialog is open");
    assert!(!m.settings_have_edits(), "nothing changed in it");
    m.discard_box_draft(draft);
    assert!(!m.settings_open());
}
