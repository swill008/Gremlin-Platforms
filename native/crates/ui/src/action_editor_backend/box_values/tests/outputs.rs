// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy quick list's three states (contract 3.6, 5.3; answers 5 and 6; pictures C-5b, C-5c) and the output
//! words being the row chips' own.

use std::sync::Arc;

use serde_json::json;

use gremlin_core::binding_summary::action_destination;
use gremlin_core::health::used_twice::UsedTwice;

use super::super::{Choice, ChoiceState, ValueFacts, JOINER};
use super::{
    action, button_input, facts_of, profile_text, row, text_lines, vjoy, world, PAD, STICK,
};

const BOX: &str = "b0000000-0000-4000-8000-000000000001";
const START: &str = "a0000000-0000-4000-8000-000000000001";

fn text() -> String {
    let map = action(
        BOX,
        "map-to-vjoy",
        &[
            ("int", "vjoy-device-id", "1"),
            ("int", "vjoy-input-id", "4"),
            ("input_type", "vjoy-input-type", "button"),
            ("bool", "button-inverted", "False"),
        ],
    );
    profile_text(
        &map,
        &button_input(PAD, 1, START, BOX),
        &["Default", "Combat"],
    )
}

/// The box's own row (Pad · Button 1 in Default) and `others` sending to vJoy 1 Button `button` in `mode`.
fn sent(facts: &mut ValueFacts, button: i64, mode: &str, others: &[(&str, &str, u32)]) {
    let mut rows = vec![row(PAD, "Pad", 1, "Default", BOX)];
    let mut group = vec![0];
    for (guid, name, input) in others {
        group.push(rows.len());
        rows.push(row(
            guid,
            name,
            *input,
            mode,
            "b0000000-0000-4000-8000-0000000000ff",
        ));
    }
    facts.rows = rows;
    facts.in_use = Arc::new(vec![UsedTwice {
        mode: mode.to_owned(),
        target: gremlin_core::health::Target::Vjoy(1, "button".to_owned(), button),
        shown: format!("vJoy 1 Button {button}"),
        rows: group,
    }]);
}

fn list(facts: &ValueFacts) -> Vec<Choice> {
    let w = world(&text());
    let h = w.editor(BOX);
    w.on(h, |cx| cx.backend.value_choices(cx, "output", facts))
        .unwrap()
}

fn state(list: &[Choice], n: i64) -> ChoiceState {
    list.iter().find(|c| c.value == json!(n)).unwrap().state
}

/// Driver 1-8, claim 1-6, Button 2 sent by Test Stick · Button 3 in Default: 1, 3-6 normal, 2 used with its note
/// and tooltip, 7-8 not claimed; the box's own output (4) ticked. Fails on the old code: no `value_choices`.
#[test]
fn the_vjoy_list_has_normal_used_and_not_claimed_rows() {
    let mut facts = facts_of(vjoy(1..=8, 1..=6));
    sent(&mut facts, 2, "Default", &[(STICK, "Test Stick", 3)]);
    let rows = list(&facts);
    let numbers: Vec<serde_json::Value> = rows.iter().map(|c| c.value.clone()).collect();
    assert_eq!(numbers, (1..=8).map(|n| json!(n)).collect::<Vec<_>>());
    for n in [1, 3, 4, 5, 6] {
        assert_eq!(state(&rows, n), ChoiceState::Normal, "Button {n}");
    }
    let used = rows.iter().find(|c| c.value == json!(2)).unwrap();
    assert_eq!(used.state, ChoiceState::Used);
    assert_eq!(used.note, "used by Test Stick · Button 3");
    assert_eq!(
        used.tip,
        "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other."
    );
    for n in [7, 8] {
        let row = rows.iter().find(|c| c.value == json!(n)).unwrap();
        assert_eq!(row.state, ChoiceState::NotClaimed);
        assert_eq!(row.note, "(not claimed)");
        assert_eq!(
            row.tip,
            format!("vJoy 1 Button {n} isn't claimed. Claim it in Output Module Setup first.")
        );
    }
    let ticked: Vec<&serde_json::Value> =
        rows.iter().filter(|c| c.ticked).map(|c| &c.value).collect();
    assert_eq!(ticked, [&json!(4)]);
}

