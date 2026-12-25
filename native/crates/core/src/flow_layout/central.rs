// SPDX-License-Identifier: GPL-3.0-only

//! The gates drawn once for several paths of a mode (16 S70-S72, S75, S99), and the Pause
//! column while paused. A path is one drawn binding's start (its control box) in its mode,
//! wherever it is drawn (D-16-NO-BANDS: a mode's gate drawn once joins every drawn path of that
//! mode, LEAD ADDENDUM 3 answer 4 a).
//!
//! Gates stay one per path, as in Stage 1, until the person joins one (the user, 2026-12-24:
//! "make a central box only when I choose it"; [`super::joined`]); nothing combines on its own.
//!
//! - A joined Mode gate is drawn once for its mode's paths, a joined Claim gate once for the
//!   mode's paths of its device that have a Claim gate; each only while two or more such paths
//!   are drawn, else every path keeps its own gate ([`Laid::gates`]). A path that ends only at
//!   an Xbox pad has no Claim gate (16 S71) and no point on one: its place there stays empty.
//! - While paused, every mode gets a third gate column: a Claim gate drawn once gets a Pause
//!   gate drawn once right after it for the same paths (the user, 2026-12-24: "yes, add the
//!   Pause central box after the Claim box"); every other path gets an ordinary Pause gate after
//!   its own Claim gate ([`Laid::pause_gates`]), and every action box is drawn one column
//!   further right. That is a drawn offset ([`Laid::shift_x`]): nothing saved moves.
//!
//! A path's number is its place among its mode's drawn paths by its control box's drawn y, 1 at
//! the top (the profile's order for equal heights), the same on every gate of the mode.
//!
//! The central concept (LG3 answer 29 a; the gates contract 2.4; picture G1): a central box is
//! compact, a box's width wide (or the person's, LG3 answer 31 a) and `head + POINT_GAP * n +
//! FOOT` tall, one place per path (a Claim box beside a Mode box keeps the Mode box's numbering,
//! so a path that skips it keeps its empty place and the lines between them stay parallel); a
//! box the person made taller spreads its points evenly below its head. One with no saved place
//! (Make a Central Box asks [`arrange_join`] for it) stands between the control column and the
//! action column: a trunk [`TRUNK_GAP`] after the paths' rightmost control box (or own Mode
//! gate, for a Claim box with no Mode box), the box `2 * TRUNK_GAP` after that trunk, a Claim
//! box `2 * TRUNK_GAP` after the Mode box at the Mode box's points' heights, and the right trunk
//! `2 * TRUNK_GAP` after the last central box, the paths' boxes at least `TRUNK_GAP` after it
//! ([`arrange_join`] moves what stands in the way). The first central box is centred on its
//! paths' span (first to last control out point), never above [`TOP`]. A saved one goes
//! anywhere. Several Claim boxes of one column placed by the rules (and the paths' own gates
//! there) are placed in the order of their first path, each kept `CLEAR` below the one above.
//! Each box's trunks ([`CentralGate::trunk_left`], [`CentralGate::trunk_right`]) are worked out
//! each draw from the current places.
//!
//! The numbers and places are drawn, never saved (16 S72); only the person's choice and the
//! box's place and size are ([`super::joined`]). Same input, same output: nothing here reads the
//! order of a hash map.

use std::collections::{HashMap, HashSet};

use super::joined::Joined;
use super::{drawn_w, Laid, Size, BOX, COLUMN, FAR, TOP};
use crate::flow::{self, BoxId, FlowGraph, Gate, Item, Place, MIN_SIZE};
use crate::profile_model::normalize_uuid;

/// Which gate (16 S70, S71, S75). The order is the drawing order left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GateKind {
    Mode,
    Claim,
    Pause,
}

/// What the places need to know of one drawn path, in its mode's drawing order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateRow {
    pub start: BoxId,
    /// The device as `normalize_uuid` writes it: Claim gates are per device (answer 5).
    pub device: String,
    /// The path has a Claim gate (16 S71: none when it ends only at an Xbox pad).
    pub claim: bool,
}

