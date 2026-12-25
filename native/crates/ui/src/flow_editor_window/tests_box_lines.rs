// SPDX-License-Identifier: GPL-3.0-only

//! A box's lines and height in chart_json (16 S67, S324; contract 3.5, 3.11; 5.4's
//! `tests_box_lines` rows), read through the window's own `chart_json`. Every test fails on the
//! code before EDIT-RULES: there was no `box_lines` module and `box_json` wrote one `"line"`.

use gremlin_core::event::InputType;
use gremlin_core::flow_layout::BOX;
use serde_json::{Map, Value};

use super::box_lines::{control_height_of, height_of, joined_text, rows_of};
use super::tests::parsed;
use super::tests_values::{editor, env};
use super::{FlowEditor, TextSizes, KINDS};

/// Options › Switch the Map to the Control You Move: the program option `follow_presses` keeps.
const FOLLOW_SWITCH: &str = "flow-editor-follow-switch";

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

/// README-C: 56 for one line, 16 more per line after it, three lines at most (at today's text
/// sizes, the defaults of Options › Text Size, G10).
#[test]
fn heights_follow_the_lines() {
    let text = TextSizes::default();
    assert_eq!(text.step(), 16);
    assert_eq!(height_of(0, None, &text), BOX.h);
    assert_eq!(height_of(1, None, &text), 56);
    assert_eq!(height_of(2, None, &text), 72);
    assert_eq!(height_of(3, None, &text), 88);
    assert_eq!(height_of(5, None, &text), 88);
    // 16 S371 (L24 a): a measured wrap adds a row, at most two rows a line.
    assert_eq!(rows_of(1, Some(2)), 2);
    assert_eq!(rows_of(1, Some(5)), 2);
    assert_eq!(rows_of(3, Some(1)), 3);
    assert_eq!(height_of(1, Some(2), &text), 72);
    assert_eq!(control_height_of(0, Some(2), &text), 72);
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
    let text = TextSizes::default();
    assert_eq!(control_height_of(0, None, &text), BOX.h);
    assert_eq!(control_height_of(1, None, &text), 72);
    assert_eq!(control_height_of(2, None, &text), 88);
    assert_eq!(control_height_of(3, None, &text), 104);
    assert_eq!(control_height_of(5, None, &text), 104);
}

/// G10 (the user: "lets use what ever font size it is now as default"): the defaults are
/// today's sizes (FlowBox.qml's 13 bold title, 11 details, 10 point names and notes), and each
/// kind offers today's size with smaller and larger ones. Fails on d754d96c8: there were no
/// text sizes.
#[test]
fn the_text_sizes_default_to_todays() {
    let text = TextSizes::default();
    assert_eq!(
        (text.title, text.detail, text.label, text.note),
        (13, 11, 10, 10)
    );
    for kind in &KINDS {
        assert!(kind.sizes.contains(&kind.default), "{}", kind.key);
        assert!(kind.sizes.iter().any(|s| *s < kind.default), "{}", kind.key);
        assert!(kind.sizes.iter().any(|s| *s > kind.default), "{}", kind.key);
    }
}

/// A three-line control box (an axis as a button with a Note): Treat as, Activate between and
/// the Note under its own line.
fn three_line_control(env: &super::tests_values::Env) {
    env.with(|m| {
        m.set_behavior("s6", InputType::JoystickButton)
            .and_then(|()| m.set_note("s6", "gear"))
    })
    .expect("an axis as a button with a Note");
}

/// G10 (questions 71, 72 a: "boxes grow to fit"): a larger Box Details size makes a three-line
/// control box taller, its title and four rows inside it at the new size; the chart's
/// `layout.text` carries the size, the program keeps it and the profile gets no Undo step.
/// Fails on d754d96c8: there was no `set_option`, and the box stayed 104 at any size.
#[test]
fn a_larger_box_details_size_makes_a_three_line_control_box_taller() {
    let env = env();
    three_line_control(&env);
    let mut ed = editor(&env);
    let before = chart_control(&parsed(&ed.chart_json()), "s6")["h"].clone();
    assert_eq!(before, 104);
    let undo = env.undo_label();
    assert_eq!(ed.set_option("flow-editor-text-detail", "14"), "");
    let chart = parsed(&ed.chart_json());
    let axis = chart_control(&chart, "s6");
    let text = ed.text_sizes();
    assert_eq!(text.detail, 14);
    let h = axis["h"].as_i64().unwrap_or_default();
    assert!(h > 104, "{axis}");
    // Title, its own line and three value lines, each row at the new size, all inside.
    let block = i64::from(text.title_h() + 4 * text.step());
    assert!(block < h, "the text block {block} is inside the box {h}");
    assert_eq!(chart["layout"]["text"]["detail"], 14, "{}", chart["layout"]);
    assert_eq!(
        chart["layout"]["box"]["h"], BOX.h,
        "the points keep their unit box"
    );
    assert_eq!(env.options.lock().unwrap()["flow-editor-text-detail"], 14);
    assert_eq!(env.undo_label(), undo, "nothing in the profile");
}

