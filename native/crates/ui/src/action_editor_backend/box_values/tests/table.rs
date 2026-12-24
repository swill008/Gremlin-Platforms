// SPDX-License-Identifier: GPL-3.0-only

//! The table-driven kinds (contract 5.3): a number shown in the form's units and written through the form's own
//! write (`simple_write`), so the box and its settings window make the same XML.

use serde_json::json;

use gremlin_core::profile_model::actions::et_tostring;

use super::{action, profile_text, values, world, ValueFacts};

const TEMPO: &str = "b0000000-0000-4000-8000-000000000001";
const WAIT: &str = "b0000000-0000-4000-8000-000000000002";

fn boxes() -> String {
    let tempo = action(
        TEMPO,
        "tempo",
        &[
            ("float", "threshold", "0.25"),
            ("string", "activate-on", "release"),
        ],
    );
    let wait = action(
        WAIT,
        "wait",
        &[
            ("int", "wait-ms", "200"),
            ("string", "repeat-mode", "hold"),
            ("int", "repeat-count", "2"),
        ],
    );
    profile_text(&format!("{tempo}{wait}"), "", &["Default"])
}

/// Tempo's 0.3 s shows "300 ms" and Wait's 500 "500 ms · Hold"; each draft holds the XML `simple_write` writes for
/// the same field. Fails on the old code: there is no `box_values` module, no `set_value`.
#[test]
fn a_number_value_writes_through_the_cards_own_write() {
    let w = world(&boxes());
    let facts = ValueFacts::default();
    let tempo = w.editor(TEMPO);
    assert_eq!(w.lines(tempo, &facts), ["250 ms · release"]);
    let to = w
        .on(tempo, |cx| {
            Ok(cx.backend.check_value(cx, "threshold", "300 ms"))
        })
        .unwrap();
    assert_eq!(to, Ok(json!(0.3)));
    // The typed text as shown goes to `set_value` itself: "300 ms" stores 0.3 seconds.
    w.on(tempo, |cx| {
        cx.backend
            .set_value(cx, "threshold", &json!("300 ms"), &facts)
    })
    .unwrap();
    assert_eq!(w.lines(tempo, &facts), ["300 ms · release"]);
    let by_value = et_tostring(&w.draft(tempo));
    let other = world(&boxes());
    let window = other.editor(TEMPO);
    other
        .backend
        .simple_write(window, &values(&[("threshold", json!(0.3))]))
        .unwrap();
    assert_eq!(
        by_value,
        et_tostring(&other.draft(window)),
        "the same XML as the window's write"
    );

    let wait = w.editor(WAIT);
    assert_eq!(
        w.lines(wait, &facts),
        ["200 ms · Hold"],
        "Rounds only when it repeats by count"
    );
    w.on(wait, |cx| {
        cx.backend.set_value(cx, "wait_ms", &json!(500.0), &facts)
    })
    .unwrap();
    assert_eq!(w.lines(wait, &facts), ["500 ms · Hold"]);
    assert!(
        et_tostring(&w.draft(wait)).contains("<value>500</value>"),
        "an int field stays whole"
    );
    // Nothing reaches the box until the draft is committed (05 S21).
    assert!(et_tostring(&w.saved(WAIT)).contains("<value>200</value>"));
}

/// A typed number outside the form's range is kept inside it; text that is no number is refused with words. Fails
/// on the old code: no `check_value`.
#[test]
fn a_typed_number_is_kept_in_the_forms_range() {
    let w = world(&boxes());
    let wait = w.editor(WAIT);
    let check = |text: &str| {
        w.on(wait, |cx| Ok(cx.backend.check_value(cx, "wait_ms", text)))
            .unwrap()
    };
    assert_eq!(check("5"), Ok(json!(10)));
    assert_eq!(check("250 ms"), Ok(json!(250)));
    assert!(check("soon")
        .unwrap_err()
        .starts_with("Type a number from 10 to 3600000"));
}

/// `set_value` reads a Number in the shown units (S2): "250 ms" and 250 both store Tempo's 0.25 seconds, a number past
/// the form's maximum is clamped to it, text that is no number is refused and writes nothing. Fails on the old code:
/// a number was taken as stored (250 seconds), text was written as it came and nothing was clamped.
#[test]
fn set_value_converts_the_shown_units_and_clamps() {
    let w = world(&boxes());
    let facts = ValueFacts::default();
    let tempo = w.editor(TEMPO);
    let set = |to: serde_json::Value| {
        w.on(tempo, |cx| {
            cx.backend.set_value(cx, "threshold", &to, &facts)
        })
    };
    set(json!("400 ms")).unwrap();
    assert_eq!(w.lines(tempo, &facts), ["400 ms · release"]);
    assert!(
        et_tostring(&w.draft(tempo)).contains("<value>0.4</value>"),
        "stored in seconds"
    );
    set(json!(250)).unwrap();
    assert_eq!(w.lines(tempo, &facts), ["250 ms · release"]);
    set(json!("9999999 ms")).unwrap();
    assert_eq!(
        w.lines(tempo, &facts),
        ["100000 ms · release"],
        "clamped to the form's maximum"
    );
    let before = et_tostring(&w.draft(tempo));
    let refused = set(json!("abc")).unwrap_err();
    assert_eq!(refused.detail(), "Type a number.");
    assert_eq!(et_tostring(&w.draft(tempo)), before, "nothing written");
}

/// A list value lists the form's own choices, the draft's ticked, and a pick the list doesn't hold is refused.
/// Fails on the old code: no `value_choices`.
#[test]
fn a_list_is_the_forms_own_choices() {
    let w = world(&boxes());
    let facts = ValueFacts::default();
    let wait = w.editor(WAIT);
    let list = w
        .on(wait, |cx| {
            cx.backend.value_choices(cx, "repeat_mode", &facts)
        })
        .unwrap();
    let texts: Vec<(&str, bool)> = list.iter().map(|c| (c.text.as_str(), c.ticked)).collect();
    assert_eq!(texts, [("Hold", true), ("Count", false), ("Toggle", false)]);
    w.on(wait, |cx| {
        cx.backend
            .set_value(cx, "repeat_mode", &json!("count"), &facts)
    })
    .unwrap();
    assert_eq!(w.lines(wait, &facts), ["200 ms · Count · 2"]);
    let refused = w.on(wait, |cx| {
        cx.backend
            .set_value(cx, "repeat_mode", &json!("forever"), &facts)
    });
    assert!(refused.is_err());
}
