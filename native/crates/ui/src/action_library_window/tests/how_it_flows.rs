// SPDX-License-Identifier: GPL-3.0-only

//! How it flows (16 S163, S165; B-Q2 a): the read-only chart, laid out by the one layout rule.

use gremlin_core::action_library::FlowLevel;
use gremlin_core::flow_layout::{COLUMN, GATES, LEFT};
use serde_json::{json, Value};

use super::{boxed, fake, flow, repeat_builtin, tempo, vjoy};
use crate::action_library_window::how_it_flows::how_it_flows;

fn chart(f: &gremlin_core::action_library::SavedFlow) -> Value {
    crate::binding_pages::testkit::ensure_registry();
    how_it_flows(f, crate::action_library_window::no_facts().facts())
}

fn the_box<'a>(chart: &'a Value, id: &str) -> &'a Value {
    chart["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap_or_else(|| panic!("no box {id}: {chart}"))
}

fn the_connection<'a>(chart: &'a Value, from: &str, to: &str) -> &'a Value {
    chart["connections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["from"] == from && c["to"] == to)
        .unwrap_or_else(|| panic!("no connection {from} -> {to}: {chart}"))
}

/// 16 S163, S165: every open end is listed with its number beside the box it leads into, drawn
/// left of it; a flow of Mine numbers its open ends and has no list; a built-in's badges are
/// its notes' places, explained in order.
#[test]
fn open_ends_are_hollow_circles_with_their_numbers() {
    let mine = flow(
        "Two ends",
        FlowLevel::Advanced,
        vec![
            tempo("b1", None, &[("short", "b3")]),
            boxed("b2", "smart-toggle", None, &[("out", "b3")]),
            vjoy("b3", 1, None),
        ],
        &[(1, "b1"), (2, "b2")],
    );
    let c = chart(&mine);
    let ends = c["openEnds"].as_array().unwrap();
    let numbered: Vec<(u64, &str, u64)> = ends
        .iter()
        .map(|e| {
            (
                e["n"].as_u64().unwrap(),
                e["to"].as_str().unwrap(),
                e["badge"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(numbered, [(1, "b1", 1), (2, "b2", 2)]);
    for e in ends {
        let to = the_box(&c, e["to"].as_str().unwrap());
        assert!(e["x"].as_i64().unwrap() < to["x"].as_i64().unwrap(), "{e}");
        assert_eq!(e["y"], to["y"], "an open end sits on its box's row");
    }
    assert_eq!(c["notes"], json!([]));
    assert_eq!(c["layout"]["box"], json!({"w": 160, "h": 56}));

    let built_in = chart(&repeat_builtin());
    assert_eq!(built_in["openEnds"][0]["badge"], 1);
    assert_eq!(the_box(&built_in, "b2")["badge"], 2);
    assert!(the_box(&built_in, "b1").get("badge").is_none());
    assert_eq!(
        built_in["notes"],
        json!([
            {"badge": 1, "text": "your control connects here"},
            {"badge": 2, "text": "waits, then goes round again while held"},
        ])
    );
    // The editor's box words: the name, the editor's settings line, the points.
    let wait = the_box(&built_in, "b2");
    assert_eq!(wait["kind"], "box");
    assert_eq!(wait["box"]["name"], "Wait");
    assert_eq!(wait["box"]["line"], "200 ms · Hold");
    let tempo_box = the_box(&c, "b1");
    let points: Vec<&str> = tempo_box["box"]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["label"].as_str().unwrap())
        .collect();
    assert_eq!(points, ["short", "long"]);
    assert_eq!(tempo_box["box"]["line"], "500 ms");
    // The window's details carry the same chart for the selected flow.
    let env = fake();
    let mut win = super::window(&env);
    assert_eq!(win.select("Hold to repeat a key"), "");
    let details = super::parsed(&win.details_json());
    assert_eq!(details["chart"], built_in);
}

/// 16 S163: a loop through a Wait box is drawn as the editor draws it: the way back is marked
/// `loop_back`, the way on isn't.
#[test]
fn a_loop_through_wait_is_drawn_as_the_editor_draws_it() {
    let c = chart(&repeat_builtin());
    assert_eq!(the_connection(&c, "b1", "b2")["loop_back"], false);
    assert_eq!(the_connection(&c, "b2", "b1")["loop_back"], true);
    let b1 = the_box(&c, "b1")["x"].as_i64().unwrap();
    let b2 = the_box(&c, "b2")["x"].as_i64().unwrap();
    assert!(b1 < b2, "the way on goes right");
}

/// 16 S163 with S99's one layout: boxes with saved places keep their shape (moved as one, the
/// leftmost into the first box column after the open end and its gates); a box with none is
/// laid out clear of them.
#[test]
fn saved_places_keep_their_shape_and_others_are_laid_out() {
    let f = flow(
        "Placed",
        FlowLevel::Simple,
        vec![
            tempo("b1", Some((0, 0)), &[("short", "b2"), ("long", "b3")]),
            vjoy("b2", 1, Some((220, 60))),
            vjoy("b3", 2, None),
        ],
        &[(1, "b1")],
    );
    let c = chart(&f);
    let at = |id: &str| {
        let b = the_box(&c, id);
        (b["x"].as_i64().unwrap(), b["y"].as_i64().unwrap())
    };
    let (x1, y1) = at("b1");
    let (x2, y2) = at("b2");
    assert_eq!((x2 - x1, y2 - y1), (220, 60), "the shape is kept");
    assert_eq!(x1, i64::from(LEFT + (1 + GATES) * COLUMN));
    assert_eq!(c["openEnds"][0]["x"], LEFT);
    // The topmost saved box is on the lane's first row, beside its open end (a saved place is a
    // world point, D-16-WORLD-CANVAS).
    assert_eq!(
        c["openEnds"][0]["y"], y1,
        "the open end sits on its box's row"
    );
    let (x3, y3) = at("b3");
    assert!(
        (x3, y3) != (x1, y1) && (x3, y3) != (x2, y2),
        "b3 at {x3},{y3}"
    );
    let w = c["size"]["w"].as_i64().unwrap();
    let h = c["size"]["h"].as_i64().unwrap();
    for (x, y) in [(x1, y1), (x2, y2), (x3, y3)] {
        assert!(x + 160 <= w && y + 56 <= h, "the size holds every box");
    }
    // Moved the same way, the same chart.
    let mut moved = f.clone();
    moved.boxes[0] = tempo("b1", Some((500, 40)), &[("short", "b2"), ("long", "b3")]);
    moved.boxes[1] = vjoy("b2", 1, Some((720, 100)));
    assert_eq!(chart(&moved)["boxes"], c["boxes"]);
}
