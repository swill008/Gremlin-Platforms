// SPDX-License-Identifier: GPL-3.0-only

//! The gates drawn once for several paths of a lane (16 S70-S72, S75, S99; the central gates
//! contract 2.1-2.3, 2.9 and 6.1), on version 17 profiles written here. Each path is a button
//! binding into one Map to vJoy box. The placing rules are checked with every gate of the
//! chart joined and placed by the rules (`Chart::joined`, as Make a Central Box asks for a new
//! one's place); `tests_joined.rs` checks that only a joined gate is drawn once. Old code:
//! `flow_layout::central` doesn't exist, so every test here but `paths_are_grouped_by_device`
//! fails to build on it; that one uses only `lay_out` and fails on it because the lanes keep the
//! profile's order.

use std::collections::HashMap;

use super::central::{FOOT, HEAD, POINT_GAP};
use super::joined::Joined;
use super::*;
use crate::profile_xml::read;

/// T.16000M in the pictures (D-7, D-8).
pub(super) const DEV: &str = "11111111-1111-4111-8111-111111111111";
/// Test Stick.
pub(super) const OTHER: &str = "22222222-2222-4222-8222-222222222222";
const THIRD: &str = "33333333-3333-4333-8333-333333333333";
const FOURTH: &str = "44444444-4444-4444-8444-444444444444";
const FIFTH: &str = "55555555-5555-4555-8555-555555555555";

const TWO_MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;

/// A button input of `device` in `mode` with its binding starts, each into its own box
/// `b<start>`.
fn button_of(device: &str, n: u32, mode: &str, starts: &[&str]) -> String {
    let bindings: String = starts
        .iter()
        .map(|start| {
            format!(
                r#"<binding id="{start}"><behavior>button</behavior><connect id="{start}-c" to="b{start}"/></binding>"#
            )
        })
        .collect();
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id>{bindings}</input>"
    )
}

/// A profile of `paths`, each `(device, button, mode, start)`, one binding per button unless
/// two name the same button.
pub(super) fn profile(paths: &[(&str, u32, &str, &str)], modes: &str) -> Profile {
    let mut inputs: Vec<String> = Vec::new();
    let mut i = 0;
    while i < paths.len() {
        let (device, n, mode, _) = paths[i];
        let mut starts = Vec::new();
        while i < paths.len() && (paths[i].0, paths[i].1, paths[i].2) == (device, n, mode) {
            starts.push(paths[i].3);
            i += 1;
        }
        inputs.push(button_of(device, n, mode, &starts));
    }
    let boxes: String = paths
        .iter()
        .map(|(_, _, _, start)| format!(r#"<action id="b{start}" type="map-to-vjoy"/>"#))
        .collect();
    read(&format!(
        r#"<profile version="17"><inputs>{}</inputs><library>{boxes}</library><modes>{modes}</modes></profile>"#,
        inputs.concat()
    ))
    .unwrap()
}

/// `count` paths of `device` in Default on buttons `from`.., named `<prefix>1`...
pub(super) fn of(
    device: &'static str,
    prefix: &str,
    from: u32,
    count: u32,
) -> Vec<(&'static str, u32, &'static str, String)> {
    (0..count)
        .map(|k| (device, from + k, "Default", format!("{prefix}{}", k + 1)))
        .collect()
}

pub(super) fn chart_of(
    groups: &[Vec<(&'static str, u32, &'static str, String)>],
    modes: &str,
) -> Chart {
    let all: Vec<(&str, u32, &str, &str)> = groups
        .iter()
        .flatten()
        .map(|(d, n, m, s)| (*d, *n, *m, s.as_str()))
        .collect();
    Chart::new(profile(&all, modes))
}

/// A profile with what a layout reads of it, and the gates the person joined.
pub(super) struct Chart {
    pub(super) profile: Profile,
    pub(super) graph: FlowGraph,
    pub(super) placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    /// Every Mode and Claim gate of every mode joined and placed by the rules, unless a test
    /// sets its own.
    pub(super) joined: Vec<Joined>,
}

/// Every mode's Mode gate and each of its devices' Claim gate, joined with no place.
pub(super) fn every_gate(profile: &Profile) -> Vec<Joined> {
    let mut out = Vec::new();
    for mode in &profile.modes {
        out.push(Joined {
            id: format!("mode-{}", mode.name),
            mode: mode.name.clone(),
            kind: GateKind::Mode,
            device: None,
            place: None,
        });
        let mut devices: Vec<String> = Vec::new();
        for input in profile.inputs.iter().filter(|i| i.mode == mode.name) {
            let device = crate::profile_model::normalize_uuid(&input.device_id);
            if !devices.contains(&device) {
                devices.push(device);
            }
        }
        for device in devices {
            out.push(Joined {
                id: format!("claim-{}-{device}", mode.name),
                mode: mode.name.clone(),
                kind: GateKind::Claim,
                device: Some(device),
                place: None,
            });
        }
    }
    out
}

impl Chart {
    pub(super) fn new(profile: Profile) -> Self {
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            joined: every_gate(&profile),
            profile,
        }
    }

    pub(super) fn input(&self, shown: Shown) -> LayoutInput<'_> {
        LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown,
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &self.heights,
        }
    }

    /// The view of everything, its gates gathered; the starts in `xbox` end only at an Xbox pad.
    pub(super) fn gathered(&self, xbox: &[&str], paused: bool) -> Laid {
        self.gathered_in(Shown::Everything, xbox, paused)
    }

    pub(super) fn gathered_in(&self, shown: Shown, xbox: &[&str], paused: bool) -> Laid {
        let mut laid = lay_out(&self.input(shown));
        let rows = rows_of(&self.graph, &laid, xbox);
        central::gather(&mut laid, &rows, &self.joined, paused);
        laid
    }
}

