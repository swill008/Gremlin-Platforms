// SPDX-License-Identifier: GPL-3.0-only

//! Where the boxes of each block go (16 S99, S100), and the Arrange menu's Align and Distribute
//! (16 S101), which work as the Device Mapping Editor's do (`qml/rig_align.js`).
//!
//! The chart is one blank world plane with no mode bands (D-16-WORLD-CANVAS, D-16-NO-BANDS). An
//! item with a saved place is drawn at it, wherever that is. Every other item is laid out in its
//! block (a binding's, or a mode's boxes that belong to none), a grid of cells from the block's
//! origin: a column for each depth (the control, its two gates, then its boxes) and a row for
//! each way out. A box goes on the row of the box it came from when that box is still the last
//! one on its row, else on the first free row below; so the first way out of a box goes straight
//! on and every other starts a row of its own, and the connections of a tree never cross. A cell
//! is free when nothing on the world plane covers it: no item with a place (a start's gate moved
//! off its column, a free control box, an inherited chip with a place and a central box the
//! person joined included; never a place kept for an item since deleted) and no item laid out
//! before it (D-16-MOVE-ANY).
//!
//! Where a block's origin is ([`Start`]): a block whose control box has a place starts at that
//! control box; every other block, in walk order, on the next free row below the lowest drawn
//! item from the left edge (the first layout, 16 S99), or from Tidy's cursor (16 S100). A mode's
//! inherited chip with no place goes the same way, first in its mode's rows.
//!
//! A block's rows are as tall as its tallest box plus the gap between rows (`row_step`): a box
//! that shows more value lines (16 S324) moves the rows below it down. Every box sits at the top
//! of its row, so its way in and a control's way out stay at `BOX.h / 2` from its top.

use std::collections::{HashMap, HashSet};

use super::lanes::{control_text_of, ShownMode};
use super::order::{Block, Plan};
use super::{
    gate_home, Align, Distribute, Laid, LayoutInput, Member, ModeGroup, Size, BOX, CHIP, COLUMN,
    GATES, LEFT, ROW, TOP, UNDER_ROW,
};
use crate::flow::grid::snap_up;
use crate::flow::{self, BoxId, Gate, Item, Place};

/// A saved place is kept within this many chart units of the origin, so a damaged file's
/// number can't overflow the sums below.
const FAR: i32 = 1_000_000;
/// How far right a box added to a drawn chain looks for a free spot on its row (L16).
const FAR_COLUMNS: i32 = 4_096;

/// Where the blocks whose control box has no place start their rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    /// The first layout (16 S99): each on the next free row below the lowest drawn item, from
    /// the left edge, so adding, connecting or deleting other items moves nothing.
    BelowAll,
    /// Tidy (16 S100): from this point down, each on the first rows from the cursor that no kept
    /// item covers, one empty row between one mode and the next (answer 17 a).
    At(Place),
}

