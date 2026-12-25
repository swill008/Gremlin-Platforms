// SPDX-License-Identifier: GPL-3.0-only

//! What a resize moves and sizes together (the user, 2026-12-25: LG8 answers 56 a-59 a, LG10
//! answers 60 a and 61 a, LG7).
//!
//! Options › Auto-Adjust Items While Resizing (on by default): an item made bigger moves only
//! what it would then overlap, in the direction its side was dragged, as a chain (a moved item
//! moves what it in turn would overlap); making an item smaller moves nothing back (Tidy closes
//! gaps). What already overlapped it before the drag stays where it is. A moved item is left a
//! clear gap: a column's gap across ([`ACROSS`]), a row's gap down ([`DOWN`]), and across beside
//! a central box the room its trunk needs (`3 * TRUNK_GAP`; `2 * TRUNK_GAP` between two central
//! boxes, the concept's spacing), so a resized central box keeps clear of the control and action
//! columns and its trunks are laid again each draw (LG7). Across, a central box reaches over its
//! trunks' whole height ([`trunk_bands`]): its paths' control boxes in that band move with the
//! column instead of being crossed. A gate goes down or up with its control box when that is
//! pushed (a row keeps its gates); across it stays where it is unless something pushes it (its
//! saved place, kept from the control box's, is worked out again), as only what is overlapped
//! moves: a control column pushed left never takes its Claim gates into a central box.
//!
//! Resizing one selected item resizes the selected items of its kind ([`SizeKind`]) to the same
//! new size; [`make_room`] makes room for all of them at once. Same input, same output: nothing
//! here reads a hash map's order.

use std::collections::{HashMap, VecDeque};

use super::central::{GateKind, TRUNK_GAP};
use super::{Laid, Size, BOX, COLUMN, UNDER_ROW};
use crate::flow::{self, Item, Place};

/// Across: a column's gap (from a box's right edge to the next column's box).
pub const ACROSS: i32 = COLUMN - BOX.w;
/// Down: a row's gap.
pub const DOWN: i32 = UNDER_ROW;

/// The kinds a resize of several selected items keeps together (LG10 60 a: "control boxes with
/// control boxes, action boxes with action boxes, central boxes with central boxes"); a gate
/// goes with gates. A mode's inherited chip has no size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeKind {
    /// A start or a free control box.
    Control,
    Action,
    Gate,
    Central,
}

/// The kind of drawn item `id` in `laid`; None for a chip or an item the chart doesn't draw.
pub fn size_kind(laid: &Laid, id: &str) -> Option<SizeKind> {
    match flow::item_of(id) {
        Item::Box(id) => laid.members.get(id).map(|member| {
            if member.binding.as_deref() == Some(id) {
                SizeKind::Control
            } else {
                SizeKind::Action
            }
        }),
        Item::Free { .. } => laid.free.contains_key(id).then_some(SizeKind::Control),
        Item::Gate { .. } => laid.drawn_place(id).map(|_| SizeKind::Gate),
        Item::Central { .. } => laid.drawn_place(id).map(|_| SizeKind::Central),
        Item::Chip { .. } => None,
    }
}

/// Each Mode and Claim central box's reach up and down across its trunks (`central/<id>` → its
/// top and bottom): its own height and its paths' control boxes', the far ends its left trunk
/// gathers.
pub fn trunk_bands(laid: &Laid) -> HashMap<String, (i32, i32)> {
    let mut bands = HashMap::new();
    for gate in laid.central.iter().filter(|g| g.kind != GateKind::Pause) {
        let mut top = gate.place.y;
        let mut bottom = gate.place.y.saturating_add(gate.size.h);
        for row in &gate.rows {
            if let Some(at) = laid.places.get(&row.start) {
                top = top.min(at.y);
                bottom = bottom.max(at.y.saturating_add(laid.size_of(&row.start).h));
            }
        }
        bands.insert(flow::central_id(&gate.id), (top, bottom));
    }
    bands
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Across,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn of(at: Place, size: Size) -> Self {
        Self {
            x: at.x,
            y: at.y,
            w: size.w,
            h: size.h,
        }
    }

    fn lo(&self, axis: Axis) -> i32 {
        match axis {
            Axis::Across => self.x,
            Axis::Down => self.y,
        }
    }

    fn hi(&self, axis: Axis) -> i32 {
        match axis {
            Axis::Across => self.x.saturating_add(self.w),
            Axis::Down => self.y.saturating_add(self.h),
        }
    }

    /// Twice its middle along `axis` (no rounding).
    fn middle2(&self, axis: Axis) -> i64 {
        i64::from(self.lo(axis)) + i64::from(self.hi(axis))
    }

    fn moved(&self, by: (i32, i32)) -> Self {
        Self {
            x: self.x.saturating_add(by.0),
            y: self.y.saturating_add(by.1),
            ..*self
        }
    }
}

