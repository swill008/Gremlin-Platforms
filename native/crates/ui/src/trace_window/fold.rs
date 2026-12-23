// SPDX-License-Identifier: GPL-3.0-only

//! The State block on the Trace tab (01 S185 (1)): the snapshot's lines (control "State",
//! from its "State (<reason>)" line on) show as one folded line, "State (N lines) ▸", that
//! opens on a click. trace.log and state.txt keep every line; only the tab folds them, and
//! not while Find has text (a found line shows where it is).

use std::collections::HashSet;

use super::Line;

/// A shown line: time, control, point, detail, warning, and how it folds ([`FOLD_NONE`],
/// [`FOLD_CLOSED`] or [`FOLD_OPEN`]).
pub type Shown = (String, String, String, String, bool, i32);

/// A plain line.
pub const FOLD_NONE: i32 = 0;
/// A folded State block: one line standing for all of it.
pub const FOLD_CLOSED: i32 = 1;
/// The first line of an opened State block.
pub const FOLD_OPEN: i32 = 2;

/// The control the state snapshot writes its lines under.
const STATE: &str = "State";

fn starts_block(line: &Line) -> bool {
    line.1 == STATE && line.3.starts_with("State (")
}

/// Which block a line starts: its time (a block's lines share their first line's time).
pub fn block_id(time: &str) -> String {
    time.to_string()
}

fn shown(line: Line, fold: i32) -> Shown {
    (line.0, line.1, line.2, line.3, line.4, fold)
}

/// The lines as the tab shows them: each State block folded unless its [`block_id`] is in
/// `open`; with `fold` false every line shows as it is.
pub fn fold(lines: Vec<Line>, open: &HashSet<String>, fold: bool) -> Vec<Shown> {
    if !fold {
        return lines.into_iter().map(|l| shown(l, FOLD_NONE)).collect();
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut lines = lines.into_iter().peekable();
    while let Some(first) = lines.next() {
        if !starts_block(&first) {
            out.push(shown(first, FOLD_NONE));
            continue;
        }
        let mut block = vec![first];
        while let Some(next) = lines.peek() {
            if next.1 != STATE || starts_block(next) {
                break;
            }
            block.extend(lines.next());
        }
        let count = block.len();
        let mut rest = block.into_iter();
        let Some((time, control, point, detail, warning)) = rest.next() else {
            continue;
        };
        if open.contains(&block_id(&time)) {
            out.push((
                time,
                control,
                point,
                format!("{detail} ▾"),
                warning,
                FOLD_OPEN,
            ));
            out.extend(rest.map(|l| shown(l, FOLD_NONE)));
        } else {
            let folded = format!("State ({count} lines) ▸");
            out.push((time, control, point, folded, warning, FOLD_CLOSED));
        }
    }
    out
}
