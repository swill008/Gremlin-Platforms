// SPDX-License-Identifier: GPL-3.0-only

//! The central concept (LG3 answer 29 a; the gates contract 2.4; picture G1): a new central box
//! is compact between the control column and the action column, with a trunk `TRUNK_GAP` after
//! the controls and the box `2 * TRUNK_GAP` after it; a Claim box beside a Mode box at the same
//! top with straight parallel lines; points evenly spread on a box the person made taller; the
//! box centred on its paths, never above `TOP`; and Make a Central Box (`arrange_join`) moves
//! what stands in the region right by one common step, and nothing outside its rows. Old code:
//! `CentralGate` has no trunks and `arrange_join`, `JoinInput`, `TRUNK_GAP` don't exist, so every
//! test here fails to build on it; the place tests also fail on its rule (the Mode box one
//! column after the controls, the Claim box one after that, no box moved).

use std::collections::HashMap;

use super::central::{arrange_join, JoinInput, FOOT, HEAD, POINT_GAP, TRUNK_GAP};
use super::tests_central::{at, chart_of, of, only, rows_of, Chart, DEV, OTHER};
use super::*;
use crate::flow::SavedSize;

/// Button 1-3 of T.16000M in Default, each into its own Map to vJoy box; only `kinds` joined.
fn three(kinds: &[GateKind]) -> Chart {
    let mut chart = chart_of(&[of(DEV, "s", 1, 3)], "<mode>Default</mode>");
    chart.joined.retain(|j| kinds.contains(&j.kind));
    chart
}

/// The rightmost control box's right edge of the paths (all at `LEFT`, `BOX.w` wide).
const FEED: i32 = LEFT + BOX.w;

/// 2.4: a new Mode box is compact (one place per path, `POINT_GAP` apart), `2 * TRUNK_GAP` after
/// the left trunk, which is `TRUNK_GAP` after the controls; centred on the paths' out points.
#[test]
fn a_new_mode_box_stands_after_the_left_trunk() {
    let laid = three(&[GateKind::Mode]).gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(mode.place.x, FEED + 3 * TRUNK_GAP);
    assert_eq!(mode.trunk_left, Some(FEED + TRUNK_GAP));
    assert_eq!(
        mode.size,
        Size {
            w: BOX.w,
            h: HEAD + 3 * POINT_GAP + FOOT
        }
    );
    let ys: Vec<i32> = mode.rows.iter().map(|r| r.left.y).collect();
    assert_eq!(ys[1] - ys[0], POINT_GAP);
    assert_eq!(ys[2] - ys[1], POINT_GAP);
    assert_eq!(ys[0], mode.place.y + HEAD + POINT_GAP / 2);
    let outs: Vec<i32> = ["s1", "s2", "s3"]
        .iter()
        .map(|s| at(&laid, s).y + BOX.h / 2)
        .collect();
    assert_eq!(ys[1], (outs[0] + outs[2]) / 2, "centred on the paths' span");
}

/// 2.4: a Claim box of the same paths stands `2 * TRUNK_GAP` after the Mode box at the same top,
/// its points level with the Mode box's (straight parallel lines, no trunk between them).
#[test]
fn a_claim_box_beside_the_mode_box_has_parallel_lines() {
    let laid = three(&[GateKind::Mode, GateKind::Claim]).gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(claim.place.x, mode.place.x + mode.size.w + 2 * TRUNK_GAP);
    assert_eq!(claim.place.y, mode.place.y);
    for (m, c) in mode.rows.iter().zip(&claim.rows) {
        assert_eq!(m.right.y, c.left.y, "path {}", m.number);
    }
    assert_eq!(mode.trunk_right, None);
    assert_eq!(claim.trunk_left, None);
}

/// 2.4: with no Mode box, a Claim box stands after the paths' own Mode gates, compact.
#[test]
fn a_claim_box_alone_stands_after_the_own_mode_gates() {
    let laid = three(&[GateKind::Claim]).gathered(&[], false);
    let claim = only(&laid, 0, GateKind::Claim);
    let (own_mode, _) = laid.gates["s1"];
    let feed = own_mode.x + BOX.w;
    assert_eq!(claim.place.x, feed + 3 * TRUNK_GAP);
    assert_eq!(claim.trunk_left, Some(feed + TRUNK_GAP));
    assert_eq!(claim.size.h, HEAD + 3 * POINT_GAP + FOOT);
}

/// 31 a: a central box the person made taller spreads its points evenly below its head:
/// `y_i = top + head + (h - head - FOOT) * (2i + 1) / (2n)`; a wider one moves its right points.
#[test]
fn a_sized_central_box_spreads_its_points_evenly() {
    let mut chart = three(&[GateKind::Mode]);
    chart.joined[0].size = SavedSize {
        w: Some(220),
        h: Some(200),
    };
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(mode.size, Size { w: 220, h: 200 });
    let room = 200 - HEAD - FOOT;
    for (i, row) in mode.rows.iter().enumerate() {
        let i = i32::try_from(i).unwrap();
        assert_eq!(
            row.left.y,
            mode.place.y + HEAD + room * (2 * i + 1) / 6,
            "point {i}"
        );
        assert_eq!(row.right.x, mode.place.x + 220);
    }
}

