// SPDX-License-Identifier: GPL-3.0-only

//! Sizes (gates design pass: LG3 29 a-33 a; 16 S96, S99-S102, S324, S371): every item of the
//! chart carries its drawn `size`, a resize is one Move step that saves the size with the place,
//! Reset Size and Reset All Sizes take it away, a gate's wrapped lines make it taller, and Tidy
//! keeps what the person gave. Each runs the editor's real rules over the profile's real model.
//! Every test fails on the code before the pass: there was no size on an item and no resize call.

use gremlin_core::flow::Place;
use gremlin_core::flow_layout::central::TRUNK_GAP;
use gremlin_core::flow_layout::make_room::DOWN;
use gremlin_core::flow_layout::{self, Size, BOX};
use serde_json::{json, Value};

use super::sizes::{ALL_NORMAL, AUTO_ADJUST, HAS_NORMAL, NAME_A_SIDE, NO_RESIZE, SELECT_BOX};
use super::tests::{editor, fake, parsed, set_running, Fake};
use super::tests_central::{editor as central_editor, env_with, SIX};
use super::tests_values::{editor as values_editor, env as values_env};
use super::FlowEditor;

fn chart(ed: &FlowEditor) -> Value {
    parsed(&ed.chart_json())
}

fn undo_label(env: &Fake) -> Option<String> {
    env.with_model(|m| m.binding_undo_label())
}

fn entry<'c>(chart: &'c Value, list: &str, key: &str, id: &str) -> &'c Value {
    chart[list]
        .as_array()
        .and_then(|all| all.iter().find(|e| e[key] == id))
        .unwrap_or_else(|| panic!("no {list} entry {id}: {chart}"))
}

fn saved(env: &Fake) -> usize {
    env.with_model(|m| {
        flow_layout::sizes_of(m.document())
            .values()
            .filter(|s| !s.is_auto())
            .count()
    })
}

/// 31 a: every box, control box and gate carries `size {w, h, saved}`, a binding its `gate_sizes`
/// and `gate_rows`; nothing is saved to start with, and a gate is `BOX` size with one row.
#[test]
fn every_item_carries_its_drawn_size() {
    let env = fake();
    let ed = editor(&env);
    let chart = chart(&ed);
    let k1 = entry(&chart, "boxes", "id", "k1");
    assert_eq!(k1["size"]["w"], BOX.w);
    assert_eq!(k1["size"]["saved"], false);
    let s1 = entry(&chart, "bindings", "start", "s1");
    assert_eq!(s1["size"]["w"], BOX.w);
    assert_eq!(s1["size"]["saved"], false);
    assert_eq!(
        s1["gate_sizes"]["mode"],
        json!({"w": BOX.w, "h": BOX.h, "saved": false})
    );
    assert_eq!(s1["gate_rows"], json!({"mode": 1, "claim": 1}));
}

/// 31 a, 32 a: one `box.resize` call is one Move step "Resize <name>" that saves the drawn place
/// and the given sides only (an edge sets one side, the other stays automatic); the chart draws
/// the saved size and marks it `saved`; Undo takes it back.
#[test]
fn a_resize_is_one_step_that_saves_the_given_sides() {
    let env = fake();
    let mut ed = editor(&env);
    let at = ed
        .with_chart(|c| c.laid.drawn_place("k1"))
        .flatten()
        .unwrap();
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, -1, false), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Resize Key A"));
    assert_eq!(saved(&env), 1);
    let chart_after = chart(&ed);
    let k1 = entry(&chart_after, "boxes", "id", "k1");
    assert_eq!(k1["size"]["w"], 240);
    assert_eq!(k1["size"]["h"], BOX.h, "the other side stays automatic");
    assert_eq!(k1["size"]["saved"], true);
    assert_eq!(
        k1["place"],
        json!({"x": at.x, "y": at.y}),
        "a resize stamps the place"
    );
    let drawn = ed
        .with_chart(|c| c.items.iter().find(|(id, _, _)| id == "k1").map(|i| i.2))
        .flatten();
    assert_eq!(
        drawn.map(|s| s.w),
        Some(240),
        "the items of the chart are drawn at it"
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(saved(&env), 0);
}

