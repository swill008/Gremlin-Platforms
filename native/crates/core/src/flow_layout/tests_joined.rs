// SPDX-License-Identifier: GPL-3.0-only

//! Only a gate the person joined is drawn once (16 S70; the user, 2026-12-24: "make a central
//! box only when I choose it ... nothing combines on its own"), the joined gate's saved place as
//! a world point, and the `<flow-layout>` element that holds the choice. Old code: `gather`
//! draws a central box for every gate two paths pass and takes no joined gates, and there is no
//! `flow_layout::joined`, so these fail to build on it; `tests_xml_flow_layout.rs` (profile_xml)
//! has the ones that build there.

use super::central::{self, FOOT, HEAD, POINT_GAP};
use super::joined::{self, Joined};
use super::tests_central::{
    at, bottom, chart_of, gates, numbers, of, only, place, rows_of, starts, Chart, DEV, OTHER,
};
use super::*;
use crate::flow::SavedSize;
use crate::profile_xml::{read, write};

fn mode_gate(mode: &str, place: Option<Place>) -> Joined {
    Joined {
        id: format!("m-{mode}"),
        mode: mode.to_owned(),
        kind: GateKind::Mode,
        device: None,
        place,
        size: SavedSize::default(),
    }
}

fn claim_gate(mode: &str, device: &str, place: Option<Place>) -> Joined {
    Joined {
        id: format!("c-{mode}-{device}"),
        mode: mode.to_owned(),
        kind: GateKind::Claim,
        device: Some(device.to_owned()),
        place,
        size: SavedSize::default(),
    }
}

/// 16 S70 (the user, 2026-12-24): with nothing joined every path keeps its own gates, as in
/// Stage 1, paused or not: no gate is drawn once, no gate moves.
#[test]
fn nothing_is_drawn_once_until_the_person_joins_it() {
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 6), of(OTHER, "t", 1, 2)],
        "<mode>Default</mode>",
    );
    chart.joined.clear();
    let today = lay_out(&chart.input(Shown::Everything));
    for paused in [false, true] {
        let laid = chart.gathered(&[], paused);
        assert!(laid.central.is_empty(), "{:?}", laid.central);
        assert_eq!(laid.gates, today.gates);
    }
    let paused = chart.gathered(&[], true);
    assert_eq!(paused.pause_gates.len(), 8, "every path its own Pause gate");
    for (start, (_, claim)) in &today.gates {
        assert_eq!(paused.pause_gates[start], place(claim.x + COLUMN, claim.y));
    }
}

/// Make a Central Box on a Mode gate joins every path of the lane at that gate; the Claim gates
/// stay on their paths.
#[test]
fn a_joined_mode_gate_leaves_the_claim_gates_on_their_paths() {
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 4), of(OTHER, "t", 1, 2)],
        "<mode>Default</mode>",
    );
    chart.joined = vec![mode_gate("Default", None)];
    let today = lay_out(&chart.input(Shown::Everything));
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(mode.id, "m-Default");
    assert_eq!(numbers(mode), vec![1, 2, 3, 4, 5, 6]);
    assert!(gates(&laid, 0, GateKind::Claim).is_empty());
    assert_eq!(laid.gates, today.gates);
}

