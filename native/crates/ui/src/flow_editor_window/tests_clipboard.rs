// SPDX-License-Identifier: GPL-3.0-only

//! The chart's right-click rows that hold something, and the picks (LG17 78 a, 79 a; 16
//! S386-S390): Cut, Copy and Paste Here; Copy and Paste Format of a box's size; Copy and Paste
//! Settings between boxes of the same kind; Select Same Kind; Show in Setup. Every test fails on
//! the old code: none of these calls existed (`clipboard.rs` is new).

use gremlin_core::action_write::read_string;
use gremlin_core::flow::{self, Place};
use gremlin_core::profile_xml::{Element, Node};

use super::clipboard::{NOTHING_HELD, NO_SAME_KIND, SAME_SETTINGS};
use super::tests::{editor, fake, parsed};
use super::FlowEditor;

fn drawn(ed: &FlowEditor, id: &str) -> (Place, (i32, i32)) {
    ed.with_chart(|c| {
        c.items
            .iter()
            .find(|(i, _, _)| i == id)
            .map(|(_, at, s)| (*at, (s.w, s.h)))
    })
    .flatten()
    .unwrap_or_else(|| panic!("{id} is drawn"))
}

/// 78 a: Copy holds the selected box; Paste Here makes an unconnected copy with its settings at
/// the right-clicked point, selected, as one step "Paste Key A"; Undo takes it away.
#[test]
fn copy_then_paste_here_makes_a_copy_at_the_point_as_one_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.paste_here(0, 0), NOTHING_HELD, "nothing held yet");
    ed.select_box("k1", false);
    assert_eq!(parsed(&ed.copy_selection())["copied"], 1);
    let answer = parsed(&ed.paste_here(2000, 1500));
    let id = answer["boxes"][0].as_str().unwrap().to_owned();
    assert_eq!(ed.undo_text(), "Undo Paste Key A");
    assert_eq!(ed.selection().boxes, std::slice::from_ref(&id));
    let (made, original) = env.with_model(|m| (m.action(&id).cloned(), m.action("k1").cloned()));
    let (made, original) = (made.unwrap(), original.unwrap());
    assert_eq!(
        flow::settings_of(&made).children,
        flow::settings_of(&original).children
    );
    assert!(flow::connections_of(&made).is_empty());
    assert_eq!(drawn(&ed, &id).0, Place { x: 2000, y: 1500 });
    assert_eq!(ed.undo(), "");
    assert!(
        env.with_model(|m| m.action(&id).is_none()),
        "Undo takes the copy away"
    );
}