/// The drawn paths of `laid`, in each lane's drawing order (by band top), as the chart makes them.
pub(super) fn rows_of(graph: &FlowGraph, laid: &Laid, xbox: &[&str]) -> Vec<GateRow> {
    let mut drawn: Vec<(usize, i32, GateRow)> = graph
        .starts()
        .iter()
        .filter_map(|start| {
            let member = laid.members.get(&start.start)?;
            Some((
                member.lane,
                member.band_top,
                GateRow {
                    start: start.start.clone(),
                    device: start.device.clone(),
                    claim: !xbox.contains(&start.start.as_str()),
                },
            ))
        })
        .collect();
    drawn.sort_by_key(|(lane, top, _)| (*lane, *top));
    drawn.into_iter().map(|(_, _, row)| row).collect()
}

pub(super) fn at(laid: &Laid, id: &str) -> Place {
    *laid
        .places
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

pub(super) fn place(x: i32, y: i32) -> Place {
    Place { x, y }
}

pub(super) fn gates(laid: &Laid, lane: usize, kind: GateKind) -> Vec<&CentralGate> {
    laid.central
        .iter()
        .filter(|gate| gate.lane == lane && gate.kind == kind)
        .collect()
}

pub(super) fn only(laid: &Laid, lane: usize, kind: GateKind) -> &CentralGate {
    let found = gates(laid, lane, kind);
    assert_eq!(found.len(), 1, "{kind:?} gates in lane {lane}: {found:?}");
    found[0]
}

pub(super) fn numbers(gate: &CentralGate) -> Vec<u32> {
    gate.rows.iter().map(|row| row.number).collect()
}

pub(super) fn starts(gate: &CentralGate) -> Vec<&str> {
    gate.rows.iter().map(|row| row.start.as_str()).collect()
}

/// The y of path `number`'s points on `gate`.
pub(super) fn point_y(gate: &CentralGate, number: u32) -> i32 {
    let row = gate
        .rows
        .iter()
        .find(|row| row.number == number)
        .unwrap_or_else(|| panic!("no point {number} on {gate:?}"));
    assert_eq!(row.left.y, row.right.y);
    row.left.y
}

/// The bottom of the lane's last row.
fn last_row(laid: &Laid, lane: usize) -> i32 {
    laid.lanes[lane].top + laid.lanes[lane].height - LANE_FOOT
}

pub(super) fn bottom(gate: &CentralGate) -> i32 {
    gate.place.y + gate.size.h
}

/// 2.1, 2.3 (D-6): six paths of one device in Default get one Mode and one Claim gate in the
/// two gate columns, a box wide, `HEAD + 6 * POINT_GAP + FOOT` tall, numbered 1-6 from the top,
/// their points 20 apart from 74 below the top, centred on the controls' out points.
#[test]
fn six_paths_of_one_device_get_one_mode_and_one_claim_gate() {
    let chart = chart_of(&[of(DEV, "s", 1, 6)], "<mode>Default</mode>");
    let laid = chart.gathered(&[], false);
    assert_eq!(laid.central.len(), 2, "{:?}", laid.central);
    let mode = only(&laid, 0, GateKind::Mode);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(mode.device, None);
    assert_eq!(claim.device.as_deref(), Some(DEV));
    assert_eq!(mode.place.x, LEFT + COLUMN);
    assert_eq!(claim.place.x, LEFT + 2 * COLUMN);
    for gate in [mode, claim] {
        assert_eq!(
            gate.size,
            Size {
                w: BOX.w,
                h: HEAD + 6 * POINT_GAP + FOOT
            }
        );
        assert_eq!(gate.size.h, 192);
        assert_eq!(numbers(gate), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(starts(gate), vec!["s1", "s2", "s3", "s4", "s5", "s6"]);
        assert_eq!(gate.rows[0].left.y - gate.place.y, 74);
        for row in &gate.rows {
            assert_eq!(row.left.x, gate.place.x);
            assert_eq!(row.right.x, gate.place.x + BOX.w);
        }
        for pair in gate.rows.windows(2) {
            assert_eq!(pair[1].left.y - pair[0].left.y, POINT_GAP);
        }
    }
    let outs = (at(&laid, "s1").y + BOX.h / 2, at(&laid, "s6").y + BOX.h / 2);
    assert_eq!(
        (outs.0 + outs.1) / 2,
        (point_y(mode, 1) + point_y(mode, 6)) / 2,
        "the points are centred on the out points"
    );
}

/// 2.1: a one-path lane keeps today's gates on its path; while paused its Pause gate stands
/// one column after its Claim gate (question 1 a).
#[test]
fn a_one_path_lane_keeps_its_own_gates() {
    let chart = chart_of(&[of(DEV, "s", 1, 1)], "<mode>Default</mode>");
    let today = lay_out(&chart.input(Shown::Everything));
    let laid = chart.gathered(&[], false);
    assert!(laid.central.is_empty(), "{:?}", laid.central);
    assert_eq!(laid.gates, today.gates);
    assert!(laid.pause_gates.is_empty());
    let paused = chart.gathered(&[], true);
    assert!(paused.central.is_empty());
    assert_eq!(paused.gates, today.gates);
    let (_, claim) = today.gates["s1"];
    assert_eq!(paused.pause_gates["s1"], place(claim.x + COLUMN, claim.y));
}

/// 2.1 (answer 5): one Mode gate for the lane's six paths, a Claim gate only for the device
/// with two or more; the other device's one path keeps its own Claim gate.
#[test]
fn claim_gates_are_per_device_and_need_two_paths() {
    let chart = chart_of(
        &[of(DEV, "a", 1, 5), of(OTHER, "b", 1, 1)],
        "<mode>Default</mode>",
    );
    let today = lay_out(&chart.input(Shown::Everything));
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(numbers(mode), vec![1, 2, 3, 4, 5, 6]);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(claim.device.as_deref(), Some(DEV));
    assert_eq!(starts(claim), vec!["a1", "a2", "a3", "a4", "a5"]);
    assert_eq!(numbers(claim), vec![1, 2, 3, 4, 5]);
    assert_eq!(laid.central.len(), 2);
    assert_eq!(laid.gates["b1"], today.gates["b1"]);
}

/// 2.1, 2.3 (L5): a path that ends only at an Xbox pad has no point on the Claim gate; the
/// numbers keep the lane's order, its place stays empty, and path 6's point is at its Mode
/// point's height, inside the box.
#[test]
fn an_xbox_only_path_has_no_claim_point() {
    let chart = chart_of(&[of(DEV, "s", 1, 6)], "<mode>Default</mode>");
    let laid = chart.gathered(&["s3"], false);
    let mode = only(&laid, 0, GateKind::Mode);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(numbers(mode), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(numbers(claim), vec![1, 2, 4, 5, 6]);
    assert_eq!(claim.size.h, HEAD + 6 * POINT_GAP + FOOT);
    let y = point_y(claim, 6);
    assert_eq!(y, point_y(mode, 6));
    assert!(
        claim.place.y < y && y < bottom(claim),
        "point 6 is outside {claim:?}"
    );
}

/// 2.2 (answer 5, L1): the paths are drawn grouped by device, the devices in the order of
/// their first binding; a saved place 17 below its binding's band is drawn there, a point on
/// the world plane (D-16-WORLD-CANVAS), and its box still lives in that band. Uses only
/// `lay_out`, so it builds on the old code and fails there (the profile's order is kept).
#[test]
fn paths_are_grouped_by_device() {
    let mut chart = Chart::new(profile(
        &[
            (DEV, 1, "Default", "a1"),
            (OTHER, 1, "Default", "b1"),
            (DEV, 2, "Default", "a2"),
        ],
        "<mode>Default</mode>",
    ));
    let band = at(&lay_out(&chart.input(Shown::Everything)), "b1").y;
    let saved = place(LEFT + 5 * COLUMN, band + 17);
    chart.placed.insert("bb1".to_owned(), saved);
    let laid = lay_out(&chart.input(Shown::Everything));
    let (a1, a2, b1) = (at(&laid, "a1").y, at(&laid, "a2").y, at(&laid, "b1").y);
    assert!(
        a1 < a2 && a2 < b1,
        "bands a1 {a1}, a2 {a2}, b1 {b1}: not A1, A2, B1"
    );
    let member = &laid.members["bb1"];
    assert_eq!(member.binding.as_deref(), Some("b1"));
    assert_eq!(member.band_top, b1);
    assert_eq!(b1, band);
    assert_eq!(at(&laid, "bb1"), saved);
    assert_eq!(laid.saved_place("bb1", at(&laid, "bb1")), Some(saved));
}

/// 2.3 (L4): when a control box is moved right, the gates stand one column after the
/// rightmost of their paths' control boxes.
#[test]
fn gates_follow_the_rightmost_moved_control() {
    let mut chart = chart_of(&[of(DEV, "s", 1, 3)], "<mode>Default</mode>");
    let before = chart.gathered(&[], false);
    // Moved 40 right on its row: a point on the world plane (D-16-WORLD-CANVAS).
    let s2 = at(&before, "s2");
    chart.placed.insert("s2".to_owned(), place(s2.x + 40, s2.y));
    let after = chart.gathered(&[], false);
    assert_eq!(at(&after, "s2").x, LEFT + 40);
    for kind in [GateKind::Mode, GateKind::Claim] {
        let (was, now) = (only(&before, 0, kind), only(&after, 0, kind));
        assert_eq!(now.place.x, was.place.x + 40, "{kind:?}");
        assert_eq!(now.place.y, was.place.y, "{kind:?}");
    }
    assert_eq!(only(&after, 0, GateKind::Mode).place.x, LEFT + COLUMN + 40);
    assert_eq!(
        only(&after, 0, GateKind::Claim).place.x,
        LEFT + 2 * COLUMN + 40
    );
}

/// 2.9 (answer 4, question 1 a, D-8): while paused, a Pause gate after the T.16000M Claim gate
/// for paths 1-5, each point at its Claim point's height; Test Stick's one path and Combat's
/// one path get their own Pause gate; every action box is drawn one column right, the controls
/// and gates stay, and the saved place of a drawn box is the unpaused one.
#[test]
fn paused_adds_a_pause_column_and_saved_places_do_not_move() {
    let combat = vec![(DEV, 9, "Combat", "c1".to_owned())];
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 5), of(OTHER, "t", 1, 1), combat],
        TWO_MODES,
    );
    chart
        .placed
        .insert("bs2".to_owned(), place(LEFT + 4 * COLUMN, 37));
    let unpaused = chart.gathered(&[], false);
    let paused = chart.gathered(&[], true);
    assert!(gates(&unpaused, 0, GateKind::Pause).is_empty());
    assert!(unpaused.shift_x.is_empty());
    let claim = only(&paused, 0, GateKind::Claim);
    let pause = only(&paused, 0, GateKind::Pause);
    assert_eq!(pause.device.as_deref(), Some(DEV));
    assert_eq!(pause.place.x, LEFT + 3 * COLUMN);
    assert_eq!(starts(pause), vec!["s1", "s2", "s3", "s4", "s5"]);
    for n in 1..=5 {
        assert_eq!(point_y(pause, n), point_y(claim, n), "point {n}");
    }
    let (_, t1) = paused.gates["t1"];
    assert_eq!(paused.pause_gates["t1"], place(t1.x + COLUMN, t1.y));
    let (_, c1) = paused.gates["c1"];
    assert_eq!(paused.pause_gates["c1"], place(c1.x + COLUMN, c1.y));
    assert_eq!(paused.pause_gates.len(), 2);
    for kind in [GateKind::Mode, GateKind::Claim] {
        assert_eq!(
            only(&paused, 0, kind),
            only(&unpaused, 0, kind),
            "{kind:?} moved"
        );
    }
    assert_eq!(paused.lanes, unpaused.lanes);
    assert_eq!(paused.gates, unpaused.gates);
    for (id, was) in &unpaused.places {
        let now = at(&paused, id);
        if unpaused.gates.contains_key(id) {
            assert_eq!(now, *was, "the control {id} moved");
            assert_eq!(paused.saved_place(id, now), unpaused.saved_place(id, *was));
        } else {
            assert_eq!(now, place(was.x + COLUMN, was.y), "{id}");
            assert_eq!(paused.shift_x.get(id), Some(&COLUMN), "{id}");
            assert_eq!(
                paused.saved_place(id, now),
                unpaused.saved_place(id, *was),
                "{id}"
            );
        }
    }
    assert_eq!(
        paused.saved_place("bs2", at(&paused, "bs2")),
        Some(place(LEFT + 4 * COLUMN, 37))
    );
}