/// A gate drawn once for several paths of one mode: never saved (16 S72).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralGate {
    /// The joined gate's id ([`Joined::id`]); a Pause gate drawn once has its Claim gate's.
    pub id: String,
    pub kind: GateKind,
    /// The mode whose paths it joins: an index into `Laid::modes`.
    pub mode: usize,
    /// The device of a Claim or Pause gate; None for Mode.
    pub device: Option<String>,
    pub place: Place,
    pub size: Size,
    /// Its paths, top to bottom.
    pub rows: Vec<CentralRow>,
    /// The world x of the trunk where its paths' leaders gather before its left edge (G1): the
    /// rule's x ([`TRUNK_GAP`] after the far ends), kept between the far ends and the box. None
    /// when there is no room, when every far end is level with its point, or beside the Mode
    /// box (straight parallel lines): the leaders draw their own elbows.
    pub trunk_left: Option<i32>,
    /// The same after its right edge (`2 * TRUNK_GAP` after it), towards the paths' boxes (or
    /// their own Claim gates); None on a Mode box that a Claim box drawn once stands beside,
    /// and on a Claim box while its Pause box drawn once stands beside it.
    pub trunk_right: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralRow {
    pub start: BoxId,
    /// The path's place among the mode's drawn paths, 1 at the top (2.2); drawn only.
    pub number: u32,
    /// Its point on the gate's left edge (in) and right edge (out), drawn places.
    pub left: Place,
    pub right: Place,
}

/// From one point of a gate drawn once to the next, on a box of its compact height.
pub const POINT_GAP: i32 = 20;
/// A gate's top three lines: its title, its state and its count, when the chart has not
/// measured them (`central/<id>` in `LayoutInput::heights`).
pub const HEAD: i32 = 64;
/// Below a gate's last point's place.
pub const FOOT: i32 = 8;
/// From a control box (or the paths' boxes) to the trunk beside a central box; the trunk is
/// twice this from the central box (the gates contract 2.4).
pub const TRUNK_GAP: i32 = 40;
/// Two gates of one column are kept at least this far apart.
const CLEAR: i32 = 8;

/// 2.1-2.3 and 2.9: the gates drawn once of a laid-out chart, from its drawn paths (`rows`, in
/// each mode's drawing order) and the gates the person joined (`joined`, the profile's
/// [`super::joined::joined_of`]), and while `paused` the Pause column: every action box's drawn
/// place in `laid.places` moves one column right (recorded in `laid.shift_x`, so
/// `Laid::saved_place` takes it off) and the Pause gate place of each path not in a Claim gate
/// drawn once goes in `laid.pause_gates`. A path's own gate that would overlap a gate drawn once
/// above it in its column moves down in `laid.gates` (2.3). Writes `laid.central`. Same input,
/// same output.
///
/// The paths are numbered in each mode by their control box's drawn y (the drawing order),
/// `rows`' order kept for equal heights; a row whose start the chart doesn't draw is left out. A
/// joined gate names its mode; one whose mode the chart doesn't have is drawn as nothing. Made for a
/// chart fresh from `lay_out`; a second call on its answer gives the same answer again.
pub fn gather(laid: &mut Laid, rows: &[GateRow], joined: &[Joined], paused: bool) {
    laid.central.clear();
    laid.pause_gates.clear();
    for (id, dx) in std::mem::take(&mut laid.shift_x) {
        if let Some(place) = laid.places.get_mut(&id) {
            place.x = place.x.saturating_sub(dx);
        }
    }
    if paused {
        // A start has gates; every other drawn member is an action box.
        for (id, place) in &mut laid.places {
            if !laid.gates.contains_key(id) {
                place.x = place.x.saturating_add(COLUMN);
                laid.shift_x.insert(id.clone(), COLUMN);
            }
        }
    }
    let firsts = first_boxes(laid);
    let mode_count = laid.modes.len();
    let mut modes: Vec<Vec<Path>> = (0..mode_count).map(|_| Vec::new()).collect();
    for row in rows {
        let (Some(member), Some(control)) =
            (laid.members.get(&row.start), laid.places.get(&row.start))
        else {
            continue;
        };
        let Some((own_mode, own_claim)) = laid.gates.get(&row.start).copied() else {
            continue;
        };
        let gate_size = |gate: Gate| laid.size_of(&flow::gate_id(&row.start, gate));
        if let Some(paths) = modes.get_mut(member.mode) {
            paths.push(Path {
                start: row.start.clone(),
                device: normalize_uuid(&row.device),
                claim: row.claim,
                number: 0,
                control: *control,
                size: laid.size_of(&row.start),
                own: [
                    (own_mode, gate_size(Gate::Mode)),
                    (own_claim, gate_size(Gate::Claim)),
                ],
                first_box: firsts.get(&row.start).copied(),
            });
        }
    }
    for (index, mut paths) in modes.into_iter().enumerate() {
        // A stable sort: two paths at one height keep `rows`' order.
        paths.sort_by_key(|path| path.control.y);
        for (path, number) in paths.iter_mut().zip(1u32..) {
            path.number = number;
        }
        let mode = laid.modes[index].mode.clone();
        let chosen: Vec<&Joined> = joined.iter().filter(|j| j.mode == mode).collect();
        lay_mode(laid, index, &paths, &chosen, paused);
    }
}