/// The chart of `modes` (the view of everything's), and every drawn box and start in the order
/// it was placed: first the blocks whose control box has a place, from that control box; then,
/// in walk order, each mode's inherited chip with no place and its other blocks, from `from`.
pub(super) fn place(
    input: &LayoutInput,
    modes: &[ShownMode],
    plan: &Plan,
    from: Start,
) -> (Laid, Vec<BoxId>) {
    let chips: HashSet<String> = modes
        .iter()
        .filter(|mode| !mode.inherited.is_empty())
        .map(|mode| mode.mode.clone())
        .collect();
    let mut sheet = Sheet {
        laid: Laid {
            joined: input.central.iter().map(|(p, s)| (near(*p), *s)).collect(),
            ..Laid::default()
        },
        order: Vec::new(),
        taken: Taken::of(input, &chips),
        room: from == Start::BelowAll,
    };
    for mode in modes {
        // The mode's free control boxes (16 S63), each at its place.
        for (id, saved) in free_in(input, &mode.mode) {
            sheet.laid.free.insert(id, saved);
        }
        let inherited_place = (!mode.inherited.is_empty())
            .then(|| {
                input
                    .placed
                    .get(&flow::chip_id(&mode.mode))
                    .map(|p| near(*p))
            })
            .flatten();
        sheet.laid.modes.push(ModeGroup {
            mode: mode.mode.clone(),
            inherited: mode.inherited.clone(),
            inherited_place,
        });
    }
    let control_at = |block: &Block| {
        block
            .start
            .as_deref()
            .and_then(|start| input.placed.get(start))
            .map(|p| near(*p))
    };
    // Pass 1: the blocks whose control box sits, from it.
    for (index, mode_plan) in plan.modes.iter().enumerate() {
        for block in &mode_plan.blocks {
            if let Some(origin) = control_at(block) {
                sheet.block(input, plan, block, index, origin);
            }
        }
    }
    // Pass 2: the rest in walk order.
    let mut cursor = match from {
        Start::BelowAll => None,
        Start::At(anchor) => Some(anchor),
    };
    let mut gap_due = false;
    for (index, (mode, mode_plan)) in modes.iter().zip(&plan.modes).enumerate() {
        let chip_due =
            !mode.inherited.is_empty() && sheet.laid.modes[index].inherited_place.is_none();
        let blocks: Vec<&Block> = mode_plan
            .blocks
            .iter()
            .filter(|block| control_at(block).is_none())
            .chain(std::iter::once(&mode_plan.rest))
            .collect();
        let lays = chip_due
            || blocks.iter().any(|block| {
                block
                    .visits
                    .iter()
                    .any(|v| !input.placed.contains_key(&v.id))
            });
        if !lays {
            for block in blocks {
                sheet.block(input, plan, block, index, Place { x: LEFT, y: TOP });
            }
            continue;
        }
        if let (Some(at), true) = (cursor.as_mut(), gap_due) {
            at.y = at.y.saturating_add(ROW);
        }
        gap_due = true;
        // The first layout's next free row, on the grid while Snap to Grid is on (16 S99, S340).
        let origin = |sheet: &Sheet, cursor: Option<Place>| match cursor {
            Some(at) => at,
            None => snap_up(
                Place {
                    x: LEFT,
                    y: sheet.taken.next_y(),
                },
                input.grid,
            ),
        };
        if chip_due {
            let at = origin(&sheet, cursor);
            let mut y = at.y;
            let rect = |y: i32| Rect {
                x: at.x,
                y,
                w: CHIP.w,
                h: ROW,
            };
            while sheet.taken.covers(rect(y)) {
                y = y.saturating_add(ROW);
            }
            sheet.taken.add(rect(y));
            sheet.taken.reach(y.saturating_add(CHIP.h));
            sheet.laid.modes[index].inherited_place = Some(Place { x: at.x, y });
            if let Some(c) = cursor.as_mut() {
                c.y = y.saturating_add(ROW);
            }
        }
        for block in blocks {
            let at = origin(&sheet, cursor);
            if let (Some(bottom), Some(c)) =
                (sheet.block(input, plan, block, index, at), cursor.as_mut())
            {
                c.y = c.y.max(bottom.saturating_add(UNDER_ROW));
            }
        }
    }
    (sheet.laid, sheet.order)
}

/// The chart being drawn.
struct Sheet {
    laid: Laid,
    order: Vec<BoxId>,
    /// What covers the world plane and how low it reaches.
    taken: Taken,
    /// The first layout (16 S99, L16): a box added to a drawn chain joins its row
    /// ([`Sheet::join`]). Tidy lays its blocks out as today.
    room: bool,
}