/// 31 a: a gate is resized by its id, and a drag of the gate runs while the profile runs (16 S93).
#[test]
fn a_gate_resizes_by_its_id_and_while_running() {
    let env = fake();
    let mut ed = editor(&env);
    let at = ed
        .with_chart(|c| c.laid.drawn_place("s1/mode"))
        .flatten()
        .unwrap();
    set_running(&env, true);
    assert_eq!(ed.resize_item("s1/mode", at.x, at.y, 200, 96, false), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Resize Mode gate"));
    let chart_after = chart(&ed);
    let s1 = entry(&chart_after, "bindings", "start", "s1");
    assert_eq!(
        s1["gate_sizes"]["mode"],
        json!({"w": 200, "h": 96, "saved": true})
    );
    assert_eq!(s1["gates_fold"], false, "a sized gate is not folded (39 a)");
}

/// LG8, LG10 (the canvas sends a gate's drawn place, as a box's): a gate grown by its left and
/// top sides is drawn at the place given, with Auto-Adjust on and off; its saved place counts
/// from its control box, which the editor works out. Fails on a canvas that sent the place less
/// its control box's: the gate was drawn up and left by its control box's place.
#[test]
fn a_gate_grown_by_its_left_and_top_sides_is_drawn_at_the_place_given() {
    for invert in [false, true] {
        let env = fake();
        let mut ed = editor(&env);
        let (at, size) = drawn(&ed, "s1/mode");
        let to = Place {
            x: at.x - 16,
            y: at.y - 8,
        };
        assert_eq!(
            ed.resize_item("s1/mode", to.x, to.y, size.w + 16, size.h + 8, invert),
            ""
        );
        assert_eq!(
            drawn(&ed, "s1/mode"),
            (
                to,
                Size {
                    w: size.w + 16,
                    h: size.h + 8
                }
            )
        );
    }
}

/// The words: a call with no side, the inherited chip (not sizable), an item the chart doesn't
/// draw.
#[test]
fn a_resize_says_why_it_cannot() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.resize_item("k1", 0, 0, -1, -1, false), NAME_A_SIDE);
    assert_eq!(
        ed.resize_item("inherited/Combat", 0, 0, 200, -1, false),
        NO_RESIZE
    );
    assert_eq!(
        ed.resize_item("nope", 0, 0, 200, -1, false),
        "No box is named nope."
    );
    assert_eq!(saved(&env), 0);
}

/// 31 a: Reset Size takes both sides of the named items back (their places kept) as one step
/// "Reset Size" or "Reset 2 Sizes"; with none sized it says so; Reset All Sizes clears every one.
#[test]
fn reset_size_and_reset_all_sizes() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.reset_sizes("k1"), HAS_NORMAL);
    assert_eq!(ed.reset_sizes(""), SELECT_BOX);
    assert_eq!(ed.reset_all_sizes(), ALL_NORMAL);
    let k1 = ed
        .with_chart(|c| c.laid.drawn_place("k1"))
        .flatten()
        .unwrap();
    let k2 = ed
        .with_chart(|c| c.laid.drawn_place("k2"))
        .flatten()
        .unwrap();
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80, false), "");
    assert_eq!(ed.resize_item("k2", k2.x, k2.y, 220, -1, false), "");
    assert_eq!(saved(&env), 2);
    assert_eq!(ed.reset_sizes("k1"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Reset Size"));
    assert_eq!(saved(&env), 1);
    let kept = env.with_model(|m| flow_layout::places_of(m.document()).get("k1").copied());
    assert_eq!(kept, Some(k1), "the place stays");
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80, false), "");
    assert_eq!(ed.reset_sizes("k1,k2"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Reset 2 Sizes"));
    assert_eq!(saved(&env), 0);
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80, false), "");
    assert_eq!(ed.reset_all_sizes(), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Reset All Sizes"));
    assert_eq!(saved(&env), 0);
}

