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
//! A block's rows are as tall as its tallest drawn item plus the gap between rows (`row_step`):
//! a box that shows more value lines (16 S324), a gate whose text wraps (L24) or a box the
//! person made taller (LG3 answer 31 a) moves the rows below it down. Every item sits at the top
//! of its row. A block's columns are each as wide as the widest drawn item laid out in it plus
//! the gap between columns (`Columns`, `COLUMN - BOX.w`): a wider box moves the columns after it
//! right, and a start's gates stand that gap after its drawn right edge ([`gate_home`]).

use std::collections::{HashMap, HashSet};

use super::lanes::{control_text_of, ShownMode};
use super::order::{Block, Plan};
use super::{
    gate_home, Align, Distribute, Laid, LayoutInput, Member, ModeGroup, Preset, Size, BOX, CHIP,
    COLUMN, FAR, GATES, LEFT, ROW, TOP, UNDER_ROW,
};
use crate::flow::grid::snap_up;
use crate::flow::{self, BoxId, Gate, Item, Place, MIN_SIZE};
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
    // The central boxes' measured heads (`central/<id>`), for `central::gather`.
    let heads = input
        .heights
        .iter()
        .filter(|(id, _)| matches!(flow::item_of(id), Item::Central { .. }))
        .map(|(id, h)| (id.clone(), (*h).clamp(1, FAR)))
        .collect();
    let mut sheet = Sheet {
        laid: Laid {
            joined: input.central.iter().map(|(p, s)| (near(*p), *s)).collect(),
            heads,
            ..Laid::default()
        },
        order: Vec::new(),
        taken: Taken::of(input, &chips),
        room: from == Start::BelowAll,
    };
    for mode in modes {
        // The mode's free control boxes (16 S63), each at its place.
        for (id, saved) in free_in(input, &mode.mode) {
            let size = size_of(input, &id);
            if size != BOX {
                sheet.laid.sizes.insert(id.clone(), size);
            }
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
    let turn_from = match from {
        Start::BelowAll => snap_up(Place { x: LEFT, y: TOP }, input.grid),
        Start::At(anchor) => anchor,
    };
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
        let turned = input.preset == Preset::TopToBottom;
        let mut chip_waits = false;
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
            chip_waits = turned;
            if let Some(c) = cursor.as_mut() {
                c.y = y.saturating_add(ROW);
            }
        }
        for block in blocks {
            let at = origin(&sheet, cursor);
            let first = sheet.order.len();
            let bottom = sheet.block(input, plan, block, index, at);
            if let (Some(bottom), Some(c)) = (bottom, cursor.as_mut()) {
                c.y = c.y.max(bottom.saturating_add(UNDER_ROW));
            }
            // Top to Bottom (63 a): a block with no place at all is turned, once the chip of its
            // mode (when none is placed) stands on top of the first.
            let fresh = !block.visits.is_empty()
                && block
                    .visits
                    .iter()
                    .all(|v| !input.placed.contains_key(&v.id));
            if turned && fresh {
                let chip = std::mem::take(&mut chip_waits).then_some(index);
                sheet.stand(input, first, chip, turn_from);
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
        let cols = Columns::of(input, plan, block);
        let row_col = |saved: Place| {
            (
                (saved.y - origin.y + step / 2).div_euclid(step),
                cols.col_at(saved.x - origin.x),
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
                    let cell = |col: i32| cells_of(origin, row, col, 1, step, &cols);
                    let (col, make_room) = self.join(input, &after, &cell, col);
                    // The boxes after it move right by its own column's step.
                    let room = size_of(input, &visit.id).w + (COLUMN - BOX.w);
                    for (id, from) in after.iter().filter(|_| make_room) {
                        let to = Place {
                            x: from.x.saturating_add(room),
                            y: from.y,
                        };
                        self.taken.drawn(item_rect(to, size_of(input, id)));
                        self.laid.room.push((id.clone(), to));
                        moved.insert(id.clone(), to);
                    }
                    let drawn = Place {
                        x: origin.x.saturating_add(cols.left(col)),
                        y: origin.y.saturating_add(row.saturating_mul(step)),
                    };
                    self.taken.add(cell(col));
                    next_row = next_row.max(row + 1);
                    let low = drawn.y.saturating_add(size_of(input, &visit.id).h);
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
                    let cells = |row: i32| cells_of(origin, row, col, width, step, &cols);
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
                        x: origin.x.saturating_add(cols.left(col)),
                        y: origin.y.saturating_add(row.saturating_mul(step)),
                    };
                    // A start reaches as low as the tallest of it and its gates.
                    let tall = if visit.is_start {
                        start_rect(input, &visit.id, drawn).h
                    } else {
                        size_of(input, &visit.id).h
                    };
                    let low = drawn.y.saturating_add(tall);
                    taken.reach(low);
                    bottom = Some(bottom.map_or(low, |b| b.max(low)));
                    if visit.is_start {
                        // A moved gate of a start laid out here keeps the boxes off it too.
                        for rect in moved_gates(input, &visit.id, drawn) {
                            taken.drawn(rect);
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

    /// Top to Bottom (63 a, 65 a): turns the block just laid out (the items from `first` in
    /// `self.order`, none of them with a place) so its control is on top, each depth goes down
    /// a row and each way out is a column of its own; the chip of mode `chip` (when it has
    /// none placed) stands over it. The block goes at `from`, or, when something covers that,
    /// the first spot to the right of what does, so blocks stand side by side.
    fn stand(&mut self, input: &LayoutInput, first: usize, chip: Option<usize>, from: Place) {
        let ids: Vec<BoxId> = self.order[first..].to_vec();
        let extent = |laid: &Laid, id: &str, at: Place| {
            if laid.gates.contains_key(id) {
                start_rect(input, id, at)
            } else {
                item_rect(at, size_of(input, id))
            }
        };
        let drawn: Vec<(BoxId, Place)> = ids
            .iter()
            .filter_map(|id| Some((id.clone(), *self.laid.places.get(id)?)))
            .collect();
        let rank = |values: &[i32], v: i32| {
            i32::try_from(values.iter().position(|x| *x == v).unwrap_or(0)).unwrap_or(0)
        };
        let sorted = |pick: &dyn Fn(&Place) -> i32| {
            let mut v: Vec<i32> = drawn.iter().map(|(_, p)| pick(p)).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        let (depths, ways) = (sorted(&|p| p.x), sorted(&|p| p.y));
        let mut widest = vec![0; ways.len()];
        let mut tallest = BOX.h;
        for (id, at) in &drawn {
            let rect = extent(&self.laid, id, *at);
            let way = usize::try_from(rank(&ways, at.y)).unwrap_or(0);
            widest[way] = widest[way].max(rect.w);
            tallest = tallest.max(rect.h);
        }
        let step = tallest + (ROW - BOX.h);
        let gap = COLUMN - BOX.w;
        let mut lefts: Vec<i32> = vec![0];
        for w in &widest {
            let last = lefts[lefts.len() - 1];
            lefts.push(last.saturating_add(*w).saturating_add(gap));
        }
        let lift = if chip.is_some() { ROW } else { 0 };
        let depth_count = i32::try_from(depths.len()).unwrap_or(1);
        let wide = lefts[lefts.len() - 1].saturating_sub(gap);
        let size = Rect {
            x: 0,
            y: 0,
            w: if chip.is_some() {
                wide.max(CHIP.w)
            } else {
                wide
            },
            h: lift.saturating_add(depth_count.saturating_mul(step)),
        };
        // What already stands on the world plane, but this block.
        let mut others: Vec<Rect> = self
            .laid
            .places
            .iter()
            .filter(|(id, _)| !ids.contains(id))
            .map(|(id, at)| extent(&self.laid, id, *at))
            .collect();
        others.extend(
            self.laid
                .free
                .iter()
                .map(|(id, at)| item_rect(*at, size_of(input, id))),
        );
        others.extend(self.laid.joined.iter().map(|(at, s)| item_rect(*at, *s)));
        for (index, group) in self.laid.modes.iter().enumerate() {
            if let (false, Some(at)) = (chip == Some(index), group.inherited_place) {
                others.push(item_rect(at, CHIP));
            }
        }
        let mut at = from;
        while let Some(hit) = others.iter().find(|r| {
            r.meets(&Rect {
                x: at.x,
                y: at.y,
                ..size
            })
        }) {
            at.x = hit.x.saturating_add(hit.w).saturating_add(gap);
        }
        if let Some(index) = chip {
            self.laid.modes[index].inherited_place = Some(at);
            self.taken.drawn(item_rect(at, CHIP));
        }
        for (id, was) in &drawn {
            let to = Place {
                x: at
                    .x
                    .saturating_add(lefts[usize::try_from(rank(&ways, was.y)).unwrap_or(0)]),
                y: at
                    .y
                    .saturating_add(lift)
                    .saturating_add(rank(&depths, was.x).saturating_mul(step)),
            };
            if let Some((mode, claim)) = self.laid.gates.get_mut(id) {
                for gate in [mode, claim] {
                    gate.x = gate.x.saturating_add(to.x - was.x);
                    gate.y = gate.y.saturating_add(to.y - was.y);
                }
            }
            self.laid.places.insert(id.clone(), to);
            let rect = extent(&self.laid, id, to);
            self.taken.drawn(rect);
        }
    }

    /// The column a box the program added to a drawn chain joins at (L16), and whether the
    /// boxes `after` it in that row move right one column to make room: `col`, the spot right
    /// after the box it comes from, when nothing or only those boxes are there; else the next
    /// free spot to the right on the same row (`cell` gives a column's cells). Never a row
    /// below everything.
    fn join(
        &self,
        input: &LayoutInput,
        after: &[(String, Place)],
        cell: &dyn Fn(i32) -> Rect,
        col: i32,
    ) -> (i32, bool) {
        let theirs: Vec<Rect> = after
            .iter()
            .map(|(id, place)| item_rect(*place, size_of(input, id)))
            .collect();
        if !self.taken.covers_except(cell(col), &theirs) {
            return (col, self.taken.covers(cell(col)));
        }
        let mut col = col;
        while self.taken.covers(cell(col)) && col < FAR_COLUMNS {
            col += 1;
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
        let mut sized = |id: &str| {
            let size = size_of(input, id);
            if size != BOX {
                self.laid.sizes.insert(id.to_owned(), size);
            }
        };
        sized(id);
        if is_start {
            for gate in Gate::ALL {
                sized(&flow::gate_id(id, gate));
            }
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

/// A block's row step: its tallest drawn item (its boxes, its start and the start's gates; one
/// [`size_of`] gives `BOX.h`) plus the gap between rows (`ROW - BOX.h`). A block of items of
/// today's size steps by [`ROW`].
fn row_step(input: &LayoutInput, block: &Block) -> i32 {
    let tallest = block
        .visits
        .iter()
        .flat_map(|visit| {
            let gates = visit
                .is_start
                .then(|| Gate::ALL.map(|gate| flow::gate_id(&visit.id, gate)))
                .into_iter()
                .flatten();
            std::iter::once(visit.id.clone()).chain(gates)
        })
        .map(|id| size_of(input, &id).h)
        .max()
        .unwrap_or(BOX.h);
    tallest + (ROW - BOX.h)
}

/// An item's drawn size on the chart (2.4 of the gates contract): its saved width, else
/// [`BOX`]'s; its saved height, else the height its lines need (`heights`), at least `BOX.h`.
/// A saved side is kept within [`MIN_SIZE`] and [`FAR`].
pub(super) fn size_of(input: &LayoutInput, id: &str) -> Size {
    let saved = input.sizes.get(id).copied().unwrap_or_default();
    let lines = || {
        input
            .heights
            .get(id)
            .copied()
            .unwrap_or(BOX.h)
            .clamp(BOX.h, FAR)
    };
    Size {
        w: super::drawn_w(saved),
        h: saved.h.map_or_else(lines, |h| h.clamp(MIN_SIZE.h, FAR)),
    }
}

/// A block's columns (16 S99): column `c` starts `lefts[c]` right of the block's origin; each is
/// as wide as the widest drawn item laid out in it (the start in the first, its Mode and Claim
/// gates in the next two, each box by its depth after them) plus the gap between columns
/// (`COLUMN - BOX.w`). Past the last one known they are [`COLUMN`] apart, and left of the
/// origin too.
struct Columns {
    lefts: Vec<i32>,
}

impl Columns {
    fn of(input: &LayoutInput, plan: &Plan, block: &Block) -> Self {
        let first = usize::try_from(1 + GATES).unwrap_or(3);
        let mut widest: Vec<i32> = vec![BOX.w; first];
        if let Some(start) = block.start.as_deref() {
            widest[0] = size_of(input, start).w;
            for (k, gate) in Gate::ALL.into_iter().enumerate() {
                widest[1 + k] = size_of(input, &flow::gate_id(start, gate)).w;
            }
        }
        for visit in block.visits.iter().filter(|v| !v.is_start) {
            let depth = plan.depth.get(&visit.id).copied().unwrap_or(1);
            let Ok(col) = usize::try_from(GATES.saturating_add(depth)) else {
                continue;
            };
            if col >= FAR_COLUMNS as usize {
                continue;
            }
            if widest.len() <= col {
                widest.resize(col + 1, BOX.w);
            }
            widest[col] = widest[col].max(size_of(input, &visit.id).w);
        }
        let mut lefts = vec![0];
        let mut x = 0i32;
        for w in widest {
            x = x.saturating_add(w).saturating_add(COLUMN - BOX.w);
            lefts.push(x);
        }
        Columns { lefts }
    }

    /// The left of column `col`, from the block's origin.
    fn left(&self, col: i32) -> i32 {
        let last = self.lefts.len() - 1;
        match usize::try_from(col) {
            Err(_) => col.saturating_mul(COLUMN),
            Ok(c) if c <= last => self.lefts[c],
            Ok(c) => {
                let past = i32::try_from(c - last).unwrap_or(FAR_COLUMNS);
                self.lefts[last].saturating_add(past.saturating_mul(COLUMN))
            }
        }
    }

    /// The column whose left is nearest `dx` right of the block's origin.
    fn col_at(&self, dx: i32) -> i32 {
        let last = self.lefts.len() - 1;
        let end = self.lefts[last];
        if dx < 0 {
            return (dx + COLUMN / 2).div_euclid(COLUMN);
        }
        if dx >= end {
            let past = (dx - end + COLUMN / 2).div_euclid(COLUMN);
            return i32::try_from(last).unwrap_or(0).saturating_add(past);
        }
        let mut best = 0usize;
        for (c, left) in self.lefts.iter().enumerate() {
            if (left - dx).abs() < (self.lefts[best] - dx).abs() {
                best = c;
            }
        }
        i32::try_from(best).unwrap_or(0)
    }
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
        let size = |id: &str| size_of(input, id);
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
                    taken.drawn(start_rect(input, id, place));
                    for rect in moved_gates(input, id, place) {
                        taken.drawn(rect);
                    }
                }
                Item::Box(id) if boxes.contains(id) => {
                    taken.drawn(item_rect(place, size(id)));
                }
                Item::Chip { mode } if chips.contains(mode) => taken.drawn(Rect {
                    x: place.x,
                    y: place.y,
                    w: CHIP.w,
                    h: CHIP.h,
                }),
                Item::Free { .. } => taken.drawn(item_rect(place, size(id))),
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
/// `origin` and step by `step` ([`row_step`]) and whose columns are `cols`.
fn cells_of(origin: Place, row: i32, col: i32, width: i32, step: i32, cols: &Columns) -> Rect {
    let left = cols.left(col);
    Rect {
        x: origin.x.saturating_add(left),
        y: origin.y.saturating_add(row.saturating_mul(step)),
        w: cols.left(col.saturating_add(width)).saturating_sub(left),
        h: step,
    }
}

/// What an item drawn at `at` at its drawn `size` covers.
pub(super) fn item_rect(at: Place, size: Size) -> Rect {
    Rect {
        x: at.x,
        y: at.y,
        w: size.w,
        h: size.h,
    }
}

/// What a start drawn at `at` covers with its gates at home: from its left edge to its Claim
/// gate's right edge, as tall as the tallest of the three.
fn start_rect(input: &LayoutInput, start: &str, at: Place) -> Rect {
    let own = size_of(input, start);
    let mode = size_of(input, &flow::gate_id(start, Gate::Mode));
    let claim = size_of(input, &flow::gate_id(start, Gate::Claim));
    let claim_x = gate_home(Gate::Claim, own.w, mode.w).x;
    Rect {
        x: at.x,
        y: at.y,
        w: claim_x.saturating_add(claim.w),
        h: own.h.max(mode.h).max(claim.h),
    }
}

/// The free control boxes of `mode` the view shows (16 S63, D-16-FREE-CONTROL), by id, with
/// their saved places, in id order: the views of everything and of their control (or of their
/// device) draw them, and the Overview while their device, control and mode are checked; a row's
/// hover picture doesn't.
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
            } if of == mode && shows_free(&input.shown, device, input_type, input_id, of) => {
                Some((id.clone(), near(*place)))
            }
            _ => None,
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Whether the view `shown` draws the free control box of this control in `mode` by the view's
/// own rule (Show Unbound Items aside: `unbound::keeps_free`).
pub(super) fn shows_free(
    shown: &super::Shown,
    device: &str,
    input_type: &str,
    input_id: &str,
    mode: &str,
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
        super::Shown::Picked(picked) => {
            super::lanes::picked_shows(picked, device, &control_text_of(input_type, input_id), mode)
        }
    }
}

/// A start's gate's saved place, from the start's (D-16-MOVE-ANY): its own, else its home after
/// the start's and the Mode gate's drawn widths.
fn gate_saved(input: &LayoutInput, start: &str, gate: Gate) -> Place {
    input.placed.get(&flow::gate_id(start, gate)).map_or_else(
        || {
            gate_home(
                gate,
                size_of(input, start).w,
                size_of(input, &flow::gate_id(start, Gate::Mode)).w,
            )
        },
        |place| near(*place),
    )
}

/// What a start's gates that have a saved place cover (one moved off its column, or one the
/// person sized: a gate at home with neither has none), for a start drawn at `start_at`.
fn moved_gates(input: &LayoutInput, start: &str, start_at: Place) -> Vec<Rect> {
    Gate::ALL
        .into_iter()
        .filter(|gate| input.placed.contains_key(&flow::gate_id(start, *gate)))
        .map(|gate| {
            let saved = gate_saved(input, start, gate);
            let at = Place {
                x: start_at.x.saturating_add(saved.x),
                y: start_at.y.saturating_add(saved.y),
            };
            item_rect(at, size_of(input, &flow::gate_id(start, gate)))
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
