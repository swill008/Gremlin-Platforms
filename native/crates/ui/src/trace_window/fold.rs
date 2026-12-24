// SPDX-License-Identifier: GPL-3.0-only

//! The State block on the Trace tab (01 S185 (1)): the snapshot's lines (control "State",
//! from its "State (<reason>)" line on) show as one folded line, "State (N lines) ▸", that
//! opens on a click. trace.log and state.txt keep every line; only the tab folds them, and
//! not while Find has text (a found line shows where it is).

use std::collections::{HashMap, HashSet};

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

/// Which block a line starts: its time, and how many blocks before it in the list started at
/// that same time (two sections changed within one millisecond, or one time on two days, are
/// two blocks, and each opens on its own click). The first block at a time is the time alone.
pub fn block_id(time: &str, earlier: usize) -> String {
    if earlier == 0 {
        time.to_string()
    } else {
        format!("{time} #{earlier}")
    }
}

/// The [`block_id`] of the block the shown row `at` stands for (a folded or opened State
/// line), counted the way [`fold`] counts them: every block shows one such row, in order.
/// None for a plain line or a row that is not there.
pub fn shown_block_id(rows: &[Shown], at: usize) -> Option<String> {
    let row = rows.get(at).filter(|row| row.5 != FOLD_NONE)?;
    let earlier = rows[..at]
        .iter()
        .filter(|r| r.5 != FOLD_NONE && r.0 == row.0)
        .count();
    Some(block_id(&row.0, earlier))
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
    let mut out: Vec<Shown> = Vec::with_capacity(lines.len());
    // The blocks started so far at each time (for `block_id`).
    let mut started: HashMap<String, usize> = HashMap::new();
    // The block being read: where its first line stands in `out`, how many lines it has so
    // far, and whether it shows open. The tracer writes a block in one piece (core
    // `write_section_lines`); a State line still belongs to the block that began before it if
    // a line of another control stands between them, which stays where it is.
    let mut current: Option<(usize, usize, bool)> = None;
    fn close(out: &mut [Shown], block: Option<(usize, usize, bool)>) {
        if let Some((at, count, false)) = block {
            out[at].3 = format!("State ({count} lines) ▸");
        }
    }
    for line in lines {
        if starts_block(&line) {
            close(&mut out, current.take());
            let earlier = started.entry(line.0.clone()).or_default();
            let is_open = open.contains(&block_id(&line.0, *earlier));
            *earlier += 1;
            let kind = if is_open { FOLD_OPEN } else { FOLD_CLOSED };
            let mut first = shown(line, kind);
            if is_open {
                first.3 = format!("{} ▾", first.3);
            }
            current = Some((out.len(), 1, is_open));
            out.push(first);
        } else if line.1 == STATE {
            match current.as_mut() {
                Some((_, count, is_open)) => {
                    *count += 1;
                    if *is_open {
                        out.push(shown(line, FOLD_NONE));
                    }
                }
                None => out.push(shown(line, FOLD_NONE)),
            }
        } else {
            out.push(shown(line, FOLD_NONE));
        }
    }
    close(&mut out, current);
    out
}
