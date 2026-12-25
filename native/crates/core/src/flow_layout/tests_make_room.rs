// SPDX-License-Identifier: GPL-3.0-only

//! Auto-Adjust Items While Resizing (LG8 56 a-59 a, LG10 60 a, LG7): only what a grown item
//! would overlap moves, the way its side was dragged, as a chain, with a clear gap; shrinking
//! moves nothing; what overlapped before stays; a gate goes with its control box; beside a
//! central box the trunk's room counts across its trunks' band. Old code: there is no
//! `make_room`, `trunk_bands` or `size_kind` (nothing moved on a resize), so every test here
//! fails to build on it.

use std::collections::HashMap;

use super::*;
use crate::flow_layout::central::{CentralGate, CentralRow, GateKind, TRUNK_GAP};
use crate::flow_layout::{Laid, Member};

fn item(id: &str, x: i32, y: i32, w: i32, h: i32) -> (String, Place, Size) {
    (id.to_owned(), Place { x, y }, Size { w, h })
}

fn no_bands() -> HashMap<String, (i32, i32)> {
    HashMap::new()
}

fn moved(out: &[(String, Place)]) -> Vec<(&str, i32, i32)> {
    out.iter()
        .map(|(id, at)| (id.as_str(), at.x, at.y))
        .collect()
}

/// 56 a: growing `a` right over `b` moves `b` right to a column's gap after `a`; `c` (beside
/// `a` but not overlapped) and `d` (in another row) stay.
#[test]
fn only_what_the_grown_item_overlaps_moves_the_way_it_was_dragged() {
    let items = [
        item("a", 0, 0, 160, 56),
        item("b", 200, 0, 160, 56),
        item("c", 0, 200, 160, 56),
        item("d", 400, 100, 160, 56),
    ];
    let out = make_room(&items, &no_bands(), &[item("a", 0, 0, 260, 56)]);
    assert_eq!(moved(&out), [("b", 260 + ACROSS, 0)]);
}

/// 56 a "as a chain": growing the top box of a column down moves the boxes below it, each a
/// row's gap below the one above; a box in the next column stays.
#[test]
fn a_moved_item_moves_what_it_in_turn_overlaps() {
    let items = [
        item("a", 0, 0, 160, 56),
        item("b", 0, 108, 160, 56),
        item("c", 0, 216, 160, 56),
        item("side", 200, 108, 160, 56),
    ];
    let out = make_room(&items, &no_bands(), &[item("a", 0, 0, 160, 156)]);
    assert_eq!(
        moved(&out),
        [("b", 0, 156 + DOWN), ("c", 0, 156 + DOWN + 56 + DOWN)]
    );
}

/// 57 a: shrinking moves nothing back; a drag of the left side moves what is on the left, left.
#[test]
fn shrinking_moves_nothing_and_the_left_side_pushes_left() {
    let items = [item("left", -200, 0, 160, 56), item("a", 0, 0, 160, 56)];
    assert!(make_room(&items, &no_bands(), &[item("a", 0, 0, 100, 40)]).is_empty());
    let out = make_room(&items, &no_bands(), &[item("a", -80, 0, 240, 56)]);
    assert_eq!(moved(&out), [("left", -80 - ACROSS - 160, 0)]);
}

/// What already overlapped the item before the drag stays where it is.
#[test]
fn what_overlapped_before_stays() {
    let items = [item("a", 0, 0, 160, 56), item("under", 100, 0, 160, 56)];
    assert!(make_room(&items, &no_bands(), &[item("a", 0, 0, 300, 56)]).is_empty());
}

/// A gate goes down with its control box (its place is saved from it), so it is not listed; a
/// gate pushed further than its start is; across, a pushed start's gate stays where it is drawn
/// (listed, as its saved place from the start changes).
#[test]
fn a_gate_goes_with_its_control_box() {
    let items = [
        item("top", 0, 0, 160, 56),
        item("s1", 0, 108, 160, 56),
        item("s1/mode", 200, 108, 160, 56),
    ];
    let out = make_room(&items, &no_bands(), &[item("top", 0, 0, 160, 156)]);
    assert_eq!(moved(&out), [("s1", 0, 156 + DOWN)]);

    let items = [item("s1", 0, 0, 160, 56), item("s1/mode", 200, 0, 160, 56)];
    let out = make_room(&items, &no_bands(), &[item("s1", 0, 0, 260, 56)]);
    assert_eq!(moved(&out), [("s1/mode", 260 + ACROSS, 0)]);

    let items = [
        item("a", 0, 0, 160, 56),
        item("s1", 200, 0, 160, 56),
        item("s1/mode", 600, 0, 160, 56),
    ];
    let out = make_room(&items, &no_bands(), &[item("a", 0, 0, 260, 56)]);
    assert_eq!(moved(&out), [("s1", 260 + ACROSS, 0), ("s1/mode", 600, 0)]);
}

