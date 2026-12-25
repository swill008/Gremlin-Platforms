// SPDX-License-Identifier: GPL-3.0-only

//! Every item on the chart can be selected and moved, and its place is kept (D-16-MOVE-ANY;
//! 16 S72, S74, S93, S96, S99, S100): a binding's gates and a lane's inherited chip as boxes
//! are, and an item laid out once stays where it was drawn when other items come, go or are
//! connected. Every test fails on the old code: a gate or chip id was "No box is named …", and
//! the automatic layout drew the boxes after an inserted one a row lower.

use std::collections::HashMap;

use gremlin_core::flow::{self, Gate, Place};
use gremlin_core::flow_layout::{gate_home, BOX};
use gremlin_core::profile_xml::Profile;
use serde_json::json;

use super::tests::{editor, fake, parsed};
use super::FlowEditor;

fn doc(ed: &FlowEditor) -> Profile {
    ed.read(|m| m.document().clone()).unwrap()
}

fn gate_places(ed: &FlowEditor, start: &str) -> flow::GatePlaces {
    doc(ed)
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .find(|b| b.id == start)
        .unwrap()
        .gate_places
}

/// The drawn places of these items, by the chart last made.
fn drawn(ed: &FlowEditor, ids: &[&str]) -> HashMap<String, Place> {
    ed.with_chart(|c| {
        ids.iter()
            .map(|id| ((*id).to_owned(), c.laid.drawn_place(id).unwrap()))
            .collect()
    })
    .unwrap()
}

const AWAY: Place = Place { x: 230, y: 20 };

/// 16 S72, S96, S93: a gate takes a selection, its move is one Undo step that saves its place
/// with its binding (from the control's box), Undo puts it back, and it moves while the profile
/// runs too. The control API names it by its id.
#[test]
fn a_gate_is_selected_and_moved_as_one_step_saved_with_its_binding() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("s1/mode", false), "");
    assert_eq!(ed.selection().boxes, ["s1/mode"]);
    assert_eq!(
        ed.saved_now("s1/mode"),
        Some(gate_home(Gate::Mode, BOX.w, BOX.w))
    );
    assert_eq!(parsed(&ed.box_named("s1/mode")), json!({"box": "s1/mode"}));
    assert_eq!(parsed(&ed.box_named("s9/mode"))["code"], "not_found");
    assert_eq!(ed.move_box("s1/mode", AWAY.x, AWAY.y), "");
    assert_eq!(ed.undo_text(), "Undo Move Mode gate");
    assert_eq!(gate_places(&ed, "s1").mode, Some(AWAY));
    let start = drawn(&ed, &["s1"])["s1"];
    assert_eq!(
        drawn(&ed, &["s1/mode"])["s1/mode"],
        Place {
            x: start.x + AWAY.x,
            y: start.y + AWAY.y
        }
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(gate_places(&ed, "s1").mode, None);
    env.set_running(true);
    assert_eq!(
        ed.move_box("s1/mode", 420, -10),
        "",
        "moves while running (16 S93)"
    );
    assert_eq!(gate_places(&ed, "s1").mode, Some(Place { x: 420, y: -10 }));
}

/// 16 S74, S96: a lane's inherited chip takes a selection and its move is saved with its lane.
#[test]
fn the_inherited_chip_is_selected_and_moved_with_its_lane() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("inherited/Combat", false), "");
    assert_eq!(ed.move_box("inherited/Combat", AWAY.x, AWAY.y), "");
    assert_eq!(ed.undo_text(), "Undo Move inherited chip");
    assert_eq!(doc(&ed).lane_places.get("Combat"), Some(&AWAY));
    assert_eq!(ed.undo(), "");
    assert!(doc(&ed).lane_places.is_empty());
}

