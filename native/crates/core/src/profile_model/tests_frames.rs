// SPDX-License-Identifier: GPL-3.0-only

//! The chart's labelled frames in the model (16 S341-S343, D-16-FRAMES): a frame round-trips
//! through a save and a load in its own `<frames>` section (a profile with none is written as it
//! was), each add, move, resize, rename and delete is one Undo step that works while the profile
//! is running, and History, `profile.diff` and the recovery copy's compare skip a frame change
//! as they skip a place. Every test fails on the old code: there were no frames
//! (`ProfileModel::add_frame` and `Profile::frames` did not exist, and the file had no
//! `<frames>` section, so a frame drawn was lost at the next load).

use super::*;
use crate::flow::frames::{self, Frame};

/// Button 1 (Default) → Smart Toggle.
const PROFILE: &str = r#"<profile version="17"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><inputs><input>
<device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>
<mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="b1"/></binding></input></inputs>
<library><action id="b1" type="smart-toggle"/></library>
<modes><mode>Default</mode></modes></profile>"#;

fn model() -> ProfileModel {
    let mut model = ProfileModel::load(PROFILE, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    model
}

fn step<R>(
    m: &mut ProfileModel,
    label: &str,
    f: impl FnOnce(&mut ProfileModel) -> std::result::Result<R, Refusal>,
) -> R {
    m.record_step(StepPlace::FlowEditor, StepKind::Move, label, f)
        .unwrap()
}

/// 16 S343: a frame is saved in the profile's `<frames>` section and comes back whole; a
/// profile with no frame has no section.
#[test]
fn a_frame_round_trips_through_save_and_load() {
    let mut m = model();
    assert!(!m.xml_text().contains("<frames"), "no frame, no section");
    let id = step(&mut m, "Insert Frame", |m| {
        m.add_frame(400, 300, -380, -260, Some("Throttle"), None)
    });
    let frame = m.frame(&id).cloned().unwrap();
    // Drawn up and left: the corners in any order make the same rectangle.
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height),
        (20, 40, 380, 260)
    );
    let text = m.xml_text();
    assert!(
        text.contains(&format!(
            r#"<frame id="{id}" x="20" y="40" width="380" height="260">Throttle</frame>"#
        )),
        "{text}"
    );
    let back = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    assert_eq!(back.frames(), m.frames());
    assert_eq!(back.document().inputs, m.document().inputs);
    assert_eq!(back.xml_text(), text, "a second save writes the same text");
}

/// 16 S341: a new frame is "Frame", then "Frame 2", "Frame 3"; a click draws one a box's size.
#[test]
fn a_new_frame_is_numbered_and_never_smaller_than_a_box() {
    let mut m = model();
    let first = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 0, 0, None, None)
    });
    let second = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 500, 400, Some("  "), None)
    });
    let third = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 500, 400, None, None)
    });
    let label = |id: &str| m.frame(id).unwrap().label.clone();
    assert_eq!(
        [label(&first), label(&second), label(&third)],
        ["Frame", "Frame 2", "Frame 3"]
    );
    let small = m.frame(&first).unwrap();
    assert_eq!((small.width, small.height), (frames::MIN.w, frames::MIN.h));
}

