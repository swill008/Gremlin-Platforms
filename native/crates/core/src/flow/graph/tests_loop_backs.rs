// SPDX-License-Identifier: GPL-3.0-only

//! The connections drawn going back round a loop (16 S79, `FlowGraph::loop_backs`) and how they
//! differ from the Run's and the Wait box's rule (16 S31, S108, `FlowGraph::loop_returns`). The
//! graphs are built by hand as in `tests.rs`; the last test lays the same shapes out with the
//! chart's layout and checks the mark against the columns it draws.
//!
//! Old code: `loop_backs` did not exist and the chart and History marked `loop_returns`, which
//! marks every connection out of a Wait box on the loop (`W1 -> W2` too) and, for a loop
//! entered at its Wait box, the connection drawn forward; with `loop_returns` standing in for
//! `loop_backs` every test here but the Wait-free one fails.

use super::tests::{graph, node, set, start_to};
use super::*;
use crate::flow_layout::{lanes_of, lay_out, places_of, LayoutInput, Shown};
use crate::profile_xml::read;

/// A box with a connection from point `out` to each of `to` and its `<lane>` in the Default
/// mode, naming `binding` when given (04 S14).
fn laned(id: &str, kind: &str, binding: Option<&str>, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
        .collect();
    let binding = binding
        .map(|b| format!(r#" binding="{b}""#))
        .unwrap_or_default();
    format!(r#"<action id="{id}" type="{kind}">{connects}<lane mode="Default"{binding}/></action>"#)
}

#[test]
fn loop_backs_mark_only_the_connection_back_between_two_wait_boxes() {
    // 16 S79: s1 -> w1 -> w2 -> w1. Only w2 -> w1 goes back; w1 -> w2 leads on.
    let g = graph(
        vec![start_to("s1", 1, &["w1"])],
        &[node("w1", "wait", &["w2"]), node("w2", "wait", &["w1"])],
    );
    assert_eq!(g.loop_backs(), set(&["w2-w1"]));
    // The Run's rule is unchanged: both Wait boxes are on the loop (16 S31, S108).
    assert_eq!(g.loop_returns(), set(&["w1-w2", "w2-w1"]));
}

#[test]
fn loop_backs_mark_only_the_connection_back_past_a_box_between_two_wait_boxes() {
    // s1 -> w1 -> b -> w2 -> w1: w1 -> b leads on although b is no Wait box.
    let g = graph(
        vec![start_to("s1", 1, &["w1"])],
        &[
            node("w1", "wait", &["b"]),
            node("b", "test-box", &["w2"]),
            node("w2", "wait", &["w1"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["w2-w1"]));
    assert_eq!(g.loop_returns(), set(&["w1-b", "w2-w1"]));
}

#[test]
fn loop_backs_do_not_follow_the_order_the_file_lists_the_boxes_in() {
    // The same two loops with the boxes listed the other way round: the walk goes from the
    // start, so the mark stays on the connection back.
    let g = graph(
        vec![start_to("s1", 1, &["w1"])],
        &[node("w2", "wait", &["w1"]), node("w1", "wait", &["w2"])],
    );
    assert_eq!(g.loop_backs(), set(&["w2-w1"]));
    let g = graph(
        vec![start_to("s1", 1, &["w1"])],
        &[
            node("w2", "wait", &["w1"]),
            node("b", "test-box", &["w2"]),
            node("w1", "wait", &["b"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["w2-w1"]));
}

#[test]
fn loop_backs_of_a_loop_entered_at_its_second_wait_box_mark_the_connection_drawn_back() {
    // w1 -> w2 -> w1 entered at w2: the walk meets w2 then w1, so w1 -> w2 goes back, in
    // either file order.
    for boxes in [
        [node("w1", "wait", &["w2"]), node("w2", "wait", &["w1"])],
        [node("w2", "wait", &["w1"]), node("w1", "wait", &["w2"])],
    ] {
        let g = graph(vec![start_to("s1", 1, &["w2"])], &boxes);
        assert_eq!(g.loop_backs(), set(&["w1-w2"]));
    }
    // Entered at both: the first start's way in draws the loop (16 S69), the second leads in.
    let boxes = [node("w1", "wait", &["w2"]), node("w2", "wait", &["w1"])];
    let g = graph(
        vec![start_to("s1", 1, &["w1"]), start_to("s2", 2, &["w2"])],
        &boxes,
    );
    assert_eq!(g.loop_backs(), set(&["w2-w1"]));
    let g = graph(
        vec![start_to("s1", 1, &["w2"]), start_to("s2", 2, &["w1"])],
        &boxes,
    );
    assert_eq!(g.loop_backs(), set(&["w1-w2"]));
}

#[test]
fn loop_backs_of_a_loop_entered_at_its_wait_box_mark_the_connection_drawn_back() {
    // Map gap BF-W1-25 (a): s1 -> w -> x -> w. The chart draws x -> w right to left; the Run's
    // return is still w -> x (what leaves the Wait box round the loop).
    let g = graph(
        vec![start_to("s1", 1, &["w"])],
        &[node("w", "wait", &["x"]), node("x", "test-box", &["w"])],
    );
    assert_eq!(g.loop_backs(), set(&["x-w"]));
    assert_eq!(g.loop_returns(), set(&["w-x"]));

    // a -> b -> w -> c -> a: the connection back into the box the start enters at.
    let loop_boxes = [
        node("a", "test-box", &["b"]),
        node("b", "test-box", &["w"]),
        node("w", "wait", &["c"]),
        node("c", "test-box", &["a"]),
    ];
    for (entry, back) in [("a", "c-a"), ("b", "a-b"), ("w", "b-w"), ("c", "w-c")] {
        let g = graph(vec![start_to("s1", 1, &[entry])], &loop_boxes);
        assert_eq!(g.loop_backs(), set(&[back]), "entered at {entry}");
        assert_eq!(g.loop_returns(), set(&["w-c"]), "entered at {entry}");
    }
}

#[test]
fn loop_backs_of_loops_no_start_reaches_walk_the_lane_boxes_first_then_the_box_order() {
    // No start: x is first in box order, so x -> w -> x marks w -> x.
    let g = graph(
        vec![],
        &[
            node("x", "test-box", &["w"]),
            node("w", "wait", &["x"]),
            node("in", "test-box", &["w"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["w-x"]));
    // A lane box heads its part (04 S14): w is walked first, so x -> w is the one back.
    let g = graph(
        vec![],
        &[
            node("x", "test-box", &["w"]),
            laned("w", "wait", None, &["x"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["x-w"]));
    // A lane box naming a binding is walked straight after that binding's start, before the
    // next start: s3 -> x comes after it and only leads in.
    let g = graph(
        vec![
            start_to("s1", 1, &[]),
            start_to("s2", 2, &[]),
            start_to("s3", 3, &["x"]),
        ],
        &[
            node("x", "test-box", &["w"]),
            laned("w", "wait", Some("s2"), &["x"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["x-w"]));
}

#[test]
fn loop_backs_skip_a_loop_without_a_wait_box() {
    // a -> b -> a has no Wait box (Health names it): nothing is marked. Beside it a -> w -> a is
    // the loop the program allows: only w -> a is.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &["b"]), node("b", "test-box", &["a"])],
    );
    assert!(g.loop_backs().is_empty());
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[
            node("a", "test-box", &["b", "w"]),
            node("b", "test-box", &["a"]),
            node("w", "wait", &["a"]),
        ],
    );
    assert_eq!(g.loop_backs(), set(&["w-a"]));
    // A Wait box connected to itself goes back; any other box connected to itself does not.
    let g = graph(
        vec![start_to("s1", 1, &["w", "a"])],
        &[node("w", "wait", &["w"]), node("a", "test-box", &["a"])],
    );
    assert_eq!(g.loop_backs(), set(&["w-w"]));
}

const DEV: &str = "11111111-1111-4111-8111-111111111111";

/// A binding start and the boxes it connects to, in order.
type Start<'a> = (&'a str, &'a [&'a str]);

/// A Default-mode profile: one button input per start (`(start, [box it connects to])`, the
/// buttons numbered in order) and the boxes.
fn profile_of(starts: &[Start], boxes: &[String]) -> crate::profile_xml::Profile {
    let inputs: String = starts
        .iter()
        .zip(1..)
        .map(|((start, to), n)| {
            let connects: String = to
                .iter()
                .map(|to| format!(r#"<connect id="{start}-{to}" to="{to}"/>"#))
                .collect();
            format!(
                "<input><device-id>{DEV}</device-id><input-type>button</input-type>\
                 <mode>Default</mode><input-id>{n}</input-id><binding id=\"{start}\">\
                 <behavior>button</behavior>{connects}</binding></input>"
            )
        })
        .collect();
    read(&format!(
        r#"<profile version="17"><inputs>{inputs}</inputs><library>{}</library><modes><mode>Default</mode></modes></profile>"#,
        boxes.concat()
    ))
    .unwrap()
}

/// 16 S79, S99: the marked connections are exactly the ones the chart's layout draws from right
/// to left (into the same column or one further left), in the view of everything, for every
/// shape above that has a Wait box on each loop.
#[test]
fn loop_backs_are_the_connections_the_chart_draws_right_to_left() {
    let two = || [node("w1", "wait", &["w2"]), node("w2", "wait", &["w1"])];
    let between = || {
        vec![
            node("w1", "wait", &["b"]),
            node("b", "smart-toggle", &["w2"]),
            node("w2", "wait", &["w1"]),
        ]
    };
    let round = || {
        vec![
            node("a", "smart-toggle", &["b"]),
            node("b", "smart-toggle", &["w"]),
            node("w", "wait", &["c"]),
            node("c", "smart-toggle", &["a"]),
        ]
    };
    let mut shapes: Vec<(Vec<Start>, Vec<String>)> = vec![
        (vec![("s1", &["w1"][..])], two().to_vec()),
        (vec![("s1", &["w1"][..])], two().into_iter().rev().collect()),
        (vec![("s1", &["w1"][..])], between()),
        (
            vec![("s1", &["w1"][..])],
            between().into_iter().rev().collect(),
        ),
        (vec![("s1", &["w2"][..])], two().to_vec()),
        (
            vec![("s1", &["w1"][..]), ("s2", &["w2"][..])],
            two().to_vec(),
        ),
        (
            vec![("s1", &["w"][..])],
            vec![node("w", "wait", &["x"]), node("x", "smart-toggle", &["w"])],
        ),
        (
            vec![("s1", &[][..]), ("s2", &[][..]), ("s3", &["x"][..])],
            vec![
                node("x", "smart-toggle", &["w"]),
                laned("w", "wait", Some("s2"), &["x"]),
            ],
        ),
    ];
    for entry in [&["a"][..], &["b"][..], &["w"][..], &["c"][..]] {
        shapes.push((vec![("s1", entry)], round()));
    }
    for (starts, boxes) in shapes {
        let profile = profile_of(&starts, &boxes);
        let graph = FlowGraph::of(&profile);
        let placed = places_of(&profile);
        let lanes = lanes_of(&profile);
        let laid = lay_out(&LayoutInput {
            graph: &graph,
            modes: &profile.modes,
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
        });
        let x = |id: &str| laid.places.get(id).map(|place| place.x);
        let mut leftward: HashSet<String> = HashSet::new();
        for from in graph.boxes() {
            for connection in graph.outs(from) {
                let (Some(from_x), Some(to_x)) = (x(from.as_str()), x(connection.to.as_str()))
                else {
                    panic!("{from} -> {} is not drawn ({starts:?})", connection.to);
                };
                if to_x <= from_x {
                    leftward.insert(connection.id.clone());
                }
            }
        }
        assert!(!leftward.is_empty(), "{starts:?}: no loop drawn");
        assert_eq!(graph.loop_backs(), leftward, "{starts:?} {boxes:?}");
    }
}