/// 2.9 (the user, 2026-12-24: "yes, add the Pause central box after the Claim box"): while
/// paused, the Pause gate drawn once is for the Claim gate's paths; an Xbox-only path is in no
/// Claim gate, so it keeps its own Pause gate, kept clear of the one drawn once.
#[test]
fn an_xbox_only_path_keeps_its_own_pause_gate() {
    let chart = chart_of(&[of(DEV, "s", 1, 6)], "<mode>Default</mode>");
    let laid = chart.gathered(&["s3"], true);
    let claim = only(&laid, 0, GateKind::Claim);
    let pause = only(&laid, 0, GateKind::Pause);
    assert_eq!(numbers(pause), vec![1, 2, 4, 5, 6]);
    assert_eq!(pause.place, place(claim.place.x + COLUMN, claim.place.y));
    let own = laid.pause_gates["s3"];
    assert_eq!(laid.pause_gates.len(), 1);
    assert_eq!(own.x, pause.place.x);
    assert!(
        own.y >= bottom(pause) + 8 || own.y + BOX.h + 8 <= pause.place.y,
        "{own:?} overlaps {pause:?}"
    );
}

/// 2.3 (D-7): the T.16000M Claim gate's points 1-5 are at the Mode gate's points 1-5 heights,
/// so the lines between the gates are straight.
#[test]
fn later_gates_keep_each_paths_height() {
    let chart = chart_of(
        &[of(DEV, "s", 1, 5), of(OTHER, "t", 1, 1)],
        "<mode>Default</mode>",
    );
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(numbers(claim), vec![1, 2, 3, 4, 5]);
    for n in 1..=5 {
        assert_eq!(point_y(claim, n), point_y(mode, n), "point {n}");
    }
}

