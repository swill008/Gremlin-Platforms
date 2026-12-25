// SPDX-License-Identifier: GPL-3.0-only

//! A central box is selected like any box (16 S72; the user, 2026-12-24 ~17:07: "approved as
//! recommended" to question 37 a: a central box is "selectable like any box. A click selects it,
//! it joins area select and Align, Delete splits it back into gates (as Split into Gates does)"),
//! through the window's real path: `select_box`, `select_area`, `select_all`, `align`,
//! `move_box`, `delete_selection`, Undo and Redo. Its item id is `central/<central-box id>`
//! (`flow::central_id`).
//!
//! Every test fails on a7e14ab94: there the chart has no `central/` item, so `select_box`
//! refuses "No box is named central/jm.", an area or Select All never holds it, `move_box`
//! refuses it, and Delete with nothing selected changes nothing.

use gremlin_core::flow::Place;
use gremlin_core::flow_layout::joined::joined_of;
use gremlin_core::flow_layout::{BOX, COLUMN};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

use super::tests_central::{
    binding, box_of, chart_of, editor, env_with, lane, only, place, Env, SIX, STICK,
};
use super::FlowEditor;

const MODE_BOX: &str = "central/jm";
const CLAIM_BOX: &str = "central/jc";

/// Default's Mode gate joined (`jm`), placed by the gates' rules.
fn mode_only() -> String {
    r#"
    <flow-layout>
        <central-box id="jm" mode="Default" gate="mode"/>
    </flow-layout>"#
        .to_owned()
}

/// Default's Mode gate (`jm`) and the stick's Claim gate (`jc`) joined.
fn mode_and_claim() -> String {
    format!(
        r#"
    <flow-layout>
        <central-box id="jm" mode="Default" gate="mode"/>
        <central-box id="jc" mode="Default" gate="claim" device="{STICK}"/>
    </flow-layout>"#
    )
}

fn selected(ed: &FlowEditor) -> Vec<String> {
    ed.selection().boxes.clone()
}

/// A central box's drawn place and size: (x, y, w, h).
fn rect_of(ed: &FlowEditor, kind: &str) -> (i32, i32, i32, i32) {
    let gate = only(&lane(&chart_of(ed), "Default"), kind).clone();
    let at = place(&gate["place"]);
    let n = |k: &str| i32::try_from(gate["size"][k].as_i64().expect("a size")).unwrap();
    (at.x, at.y, n("w"), n("h"))
}

fn drawn(ed: &FlowEditor, id: &str) -> Place {
    place(&box_of(&chart_of(ed), id)["place"])
}

/// A start's drawn place (a binding's entry of the chart).
fn start_at(ed: &FlowEditor, start: &str) -> Place {
    place(&binding(&lane(&chart_of(ed), "Default"), start)["place"])
}

fn joined_place(env: &Env) -> Option<Place> {
    joined_of(env.model.lock().unwrap().document())
        .first()
        .and_then(|j| j.place)
}

/// "A click selects it": `select_box` takes `central/jm` alone, Ctrl adds a box to it and takes
/// it out again, and the control API's name for it is its id. Fails on a7e14ab94: `select_box`
/// refuses "No box is named central/jm." and `box_named` answers not_found.
#[test]
fn a_click_selects_a_central_box_like_any_box() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(selected(&ed), [MODE_BOX]);
    assert_eq!(ed.select_box("ks1", true), "");
    assert_eq!(selected(&ed), [MODE_BOX, "ks1"]);
    assert_eq!(ed.select_box(MODE_BOX, true), "");
    assert_eq!(selected(&ed), ["ks1"]);
    let named: Value = serde_json::from_str(&ed.box_named(MODE_BOX)).expect("JSON");
    assert_eq!(named, json!({"box": MODE_BOX}));
    let none: Value = serde_json::from_str(&ed.box_named("central/nope")).expect("JSON");
    assert_eq!(none["code"], "not_found", "{none}");
    assert_ne!(ed.select_box("central/nope", false), "");
}

/// "It joins area select": an area over the Mode box's drawn rectangle selects it, one away from
/// it doesn't; while paused an area over the Pause box alone (it follows its Claim box and is no
/// item) takes no central box. Fails on a7e14ab94: no central box is among the chart's items.
#[test]
fn an_area_over_a_central_box_selects_it() {
    let env = env_with(&SIX, "Default", &mode_and_claim());
    let mut ed = editor(&env);
    let (x, y, w, h) = rect_of(&ed, "mode");
    assert_eq!(ed.select_area(x - 2, y - 2, w + 4, h + 4), "");
    assert!(
        selected(&ed).contains(&MODE_BOX.to_owned()),
        "{:?}",
        selected(&ed)
    );
    assert_eq!(ed.select_area(x - 2000, y, 10, 10), "");
    assert!(!selected(&ed).contains(&MODE_BOX.to_owned()));

    env.paused.store(true, Ordering::SeqCst);
    let (px, py, pw, ph) = rect_of(&ed, "pause");
    let (cx, _, cw, _) = rect_of(&ed, "claim");
    assert_eq!(px, cx + COLUMN);
    assert!(px > cx + cw, "the Pause box is clear of its Claim box");
    assert_eq!(ed.select_area(px + 1, py + 1, pw - 2, ph - 2), "");
    assert!(
        !selected(&ed).contains(&CLAIM_BOX.to_owned()),
        "{:?}",
        selected(&ed)
    );
}

