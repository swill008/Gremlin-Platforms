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
//! the top (the profile's order for equal heights), the same on every gate of the mode. A gate drawn once is a box's width wide and `HEAD + POINT_GAP * n + FOOT`
//! tall, n counting the places from its first path's number to its last, so a path that skips
//! the gate keeps its place. Its points are on its left and right edges, `POINT_GAP` apart, the
//! first `HEAD + POINT_GAP / 2` below its top. A joined gate stands at its saved place; one with
//! none (Make a Central Box asks for it) is placed by the rules: a Mode gate's points centred on
//! its paths' control boxes' out points, a Claim gate's at the same paths' heights on the Mode
//! gate drawn once before it (else centred as a Mode gate), so the lines between gates are
//! straight; an unsaved gate's top is never above its first path's control box (answer 3 a), a
//! saved one goes anywhere. In a mode that draws a gate once, the gates of one column placed by
//! the rules (and the paths' own gates there) are placed in the order of their first path, each
//! kept `CLEAR` below the one above it; a mode that draws none keeps Stage 1's gates as they
//! are. A gate across far-apart paths is as tall as they are far apart (answer 5 a: it can be
//! moved, and Tidy lines the paths up).
//!
//! The numbers and places are drawn, never saved (16 S72); only the person's choice and the
//! box's place are ([`super::joined`]). Same input, same output: nothing here reads the order
//! of a hash map.

use std::collections::HashMap;

use super::joined::Joined;
use super::{Laid, Size, BOX, COLUMN};
use crate::flow::{BoxId, FlowGraph, Place};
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
    let mode_count = laid.modes.len();
    let mut modes: Vec<Vec<Path>> = (0..mode_count).map(|_| Vec::new()).collect();
    for row in rows {
        let (Some(member), Some(control)) =
            (laid.members.get(&row.start), laid.places.get(&row.start))
        else {
            continue;
        };
        if !laid.gates.contains_key(&row.start) {
            continue;
        }
        if let Some(paths) = modes.get_mut(member.mode) {
            paths.push(Path {
                start: row.start.clone(),
                device: normalize_uuid(&row.device),
                claim: row.claim,
                number: 0,
                control: *control,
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

/// One drawn path of a mode.
struct Path {
    start: BoxId,
    device: String,
    claim: bool,
    number: u32,
    /// Its control box's drawn place.
    control: Place,
}

/// A gate already placed in a mode, for the column rule.
#[derive(Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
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
                own_pause(laid, path, &mut Vec::new());
            }
        }
        return;
    }
    let left_x = paths.iter().map(|path| path.control.x).max().unwrap_or(0);
    let mode_x = left_x.saturating_add(COLUMN);
    let claim_x = mode_x.saturating_add(COLUMN);

    // Mode: one column after the rightmost control box, its points centred on the out points.
    let mut mode_y: HashMap<u32, i32> = HashMap::new();
    if let Some(joined) = mode_joined {
        let mut placed: Vec<Rect> = Vec::new();
        let all: Vec<&Path> = paths.iter().collect();
        let natural = Place {
            x: mode_x,
            y: centred_top(&all),
        };
        let at = put(joined, natural, gate_height(&all), &mut placed);
        let gate = gate(GateKind::Mode, mode, joined, None, at, &all);
        mode_y.extend(gate.rows.iter().map(|row| (row.number, row.left.y)));
        laid.central.push(gate);
    }

    // Claim: a joined device's gate drawn once, at the Mode gate's points' heights; in a column
    // with one, every other path's own Claim gate is kept clear of it.
    let mut claim_places: Vec<(usize, Place)> = Vec::new();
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
                    let y = mode_y
                        .get(&first)
                        .map_or_else(|| centred_top(group), |y| y.saturating_sub(FIRST_POINT));
                    let natural = Place { x: claim_x, y };
                    let at = put(joined, natural, gate_height(group), &mut placed);
                    claim_places.push((index, at));
                    let claim = gate(GateKind::Claim, mode, joined, Some(&path.device), at, group);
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
    claim_places.sort_by_key(|(index, _)| claims[*index].1[0].number);
    for (index, claim_at) in claim_places {
        let (joined, group) = &claims[index];
        let at = Place {
            x: claim_at.x.saturating_add(COLUMN),
            y: claim_at.y,
        };
        let h = gate_height(group);
        placed.push(Rect {
            x: at.x,
            y: at.y,
            w: BOX.w,
            h,
        });
        in_pause.extend(group.iter().map(|path| path.start.as_str()));
        let pause = gate(
            GateKind::Pause,
            mode,
            joined,
            Some(&group[0].device),
            at,
            group,
        );
        laid.central.push(pause);
    }
    let keep_clear = !placed.is_empty();
    for path in paths
        .iter()
        .filter(|p| !in_pause.contains(&p.start.as_str()))
    {
        if keep_clear {
            own_pause(laid, path, &mut placed);
        } else {
            own_pause(laid, path, &mut Vec::new());
        }
    }
}