/// 16 S343: add, move, resize, rename and delete are one Undo step each, named, and each Undo
/// puts the frame back as it was (a delete keeps its place in the drawing order).
#[test]
fn each_frame_edit_is_one_undo_step() {
    let mut m = model();
    let a = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 300, 200, None, None)
    });
    let b = step(&mut m, "Insert Frame", |m| {
        m.add_frame(500, 0, 300, 200, None, None)
    });
    let start: Vec<Frame> = m.frames().to_vec();
    step(&mut m, "Move Frame", |m| {
        m.set_frame_rect(&a, 40, 60, 300, 200)
    });
    step(&mut m, "Resize Frame", |m| {
        m.set_frame_rect(&a, 40, 60, 600, 420)
    });
    step(&mut m, "Rename Frame", |m| m.rename_frame(&a, "Throttle"));
    step(&mut m, "Delete Frame", |m| m.delete_frame(&a));
    assert_eq!(m.frames().len(), 1);
    assert!(m.has_unsaved_changes());
    assert_eq!(m.binding_undo_label().as_deref(), Some("Delete Frame"));
    for label in ["Rename Frame", "Resize Frame", "Move Frame", "Insert Frame"] {
        assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
        assert_eq!(m.binding_undo_label().as_deref(), Some(label));
    }
    assert_eq!(m.frame(&a).map(|f| f.label.as_str()), Some("Frame"));
    assert_eq!(
        m.frames(),
        start.as_slice(),
        "the deleted frame came back first"
    );
    for _ in 0..4 {
        assert_eq!(m.binding_redo(), Ok(Some(UndoOutcome::Model)));
    }
    assert_eq!(
        m.frames().iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
        [b.as_str()]
    );
    assert_eq!(
        m.rename_frame(&b, " "),
        Err(Refusal(super::frames::EMPTY_LABEL.to_owned()))
    );
    assert!(m.delete_frame("nope").is_err());
}

/// 16 S343 (16 S93): a frame is layout, so its edits and their Undo work while the profile is
/// running, as a move does; a wiring edit is still refused.
#[test]
fn frame_edits_work_while_the_profile_is_running() {
    let mut m = model();
    m.set_edit_lock(Some(Box::new(|| true)));
    let id = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 300, 200, None, None)
    });
    step(&mut m, "Move Frame", |m| {
        m.set_frame_rect(&id, 10, 10, 300, 200)
    });
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.frame(&id).map(|f| (f.x, f.y)), Some((0, 0)));
    assert_eq!(
        m.connect("s1", crate::flow::OUT, "b1").map(|_| ()),
        Err(Refusal::running())
    );
}

/// 16 S97, S98, S343: a save in which only frames changed records nothing in History, writes no
/// recovery copy by itself, and `profile.diff` names no difference.
#[test]
fn history_diff_and_the_recovery_compare_skip_a_frame_change() {
    let mut m = model();
    let before = m.xml_text();
    let id = step(&mut m, "Insert Frame", |m| {
        m.add_frame(0, 0, 300, 200, None, None)
    });
    let added = m.xml_text();
    step(&mut m, "Rename Frame", |m| m.rename_frame(&id, "Throttle"));
    let renamed = m.xml_text();
    step(&mut m, "Delete Frame", |m| m.delete_frame(&id));
    let deleted = m.xml_text();
    for (a, b) in [(&before, &added), (&added, &renamed), (&renamed, &deleted)] {
        assert_ne!(a, b);
        assert!(crate::history_profile::only_places_changed(Some(a), b));
        assert_eq!(
            crate::flow::strip_places_text(a),
            crate::flow::strip_places_text(b)
        );
        let diff = crate::profile_diff::diff_texts(a, b).unwrap();
        assert!(
            diff.differences_json().is_empty(),
            "{:?}",
            diff.differences_json()
        );
    }
}

/// 16 S343: a `<frame>` with no id or a rectangle that isn't four whole numbers is left out, an
/// id met twice is read once, and a frame smaller than a box is read at a box's size.
#[test]
fn the_reader_keeps_only_whole_frames() {
    let text = PROFILE.replace(
        "</modes>",
        r#"</modes><frames><frame id="f1" x="0" y="0" width="10" height="10">Throttle</frame>
<frame id="f1" x="5" y="5" width="900" height="900">Twice</frame><frame x="0" y="0" width="300" height="300">No id</frame>
<frame id="f3" x="a" y="0" width="300" height="300">Bad</frame><frame id="f4" x="0" y="0" width="300" height="300"/></frames>"#,
    );
    let m = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    let read: Vec<(&str, &str, i32, i32)> = m
        .frames()
        .iter()
        .map(|f| (f.id.as_str(), f.label.as_str(), f.width, f.height))
        .collect();
    assert_eq!(
        read,
        [
            ("f1", "Throttle", frames::MIN.w, frames::MIN.h),
            ("f4", frames::LABEL, 300, 300)
        ]
    );
}
