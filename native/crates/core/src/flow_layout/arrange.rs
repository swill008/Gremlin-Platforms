// SPDX-License-Identifier: GPL-3.0-only

//! Where the boxes of each band go (16 S99), and the Arrange menu's Align and Distribute
//! (16 S101), which work as the Device Mapping Editor's do (`qml/rig_align.js`).
//!
//! A band is a grid of cells: a column for each depth (the control, its two gates, then its
//! boxes) and a row for each way out. A box goes on the row of the box it came from when that
//! box is still the last one on its row, else on the first free row below; so the first way out
//! of a box goes straight on and every other starts a row of its own, and the connections of a
//! tree never cross. A box with a saved place keeps it and takes the cells it covers, so no box
//! is laid over it; so does a start's gate moved off its column (D-16-MOVE-ANY).
//!
//! A band's rows are as tall as its tallest box plus the gap between rows (`row_step`): a box
//! that shows more value lines (16 S324) moves the rows below it down. Every box sits at the top
//! of its row, so its way in and a control's way out stay at `BOX.h / 2` from its top.

use std::collections::{HashMap, HashSet};

use super::lanes::{control_text_of, ShownLane};
use super::order::{Band, Plan};
use super::{
    gate_home, Align, Distribute, Laid, LaneBox, LayoutInput, Member, Size, BOX, CHIP_HOME, COLUMN,
    GATES, LANE_FOOT, LANE_GAP, LANE_HEAD, LEFT, ROW,
};
use crate::flow::{self, BoxId, Gate, Place};

/// A saved place is kept within this many chart units of the origin, so a damaged file's
/// number can't overflow the sums below.
const FAR: i32 = 1_000_000;

/// The chart of `lanes`, and every drawn box and start in the order it was placed.
pub(super) fn place(input: &LayoutInput, lanes: &[ShownLane], plan: &Plan) -> (Laid, Vec<BoxId>) {
    let mut sheet = Sheet {
        laid: Laid::default(),
        order: Vec::new(),
    };
    let mut top: i32 = 0;
    for (index, (lane, lane_plan)) in lanes.iter().zip(&plan.lanes).enumerate() {
        let inherited_top = (!lane.inherited.is_empty()).then_some(top.saturating_add(LANE_HEAD));
        let first = top
            .saturating_add(LANE_HEAD)
            .saturating_add(if inherited_top.is_some() { ROW } else { 0 });
        let mut y = first;
        for band in &lane_plan.bands {
            let height = sheet.band(input, plan, band, index, y);
            y = y.saturating_add(height);
        }
        let rest_top = y;
        let height = sheet.band(input, plan, &lane_plan.rest, index, y);
        y = y.saturating_add(height);
        // The lane's free control boxes (16 S63), each at its place from the lane's top; the
        // lane reaches below the lowest.
        let mut lowest = y;
        for (id, saved) in free_in(input, &lane.mode) {
            let drawn = Place {
                x: saved.x,
                y: top.saturating_add(saved.y),
            };
            lowest = lowest.max(drawn.y.saturating_add(ROW));
            sheet.laid.free.insert(id, drawn);
        }
        let y = lowest;
        let height = (y - top).max(first - top + ROW).saturating_add(LANE_FOOT);
        let inherited_place = inherited_top.map(|row| {
            let saved = input
                .placed
                .get(&flow::chip_id(&lane.mode))
                .map_or(CHIP_HOME, |place| near(*place));
            Place {
                x: saved.x,
                y: row.saturating_add(saved.y),
            }
        });
        sheet.laid.lanes.push(LaneBox {
            mode: lane.mode.clone(),
            top,
            height,
            bindings_total: u32::try_from(lane.starts.len()).unwrap_or(u32::MAX),
            inherited: lane.inherited.clone(),
            inherited_top,
            inherited_place,
            rest_top,
        });
        top = top.saturating_add(height).saturating_add(LANE_GAP);
    }
    (sheet.laid, sheet.order)
}

/// The chart being drawn.
struct Sheet {
    laid: Laid,
    order: Vec<BoxId>,
}