/// G10 (Options › Reset Text Sizes): every kind goes back to today's size and the boxes to
/// today's heights. Fails on d754d96c8: there was no `reset_text_sizes`.
#[test]
fn reset_text_sizes_puts_the_defaults_back() {
    let env = env();
    three_line_control(&env);
    let mut ed = editor(&env);
    assert_eq!(ed.set_option("flow-editor-text-title", "18"), "");
    assert_eq!(ed.set_option("flow-editor-text-detail", "16"), "");
    assert_eq!(ed.set_option("flow-editor-text-note", "8"), "");
    assert!(chart_control(&parsed(&ed.chart_json()), "s6")["h"].as_i64() > Some(104));
    assert_eq!(ed.reset_text_sizes(), "");
    assert_eq!(ed.text_sizes(), TextSizes::default());
    assert_eq!(chart_control(&parsed(&ed.chart_json()), "s6")["h"], 104);
    let options = parsed(&ed.options_json());
    for kind in &KINDS {
        assert_eq!(options[kind.key], kind.default, "{options}");
        // A kind that was changed is written back; one never changed was never written.
        let kept = env.options.lock().unwrap().get(kind.key).cloned();
        assert!(
            kept.as_ref().is_none_or(|v| *v == kind.default),
            "{}: {kept:?}",
            kind.key
        );
    }
    assert_eq!(
        editor(&env).text_sizes(),
        TextSizes::default(),
        "a new window reads them"
    );
}

/// G10, question 68 a: the Options menu's four text sizes by their keys (and the six leader
/// defaults, to-do 272 L4, `tests_leaders.rs`, and Auto-Adjust Items While Resizing, LG8,
/// `tests_sizes.rs`, and Show Unbound Items, 69 a, `unbound.rs`); a size the menu doesn't
/// offer is refused; a new window reads the kept ones. Switch the Map has one owner, the
/// editor's `follow_presses` (on by default), so `set_option` refuses its key. Fails on
/// d754d96c8: there was no `options_json`.
#[test]
fn the_options_are_kept_by_key_and_read_back() {
    let env = env();
    let mut ed = editor(&env);
    let options = parsed(&ed.options_json());
    assert_eq!(options.as_object().map(Map::len), Some(12), "{options}");
    assert!(ed.follow_presses(), "on by default");
    assert!(!ed.set_option("flow-editor-text-title", "7").is_empty());
    assert!(!ed.set_option("flow-editor-text-size", "12").is_empty());
    assert!(!ed.set_option(FOLLOW_SWITCH, "false").is_empty());
    assert_eq!(ed.set_follow_presses(false), "");
    assert_eq!(ed.set_option("flow-editor-text-label", "12"), "");
    let again = editor(&env);
    let options = parsed(&again.options_json());
    assert!(!again.follow_presses(), "the program's option is read back");
    assert_eq!(options["flow-editor-text-label"], 12, "{options}");
    assert_eq!(again.text_sizes().label, 12);
}

/// The five settings are registered program settings (the settings registry), so they are kept
/// like the others, in the `internal` group History leaves out. Fails on d754d96c8: none was
/// registered.
#[test]
fn the_options_are_registered_settings_history_leaves_out() {
    let mut keys: Vec<&str> = KINDS.iter().map(|k| k.key).collect();
    keys.push(FOLLOW_SWITCH);
    for key in keys {
        let spec = gremlin_core::settings_registry::SPECS
            .iter()
            .find(|s| s.name == key)
            .unwrap_or_else(|| panic!("{key} is not registered"));
        assert_eq!((spec.section, spec.group), ("global", "internal"), "{key}");
    }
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
    let rects = drawn_rects(&parsed(&ed.chart_json()));
    assert!(
        rects.iter().any(|r| r.3 > i64::from(BOX.h)),
        "a tall box: {rects:?}"
    );
    assert_nothing_meets(&rects);
}

/// Every drawn box and control box of a chart: (id, x, y, h).
fn drawn_rects(chart: &Value) -> Vec<(String, i64, i64, i64)> {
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
    rects
}

fn assert_nothing_meets(rects: &[(String, i64, i64, i64)]) {
    let w = i64::from(BOX.w);
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let meets = a.1 < b.1 + w && b.1 < a.1 + w && a.2 < b.2 + b.3 && b.2 < a.2 + a.3;
            assert!(!meets, "{a:?} meets {b:?}");
        }
    }
}