/// 2.3, risk 7: a second device's Claim gate at the lane's foot stands 8 below the first and
/// not past the last row; with many such devices stacked down to the foot the last is clamped
/// to the last row, so the lane never grows. Rows are `ROW` apart, more than a path's share of a
/// Claim box, so the rules alone never stack five devices' boxes down to the foot: the person's
/// Mode box is saved low (a world point), and the Claim boxes follow its points' heights.
#[test]
fn a_gate_moved_down_stays_inside_its_lane() {
    let chart = chart_of(
        &[of(DEV, "a", 1, 2), of(OTHER, "b", 1, 2)],
        "<mode>Default</mode>",
    );
    let laid = chart.gathered(&[], false);
    let claims = gates(&laid, 0, GateKind::Claim);
    assert_eq!(claims.len(), 2);
    assert_eq!(claims[1].place.y, bottom(claims[0]) + 8);
    assert!(bottom(claims[1]) <= last_row(&laid, 0));

    let devices = [DEV, OTHER, THIRD, FOURTH, FIFTH];
    let groups: Vec<_> = devices
        .into_iter()
        .zip(["a", "b", "c", "d", "e"])
        .map(|(device, prefix)| of(device, prefix, 1, 2))
        .collect();
    let mut chart = chart_of(&groups, "<mode>Default</mode>");
    let today = lay_out(&chart.input(Shown::Everything));
    // The fourth Claim box ends 64 above the last row; the fifth, 8 below it, would end past it.
    let two = HEAD + 2 * POINT_GAP + FOOT;
    let low = last_row(&today, 0) - 4 * (two + 8) - two / 2;
    for gate in chart.joined.iter_mut().filter(|j| j.kind == GateKind::Mode) {
        gate.place = Some(place(LEFT + COLUMN, low));
    }
    let laid = chart.gathered(&[], false);
    assert_eq!(laid.lanes, today.lanes, "the lane grew");
    let claims = gates(&laid, 0, GateKind::Claim);
    assert_eq!(claims.len(), 5);
    let limit = last_row(&laid, 0);
    for gate in laid.central.iter() {
        assert!(
            bottom(gate) <= limit,
            "{gate:?} is past the last row {limit}"
        );
    }
    let (fourth, fifth) = (claims[3], claims[4]);
    assert!(
        bottom(fourth) + 8 + fifth.size.h > limit,
        "the case doesn't reach the foot"
    );
    assert_eq!(bottom(fifth), limit);
}