/// The drawn place of each binding's leftmost box (its block's members but the start), by
/// start: where the path's leaders after its gates go first.
fn first_boxes(laid: &Laid) -> HashMap<BoxId, Place> {
    let mut firsts: HashMap<BoxId, Place> = HashMap::new();
    for (id, member) in &laid.members {
        let (Some(start), Some(at)) = (member.binding.as_deref(), laid.places.get(id)) else {
            continue;
        };
        if start == id {
            continue;
        }
        let first = firsts.entry(start.to_owned()).or_insert(*at);
        if (at.x, at.y) < (first.x, first.y) {
            *first = *at;
        }
    }
    firsts
}

/// One drawn path of a mode.
struct Path {
    start: BoxId,
    device: String,
    claim: bool,
    number: u32,
    /// Its control box's drawn place and size.
    control: Place,
    size: Size,
    /// Its own Mode and Claim gates' drawn places and sizes ([`Laid::gates`]).
    own: [(Place, Size); 2],
    /// Its block's leftmost box's drawn place.
    first_box: Option<Place>,
}

impl Path {
    /// Its control box's out point's y (today's spot: half a box down).
    fn out_y(&self) -> i32 {
        self.control.y.saturating_add(BOX.h / 2)
    }

    /// Its own Mode gate's right edge and out point: a Claim box's far end with no Mode box.
    fn own_mode_end(&self) -> End {
        let (at, size) = self.own[0];
        End {
            x: at.x.saturating_add(size.w),
            y: at.y.saturating_add(BOX.h / 2),
        }
    }
}

/// A gate already placed in a mode, for the column rule.
#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// A far end of a central box's leaders: the x of its edge nearest the box and its point's y.
#[derive(Clone, Copy)]
struct End {
    x: i32,
    y: i32,
}

