// SPDX-License-Identifier: GPL-3.0-only

//! The row calls (3.16; 16 S134, S135, S147, S149) over the fake page. Each fails on today's
//! code: there is no `edit_in_flow`, `insert_kinds` or `insert_item` (the pages opened the
//! action pane instead).

use std::cell::RefCell;
use std::rc::Rc;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::normalize_uuid;
use serde_json::{json, Value};

use super::super::{ControlLayout, InputKey, ProfileAccess};
use crate::binding_pages::testkit::{FakePage, Log};

const GUID: &str = "{AABBCCDD-0000-4000-8000-000000000001}";

fn page(extra: Value) -> ControlLayout<FakePage> {
    let mut setup = json!({
        "guid": GUID,
        "groups": [],
        "modes": ["Default", "Combat"],
        "items": [
            {"kind": "button", "id": 3, "system_name": "Button 3", "row_title": "Button 3", "choice_label": "Button 3"},
            {"kind": "axis", "id": 1, "system_name": "X Axis", "row_title": "X Axis", "choice_label": "X Axis"},
        ],
        "inputs": [],
    });
    for (k, v) in extra.as_object().into_iter().flatten() {
        setup[k] = v.clone();
    }
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(FakePage::new(&setup, log));
    m.rebuild();
    m
}

fn row_of(m: &ControlLayout<FakePage>, key: &str) -> usize {
    m.rows().iter().position(|r| r.key == key).unwrap()
}

fn starts(m: &ControlLayout<FakePage>, kind: InputType, id: i64) -> usize {
    let key = InputKey {
        device: GUID.into(),
        kind,
        id,
        mode: m.mode().to_owned(),
    };
    m.page.start_count(&key)
}

/// 16 S134: Insert on a control with no binding makes the binding and the box as ONE step
/// "Insert <action>"; a second Insert connects after the first.
#[test]
fn insert_item_adds_one_step_and_makes_the_binding() {
    crate::binding_pages::testkit::ensure_registry();
    let mut m = page(json!({}));
    let row = row_of(&m, "parent:button:3");
    let pushed = m.page.undo.pushed;
    assert_eq!(m.insert_item(row, "tempo"), "");
    assert_eq!(m.page.undo.pushed, pushed + 1, "one step");
    assert_eq!(m.undo_tip(), "Undo Insert Tempo");
    assert_eq!(
        starts(&m, InputType::JoystickButton, 3),
        1,
        "the binding was made"
    );
    assert_eq!(m.insert_item(row, "tempo"), "");
    assert_eq!(
        starts(&m, InputType::JoystickButton, 3),
        1,
        "the same binding"
    );
    let leaves = m.page.inputs[0].seqs[0]["leaves"].as_array().unwrap().len();
    assert_eq!(leaves, 2, "connected after the first");
    m.undo().unwrap();
    m.undo().unwrap();
    assert_eq!(
        starts(&m, InputType::JoystickButton, 3),
        0,
        "both Inserts undone"
    );
}

/// 13 S121, 16 S147: Insert while the profile is running says so and makes no step.
#[test]
fn insert_item_refused_while_running_says_the_profile_is_running() {
    let mut m = page(json!({}));
    m.page.state.locked = true;
    let row = row_of(&m, "parent:button:3");
    assert_eq!(m.insert_item(row, "tempo"), "The profile is running.");
    assert_eq!(m.page.undo.pushed, 0);
    assert!(m.page.inputs.is_empty());
}

/// 16 S80, S134: a kind that does not fit answers the model's sentence and leaves nothing
/// behind: no input, no step.
#[test]
fn insert_item_refuses_a_kind_that_does_not_fit() {
    let mut m = page(json!({"refuse_insert": ["merge-axis"]}));
    let row = row_of(&m, "parent:button:3");
    assert_eq!(
        m.insert_item(row, "merge-axis"),
        "Not connected: merge-axis doesn't take what arrives."
    );
    assert_eq!(m.page.undo.pushed, 0);
    assert!(
        m.page.inputs.is_empty(),
        "the made input went with the refusal"
    );
}

/// 16 S134, S135: the row's Insert offers what fits the row's own control.
#[test]
fn insert_kinds_follow_the_rows_input_type() {
    let m = page(json!({}));
    let kinds =
        |key: &str| -> Value { serde_json::from_str(&m.insert_kinds(row_of(&m, key))).unwrap() };
    assert_eq!(kinds("parent:button:3")["quick"][0]["tag"], json!("tempo"));
    assert_eq!(
        kinds("parent:axis:1")["quick"][0]["tag"],
        json!("response-curve")
    );
    assert_eq!(m.insert_kinds(row_of(&m, "group:")), "", "a group row");
}

