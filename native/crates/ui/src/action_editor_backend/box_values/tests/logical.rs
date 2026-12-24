// SPDX-License-Identifier: GPL-3.0-only

//! Map to Logical Device's values (contract 5.3; C-4; question 2 a).

use serde_json::json;

use gremlin_core::event::InputType;
use gremlin_core::logical_rows::LogicalRow;

use super::super::ValueFacts;
use super::{action, profile_text, world};

const BOX: &str = "b0000000-0000-4000-8000-000000000001";

fn input(kind: InputType, id: i64, user_label: &str) -> LogicalRow {
    LogicalRow {
        kind,
        id,
        label: String::new(),
        uid: format!("uid-{}-{id}", kind.name()),
        user_label: user_label.to_owned(),
        group: String::new(),
        hide_system: false,
    }
}

fn facts() -> ValueFacts {
    ValueFacts {
        logical: vec![
            input(InputType::JoystickButton, 2, ""),
            input(InputType::JoystickAxis, 1, "Throttle"),
            input(InputType::JoystickButton, 1, "Gear lever"),
        ],
        ..ValueFacts::default()
    }
}

fn text() -> String {
    profile_text(
        &action(
            BOX,
            "map-to-logical-device",
            &[
                ("input_type", "logical-input-type", "button"),
                ("int", "logical-input-id", "1"),
                ("bool", "button-inverted", "False"),
            ],
        ),
        "",
        &["Default"],
    )
}

/// A button box lists the Logical Device's buttons only (question 2 a), by their `choice_label`, its own ticked;
/// the line is C-4's "Button 1 · Gear lever"; a pick writes the input's number. Fails on the old code: no
/// `value_choices`.
#[test]
fn the_input_list_is_the_boxs_kind_only() {
    let w = world(&text());
    let facts = facts();
    let h = w.editor(BOX);
    assert_eq!(w.lines(h, &facts), ["Button 1 · Gear lever"]);
    let list = w
        .on(h, |cx| cx.backend.value_choices(cx, "input", &facts))
        .unwrap();
    let rows: Vec<(String, bool)> = list.iter().map(|c| (c.text.clone(), c.ticked)).collect();
    assert_eq!(
        rows,
        [
            ("Button 1 \u{2014} Gear lever".to_owned(), true),
            ("Button 2".to_owned(), false)
        ]
    );
    w.on(h, |cx| cx.backend.set_value(cx, "input", &json!(2), &facts))
        .unwrap();
    assert_eq!(w.lines(h, &facts), ["Button 2"]);
    // The name is shared: it is not a box setting.
    assert!(w
        .on(h, |cx| cx.backend.set_value(
            cx,
            "name",
            &json!("Brakes"),
            &facts
        ))
        .is_err());
}
