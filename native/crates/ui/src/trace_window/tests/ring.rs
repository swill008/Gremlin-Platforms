// SPDX-License-Identifier: GPL-3.0-only

//! The trace list's two long-running rules (2026-12-23, TRACE-FIX3): a State block folds as one
//! block even when lines of other controls came in between its lines (S185 (1)), and a full
//! 5000-line ring keeps the view where it is and following (S149) instead of resetting the
//! list on every refresh.

use std::collections::HashSet;

use super::super::fold::{fold, FOLD_CLOSED, FOLD_NONE, FOLD_OPEN};
use super::super::*;

fn line(time: &str, control: &str, detail: &str) -> Line {
    (
        time.into(),
        control.into(),
        "EVENT".into(),
        detail.into(),
        false,
    )
}

/// A State block whose sections are written one at a time can have another control's line
/// between them; the block still folds as one line and the other line stays where it is.
#[test]
fn an_interleaved_line_does_not_split_the_folded_state_block() {
    let lines = vec![
        line("10:00:00.000", "State", "State (tracing on)"),
        line("10:00:00.001", "State", "Program: a"),
        line("10:00:00.002", "Raw", "a button changed"),
        line("10:00:00.003", "State", "Devices: b"),
        line("10:00:00.004", "State", "Options: c"),
    ];
    let shown = fold(lines.clone(), &HashSet::new(), true);
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0].3, "State (4 lines) ▸");
    assert_eq!(shown[0].5, FOLD_CLOSED);
    assert_eq!(shown[1].1, "Raw");
    assert_eq!(shown[1].5, FOLD_NONE);
    // Open: every line of the block shows, the other line where it came.
    let open = HashSet::from(["10:00:00.000".to_string()]);
    let shown = fold(lines, &open, true);
    let texts: Vec<&str> = shown.iter().map(|s| s.3.as_str()).collect();
    assert_eq!(
        texts,
        [
            "State (tracing on) ▾",
            "Program: a",
            "a button changed",
            "Devices: b",
            "Options: c"
        ]
    );
    assert_eq!(shown[0].5, FOLD_OPEN);
}

fn shown(n: usize) -> Shown {
    (
        format!("t{n}"),
        "c".into(),
        "EVENT".into(),
        format!("l{n}"),
        false,
        0,
    )
}

fn rows(range: std::ops::Range<usize>) -> Vec<Shown> {
    range.map(shown).collect()
}

/// A full ring drops its oldest lines as new ones come: the list removes them at the front and
/// appends at the end, never a reset.
#[test]
fn a_full_ring_removes_at_the_front_and_appends_without_a_reset() {
    let mut list = TraceLines::default();
    let mut ops = Vec::new();
    list.show(rows(0..5), &mut ops, true);
    assert_eq!(ops, [ModelOp::Insert { first: 0, last: 4 }]);
    ops.clear();
    // Two lines fell off the front and three were added.
    list.show(rows(2..8), &mut ops, true);
    assert_eq!(
        ops,
        [
            ModelOp::Remove { first: 0, last: 1 },
            ModelOp::Insert { first: 3, last: 5 }
        ]
    );
    assert_eq!(list.rows, rows(2..8));
    // Only dropped, nothing added (the list shrank).
    ops.clear();
    list.show(rows(4..8), &mut ops, true);
    assert_eq!(ops, [ModelOp::Remove { first: 0, last: 1 }]);
    // Nothing changed.
    ops.clear();
    list.show(rows(4..8), &mut ops, true);
    assert!(ops.is_empty());
    // Something that is not the same list (a filter changed): a reset.
    list.show(rows(100..103), &mut ops, true);
    assert_eq!(ops, [ModelOp::Reset]);
    // A filter change that leaves out the first row is a reset, not a slide of the ring.
    let mut list = TraceLines::default();
    list.show(rows(0..5), &mut Vec::new(), true);
    ops.clear();
    list.show(rows(1..5), &mut ops, false);
    assert_eq!(ops, [ModelOp::Reset]);
}

/// With the ring full the shown count does not grow, yet the view must keep following the newest
/// line: the step still says lines were added.
#[test]
fn a_full_ring_still_tells_the_view_to_follow_the_newest_line() {
    let (fake, mut view) = super::rows::three_sticks();
    let line = |n: usize| {
        (
            format!("t{n}"),
            "c".into(),
            "EVENT".into(),
            format!("l{n}"),
            false,
        )
    };
    fake.state.lock().unwrap().lines = (0..50).map(line).collect();
    fake.state.lock().unwrap().version += 1;
    view.refresh();
    view.take_events();
    fake.state.lock().unwrap().lines = (1..=50).map(line).collect();
    fake.state.lock().unwrap().version += 1;
    view.refresh();
    let events = view.take_events();
    assert!(events.contains(&Event::LinesAdded), "{events:?}");
    assert!(
        !events.contains(&Event::Lines(ModelOp::Reset)),
        "no reset: {events:?}"
    );
}
