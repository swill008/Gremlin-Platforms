// SPDX-License-Identifier: GPL-3.0-only

//! The chart's items that are not boxes (D-16-MOVE-ANY; 16 S72, S74, S96, S99, S100): a start's
//! Mode and Claim gates and a mode's inherited chip, with saved places of their own (a
//! gate's from its start, a chip's a point on the world plane, D-16-WORLD-CANVAS). Old code:
//! gates were fixed in the two columns after their start and the chip had no place, so every
//! test here fails on it (`gate_home`, `drawn_place` and `inherited_place` did not exist; a
//! `<start>/mode` place was read as no place at all).

use std::collections::HashMap;

use super::*;
use crate::profile_xml::read;

/// Button 1 (Default) → Tempo; Button 2 in Combat, a child of Default that inherits Button 1.
const PROFILE: &str = r#"<profile version="17"><inputs>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id="s1"><behavior>button</behavior><place x="24" y="0"/><place gate="mode" x="200" y="108"/><connect id="c1" to="t"/></binding></input>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Combat</mode><input-id>2</input-id><binding id="s2"><behavior>button</behavior><connect id="c2" to="u"/></binding></input>
</inputs><library><action id="t" type="tempo"/><action id="u" type="smart-toggle"/></library>
<modes><mode>Default</mode><mode parent="Default">Combat</mode><place mode="Combat" x="300" y="6"/></modes></profile>"#;

struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    sizes: HashMap<BoxId, crate::flow::SavedSize>,
}

impl Chart {
    fn new() -> Self {
        let profile = read(PROFILE).unwrap();
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            sizes: HashMap::new(),
            profile,
        }
    }

    fn input(&self) -> LayoutInput<'_> {
        LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown: Shown::Everything,
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &self.heights,
            sizes: &self.sizes,
            central: &[],
            grid: None,
            preset: Preset::LeftToRight,
            unbound: false,
        }
    }
}

fn place(x: i32, y: i32) -> Place {
    Place { x, y }
}

/// A gate's and a chip's saved places are read from the file by their item ids; a gate is drawn
/// from its start's place, so it follows the start; the chip at its point.
#[test]
fn a_gate_and_a_chip_are_drawn_at_their_saved_places() {
    let mut chart = Chart::new();
    assert_eq!(chart.placed.get("s1/mode"), Some(&place(200, 108)));
    assert_eq!(chart.placed.get("inherited/Combat"), Some(&place(300, 6)));
    let laid = lay_out(&chart.input());
    let start = laid.places["s1"];
    let (mode, claim) = laid.gates["s1"];
    assert_eq!(mode, place(start.x + 200, start.y + 108));
    // The Claim gate has no place: it stays in its column.
    assert_eq!(claim, place(start.x + 2 * COLUMN, start.y));
    assert_eq!(laid.drawn_place("s1/mode"), Some(mode));
    assert_eq!(laid.saved_place("s1/mode", mode), Some(place(200, 108)));
    let combat = laid.modes.iter().find(|m| m.mode == "Combat").unwrap();
    assert_eq!(combat.inherited_place, Some(place(300, 6)));
    let row = 6;
    assert_eq!(laid.drawn_place("inherited/Combat"), combat.inherited_place);
    assert_eq!(
        laid.saved_place("inherited/Combat", place(310, row + 20)),
        Some(place(310, row + 20))
    );
    // The start moved: its gates follow it, keeping their places from it.
    chart.placed.insert("s1".to_owned(), place(424, 0));
    let moved = lay_out(&chart.input());
    assert_eq!(
        moved.gates["s1"].0,
        place(424 + 200, moved.places["s1"].y + 108)
    );
    // A box laid out after the moved gate is not laid over it.
    let gate = moved.gates["s1"].0;
    let overlaps = |at: &Place| {
        at.x < gate.x + BOX.w
            && at.x + BOX.w > gate.x
            && at.y < gate.y + BOX.h
            && at.y + BOX.h > gate.y
    };
    for (id, at) in &moved.places {
        assert!(!overlaps(at), "{id} is laid over the moved gate");
    }
}

/// Moved together (a drag of several, Align): a gate whose start moves with it keeps its place
/// from the start; a gate moved alone gets a new one.
#[test]
fn saved_places_of_items_moved_together_keep_a_gate_with_its_start() {
    let chart = Chart::new();
    let laid = lay_out(&chart.input());
    let start = laid.places["s1"];
    let gate = laid.gates["s1"].0;
    let both = laid.saved_places(&[
        ("s1".to_owned(), place(start.x + 50, start.y + 10)),
        ("s1/mode".to_owned(), place(gate.x + 50, gate.y + 10)),
    ]);
    let saved: HashMap<String, Place> = both.into_iter().collect();
    assert_eq!(saved["s1/mode"], place(200, 108));
    assert_eq!(saved["s1"].x, start.x + 50);
    let alone = laid.saved_places(&[("s1/mode".to_owned(), place(gate.x + 50, gate.y + 10))]);
    assert_eq!(alone, [("s1/mode".to_owned(), place(250, 118))]);
}

/// 16 S100 (D-16-MOVE-ANY, D-16-NO-BANDS): Tidy Everything puts every shown gate back home and
/// the inherited chip first in its mode's rows, at the left (after Default's row and one empty
/// row between the modes), as a point on the world plane; Tidy Selection only the named ones,
/// from where they are now (answer 15 a), clear of the items it keeps.
#[test]
fn tidy_puts_gates_and_chips_back_home() {
    let chart = Chart::new();
    let everything: HashMap<String, Place> = tidy(&chart.input(), None).into_iter().collect();
    assert_eq!(everything["s1"], place(LEFT, TOP));
    assert_eq!(everything["s1/mode"], gate_home(Gate::Mode, BOX.w, BOX.w));
    assert_eq!(everything["s1/claim"], gate_home(Gate::Claim, BOX.w, BOX.w));
    assert_eq!(everything["s2/mode"], gate_home(Gate::Mode, BOX.w, BOX.w));
    assert_eq!(everything["inherited/Combat"], place(LEFT, TOP + 2 * ROW));
    assert_eq!(everything["s2"], place(LEFT, TOP + 3 * ROW));
    let chosen = tidy(&chart.input(), Some(&["inherited/Combat"][..]));
    // From its own top left (300, 6), down past what it keeps where it is drawn: Button 1, its
    // moved Mode gate and Tempo, and Combat's Button 2 below them.
    assert_eq!(
        chosen,
        [("inherited/Combat".to_owned(), place(300, 6 + 3 * ROW))]
    );
}
