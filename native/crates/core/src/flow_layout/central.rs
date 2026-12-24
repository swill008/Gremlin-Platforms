// SPDX-License-Identifier: GPL-3.0-only

//! The gates drawn once for several paths of a lane (16 S70-S72, S75, S99), and the Pause
//! column while paused. A path is one drawn binding's start (its control box) in its lane.
//!
//! - A lane that draws two or more paths draws its Mode gate once; a one-path lane keeps the
//!   gates on its path ([`Laid::gates`]).
//! - A device with two or more of the lane's paths that have a Claim gate draws one Claim gate;
//!   a device with one keeps that path's own Claim gate. A path that ends only at an Xbox pad has
//!   no Claim gate (16 S71) and no point on one: its place on the device's gate stays empty.
//! - While paused, every lane gets a third gate column: a device with two or more of the lane's
//!   paths draws one Pause gate after its Claim gate, a device with one gets an ordinary Pause
//!   gate after its own Claim gate ([`Laid::pause_gates`]), and every action box is drawn one
//!   column further right. That is a drawn offset ([`Laid::shift_x`]): nothing saved moves.
//!
//! A path's number is its place among its lane's drawn paths, 1 at the top, the same on every
//! gate of the lane. A gate drawn once is a box's width wide and `HEAD + POINT_GAP * n + FOOT`
//! tall, n counting the places from its first path's number to its last, so a path that skips
//! the gate keeps its place. Its points are on its left and right edges, `POINT_GAP` apart, the
//! first `HEAD + POINT_GAP / 2` below its top. The Mode gate's points are centred on its
//! paths' control boxes' out points; a later gate's points are at the same paths' heights on the
//! gate before, so the lines between gates are straight. The gates of one column (drawn once or a
//! path's own) are placed in the order of their first path, each kept `CLEAR` below the one
//! above it and never past its lane's last row, so the lane never grows.
//!
//! Never saved (16 S72). Same input, same output: nothing here reads the order of a hash map.

use std::collections::HashMap;

use super::{Laid, Size, BOX, COLUMN, LANE_FOOT};
use crate::flow::{BoxId, Place};
use crate::profile_model::normalize_uuid;

/// Which gate (16 S70, S71, S75). The order is the drawing order left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GateKind {
    Mode,
    Claim,
    Pause,
}

/// What the places need to know of one drawn path, in its lane's drawing order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateRow {
    pub start: BoxId,
    /// The device as `normalize_uuid` writes it: Claim gates are per device (answer 5).
    pub device: String,
    /// The path has a Claim gate (16 S71: none when it ends only at an Xbox pad).
    pub claim: bool,
}

/// A gate drawn once for several paths of one lane: never saved (16 S72).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralGate {
    pub kind: GateKind,
    /// An index into `Laid::lanes`.
    pub lane: usize,
    /// The device of a Claim or Pause gate; None for Mode.
    pub device: Option<String>,
    pub place: Place,
    pub size: Size,
    /// Its paths, top to bottom.
    pub rows: Vec<CentralRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CentralRow {
    pub start: BoxId,
    /// The path's place among the lane's drawn paths, 1 at the top (2.2); drawn only.
    pub number: u32,
    /// Its point on the gate's left edge (in) and right edge (out), drawn places.
    pub left: Place,
    pub right: Place,
}

/// From one point of a gate drawn once to the next.
pub const POINT_GAP: i32 = 20;
/// A gate's top three lines: its title, its state and its count.
pub const HEAD: i32 = 64;
/// Below a gate's last point's place.
pub const FOOT: i32 = 8;
/// From a gate's top to its first point.
const FIRST_POINT: i32 = HEAD + POINT_GAP / 2;
/// Two gates of one column are kept at least this far apart.
const CLEAR: i32 = 8;

