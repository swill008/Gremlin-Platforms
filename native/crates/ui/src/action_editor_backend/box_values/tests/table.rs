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

const TOGGLE: &str = "b0000000-0000-4000-8000-000000000003";

/// Contract 3.2 (:359): Smart Toggle's line is "one memory · 0.50 s": the joining words "one memory" and the delay,
/// the form's own 0.5 s when none is stored. Fails on the old code: no delay stored gave no line at all, and a
/// stored one showed "0.20 s" without "one memory".
#[test]
fn smart_toggle_shows_one_memory_and_its_delay_even_when_none_is_stored() {
    let facts = ValueFacts::default();
    let bare = action(TOGGLE, "smart-toggle", &[]);
    let w = world(&profile_text(&bare, "", &["Default"]));
    assert_eq!(
        w.lines(w.editor(TOGGLE), &facts),
        ["one memory · 0.50 s"],
        "no delay stored: the form's 0.5 s"
    );
    let kept = action(TOGGLE, "smart-toggle", &[("float", "delay", "0.2")]);
    let w = world(&profile_text(&kept, "", &["Default"]));
    assert_eq!(w.lines(w.editor(TOGGLE), &facts), ["one memory · 0.20 s"]);
}

const CURVE: &str = "b0000000-0000-4000-8000-000000000004";
const MERGE: &str = "b0000000-0000-4000-8000-000000000005";

/// Contract 3.2: a Card value's label ("Points", "Axes") is not on the line; only the rows the 3.2 table names are
/// (Response Curve "Cubic Spline", Merge Axis "Average"). Fails on the old code: "Cubic Spline · Points" and
/// "Average · Axes".
#[test]
fn a_cards_label_is_not_on_the_line_unless_the_contract_names_it() {
    let facts = ValueFacts::default();
    let curve = action(
        CURVE,
        "response-curve",
        &[("string", "curve-type", "CubicSpline")],
    );
    let merge = action(MERGE, "merge-axis", &[("string", "operation", "Average")]);
    let w = world(&profile_text(&format!("{curve}{merge}"), "", &["Default"]));
    assert_eq!(w.lines(w.editor(CURVE), &facts), ["Cubic Spline"]);
    assert_eq!(w.lines(w.editor(MERGE), &facts), ["Average"]);
}

const NUMBERS: [&str; 5] = [
    "b0000000-0000-4000-8000-000000000006",
    "b0000000-0000-4000-8000-000000000007",
    "b0000000-0000-4000-8000-000000000008",
    "b0000000-0000-4000-8000-000000000009",
    "b0000000-0000-4000-8000-00000000000a",
];

/// Contract 3.2's number rows: the lead's words and the rows' decimals: "Threshold 0.05", "3 steps · 1.0 s" ("1 step"),
/// "Inner 0.05 · Outer 0.95", "Split at 0.00"; a Condition with no tests has no line (no label stands in). Fails on the
/// old code: "0.0500", "3 · 1.00 s", "0.0500 · 0.9500", "0.0000", "Conditions".
#[test]
fn a_number_line_has_the_contracts_words_and_decimals() {
    let facts = ValueFacts::default();
    let boxes = [
        action(NUMBERS[0], "axis-delta", &[("float", "threshold", "0.05")]),
        action(
            NUMBERS[1],
            "chain",
            &[("int", "steps", "3"), ("float", "timeout", "1.0")],
        ),
        action(
            NUMBERS[2],
            "dual-axis-deadzone",
            &[
                ("float", "inner-deadzone", "0.05"),
                ("float", "outer-deadzone", "0.95"),
            ],
        ),
        action(NUMBERS[3], "split-axis", &[("float", "split-value", "0.0")]),
        action(NUMBERS[4], "condition", &[]),
    ]
    .concat();
    let w = world(&profile_text(&boxes, "", &["Default"]));
    let line = |n: usize| w.lines(w.editor(NUMBERS[n]), &facts);
    assert_eq!(line(0), ["Threshold 0.05"]);
    assert_eq!(line(1), ["3 steps · 1.0 s"]);
    assert_eq!(line(2), ["Inner 0.05 · Outer 0.95"]);
    assert_eq!(line(3), ["Split at 0.00"]);
    assert_eq!(line(4), Vec::<String>::new(), "no tests: no line");
    let one = action(
        NUMBERS[1],
        "chain",
        &[("int", "steps", "1"), ("float", "timeout", "0.5")],
    );
    let w = world(&profile_text(&one, "", &["Default"]));
    assert_eq!(w.lines(w.editor(NUMBERS[1]), &facts), ["1 step · 0.5 s"]);
}