impl Sheet {
    /// Places one block's boxes, its rows from `origin.y` down and its columns from `origin.x`;
    /// answers the lowest bottom of the items it laid out (None: every one had a place).
    fn block(
        &mut self,
        input: &LayoutInput,
        plan: &Plan,
        block: &Block,
        mode: usize,
        origin: Place,
    ) -> Option<i32> {
        // The boxes moved right to make room for one laid out here (L16) are drawn there.
        let mut moved: HashMap<String, Place> = HashMap::new();
        let saved_of = |moved: &HashMap<String, Place>, id: &str| {
            moved
                .get(id)
                .copied()
                .or_else(|| input.placed.get(id).map(|place| near(*place)))
        };
        let step = row_step(input, block);
        let row_col = |saved: Place| {
            (
                (saved.y - origin.y + step / 2).div_euclid(step),
                (saved.x - origin.x + COLUMN / 2).div_euclid(COLUMN),
            )
        };
        // The rows the block's drawn boxes use, for a new way out of one of them (L16).
        let placed_rows = block
            .visits
            .iter()
            .filter_map(|v| saved_of(&moved, &v.id))
            .map(|saved| row_col(saved).0 + 1)
            .max()
            .unwrap_or(0);
        // Each member's row and last column; the last column used on each row.
        let mut at: HashMap<&str, (i32, i32)> = HashMap::new();
        let mut row_end: HashMap<i32, i32> = HashMap::new();
        let mut next_row = 0;
        let mut bottom: Option<i32> = None;
        for visit in &block.visits {
            let width = span(visit.is_start);
            // A box the program added to a chain that is drawn (its parent has a place): it
            // joins the parent's row (L16).
            let joins = (self.room && !visit.is_start)
                .then_some(visit.parent.as_deref())
                .flatten()
                .filter(|parent| saved_of(&moved, parent).is_some())
                .and_then(|parent| at.get(parent).copied());
            let (row, col, drawn) = match (saved_of(&moved, visit.id.as_str()), joins) {
                (Some(saved), _) => {
                    let (row, col) = row_col(saved);
                    (row, col, saved)
                }
                (None, Some((parent_row, parent_end))) => {
                    let first_way = row_end.get(&parent_row) == Some(&parent_end);
                    let row = if first_way {
                        parent_row
                    } else {
                        next_row.max(placed_rows)
                    };
                    let col = parent_end + 1;
                    let after: Vec<(String, Place)> = if first_way {
                        block
                            .visits
                            .iter()
                            .filter(|v| !v.is_start && !at.contains_key(v.id.as_str()))
                            .filter(|v| v.id != visit.id)
                            .filter_map(|v| saved_of(&moved, &v.id).map(|p| (v.id.clone(), p)))
                            .filter(|(_, p)| {
                                let (r, c) = row_col(*p);
                                r == row && c >= col
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let (col, make_room) =
                        self.join(input, &after, cells_of(origin, row, col, 1, step), col);
                    for (id, from) in after.iter().filter(|_| make_room) {
                        let to = Place {
                            x: from.x.saturating_add(COLUMN),
                            y: from.y,
                        };
                        self.taken.drawn(box_rect(to, 1, height_of(input, id)));
                        self.laid.room.push((id.clone(), to));
                        moved.insert(id.clone(), to);
                    }
                    let drawn = Place {
                        x: origin.x.saturating_add(col.saturating_mul(COLUMN)),
                        y: origin.y.saturating_add(row.saturating_mul(step)),
                    };
                    self.taken.add(cells_of(origin, row, col, 1, step));
                    next_row = next_row.max(row + 1);
                    let low = drawn.y.saturating_add(height_of(input, &visit.id));
                    self.taken.reach(low);
                    bottom = Some(bottom.map_or(low, |b| b.max(low)));
                    (row, col, drawn)
                }
                (None, None) => {
                    let col = if visit.is_start {
                        0
                    } else {
                        GATES + plan.depth.get(&visit.id).copied().unwrap_or(1)
                    };
                    let taken = &mut self.taken;
                    let cells = |row: i32| cells_of(origin, row, col, width, step);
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
                        x: origin.x.saturating_add(col.saturating_mul(COLUMN)),
                        y: origin.y.saturating_add(row.saturating_mul(step)),
                    };
                    let low = drawn.y.saturating_add(height_of(input, &visit.id));
                    taken.reach(low);
                    bottom = Some(bottom.map_or(low, |b| b.max(low)));
                    if visit.is_start {
                        // A moved gate of a start laid out here keeps the boxes off it too.
                        for gate in moved_gates(input, &visit.id, drawn) {
                            taken.add(box_rect(gate, 1, BOX.h));
                            taken.reach(gate.y.saturating_add(BOX.h));
                        }
                    }
                    (row, col, drawn)
                }
            };
            let end = col + width - 1;
            let last = row_end.entry(row).or_insert(end);
            *last = (*last).max(end);
            at.insert(&visit.id, (row, end));
            self.put(input, &visit.id, visit.is_start, drawn, mode, block);
        }
        bottom
    }

    /// The column a box the program added to a drawn chain joins at (L16), and whether the
    /// boxes `after` it in that row move right one column to make room: `col`, the spot right
    /// after the box it comes from, when nothing or only those boxes are there; else the next
    /// free spot to the right on the same row. Never a row below everything.
    fn join(
        &self,
        input: &LayoutInput,
        after: &[(String, Place)],
        cell: Rect,
        col: i32,
    ) -> (i32, bool) {
        let theirs: Vec<Rect> = after
            .iter()
            .map(|(id, place)| box_rect(*place, 1, height_of(input, id)))
            .collect();
        if !self.taken.covers_except(cell, &theirs) {
            return (col, self.taken.covers(cell));
        }
        let mut col = col;
        let mut cell = cell;
        while self.taken.covers(cell) && col < FAR_COLUMNS {
            col += 1;
            cell.x = cell.x.saturating_add(COLUMN);
        }
        (col, false)
    }

    fn put(
        &mut self,
        input: &LayoutInput,
        id: &str,
        is_start: bool,
        drawn: Place,
        mode: usize,
        block: &Block,
    ) {
        self.laid.places.insert(id.to_owned(), drawn);
        let height = height_of(input, id);
        if height > BOX.h {
            self.laid.heights.insert(id.to_owned(), height);
        }
        self.laid.members.insert(
            id.to_owned(),
            Member {
                mode,
                binding: block.start.clone(),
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

/// A block's row step: its tallest box (a box `heights` doesn't name is `BOX.h`) plus the gap
/// between rows (`ROW - BOX.h`). A block of boxes of today's size steps by [`ROW`].
fn row_step(input: &LayoutInput, block: &Block) -> i32 {
    let tallest = block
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
#[derive(Clone, Copy, PartialEq, Eq)]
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
/// the rows of [`ROW`] they reach, so a look-up reads only the few near it; and the lowest
/// bottom of what is drawn (`bottom`).
struct Taken {
    by_row: HashMap<i32, Vec<Rect>>,
    low: Option<i32>,
}

impl Taken {
    /// The items of `input` with a place: boxes and starts (a start with its two gate columns),
    /// a start's moved gates, the inherited chips the world draws (`chips`, their modes), free
    /// control boxes and the central boxes the person joined (`input.central`). A place kept for an item the profile no longer has covers nothing:
    /// the model keeps a deleted item's first place (`ProfileModel::first_places`), so its Undo
    /// brings it back where it was.
    fn of(input: &LayoutInput, chips: &HashSet<String>) -> Self {
        let mut taken = Taken {
            by_row: HashMap::new(),
            low: None,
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
                    taken.drawn(box_rect(place, span(true), height_of(input, id)));
                    for gate in moved_gates(input, id, place) {
                        taken.drawn(box_rect(gate, 1, BOX.h));
                    }
                }
                Item::Box(id) if boxes.contains(id) => {
                    taken.drawn(box_rect(place, 1, height_of(input, id)));
                }
                Item::Chip { mode } if chips.contains(mode) => taken.drawn(Rect {
                    x: place.x,
                    y: place.y,
                    w: CHIP.w,
                    h: CHIP.h,
                }),
                Item::Free { .. } => taken.drawn(box_rect(place, 1, BOX.h)),
                // A gate with a place is taken with its start, from the start's place.
                _ => {}
            }
        }
        for (place, size) in input.central {
            let place = near(*place);
            taken.drawn(Rect {
                x: place.x,
                y: place.y,
                w: size.w.clamp(1, FAR),
                h: size.h.clamp(1, FAR),
            });
        }
        taken
    }

    /// An item drawn at `rect`: it covers it and reaches its bottom.
    fn drawn(&mut self, rect: Rect) {
        self.add(rect);
        self.reach(rect.y.saturating_add(rect.h));
    }

    /// Something drawn reaches down to `y`.
    fn reach(&mut self, y: i32) {
        self.low = Some(self.low.map_or(y, |low| low.max(y)));
    }

    /// The lowest bottom of what is drawn; None when nothing is.
    fn bottom(&self) -> Option<i32> {
        self.low
    }

    /// The top of the next free row below the lowest drawn item (`bottom` + [`UNDER_ROW`]),
    /// [`TOP`] when nothing is drawn (16 S99, `Laid::next_row`'s rule while placing).
    fn next_y(&self) -> i32 {
        self.bottom()
            .map_or(TOP, |bottom| bottom.saturating_add(UNDER_ROW))
    }

    fn add(&mut self, rect: Rect) {
        for row in rect.rows() {
            self.by_row.entry(row).or_default().push(rect);
        }
    }

    fn covers(&self, rect: Rect) -> bool {
        self.covers_except(rect, &[])
    }

    /// [`Taken::covers`], leaving out the items drawn at exactly `except`.
    fn covers_except(&self, rect: Rect, except: &[Rect]) -> bool {
        rect.rows().any(|row| {
            self.by_row
                .get(&row)
                .is_some_and(|rects| rects.iter().any(|r| r.meets(&rect) && !except.contains(r)))
        })
    }
}

/// The cells from column `col`, `width` wide, of row `row` of a block whose rows start at
/// `origin` and step by `step` ([`row_step`]).
fn cells_of(origin: Place, row: i32, col: i32, width: i32, step: i32) -> Rect {
    Rect {
        x: origin.x.saturating_add(col.saturating_mul(COLUMN)),
        y: origin.y.saturating_add(row.saturating_mul(step)),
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

pub(super) fn shows_free(
    shown: &super::Shown,
    device: &str,
    input_type: &str,
    input_id: &str,
) -> bool {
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