/// 16 S100: Tidy Everything puts a moved gate back home as part of its one step; its Undo puts
/// the gate back where it was moved to.
#[test]
fn tidy_everything_puts_gates_home_and_undo_puts_them_back() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.move_box("s1/mode", AWAY.x, AWAY.y), "");
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(ed.undo_text(), "Undo Tidy Everything");
    assert_eq!(gate_places(&ed, "s1").mode, None, "home keeps no place");
    assert_eq!(ed.undo(), "");
    assert_eq!(gate_places(&ed, "s1").mode, Some(AWAY));
}

/// 16 S72: a gate can't be deleted: Delete on a selection that holds one deletes the boxes,
/// and the gate and its binding stay, the gate still selected; a gate's own Delete does
/// nothing.
#[test]
fn delete_on_a_selection_with_a_gate_keeps_the_gate() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.select_box("k1", false), "");
    assert_eq!(ed.select_box("s1/mode", true), "");
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(ed.undo_text(), "Undo Delete Key A");
    let profile = doc(&ed);
    assert!(profile.action("k1").is_none());
    assert!(profile
        .inputs
        .iter()
        .any(|i| i.bindings.iter().any(|b| b.id == "s1")));
    assert_eq!(ed.selection().boxes, ["s1/mode"]);
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(
        ed.undo_text(),
        "Undo Delete Key A",
        "nothing to delete: no step"
    );
    ed.delete_box("s1/mode");
    assert!(doc(&ed)
        .inputs
        .iter()
        .any(|i| i.bindings.iter().any(|b| b.id == "s1")));
}