/// The gates of one mode.
fn lay_mode(laid: &mut Laid, mode: usize, paths: &[Path], chosen: &[&Joined], paused: bool) {
    let devices = by_device(paths);
    let mode_joined = chosen
        .iter()
        .copied()
        .find(|j| j.kind == GateKind::Mode)
        .filter(|_| paths.len() >= 2);
    // The Claim gates drawn once: a joined device's two or more paths that have a Claim gate.
    let claims: Vec<(&Joined, Vec<&Path>)> = devices
        .iter()
        .filter_map(|group| {
            let claimed: Vec<&Path> = group.iter().copied().filter(|path| path.claim).collect();
            let device = claimed.first()?.device.as_str();
            let joined = chosen
                .iter()
                .copied()
                .find(|j| j.kind == GateKind::Claim && j.device.as_deref() == Some(device))?;
            (claimed.len() >= 2).then_some((joined, claimed))
        })
        .collect();
    if mode_joined.is_none() && claims.is_empty() {
        // Stage 1's gates: nothing drawn once, nothing moved.
        if paused {
            for path in paths {
                own_pause(laid, path, &mut Vec::new(), None);
            }
        }
        return;
    }

    // Mode: compact, `2 * TRUNK_GAP` after the left trunk, centred on the paths' out points.
    let mut mode_gate: Option<CentralGate> = None;
    if let Some(joined) = mode_joined {
        let all: Vec<&Path> = paths.iter().collect();
        let ends: Vec<End> = all
            .iter()
            .map(|p| End {
                x: p.control.x.saturating_add(p.size.w),
                y: p.out_y(),
            })
            .collect();
        let feed = ends.iter().map(|e| e.x).max().unwrap_or(0);
        let head = head_of(laid, joined);
        let slots: Vec<i32> = (0..).take(all.len()).collect();
        let size = size_for(joined, head, count(all.len()));
        let outs: Vec<i32> = ends.iter().map(|e| e.y).collect();
        let natural = Place {
            x: feed.saturating_add(3 * TRUNK_GAP),
            y: centred_top(&outs, head, size.h),
        };
        let at = put(joined, natural, size, &mut Vec::new());
        let mut gate = gate(
            GateKind::Mode,
            mode,
            joined,
            None,
            at,
            size,
            head,
            &all,
            &slots,
        );
        gate.trunk_left = trunk_before(&gate, &ends);
        if claims.is_empty() {
            let ends: Vec<End> = all.iter().filter_map(|p| after_end(p, true)).collect();
            gate.trunk_right = trunk_after(&gate, &ends);
        }
        mode_gate = Some(gate.clone());
        laid.central.push(gate);
    }

    // Claim: a joined device's gate drawn once, beside the Mode box at its points' heights (or
    // after the paths' own Mode gates); in a column with one, every other path's own Claim
    // gate is kept clear of it.
    let mut claim_places: Vec<(usize, Place, Size)> = Vec::new();
    if !claims.is_empty() {
        let mut placed: Vec<Rect> = Vec::new();
        let mut column: Vec<(u32, Option<usize>, &Path)> = Vec::new();
        for (index, (_, group)) in claims.iter().enumerate() {
            column.push((group[0].number, Some(index), group[0]));
        }
        let in_claims = |path: &Path| {
            claims
                .iter()
                .any(|(_, group)| group.iter().any(|p| p.start == path.start))
        };
        for path in paths.iter().filter(|p| p.claim && !in_claims(p)) {
            column.push((path.number, None, path));
        }
        column.sort_by_key(|(first, _, _)| *first);
        for (first, index, path) in column {
            match index {
                Some(index) => {
                    let (joined, group) = &claims[index];
                    let head = head_of(laid, joined);
                    let natural = match &mode_gate {
                        Some(beside) => claim_beside(mode, joined, group, beside, first, head),
                        None => claim_alone(mode, joined, group, head),
                    };
                    let at = put(joined, natural.place, natural.size, &mut placed);
                    let mut gate = moved_to(natural, at);
                    if mode_gate.is_none() {
                        let ends: Vec<End> = group.iter().map(|p| p.own_mode_end()).collect();
                        gate.trunk_left = trunk_before(&gate, &ends);
                    }
                    // While paused its Pause box drawn once stands right after it (straight lines).
                    if !paused {
                        let ends: Vec<End> =
                            group.iter().filter_map(|p| after_end(p, false)).collect();
                        gate.trunk_right = trunk_after(&gate, &ends);
                    }
                    claim_places.push((index, gate.place, gate.size));
                    laid.central.push(gate);
                }
                None => {
                    if let Some((_, own)) = laid.gates.get(&path.start).copied() {
                        let size = laid.size_of(&flow::gate_id(&path.start, Gate::Claim));
                        let y = settle(
                            Rect {
                                x: own.x,
                                y: own.y,
                                w: size.w,
                                h: size.h,
                            },
                            &mut placed,
                        );
                        if let Some(gates) = laid.gates.get_mut(&path.start) {
                            gates.1.y = y;
                        }
                    }
                }
            }
        }
    }

    // Pause: while paused, a Pause gate drawn once right after each Claim gate drawn once, for
    // the same paths; every other path its own, kept clear of them.
    if !paused {
        return;
    }
    let mut placed: Vec<Rect> = Vec::new();
    let mut in_pause: Vec<&str> = Vec::new();
    claim_places.sort_by_key(|(index, _, _)| claims[*index].1[0].number);
    for (index, claim_at, claim_size) in claim_places {
        let (joined, group) = &claims[index];
        let at = Place {
            x: claim_at.x.saturating_add(COLUMN),
            y: claim_at.y,
        };
        placed.push(Rect {
            x: at.x,
            y: at.y,
            w: BOX.w,
            h: claim_size.h,
        });
        in_pause.extend(group.iter().map(|path| path.start.as_str()));
        let first = group.first().map_or(0, |p| p.number);
        let slots: Vec<i32> = group.iter().map(|p| slot(p.number, first)).collect();
        let size = Size {
            w: BOX.w,
            h: claim_size.h,
        };
        let head = head_of(laid, joined);
        let mut pause = gate(
            GateKind::Pause,
            mode,
            joined,
            Some(&group[0].device),
            at,
            size,
            head,
            group,
            &slots,
        );
        let ends: Vec<End> = group.iter().filter_map(|p| after_end(p, false)).collect();
        pause.trunk_right = trunk_after(&pause, &ends);
        laid.central.push(pause);
    }
    let column = placed.first().map(|rect| rect.x);
    for path in paths
        .iter()
        .filter(|p| !in_pause.contains(&p.start.as_str()))
    {
        if column.is_some() {
            // A path with no Claim gate (16 S71) has no own Claim gate to follow: its Pause gate
            // stands in the column of the ones drawn once, clear of them.
            let column = column.filter(|_| !path.claim);
            own_pause(laid, path, &mut placed, column);
        } else {
            own_pause(laid, path, &mut Vec::new(), None);
        }
    }
}

