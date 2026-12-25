// SPDX-License-Identifier: GPL-3.0-only

//! Where the boxes of each band go (16 S99), and the Arrange menu's Align and Distribute
//! (16 S101), which work as the Device Mapping Editor's do (`qml/rig_align.js`).
//!
//! The bands are stacked in Manage Modes' order on the one world plane (16 S69,
//! D-16-WORLD-CANVAS), each as tall as its rows when no item has a place: [`place`] with no
//! `bands` stacks them so, and with `bands` (that layout) draws every lane where `bands` has
//! it. An item with a saved place is drawn at it, wherever that is. Every other item is laid out
//! in its band, a grid of cells: a column for each depth (the control, its two gates, then its
//! boxes) and a row for each way out. A box goes on the row of the box it came from when that
//! box is still the last one on its row, else on the first free row below; so the first way out
//! of a box goes straight on and every other starts a row of its own, and the connections of a
//! tree never cross. A cell is free when nothing on the world plane covers it: no item with a
//! place (of any band, a start's gate moved off its column, a free control box and an inherited
//! chip with a place included; never a place kept for an item since deleted) and no item laid
//! out before it (D-16-MOVE-ANY).
//!
//! A band's rows are as tall as its tallest box plus the gap between rows (`row_step`): a box
//! that shows more value lines (16 S324) moves the rows below it down. Every box sits at the top
//! of its row, so its way in and a control's way out stay at `BOX.h / 2` from its top.

use std::collections::{HashMap, HashSet};

use super::lanes::{control_text_of, ShownLane};
use super::order::{Band, LanePlan, Plan};
use super::{
    gate_home, Align, Distribute, Laid, LaneBox, LayoutInput, Member, Size, BOX, CHIP, COLUMN,
    GATES, LANE_FOOT, LANE_GAP, LANE_HEAD, LEFT, ROW,
};
use crate::flow::{self, BoxId, Gate, Item, Place};

/// A saved place is kept within this many chart units of the origin, so a damaged file's
/// number can't overflow the sums below.
const FAR: i32 = 1_000_000;

/// The chart of `lanes`, and every drawn box and start in the order it was placed. `bands` is the
/// layout whose bands the lanes are drawn in (one with no places); None stacks them here, each
/// as tall as the rows its items are laid out in.
pub(super) fn place(
    input: &LayoutInput,
    lanes: &[ShownLane],
    plan: &Plan,
    bands: Option<&Laid>,
) -> (Laid, Vec<BoxId>) {
    // The modes whose inherited chip the world draws: `bands`' lanes', else these (the view of
    // everything's).
    let chips: HashSet<String> = match bands {
        Some(laid) => laid
            .lanes
            .iter()
            .filter(|lane| !lane.inherited.is_empty())
            .map(|lane| lane.mode.clone())
            .collect(),
        None => lanes
            .iter()
            .filter(|lane| !lane.inherited.is_empty())
            .map(|lane| lane.mode.clone())
            .collect(),
    };
    let mut sheet = Sheet {
        laid: Laid::default(),
        order: Vec::new(),
        taken: None,
        chips,
    };
    // A lane `bands` doesn't have (none does when it is None) goes below the ones it has.
    let mut top = bands
        .and_then(|laid| laid.lanes.iter().map(|l| l.top + l.height + LANE_GAP).max())
        .unwrap_or(0);
    for (index, (lane, lane_plan)) in lanes.iter().zip(&plan.lanes).enumerate() {
        let from = bands.and_then(|laid| {
            let at = laid.lanes.iter().find(|l| l.mode == lane.mode)?;
            Some((laid, at))
        });
        let mut lane_box = match from {
            Some((laid, at)) => {
                for band in &lane_plan.bands {
                    let band_top = band
                        .start
                        .as_deref()
                        .and_then(|start| laid.members.get(start))
                        .map_or(at.rest_top, |member| member.band_top);
                    sheet.band(input, plan, band, index, band_top);
                }
                sheet.band(input, plan, &lane_plan.rest, index, at.rest_top);
                LaneBox {
                    mode: lane.mode.clone(),
                    top: at.top,
                    height: at.height,
                    inherited: lane.inherited.clone(),
                    inherited_top: (!lane.inherited.is_empty())
                        .then(|| at.inherited_top.unwrap_or(at.top + LANE_HEAD)),
                    inherited_place: None,
                    rest_top: at.rest_top,
                }
            }
            None => {
                let stacked = sheet.stack(input, plan, lane, lane_plan, index, top);
                top = stacked.top + stacked.height + LANE_GAP;
                stacked
            }
        };
        // The lane's free control boxes (16 S63), each at its place.
        for (id, saved) in free_in(input, &lane.mode) {
            sheet.laid.free.insert(id, saved);
        }
        lane_box.inherited_place = lane_box.inherited_top.map(|row| {
            input
                .placed
                .get(&flow::chip_id(&lane.mode))
                .map_or(Place { x: LEFT, y: row }, |place| near(*place))
        });
        sheet.laid.lanes.push(lane_box);
    }
    (sheet.laid, sheet.order)
}