/// Make a Central Box on a Claim gate joins that device's paths of the lane; the other
/// device's paths and every Mode gate stay on their paths. With no Mode gate drawn once, its
/// points are centred on its paths' out points, a column after the Mode gates.
#[test]
fn a_joined_claim_gate_is_for_its_device_only() {
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 3), of(OTHER, "t", 1, 2)],
        "<mode>Default</mode>",
    );
    chart.joined = vec![claim_gate("Default", DEV, None)];
    let laid = chart.gathered(&[], false);
    assert!(gates(&laid, 0, GateKind::Mode).is_empty());
    let claim = only(&laid, 0, GateKind::Claim);
    assert_eq!(starts(claim), vec!["s1", "s2", "s3"]);
    assert_eq!(claim.device.as_deref(), Some(DEV));
    // With no Mode box, after the paths' own Mode gates and the left trunk (LG3 29 a).
    assert_eq!(
        claim.place.x,
        LEFT + COLUMN + BOX.w + 3 * super::central::TRUNK_GAP
    );
    assert_eq!(claim.size.h, HEAD + 3 * POINT_GAP + FOOT);
    let outs = (at(&laid, "s1").y + BOX.h / 2, at(&laid, "s3").y + BOX.h / 2);
    let points = (claim.rows[0].left.y, claim.rows[2].left.y);
    assert_eq!((outs.0 + outs.1) / 2, (points.0 + points.1) / 2);
    for start in ["t1", "t2"] {
        assert!(laid.gates.contains_key(start));
    }
}

/// A joined gate stands at its saved world point (16 S96: a place you move), whatever the rules
/// would give: the point itself, on the chart's one world plane (D-16-WORLD-CANVAS), as every
/// saved place is drawn. Fails on the code before the world merge: it was drawn at the point
/// plus a fixed origin (`LEFT`, `LANE_HEAD`).
#[test]
fn a_joined_gate_stands_at_its_saved_world_place() {
    let mut chart = chart_of(&[of(DEV, "s", 1, 3)], "<mode>Default</mode>");
    let world = place(600, 140);
    chart.joined = vec![mode_gate("Default", Some(world))];
    let laid = chart.gathered(&[], false);
    let mode = only(&laid, 0, GateKind::Mode);
    assert_eq!(mode.place, world);
    assert_eq!(mode.rows[0].left.y, mode.place.y + HEAD + POINT_GAP / 2);
}

/// A joined gate is drawn once only while two or more of its paths are drawn; one path keeps
/// its own gates, and a joined gate of a mode this chart doesn't have draws nothing.
#[test]
fn a_joined_gate_of_one_path_draws_its_own_gates() {
    let mut chart = chart_of(&[of(DEV, "s", 1, 1)], "<mode>Default</mode>");
    chart.joined = vec![mode_gate("Default", None), mode_gate("Gone", None)];
    let today = lay_out(&chart.input(Shown::Everything));
    let laid = chart.gathered(&[], false);
    assert!(laid.central.is_empty());
    assert_eq!(laid.gates, today.gates);
}

/// While paused (the user, 2026-12-24: "yes, add the Pause central box after the Claim box"):
/// a joined Claim gate gets a Pause gate drawn once right after it, for its paths, at its
/// height; a path in no Claim gate drawn once keeps its own Pause gate. A joined Mode gate
/// alone gets none.
#[test]
fn paused_a_joined_claim_gate_gets_a_pause_gate_after_it() {
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 3), of(OTHER, "t", 1, 2)],
        "<mode>Default</mode>",
    );
    chart.joined = vec![claim_gate("Default", DEV, Some(place(380, 30)))];
    let laid = chart.gathered(&[], true);
    let claim = only(&laid, 0, GateKind::Claim);
    let pause = only(&laid, 0, GateKind::Pause);
    assert_eq!(pause.id, claim.id);
    assert_eq!(pause.device, claim.device);
    assert_eq!(starts(pause), starts(claim));
    assert_eq!(pause.place, place(claim.place.x + COLUMN, claim.place.y));
    assert_eq!(pause.size, claim.size);
    let mut own: Vec<&str> = laid.pause_gates.keys().map(String::as_str).collect();
    own.sort_unstable();
    assert_eq!(own, ["t1", "t2"]);

    chart.joined = vec![mode_gate("Default", None)];
    let laid = chart.gathered(&[], true);
    assert!(gates(&laid, 0, GateKind::Pause).is_empty());
    assert_eq!(laid.pause_gates.len(), 5);
}