/// 2.1-2.3 and 2.9: the gates drawn once of a laid-out chart, from its drawn paths (`rows`, in
/// each lane's drawing order), and while `paused` the Pause column: every action box's drawn
/// place in `laid.places` moves one column right (recorded in `laid.shift_x`, so
/// `Laid::saved_place` takes it off) and the Pause gate place of a device's one path goes in
/// `laid.pause_gates`. A path's own gate that would overlap a gate above it in its column moves
/// down in `laid.gates` (2.3). Writes `laid.central`. Same input, same output.
///
/// The paths are numbered in each lane by their band's top (the drawing order), `rows`' order
/// kept for equal tops; a row whose start the chart doesn't draw is left out. Made for a chart
/// fresh from `lay_out`; a second call on its answer gives the same answer again.
pub fn gather(laid: &mut Laid, rows: &[GateRow], paused: bool) {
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
    let lane_count = laid.lanes.len();
    let mut lanes: Vec<Vec<Path>> = (0..lane_count).map(|_| Vec::new()).collect();
    for row in rows {
        let (Some(member), Some(control)) =
            (laid.members.get(&row.start), laid.places.get(&row.start))
        else {
            continue;
        };
        if !laid.gates.contains_key(&row.start) {
            continue;
        }
        if let Some(paths) = lanes.get_mut(member.lane) {
            paths.push(Path {
                start: row.start.clone(),
                device: normalize_uuid(&row.device),
                claim: row.claim,
                number: 0,
                band_top: member.band_top,
                control: *control,
            });
        }
    }
    for (lane, mut paths) in lanes.into_iter().enumerate() {
        paths.sort_by_key(|path| path.band_top);
        for (path, number) in paths.iter_mut().zip(1u32..) {
            path.number = number;
        }
        lay_lane(laid, lane, &paths, paused);
    }
}

/// One drawn path of a lane.
struct Path {
    start: BoxId,
    device: String,
    claim: bool,
    number: u32,
    band_top: i32,
    /// Its control box's drawn place.
    control: Place,
}

/// A gate already placed in a lane, for the column rule.
#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// The gates of one lane.
fn lay_lane(laid: &mut Laid, lane: usize, paths: &[Path], paused: bool) {
    if paths.len() < 2 {
        if paused {
            for path in paths {
                own_pause(laid, path, &mut Vec::new(), i32::MAX);
            }
        }
        return;
    }
    let limit = laid.lanes.get(lane).map_or(i32::MAX, |lane_box| {
        lane_box
            .top
            .saturating_add(lane_box.height)
            .saturating_sub(LANE_FOOT)
    });
    let mut placed: Vec<Rect> = Vec::new();

    // Mode: one column after the rightmost control box, its points centred on the out points.
    let left_x = paths.iter().map(|path| path.control.x).max().unwrap_or(0);
    let mode_x = left_x.saturating_add(COLUMN);
    let outs = paths
        .iter()
        .map(|path| path.control.y.saturating_add(BOX.h / 2));
    let (low, high) = outs.fold((i32::MAX, i32::MIN), |(low, high), y| {
        (low.min(y), high.max(y))
    });
    let middle = i32::try_from((i64::from(low) + i64::from(high)).div_euclid(2)).unwrap_or(low);
    let all: Vec<&Path> = paths.iter().collect();
    let span = gate_height(&all) - HEAD - FOOT - POINT_GAP;
    let top = middle
        .saturating_sub(FIRST_POINT)
        .saturating_sub(span / 2)
        .max(paths[0].band_top);
    let top = settle(
        Rect {
            x: mode_x,
            y: top,
            w: BOX.w,
            h: gate_height(&all),
        },
        &mut placed,
        limit,
    );
    let mode = gate(
        GateKind::Mode,
        lane,
        None,
        Place { x: mode_x, y: top },
        &all,
    );
    let mode_y: HashMap<u32, i32> = mode
        .rows
        .iter()
        .map(|row| (row.number, row.left.y))
        .collect();
    laid.central.push(mode);

    // Claim: one gate per device with two or more paths that have one, else the path's own.
    let devices = by_device(paths);
    let claim_x = mode_x.saturating_add(COLUMN);
    let mut column: Vec<(u32, Option<Vec<&Path>>, &Path)> = Vec::new();
    for group in &devices {
        let claimed: Vec<&Path> = group.iter().copied().filter(|path| path.claim).collect();
        match claimed.as_slice() {
            [] => {}
            [one] => column.push((one.number, None, *one)),
            [first, ..] => column.push((first.number, Some(claimed.clone()), *first)),
        }
    }
    column.sort_by_key(|(first, _, _)| *first);
    let mut claim_y: HashMap<u32, i32> = HashMap::new();
    for (first, group, path) in column {
        match group {
            Some(group) => {
                let natural = mode_y
                    .get(&first)
                    .copied()
                    .unwrap_or(0)
                    .saturating_sub(FIRST_POINT);
                let h = gate_height(&group);
                let top = settle(
                    Rect {
                        x: claim_x,
                        y: natural,
                        w: BOX.w,
                        h,
                    },
                    &mut placed,
                    limit,
                );
                let claim = gate(
                    GateKind::Claim,
                    lane,
                    Some(&path.device),
                    Place { x: claim_x, y: top },
                    &group,
                );
                claim_y.extend(claim.rows.iter().map(|row| (row.number, row.left.y)));
                laid.central.push(claim);
            }
            None => {
                if let Some((_, own)) = laid.gates.get(&path.start).copied() {
                    let y = settle(
                        Rect {
                            x: own.x,
                            y: own.y,
                            w: BOX.w,
                            h: BOX.h,
                        },
                        &mut placed,
                        limit,
                    );
                    if let Some(gates) = laid.gates.get_mut(&path.start) {
                        gates.1.y = y;
                    }
                }
            }
        }
    }

    // Pause: while paused, one gate per device with two or more paths after its Claim gate, else the path's own.
    if !paused {
        return;
    }
    let pause_x = claim_x.saturating_add(COLUMN);
    for group in &devices {
        match group.as_slice() {
            [] => {}
            [one] => own_pause(laid, one, &mut placed, limit),
            [first, ..] => {
                // Its first path's point on the last gate drawn once before it that the path passes.
                let before = claim_y
                    .get(&first.number)
                    .filter(|_| first.claim)
                    .or_else(|| mode_y.get(&first.number))
                    .copied()
                    .unwrap_or(0);
                let natural = before.saturating_sub(FIRST_POINT);
                let h = gate_height(group);
                let top = settle(
                    Rect {
                        x: pause_x,
                        y: natural,
                        w: BOX.w,
                        h,
                    },
                    &mut placed,
                    limit,
                );
                let pause = gate(
                    GateKind::Pause,
                    lane,
                    Some(&first.device),
                    Place { x: pause_x, y: top },
                    group,
                );
                laid.central.push(pause);
            }
        }
    }
}