/// R5, 16 S149: Edit in Flow Editor names the normalised device, "<type> <id>" and the shown
/// mode; a group row gives "". Read only, so it works while the profile is running (S147).
#[test]
fn edit_in_flow_names_device_and_control() {
    let mut m = page(json!({}));
    m.set_mode("Combat");
    m.page.state.locked = true;
    let shown: Value =
        serde_json::from_str(&m.edit_in_flow(row_of(&m, "parent:button:3"))).unwrap();
    assert_eq!(
        shown,
        json!({"device": normalize_uuid(GUID), "control": "button 3", "mode": "Combat"})
    );
    assert_eq!(m.edit_in_flow(row_of(&m, "group:")), "");
    assert_eq!(m.edit_in_flow(9999), "");
}

/// L5: the row's Insert reads what the new box needs (a vJoy output) before the step and
/// hands it to the step's insert, so a new Map to vJoy box gets its output.
#[test]
fn insert_from_a_row_gives_a_new_vjoy_box_its_output() {
    let mut m = page(json!({"vjoy_first": 2}));
    let log = m.page.log.clone();
    log.borrow_mut().clear();
    let row = row_of(&m, "parent:button:3");
    assert_eq!(m.insert_item(row, "map-to-vjoy"), "");
    let lines: Vec<String> = log.borrow().clone();
    let read = lines
        .iter()
        .position(|l| l == "profile.new_box_env(map-to-vjoy)")
        .expect("the env was read");
    let made = lines
        .iter()
        .position(|l| l == "profile.insert_item(map-to-vjoy,vjoy=2)")
        .expect("the step got the env");
    assert!(read < made, "{lines:?}");
}

/// 16 S146 (contract D 3.8): `rowInput(row)` is what the row's control passes in the shown mode,
/// as the Action Library's `fits` names it: its first binding's Treat as, else the control's own
/// type; a type outside button, axis and hat, and a group row, give ""
/// (the row drop refuses then). Read only, so it answers while the profile is running. Fails
/// on the base: there is no `row_input` and no `passed_type`.
#[test]
fn row_input_is_what_the_rows_control_passes_in_the_shown_mode() {
    let mut m = page(json!({
        "items": [
            {"kind": "button", "id": 3, "system_name": "Button 3", "row_title": "Button 3", "choice_label": "Button 3"},
            {"kind": "axis", "id": 1, "system_name": "X Axis", "row_title": "X Axis", "choice_label": "X Axis"},
            {"kind": "hat", "id": 2, "system_name": "Hat 2", "row_title": "Hat 2", "choice_label": "Hat 2"},
        ],
        // The first binding's Treat as, by "<type>:<id>:<mode>": X Axis treated as a button in
        // Combat only; Hat 2 passes a type no library item fits.
        "passed": {"axis:1:Combat": "button", "hat:2:Default": "mouse"},
    }));
    let input = |m: &ControlLayout<FakePage>, key: &str| m.row_input(row_of(m, key));
    assert_eq!(input(&m, "parent:button:3"), "button");
    assert_eq!(
        input(&m, "parent:axis:1"),
        "axis",
        "no Treat as in Default: its own type"
    );
    assert_eq!(
        input(&m, "parent:hat:2"),
        "",
        "a type outside button, axis and hat"
    );
    assert_eq!(input(&m, "group:"), "", "a group row");
    assert_eq!(m.row_input(9999), "", "no row");
    m.set_mode("Combat");
    m.page.state.locked = true;
    assert_eq!(
        input(&m, "parent:axis:1"),
        "button",
        "its Treat as in the shown mode"
    );
    assert_eq!(
        input(&m, "parent:hat:2"),
        "hat",
        "no Treat as in Combat: its own type"
    );
}

/// The words `fits` uses, for every input type: a key passes as a button (the Keyboard page's
/// rows); a mouse, a virtual button or an invalid type has none.
#[test]
fn fits_word_names_every_input_type() {
    use super::fits_word;
    assert_eq!(fits_word(InputType::JoystickButton), "button");
    assert_eq!(fits_word(InputType::Keyboard), "button");
    assert_eq!(fits_word(InputType::JoystickAxis), "axis");
    assert_eq!(fits_word(InputType::JoystickHat), "hat");
    assert_eq!(fits_word(InputType::Mouse), "");
    assert_eq!(fits_word(InputType::VirtualButton), "");
    assert_eq!(fits_word(InputType::Invalid), "");
}