/// 16 S99 (user, 2026-12-24: "i want to select the auto arrange, not for it to fire on its
/// own."): three boxes with no place are laid out once, when first shown, without marking the
/// profile changed; adding a fourth box (inserted after one of them: it goes just right of it)
/// and then a connection moves none of the three, and the saved text holds their places.
#[test]
fn adding_a_box_or_a_connection_moves_none_of_the_shown_ones() {
    let env = fake();
    let mut ed = editor(&env);
    let three = ["t1", "k1", "k2"];
    ed.read(|m| m.mark_clean());
    let first = drawn(&ed, &three);
    assert!(
        !ed.read(|m| m.has_unsaved_changes()).unwrap(),
        "laying out marks nothing changed"
    );
    let made = parsed(&ed.add_box(
        "map-to-keyboard",
        None,
        r#"{"box": "t1", "point": "short"}"#,
    ));
    let new = made["box"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    assert_eq!(drawn(&ed, &three), first, "the insert moved a shown box");
    let beside = drawn(&ed, &[&new])[&new];
    assert_eq!(beside.x, first["t1"].x + gremlin_core::flow_layout::COLUMN);
    assert_eq!(super::tests_leaders::draw(&mut ed, "s3", "", &new), "");
    assert_eq!(
        drawn(&ed, &three),
        first,
        "the connection moved a shown box"
    );
    let saved = gremlin_core::profile_xml::read(&ed.read(|m| m.xml_text()).unwrap()).unwrap();
    for id in three {
        assert!(
            flow::place_of(saved.action(id).unwrap()).is_some(),
            "{id}'s first place is written at the next save"
        );
    }
}

/// 16 S99 (D-16-MOVE-ANY, the user's "i want to select the auto arrange, not for it to fire on
/// its own."): the places items were first laid out at are kept by the profile's model, not the
/// window: an edit made while the editor is closed (Tempo's long connection taken away, so Key
/// A becomes a box nothing reaches) moves none of them when the editor opens again; the profile
/// is not marked changed by them, and they are in the saved text. Fails on the code before:
/// the window held them, so they went with it, and the box nothing reaches was laid out again.
#[test]
fn an_edit_with_the_editor_closed_moves_nothing_already_shown() {
    let env = fake();
    let three = ["t1", "k1", "k2"];
    env.with_model(|m| m.mark_clean());
    let first = {
        let ed = editor(&env);
        drawn(&ed, &three)
    };
    assert!(
        !env.with_model(|m| m.has_unsaved_changes()),
        "laying out marks nothing changed"
    );
    env.with_model(|m| {
        m.record_step(
            gremlin_core::profile_model::StepPlace::FlowEditor,
            gremlin_core::profile_model::StepKind::Wiring,
            "Delete connection",
            |m| m.disconnect("c4"),
        )
        .unwrap();
    });
    let ed = editor(&env);
    assert_eq!(drawn(&ed, &three), first, "an item already shown moved");
    let text = env.with_model(|m| m.xml_text());
    let saved = gremlin_core::profile_xml::read(&text).unwrap();
    assert!(three
        .iter()
        .all(|id| flow::place_of(saved.action(id).unwrap()).is_some()));
}

/// 16 S63 (user, 2026-12-24: "a free control box is placed where you drop it, and you can
/// move it. It becomes a saved binding with its first connection. it is saved in the layout
/// file but has no connection."): Button 3 dropped on empty chart is a free control box there,
/// one step that History records nothing for; it is saved and opened again at its place with
/// no binding; it moves; its first box (Insert after it) makes one binding where it was drawn,
/// one Undo step, and the free box goes; Undo brings the free box back. Fails on the old code:
/// there was no `place_control` and a drop on empty chart did nothing.
#[test]
fn a_control_dropped_on_empty_chart_is_a_free_box_until_its_first_connection() {
    use super::tests::STICK;
    let env = fake();
    let mut ed = editor(&env);
    // Any empty point of the map (D-16-NO-BANDS): the box takes the status bar's mode, Default.
    let lane_top = 0;
    let at = Place {
        x: 1500,
        y: lane_top + 50,
    };
    let before = ed.read(|m| m.xml_text()).unwrap();
    assert_eq!(ed.place_control(STICK, "button 3", at.x, at.y), "");
    assert_eq!(ed.undo_text(), "Undo Place Button 3");
    let after = ed.read(|m| m.xml_text()).unwrap();
    assert!(gremlin_core::history_profile::only_places_changed(
        Some(&before),
        &after
    ));
    let profile = doc(&ed);
    assert_eq!(profile.free_controls.len(), 1);
    let id = flow::free_id(&profile.free_controls[0]);
    assert_eq!(drawn(&ed, &[&id])[&id], at, "drawn where it was dropped");
    assert!(ed.with_chart(|c| c.drawn.contains(&id)).unwrap());
    let reopened =
        gremlin_core::profile_model::ProfileModel::load(&after, None, &Default::default()).unwrap();
    assert_eq!(reopened.document().free_controls, profile.free_controls);
    assert!(reopened
        .document()
        .inputs
        .iter()
        .all(|i| i.input_id.trim() != "3"));
    // It moves like a box.
    assert_eq!(ed.select_box(&id, false), "");
    assert_eq!(ed.move_box(&id, 1600, lane_top + 80), "");
    let moved = drawn(&ed, &[&id])[&id];
    assert_eq!(
        moved,
        Place {
            x: 1600,
            y: lane_top + 80
        }
    );
    // Its first box makes the binding, drawn where the free box was, in one step.
    let made = parsed(&ed.add_binding(STICK, "button 3", "Default", "", "map-to-keyboard"));
    let start = made["binding"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    assert_eq!(ed.undo_text(), "Undo Insert Map to Keyboard");
    assert!(doc(&ed).free_controls.is_empty());
    assert_eq!(
        drawn(&ed, &[&start])[&start],
        moved,
        "the binding is where the box was"
    );
    assert_eq!(ed.undo(), "");
    let undone = doc(&ed);
    assert_eq!(
        undone.free_controls.len(),
        1,
        "Undo brings the free box back"
    );
    assert!(undone
        .inputs
        .iter()
        .all(|i| i.bindings.iter().all(|b| b.id != start)));
}

/// 16 S69, S104 (D-16-WORLD-CANVAS, D-16-NO-BANDS; new test 4): the chart JSON has no bands: no
/// `lanes`, and its `modes` have no `title`, `rect`, `active`, `bindings` or `central`; the
/// bindings are one top-level list, each with its mode (an index into `modes`) and the mode's
/// `tag` ("Combat") on every control box and on the inherited chip; the gates drawn once are one
/// top-level `central` list; a box keeps its `mode` wherever it is moved (here far down), inside
/// `bounds`; with one mode every tag is "". Fails on d30865f7a: the chart had `lanes` with
/// `rect` and `title`, per-lane `bindings`, `boxes[].lane` and no `tag`.
#[test]
fn the_chart_json_has_no_bands_and_tags_each_control_box_with_its_mode() {
    use super::tests::fake_on;
    let env = fake();
    let mut ed = editor(&env);
    let below = Place { x: 900, y: 2000 };
    assert_eq!(ed.move_box("k1", below.x, below.y), "");
    let chart = parsed(&ed.chart_json());
    assert!(chart.get("lanes").is_none(), "{chart}");
    let modes = chart["modes"].as_array().unwrap();
    let names: Vec<&str> = modes.iter().map(|m| m["mode"].as_str().unwrap()).collect();
    assert_eq!(names, ["Default", "Combat"]);
    for mode in modes {
        for gone in ["title", "rect", "active", "bindings", "central"] {
            assert!(mode.get(gone).is_none(), "{gone} in {mode}");
        }
    }
    assert_eq!(modes[1]["parent"], "Default");
    assert_eq!(modes[1]["inherited"]["tag"], "Combat", "{}", modes[1]);
    assert!(chart["central"].is_array(), "{chart}");
    let drawn = ed.with_chart(|c| c.laid.places.clone()).unwrap();
    let bindings = chart["bindings"].as_array().unwrap();
    let mut seen: Vec<(&str, i64, &str)> = Vec::new();
    for binding in bindings {
        let start = binding["start"].as_str().unwrap();
        let mode = binding["mode"].as_i64().unwrap();
        let tag = binding["tag"].as_str().unwrap();
        assert_eq!(tag, names[usize::try_from(mode).unwrap()], "{binding}");
        let at = drawn[start];
        assert_eq!(binding["place"], json!({"x": at.x, "y": at.y}), "{start}");
        seen.push((start, mode, tag));
    }
    assert_eq!(
        seen,
        [
            ("s1", 0, "Default"),
            ("s2", 0, "Default"),
            ("s3", 1, "Combat")
        ]
    );
    let boxes = chart["boxes"].as_array().unwrap();
    for b in boxes {
        assert!(b.get("lane").is_none(), "{b}");
        let id = b["id"].as_str().unwrap();
        assert_eq!(
            b["place"],
            json!({"x": drawn[id].x, "y": drawn[id].y}),
            "{id}"
        );
    }
    let k1 = boxes.iter().find(|b| b["id"] == "k1").unwrap();
    assert_eq!(k1["place"], json!({"x": below.x, "y": below.y}));
    assert_eq!(k1["mode"], 0, "it still lives in Default");
    let bounds = &chart["bounds"];
    let bottom = bounds["y"].as_i64().unwrap() + bounds["h"].as_i64().unwrap();
    assert!(
        bottom >= i64::from(below.y + gremlin_core::flow_layout::BOX.h),
        "{bounds}"
    );
    // One mode: no tag.
    let one = super::tests::PROFILE
        .replace("<mode>Combat</mode>", "<mode>Default</mode>")
        .replace("<mode parent=\"Default\">Combat</mode>\n", "");
    let env = fake_on(&one, Vec::new(), None);
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    assert_eq!(chart["modes"].as_array().unwrap().len(), 1, "{chart}");
    for binding in chart["bindings"].as_array().unwrap() {
        assert_eq!(binding["tag"], "", "{binding}");
    }
}

/// 16 S99, S100 (D-16-NO-BANDS): Tidy Everything after the first binding is deleted puts the next
/// binding at the top left of the map, where the deleted one was. The model still keeps the deleted binding's first
/// places, so its Undo brings it back where it was, but a place kept for an item the profile no
/// longer has covers nothing. Fails on the old code: the deleted binding's kept places covered
/// Default's first rows, so Tidy laid X Axis's binding below them.
#[test]
fn tidy_everything_after_deleting_the_first_binding_uses_the_top_left() {
    let env = fake();
    let mut ed = editor(&env);
    let first = drawn(&ed, &["s1"])["s1"];
    assert_eq!(ed.delete_box("s1"), "");
    assert_eq!(ed.undo(), "");
    assert_eq!(
        drawn(&ed, &["s1"])["s1"],
        first,
        "Undo brings it back where it was"
    );
    assert_eq!(ed.delete_box("s1"), "");
    assert_eq!(ed.tidy_everything(), "");
    let s2 = doc(&ed)
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .find(|b| b.id == "s2")
        .unwrap()
        .place;
    assert_eq!(s2, Some(first), "X Axis's binding is on the first row");
    assert_eq!(first, Place { x: 24, y: 24 }, "the top left");
}

/// 16 S96, S99 (an inherited chip is an item: laid out once, it stays): Combat's chip, never
/// moved, keeps the place it was first drawn at when a binding is added (Button 3 in Default,
/// laid out below everything, D-16-NO-BANDS), so it is not drawn over Combat's Button 2, which
/// keeps its place too; the chip's place is written with Combat's mode at the next save. Fails on the old code: a chip
/// had no first place and followed its band's row, a row lower, onto Button 2's control box.
#[test]
fn an_unmoved_inherited_chip_stays_when_a_binding_is_added() {
    use gremlin_core::flow_layout::{BOX, CHIP};
    let env = fake();
    let mut ed = editor(&env);
    let ids = ["inherited/Combat", "s3"];
    let first = drawn(&ed, &ids);
    let made = parsed(&ed.add_binding(
        super::tests::STICK,
        "button 3",
        "Default",
        "",
        "map-to-keyboard",
    ));
    assert!(made["binding"].is_string(), "{made}");
    let after = drawn(&ed, &ids);
    assert_eq!(after, first, "an item laid out once moved");
    let (chip, start) = (after["inherited/Combat"], after["s3"]);
    let meets = chip.x < start.x + BOX.w
        && start.x < chip.x + CHIP.w
        && chip.y < start.y + BOX.h
        && start.y < chip.y + CHIP.h;
    assert!(!meets, "the chip is drawn over Button 2 at {chip:?}");
    let saved = gremlin_core::profile_xml::read(&ed.read(|m| m.xml_text()).unwrap()).unwrap();
    assert_eq!(
        saved.lane_places.get("Combat"),
        Some(&first["inherited/Combat"])
    );
}

/// 16 S99 (the user, question 51 a: "lets match the current program"): an item gets its first
/// place when any view first lays it out, shown or not. Opened on one control (Button 1), the
/// chart keeps first places for the items it leaves out too (Combat's Button 2 and its Smart
/// Toggle), the save text holds them, and a binding added in that view moves none of them.
/// Fails without the chart's keeping of the unshown items' first places (chart.rs, the view of
/// everything's `fresh`): they had none, so the added binding laid them out again lower.
#[test]
fn a_view_of_one_control_gives_the_items_it_leaves_out_their_first_places() {
    use super::tests::STICK;
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.show_control(STICK, "button 1", ""), "");
    let _ = ed.chart_json();
    let first = ed.read(|m| m.first_places().clone()).unwrap();
    for id in ["s3", "st1"] {
        assert!(first.contains_key(id), "{id} has no first place: {first:?}");
    }
    let saved = gremlin_core::profile_xml::read(&ed.read(|m| m.xml_text()).unwrap()).unwrap();
    let st1 = saved.action("st1").unwrap();
    assert_eq!(
        flow::place_of(st1),
        first.get("st1").copied(),
        "the save holds it"
    );
    let made = parsed(&ed.add_binding(STICK, "button 9", "Default", "", "map-to-keyboard"));
    assert!(made["binding"].is_string(), "{made}");
    assert_eq!(ed.show_everything(), "");
    let after = drawn(&ed, &["s3", "st1"]);
    assert_eq!(after["s3"], first["s3"], "Button 2 moved");
    assert_eq!(after["st1"], first["st1"], "its Smart Toggle moved");
}