/// A Claim box drawn once beside the Mode box `beside`: `2 * TRUNK_GAP` after its right edge,
/// on its numbering from the group's `first` path (a path that skips it keeps its empty place),
/// its first path's point at that path's height on the Mode box, so the lines between them are
/// straight.
fn claim_beside(
    mode: usize,
    joined: &Joined,
    group: &[&Path],
    beside: &CentralGate,
    first: u32,
    head: i32,
) -> CentralGate {
    let last = group.last().map_or(first, |p| p.number);
    let places = count_u32(last.saturating_sub(first).saturating_add(1));
    let slots: Vec<i32> = group.iter().map(|p| slot(p.number, first)).collect();
    let size = size_for(joined, head, places);
    let x = beside
        .place
        .x
        .saturating_add(beside.size.w)
        .saturating_add(2 * TRUNK_GAP);
    let y = match beside.rows.iter().find(|row| row.number == first) {
        Some(row) => row
            .left
            .y
            .saturating_sub(point_y(0, head, size.h, 0, places)),
        None => beside.place.y,
    };
    gate(
        GateKind::Claim,
        mode,
        joined,
        group.first().map(|p| p.device.as_str()),
        Place { x, y },
        size,
        head,
        group,
        &slots,
    )
}

/// A Claim box drawn once with no Mode box: compact (one place per path), `2 * TRUNK_GAP` after
/// the left trunk beyond its paths' own Mode gates, centred on their out points.
fn claim_alone(mode: usize, joined: &Joined, group: &[&Path], head: i32) -> CentralGate {
    let ends: Vec<End> = group.iter().map(|p| p.own_mode_end()).collect();
    let feed = ends.iter().map(|e| e.x).max().unwrap_or(0);
    let size = size_for(joined, head, count(group.len()));
    let outs: Vec<i32> = ends.iter().map(|e| e.y).collect();
    let at = Place {
        x: feed.saturating_add(3 * TRUNK_GAP),
        y: centred_top(&outs, head, size.h),
    };
    let slots: Vec<i32> = (0..).take(group.len()).collect();
    gate(
        GateKind::Claim,
        mode,
        joined,
        group.first().map(|p| p.device.as_str()),
        at,
        size,
        head,
        group,
        &slots,
    )
}

/// `gate` drawn at `at` instead: its points move with it.
fn moved_to(mut gate: CentralGate, at: Place) -> CentralGate {
    let dx = at.x.saturating_sub(gate.place.x);
    let dy = at.y.saturating_sub(gate.place.y);
    for row in &mut gate.rows {
        for point in [&mut row.left, &mut row.right] {
            point.x = point.x.saturating_add(dx);
            point.y = point.y.saturating_add(dy);
        }
    }
    gate.place = at;
    gate
}

/// The far end after a path's central box: its own Claim gate (`to_claim`: after a Mode box
/// with no Claim box drawn once, for a path that has one), else its first box.
fn after_end(path: &Path, to_claim: bool) -> Option<End> {
    let at = if to_claim && path.claim {
        path.own[1].0
    } else {
        path.first_box?
    };
    Some(End {
        x: at.x,
        y: at.y.saturating_add(BOX.h / 2),
    })
}

/// The left trunk of `gate`: [`TRUNK_GAP`] after its far ends' rightmost edge, kept between
/// them and the box; None with no room or every far end level with its point.
fn trunk_before(gate: &CentralGate, ends: &[End]) -> Option<i32> {
    let far = ends.iter().map(|e| e.x).max()?;
    let level = ends
        .iter()
        .zip(&gate.rows)
        .all(|(end, row)| end.y == row.left.y);
    trunk(far.saturating_add(TRUNK_GAP), far, gate.place.x, level)
}

/// The right trunk of `gate`: `2 * TRUNK_GAP` after its right edge, kept between it and its far
/// ends' leftmost edge; None with no room or every far end level with its point.
fn trunk_after(gate: &CentralGate, ends: &[End]) -> Option<i32> {
    let right = gate.place.x.saturating_add(gate.size.w);
    let far = ends.iter().map(|e| e.x).min().unwrap_or(FAR);
    let level = !ends.is_empty()
        && ends
            .iter()
            .zip(&gate.rows)
            .all(|(end, row)| end.y == row.right.y);
    trunk(right.saturating_add(2 * TRUNK_GAP), right, far, level)
}

/// The rule's x kept strictly between `low` and `high`; None when there is no room or `level`.
fn trunk(rule: i32, low: i32, high: i32, level: bool) -> Option<i32> {
    if level || high.saturating_sub(low) < 2 {
        return None;
    }
    Some(rule.clamp(low.saturating_add(1), high.saturating_sub(1)))
}

/// A central box's head height: the chart's measure (`central/<id>`), else [`HEAD`].
fn head_of(laid: &Laid, joined: &Joined) -> i32 {
    laid.heads
        .get(&flow::central_id(&joined.id))
        .copied()
        .unwrap_or(HEAD)
}

