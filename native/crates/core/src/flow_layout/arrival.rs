// SPDX-License-Identifier: GPL-3.0-only

//! Where the places of items that come from another profile land (16 S97; 08 S148;
//! D-16-WORLD-CANVAS, D-16-NO-BANDS): a Device Pack, a Device Library configuration and an
//! import of bindings bring boxes, starts and free control boxes with the places they had in
//! their own profile, which are points on that profile's world plane, not on this one's. All the
//! incoming items keep their shape (the same offsets from each other, every mode together) and
//! move as one block: its left on the left edge ([`LEFT`]) and its top on the next free row below
//! everything this profile draws ([`Laid::next_row`](super::Laid::next_row)), on the grid while
//! Snap to Grid is on. Below the lowest item nothing is drawn, so the block covers nothing. A
//! restore or a whole-profile import replaces everything and never comes here.

use super::{lay_out, LayoutInput, Shown, LEFT};
use crate::flow::grid::snap_up;
use crate::flow::Place;

/// One incoming item that has a place (a box, a start, a start's moved gate, a free control
/// box): the point it comes with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arriving {
    pub place: Place,
}

/// How far the incoming block moves (dx, dy): its top left (the least x and y of `arriving`)
/// onto `{LEFT, next_row().y}` of the view of everything of `input`, each rounded up to `grid`
/// ([`snap_up`]; the profile's `new_item_grid`). `{0, 0}` when nothing arrives with a place.
pub fn arrival_shift(input: &LayoutInput, arriving: &[Arriving], grid: Option<i32>) -> Place {
    let (Some(left), Some(top)) = (
        arriving.iter().map(|a| a.place.x).min(),
        arriving.iter().map(|a| a.place.y).min(),
    ) else {
        return Place { x: 0, y: 0 };
    };
    let everything = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: Shown::Everything,
        placed: input.placed,
        lanes: input.lanes,
        heights: input.heights,
        sizes: input.sizes,
        central: input.central,
        grid: input.grid,
        preset: input.preset,
        unbound: input.unbound,
    };
    let row = lay_out(&everything).next_row(None);
    let to = snap_up(Place { x: LEFT, y: row.y }, grid);
    Place {
        x: to.x.saturating_sub(left),
        y: to.y.saturating_sub(top),
    }
}
