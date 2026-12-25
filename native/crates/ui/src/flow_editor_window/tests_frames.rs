// SPDX-License-Identifier: GPL-3.0-only

//! The chart's labelled frames in the Binding Flow Editor (16 S341-S345, D-16-FRAMES): a drag
//! of a frame carries exactly what sits fully inside it, as one Undo step, in every view; a
//! Ctrl+drag moves the frame alone; Delete takes only the frame; Tidy never moves a frame or a
//! box because of one; the chart JSON lists the frames. Every test fails on the old code: there
//! were no frames (`FlowEditor::add_frame`, `move_frame` and the chart's `frames` did not exist).

use std::collections::HashMap;

use gremlin_core::flow::{Frame, Place};
use gremlin_core::flow_layout::BOX;

use super::tests::{editor, fake, parsed, STICK};
use super::FlowEditor;

/// Every drawn item's drawn place, by the chart last made.
fn drawn_all(ed: &FlowEditor) -> HashMap<String, Place> {
    ed.with_chart(|c| {
        c.items
            .iter()
            .map(|(id, at, _)| (id.clone(), *at))
            .collect()
    })
    .unwrap()
}

fn frames(ed: &FlowEditor) -> Vec<Frame> {
    ed.read(|m| m.frames().to_vec()).unwrap()
}

fn rect(f: &Frame) -> (i32, i32, i32, i32) {
    (f.x, f.y, f.width, f.height)
}

/// A frame round Button 1's control box, its gates and its Tempo box (all fully inside), whose
/// right edge cuts its first Key A box in half (not fully inside): its id and rectangle.
fn frame_round_button_1(ed: &mut FlowEditor) -> (String, (i32, i32, i32, i32)) {
    let at = drawn_all(ed);
    let (s1, k1) = (at["s1"], at["k1"]);
    let (x, y) = (s1.x - 10, s1.y - 10);
    let (w, h) = (k1.x + BOX.w / 2 - x, BOX.h + 20);
    let answer = parsed(&ed.add_frame(x, y, w, h, ""));
    let id = answer["frame"].as_str().unwrap().to_owned();
    (id, (x, y, w, h))
}

/// 16 S342: a drag of a frame moves it and exactly the items fully inside it when the drag
/// starts (the control box with its gates, the Tempo box), all by the same offset as ONE Undo
/// step; a box partly inside and every other item stay. Undo puts all of it back.
#[test]
fn a_carried_move_is_one_undo_step_that_moves_exactly_what_is_fully_inside() {
    let env = fake();
    let mut ed = editor(&env);
    let (id, (x, y, w, h)) = frame_round_button_1(&mut ed);
    assert_eq!(ed.undo_text(), "Undo Insert Frame");
    assert_eq!(
        ed.selection().frames,
        std::slice::from_ref(&id),
        "a new frame is selected"
    );
    let before = drawn_all(&ed);
    let inside = ["s1", "s1/mode", "t1"];
    assert_eq!(ed.move_frame(&id, x + 300, y + 500, false), "");
    assert_eq!(ed.undo_text(), "Undo Move frame Frame");
    assert_eq!(rect(&frames(&ed)[0]), (x + 300, y + 500, w, h));
    let after = drawn_all(&ed);
    for (item, was) in &before {
        let moved = inside.contains(&item.as_str()) || item == "s1/claim";
        let want = if moved {
            Place {
                x: was.x + 300,
                y: was.y + 500,
            }
        } else {
            *was
        };
        assert_eq!(after[item], want, "{item}");
    }
    assert_eq!(ed.undo(), "");
    assert_eq!(drawn_all(&ed), before, "one Undo puts every item back");
    assert_eq!(rect(&frames(&ed)[0]), (x, y, w, h));
    assert_eq!(ed.undo_text(), "Undo Insert Frame");
}

/// 16 S342: Ctrl+drag (`alone`) moves the frame and nothing else; a resize moves nothing else.
#[test]
fn a_ctrl_move_or_a_resize_moves_the_frame_alone() {
    let env = fake();
    let mut ed = editor(&env);
    let (id, (x, y, w, h)) = frame_round_button_1(&mut ed);
    let before = drawn_all(&ed);
    assert_eq!(ed.move_frame(&id, x + 300, y + 500, true), "");
    assert_eq!(rect(&frames(&ed)[0]), (x + 300, y + 500, w, h));
    assert_eq!(drawn_all(&ed), before);
    assert_eq!(ed.resize_frame(&id, x, y, w + 400, h + 400), "");
    assert_eq!(ed.undo_text(), "Undo Resize frame Frame");
    assert_eq!(rect(&frames(&ed)[0]), (x, y, w + 400, h + 400));
    assert_eq!(drawn_all(&ed), before);
}

/// 16 S342: Delete with a frame selected takes the frame only; what was inside stays; Undo
/// brings the frame back. A rename names the step.
#[test]
fn deleting_a_frame_keeps_what_was_inside() {
    let env = fake();
    let mut ed = editor(&env);
    let (id, _) = frame_round_button_1(&mut ed);
    assert_eq!(ed.rename_frame(&id, " Throttle "), "");
    assert_eq!(ed.undo_text(), "Undo Rename frame Throttle");
    let before = drawn_all(&ed);
    assert_eq!(ed.select_box("t1", false), "");
    assert!(
        ed.selection().frames.is_empty(),
        "a box selection has no frame"
    );
    assert_eq!(ed.select_frame(&id, false), "");
    assert!(ed.selection().boxes.is_empty(), "a frame is selected alone");
    assert_eq!(
        parsed(&ed.selection_json())["frames"],
        serde_json::json!([id])
    );
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(ed.undo_text(), "Undo Delete frame Throttle");
    assert!(frames(&ed).is_empty());
    assert!(ed.selection().frames.is_empty());
    assert_eq!(drawn_all(&ed), before, "nothing inside went");
    assert_eq!(ed.undo(), "");
    assert_eq!(frames(&ed)[0].label, "Throttle");
    assert_eq!(ed.delete_frame(&id), "");
    assert!(frames(&ed).is_empty());
    assert_eq!(drawn_all(&ed), before);
}

