// SPDX-License-Identifier: GPL-3.0-only

//! Where the places of items that come from another profile land (16 S97; 08 S148;
//! D-16-WORLD-CANVAS): a Device Pack, a Device Library configuration and an import of bindings
//! bring boxes, starts and free control boxes with the places they had in their own profile,
//! which are points on that profile's world plane, not on this one's. The incoming items of one
//! mode keep their shape (the same offsets from each other) and move as one block, so the
//! block's top lands on the first free row of that mode's band, never over an item that is
//! drawn there. A restore or a whole-profile import replaces everything and never comes here.

use std::collections::HashMap;

use super::arrange::{box_rect, height_of, span, Rect};
use super::{lay_out, LayoutInput, Shown, BOX, CHIP, LANE_HEAD, ROW};
use crate::flow::Place;

/// One incoming item that has a place: the mode it will be drawn in, the point it comes with and
/// whether it is a start (a start covers its two gates' columns too).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arriving {
    pub mode: String,
    pub place: Place,
    pub start: bool,
}

/// How far each mode's incoming block moves down: its top on the first row of the mode's band, at
/// or below the band's first row, where the block covers nothing the target draws (the view of
/// everything, `input`'s places and bands). A mode that isn't in the target has no entry, so its
/// items stay as they came. Each mode's block moves by rows of [`ROW`] only, never sideways.
pub fn arrival_shifts(input: &LayoutInput, arriving: &[Arriving]) -> HashMap<String, i32> {
    let everything = LayoutInput {
        graph: input.graph,
        modes: input.modes,
        shown: Shown::Everything,
        placed: input.placed,
        lanes: input.lanes,
        heights: input.heights,
    };
    let laid = lay_out(&everything);
    let mut covered: Vec<Rect> = Vec::new();
    for (id, at) in &laid.places {
        covered.push(box_rect(
            *at,
            span(laid.gates.contains_key(id)),
            height_of(&everything, id),
        ));
    }
    for (mode, claim) in laid.gates.values() {
        covered.push(box_rect(*mode, 1, BOX.h));
        covered.push(box_rect(*claim, 1, BOX.h));
    }
    covered.extend(laid.free.values().map(|at| box_rect(*at, 1, BOX.h)));
    for lane in &laid.lanes {
        if let Some(at) = lane.inherited_place {
            covered.push(Rect {
                x: at.x,
                y: at.y,
                w: CHIP.w,
                h: CHIP.h,
            });
        }
    }
    let reach = covered
        .iter()
        .map(|r| r.y.saturating_add(r.h))
        .max()
        .unwrap_or(0);
    let mut shifts = HashMap::new();
    for lane in &laid.lanes {
        let block: Vec<Rect> = arriving
            .iter()
            .filter(|a| a.mode == lane.mode)
            // An incoming item's drawn height isn't known here: `BOX.h`.
            .map(|a| box_rect(a.place, span(a.start), BOX.h))
            .collect();
        let Some(top) = block.iter().map(|r| r.y).min() else {
            continue;
        };
        let first = lane
            .inherited_top
            .map_or(lane.top.saturating_add(LANE_HEAD), |t| {
                t.saturating_add(ROW)
            });
        // Past `reach` every row is free, so the search ends.
        let rows = (reach.saturating_sub(first).max(0) / ROW).saturating_add(2);
        for row in 0..=rows {
            let dy = first.saturating_add(row * ROW).saturating_sub(top);
            let free = block.iter().all(|r| {
                let moved = Rect {
                    y: r.y.saturating_add(dy),
                    ..*r
                };
                !covered.iter().any(|c| moved.meets(c))
            });
            if free {
                shifts.insert(lane.mode.clone(), dy);
                break;
            }
        }
    }
    shifts
}