/// The drawn size of a central box of `places` path places: its saved sides, else a box's
/// width and `head + POINT_GAP * places + FOOT`.
fn size_for(joined: &Joined, head: i32, places: i32) -> Size {
    let compact = head
        .saturating_add(POINT_GAP.saturating_mul(places))
        .saturating_add(FOOT);
    Size {
        w: drawn_w(joined.size),
        h: joined.size.h.map_or(compact, |h| h.clamp(MIN_SIZE.h, FAR)),
    }
}

/// The y of point `slot` of `places` on a box at `top`, `h` tall with a `head`: evenly spread
/// below the head, `top + head + (h - head - FOOT) * (2 * slot + 1) / (2 * places)` (so
/// `POINT_GAP` apart, the first `POINT_GAP / 2` below the head, on a box of its compact height).
fn point_y(top: i32, head: i32, h: i32, slot: i32, places: i32) -> i32 {
    let room = i64::from(h.saturating_sub(head).saturating_sub(FOOT).max(0));
    let places = i64::from(places.max(1));
    let below = room * (2 * i64::from(slot) + 1) / (2 * places);
    top.saturating_add(head)
        .saturating_add(i32::try_from(below).unwrap_or(i32::MAX))
}

/// The top of a central box `h` tall with a `head` whose points' block is centred on the middle
/// of `outs` (its paths' far ends' out points), never above [`TOP`].
fn centred_top(outs: &[i32], head: i32, h: i32) -> i32 {
    let (Some(low), Some(high)) = (outs.iter().min(), outs.iter().max()) else {
        return TOP;
    };
    let middle = i32::try_from((i64::from(*low) + i64::from(*high)).div_euclid(2)).unwrap_or(*low);
    let room = h.saturating_sub(head).saturating_sub(FOOT).max(0);
    middle
        .saturating_sub(head)
        .saturating_sub(room / 2)
        .max(TOP)
}

/// A path's place on a box whose first path is number `first`.
fn slot(number: u32, first: u32) -> i32 {
    i32::try_from(number.saturating_sub(first)).unwrap_or(i32::MAX)
}

fn count(n: usize) -> i32 {
    i32::try_from(n.max(1)).unwrap_or(i32::MAX)
}

fn count_u32(n: u32) -> i32 {
    i32::try_from(n.max(1)).unwrap_or(i32::MAX)
}

/// Where a joined gate is drawn: its saved place, a world point drawn as it is
/// (D-16-WORLD-CANVAS), which the column rule never moves; with none, `natural` kept clear of the
/// gates placed before it in its column (`settle`).
fn put(joined: &Joined, natural: Place, size: Size, placed: &mut Vec<Rect>) -> Place {
    match joined.place {
        Some(at) => {
            placed.push(Rect {
                x: at.x,
                y: at.y,
                w: size.w,
                h: size.h,
            });
            at
        }
        None => {
            let y = settle(
                Rect {
                    x: natural.x,
                    y: natural.y,
                    w: size.w,
                    h: size.h,
                },
                placed,
            );
            Place { x: natural.x, y }
        }
    }
}

/// A path's own Pause gate, one column after its own Claim gate's place, or at `column` (the
/// Pause gates drawn once), kept clear of what `placed` holds.
fn own_pause(laid: &mut Laid, path: &Path, placed: &mut Vec<Rect>, column: Option<i32>) {
    let Some((_, claim)) = laid.gates.get(&path.start).copied() else {
        return;
    };
    let x = column.unwrap_or_else(|| claim.x.saturating_add(COLUMN));
    let y = settle(
        Rect {
            x,
            y: claim.y,
            w: BOX.w,
            h: BOX.h,
        },
        placed,
    );
    laid.pause_gates.insert(path.start.clone(), Place { x, y });
}

/// The mode's paths by device: the devices in the order of their first path, each one's paths in order.
fn by_device(paths: &[Path]) -> Vec<Vec<&Path>> {
    let mut groups: Vec<Vec<&Path>> = Vec::new();
    for path in paths {
        match groups
            .iter_mut()
            .find(|group| group[0].device == path.device)
        {
            Some(group) => group.push(path),
            None => groups.push(vec![path]),
        }
    }
    groups
}

/// A gate drawn once that has `places` path places at the default head:
/// `HEAD + POINT_GAP * places + FOOT`.
fn height_of_places(places: u32) -> i32 {
    let places = i32::try_from(places).unwrap_or(i32::MAX);
    HEAD.saturating_add(POINT_GAP.saturating_mul(places))
        .saturating_add(FOOT)
}