/// The same button sent only in a mode this box doesn't run in: normal (Health's rule: same mode only). Fails on
/// the old code: no `value_choices`.
#[test]
fn a_used_output_in_another_mode_is_not_grey() {
    let mut facts = facts_of(vjoy(1..=8, 1..=6));
    sent(&mut facts, 2, "Combat", &[(STICK, "Test Stick", 3)]);
    assert_eq!(state(&list(&facts), 2), ChoiceState::Normal);
}

/// A button another control sends to that the module doesn't claim: NotClaimed (it can't send, which matters
/// more). Fails on the old code: no `value_choices`.
#[test]
fn used_and_not_claimed_is_not_claimed() {
    let mut facts = facts_of(vjoy(1..=8, 1..=6));
    sent(&mut facts, 7, "Default", &[(STICK, "Test Stick", 3)]);
    assert_eq!(state(&list(&facts), 7), ChoiceState::NotClaimed);
}

/// Picking Button 7 (not claimed) answers the tooltip's sentence and writes nothing; Button 5 is written. Fails on
/// the old code: no `set_value`.
#[test]
fn a_not_claimed_output_is_refused() {
    let facts = facts_of(vjoy(1..=8, 1..=6));
    let w = world(&text());
    let h = w.editor(BOX);
    let before = w.draft(h);
    let refused = w
        .on(h, |cx| {
            cx.backend.set_value(cx, "output", &json!(7), &facts)
        })
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("vJoy 1 Button 7 isn't claimed. Claim it in Output Module Setup first."),
        "{refused}"
    );
    assert_eq!(w.draft(h), before, "nothing written");
    w.on(h, |cx| {
        cx.backend.set_value(cx, "output", &json!(5), &facts)
    })
    .unwrap();
    let profile = w.profile();
    assert_eq!(
        text_lines(&w.draft(h), &facts, &profile),
        ["vJoy 1 · Button 5"]
    );
}

/// The note and the tooltip name each other control as "<device> · <control>" (round 3 ruling 3), two joined with
/// " and ". Fails on the old code: no `value_choices`.
#[test]
fn the_used_note_names_device_and_control() {
    let mut facts = facts_of(vjoy(1..=8, 1..=6));
    sent(
        &mut facts,
        2,
        "Default",
        &[
            (STICK, "Test Stick", 3),
            ("33333333-3333-4333-8333-333333333333", "Throttle", 1),
        ],
    );
    let rows = list(&facts);
    let used = rows.iter().find(|c| c.value == json!(2)).unwrap();
    assert_eq!(
        used.note,
        "used by Test Stick · Button 3 and Throttle · Button 1"
    );
    assert!(used
        .tip
        .contains("is used by Test Stick · Button 3 and Throttle · Button 1."));
}

/// For every output kind, the box's joined first line is the row chips' destination (`summarize_action`'s
/// words), so the box, the pages and Search never disagree. Fails on the old code: no `lines_of`.
#[test]
fn the_words_are_the_row_chips_words() {
    let mut known = vjoy(1..=8, 1..=6);
    known.names.insert(1, "Flight".into());
    let facts = facts_of(known);
    let boxes = [
        action(
            "b0000000-0000-4000-8000-000000000011",
            "map-to-vjoy",
            &[
                ("int", "vjoy-device-id", "1"),
                ("int", "vjoy-input-id", "3"),
                ("input_type", "vjoy-input-type", "button"),
            ],
        ),
        action(
            "b0000000-0000-4000-8000-000000000012",
            "map-to-xbox",
            &[
                ("int", "xbox-device-id", "2"),
                ("string", "xbox-target", "a"),
            ],
        ),
        action(
            "b0000000-0000-4000-8000-000000000013",
            "map-to-mouse",
            &[
                ("string", "mode", "Button"),
                ("string", "button", "Wheel Up"),
            ],
        ),
    ];
    let w = world(&profile_text(&boxes.concat(), "", &["Default"]));
    let profile = w.profile();
    for id in [
        "b0000000-0000-4000-8000-000000000011",
        "b0000000-0000-4000-8000-000000000012",
        "b0000000-0000-4000-8000-000000000013",
    ] {
        let element = w.saved(id);
        let chips = action_destination(facts.usage(), &element, JOINER);
        let lines = text_lines(&element, &facts, &profile);
        if element.attribute("type") == Some("map-to-mouse") {
            assert_eq!(lines, [format!("Button{JOINER}{chips}")]);
        } else {
            assert_eq!(lines, [chips], "{id}");
        }
    }
}