impl Sheet {
    /// Places one band's boxes from `band_top` down; answers the band's height.
    fn band(
        &mut self,
        input: &LayoutInput,
        plan: &Plan,
        band: &Band,
        lane: usize,
        band_top: i32,
    ) -> i32 {
        let saved_of = |id: &str| input.placed.get(id).map(|place| near(*place));
        let step = row_step(input, band);
        let mut cells: HashSet<(i32, i32)> = HashSet::new();
        let mut bottom = 0;
        for visit in &band.visits {
            if let Some(saved) = saved_of(visit.id.as_str()) {
                let cover = Cover {
                    width: span(visit.is_start),
                    height: height_of(input, &visit.id),
                    step,
                };
                take(&mut cells, saved, cover);
                bottom = bottom.max(saved.y + step);
                if visit.is_start {
                    for gate in moved_gates(input, &visit.id, saved) {
                        take(&mut cells, gate, gate_cover(step));
                        bottom = bottom.max(gate.y + step);
                    }
                }
            }
        }
        // Each member's row and last column; the last column used on each row.
        let mut at: HashMap<&str, (i32, i32)> = HashMap::new();
        let mut row_end: HashMap<i32, i32> = HashMap::new();
        let mut next_row = 0;
        for visit in &band.visits {
            let width = span(visit.is_start);
            let (row, col, drawn) = match saved_of(visit.id.as_str()) {
                Some(saved) => (
                    (saved.y + step / 2).div_euclid(step),
                    (saved.x - LEFT + COLUMN / 2).div_euclid(COLUMN),
                    Place {
                        x: saved.x,
                        y: band_top.saturating_add(saved.y),
                    },
                ),
                None => {
                    let col = if visit.is_start {
                        0
                    } else {
                        GATES + plan.depth.get(&visit.id).copied().unwrap_or(1)
                    };
                    let straight_on = visit
                        .parent
                        .as_deref()
                        .and_then(|parent| at.get(parent))
                        .copied()
                        .filter(|&(row, end)| {
                            row_end.get(&row) == Some(&end) && free(&cells, row, col, width)
                        })
                        .map(|(row, _)| row);
                    let row =
                        straight_on.unwrap_or_else(|| first_free(&cells, next_row, col, width));
                    for taken in col..col + width {
                        cells.insert((row, taken));
                    }
                    next_row = next_row.max(row + 1);
                    let at = Place {
                        x: LEFT + col * COLUMN,
                        y: row.saturating_mul(step),
                    };
                    if visit.is_start {
                        // A moved gate of a start laid out here keeps the boxes off it too.
                        for gate in moved_gates(input, &visit.id, at) {
                            take(&mut cells, gate, gate_cover(step));
                            bottom = bottom.max(gate.y + step);
                        }
                    }
                    let drawn = Place {
                        x: at.x,
                        y: band_top.saturating_add(at.y),
                    };
                    (row, col, drawn)
                }
            };
            let end = col + width - 1;
            let last = row_end.entry(row).or_insert(end);
            *last = (*last).max(end);
            at.insert(&visit.id, (row, end));
            self.put(
                input,
                &visit.id,
                visit.is_start,
                drawn,
                lane,
                band,
                band_top,
            );
        }
        next_row.saturating_mul(step).max(bottom)
    }

    #[allow(clippy::too_many_arguments)]
    fn put(
        &mut self,
        input: &LayoutInput,
        id: &str,
        is_start: bool,
        drawn: Place,
        lane: usize,
        band: &Band,
        band_top: i32,
    ) {
        self.laid.places.insert(id.to_owned(), drawn);
        self.laid.members.insert(
            id.to_owned(),
            Member {
                lane,
                binding: band.start.clone(),
                band_top,
            },
        );
        if is_start {
            let gate = |gate: Gate| {
                let saved = gate_saved(input, id, gate);
                Place {
                    x: drawn.x.saturating_add(saved.x),
                    y: drawn.y.saturating_add(saved.y),
                }
            };
            self.laid
                .gates
                .insert(id.to_owned(), (gate(Gate::Mode), gate(Gate::Claim)));
        }
        self.order.push(id.to_owned());
    }
}