/// The place and size of each central box the person joined that has a saved place (LEAD
/// ADDENDUM 3 answer 2 a, [`super::LayoutInput::central`]): so new items, Tidy and imports keep
/// off it before the chart's paths are known. Its size is the person's, else a box's width and
/// the most it can be drawn at: every start of its mode (a Claim box's: of its mode and device)
/// a path of it. A Pause box drawn once while paused is not counted (it follows its Claim box
/// one column right).
pub fn joined_rects(
    graph: &FlowGraph,
    profile: &crate::profile_xml::Profile,
) -> Vec<(Place, Size)> {
    super::joined::joined_of(profile)
        .into_iter()
        .filter_map(|joined| {
            let place = joined.place?;
            let paths = graph
                .starts()
                .iter()
                .filter(|start| start.mode == joined.mode)
                .filter(|start| {
                    joined
                        .device
                        .as_deref()
                        .is_none_or(|device| normalize_uuid(&start.device) == device)
                })
                .count();
            let paths = u32::try_from(paths.max(1)).unwrap_or(u32::MAX);
            let h = joined
                .size
                .h
                .map_or_else(|| height_of_places(paths), |h| h.clamp(MIN_SIZE.h, FAR));
            Some((
                place,
                Size {
                    w: drawn_w(joined.size),
                    h,
                },
            ))
        })
        .collect()
}

/// A gate drawn once at `place`, `size` big with a `head`, for `paths` (in number order), each
/// at its slot (`slots`, from 0) of the box's places: a Mode box's are its paths, a Claim or
/// Pause box's the span of its slots.
#[allow(clippy::too_many_arguments)]
fn gate(
    kind: GateKind,
    mode: usize,
    joined: &Joined,
    device: Option<&str>,
    place: Place,
    size: Size,
    head: i32,
    paths: &[&Path],
    slots: &[i32],
) -> CentralGate {
    let places = match kind {
        GateKind::Mode => count(paths.len()),
        _ => slots
            .iter()
            .copied()
            .max()
            .map_or(1, |s| s.saturating_add(1)),
    };
    let rows = paths
        .iter()
        .zip(slots)
        .map(|(path, &k)| {
            let y = point_y(place.y, head, size.h, k, places);
            CentralRow {
                start: path.start.clone(),
                number: path.number,
                left: Place { x: place.x, y },
                right: Place {
                    x: place.x.saturating_add(size.w),
                    y,
                },
            }
        })
        .collect();
    CentralGate {
        id: joined.id.clone(),
        kind,
        mode,
        device: device.map(str::to_owned),
        place,
        size,
        rows,
        trunk_left: None,
        trunk_right: None,
    }
}

/// The column rule: `rect` moves down until it is `CLEAR` below every gate placed before it that
/// it stands beside. Answers its top and records it.
fn settle(rect: Rect, placed: &mut Vec<Rect>) -> i32 {
    let mut y = rect.y;
    loop {
        let below = placed.iter().find(|other| {
            other.x < rect.x.saturating_add(rect.w)
                && rect.x < other.x.saturating_add(other.w)
                && y < other.y.saturating_add(other.h).saturating_add(CLEAR)
                && other.y < y.saturating_add(rect.h).saturating_add(CLEAR)
        });
        match below {
            Some(other) => y = other.y.saturating_add(other.h).saturating_add(CLEAR),
            None => break,
        }
    }
    placed.push(Rect { y, ..rect });
    y
}

/// What Make a Central Box reads (the gates contract 2.4): the chart as drawn now (from
/// `lay_out`; [`gather`] starts over on it), its drawn paths in each mode's drawing order
/// ([`GateRow`], as for [`gather`]), and whether the profile is paused.
pub struct JoinInput<'a> {
    pub laid: &'a Laid,
    pub rows: &'a [GateRow],
    pub paused: bool,
}

/// Where Make a Central Box puts things (the gates contract 2.4, picture G1), all in its one
/// "Make a Central Box" step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JoinPlan {
    /// Each central box of the new one's mode with no saved place, the new one first: its id,
    /// its place (a world point, `<central-box x y>`) and its drawn size.
    pub central: Vec<(String, Place, Size)>,
    /// The items moved right to clear the region between the left trunk and the paths' boxes,
    /// each with its new saved place as `ProfileModel::move_boxes` takes it (a gate's from its
    /// start's), in id order; an item with no saved place is stamped.
    pub moved: Vec<(BoxId, Place)>,
}