/// The top of a gate drawn once for `paths` whose points' block is centred on the middle of
/// their control boxes' out points, kept no higher than the first path's control box (answer
/// 3 a).
fn centred_top(paths: &[&Path]) -> i32 {
    let outs = paths
        .iter()
        .map(|path| path.control.y.saturating_add(BOX.h / 2));
    let (low, high) = outs.fold((i32::MAX, i32::MIN), |(low, high), y| {
        (low.min(y), high.max(y))
    });
    let middle = i32::try_from((i64::from(low) + i64::from(high)).div_euclid(2)).unwrap_or(low);
    let span = gate_height(paths) - HEAD - FOOT - POINT_GAP;
    middle
        .saturating_sub(FIRST_POINT)
        .saturating_sub(span / 2)
        .max(paths.first().map_or(i32::MIN, |path| path.control.y))
}

/// Where a joined gate is drawn: its saved place, a world point drawn as it is
/// (D-16-WORLD-CANVAS), which the column rule never moves; with none, `natural` kept clear of the
/// gates placed before it in its column (`settle`).
fn put(joined: &Joined, natural: Place, h: i32, placed: &mut Vec<Rect>) -> Place {
    match joined.place {
        Some(at) => {
            placed.push(Rect {
                x: at.x,
                y: at.y,
                w: BOX.w,
                h,
            });
            at
        }
        None => {
            let y = settle(
                Rect {
                    x: natural.x,
                    y: natural.y,
                    w: BOX.w,
                    h,
                },
                placed,
            );
            Place { x: natural.x, y }
        }
    }
}

/// A path's own Pause gate, one column after its own Claim gate's place.
fn own_pause(laid: &mut Laid, path: &Path, placed: &mut Vec<Rect>) {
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

/// `HEAD + POINT_GAP * n + FOOT`, n the places from the first path's number to the last's.
fn gate_height(paths: &[&Path]) -> i32 {
    let first = paths.first().map_or(0, |path| path.number);
    let last = paths.last().map_or(0, |path| path.number);
    height_of_places(last.saturating_sub(first).saturating_add(1))
}

/// A gate drawn once that has `places` path places: `HEAD + POINT_GAP * places + FOOT`.
fn height_of_places(places: u32) -> i32 {
    let places = i32::try_from(places).unwrap_or(i32::MAX);
    HEAD.saturating_add(POINT_GAP.saturating_mul(places))
        .saturating_add(FOOT)
}

/// The place and size of each central box the person joined that has a saved place (LEAD
/// ADDENDUM 3 answer 2 a, [`super::LayoutInput::central`]): so new items, Tidy and imports keep
/// off it before the chart's paths are known. Its height is the most it can be drawn at: every
/// start of its mode (a Claim box's: of its mode and device) a path of it. A Pause box drawn
/// once while paused is not counted (it follows its Claim box one column right).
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
            Some((
                place,
                Size {
                    w: BOX.w,
                    h: height_of_places(paths),
                },
            ))
        })
        .collect()
}

/// A gate drawn once at `place` for `paths` (in number order): each path's points by its number.
fn gate(
    kind: GateKind,
    mode: usize,
    joined: &Joined,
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
        id: joined.id.clone(),
        kind,
        mode,
        device: device.map(str::to_owned),
        place,
        size: Size {
            w: BOX.w,
            h: gate_height(paths),
        },
        rows,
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