/// "" resets the selection (the right-clicked box when it is in it, else that box: the caller's
/// choice of ids).
#[test]
fn reset_size_with_no_ids_takes_the_selection() {
    let env = fake();
    let mut ed = editor(&env);
    let at = ed
        .with_chart(|c| c.laid.drawn_place("k1"))
        .flatten()
        .unwrap();
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, -1, false), "");
    assert_eq!(ed.select_box("k1", false), "");
    assert_eq!(ed.reset_sizes(""), "");
    assert_eq!(saved(&env), 0);
}

/// L24: the screen measures a gate's line wrapped to two rows (`measuredRows` names the gate), and
/// the gate is as tall as its rows; `gate_rows` says what the chart gave it.
#[test]
fn a_gate_is_as_tall_as_its_wrapped_rows() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.measured_rows(r#"{"s1/mode": 2}"#), "");
    let chart_after = chart(&ed);
    let s1 = entry(&chart_after, "bindings", "start", "s1");
    assert_eq!(s1["gate_rows"]["mode"], 2);
    let h = s1["gate_sizes"]["mode"]["h"].as_i64().unwrap();
    assert!(h > i64::from(BOX.h), "{s1}");
    assert_eq!(
        s1["gate_sizes"]["mode"]["saved"], false,
        "wrapping is not a saved size"
    );
    assert_eq!(s1["gate_rows"]["claim"], 1);
}

/// 33 a: Tidy keeps every size.
#[test]
fn tidy_keeps_the_sizes() {
    let env = fake();
    let mut ed = editor(&env);
    let at = ed
        .with_chart(|c| c.laid.drawn_place("k1"))
        .flatten()
        .unwrap();
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, 80, false), "");
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(saved(&env), 1);
    let chart_after = chart(&ed);
    let k1 = entry(&chart_after, "boxes", "id", "k1");
    assert_eq!(k1["size"], json!({"w": 240, "h": 80, "saved": true}));
}

/// An item's drawn place and size on the chart.
fn drawn(ed: &FlowEditor, id: &str) -> (Place, Size) {
    ed.with_chart(|c| {
        c.items
            .iter()
            .find(|(item, _, _)| item == id)
            .map(|(_, at, size)| (*at, *size))
    })
    .flatten()
    .unwrap_or_else(|| panic!("{id} is not drawn"))
}

/// LG8 56 a-58 a: Auto-Adjust Items While Resizing is on by default: growing k1 down over k2
/// below it moves k2 a row's gap below it, in the same one step "Resize Key A", and Undo puts
/// both back; with Alt (`invert`) the drag does the opposite: nothing else moves. Fails on the
/// old code: a resize moved nothing else (k2 stayed under k1).
#[test]
fn growing_a_box_moves_what_it_would_overlap_in_the_same_step() {
    for invert in [false, true] {
        let env = fake();
        let mut ed = editor(&env);
        let (k1, _) = drawn(&ed, "k1");
        let (k2, _) = drawn(&ed, "k2");
        assert!(k2.y > k1.y && k2.x == k1.x, "k2 is below k1: {k1:?} {k2:?}");
        let h = k2.y - k1.y + 20;
        assert_eq!(ed.resize_item("k1", k1.x, k1.y, -1, h, invert), "");
        assert_eq!(undo_label(&env).as_deref(), Some("Resize Key A"));
        let (now, _) = drawn(&ed, "k2");
        if invert {
            assert_eq!(now, k2, "Alt: nothing else moves");
        } else {
            assert_eq!(
                now,
                Place {
                    x: k2.x,
                    y: k1.y + h + DOWN
                }
            );
        }
        assert_eq!(ed.undo(), "");
        assert_eq!(drawn(&ed, "k2").0, k2, "one step: Undo puts k2 back");
        assert_eq!(saved(&env), 0);
    }
}