/// 2.4 and L24: the chart's measured head (`central/<id>` in `heights`) sets the box's head, so
/// its first point is below it.
#[test]
fn a_measured_head_moves_the_points_down() {
    let mut chart = three(&[GateKind::Mode]);
    chart.heights.insert("central/mode-Default".to_owned(), 90);
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(mode.size.h, 90 + 3 * POINT_GAP + FOOT);
    assert_eq!(mode.rows[0].left.y, mode.place.y + 90 + POINT_GAP / 2);
}

/// 2.4: centred on two paths near the top, a box would start above the map's top; it starts at
/// `TOP`.
#[test]
fn a_central_box_is_never_above_the_top() {
    let mut chart = chart_of(&[of(DEV, "s", 1, 2)], "<mode>Default</mode>");
    chart.joined.retain(|j| j.kind == GateKind::Mode);
    let laid = chart.gathered(&[], false);
    assert_eq!(only(&laid, 0, GateKind::Mode).place.y, TOP);
}

/// The view of everything of `chart` laid out, and Make a Central Box's plan for `new`.
fn plan_of(chart: &Chart, new: &str) -> central::JoinPlan {
    let laid = lay_out(&chart.input(Shown::Everything));
    let rows = rows_of(&chart.graph, &laid, &[]);
    let input = JoinInput {
        laid: &laid,
        rows: &rows,
        paused: false,
    };
    arrange_join(&input, &chart.joined, new)
}

/// G1: making the Mode and Claim boxes moves the paths' boxes right to `TRUNK_GAP` after the
/// right trunk, all by one step, stamped with their new places; a binding of another mode below
/// the region stays.
#[test]
fn make_a_central_box_moves_the_boxes_clear() {
    let other = vec![(OTHER, 1, "Other", "t1".to_owned())];
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 3), other],
        "<mode>Default</mode><mode>Other</mode>",
    );
    chart
        .joined
        .retain(|j| j.kind == GateKind::Mode || j.device.as_deref() == Some(DEV));
    let plan = plan_of(&chart, "mode-Default");
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(plan.central[0].0, "mode-Default", "the new box first");
    assert_eq!(plan.central[0].1, mode.place);
    assert_eq!(plan.central.len(), 2, "the unsaved Claim box too");
    let right_trunk = claim.place.x + claim.size.w + 2 * TRUNK_GAP;
    let moved: HashMap<BoxId, Place> = plan.moved.into_iter().collect();
    for start in ["s1", "s2", "s3"] {
        let id = format!("b{start}");
        assert_eq!(
            moved.get(&id),
            Some(&Place {
                x: right_trunk + TRUNK_GAP,
                y: at(&laid, &id).y
            }),
            "{id}"
        );
    }
    assert!(!moved.contains_key("bt1"), "a box below the region stays");
    assert!(
        !moved.keys().any(|id| id.starts_with('s')),
        "the controls stay"
    );
}

/// G1: with only a Mode box, the paths' own Claim gates stand in its region: they move right by
/// the common step (saved from their starts), with the boxes after them; the drawn trunk then
/// has room.
#[test]
fn make_a_mode_box_moves_the_own_claim_gates_clear() {
    let mut chart = three(&[GateKind::Mode]);
    let plan = plan_of(&chart, "mode-Default");
    let moved: HashMap<BoxId, Place> = plan.moved.iter().cloned().collect();
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode).clone();
    let right = mode.place.x + mode.size.w + 3 * TRUNK_GAP;
    let (_, claim) = laid.gates["s1"];
    let dx = right - claim.x;
    assert_eq!(
        moved.get("s1/claim"),
        Some(&Place {
            x: claim.x + dx - at(&laid, "s1").x,
            y: 0
        })
    );
    assert_eq!(
        moved.get("bs1").map(|p| p.x),
        Some(at(&laid, "bs1").x + dx),
        "one common step"
    );
    assert!(!moved.contains_key("s1/mode"), "a hidden own gate stays");
    // Drawn after the step: the right trunk sits between the box and the own Claim gates.
    chart.placed.extend(plan.moved);
    for joined in &mut chart.joined {
        joined.place = Some(mode.place);
    }
    let after = chart.gathered(&[], false);
    let mode = only(&after, 0, GateKind::Mode);
    assert_eq!(
        mode.trunk_right,
        Some(mode.place.x + mode.size.w + 2 * TRUNK_GAP)
    );
}

/// The plan is the same for the same chart (nothing reads a hash map's order).
#[test]
fn the_same_chart_gives_the_same_plan() {
    let chart = three(&[GateKind::Mode, GateKind::Claim]);
    assert_eq!(
        plan_of(&chart, "mode-Default"),
        plan_of(&chart, "mode-Default")
    );
}
