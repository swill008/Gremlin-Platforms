// SPDX-License-Identifier: GPL-3.0-only

//! The chart's one world plane (16 S69, S96, S99, S100; D-16-WORLD-CANVAS, user 2026-12-24:
//! "use the mapping editor's world system, build it in trial 9"): every saved place is a point
//! on it, an item may be moved anywhere, out of its band too, and keeps its mode; the bands are
//! where items with no place are laid out and where Tidy puts them back. Every test here fails on
//! the old code, where a place was measured from its binding's band: a placed box was drawn that
//! band's top lower, and moved with its band.

use std::collections::HashMap;

use super::*;
use crate::profile_xml::{read, write};

const DEV: &str = "11111111-1111-4111-8111-111111111111";

/// Two modes side by side (no parent): Default's Button 1 → `vj`, Combat's Buttons 2 and 3 →
/// `x` and `y`; with `earlier`, a binding of Button 9 → `w` in Default, before the others.
fn profile_of(earlier: bool) -> Profile {
    let input = |n: u32, mode: &str, start: &str, to: &str| {
        format!(
            "<input><device-id>{DEV}</device-id><input-type>button</input-type><mode>{mode}</mode>\
             <input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"{start}-{to}\" to=\"{to}\"/></binding></input>"
        )
    };
    let mut inputs = Vec::new();
    let mut boxes = String::new();
    if earlier {
        inputs.push(input(9, "Default", "s0", "w"));
        boxes.push_str(r#"<action id="w" type="map-to-vjoy"/>"#);
    }
    inputs.push(input(1, "Default", "s1", "vj"));
    inputs.push(input(2, "Combat", "s2", "x"));
    inputs.push(input(3, "Combat", "s3", "y"));
    boxes.push_str(
        r#"<action id="vj" type="map-to-vjoy"/><action id="x" type="smart-toggle"/><action id="y" type="tempo"/>"#,
    );
    read(&format!(
        r#"<profile version="17"><inputs>{}</inputs><library>{boxes}</library><modes><mode>Default</mode><mode>Combat</mode></modes></profile>"#,
        inputs.concat()
    ))
    .unwrap()
}

fn laid_with(profile: &Profile, placed: &HashMap<BoxId, Place>) -> Laid {
    let graph = FlowGraph::of(profile);
    let lanes = lanes_of(profile);
    lay_out(&LayoutInput {
        graph: &graph,
        modes: &profile.modes,
        shown: Shown::Everything,
        placed,
        lanes: &lanes,
    })
}

fn laid(profile: &Profile) -> Laid {
    laid_with(profile, &places_of(profile))
}

fn lane<'a>(laid: &'a Laid, mode: &str) -> &'a LaneBox {
    laid.lanes.iter().find(|lane| lane.mode == mode).unwrap()
}

/// 16 S69, S96 (D-16-WORLD-CANVAS): a box moved below the next mode's band is drawn at its point,
/// still lives in its own mode's band (only connections change an item's mode), leaves the bands
/// as they were, and keeps its point through a save and a load. Fails on the old code: the box
/// was drawn its band's top lower than its saved place.
#[test]
fn a_box_moved_below_another_band_keeps_its_world_point_through_save_and_load() {
    let mut profile = profile_of(false);
    let before = laid(&profile);
    let combat = lane(&before, "Combat");
    let below = Place {
        x: LEFT + 3 * COLUMN,
        y: combat.top + combat.height + 200,
    };
    let at = profile
        .library
        .iter()
        .position(|a| a.attribute("id") == Some("vj"))
        .unwrap();
    flow::set_place(&mut profile.library[at], Some(below));
    let back = read(&write(&profile)).unwrap();
    let after = laid(&back);
    assert_eq!(after.places["vj"], below);
    assert_eq!(
        after.members["vj"].lane, 0,
        "it still lives in Default's band"
    );
    assert_eq!(after.members["vj"].binding.as_deref(), Some("s1"));
    assert_eq!(after.lanes, before.lanes, "a move changes no band");
}

/// 16 S96, S99: the places items were first laid out at are kept (as the profile's model keeps
/// them); a new binding in the first band then moves none of them, in its own band or the next.
/// It lives in its own mode's band, is laid out in straight rows (its control at the left, its
/// box straight on) and over none of them. Fails on the old code: the next band's items were
/// measured from their bands, which the new binding pushed a row lower.
#[test]
fn a_new_binding_in_an_earlier_band_moves_no_placed_item() {
    let first = laid(&profile_of(false));
    let placed: HashMap<BoxId, Place> = first
        .places
        .iter()
        .map(|(id, drawn)| (id.clone(), first.saved_place(id, *drawn).unwrap()))
        .collect();
    let grown = laid_with(&profile_of(true), &placed);
    for (id, drawn) in &first.places {
        assert_eq!(grown.places[id], *drawn, "{id} moved");
    }
    assert_eq!(grown.places["s0"].x, LEFT);
    assert_eq!(grown.places["w"].y, grown.places["s0"].y, "straight on");
    for id in ["s0", "w"] {
        let at = grown.places[id];
        assert_eq!(grown.members[id].lane, 0, "{id} lives in Default's band");
        for (other, place) in &first.places {
            let meets = at.x < place.x + BOX.w
                && place.x < at.x + BOX.w
                && at.y < place.y + BOX.h
                && place.y < at.y + BOX.h;
            assert!(!meets, "{id} is laid over {other}");
        }
    }
}

/// 16 S100: Tidy Selection puts a box moved into another band back on its row in its own mode's
/// band, where it is laid out with no place, as a point on the world plane. Fails on the old
/// code: Tidy answered the place measured from the band's top.
#[test]
fn tidy_puts_a_moved_item_back_in_its_own_bands_row() {
    let profile = profile_of(false);
    let home = laid(&profile);
    let combat = lane(&home, "Combat");
    let mut placed = places_of(&profile);
    let inside_combat = Place {
        x: LEFT + 5 * COLUMN,
        y: combat.top + LANE_HEAD + 10,
    };
    placed.insert("vj".to_owned(), inside_combat);
    let moved = laid_with(&profile, &placed);
    assert_eq!(moved.places["vj"], inside_combat);
    assert_eq!(
        moved.members["vj"].lane, 0,
        "a move into another band keeps its mode"
    );
    let graph = FlowGraph::of(&profile);
    let lanes = lanes_of(&profile);
    let input = LayoutInput {
        graph: &graph,
        modes: &profile.modes,
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
    };
    let tidied = tidy(&input, Some(&["vj"][..]));
    assert_eq!(tidied, [("vj".to_owned(), home.places["vj"])]);
    let default = lane(&home, "Default");
    assert!(tidied[0].1.y >= default.top && tidied[0].1.y < default.top + default.height);
    assert_eq!(tidied[0].1.y, home.places["s1"].y, "on its control's row");
}
