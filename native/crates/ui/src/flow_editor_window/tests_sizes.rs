// SPDX-License-Identifier: GPL-3.0-only

//! Sizes (gates design pass: LG3 29 a-33 a; 16 S96, S99-S102, S324, S371): every item of the
//! chart carries its drawn `size`, a resize is one Move step that saves the size with the place,
//! Reset Size and Reset All Sizes take it away, a gate's wrapped lines make it taller, and Tidy
//! keeps what the person gave. Each runs the editor's real rules over the profile's real model.
//! Every test fails on the code before the pass: there was no size on an item and no resize call.

use gremlin_core::flow_layout::{self, BOX};
use serde_json::{json, Value};

use super::sizes::{ALL_NORMAL, HAS_NORMAL, NAME_A_SIDE, NO_RESIZE, SELECT_BOX};
use super::tests::{editor, fake, parsed, set_running, Fake};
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
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, -1), "");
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
    assert_eq!(ed.resize_item("s1/mode", at.x, at.y, 200, 96), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Resize Mode gate"));
    let chart_after = chart(&ed);
    let s1 = entry(&chart_after, "bindings", "start", "s1");
    assert_eq!(
        s1["gate_sizes"]["mode"],
        json!({"w": 200, "h": 96, "saved": true})
    );
    assert_eq!(s1["gates_fold"], false, "a sized gate is not folded (39 a)");
}

/// The words: a call with no side, the inherited chip (not sizable), an item the chart doesn't
/// draw.
#[test]
fn a_resize_says_why_it_cannot() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.resize_item("k1", 0, 0, -1, -1), NAME_A_SIDE);
    assert_eq!(ed.resize_item("inherited/Combat", 0, 0, 200, -1), NO_RESIZE);
    assert_eq!(
        ed.resize_item("nope", 0, 0, 200, -1),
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
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80), "");
    assert_eq!(ed.resize_item("k2", k2.x, k2.y, 220, -1), "");
    assert_eq!(saved(&env), 2);
    assert_eq!(ed.reset_sizes("k1"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Reset Size"));
    assert_eq!(saved(&env), 1);
    let kept = env.with_model(|m| flow_layout::places_of(m.document()).get("k1").copied());
    assert_eq!(kept, Some(k1), "the place stays");
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80), "");
    assert_eq!(ed.reset_sizes("k1,k2"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Reset 2 Sizes"));
    assert_eq!(saved(&env), 0);
    assert_eq!(ed.resize_item("k1", k1.x, k1.y, 240, 80), "");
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
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, -1), "");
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
    assert_eq!(ed.resize_item("k1", at.x, at.y, 240, 80), "");
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(saved(&env), 1);
    let chart_after = chart(&ed);
    let k1 = entry(&chart_after, "boxes", "id", "k1");
    assert_eq!(k1["size"], json!({"w": 240, "h": 80, "saved": true}));
}