/// One drawn item while room is made.
struct Piece {
    /// As drawn before the resize.
    before: Rect,
    /// After the resize (a resized item's new place and size), before anything moves.
    rect: Rect,
    central: bool,
    band: Option<(i32, i32)>,
    /// A gate's control box: the gate moves with it.
    leader: Option<usize>,
    /// The sides a resize grew: +1 right or down, -1 left or up, 0 none.
    grew: (i32, i32),
}

struct Room<'a> {
    pieces: &'a [Piece],
    /// How far each piece moves from its `rect`.
    shift: Vec<(i32, i32)>,
}

impl Room<'_> {
    fn now(&self, i: usize) -> Rect {
        self.pieces[i].rect.moved(self.shift[i])
    }

    /// How far piece `i`'s place moved in all: by its resize and by the room made.
    fn moved_by(&self, i: usize) -> (i32, i32) {
        let piece = &self.pieces[i];
        (
            piece
                .rect
                .x
                .saturating_sub(piece.before.x)
                .saturating_add(self.shift[i].0),
            piece
                .rect
                .y
                .saturating_sub(piece.before.y)
                .saturating_add(self.shift[i].1),
        )
    }

    /// The directions piece `i` pushes in: the sides it grew and the way it was moved.
    fn pushes(&self, i: usize) -> Vec<(Axis, i32)> {
        let grew = self.pieces[i].grew;
        let shift = self.shift[i];
        let mut out = Vec::new();
        for (axis, sign) in [
            (Axis::Across, grew.0),
            (Axis::Down, grew.1),
            (Axis::Across, shift.0.signum()),
            (Axis::Down, shift.1.signum()),
        ] {
            if sign != 0 && !out.contains(&(axis, sign)) {
                out.push((axis, sign));
            }
        }
        out
    }
}

/// The room made for items resized together (`grown`: each one's id and new drawn place and
/// size, the dragged one first, which never moves) among the chart's drawn items (`items`: each
/// one's id and drawn place and size before the resize, `Chart::items`), with `bands` the
/// central boxes' reach across ([`trunk_bands`]). Answers each item that moves with its new drawn
/// place, in `items`' order: another resized item at its new place moved further, a gate when
/// it does not move as its control box does (its saved place is from the control box's). Nothing
/// when only sides shrank, or the dragged item is not among `items`.
pub fn make_room(
    items: &[(String, Place, Size)],
    bands: &HashMap<String, (i32, i32)>,
    grown: &[(String, Place, Size)],
) -> Vec<(String, Place)> {
    let index: HashMap<&str, usize> = items
        .iter()
        .enumerate()
        .map(|(i, (id, _, _))| (id.as_str(), i))
        .collect();
    let Some(dragged) = grown
        .first()
        .and_then(|(id, _, _)| index.get(id.as_str()).copied())
    else {
        return Vec::new();
    };
    let mut pieces: Vec<Piece> = items
        .iter()
        .map(|(id, at, size)| {
            let leader = match flow::item_of(id) {
                Item::Gate { start, .. } => index.get(start).copied(),
                _ => None,
            };
            Piece {
                before: Rect::of(*at, *size),
                rect: Rect::of(*at, *size),
                central: matches!(flow::item_of(id), Item::Central { .. }),
                band: bands.get(id).copied(),
                leader,
                grew: (0, 0),
            }
        })
        .collect();
    let mut queue: VecDeque<usize> = VecDeque::new();
    for (id, at, size) in grown {
        let Some(&i) = index.get(id.as_str()) else {
            continue;
        };
        let after = Rect::of(*at, *size);
        let before = pieces[i].before;
        pieces[i].grew = (
            grew(before, after, Axis::Across),
            grew(before, after, Axis::Down),
        );
        pieces[i].rect = after;
        queue.push_back(i);
    }
    let followers: Vec<Vec<usize>> = (0..pieces.len())
        .map(|i| {
            (0..pieces.len())
                .filter(|f| pieces[*f].leader == Some(i))
                .collect()
        })
        .collect();
    let mut room = Room {
        pieces: &pieces,
        shift: vec![(0, 0); pieces.len()],
    };
    // Every push moves a piece further one way, and the ways are fixed: bounded.
    let limit = 16 * pieces.len() + 16;
    let mut pops = 0;
    while let Some(a) = queue.pop_front() {
        pops += 1;
        if pops > limit {
            break;
        }
        let pushes = room.pushes(a);
        if pushes.is_empty() {
            continue;
        }
        for b in 0..pieces.len() {
            if b == a || b == dragged {
                continue;
            }
            let Some((axis, to)) = push_of(&room, a, b, &pushes) else {
                continue;
            };
            match axis {
                Axis::Across => room.shift[b].0 = to,
                Axis::Down => room.shift[b].1 = to,
            }
            queue.push_back(b);
            carry(&mut room, &followers, b, &mut queue);
        }
    }
    items
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != dragged)
        .filter(|(i, _)| match pieces[*i].leader {
            Some(leader) => room.moved_by(*i) != room.moved_by(leader),
            None => room.shift[*i] != (0, 0),
        })
        .map(|(i, (id, _, _))| {
            let at = room.now(i);
            (id.clone(), Place { x: at.x, y: at.y })
        })
        .collect()
}

