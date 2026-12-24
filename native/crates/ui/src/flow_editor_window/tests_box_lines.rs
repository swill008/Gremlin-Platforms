// SPDX-License-Identifier: GPL-3.0-only

//! A box's lines and height in chart_json (16 S67, S324; contract 3.5, 3.11; 5.4's
//! `tests_box_lines` rows), read through the window's own `chart_json`. Every test fails on the
//! code before EDIT-RULES: there was no `box_lines` module and `box_json` wrote one `"line"`.

use gremlin_core::event::InputType;
use gremlin_core::flow_layout::BOX;
use serde_json::Value;

use super::box_lines::{height_of, joined_text, LINE_H};
use super::tests::parsed;
use super::tests_values::{editor, env};

fn chart_box<'a>(chart: &'a Value, id: &str) -> &'a Value {
    chart["boxes"]
        .as_array()
        .and_then(|all| all.iter().find(|b| b["id"] == id))
        .unwrap_or(&Value::Null)
}

fn chart_control<'a>(chart: &'a Value, start: &str) -> &'a Value {
    chart["bindings"]
        .as_array()
        .into_iter()
        .flatten()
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

/// 16 S100, S324 (the check of trial 9's world merge; D-16-NO-BANDS): Tidy Everything lays every
/// item out with each box as tall as the chart draws it (Send OSC 88), so the rows step by the
/// drawn heights: each block starts below the lowest box of the one before (the tall boxes
/// included) and no two drawn items meet. Fails on d30865f7a's rule with `BOX.h` heights: a block
/// below a Send OSC box started 32 too high, over it.
#[test]
fn tidy_everything_lays_out_with_the_drawn_heights() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.tidy_everything(), "");
    let chart = parsed(&ed.chart_json());
    let at = |v: &Value, key: &str| v[key].as_i64().unwrap();
    let mut rects: Vec<(String, i64, i64, i64)> = Vec::new();
    for b in chart["boxes"].as_array().into_iter().flatten() {
        rects.push((
            b["id"].as_str().unwrap().to_owned(),
            at(&b["place"], "x"),
            at(&b["place"], "y"),
            at(b, "h"),
        ));
    }
    for b in chart["bindings"].as_array().into_iter().flatten() {
        let h = b["control"]["h"].as_i64().unwrap_or(i64::from(BOX.h));
        rects.push((
            b["start"].as_str().unwrap().to_owned(),
            at(&b["place"], "x"),
            at(&b["place"], "y"),
            h,
        ));
    }
    assert!(
        rects.iter().any(|r| r.3 > i64::from(BOX.h)),
        "a tall box: {rects:?}"
    );
    let w = i64::from(BOX.w);
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let meets = a.1 < b.1 + w && b.1 < a.1 + w && a.2 < b.2 + b.3 && b.2 < a.2 + a.3;
            assert!(!meets, "{a:?} meets {b:?}");
        }
    }
}
