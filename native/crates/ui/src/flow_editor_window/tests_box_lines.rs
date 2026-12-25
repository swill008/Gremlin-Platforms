// SPDX-License-Identifier: GPL-3.0-only

//! A box's lines and height in chart_json (16 S67, S324; contract 3.5, 3.11; 5.4's
//! `tests_box_lines` rows), read through the window's own `chart_json`. Every test fails on the
//! code before EDIT-RULES: there was no `box_lines` module and `box_json` wrote one `"line"`.

use gremlin_core::event::InputType;
use gremlin_core::flow_layout::BOX;
use serde_json::Value;

use super::box_lines::{control_height_of, height_of, joined_text, LINE_H};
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

/// G6: a control box draws its own line ("your control") first and its value lines under it, so
/// it is 56 with none and 16 more for each (three at most).
#[test]
fn a_control_box_has_a_row_for_its_own_line_and_one_for_each_value_line() {
    assert_eq!(control_height_of(0), BOX.h);
    assert_eq!(control_height_of(1), 72);
    assert_eq!(control_height_of(2), 88);
    assert_eq!(control_height_of(3), 104);
    assert_eq!(control_height_of(5), 104);
}

/// G6 (the user: "we need the text to fit in the cells"): a plain axis shows "Treat as Axis" under
/// its own line, so its box is 72 high, with that line's bottom inside it. Fails on ff881a065: the
/// first value line was counted as the box's own line, so the box stayed 56 and "Treat as Axis"
/// (drawn at 45 to 59) spilled over its bottom edge.
#[test]
fn an_axis_control_box_is_tall_enough_for_its_treat_as_line() {
    let env = env();
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let axis = chart_control(&chart, "s6");
    assert_eq!(axis["lines"].as_array().map(Vec::len), Some(1), "{axis}");
    assert_eq!(axis["h"], 72, "{axis}");
}

/// 3.11: a button control with no Note is 56 with only today's line; an axis treated as a
/// button with a Note is 104 (its own line, then Treat as, its Activate between line and the
/// Note). Fails on ff881a065: it was 88, one row short.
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
    assert_eq!(axis["h"], 104, "{axis}");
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