/// Which way a resize grew `before` into `after` along `axis`: +1 its far side, -1 its near side.
fn grew(before: Rect, after: Rect, axis: Axis) -> i32 {
    if after.hi(axis) > before.hi(axis) {
        1
    } else if after.lo(axis) < before.lo(axis) {
        -1
    } else {
        0
    }
}

/// Piece `b`'s new shift along one axis when piece `a`, pushing `pushes`, now stands in its way
/// and did not before: the least of the pushes that clears it. None when it is not in the way,
/// not ahead of `a` that way, or already far enough.
fn push_of(room: &Room, a: usize, b: usize, pushes: &[(Axis, i32)]) -> Option<(Axis, i32)> {
    let (pa, pb) = (&room.pieces[a], &room.pieces[b]);
    let (now_a, now_b) = (room.now(a), room.now(b));
    let mut best: Option<(Axis, i32, i64)> = None;
    for &(axis, sign) in pushes {
        let ahead = i64::from(sign) * (pb.before.middle2(axis) - pa.before.middle2(axis)) > 0;
        let clear = clear_of(pa, pb, axis);
        // What overlapped it before the drag stays where it is.
        if !ahead
            || in_way(pa, pa.before, pb, pb.before, axis, 0)
            || !in_way(pa, now_a, pb, now_b, axis, clear)
        {
            continue;
        }
        let gap = gap_of(pa, pb, axis);
        let to = if sign > 0 {
            now_a
                .hi(axis)
                .saturating_add(gap)
                .saturating_sub(pb.rect.lo(axis))
        } else {
            now_a
                .lo(axis)
                .saturating_sub(gap)
                .saturating_sub(pb.rect.hi(axis))
        };
        let was = match axis {
            Axis::Across => room.shift[b].0,
            Axis::Down => room.shift[b].1,
        };
        if (sign > 0 && to <= was) || (sign < 0 && to >= was) {
            continue;
        }
        let cost = (i64::from(to) - i64::from(was)).abs();
        if best.is_none_or(|(_, _, least)| cost < least) {
            best = Some((axis, to, cost));
        }
    }
    best.map(|(axis, to, _)| (axis, to))
}

/// `a` at `ra` stands in the way of `b` at `rb` along `axis`: they share some of the other axis
/// (across, a central box's trunk band counts as its own) and are closer than `clear` along it
/// (0: they overlap).
fn in_way(a: &Piece, ra: Rect, b: &Piece, rb: Rect, axis: Axis, clear: i32) -> bool {
    let other = match axis {
        Axis::Across => Axis::Down,
        Axis::Down => Axis::Across,
    };
    let reach = |piece: &Piece, r: Rect| {
        let (lo, hi) = (r.lo(other), r.hi(other));
        match (axis, piece.band) {
            (Axis::Across, Some((top, bottom))) => (lo.min(top), hi.max(bottom)),
            _ => (lo, hi),
        }
    };
    let ((a_lo, a_hi), (b_lo, b_hi)) = (reach(a, ra), reach(b, rb));
    if a_lo >= b_hi || b_lo >= a_hi {
        return false;
    }
    let apart = rb
        .lo(axis)
        .saturating_sub(ra.hi(axis))
        .max(ra.lo(axis).saturating_sub(rb.hi(axis)));
    apart < clear
}

/// How close two items may stand before one is in the other's way: across beside a central box,
/// its trunk's room; else they may touch.
fn clear_of(a: &Piece, b: &Piece, axis: Axis) -> i32 {
    match axis {
        Axis::Across if a.central || b.central => trunk_room(a, b),
        _ => 0,
    }
}

/// The gap a moved item is left.
fn gap_of(a: &Piece, b: &Piece, axis: Axis) -> i32 {
    match axis {
        Axis::Across if a.central || b.central => trunk_room(a, b),
        Axis::Across => ACROSS,
        Axis::Down => DOWN,
    }
}

/// Beside a central box: `TRUNK_GAP` to its trunk and twice that to the box (the gates contract
/// 2.4); between two central boxes the concept's `2 * TRUNK_GAP`.
fn trunk_room(a: &Piece, b: &Piece) -> i32 {
    if a.central && b.central {
        2 * TRUNK_GAP
    } else {
        3 * TRUNK_GAP
    }
}

/// Piece `i`'s gates go down or up at least as far as it was pushed that way; each one that went
/// further pushes too.
fn carry(room: &mut Room, followers: &[Vec<usize>], i: usize, queue: &mut VecDeque<usize>) {
    let dy = room.shift[i].1;
    for &f in &followers[i] {
        let was = room.shift[f];
        let next = (was.0, further(was.1, dy));
        if next != was {
            room.shift[f] = next;
            queue.push_back(f);
        }
    }
}

/// `was` taken at least as far as `want`, the way `want` goes.
fn further(was: i32, want: i32) -> i32 {
    match want.signum() {
        1 => was.max(want),
        -1 => was.min(want),
        _ => was,
    }
}

#[cfg(test)]
#[path = "tests_make_room.rs"]
mod tests;