/// A device's one path's Pause gate, one column after its own Claim gate's place.
fn own_pause(laid: &mut Laid, path: &Path, placed: &mut Vec<Rect>, limit: i32) {
    let Some((_, claim)) = laid.gates.get(&path.start).copied() else {
        return;
    };
    let x = claim.x.saturating_add(COLUMN);
    let y = settle(
        Rect {
            x,
            y: claim.y,
            w: BOX.w,
            h: BOX.h,
        },
        placed,
        limit,
    );
    laid.pause_gates.insert(path.start.clone(), Place { x, y });
}

/// The lane's paths by device: the devices in the order of their first path, each one's paths in order.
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

/// `HEAD + POINT_GAP * n + FOOT`, n the places from the first path's number to the last's.
fn gate_height(paths: &[&Path]) -> i32 {
    let first = paths.first().map_or(0, |path| path.number);
    let last = paths.last().map_or(0, |path| path.number);
    let places = i32::try_from(last.saturating_sub(first))
        .unwrap_or(i32::MAX - 1)
        .saturating_add(1);
    HEAD.saturating_add(POINT_GAP.saturating_mul(places))
        .saturating_add(FOOT)
}

/// A gate drawn once at `place` for `paths` (in number order): each path's points by its number.
fn gate(
    kind: GateKind,
    lane: usize,
    device: Option<&str>,
    place: Place,
    paths: &[&Path],
) -> CentralGate {
    let first = paths.first().map_or(0, |path| path.number);
    let rows = paths
        .iter()
        .map(|path| {
            let k = i32::try_from(path.number.saturating_sub(first)).unwrap_or(i32::MAX);
            let y = place
                .y
                .saturating_add(FIRST_POINT)
                .saturating_add(POINT_GAP.saturating_mul(k));
            CentralRow {
                start: path.start.clone(),
                number: path.number,
                left: Place { x: place.x, y },
                right: Place {
                    x: place.x.saturating_add(BOX.w),
                    y,
                },
            }
        })
        .collect();
    CentralGate {
        kind,
        lane,
        device: device.map(str::to_owned),
        place,
        size: Size {
            w: BOX.w,
            h: gate_height(paths),
        },
        rows,
    }
}

/// The column rule: `rect` moves down until it is `CLEAR` below every gate placed before it that it stands beside,
/// then up as far as needed to end at the lane's last row (`limit`). Answers its top and records it.
fn settle(rect: Rect, placed: &mut Vec<Rect>, limit: i32) -> i32 {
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
    let y = y.min(limit.saturating_sub(rect.h));
    placed.push(Rect { y, ..rect });
    y
}
