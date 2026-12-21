// SPDX-License-Identifier: GPL-3.0-only

//! CHECK-BC finding B (J3-SMOKE2): a Map to vJoy shared by inputs of different types (the
//! golden's `7073f0f2`: an axis action under Axis Delta's "Positive change", Merge Axis'
//! output and a Button's root) is shown by its pane as `vJoy 1 / Button 3`, and OK then saves
//! it as a button. The old program does the same: the pane's `MapToVjoyAction.qml` starts the vJoy
//! picker with `actionBehavior` (button, for an action inside Axis Delta), the picker answers
//! `selectionChanged(1, "button", 3)`, the QML writes `vjoyInputType = "button"` into the
//! pane's copy and OK carries it to the shared action. The old program's run of these steps (a real
//! `VJoySelector.qml` over the real `OutputModuleDevices`, then `Library.draft` / `commit`
//! over `actions_all.xml`) saved the action as `button`, `button-inverted` False, with the
//! axis mode and scaling left out. Matches the old program: nothing here is a Rust-only change.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::sync::Arc;

use serde_json::{json, Map};

use gremlin_core::event::InputType;
use gremlin_core::profile_model::{
    actions::et_tostring, CommitAt, InputKey, LoadContext, ProfileModel,
};

use super::fields::{write, WriteCx};

const ACTIONS_ALL: &str = include_str!("../../../../../test/golden_files/profile/actions_all.xml");
const SHARED_VJOY: &str = "7073f0f2-99f8-5a73-9d3d-6369514a9ea7";

fn load() -> ProfileModel {
    let ctx = LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    };
    ProfileModel::load(ACTIONS_ALL, None, &ctx).unwrap()
}

fn text_of(model: &ProfileModel, id: &str) -> String {
    et_tostring(model.action(id).unwrap())
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("> <", "><")
}

/// Opening the pane and pressing OK, with no field touched, leaves the action as it was.
#[test]
fn ok_with_no_edit_keeps_the_shared_action_as_read() {
    let mut model = load();
    let before = text_of(&model, SHARED_VJOY);
    assert!(before.contains("<value>axis</value>"), "{before}");
    let key = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickAxis,
        1,
        "Default",
    );
    let draft = model.open_draft(Some(&key), None, None, false).unwrap();
    model.commit(draft, &key, CommitAt::Own).unwrap();
    assert_eq!(text_of(&model, SHARED_VJOY), before);
}

/// The pane's picker wrote `vjoyInputType = "button"` (as the old program's does): OK saves a button
/// with `button-inverted` False and no axis mode or scaling, as the old program's run did.
#[test]
fn the_pickers_button_type_is_carried_by_ok_as_python_does() {
    let mut model = load();
    let key = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickAxis,
        1,
        "Default",
    );
    let draft = model.open_draft(Some(&key), None, None, false).unwrap();
    let copy = model
        .library()
        .iter()
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .find(|id| model.draft(draft).unwrap().original_of(id) == Some(SHARED_VJOY))
        .expect("the pane copy of the shared action");
    // The editor model's write (`simple_write`) of what the QML assigned.
    let first_mode = model.first_mode();
    let ids: std::collections::HashSet<String> = model
        .library()
        .iter()
        .filter_map(|a| a.attribute("id").map(str::to_owned))
        .collect();
    let has = |id: &str| ids.contains(id);
    let cx = WriteCx {
        first_mode: &first_mode,
        has_action: &has,
    };
    let mut values = Map::new();
    values.insert("vjoy_input_type".into(), json!("button"));
    let (new, _kept, _released, error) = write(
        model.rules(),
        "map-to-vjoy",
        model.action(&copy).unwrap(),
        &[],
        &values,
        &cx,
    );
    assert!(error.is_none());
    model.edit_action(&copy, |a| *a = new);
    model.commit(draft, &key, CommitAt::Own).unwrap();
    let after = text_of(&model, SHARED_VJOY);
    assert!(
        after.contains("<name>vjoy-input-type</name><value>button</value>"),
        "{after}"
    );
    assert!(after.contains("<name>button-inverted</name><value>False</value>"));
    assert!(!after.contains("axis-scaling") && !after.contains("axis-mode"));
}