/// The chart being drawn.
struct Sheet {
    laid: Laid,
    order: Vec<BoxId>,
    /// What covers the world plane, made when the first item with no place is laid out.
    taken: Option<Taken>,
    /// The modes whose inherited chip the world draws.
    chips: HashSet<String>,
}

impl Sheet {
    /// One lane stacked from `top`: its title, its chip's row, its bindings' bands, then its
    /// other boxes' rows.
    fn stack(
        &mut self,
        input: &LayoutInput,
        plan: &Plan,
        lane: &ShownLane,
        lane_plan: &LanePlan,
        index: usize,
        top: i32,
    ) -> LaneBox {
        let inherited_top = (!lane.inherited.is_empty()).then_some(top.saturating_add(LANE_HEAD));
        let first = top
            .saturating_add(LANE_HEAD)
            .saturating_add(if inherited_top.is_some() { ROW } else { 0 });
        let mut y = first;
        for band in &lane_plan.bands {
            let height = self.band(input, plan, band, index, y);
            y = y.saturating_add(height);
        }
        let rest_top = y;
        let height = self.band(input, plan, &lane_plan.rest, index, y);
        y = y.saturating_add(height);
        LaneBox {
            mode: lane.mode.clone(),
            top,
            height: (y - top).max(first - top + ROW).saturating_add(LANE_FOOT),
            inherited: lane.inherited.clone(),
            inherited_top,
            inherited_place: None,
            rest_top,
        }
    }

