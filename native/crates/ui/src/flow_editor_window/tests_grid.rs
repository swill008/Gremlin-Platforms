// SPDX-License-Identifier: GPL-3.0-only

//! The Flow Editor's ruler guides and Snap to Grid in Rust (16 S339, S340; D-16-NO-BANDS):
//! `flowEditor.guide.add/move/remove` are each one Move step saved with the profile's layout
//! and drawn from the chart's `guides`; a picked control with no binding lands on the grid
//! while Snap to Grid is on. Every test fails on the old code: there were no guides, no
//! `guides` in the chart and no snap grid (the pending box sat at `{LEFT, rest_top}`).

use gremlin_core::flow::grid::Guides;
use serde_json::{json, Value};

use super::tests::{editor, fake, parsed, set_running, STICK};

fn guides_of(ed: &super::FlowEditor) -> Value {
    parsed(&ed.chart_json())["guides"].clone()
}

/// A guide dragged out of a ruler, moved and dragged back: each one step named for what it did,
/// drawn from the chart's `guides`, saved with the profile; Undo puts them back.
#[test]
fn a_guide_is_added_moved_and_deleted_as_one_step_each() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(guides_of(&ed), json!({"xs": [], "ys": []}));
    assert_eq!(ed.guide_add("x", 400), "");
    assert_eq!(ed.undo_text(), "Undo Add Guide");
    assert_eq!(ed.guide_add("y", 160), "");
    assert_eq!(guides_of(&ed), json!({"xs": [400], "ys": [160]}));
    assert_eq!(ed.guide_move("x", 0, 480), "");
    assert_eq!(ed.undo_text(), "Undo Move Guide");
    assert_eq!(guides_of(&ed), json!({"xs": [480], "ys": [160]}));
    assert_eq!(ed.guide_remove("y", 0), "");
    assert_eq!(ed.undo_text(), "Undo Delete Guide");
    assert_eq!(guides_of(&ed), json!({"xs": [480], "ys": []}));
    let text = env.with_model(|m| m.xml_text());
    assert!(text.contains(r#"<place guide="x" x="480"/>"#), "{text}");
    assert_eq!(ed.undo(), "");
    assert_eq!(ed.undo(), "");
    assert_eq!(guides_of(&ed), json!({"xs": [400], "ys": [160]}));
    assert_eq!(
        env.with_model(|m| m.guides().clone()),
        Guides {
            xs: vec![400],
            ys: vec![160]
        }
    );
}

/// 04 S49: a guide is a place, so the guides change while the profile is running.
#[test]
fn guides_change_while_the_profile_is_running() {
    let env = fake();
    let mut ed = editor(&env);
    set_running(&env, true);
    assert_eq!(ed.guide_add("y", -24), "");
    assert_eq!(guides_of(&ed), json!({"xs": [], "ys": [-24]}));
}

/// The control API's mistakes: an axis that isn't x or y, a guide that isn't there.
#[test]
fn a_guide_that_is_not_there_is_refused_with_no_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.guide_add("z", 1), "No guide axis z: give x or y.");
    assert_eq!(ed.guide_move("x", 0, 8), "No x guide 0.");
    assert_eq!(ed.guide_remove("y", -1), "No y guide -1.");
    assert_eq!(ed.undo_text(), "Undo");
    assert!(env.with_model(|m| m.guides().is_empty()));
}

/// The pending box of a picked control with no binding (16 S63; its place is the next free row,
/// D-16-NO-BANDS's `Laid::next_row`) lands on the grid while Snap to Grid is on, rounded UP to
/// the grid's next line as every first place is (`flow::grid::snap_up`; a drop rounds to the
/// nearest), and back where it was once it is off.
#[test]
fn a_picked_control_with_no_binding_lands_on_the_grid_while_snap_is_on() {
    let env = fake();
    let mut ed = editor(&env);
    ed.show_control(STICK, "button 3", "Default");
    let pending = |ed: &super::FlowEditor| {
        let chart = parsed(&ed.chart_json());
        chart["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["pending"] == true)
            .map(|b| b["place"].clone())
            .unwrap()
    };
    let off = pending(&ed);
    let (x, y) = (off["x"].as_i64().unwrap(), off["y"].as_i64().unwrap());
    assert!(
        x % 400 != 0 || y % 400 != 0,
        "the test needs a place off the grid: {off}"
    );
    assert_eq!(ed.set_snap_grid(400), "");
    assert_eq!(ed.snap_grid(), Some(400));
    let on = pending(&ed);
    let snap = |v: i64| (v + 399).div_euclid(400) * 400;
    assert_eq!(on, json!({"x": snap(x), "y": snap(y)}));
    assert_eq!(env.with_model(|m| m.new_item_grid()), Some(400));
    assert_eq!(ed.set_snap_grid(0), "");
    assert_eq!(pending(&ed), off);
    assert_eq!(env.with_model(|m| m.new_item_grid()), None);
}

/// View › Clear Guides (the user's answer to grid question 22 a): every guide goes in one step
/// "Clear Guides" that Undo puts back; with no guide it makes no step.
#[test]
fn clear_guides_takes_every_guide_in_one_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.guides_clear(), "");
    assert_eq!(ed.undo_text(), "Undo", "no guide, no step");
    assert_eq!(ed.guide_add("x", 40), "");
    assert_eq!(ed.guide_add("y", 80), "");
    assert_eq!(ed.guides_clear(), "");
    assert_eq!(ed.undo_text(), "Undo Clear Guides");
    assert_eq!(guides_of(&ed), json!({"xs": [], "ys": []}));
    assert_eq!(ed.undo(), "");
    assert_eq!(guides_of(&ed), json!({"xs": [40], "ys": [80]}));
}