/// LG10 60 a, 61 a: with k1, k2 and s1 selected, resizing k1 resizes k2 (an action box too) to
/// the same new width in one step "Resize 2 Items"; s1 (a control box) keeps its size; one Undo
/// takes both back. Fails on the old code: only k1 was resized.
#[test]
fn resizing_a_selected_box_resizes_the_selected_boxes_of_its_kind() {
    let env = fake();
    let mut ed = editor(&env);
    for id in ["k1", "k2", "s1"] {
        assert_eq!(ed.select_box(id, true), "");
    }
    let (k1, _) = drawn(&ed, "k1");
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, -1, false), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Resize 2 Items"));
    assert_eq!(drawn(&ed, "k1").1.w, 240);
    assert_eq!(drawn(&ed, "k2").1.w, 240);
    assert_eq!(drawn(&ed, "s1").1.w, BOX.w, "another kind keeps its size");
    assert_eq!(saved(&env), 2);
    assert_eq!(ed.undo(), "");
    assert_eq!(saved(&env), 0);
}

/// LG8 58 a, 59 a: Options › Auto-Adjust Items While Resizing is the program's setting
/// `flow-editor-auto-adjust`, on by default and in `optionsJson`; `setOption` keeps it, true or
/// false only. Fails on the old code: there was no such setting ("There's no Options setting").
#[test]
fn auto_adjust_is_an_options_setting_on_by_default() {
    let env = values_env();
    let mut ed = values_editor(&env);
    assert_eq!(parsed(&ed.options_json())[AUTO_ADJUST], true);
    assert!(ed.auto_adjust());
    assert_eq!(ed.set_option(AUTO_ADJUST, "false"), "");
    assert_eq!(parsed(&ed.options_json())[AUTO_ADJUST], false);
    assert!(!ed.auto_adjust());
    assert_ne!(ed.set_option(AUTO_ADJUST, r#""yes""#), "");
}

/// LG7: the Mode central box dragged by its left side over its control column. With Auto-Adjust
/// the column moves left, each path's control box its trunk's room (`3 * TRUNK_GAP`) clear of
/// the box, and the box has its left trunk again; with Alt nothing moves, the box overlaps the
/// column and has no trunk. Fails on the old code: the column never moved.
#[test]
fn a_central_box_grown_over_its_column_moves_the_column_and_keeps_its_trunk() {
    const LAYOUT: &str =
        r#"<flow-layout><central-box id="jm" mode="Default" gate="mode"/></flow-layout>"#;
    let rights = |ed: &FlowEditor| -> Vec<i32> {
        SIX.iter()
            .map(|path| {
                let (at, size) = drawn(ed, path.0);
                at.x + size.w
            })
            .collect()
    };
    for invert in [false, true] {
        let env = env_with(&SIX, "Default", LAYOUT);
        let mut ed = central_editor(&env);
        let (at, size) = drawn(&ed, "central/jm");
        let column = rights(&ed).into_iter().max().unwrap();
        let x = column - 40;
        let w = at.x + size.w - x;
        assert_eq!(ed.resize_item("central/jm", x, at.y, w, -1, invert), "");
        let trunk = ed
            .with_chart(|c| {
                c.laid
                    .central
                    .iter()
                    .find(|g| g.id == "jm")
                    .and_then(|g| g.trunk_left)
            })
            .flatten();
        let now = rights(&ed);
        if invert {
            assert!(now.iter().all(|r| *r == column), "{now:?}");
            assert_eq!(trunk, None);
        } else {
            assert!(now.iter().all(|r| *r == x - 3 * TRUNK_GAP), "{now:?}");
            assert!(trunk.is_some());
        }
    }
}