/// "A band or Select All takes it": Select All holds the Mode and the Claim box with every
/// path's control box and action box. Fails on a7e14ab94: it holds no `central/` id.
#[test]
fn select_all_takes_the_central_boxes() {
    let env = env_with(&SIX, "Default", &mode_and_claim());
    let mut ed = editor(&env);
    assert_eq!(ed.select_all(), "");
    let all = selected(&ed);
    for id in [MODE_BOX, CLAIM_BOX, "s1", "ks6"] {
        assert!(all.contains(&id.to_owned()), "{id}: {all:?}");
    }
    assert_eq!(all.iter().filter(|id| *id == CLAIM_BOX).count(), 1);
}

/// "It joins ... Align": Align Right of the Mode box and a path's action box lines the central
/// box up with the box, as one step that saves the box's world point in `<central-box x y>`; one
/// Undo puts it back where the gates' rules drew it. Fails on a7e14ab94: `select_box` refuses
/// "No box is named central/jm.".
#[test]
fn align_lines_a_central_box_up_with_a_box_in_one_step() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    let (x, y, _, _) = rect_of(&ed, "mode");
    let ks3 = drawn(&ed, "ks3");
    assert!(ks3.x > x, "the box is right of the Mode box");
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(ed.select_box("ks3", true), "");
    assert_eq!(ed.align("right"), "");
    assert_eq!(ed.undo_text(), "Undo Align Right");
    assert_eq!(joined_place(&env), Some(Place { x: ks3.x, y }));
    assert_eq!(rect_of(&ed, "mode").0, ks3.x);
    assert_eq!(drawn(&ed, "ks3"), ks3);
    ed.undo();
    assert_eq!(joined_place(&env), None);
    assert_eq!(rect_of(&ed, "mode").0, x);
}

/// "A move of the selection moves it": `move_box` of `central/jm` with a box selected moves the
/// box by the same offset, as one step ("Move 2 boxes"), the selection kept; alone it is "Move
/// Central Box"; Undo puts each back. Fails on a7e14ab94: `move_box` refuses "No box is named
/// central/jm.".
#[test]
fn a_move_of_a_central_box_carries_the_selection() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    let (x, y, _, _) = rect_of(&ed, "mode");
    let ks1 = drawn(&ed, "ks1");
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(ed.select_box("ks1", true), "");
    assert_eq!(ed.move_box(MODE_BOX, x + 60, y + 40), "");
    assert_eq!(ed.undo_text(), "Undo Move 2 boxes");
    assert_eq!(
        joined_place(&env),
        Some(Place {
            x: x + 60,
            y: y + 40
        })
    );
    assert_eq!(
        drawn(&ed, "ks1"),
        Place {
            x: ks1.x + 60,
            y: ks1.y + 40
        }
    );
    assert_eq!(selected(&ed), [MODE_BOX, "ks1"]);
    ed.undo();
    assert_eq!((rect_of(&ed, "mode").0, rect_of(&ed, "mode").1), (x, y));
    assert_eq!(drawn(&ed, "ks1"), ks1);

    assert_eq!(ed.select_none(), "");
    assert_eq!(ed.move_box(MODE_BOX, x + 8, y), "");
    assert_eq!(ed.undo_text(), "Undo Move Central Box");
    assert_eq!(joined_place(&env), Some(Place { x: x + 8, y }));
    assert_eq!(drawn(&ed, "ks1"), ks1);
}