/// 2.2 (16 S63): "Show Only the Picked Control" numbers that control's paths 1-n, and the
/// Mode gate stands no higher than its first path's band.
#[test]
fn numbers_follow_the_filter() {
    let paths = [
        (DEV, 1, "Default", "s1"),
        (DEV, 3, "Default", "s3a"),
        (DEV, 3, "Default", "s3b"),
        (OTHER, 3, "Default", "o3"),
    ];
    let chart = Chart::new(profile(&paths, "<mode>Default</mode>"));
    let all = chart.gathered(&[], false);
    let mode = only(&all, 0, GateKind::Mode);
    assert_eq!(starts(mode), vec!["s1", "s3a", "s3b", "o3"]);
    assert_eq!(numbers(mode), vec![1, 2, 3, 4]);
    let shown = Shown::Control {
        device: DEV.to_owned(),
        control: "button 3".to_owned(),
    };
    let one = chart.gathered_in(shown, &[], false);
    let mode = only(&one, 0, GateKind::Mode);
    assert_eq!(starts(mode), vec!["s3a", "s3b"]);
    assert_eq!(numbers(mode), vec![1, 2]);
    assert_eq!(numbers(only(&one, 0, GateKind::Claim)), vec![1, 2]);
    assert!(mode.place.y >= one.members["s3a"].band_top);
}