/// Several Claim gates joined: a path's own Claim gate in their column is kept clear of them,
/// as when every gate is joined (2.3).
#[test]
fn an_own_claim_gate_keeps_clear_of_a_joined_one() {
    let mut chart = chart_of(
        &[of(DEV, "a", 1, 2), of(OTHER, "b", 1, 1)],
        "<mode>Default</mode>",
    );
    chart.placed.insert("b1".to_owned(), place(LEFT, -60));
    chart.joined = vec![claim_gate("Default", DEV, None)];
    let laid = chart.gathered(&[], false);
    let claim = only(&laid, 0, GateKind::Claim);
    let (_, own) = laid.gates["b1"];
    let apart = own.y >= bottom(claim) + 8 || own.y + BOX.h + 8 <= claim.place.y;
    assert!(apart, "{own:?} overlaps {claim:?}");
}

/// The same chart with the same joined gates gives the same answer, also gathered twice.
#[test]
fn the_same_joined_gates_give_the_same_chart() {
    let make = || {
        let mut chart = chart_of(
            &[of(DEV, "s", 1, 3), of(OTHER, "t", 1, 3)],
            "<mode>Default</mode>",
        );
        chart.joined = vec![
            claim_gate("Default", OTHER, Some(place(400, 90))),
            mode_gate("Default", None),
        ];
        chart
    };
    let (one, two): (Chart, Chart) = (make(), make());
    for paused in [false, true] {
        let first = one.gathered(&[], paused);
        assert_eq!(first, two.gathered(&[], paused));
        let mut again = first.clone();
        let rows = rows_of(&one.graph, &again, &[]);
        central::gather(&mut again, &rows, &one.joined, paused);
        assert_eq!(again, first);
    }
}