/// The drawn place of `id`, by the chart last made.
fn drawn_at(ed: &FlowEditor, id: &str) -> gremlin_core::flow::Place {
    ed.with_chart(|c| c.items.iter().find(|(i, _, _)| i == id).map(|(_, p, _)| *p))
        .flatten()
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

/// 16 S63, S99, S324 (D-16-NO-BANDS; LEAD ADDENDUM 2, the missing test for e4e99e4dc): a free
/// control box dropped below a Send OSC box that shows two more value lines (88 tall), then
/// connected, makes its binding where the free box was drawn, its first box straight on. A guard
/// on d30865f7a: since the world merge (c6fbdef69) the free box's point is saved as it is, so it
/// passes there too; before that, the place was turned through the band's top with `BOX.h`
/// heights.
#[test]
fn a_free_control_boxs_binding_keeps_its_drawn_place_below_a_tall_box() {
    use super::tests_values::STICK;
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("osc1", 624, 1000), "");
    let tall = chart_box(&parsed(&ed.chart_json()), "osc1")["h"].clone();
    assert_eq!(tall, 88, "the case: a box with two more value lines");
    let below = 1000 + 88 + 10;
    assert_eq!(ed.place_control(STICK, "button 9", 24, below), "");
    let free = format!("free/{}/button/9/Default", STICK.to_lowercase());
    assert_eq!(
        drawn_at(&ed, &free),
        gremlin_core::flow::Place { x: 24, y: below }
    );
    let made = parsed(&ed.add_binding(STICK, "button 9", "Default", "", "map-to-keyboard"));
    let start = made["binding"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    assert_eq!(
        drawn_at(&ed, &start),
        gremlin_core::flow::Place { x: 24, y: below }
    );
}

/// 16 S63, S99, S324 (D-16-NO-BANDS): a picked control with no binding waits on the next free row
/// below the lowest item of the whole chart (where its binding will be laid out), counted with the
/// drawn heights: Button 1's Send OSC box (88 tall, not in this view) moved far down is the lowest,
/// so the pending control box (Button 3 in Combat, which has none of its own) is
/// `UNDER_ROW` below its bottom, from the left edge.
/// Fails on d30865f7a: it waited on its mode's band's rest row (`lane.rest_top`).
#[test]
fn a_picked_control_with_no_binding_waits_on_the_next_free_row_below_a_tall_box() {
    use super::tests_values::STICK;
    use gremlin_core::flow_layout::{LEFT, UNDER_ROW};
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("osc1", 624, 3000), "");
    assert_eq!(ed.show_control(STICK, "button 3", "Combat"), "");
    let chart = parsed(&ed.chart_json());
    assert!(
        chart_box(&chart, "osc1").is_null(),
        "the case: not in this view"
    );
    let pending: Vec<&Value> = chart["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["pending"] == true && b.get("free").is_none())
        .collect();
    assert_eq!(pending.len(), 1, "{chart}");
    assert_eq!(
        pending[0]["place"],
        serde_json::json!({"x": LEFT, "y": 3000 + 88 + UNDER_ROW})
    );
}

/// 16 S340 (LEAD ADDENDUM 1, Q1 a): while Snap to Grid is on (the profile's `new_item_grid`), the
/// pending control box's next free row is rounded up to the grid's next line. Fails to build on
/// d30865f7a: there is no `new_item_grid`.
#[test]
fn the_next_free_row_lands_on_the_grid_while_snap_to_grid_is_on() {
    use super::tests_values::STICK;
    use gremlin_core::flow_layout::UNDER_ROW;
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("osc1", 624, 3000), "");
    assert_eq!(ed.set_snap_grid(16), "");
    assert_eq!(ed.show_control(STICK, "button 3", "Combat"), "");
    let chart = parsed(&ed.chart_json());
    let pending = chart["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["pending"] == true)
        .cloned()
        .unwrap_or_else(|| panic!("{chart}"));
    let up = |v: i32| (v + 15).div_euclid(16) * 16;
    assert_eq!(
        pending["place"],
        serde_json::json!({"x": up(24), "y": up(3000 + 88 + UNDER_ROW)})
    );
}

/// 16 S97, S324 (the lead, 2026-12-24: arrival's callers passed empty heights, so a box with
/// value lines could be overlapped): items that come from another profile land below the boxes
/// as tall as the chart last drew them: with Button 1's Send OSC box (88 tall) the lowest item,
/// an incoming binding's top is `UNDER_ROW` below its drawn bottom, not below `BOX.h`. Fails on
/// d30865f7a: `place_arrivals` laid out with no heights (and into the mode's band).
#[test]
fn an_import_lands_below_a_tall_box_as_it_is_drawn() {
    use super::tests_values::STICK;
    use gremlin_core::flow_layout::{LEFT, UNDER_ROW};
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("osc1", 624, 3000), "");
    let chart = parsed(&ed.chart_json());
    assert_eq!(chart_box(&chart, "osc1")["h"], 88, "the case");
    let input = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>12</input-id><binding id=\"aaaaaaaa-0000-4000-8000-0000000000c1\">\
         <behavior>button</behavior><place x=\"0\" y=\"0\"/></binding></input>"
    );
    let (moved, _) = env
        .with(|m| m.place_arrivals(std::slice::from_ref(&input), &[], &mut []))
        .unwrap();
    assert!(
        moved[0].contains(&format!(
            "<place x=\"{LEFT}\" y=\"{}\"",
            3000 + 88 + UNDER_ROW
        )),
        "{}",
        moved[0]
    );
}

/// 16 S99, S340 (LEAD ADDENDUM 1; the Opus check's B1): while Snap to Grid is on, a new binding is
/// laid out on the grid: the picked control's pending box is drawn on the grid, and the binding
/// made from it is drawn there too, not on the next free row off the grid. Fails on 1b01602e2: the
/// first layout wasn't told the grid, so the binding jumped from the pending box's point.
#[test]
fn a_new_binding_lands_where_its_pending_box_was_drawn_on_the_grid() {
    use super::tests_values::STICK;
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.set_snap_grid(8), "");
    assert_eq!(ed.show_control(STICK, "button 3", "Combat"), "");
    let chart = parsed(&ed.chart_json());
    let pending = chart["bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|b| b["pending"] == true)
        .map(|b| b["place"].clone())
        .unwrap_or_else(|| panic!("{chart}"));
    let (x, y) = (
        pending["x"].as_i64().unwrap(),
        pending["y"].as_i64().unwrap(),
    );
    assert_eq!(
        (x % 8, y % 8),
        (0, 0),
        "the pending box is on the grid: {pending}"
    );
    let made = parsed(&ed.add_binding(STICK, "button 3", "Combat", "", ""));
    let start = made["binding"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    let at = drawn_at(&ed, &start);
    assert_eq!((i64::from(at.x), i64::from(at.y)), (x, y), "{pending}");
}