/// 2.3 (16 S99): the same chart gives the same gates, paused or not.
#[test]
fn the_same_chart_gives_the_same_gates() {
    let make = || {
        chart_of(
            &[
                of(DEV, "s", 1, 4),
                of(OTHER, "t", 1, 2),
                of(THIRD, "u", 1, 1),
            ],
            "<mode>Default</mode>",
        )
    };
    for paused in [false, true] {
        let (one, two) = (make(), make());
        assert_eq!(one.gathered(&["s2"], paused), two.gathered(&["s2"], paused));
        let mut again = one.gathered(&["s2"], paused);
        let rows = rows_of(&one.graph, &again, &["s2"]);
        central::gather(&mut again, &rows, &one.joined, paused);
        assert_eq!(
            again,
            one.gathered(&["s2"], paused),
            "a second gather changed it"
        );
    }
}

/// 2.3 (L3): the gates of one column never overlap: the second device's Claim gate stands 8
/// below the first's, and a one-path device's own Claim gate just under it moves down to 8
/// below it in `laid.gates`.
#[test]
fn gates_in_one_column_never_overlap() {
    let mut chart = chart_of(
        &[
            of(DEV, "a", 1, 2),
            of(OTHER, "b", 1, 2),
            of(THIRD, "c", 1, 1),
        ],
        "<mode>Default</mode>",
    );
    // Every item kept where it was first laid out (as the profile's model keeps it), then
    // Button 1 of the third device moved a row and 20 up (world points, D-16-WORLD-CANVAS), so
    // its own Claim gate starts inside the second Claim box's reach (rows are `ROW` apart).
    let first = lay_out(&chart.input(Shown::Everything));
    chart.placed = first
        .places
        .iter()
        .map(|(id, drawn)| (id.clone(), first.saved_place(id, *drawn).unwrap()))
        .collect();
    let c1 = chart.placed["c1"];
    chart
        .placed
        .insert("c1".to_owned(), place(LEFT, c1.y - ROW - 20));
    let today = lay_out(&chart.input(Shown::Everything));
    let laid = chart.gathered(&[], false);
    let claims = gates(&laid, 0, GateKind::Claim);
    assert_eq!(claims.len(), 2);
    assert_eq!(claims[1].place.y, bottom(claims[0]) + 8);
    let (_, own) = laid.gates["c1"];
    let (_, was) = today.gates["c1"];
    assert!(
        was.y < bottom(claims[1]) + 8,
        "the case doesn't overlap: {was:?}"
    );
    assert_eq!(own, place(was.x, bottom(claims[1]) + 8));
    let mut column: Vec<(i32, i32, i32)> = claims
        .iter()
        .map(|gate| (gate.place.x, gate.place.y, gate.size.h))
        .collect();
    column.push((own.x, own.y, BOX.h));
    for (i, a) in column.iter().enumerate() {
        for b in &column[i + 1..] {
            let side_by_side = a.0 < b.0 + BOX.w && b.0 < a.0 + BOX.w;
            let apart = a.1 + a.2 + 8 <= b.1 || b.1 + b.2 + 8 <= a.1;
            assert!(!side_by_side || apart, "{a:?} and {b:?} overlap");
        }
    }
}
