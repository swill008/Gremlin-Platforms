// SPDX-License-Identifier: GPL-3.0-only

//! New Mode... from a box (edit-on-chart contract 3.4, 5.2; picture C-7). The first test fails on
//! the old code: there is no `make_mode_for_box`. The second is the guard of the lead's pure move
//! (`note_made_mode`, 2.3): it passes on the old code.

use std::collections::BTreeMap;

use super::undo_list::{StepKind, StepPlace, UndoOutcome};
use super::*;
use crate::action_library::read_gflow;
use crate::action_registry;
use crate::flow_insert::{InsertAt, InsertChoices, MADE_MODES_GO_UNDER};

const STICK: &str = "11111111-1111-4111-8111-111111111111";
const MODEL: std::result::Result<Option<UndoOutcome>, Refusal> = Ok(Some(UndoOutcome::Model));

/// A Change Mode box `cm` to `mode`.
fn change_mode(mode: &str) -> String {
    format!(
        "<action id=\"cm\" type=\"change-mode\"><property type=\"string\"><name>change-type</name>\
         <value>Switch</value></property><target-mode><property type=\"string\"><name>name</name>\
         <value>{mode}</value></property></target-mode></action>"
    )
}

/// Default and Combat (Combat at the top); Button 4 in Default has the start `s4` into `cm`, a
/// Change Mode to Combat.
fn model() -> ProfileModel {
    let text = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>4</input-id>\
         <binding id=\"s4\"><behavior>button</behavior><connect id=\"c4\" to=\"cm\"/></binding>\
         </input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings>\
         <library>{}</library><modes><mode>Default</mode><mode>Combat</mode>\
         </modes><scripts/><devices/></profile>",
        change_mode("Combat")
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap()
}

fn target_of(m: &ProfileModel) -> Option<String> {
    let action = m.document().action("cm")?;
    let entry = action.child("target-mode")?;
    entry
        .elements()
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("name"))
        .and_then(|p| p.child("value").and_then(Element::text))
}

fn parent(m: &ProfileModel, name: &str) -> Option<Option<String>> {
    m.mode_list()
        .iter()
        .find(|mode| mode.name == name)
        .map(|mode| mode.parent.clone())
}

/// The registry with Change Mode declaring the modes its targets name (the actions crate's
/// reader; core's golden table declares none), so a box that names a mode keeps it.
fn with_change_mode_targets<R>(f: impl FnOnce() -> R) -> R {
    fn targets(action: &Element) -> Vec<String> {
        action
            .elements()
            .filter(|e| e.tag == "target-mode")
            .flat_map(Element::elements)
            .filter(|p| p.child("name").and_then(Element::text).as_deref() == Some("name"))
            .filter_map(|p| p.child("value").and_then(Element::text))
            .collect()
    }
    let declarations = action_registry::all()
        .iter()
        .cloned()
        .map(|mut d| {
            if d.tag == "change-mode" {
                d.modes = Some(targets);
            }
            d
        })
        .collect();
    action_registry::with_declarations(declarations, f)
}

/// C-7, 16 S325: New Mode... "Patrol" from the box, in one step with the box's change, is made at
/// the top (no parent, though the profile has Default) and the profile shows changed. Undo takes
/// the box back first: only then does nothing name Patrol, so the mode goes too (a mode a box
/// still names stays, `take_made_modes_out`). Redo puts the mode back first, then the box.
#[test]
fn a_box_mode_is_made_at_the_top_and_undone_after_the_box() {
    with_change_mode_targets(|| {
        let mut m = model();
        let before = m.xml_text();
        let edits = m.edit_count();
        let draft = m.open_box_draft("cm").unwrap();
        m.set_draft_settings(draft, parse_element(&change_mode("Patrol")).unwrap());
        m.record_step(
            StepPlace::FlowEditor,
            StepKind::Settings,
            "New mode Patrol",
            |m| {
                m.make_mode_for_box("Patrol")?;
                m.commit_box_draft(draft)
            },
        )
        .unwrap();
        assert_eq!(parent(&m, "Patrol"), Some(None), "made at the top");
        assert_eq!(target_of(&m).as_deref(), Some("Patrol"));
        assert!(m.edit_count() > edits, "the profile shows changed");
        let after = m.xml_text();
        assert_eq!(m.binding_undo(), MODEL);
        assert_eq!(
            target_of(&m).as_deref(),
            Some("Combat"),
            "the box went back"
        );
        assert!(!m.mode_exists("Patrol"), "then the mode");
        assert_eq!(m.xml_text(), before);
        assert_eq!(m.binding_redo(), MODEL);
        assert_eq!(parent(&m, "Patrol"), Some(None));
        assert_eq!(target_of(&m).as_deref(), Some("Patrol"));
        assert_eq!(m.xml_text(), after);
        // Refused while the profile is running: nothing made.
        m.set_edit_lock(Some(Box::new(|| true)));
        assert_eq!(m.make_mode_for_box("Watch"), Err(Refusal::running()));
        assert!(!m.mode_exists("Watch"));
    });
}

/// The guard of the lead's pure move (`note_made_mode`): an insert still puts a mode its flow
/// brings under `MADE_MODES_GO_UNDER`, and its Undo and Redo take it back and put it back there.
#[test]
fn the_made_modes_record_is_unchanged_for_an_insert() {
    let golden = include_str!("../../../../../test/golden_files/flows/short_long_press.gflow");
    let flow = read_gflow(golden).unwrap().0;
    let mut m = model();
    let at = InsertAt::Control {
        key: InputKey::new(STICK, InputType::JoystickButton, 4, "Default"),
    };
    let choices = InsertChoices {
        make_modes: vec!["Landing".to_owned()],
        ..InsertChoices::default()
    };
    m.record_step(StepPlace::FlowEditor, StepKind::Wiring, "Insert", |m| {
        m.make_modes_for_insert(&choices.make_modes)?;
        let copied = m.copy_for_insert(&flow, &choices, &BTreeMap::new(), &at);
        m.insert_flow(copied, &at)
    })
    .unwrap();
    let under = Some(Some(MADE_MODES_GO_UNDER.to_owned()));
    assert_eq!(parent(&m, "Landing"), under);
    assert_eq!(m.binding_undo(), MODEL);
    assert!(!m.mode_exists("Landing"));
    assert_eq!(m.binding_redo(), MODEL);
    assert_eq!(parent(&m, "Landing"), under);
}
