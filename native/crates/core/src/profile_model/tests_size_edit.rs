// SPDX-License-Identifier: GPL-3.0-only

//! The sizes the person gives chart items (LG3 answers 30 b, 31 a, 33 a; the gates contract
//! 2.3): a resize is one Move step that saves the drawn place with the size, a side not given
//! stays, sides are kept within `MIN_SIZE`, Reset Size and Reset All Sizes put items back and
//! keep their places, and an id that names nothing sizable is refused. Old code: none of
//! `resize_item`, `reset_sizes`, `reset_all_sizes` or `saved_size` exists, so every test here
//! fails to build on it.

use super::super::*;
use crate::flow::{Place, SavedSize, MIN_SIZE};

/// Button 1 (Default) → Smart Toggle `b1`; a free control box of Button 2.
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

fn step<T>(
    m: &mut ProfileModel,
    label: &str,
    f: impl FnOnce(&mut ProfileModel) -> std::result::Result<T, Refusal>,
) -> std::result::Result<T, Refusal> {
    m.record_step(StepPlace::FlowEditor, StepKind::Move, label, f)
}

fn wide(w: i32) -> SavedSize {
    SavedSize {
        w: Some(w),
        h: None,
    }
}

const AT: Place = Place { x: 420, y: 160 };

/// 31 a: a box's resize saves its drawn place and the side given (the other stays automatic),
/// is one Undo step and marks the profile changed; Undo takes both back.
#[test]
fn a_resize_saves_the_place_and_the_side_given_in_one_step() {
    let mut m = model();
    step(&mut m, "Resize Smart Toggle", |m| {
        m.resize_item("b1", AT, wide(240))
    })
    .unwrap();
    assert_eq!(m.saved_size("b1"), Some(wide(240)));
    let laid = crate::flow_layout::places_of(m.document());
    assert_eq!(laid.get("b1"), Some(&AT), "the drawn place is stamped");
    assert!(m.has_unsaved_changes());
    assert_eq!(
        m.binding_undo_label().as_deref(),
        Some("Resize Smart Toggle")
    );
    assert_eq!(m.binding_undo(), Ok(Some(UndoOutcome::Model)));
    assert_eq!(m.saved_size("b1"), Some(SavedSize::default()));
    assert_eq!(crate::flow_layout::places_of(m.document()).get("b1"), None);
}

/// 31 a: a later drag of the other edge keeps the side already given; a side below the floor is
/// kept at `MIN_SIZE`.
#[test]
fn a_side_not_given_stays_and_sides_keep_the_floor() {
    let mut m = model();
    step(&mut m, "Resize", |m| m.resize_item("s1", AT, wide(300))).unwrap();
    let taller = SavedSize {
        w: None,
        h: Some(2),
    };
    step(&mut m, "Resize", |m| m.resize_item("s1", AT, taller)).unwrap();
    assert_eq!(
        m.saved_size("s1"),
        Some(SavedSize {
            w: Some(300),
            h: Some(MIN_SIZE.h),
        })
    );
}

/// 31 a and 2.2: a gate sized at its home keeps its place there (its size rides on it); the
/// flow layout reads the size back by the gate's id.
#[test]
fn a_gate_sized_at_home_keeps_its_place() {
    let mut m = model();
    let home = crate::flow_layout::gate_home(
        crate::flow::Gate::Mode,
        crate::flow_layout::BOX.w,
        crate::flow_layout::BOX.w,
    );
    step(&mut m, "Resize Mode gate", |m| {
        m.resize_item("s1/mode", home, wide(200))
    })
    .unwrap();
    let binding = &m.document().inputs[0].bindings[0];
    assert_eq!(binding.gate_places.mode, Some(home));
    assert_eq!(binding.gate_sizes.mode, wide(200));
    let sizes = crate::flow_layout::sizes_of(m.document());
    assert_eq!(sizes.get("s1/mode"), Some(&wide(200)));
}

/// 2.2: a sized gate dragged away and back to its home keeps its place there, so its size
/// stays with it; an unsized gate back at home keeps no place. Old code: `move_boxes` dropped
/// every gate's place at its home.
#[test]
fn a_sized_gate_moved_back_home_keeps_its_place() {
    let mut m = model();
    let home = crate::flow_layout::gate_home(
        crate::flow::Gate::Mode,
        crate::flow_layout::BOX.w,
        crate::flow_layout::BOX.w,
    );
    step(&mut m, "Resize Mode gate", |m| {
        m.resize_item(
            "s1/mode",
            AT,
            SavedSize {
                w: None,
                h: Some(90),
            },
        )
    })
    .unwrap();
    m.move_boxes(&[("s1/mode", home)]).unwrap();
    let binding = &m.document().inputs[0].bindings[0];
    assert_eq!(binding.gate_places.mode, Some(home));
    assert_eq!(binding.gate_sizes.mode.h, Some(90));
    m.move_boxes(&[("s1/claim", AT)]).unwrap();
    let claim_home = crate::flow_layout::gate_home_of(
        &m.document().inputs[0].bindings[0],
        crate::flow::Gate::Claim,
    );
    m.move_boxes(&[("s1/claim", claim_home)]).unwrap();
    assert_eq!(m.document().inputs[0].bindings[0].gate_places.claim, None);
}

/// 33 a: Reset Size and Reset All Sizes put items back to their normal size and keep their
/// places; nothing left to reset answers 0 and makes no change.
#[test]
fn reset_puts_sizes_back_and_keeps_places() {
    let mut m = model();
    step(&mut m, "Resize", |m| m.resize_item("b1", AT, wide(240))).unwrap();
    step(&mut m, "Resize", |m| m.resize_item("s1", AT, wide(300))).unwrap();
    assert_eq!(
        step(&mut m, "Reset Size", |m| m.reset_sizes(&["b1"])),
        Ok(1)
    );
    assert_eq!(m.saved_size("b1"), Some(SavedSize::default()));
    assert_eq!(
        crate::flow_layout::places_of(m.document()).get("b1"),
        Some(&AT),
        "the place stays"
    );
    assert_eq!(m.saved_size("s1"), Some(wide(300)));
    let all = step(&mut m, "Reset All Sizes", |m| Ok(m.reset_all_sizes()));
    assert_eq!(all, Ok(1));
    assert!(crate::flow_layout::sizes_of(m.document()).is_empty());
    let edits = m.own_edit_count();
    assert_eq!(m.reset_sizes(&["b1", "s1"]), Ok(0));
    assert_eq!(m.reset_all_sizes(), 0);
    assert_eq!(
        m.own_edit_count(),
        edits,
        "nothing to reset changes nothing"
    );
}

/// An id that names no sizable item is refused and changes nothing; a mode's inherited chip has
/// no size of its own.
#[test]
fn an_unknown_or_unsizable_id_is_refused() {
    let mut m = model();
    assert!(m.resize_item("nope", AT, wide(240)).is_err());
    assert!(m.resize_item("inherited/Default", AT, wide(240)).is_err());
    assert!(m.reset_sizes(&["b1", "nope"]).is_err());
    assert!(!m.has_unsaved_changes());
}