/// 78 a: Cut deletes the selected boxes as one step "Cut <name>" and holds them; Paste Here
/// puts a copy back.
#[test]
fn cut_deletes_the_boxes_and_paste_brings_a_copy_back() {
    let env = fake();
    let mut ed = editor(&env);
    let was = env.with_model(|m| m.action("k2").cloned()).unwrap();
    ed.select_box("k2", false);
    assert_eq!(parsed(&ed.cut_selection())["copied"], 1);
    assert_eq!(ed.undo_text(), "Undo Cut Key A");
    assert!(env.with_model(|m| m.action("k2").is_none()));
    assert!(ed.selection().boxes.is_empty());
    let id = parsed(&ed.paste_here(0, 0))["boxes"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let made = env.with_model(|m| m.action(&id).cloned()).unwrap();
    assert_eq!(
        flow::settings_of(&made).children,
        flow::settings_of(&was).children
    );
}

/// 79 a: Copy Format holds a box's drawn size; Paste Format gives it to another box where it
/// is drawn, one Move step "Paste Format to Key A".
#[test]
fn paste_format_gives_the_copied_size_to_another_box() {
    let env = fake();
    let mut ed = editor(&env);
    let (at, _) = drawn(&ed, "t1");
    assert_eq!(ed.resize_item("t1", at.x, at.y, 340, 90, false), "");
    let held = drawn(&ed, "t1").1;
    assert_eq!(ed.copy_box_format("t1"), "");
    assert_eq!(ed.clipboard_json()["format"], true);
    let (k2_at, _) = drawn(&ed, "k2");
    assert_eq!(ed.paste_box_format("k2"), "");
    assert_eq!(ed.undo_text(), "Undo Paste Format to Key A");
    assert_eq!(drawn(&ed, "k2"), (k2_at, held));
}

/// 79 a: Paste Settings gives the held settings to the boxes of the same kind, each keeping
/// its label, as one step whose name says how many (the status bar shows it); a box of
/// another kind or one that has them already is refused with why.
#[test]
fn paste_settings_changes_the_same_kind_and_says_how_many() {
    let env = fake();
    let mut ed = editor(&env);
    env.with_model(|m| {
        m.edit_action("k2", |a: &mut Element| {
            for node in &mut a.children {
                if let Node::Element(input) = node {
                    if input.tag == "input" {
                        input.children.clear();
                    }
                }
            }
        })
    })
    .unwrap();
    assert_eq!(ed.copy_box_settings("k1"), "");
    assert_eq!(ed.clipboard_json()["settings"], "map-to-keyboard");
    assert_eq!(parsed(&ed.paste_box_settings("k2,t1"))["changed"], 1);
    assert_eq!(ed.undo_text(), "Undo Paste Settings to Key A");
    let k2 = env.with_model(|m| m.action("k2").cloned()).unwrap();
    assert_eq!(read_string(&k2, "action-label").as_deref(), Some("Key A"));
    assert_eq!(
        flow::settings_of(&k2).children,
        flow::settings_of(&env.with_model(|m| m.action("k1").cloned()).unwrap()).children
    );
    assert_eq!(ed.paste_box_settings("k2"), SAME_SETTINGS);
    assert_eq!(ed.paste_box_settings("t1"), NO_SAME_KIND);
}

/// 78 a: Select Same Kind on a box selects the drawn boxes of its action kind; on a control box
/// the drawn control boxes.
#[test]
fn select_same_kind_selects_the_drawn_items_of_that_kind() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.select_same_kind("k1"))["selected"], 2);
    assert_eq!(ed.selection().boxes, ["k1", "k2"]);
    ed.select_same_kind("s1");
    let picked = ed.selection().boxes.clone();
    assert!(
        picked.contains(&"s1".to_owned()) && picked.contains(&"s2".to_owned()),
        "{picked:?}"
    );
    assert!(
        !picked
            .iter()
            .any(|id| ["t1", "k1", "rc1"].contains(&id.as_str())),
        "{picked:?}"
    );
}

/// 78 a: Show in Setup picks the control's Setup row and leaves the map as it is (Pick in
/// Setup would show the control).
#[test]
fn show_in_setup_picks_the_row_and_keeps_the_view() {
    let env = fake();
    let mut ed = editor(&env);
    let shown = ed.chart_json();
    let row = format!("{}/button 1", super::tests::STICK.to_uppercase());
    assert_eq!(ed.show_in_setup(&row), "");
    assert_eq!(
        ed.setup.selected,
        format!("{}/button 1", super::tests::STICK)
    );
    assert_eq!(ed.chart_json(), shown, "the map stays as it is");
}

/// 79 a: New Frame from Selection makes a frame round the selected items as drawn (a selected
/// control box's gates with it), so a drag of it carries them; nothing selected is refused.
#[test]
fn new_frame_from_selection_goes_round_the_selected_items() {
    use super::frames::{FRAME_MARGIN, SELECT_FIRST};
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.frame_from_selection(), SELECT_FIRST);
    ed.select_box("s1", false);
    ed.select_box("t1", true);
    let id = parsed(&ed.frame_from_selection())["frame"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(ed.undo_text(), "Undo Insert Frame");
    let frame = env.with_model(|m| m.frame(&id).cloned()).unwrap();
    for item in ["s1", "s1/mode", "t1"] {
        let (at, (w, h)) = drawn(&ed, item);
        assert!(
            at.x - FRAME_MARGIN >= frame.x
                && at.y - FRAME_MARGIN >= frame.y
                && at.x + w + FRAME_MARGIN <= frame.x + frame.width
                && at.y + h + FRAME_MARGIN <= frame.y + frame.height,
            "{item} at {at:?} {w}x{h} is inside {frame:?}"
        );
    }
}
