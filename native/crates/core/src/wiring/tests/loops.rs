// SPDX-License-Identifier: GPL-3.0-only

//! A loop of connections with no Wait box (16 S24-S26; 06 S199): the profile still runs, only
//! the loop's boxes are left out, with one user-log line naming them.

use super::{
    action, button, connects, factory, linked, profile, recorder, root, seen, MODES, STICK,
};
use crate::flow::FlowGraph;
use crate::wiring::graph::build::loop_line;
use crate::wiring::{LeftOut, LeftOutWhy, Wiring};

/// A box of `kind` (built as an echo) passing what reaches it on along `point` to `to`.
fn echo_as(id: &str, kind: &str, point: &str, to: &[&str]) -> String {
    linked(
        action(id, kind, &[("label", id), ("point", point)]),
        &connects(id, point, to),
    )
}

/// 16 S26, 06 S199, 05 S99: a loop with no Wait box leaves out only its boxes; the rest of the
/// binding runs, and the user-log line names the boxes, the control and the mode. Fails on the
/// old code: the loop failed the whole build at depth 64, so no binding ran.
#[test]
fn a_loop_without_a_wait_box_leaves_out_only_its_boxes() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a", "free"]),
            echo_as("a", "echo", "out", &["x"]),
            echo_as("x", "tempo", "short", &["y"]),
            echo_as("y", "smart-toggle", "out", &["x"]),
            recorder("free", "free", "both"),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("tempo", super::build_echo);
    f.register("smart-toggle", super::build_echo);
    let mut w = Wiring::build(&p, &f).expect("a loop no longer fails the build");
    assert_eq!(
        w.left_out(),
        [LeftOut {
            boxes: vec!["x".to_owned(), "y".to_owned()],
            why: LeftOutWhy::LoopWithoutWait,
            detail: String::new(),
        }]
    );
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["a true", "free true Native"]);
    assert_eq!(
        loop_line(&p, &FlowGraph::of(&p), &w.left_out()[0].boxes),
        format!(
            "These boxes loop without a Wait box, so the profile leaves them out: Tempo, Smart \
             Toggle ({STICK} Button 1, Mode Default)."
        )
    );
}

/// 16 S24: a loop that passes a Wait box is kept: nothing is left out. (The rounds are the
/// Wait box's, tested with it.) Fails on the old code: the loop failed the build.
#[test]
fn a_loop_through_a_wait_box_is_kept() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["w"]),
            echo_as("w", "wait", "out", &["z"]),
            echo_as("z", "echo", "out", &["w"]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("wait", super::build_echo);
    let w = Wiring::build(&p, &f).unwrap();
    assert!(w.left_out().is_empty());
}