/// A band's row step: its tallest box (a box `heights` doesn't name is `BOX.h`) plus the gap
/// between rows (`ROW - BOX.h`). A band of boxes of today's size steps by [`ROW`].
fn row_step(input: &LayoutInput, band: &Band) -> i32 {
    let tallest = band
        .visits
        .iter()
        .map(|visit| height_of(input, &visit.id))
        .max()
        .unwrap_or(BOX.h);
    tallest + (ROW - BOX.h)
}

/// A box's height on the chart: `heights`' value, at least `BOX.h` (and kept within [`FAR`]).
fn height_of(input: &LayoutInput, id: &str) -> i32 {
    input
        .heights
        .get(id)
        .copied()
        .unwrap_or(BOX.h)
        .clamp(BOX.h, FAR)
}

/// The cells a member drawn at a saved place covers: its columns (a start's gates come with it),
/// its height and the band's row step.
#[derive(Clone, Copy)]
struct Cover {
    width: i32,
    height: i32,
    step: i32,
}

/// The cells a start's moved gate covers: one column, a box's height.
fn gate_cover(step: i32) -> Cover {
    Cover {
        width: 1,
        height: BOX.h,
        step,
    }
}

/// The free control boxes of `mode` the view shows (16 S63, D-16-FREE-CONTROL), by id, with
/// their saved places from the lane's top, in id order: the views of everything and of their
/// control (or of their device) draw them; a row's hover picture doesn't.
fn free_in(input: &LayoutInput, mode: &str) -> Vec<(String, Place)> {
    let mut out: Vec<(String, Place)> = input
        .placed
        .iter()
        .filter_map(|(id, place)| match flow::item_of(id) {
            flow::Item::Free {
                device,
                input_type,
                input_id,
                mode: of,
            } if of == mode && shows_free(&input.shown, device, input_type, input_id) => {
                Some((id.clone(), near(*place)))
            }
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn shows_free(shown: &super::Shown, device: &str, input_type: &str, input_id: &str) -> bool {
    use crate::profile_model::normalize_uuid;
    match shown {
        super::Shown::Everything => true,
        super::Shown::Control {
            device: of,
            control,
        } => {
            normalize_uuid(of) == normalize_uuid(device)
                && (control.is_empty() || *control == control_text_of(input_type, input_id))
        }
        super::Shown::Binding { .. } => false,
    }
}

/// A start's gate's saved place, from the start's (D-16-MOVE-ANY): its own, else its home.
fn gate_saved(input: &LayoutInput, start: &str, gate: Gate) -> Place {
    input
        .placed
        .get(&flow::gate_id(start, gate))
        .map_or_else(|| gate_home(gate), |place| near(*place))
}

/// The places, in the band, of a start's gates that have a saved place (one moved off its
/// column: a gate at home has none), for a start at `start_at` in the band.
fn moved_gates(input: &LayoutInput, start: &str, start_at: Place) -> Vec<Place> {
    Gate::ALL
        .into_iter()
        .filter(|gate| input.placed.contains_key(&flow::gate_id(start, *gate)))
        .map(|gate| gate_saved(input, start, gate))
        .map(|saved| Place {
            x: start_at.x.saturating_add(saved.x),
            y: start_at.y.saturating_add(saved.y),
        })
        .collect()
}

/// The columns a member covers: a start's gates come with it.
fn span(is_start: bool) -> i32 {
    if is_start {
        1 + GATES
    } else {
        1
    }
}

fn near(place: Place) -> Place {
    Place {
        x: place.x.clamp(-FAR, FAR),
        y: place.y.clamp(-FAR, FAR),
    }
}

/// Marks the cells a member drawn at the saved place `saved` covers.
fn take(cells: &mut HashSet<(i32, i32)>, saved: Place, cover: Cover) {
    let left = (saved.x - LEFT).div_euclid(COLUMN);
    let right = (saved.x - LEFT + (cover.width - 1) * COLUMN + BOX.w - 1).div_euclid(COLUMN);
    let top = saved.y.div_euclid(cover.step);
    let bottom = (saved.y + cover.height - 1).div_euclid(cover.step);
    for row in top..=bottom {
        for col in left..=right {
            cells.insert((row, col));
        }
    }
}

fn free(cells: &HashSet<(i32, i32)>, row: i32, col: i32, width: i32) -> bool {
    (col..col + width).all(|taken| !cells.contains(&(row, taken)))
}

/// The first row from `from` down whose cells `col`.. are free.
fn first_free(cells: &HashSet<(i32, i32)>, from: i32, col: i32, width: i32) -> i32 {
    let mut row = from;
    while !free(cells, row, col, width) {
        row += 1;
    }
    row
}

/// Arrange › Align (16 S101): every box to the left, right, top or bottom edge of the
/// selection's bounds, or to their middle across (`Center`) or down (`Middle`). Fewer than two
/// boxes stay as they are. The places come back in the order given.
pub fn align(places: &[(BoxId, Place, Size)], how: Align) -> Vec<(BoxId, Place)> {
    if places.len() < 2 {
        return places
            .iter()
            .map(|(id, place, _)| (id.clone(), *place))
            .collect();
    }
    let x0 = places.iter().map(|(_, p, _)| p.x).min().unwrap_or(0);
    let y0 = places.iter().map(|(_, p, _)| p.y).min().unwrap_or(0);
    let x1 = places
        .iter()
        .map(|(_, p, s)| p.x.saturating_add(s.w))
        .max()
        .unwrap_or(0);
    let y1 = places
        .iter()
        .map(|(_, p, s)| p.y.saturating_add(s.h))
        .max()
        .unwrap_or(0);
    places
        .iter()
        .map(|(id, place, size)| {
            let mut moved = *place;
            match how {
                Align::Left => moved.x = x0,
                Align::Right => moved.x = x1.saturating_sub(size.w),
                Align::Center => moved.x = middle(x0, x1, size.w),
                Align::Top => moved.y = y0,
                Align::Bottom => moved.y = y1.saturating_sub(size.h),
                Align::Middle => moved.y = middle(y0, y1, size.h),
            }
            (id.clone(), moved)
        })
        .collect()
}

/// Where a box of `length` starts when its middle is the middle of `low`..`high`.
fn middle(low: i32, high: i32, length: i32) -> i32 {
    let at = (i64::from(low) + i64::from(high) - i64::from(length)).div_euclid(2);
    i32::try_from(at).unwrap_or(if at < 0 { i32::MIN } else { i32::MAX })
}

/// Arrange › Distribute (16 S101): equal gaps between three or more boxes, across or down; the
/// first and the last (by their middles) stay where they are. Fewer than three stay as they
/// are. The places come back in the order given.
pub fn distribute(places: &[(BoxId, Place, Size)], how: Distribute) -> Vec<(BoxId, Place)> {
    let mut moved: Vec<(BoxId, Place)> = places
        .iter()
        .map(|(id, place, _)| (id.clone(), *place))
        .collect();
    let count = places.len();
    if count < 3 {
        return moved;
    }
    let across = how == Distribute::Horizontal;
    let lead = |place: &Place| i64::from(if across { place.x } else { place.y });
    let length = |size: &Size| i64::from(if across { size.w } else { size.h });
    let mut by_middle: Vec<usize> = (0..count).collect();
    by_middle.sort_by_key(|&i| 2 * lead(&places[i].1) + length(&places[i].2));
    let first = by_middle[0];
    let last = by_middle[count - 1];
    let start = lead(&places[first].1);
    let end = lead(&places[last].1) + length(&places[last].2);
    let total: i64 = places.iter().map(|(_, _, size)| length(size)).sum();
    let spare = end - start - total;
    let gaps = i64::try_from(count - 1).unwrap_or(1);
    let mut before = 0i64;
    for (k, &i) in by_middle.iter().enumerate() {
        if k > 0 && k + 1 < count {
            let k = i64::try_from(k).unwrap_or(0);
            let at = start + before + (spare * k).div_euclid(gaps);
            let at = i32::try_from(at).unwrap_or(if at < 0 { i32::MIN } else { i32::MAX });
            if across {
                moved[i].1.x = at;
            } else {
                moved[i].1.y = at;
            }
        }
        before += length(&places[i].2);
    }
    moved
}
