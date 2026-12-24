// SPDX-License-Identifier: GPL-3.0-only

//! Test-only counts of the graphs this thread builds: `FlowGraph::of` (every `SummaryView::of`
//! makes one too) and `SummaryView::of`. Never part of the shipped program.

use std::cell::Cell;

thread_local! {
    static GRAPHS: Cell<usize> = const { Cell::new(0) };
    static VIEWS: Cell<usize> = const { Cell::new(0) };
}

pub(crate) fn graph_built() {
    GRAPHS.with(|n| n.set(n.get() + 1));
}

pub(crate) fn view_built() {
    VIEWS.with(|n| n.set(n.get() + 1));
}

/// `(FlowGraph::of calls, SummaryView::of calls)` on this thread since the last [`reset`].
pub fn counts() -> (usize, usize) {
    (GRAPHS.with(Cell::get), VIEWS.with(Cell::get))
}

/// Starts the counts again from nothing.
pub fn reset() {
    GRAPHS.with(|n| n.set(0));
    VIEWS.with(|n| n.set(0));
}