/// 16 S371 (to-do 272 L24 a, the user: "approved"): a line too long for its box wraps onto a
/// second row, so the rows the screen measured make the box taller: Map to vJoy's one line on
/// two rows is 72 (its entry says `"rows": 2`), the plain button's own line on two rows 72, at
/// most two rows a line (told 5, still 72), and the same rows again change nothing. Tidy
/// Everything then lays the taller boxes out with no two drawn items meeting. Fails on the old
/// code: there was no `measured_rows` and a box was one row per line whatever its text.
#[test]
fn a_box_whose_line_wraps_is_as_tall_as_its_rows_and_the_rows_below_keep_clear() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.measured_rows(r#"{"vj1": 2, "s7": 2}"#), "");
    let chart = parsed(&ed.chart_json());
    let vjoy = chart_box(&chart, "vj1");
    assert_eq!(
        (vjoy["h"].clone(), vjoy["rows"].clone()),
        (72.into(), 2.into()),
        "{vjoy}"
    );
    let button = chart_control(&chart, "s7");
    assert_eq!(button["h"], 72, "{button}");
    assert_eq!(button["rows"], 2, "{button}");
    assert_eq!(ed.measured_rows(r#"{"vj1": 5}"#), "");
    assert_eq!(chart_box(&parsed(&ed.chart_json()), "vj1")["h"], 72);
    assert_eq!(ed.measured_rows(r#"{"vj1": 5}"#), "");
    assert_ne!(ed.measured_rows("[1]"), "", "not an object: refused");
    // Back to one row: the entry carries no rows.
    assert_eq!(ed.measured_rows(r#"{"vj1": 1}"#), "");
    assert!(chart_box(&parsed(&ed.chart_json()), "vj1")
        .get("rows")
        .is_none());
    assert_eq!(ed.measured_rows(r#"{"vj1": 2, "osc1": 6}"#), "");
    assert_eq!(ed.tidy_everything(), "");
    let rects = drawn_rects(&parsed(&ed.chart_json()));
    let osc = rects.iter().find(|r| r.0 == "osc1").expect("osc1 drawn");
    assert_eq!(osc.3, 136, "three lines on six rows: {osc:?}");
    assert_nothing_meets(&rects);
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

/// 16 S102 (51 a, 52 a): a chip reads "<short kind> · <key detail>" with the control names
/// shortened; a kind that declares no short name shows its full title. Fails on the old code:
/// the chip said "Map to vJoy · vJoy 1 · Button 7".
mod chip_text {
    use crate::action_editor_backend::box_values::NoFacts;
    use gremlin_core::profile_xml::parse_element;

    use super::super::box_lines::{chip_of, short_controls};

    fn prop(name: &str, value: &str) -> String {
        format!("<property><name>{name}</name><value>{value}</value></property>")
    }

    fn vjoy_chip(input_type: &str, id: u32) -> String {
        let xml = format!(
            "<action id=\"a\" type=\"map-to-vjoy\">{}{}{}</action>",
            prop("vjoy-device-id", "1"),
            prop("vjoy-input-type", input_type),
            prop("vjoy-input-id", &id.to_string()),
        );
        gremlin_actions::registry::install();
        // The facts know no vJoy device, so the box's own mark for an unsendable target comes first.
        let chip = chip_of(&NoFacts, &parse_element(&xml).unwrap());
        chip.replacen("\u{26a0} ", "", 1)
    }

    #[test]
    fn the_kind_is_short_and_the_control_names_are_shortened() {
        assert_eq!(vjoy_chip("button", 7), "Map \u{b7} vJoy 1 B7");
        assert_eq!(vjoy_chip("axis", 1), "Map \u{b7} vJoy 1 X");
        assert_eq!(vjoy_chip("axis", 4), "Map \u{b7} vJoy 1 XR");
        assert_eq!(vjoy_chip("hat", 1), "Map \u{b7} vJoy 1 H1");
        gremlin_actions::registry::install();
        let change = format!(
            "<action id=\"c\" type=\"change-mode\">{}</action>",
            prop("change-type", "Switch")
        );
        assert!(
            chip_of(&NoFacts, &parse_element(&change).unwrap()).starts_with("Mode"),
            "a short kind word"
        );
    }

    #[test]
    fn every_control_name_has_its_short_form() {
        for (full, short) in [
            ("Button 12", "B12"),
            ("X Axis", "X"),
            ("Y Axis", "Y"),
            ("Z Axis", "Z"),
            ("X Rotation", "XR"),
            ("Y Rotation", "YR"),
            ("Z Rotation", "ZR"),
            ("Slider 1", "S1"),
            ("Slider 2", "S2"),
            ("Hat 3", "H3"),
            ("vJoy 2 Slider 2", "vJoy 2 S2"),
            ("Combat", "Combat"),
        ] {
            assert_eq!(short_controls(full), short, "{full}");
        }
    }

    #[test]
    fn a_kind_with_no_short_name_shows_its_full_title() {
        gremlin_actions::registry::install();
        let plugin = "<action id=\"p\" type=\"plugin-thing\"></action>";
        let chip = chip_of(&NoFacts, &parse_element(plugin).unwrap());
        assert!(chip.starts_with("plugin-thing"), "{chip}");
        let declared = gremlin_core::action_registry::chip_name("map-to-vjoy");
        assert_eq!(declared, "Map");
    }
}