/// 16 S344: Tidy Everything never moves a frame and never moves a box because of one: with a
/// frame over Button 1's boxes every item lands where it lands with no frame.
#[test]
fn tidy_never_moves_a_frame_or_a_box_because_of_one() {
    let plain_env = fake();
    let mut plain = editor(&plain_env);
    let env = fake();
    let mut ed = editor(&env);
    let (id, (x, y, w, h)) = frame_round_button_1(&mut ed);
    assert_eq!(ed.move_frame(&id, x + 40, y + 40, true), "");
    for e in [&mut plain, &mut ed] {
        assert_eq!(e.move_box("t1", 900, 900), "");
        assert_eq!(e.tidy_everything(), "");
    }
    assert_eq!(drawn_all(&ed), drawn_all(&plain));
    assert_eq!(rect(&frames(&ed)[0]), (x + 40, y + 40, w, h));
    let one = frames(&ed)[0].id.clone();
    assert_eq!(ed.select_box("t1", false), "");
    assert_eq!(ed.tidy_selection(), "");
    assert_eq!(rect(&frames(&ed)[0]), (x + 40, y + 40, w, h), "{one}");
}

/// 16 S345: the chart JSON lists each frame's id, label, world rectangle and what a drag would
/// carry now (a carried control box's gates with it), and the chart's bounds hold every frame.
#[test]
fn the_chart_lists_the_frames_and_holds_them() {
    let env = fake();
    let mut ed = editor(&env);
    let (id, (x, y, w, h)) = frame_round_button_1(&mut ed);
    let chart = parsed(&ed.chart_json());
    let frame = &chart["frames"][0];
    assert_eq!(frame["id"], id.as_str());
    assert_eq!(frame["label"], "Frame");
    assert_eq!(
        frame["rect"],
        serde_json::json!({"x": x, "y": y, "w": w, "h": h})
    );
    let inside: Vec<&str> = frame["inside"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(inside.contains(&"s1") && inside.contains(&"s1/mode") && inside.contains(&"t1"));
    assert!(
        !inside.contains(&"k1"),
        "a box partly inside is not carried"
    );
    let far = parsed(&ed.add_frame(6000, 4000, 300, 200, "Far"));
    assert!(far["frame"].is_string());
    let bounds = &parsed(&ed.chart_json())["bounds"];
    let right = bounds["x"].as_i64().unwrap() + bounds["w"].as_i64().unwrap();
    let bottom = bounds["y"].as_i64().unwrap() + bounds["h"].as_i64().unwrap();
    assert!(right >= 6300 && bottom >= 4200, "{bounds}");
}

/// The ids the chart JSON lists inside frame `id`.
fn inside_of(ed: &FlowEditor, id: &str) -> Vec<String> {
    let chart = parsed(&ed.chart_json());
    chart["frames"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .unwrap()["inside"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// 16 S342, S345: a frame fully inside another is in the outer frame's `inside` (what a drag
/// carries now, so the drag's picture moves it with the boxes), and the outer frame's move
/// carries it; the outer frame is not inside the inner one. Old code: `inside` listed the drawn
/// items only, so the inner frame stayed put on screen and jumped when the mouse was let go.
#[test]
fn an_inner_frame_is_listed_inside_and_carried() {
    let env = fake();
    let mut ed = editor(&env);
    let (outer, (x, y, _, _)) = frame_round_button_1(&mut ed);
    let inner = parsed(&ed.add_frame(x + 5, y + 5, BOX.w, BOX.h, "Inner"))["frame"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        inside_of(&ed, &outer).contains(&inner),
        "the outer frame lists the inner one"
    );
    assert!(!inside_of(&ed, &inner).contains(&outer));
    assert_eq!(ed.move_frame(&outer, x + 300, y + 500, false), "");
    let moved = frames(&ed).into_iter().find(|f| f.id == inner).unwrap();
    assert_eq!(rect(&moved), (x + 305, y + 505, BOX.w, BOX.h));
}

/// 16 S342 (decided by the writer): a frame carries what is fully inside it on the world plane
/// in every view, so in the view of one control it still carries a binding that view doesn't
/// draw.
#[test]
fn a_frame_carries_the_same_items_in_the_view_of_one_control() {
    let env = fake();
    let mut ed = editor(&env);
    let at = drawn_all(&ed);
    let rc1 = at["rc1"];
    let (x, y) = (rc1.x - 10, rc1.y - 10);
    let id = parsed(&ed.add_frame(x, y, BOX.w + 20, BOX.h + 20, ""))["frame"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(ed.show_control(STICK, "button 1", ""), "");
    assert!(
        !drawn_all(&ed).contains_key("rc1"),
        "the view doesn't draw the X Axis binding"
    );
    assert_eq!(ed.move_frame(&id, x + 100, y + 700, false), "");
    assert_eq!(ed.show_everything(), "");
    assert_eq!(
        drawn_all(&ed)["rc1"],
        Place {
            x: rc1.x + 100,
            y: rc1.y + 700
        }
    );
}
