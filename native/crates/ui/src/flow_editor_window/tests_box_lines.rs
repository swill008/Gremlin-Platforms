// SPDX-License-Identifier: GPL-3.0-only

//! A box's lines and height in chart_json (16 S67, S324; contract 3.5, 3.11; 5.4's
//! `tests_box_lines` rows), read through the window's own `chart_json`. Every test fails on the
//! code before EDIT-RULES: there was no `box_lines` module and `box_json` wrote one `"line"`.

use std::collections::HashMap;

use gremlin_core::event::InputType;
use gremlin_core::flow::Place;
use gremlin_core::flow_layout::BOX;
use serde_json::Value;

use super::box_lines::{height_of, joined_text, LINE_H};
use super::tests::parsed;
use super::tests_values::{editor, env};
use super::FlowEditor;

fn chart_box<'a>(chart: &'a Value, id: &str) -> &'a Value {
    chart["boxes"]
        .as_array()
        .and_then(|all| all.iter().find(|b| b["id"] == id))
        .unwrap_or(&Value::Null)
}

fn chart_control<'a>(chart: &'a Value, start: &str) -> &'a Value {
    chart["lanes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|lane| lane["bindings"].as_array().into_iter().flatten())
        .find(|b| b["start"] == start)
        .map_or(&Value::Null, |b| &b["control"])
}

/// README-C: 56 for one line, 16 more per line after it, three lines at most.
#[test]
fn heights_follow_the_lines() {
    assert_eq!(LINE_H, 16);
    assert_eq!(height_of(0), BOX.h);
    assert_eq!(height_of(1), 56);
    assert_eq!(height_of(2), 72);
    assert_eq!(height_of(3), 88);
    assert_eq!(height_of(5), 88);
}

/// C-4: Send OSC is 88 high with three lines; Map to vJoy 56 with one; an editor box has no
/// `"line"` any more (its settings line is the lines, 16 S67). Fails on the old code: `box_json`
/// writes `"line"` and no `"h"`.
#[test]
fn chart_boxes_carry_lines_and_heights() {
    let env = env();
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let osc = chart_box(&chart, "osc1");
    assert_eq!(osc["h"], 88, "{osc}");
    assert_eq!(osc["lines"].as_array().map(Vec::len), Some(3), "{osc}");
    assert!(joined_text(osc).contains("/mixer/fader1"), "{osc}");
    assert!(osc.get("line").is_none(), "{osc}");
    let keys: Vec<&str> = osc["values"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["key"].as_str())
        .collect();
    assert!(
        keys.contains(&"address") && keys.contains(&"max"),
        "{keys:?}"
    );
    let vjoy = chart_box(&chart, "vj1");
    assert_eq!(vjoy["h"], 56, "{vjoy}");
    assert!(vjoy["lines"].as_array().map_or(0, Vec::len) <= 1, "{vjoy}");
    assert!(vjoy.get("line").is_none(), "{vjoy}");
    assert_eq!(chart["layout"]["box"]["h"], BOX.h, "the unit box stays");
}

/// 3.11: a button control with no Note is 56 with only today's line; an axis treated as a
/// button with a Note is 88 (its Activate between line, then the Note). Fails on the old code:
/// `control_json` has no `"lines"`.
#[test]
fn chart_control_boxes_carry_lines_and_heights() {
    let env = env();
    env.with(|m| {
        m.set_behavior("s6", InputType::JoystickButton)
            .and_then(|()| m.set_note("s6", "gear"))
    })
    .expect("an axis as a button with a Note");
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let button = chart_control(&chart, "s7");
    assert_eq!(button["h"], 56, "{button}");
    assert!(!joined_text(button).contains("gear"), "{button}");
    let axis = chart_control(&chart, "s6");
    assert_eq!(axis["h"], 88, "{axis}");
    assert!(joined_text(axis).contains("gear"), "{axis}");
    // The out point stays at BOX.h / 2 from the top: the unit box the points count from is
    // unchanged (the QML pin is 5.5's `a_taller_box_keeps_its_points`).
    assert_eq!(chart["layout"]["box"]["h"], BOX.h);
}

/// Each drawn item's place, by the chart last made.
fn drawn(ed: &FlowEditor) -> HashMap<String, Place> {
    ed.with_chart(|c| c.items.iter().map(|(id, p, _)| (id.clone(), *p)).collect())
        .unwrap()
}

/// 16 S100, S324 (the check of trial 9's world merge): Tidy Everything lays every item out with
/// each box as tall as the chart draws it (Send OSC 88), so every item goes back to the row its
/// band first drew it on and each box is inside its band. Fails on the old code: Tidy laid out
/// with every box `BOX.h` high, so each binding below a Send OSC box went 32 higher than its
/// band's row, up into the band above.
#[test]
fn tidy_everything_lays_out_with_the_drawn_heights() {
    let env = env();
    let mut ed = editor(&env);
    let first = drawn(&ed);
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(drawn(&ed), first, "Tidy moved items off their bands' rows");
    let chart = parsed(&ed.chart_json());
    let at = |v: &Value, key: &str| v[key].as_i64().unwrap();
    for b in chart["boxes"].as_array().into_iter().flatten() {
        let lane = usize::try_from(at(b, "lane")).unwrap();
        let rect = &chart["lanes"][lane]["rect"];
        let (top, bottom) = (at(rect, "y"), at(rect, "y") + at(rect, "h"));
        let y = at(&b["place"], "y");
        assert!(top <= y && y + at(b, "h") <= bottom, "{b} outside {rect}");
    }
}