/// Make a Central Box's layout (LG3 answer 29 a; the gates contract 2.4): `joined` is the
/// profile's joined gates with the new one, `new`, among them with no place. The new box (and
/// any other central box of its mode with no place) is placed by the concept's rules
/// ([`gather`]), and every item at or right of the left trunk whose rows lie within the
/// region's top to bottom (its central boxes and their paths' control boxes) moves right by one
/// common dx until the region, up to `TRUNK_GAP` after the right trunk, is clear: so no line
/// runs over a box. A gate moves with its start when its start moves. Nothing when `new` draws
/// as nothing (fewer than two paths).
pub fn arrange_join(input: &JoinInput, joined: &[Joined], new: &str) -> JoinPlan {
    let mut laid = input.laid.clone();
    gather(&mut laid, input.rows, joined, input.paused);
    let Some(made) = laid
        .central
        .iter()
        .find(|g| g.id == new && g.kind != GateKind::Pause)
    else {
        return JoinPlan::default();
    };
    let mode = made.mode;
    let boxes: Vec<&CentralGate> = laid
        .central
        .iter()
        .filter(|g| g.mode == mode && g.kind != GateKind::Pause)
        .collect();
    let unsaved = |id: &str| joined.iter().any(|j| j.id == id && j.place.is_none());
    let mut central: Vec<(String, Place, Size)> = boxes
        .iter()
        .filter(|g| unsaved(&g.id))
        .map(|g| (g.id.clone(), g.place, g.size))
        .collect();
    central.sort_by_key(|(id, _, _)| id != new);

    // The region: from the left trunk to `TRUNK_GAP` after the right trunk, from the highest of
    // its boxes and paths' control boxes to the lowest.
    let starts: HashSet<&str> = boxes
        .iter()
        .flat_map(|g| g.rows.iter().map(|r| r.start.as_str()))
        .collect();
    let left = boxes
        .iter()
        .map(|g| g.place.x.saturating_sub(2 * TRUNK_GAP))
        .min()
        .unwrap_or(0);
    let right = boxes
        .iter()
        .map(|g| g.place.x.saturating_add(g.size.w))
        .max()
        .unwrap_or(0)
        .saturating_add(3 * TRUNK_GAP);
    let spans = boxes.iter().map(|g| (g.place.y, g.size.h)).chain(
        starts
            .iter()
            .filter_map(|s| Some((laid.places.get(*s)?.y, laid.size_of(s).h))),
    );
    let (top, bottom) = spans.fold((i32::MAX, i32::MIN), |(top, bottom), (y, h)| {
        (top.min(y), bottom.max(y.saturating_add(h)))
    });

    // What could stand in it: boxes and starts, free control boxes, the drawn own gates (a
    // path's gate a central box stands for, or a Claim gate a path doesn't have, is not drawn)
    // and other modes' central boxes.
    let hidden = |start: &str, gate: Gate| {
        let kind = match gate {
            Gate::Mode => GateKind::Mode,
            Gate::Claim => GateKind::Claim,
        };
        laid.central
            .iter()
            .any(|g| g.kind == kind && g.rows.iter().any(|r| r.start == start))
    };
    let no_claim: HashSet<&str> = input
        .rows
        .iter()
        .filter(|r| !r.claim)
        .map(|r| r.start.as_str())
        .collect();
    let mut items: Vec<(String, Place, Size)> = Vec::new();
    for (id, at) in laid.places.iter().chain(laid.free.iter()) {
        items.push((id.clone(), *at, laid.size_of(id)));
    }
    for (start, (mode_at, claim_at)) in &laid.gates {
        for (gate, at) in [(Gate::Mode, mode_at), (Gate::Claim, claim_at)] {
            if hidden(start, gate) || (gate == Gate::Claim && no_claim.contains(start.as_str())) {
                continue;
            }
            let id = flow::gate_id(start, gate);
            let size = laid.size_of(&id);
            items.push((id, *at, size));
        }
    }
    for g in laid
        .central
        .iter()
        .filter(|g| g.mode != mode && g.kind != GateKind::Pause)
    {
        items.push((flow::central_id(&g.id), g.place, g.size));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0));
    let inside =
        |at: Place, size: Size| at.x >= left && at.y < bottom && at.y.saturating_add(size.h) > top;
    let dx = items
        .iter()
        .filter(|(_, at, size)| inside(*at, *size) && at.x < right)
        .map(|(_, at, _)| right.saturating_sub(at.x))
        .max()
        .unwrap_or(0);
    let mut plan = JoinPlan {
        central,
        moved: Vec::new(),
    };
    if dx <= 0 {
        return plan;
    }
    let moving: HashSet<&str> = items
        .iter()
        .filter(|(_, at, size)| inside(*at, *size))
        .map(|(id, _, _)| id.as_str())
        .collect();
    for (id, at, _) in &items {
        if !moving.contains(id.as_str()) {
            continue;
        }
        if let Item::Gate { start, .. } = flow::item_of(id) {
            if moving.contains(start) {
                continue;
            }
        }
        let drawn = Place {
            x: at.x.saturating_add(dx),
            y: at.y,
        };
        if let Some(saved) = laid.saved_place(id, drawn) {
            plan.moved.push((id.clone(), saved));
        }
    }
    plan
}
