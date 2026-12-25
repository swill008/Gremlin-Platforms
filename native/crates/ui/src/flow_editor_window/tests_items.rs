// SPDX-License-Identifier: GPL-3.0-only

//! Every item on the chart can be selected and moved, and its place is kept (D-16-MOVE-ANY;
//! 16 S72, S74, S93, S96, S99, S100): a binding's gates and a lane's inherited chip as boxes
//! are, and an item laid out once stays where it was drawn when other items come, go or are
//! connected. Every test fails on the old code: a gate or chip id was "No box is named …", and
//! the automatic layout drew the boxes after an inserted one a row lower.

use std::collections::HashMap;

use gremlin_core::flow::{self, Gate, Place};
use gremlin_core::flow_layout::gate_home;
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
    assert_eq!(ed.saved_now("s1/mode"), Some(gate_home(Gate::Mode)));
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
        -1,
        -1,
        r#"{"box": "t1", "point": "short"}"#,
    ));
    let new = made["box"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    assert_eq!(drawn(&ed, &three), first, "the insert moved a shown box");
    let beside = drawn(&ed, &[&new])[&new];
    assert_eq!(beside.x, first["t1"].x + gremlin_core::flow_layout::COLUMN);
    assert_eq!(ed.connect("s3", "", &new), "");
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
    let lane_top = ed.with_chart(|c| c.laid.lanes[0].top).unwrap();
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

/// 16 S69 (16 S104 removed), D-16-WORLD-CANVAS: the chart JSON gives every band its title and
/// its world rectangle and no lane count or scroll field, and every item its world point: a box
/// moved below the last band is drawn there, still in its own mode's band (`lane`), inside the
/// chart's `bounds`. Fails on the old code: the chart had `size`, each lane `total`, `top`,
/// `height` and `rest_top`, each item an `origin`, and the moved box was drawn its band's top
/// lower.
#[test]
fn the_chart_json_has_bands_with_world_rects_and_every_item_a_world_point() {
    let env = fake();
    let mut ed = editor(&env);
    let combat_bottom = ed
        .with_chart(|c| c.laid.lanes[1].top + c.laid.lanes[1].height)
        .unwrap();
    let below = Place {
        x: 900,
        y: combat_bottom + 300,
    };
    assert_eq!(ed.move_box("k1", below.x, below.y), "");
    let chart = parsed(&ed.chart_json());
    assert!(chart.get("size").is_none(), "{chart}");
    let bounds = chart["bounds"].clone();
    let drawn = ed.with_chart(|c| c.laid.places.clone()).unwrap();
    let lanes = chart["lanes"].as_array().unwrap();
    assert_eq!(lanes.len(), 2);
    for lane in lanes {
        for gone in [
            "total",
            "top",
            "height",
            "rest_top",
            "inherited_top",
            "maxScroll",
        ] {
            assert!(lane.get(gone).is_none(), "{gone} in {lane}");
        }
        assert!(lane["title"].is_string(), "{lane}");
        let rect = &lane["rect"];
        assert_eq!(
            (&rect["x"], &rect["w"]),
            (&bounds["x"], &bounds["w"]),
            "{lane}"
        );
        assert!(
            rect["y"].is_i64() && rect["h"].as_i64().unwrap() > 0,
            "{lane}"
        );
        assert!(lane["inherited"].get("origin").is_none(), "{lane}");
        for binding in lane["bindings"].as_array().unwrap() {
            assert!(binding.get("origin").is_none(), "{binding}");
            if let Some(start) = binding["start"].as_str().filter(|s| !s.is_empty()) {
                let at = drawn[start];
                assert_eq!(binding["place"], json!({"x": at.x, "y": at.y}), "{start}");
            }
        }
    }
    let boxes = chart["boxes"].as_array().unwrap();
    for b in boxes {
        assert!(b.get("origin").is_none(), "{b}");
        let id = b["id"].as_str().unwrap();
        assert_eq!(
            b["place"],
            json!({"x": drawn[id].x, "y": drawn[id].y}),
            "{id}"
        );
    }
    let k1 = boxes.iter().find(|b| b["id"] == "k1").unwrap();
    assert_eq!(k1["place"], json!({"x": below.x, "y": below.y}));
    assert_eq!(k1["lane"], 0, "it still lives in Default's band");
    let bottom = bounds["y"].as_i64().unwrap() + bounds["h"].as_i64().unwrap();
    assert!(
        bottom >= i64::from(below.y + gremlin_core::flow_layout::BOX.h),
        "{bounds}"
    );
}

/// 16 S99, S100: Tidy Everything after the first binding of a band is deleted puts the next
/// binding back on its band's first row. The model still keeps the deleted binding's first
/// places, so its Undo brings it back where it was, but a place kept for an item the profile no
/// longer has covers nothing. Fails on the old code: the deleted binding's kept places covered
/// Default's first rows, so Tidy laid X Axis's binding below them.
#[test]
fn tidy_everything_after_deleting_a_bands_first_binding_uses_its_first_row() {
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
    assert_eq!(
        s2,
        Some(first),
        "X Axis's binding is on Default's first row"
    );
}

/// 16 S96, S99 (an inherited chip is an item: laid out once, it stays): Combat's chip, never
/// moved, keeps the place it was first drawn at when Default's band gains a row (a new binding
/// of Button 3), so it is not drawn over Combat's Button 2, which keeps its place too; the
/// chip's place is written with Combat's lane at the next save. Fails on the old code: a chip
/// had no first place and followed its band's row, a row lower, onto Button 2's control box.
#[test]
fn an_unmoved_inherited_chip_stays_when_a_band_above_gains_a_row() {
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

/// 16 S104 (D-16-WORLD-CANVAS: the per-lane counts and scrolling removed): a band shows all its
/// bindings. With 40 bindings in Default and 5 in Combat, each is in its lane's `bindings`, and
/// each title is the band's own words with no count. Fails on the old code: each lane had a
/// `total` for the count the canvas put in its title, and the lane scrolled.
#[test]
fn a_band_lists_every_binding_and_its_title_has_no_count() {
    use super::tests::{fake_on, STICK};
    let input = |n: u32| {
        let mode = if n <= 40 { "Default" } else { "Combat" };
        format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
             <mode>{mode}</mode><input-id>{n}</input-id><binding id=\"s{n}\">\
             <behavior>button</behavior><connect id=\"c{n}\" to=\"b{n}\"/></binding></input>"
        )
    };
    let action = |n: u32| {
        format!(
            "<action id=\"b{n}\" type=\"smart-toggle\"><property type=\"activation-mode\">\
             <name>activation-mode</name><value>both</value></property></action>"
        )
    };
    let text = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{}</inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>{}</library>\
         <modes><mode>Default</mode><mode parent=\"Default\">Combat</mode></modes></profile>",
        (1..=45).map(input).collect::<String>(),
        (1..=45).map(action).collect::<String>()
    );
    let env = fake_on(&text, Vec::new(), None);
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let lanes = chart["lanes"].as_array().unwrap();
    assert_eq!(lanes.len(), 2);
    for (lane, (mode, count, title)) in lanes.iter().zip([
        ("Default", 40, "Mode Default"),
        ("Combat", 5, "Mode Combat · inherits from Default"),
    ]) {
        assert_eq!(lane["mode"], mode);
        assert_eq!(lane["title"], title, "{mode}");
        assert!(lane.get("total").is_none(), "{mode}");
        let starts: Vec<&str> = lane["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b["start"].as_str())
            .filter(|start| !start.is_empty())
            .collect();
        assert_eq!(starts.len(), count, "{mode}: {starts:?}");
    }
}