/// "Delete splits it back into gates (as Split into Gates does)": Delete of the Mode box alone
/// is the step "Split into Gates", allowed while the profile runs (layout only), and leaves the
/// same chart as Split into Gates; Undo brings the box back, Redo splits it again. Fails on
/// a7e14ab94: the box can't be selected, so Delete has nothing to act on.
#[test]
fn delete_of_a_central_box_alone_splits_it_as_split_into_gates_does() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    let before = chart_of(&ed);
    let own = |chart: &Value| binding(&lane(chart, "Default"), "s1")["gate_places"].clone();
    assert!(
        own(&before).get("mode").is_none(),
        "joined: no own Mode gate"
    );
    env.running.store(true, Ordering::SeqCst);
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(ed.delete_selection(), "");
    env.running.store(false, Ordering::SeqCst);
    assert_eq!(ed.undo_text(), "Undo Split into Gates");
    assert!(joined_of(env.model.lock().unwrap().document()).is_empty());
    assert!(selected(&ed).is_empty());
    let by_delete = chart_of(&ed);
    let default = lane(&by_delete, "Default");
    assert!(default["central"].as_array().is_some_and(Vec::is_empty));
    assert!(
        own(&by_delete).get("mode").is_some(),
        "split: its own Mode gate again"
    );

    ed.undo();
    assert_eq!(chart_of(&ed)["central"], before["central"]);
    ed.redo();
    assert_eq!(chart_of(&ed)["bindings"], by_delete["bindings"]);
    ed.undo();
    assert_eq!(ed.split_central("jm"), "");
    let by_split = chart_of(&ed);
    assert_eq!(by_split["bindings"], by_delete["bindings"]);
    assert_eq!(by_split["central"], by_delete["central"]);
}

/// Delete of the Mode box with a path's action box deletes the box and splits the central box
/// in ONE step ("Delete selection"), one Undo brings both back; while the profile runs the whole
/// step is refused (deleting a box is not layout) and nothing changes. Fails on a7e14ab94: the
/// central box can't be selected, so only the box is deleted.
#[test]
fn delete_with_a_box_splits_and_deletes_in_one_step() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(ed.select_box("ks2", true), "");
    env.running.store(true, Ordering::SeqCst);
    assert_ne!(ed.delete_selection(), "");
    assert_eq!(joined_of(env.model.lock().unwrap().document()).len(), 1);
    assert!(env.model.lock().unwrap().document().action("ks2").is_some());
    env.running.store(false, Ordering::SeqCst);

    assert_eq!(ed.delete_selection(), "");
    assert_eq!(ed.undo_text(), "Undo Delete selection");
    assert!(joined_of(env.model.lock().unwrap().document()).is_empty());
    assert!(env.model.lock().unwrap().document().action("ks2").is_none());
    ed.undo();
    assert_eq!(joined_of(env.model.lock().unwrap().document()).len(), 1);
    assert!(env.model.lock().unwrap().document().action("ks2").is_some());
    assert_eq!(only(&lane(&chart_of(&ed), "Default"), "mode")["id"], "jm");
}

/// "It joins ... Align" (Distribute is on Align's menu, 16 S101): Distribute Across of a path's
/// start, the Mode box and an action box puts the Mode box, the middle one, halfway between them
/// as one step that saves its world point in `<central-box x y>`; the two boxes stay; one Undo
/// puts it back. Fails on a7e14ab94: `move_box` refuses "No box is named central/jm.".
#[test]
fn distribute_spaces_a_central_box_between_two_boxes_in_one_step() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    let (x, y, w, _) = rect_of(&ed, "mode");
    let (s1, ks3) = (start_at(&ed, "s1"), drawn(&ed, "ks3"));
    assert!(s1.x < x && x < ks3.x, "the Mode box is between the boxes");
    // flow_layout::distribute's rule: the gaps either side of the middle item are equal.
    let halfway = s1.x + BOX.w + (ks3.x - s1.x - BOX.w - w).div_euclid(2);
    // Off halfway first, so Distribute has to move it.
    assert_eq!(ed.move_box(MODE_BOX, halfway + 10, y), "");
    for (id, add) in [("s1", false), (MODE_BOX, true), ("ks3", true)] {
        assert_eq!(ed.select_box(id, add), "");
    }
    assert_eq!(ed.distribute("horizontal"), "");
    assert_eq!(ed.undo_text(), "Undo Distribute Across");
    assert_eq!(joined_place(&env), Some(Place { x: halfway, y }));
    assert_eq!(rect_of(&ed, "mode").0, halfway);
    assert_eq!((start_at(&ed, "s1"), drawn(&ed, "ks3")), (s1, ks3));
    ed.undo();
    assert_eq!(joined_place(&env), Some(Place { x: halfway + 10, y }));
}

/// The chart's item for a central box is `central/` and its `<central-box>` id (the one owner,
/// `flow::central_id`, is pinned by core `flow::items`), and its saved place is its drawn place.
/// Fails on a7e14ab94: `select_box` refuses "No box is named central/jm.".
#[test]
fn the_central_item_id_is_central_and_the_joined_id() {
    let env = env_with(&SIX, "Default", &mode_only());
    let mut ed = editor(&env);
    assert_eq!(ed.select_box(MODE_BOX, false), "");
    assert_eq!(
        ed.saved_now(MODE_BOX).map(|p| p.x),
        Some(rect_of(&ed, "mode").0)
    );
}