/// LG7: a central box grown left keeps its trunk's room (`3 * TRUNK_GAP`) from the control
/// boxes across its trunks' whole band, even one beside its paths but above the box; a box
/// outside the band stays.
#[test]
fn a_central_box_grown_left_moves_the_column_in_its_band_clear_of_its_trunk() {
    let left = 160 + 3 * TRUNK_GAP;
    let items = [
        item("s1", 0, 0, 160, 56),
        item("s2", 0, 108, 160, 56),
        item("far", 0, 400, 160, 56),
        item("central/jm", left, 60, 160, 100),
    ];
    let bands = HashMap::from([("central/jm".to_owned(), (0, 164))]);
    let out = make_room(
        &items,
        &bands,
        &[item("central/jm", left - 30, 60, 190, 100)],
    );
    assert_eq!(moved(&out), [("s1", -30, 0), ("s2", -30, 108)]);
}

/// LG10: items resized together get room at once; one grown into another moves it (the dragged
/// one never moves).
#[test]
fn items_resized_together_make_room_for_each_other() {
    let items = [item("a", 0, 0, 160, 56), item("b", 0, 108, 160, 56)];
    let out = make_room(
        &items,
        &no_bands(),
        &[item("a", 0, 0, 160, 156), item("b", 0, 108, 160, 100)],
    );
    assert_eq!(moved(&out), [("b", 0, 156 + DOWN)]);
}

/// LG10 60 a: the kinds kept together: a start and a free control box are control boxes, other
/// boxes action boxes; a gate, a central box; a chip has none.
#[test]
fn each_drawn_item_has_its_size_kind() {
    let mut laid = Laid::default();
    for (id, binding) in [("s1", "s1"), ("k1", "s1")] {
        laid.members.insert(
            id.to_owned(),
            Member {
                mode: 0,
                binding: Some(binding.to_owned()),
            },
        );
    }
    laid.gates.insert(
        "s1".to_owned(),
        (Place { x: 200, y: 0 }, Place { x: 400, y: 0 }),
    );
    laid.central.push(central_gate());
    assert_eq!(size_kind(&laid, "s1"), Some(SizeKind::Control));
    assert_eq!(size_kind(&laid, "k1"), Some(SizeKind::Action));
    assert_eq!(size_kind(&laid, "s1/mode"), Some(SizeKind::Gate));
    assert_eq!(size_kind(&laid, "central/jm"), Some(SizeKind::Central));
    assert_eq!(size_kind(&laid, "inherited/Default"), None);
    assert_eq!(size_kind(&laid, "nope"), None);
}

/// LG7: a central box's band reaches from the highest of it and its paths' control boxes to the
/// lowest.
#[test]
fn a_central_box_band_spans_its_paths_control_boxes() {
    let mut laid = Laid::default();
    laid.places.insert("s1".to_owned(), Place { x: 0, y: -40 });
    laid.places.insert("s2".to_owned(), Place { x: 0, y: 300 });
    laid.central.push(central_gate());
    let bands = trunk_bands(&laid);
    assert_eq!(bands.get("central/jm"), Some(&(-40, 300 + 56)));
}

fn central_gate() -> CentralGate {
    let row = |start: &str, number: u32| CentralRow {
        start: start.to_owned(),
        number,
        left: Place { x: 280, y: 80 },
        right: Place { x: 440, y: 80 },
    };
    CentralGate {
        id: "jm".to_owned(),
        kind: GateKind::Mode,
        mode: 0,
        device: None,
        place: Place { x: 280, y: 60 },
        size: Size { w: 160, h: 100 },
        rows: vec![row("s1", 1), row("s2", 2)],
        trunk_left: None,
        trunk_right: None,
    }
}
