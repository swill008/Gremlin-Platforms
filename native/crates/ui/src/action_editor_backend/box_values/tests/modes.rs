// SPDX-License-Identifier: GPL-3.0-only

//! Change Mode's values (contract 5.3; C-4, C-7; question 4 a).

use serde_json::{json, Value};

use super::super::{ChoiceState, ValueFacts};
use super::{action, profile_text, world};

const BOX: &str = "b0000000-0000-4000-8000-000000000001";

fn text() -> String {
    let mode = action(BOX, "change-mode", &[("string", "change-type", "Switch")]).replace(
        "</action>",
        "<target-mode><property type=\"string\"><name>name</name><value>Combat</value></property></target-mode></action>",
    );
    profile_text(&mode, "", &["Default", "Combat"])
}

/// The mode list is the profile's modes in Manage Modes' own order, Default first, then New Mode... (C-7),
/// Combat ticked; the line is "Switch to Combat"; a pick writes `target_modes`, a mode the profile doesn't have is
/// refused. Fails on the old code: no `value_choices`.
#[test]
fn the_mode_list_ends_with_new_mode() {
    let w = world(&text());
    let facts = ValueFacts::default();
    let h = w.editor(BOX);
    assert_eq!(w.lines(h, &facts), ["Switch to Combat"]);
    let list = w
        .on(h, |cx| cx.backend.value_choices(cx, "target", &facts))
        .unwrap();
    let rows: Vec<(&str, bool, ChoiceState)> = list
        .iter()
        .map(|c| (c.text.as_str(), c.ticked, c.state))
        .collect();
    assert_eq!(
        rows,
        [
            ("Default", false, ChoiceState::Normal),
            ("Combat", true, ChoiceState::Normal),
            ("New Mode...", false, ChoiceState::New),
        ]
    );
    assert_eq!(list[2].value, Value::Null);
    w.on(h, |cx| {
        cx.backend
            .set_value(cx, "target", &json!("Default"), &facts)
    })
    .unwrap();
    assert_eq!(w.lines(h, &facts), ["Switch to Default"]);
    assert!(w
        .on(h, |cx| cx.backend.set_value(
            cx,
            "target",
            &json!("Patrol"),
            &facts
        ))
        .is_err());
}