    /// Places one band's boxes, its rows from `band_top` down; answers the height of the rows
    /// its items with no place were laid out in.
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
        // Each member's row and last column; the last column used on each row.
        let mut at: HashMap<&str, (i32, i32)> = HashMap::new();
        let mut row_end: HashMap<i32, i32> = HashMap::new();
        let mut next_row = 0;
        for visit in &band.visits {
            let width = span(visit.is_start);
            let (row, col, drawn) = match saved_of(visit.id.as_str()) {
                Some(saved) => (
                    (saved.y - band_top + step / 2).div_euclid(step),
                    (saved.x - LEFT + COLUMN / 2).div_euclid(COLUMN),
                    saved,
                ),
                None => {
                    let col = if visit.is_start {
                        0
                    } else {
                        GATES + plan.depth.get(&visit.id).copied().unwrap_or(1)
                    };
                    let chips = &self.chips;
                    let taken = self.taken.get_or_insert_with(|| Taken::of(input, chips));
                    let cells = |row: i32| cells_of(band_top, row, col, width, step);
                    let straight_on = visit
                        .parent
                        .as_deref()
                        .and_then(|parent| at.get(parent))
                        .copied()
                        .filter(|&(row, end)| {
                            row_end.get(&row) == Some(&end) && !taken.covers(cells(row))
                        })
                        .map(|(row, _)| row);
                    let row = straight_on.unwrap_or_else(|| {
                        let mut row = next_row;
                        while taken.covers(cells(row)) {
                            row += 1;
                        }
                        row
                    });
                    taken.add(cells(row));
                    next_row = next_row.max(row + 1);
                    let drawn = Place {
                        x: LEFT + col * COLUMN,
                        y: band_top.saturating_add(row.saturating_mul(step)),
                    };
                    if visit.is_start {
                        // A moved gate of a start laid out here keeps the boxes off it too.
                        for gate in moved_gates(input, &visit.id, drawn) {
                            taken.add(box_rect(gate, 1, BOX.h));
                        }
                    }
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
        next_row.saturating_mul(step)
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
pub(super) fn height_of(input: &LayoutInput, id: &str) -> i32 {
    input
        .heights
        .get(id)
        .copied()
        .unwrap_or(BOX.h)
        .clamp(BOX.h, FAR)
}

/// A rectangle on the world plane.
#[derive(Clone, Copy)]
pub(super) struct Rect {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: i32,
    pub(super) h: i32,
}

impl Rect {
    pub(super) fn meets(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// The rows of [`ROW`] from the world's top it reaches, for [`Taken`]'s look-up.
    fn rows(&self) -> std::ops::RangeInclusive<i32> {
        self.y.div_euclid(ROW)..=(self.y + self.h.max(1) - 1).div_euclid(ROW)
    }
}

/// What covers the world plane: every item with a place and every item laid out so far, kept by
/// the rows of [`ROW`] they reach, so a look-up reads only the few near it.
struct Taken {
    by_row: HashMap<i32, Vec<Rect>>,
}

impl Taken {
    /// The items of `input` with a place: boxes and starts (a start with its two gate columns),
    /// a start's moved gates, the inherited chips the world draws (`chips`, their modes) and
    /// free control boxes. A place kept for an item the profile no longer has covers nothing:
    /// the model keeps a deleted item's first place (`ProfileModel::first_places`), so its Undo
    /// brings it back where it was.
    fn of(input: &LayoutInput, chips: &HashSet<String>) -> Self {
        let mut taken = Taken {
            by_row: HashMap::new(),
        };
        let starts: HashSet<&str> = input
            .graph
            .starts()
            .iter()
            .map(|start| start.start.as_str())
            .collect();
        let boxes: HashSet<&str> = input.graph.boxes().iter().map(String::as_str).collect();
        for (id, place) in input.placed {
            let place = near(*place);
            match flow::item_of(id) {
                Item::Box(id) if starts.contains(id) => {
                    taken.add(box_rect(place, span(true), height_of(input, id)));
                    for gate in moved_gates(input, id, place) {
                        taken.add(box_rect(gate, 1, BOX.h));
                    }
                }
                Item::Box(id) if boxes.contains(id) => {
                    taken.add(box_rect(place, 1, height_of(input, id)));
                }
                Item::Chip { mode } if chips.contains(mode) => taken.add(Rect {
                    x: place.x,
                    y: place.y,
                    w: CHIP.w,
                    h: CHIP.h,
                }),
                Item::Free { .. } => taken.add(box_rect(place, 1, BOX.h)),
                // A gate with a place is taken with its start, from the start's place.
                _ => {}
            }
        }
        taken
    }

    fn add(&mut self, rect: Rect) {
        for row in rect.rows() {
            self.by_row.entry(row).or_default().push(rect);
        }
    }

    fn covers(&self, rect: Rect) -> bool {
        rect.rows().any(|row| {
            self.by_row
                .get(&row)
                .is_some_and(|rects| rects.iter().any(|r| r.meets(&rect)))
        })
    }
}

/// The cells from column `col`, `width` wide, of row `row` of a band whose rows start at
/// `band_top` and step by `step` ([`row_step`]).
fn cells_of(band_top: i32, row: i32, col: i32, width: i32, step: i32) -> Rect {
    Rect {
        x: LEFT + col * COLUMN,
        y: band_top.saturating_add(row.saturating_mul(step)),
        w: width * COLUMN,
        h: step,
    }
}

/// What an item drawn at `at` covers: a box, or a start with its gates' columns (`width` 3),
/// `height` tall ([`height_of`]; a gate and a free control box are `BOX.h`).
pub(super) fn box_rect(at: Place, width: i32, height: i32) -> Rect {
    Rect {
        x: at.x,
        y: at.y,
        w: (width - 1) * COLUMN + BOX.w,
        h: height,
    }
}

/// The free control boxes of `mode` the view shows (16 S63, D-16-FREE-CONTROL), by id, with
/// their saved places, in id order: the views of everything and of their control (or of their
/// device) draw them; a row's hover picture doesn't.
fn free_in(input: &LayoutInput, mode: &str) -> Vec<(String, Place)> {
    let mut out: Vec<(String, Place)> = input
        .placed
        .iter()
        .filter_map(|(id, place)| match flow::item_of(id) {
            Item::Free {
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

/// The drawn places of a start's gates that have a saved place (one moved off its column: a
/// gate at home has none), for a start drawn at `start_at`.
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
pub(super) fn span(is_start: bool) -> i32 {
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