/// `<flow-layout>` read and written: each `<central-box>` as a joined gate; add, move, rename
/// and remove change only it; an empty one goes, so the file is as it was before.
#[test]
fn the_flow_layout_element_holds_the_joined_gates() {
    let text = format!(
        r#"<profile version="17"><inputs/><library/><modes><mode>Default</mode></modes>
        <flow-layout>
            <central-box id="j1" mode="Default" gate="mode" x="200" y="-14"/>
            <central-box id="j2" mode="Default" gate="claim" device="{{{}}}" x="400" y="6"/>
            <central-box id="j3" mode="Default" gate="claim" x="1" y="2"/>
            <central-box id="j4" mode="Default" gate="mode"/>
            <note>kept</note>
        </flow-layout></profile>"#,
        DEV.to_uppercase()
    );
    let mut profile = read(&text).unwrap();
    let list = joined::joined_of(&profile);
    assert_eq!(
        list,
        vec![
            Joined {
                id: "j1".into(),
                mode: "Default".into(),
                kind: GateKind::Mode,
                device: None,
                place: Some(place(200, -14)),
                size: SavedSize::default(),
            },
            Joined {
                id: "j2".into(),
                mode: "Default".into(),
                kind: GateKind::Claim,
                device: Some(DEV.into()),
                place: Some(place(400, 6)),
                size: SavedSize::default(),
            },
            mode_gate("Default", None).with_id("j4"),
        ],
        "a Claim box with no device is not read; one with no x, y is placed by the rules"
    );
    assert!(joined::set_joined_place(&mut profile, "j1", place(5, 6)));
    assert!(!joined::set_joined_place(&mut profile, "j1", place(5, 6)));
    assert!(joined::rename_joined_mode(&mut profile, "Default", "Main"));
    let again = read(&write(&profile)).unwrap();
    let j1 = &joined::joined_of(&again)[0];
    assert_eq!((j1.place, j1.mode.as_str()), (Some(place(5, 6)), "Main"));
    assert!(write(&again).contains("<note>kept</note>"));

    let mut bare = read(
        r#"<profile version="17"><inputs/><library/><modes><mode>Default</mode></modes></profile>"#,
    )
    .unwrap();
    let before = write(&bare);
    joined::add_joined(&mut bare, &mode_gate("Default", Some(place(1, 2))));
    assert!(write(&bare)
        .contains(r#"<central-box id="m-Default" mode="Default" gate="mode" x="1" y="2"/>"#));
    assert!(joined::remove_joined(&mut bare, "m-Default"));
    assert!(!joined::remove_joined(&mut bare, "m-Default"));
    assert_eq!(bare.flow_layout, None);
    assert_eq!(write(&bare), before);
}

impl Joined {
    fn with_id(mut self, id: &str) -> Self {
        self.id = id.to_owned();
        self
    }
}

/// One plane for the whole canvas (the lead's ruling; D-16-WORLD-CANVAS): a joined box saved at
/// a world point is drawn at that same world point whatever the view: the view of everything,
/// one control's view, and a chart whose first mode is another mode with an inherited chip
/// (Combat, a child of Default, handed to the layout first). Fails on the code that measured
/// the origin from the drawn chart's first lane (the chip's row moved every saved box down by
/// `ROW`) and on the code before the world merge (drawn at the point plus `LEFT`, `LANE_HEAD`).
#[test]
fn a_saved_box_is_drawn_at_the_same_place_in_every_view() {
    let world = place(600, 140);
    let mut chart = chart_of(
        &[of(DEV, "s", 1, 3)],
        "<mode>Default</mode><mode parent=\"Default\">Combat</mode>",
    );
    chart.joined = vec![mode_gate("Default", Some(world))];
    for combat_first in [false, true] {
        if combat_first {
            chart.profile.modes.reverse();
        }
        let shown = [
            Shown::Everything,
            Shown::Control {
                device: DEV.to_owned(),
                control: String::new(),
            },
        ];
        for view in shown {
            let laid = chart.gathered_in(view.clone(), &[], false);
            assert_eq!(
                laid.modes[0].mode,
                if combat_first { "Combat" } else { "Default" }
            );
            assert_eq!(
                laid.modes[0].inherited_place.is_some(),
                combat_first,
                "{:?}",
                laid.modes[0]
            );
            let index = laid
                .modes
                .iter()
                .position(|m| m.mode == "Default")
                .expect("a Default mode");
            let mode = only(&laid, index, GateKind::Mode);
            assert_eq!(mode.place, world, "Combat first {combat_first}, {view:?}");
        }
    }
}

/// Gates pass 31 a (16 S96): a central box's size is `w` and/or `h` on its `<central-box>`,
/// each only when given; a move keeps it and setting it again changes nothing. Fails on
/// a9e14cddf: `Joined` had no `size` and there was no `set_joined_size`.
#[test]
fn a_central_box_keeps_its_size_on_its_element() {
    let mut profile = read(
        r#"<profile version="17"><inputs/><library/><modes><mode>Default</mode></modes></profile>"#,
    )
    .unwrap();
    joined::add_joined(&mut profile, &mode_gate("Default", Some(place(1, 2))));
    let size = SavedSize {
        w: None,
        h: Some(160),
    };
    assert!(joined::set_joined_size(&mut profile, "m-Default", size));
    assert!(!joined::set_joined_size(&mut profile, "m-Default", size));
    assert!(!joined::set_joined_size(&mut profile, "nobody", size));
    assert!(joined::set_joined_place(
        &mut profile,
        "m-Default",
        place(5, 6)
    ));
    let text = write(&profile);
    assert!(
        text.contains(
            r#"<central-box id="m-Default" mode="Default" gate="mode" x="5" y="6" h="160"/>"#
        ),
        "{text}"
    );
    let back = joined::joined_of(&read(&text).unwrap());
    assert_eq!(back[0].size, size);
    assert!(joined::set_joined_size(
        &mut profile,
        "m-Default",
        SavedSize::default()
    ));
    assert!(!write(&profile).contains("h=\"160\""));
}
