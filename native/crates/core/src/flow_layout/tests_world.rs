// SPDX-License-Identifier: GPL-3.0-only

//! The chart's one world plane (16 S69, S96, S99, S100; D-16-WORLD-CANVAS, user 2026-12-24:
//! "use the mapping editor's world system, build it in trial 9"; D-16-NO-BANDS, "I would like to
//! inherit the mappijng editor snap and grids and use that for alignment, with no bands"): every
//! saved place is a point on it, an item may be moved anywhere and keeps its mode; there are no
//! mode bands: items with no place are laid out in rows going down from the top left, a new
//! block on the next free row below the lowest item, and Tidy lays them out from the top left
//! (Tidy Everything) or from where the tidied items are (Tidy Selection).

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
        heights: &HashMap::new(),
        sizes: &HashMap::new(),
        central: &[],
        grid: None,
        preset: Preset::LeftToRight,
        unbound: false,
    })
}

fn laid(profile: &Profile) -> Laid {
    laid_with(profile, &places_of(profile))
}

fn tidy_with(
    profile: &Profile,
    placed: &HashMap<BoxId, Place>,
    which: Option<&[&str]>,
) -> Vec<(BoxId, Place)> {
    let graph = FlowGraph::of(profile);
    let lanes = lanes_of(profile);
    let input = LayoutInput {
        graph: &graph,
        modes: &profile.modes,
        shown: Shown::Everything,
        placed,
        lanes: &lanes,
        heights: &HashMap::new(),
        sizes: &HashMap::new(),
        central: &[],
        grid: None,
        preset: Preset::LeftToRight,
        unbound: false,
    };
    tidy(&input, which)
}

/// Every drawn box's and start's place as saved.
fn saved_of(laid: &Laid) -> HashMap<BoxId, Place> {
    laid.places
        .iter()
        .map(|(id, drawn)| (id.clone(), laid.saved_place(id, *drawn).unwrap()))
        .collect()
}

/// 16 S69, S96 (D-16-WORLD-CANVAS): a box moved far down is drawn at its point, still lives in
/// its own mode (only connections change an item's mode), changes no mode, and keeps its point
/// through a save and a load.
#[test]
fn a_box_moved_far_down_keeps_its_world_point_through_save_and_load() {
    let mut profile = profile_of(false);
    let before = laid(&profile);
    let below = Place {
        x: LEFT + 3 * COLUMN,
        y: 2000,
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
    assert_eq!(after.members["vj"].mode, 0, "it still lives in Default");
    assert_eq!(after.members["vj"].binding.as_deref(), Some("s1"));
    assert_eq!(after.modes, before.modes, "a move changes no mode");
}

/// 16 S99 (D-16-NO-BANDS, new test 1): with two modes laid out and one box moved far down (y
/// 2000), a new Default binding goes on the next free row below the lowest item, from the left
/// edge, and moves no placed item; its box straight on, over none of them. Fails on d30865f7a:
/// it landed on Default's band's first free row.
#[test]
fn a_new_binding_goes_on_the_next_free_row_below_the_lowest_item() {
    let first = laid(&profile_of(false));
    let mut placed = saved_of(&first);
    placed.insert(
        "y".to_owned(),
        Place {
            x: LEFT + 3 * COLUMN,
            y: 2000,
        },
    );
    let before = laid_with(&profile_of(false), &placed);
    let grown = laid_with(&profile_of(true), &placed);
    for (id, drawn) in &before.places {
        assert_eq!(grown.places[id], *drawn, "{id} moved");
    }
    assert_eq!(
        grown.places["s0"],
        Place {
            x: LEFT,
            y: 2000 + BOX.h + UNDER_ROW
        }
    );
    assert_eq!(grown.places["w"].y, grown.places["s0"].y, "straight on");
    assert_eq!(grown.members["s0"].mode, 0, "it lives in Default");
}

/// 16 S99 (D-16-NO-BANDS, new test 2): the map starts at its top left with no title row: the
/// first control at `{LEFT, TOP}`, and an empty chart's next free row is there too. Fails on
/// d30865f7a: the first row was a band title (`LANE_HEAD`, 40) below 0.
#[test]
fn an_empty_profile_starts_at_the_top_left_with_no_title_row() {
    let profile = profile_of(false);
    let laid = laid(&profile);
    assert_eq!(laid.places["s1"], Place { x: LEFT, y: 24 });
    assert_eq!(TOP, 24);
    assert_eq!(Laid::default().next_row(None), Place { x: LEFT, y: TOP });
    // Combat follows on the next rows, no title row between.
    assert_eq!(
        laid.places["s2"],
        Place {
            x: LEFT,
            y: TOP + ROW
        }
    );
    assert_eq!(
        laid.places["s3"],
        Place {
            x: LEFT,
            y: TOP + 2 * ROW
        }
    );
}

/// 16 S100: Tidy Selection puts a box moved far away back on its row beside its control (its
/// block starts at its control box, which Tidy keeps), as a point on the world plane.
#[test]
fn tidy_puts_a_moved_item_back_on_its_row() {
    let profile = profile_of(false);
    let home = laid(&profile);
    let mut placed = saved_of(&home);
    let away = Place {
        x: LEFT + 5 * COLUMN,
        y: home.places["s3"].y + 10,
    };
    placed.insert("vj".to_owned(), away);
    let moved = laid_with(&profile, &placed);
    assert_eq!(moved.places["vj"], away);
    assert_eq!(moved.members["vj"].mode, 0, "a move keeps its mode");
    let tidied = tidy_with(&profile, &placed, Some(&["vj"][..]));
    assert_eq!(tidied, [("vj".to_owned(), home.places["vj"])]);
    assert_eq!(tidied[0].1.y, home.places["s1"].y, "on its control's row");
}

/// 16 S100 (answers 15 a, 17 a; new test 5): after a scramble, Tidy Everything lays the rows out
/// from the top left, Default's then Combat's, one empty row between the modes; a free control
/// box is not moved and nothing is laid over it. Fails on d30865f7a: Combat's block started at
/// its band's top below its title (`LANE_HEAD`), with no empty row.
#[test]
fn tidy_everything_lays_modes_out_in_order_from_the_top_left() {
    let profile = profile_of(false);
    let free = format!("free/{DEV}/button/5/Combat");
    let mut placed = HashMap::from([
        ("s1".to_owned(), Place { x: 900, y: 3000 }),
        ("vj".to_owned(), Place { x: 40, y: 2500 }),
        ("s2".to_owned(), Place { x: 1300, y: 10 }),
        ("x".to_owned(), Place { x: 2000, y: 2000 }),
        ("s3".to_owned(), Place { x: 7, y: 7 }),
        ("y".to_owned(), Place { x: 500, y: 900 }),
    ]);
    // The free box sits where Combat's first row goes (after Default's row and the empty row).
    let on_combat = Place {
        x: LEFT,
        y: TOP + 2 * ROW,
    };
    placed.insert(free.clone(), on_combat);
    let tidied: HashMap<BoxId, Place> = tidy_with(&profile, &placed, None).into_iter().collect();
    assert!(!tidied.contains_key(&free), "the free box stays");
    assert_eq!(tidied["s1"], Place { x: LEFT, y: TOP });
    assert_eq!(
        tidied["vj"],
        Place {
            x: LEFT + 3 * COLUMN,
            y: TOP
        }
    );
    assert_eq!(
        tidied["s2"],
        Place {
            x: LEFT,
            y: TOP + 3 * ROW
        },
        "past the free box"
    );
    assert_eq!(
        tidied["x"],
        Place {
            x: LEFT + 3 * COLUMN,
            y: TOP + 3 * ROW
        }
    );
    assert_eq!(
        tidied["s3"],
        Place {
            x: LEFT,
            y: TOP + 4 * ROW
        }
    );
    assert_eq!(
        tidied["y"],
        Place {
            x: LEFT + 3 * COLUMN,
            y: TOP + 4 * ROW
        }
    );
}

/// 16 S100 (answer 15 a; new test 6): Tidy Selection lines the selected items up in rows from
/// the top left of where they are drawn now, moving nothing else. Fails on d30865f7a: the
/// selection went back to its band's rows.
#[test]
fn tidy_selection_lines_up_from_the_selections_top_left() {
    let profile = profile_of(false);
    let first = laid(&profile);
    let mut placed = saved_of(&first);
    for (id, at) in [
        ("s2", (900, 700)),
        ("x", (1500, 650)),
        ("s3", (1000, 900)),
        ("y", (300, 1000)),
    ] {
        placed.insert(id.to_owned(), Place { x: at.0, y: at.1 });
    }
    let which = ["s2", "x", "s3", "y"];
    let tidied: HashMap<BoxId, Place> = tidy_with(&profile, &placed, Some(&which[..]))
        .into_iter()
        .collect();
    let corner = Place { x: 300, y: 650 };
    assert_eq!(tidied["s2"], corner);
    assert_eq!(
        tidied["x"],
        Place {
            x: 300 + 3 * COLUMN,
            y: 650
        }
    );
    assert_eq!(
        tidied["s3"],
        Place {
            x: 300,
            y: 650 + ROW
        }
    );
    assert_eq!(
        tidied["y"],
        Place {
            x: 300 + 3 * COLUMN,
            y: 650 + ROW
        }
    );
    assert!(
        !tidied.contains_key("s1") && !tidied.contains_key("vj"),
        "nothing else moves"
    );
}

/// 16 S63, S121 (D-16-NO-BANDS, new test 8): the view of one control draws its unplaced boxes
/// where the view of everything draws them (one path: everything laid out, the rest left out).
/// A guard, not a proof: its main check passes on d30865f7a too (the shared `Bands`); only its
/// case line does not (there s3 stays in its band whatever s2 does).
#[test]
fn a_view_of_one_control_draws_its_unplaced_boxes_where_everything_does() {
    let profile = profile_of(false);
    let first = laid(&profile);
    let mut placed = HashMap::new();
    placed.insert("s2".to_owned(), Place { x: 700, y: 1200 });
    let world = laid_with(&profile, &placed);
    let graph = FlowGraph::of(&profile);
    let lanes = lanes_of(&profile);
    let one = lay_out(&LayoutInput {
        graph: &graph,
        modes: &profile.modes,
        shown: Shown::Control {
            device: DEV.to_owned(),
            control: "button 3".to_owned(),
        },
        placed: &placed,
        lanes: &lanes,
        heights: &HashMap::new(),
        sizes: &HashMap::new(),
        central: &[],
        grid: None,
        preset: Preset::LeftToRight,
        unbound: false,
    });
    let mut ids: Vec<&str> = one.places.keys().map(String::as_str).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["s3", "y"]);
    for id in ids {
        assert_eq!(one.places[id], world.places[id], "{id}");
    }
    assert_ne!(
        world.places["s3"], first.places["s3"],
        "the case moves s3 below s2"
    );
}

/// 16 S99, S100: a place kept for an item the profile no longer has covers nothing (the model
/// keeps a deleted item's first place, `ProfileModel::first_places`, so its Undo brings it back
/// there): a binding or a box since deleted, the chip of a mode that draws none, a chip of a mode
/// that is gone. Default's Button 1 is laid out on the first row past each.
#[test]
fn a_place_kept_for_an_item_the_profile_no_longer_has_covers_nothing() {
    let profile = profile_of(false);
    let home = laid(&profile).places["s1"];
    for gone in ["s9", "w", "inherited/Default", "inherited/Gone"] {
        let placed = HashMap::from([(gone.to_owned(), home)]);
        assert_eq!(
            laid_with(&profile, &placed).places["s1"],
            home,
            "{gone} covered it"
        );
    }
}

/// 16 S121 (D-16-WORLD-CANVAS, D-16-NO-BANDS): a row's hover picture is the view of everything
/// with the rest left out, one world: Combat's Button 3, its control box placed where the chart
/// drew it and its box with no place, keeps them straight on one row, each where the view of
/// everything draws it.
#[test]
fn a_hover_picture_draws_placed_and_unplaced_boxes_in_one_frame() {
    let profile = profile_of(false);
    let world = laid(&profile);
    let placed = HashMap::from([("s3".to_owned(), world.places["s3"])]);
    let graph = FlowGraph::of(&profile);
    let lanes = lanes_of(&profile);
    let input = LayoutInput {
        graph: &graph,
        modes: &profile.modes,
        shown: Shown::Binding {
            start: "s3".to_owned(),
        },
        placed: &placed,
        lanes: &lanes,
        heights: &HashMap::new(),
        sizes: &HashMap::new(),
        central: &[],
        grid: None,
        preset: Preset::LeftToRight,
        unbound: false,
    };
    let hover = lay_out(&input);
    assert_eq!(hover.places["s3"], world.places["s3"]);
    assert_eq!(hover.places["y"], world.places["y"], "one frame");
    assert_eq!(hover.places["y"].y, hover.places["s3"].y, "straight on");
    assert_eq!(hover.places.len(), 2);
}

/// 16 S100 (D-16-FREE-CONTROL: Tidy leaves free boxes where they are): Tidy Everything lays
/// nothing over a free control box. Default's Button 1, moved away, goes back to the first row
/// that the free box (on its old cell) leaves free, and the free box gets no place from Tidy.
#[test]
fn tidy_everything_lays_nothing_over_a_free_control_box() {
    let profile = profile_of(false);
    let home = laid(&profile).places["s1"];
    let free = format!("free/{DEV}/button/5/Default");
    let mut placed = places_of(&profile);
    placed.insert(free.clone(), home);
    placed.insert("s1".to_owned(), Place { x: LEFT, y: 5000 });
    let tidied: HashMap<BoxId, Place> = tidy_with(&profile, &placed, None).into_iter().collect();
    assert!(
        !tidied.contains_key(&free),
        "the free box stays where it is"
    );
    let s1 = tidied["s1"];
    assert_eq!(s1.x, LEFT);
    assert!(
        s1.y >= home.y + BOX.h,
        "Button 1 is laid over the free box at {s1:?}"
    );
}

/// 16 S340 (LEAD ADDENDUM 1, Q1 a): a first place on the grid is each coordinate rounded UP to
/// the grid's next line (a point on a line stays; a negative one too), so a new row never lands
/// over the one above; no grid (Snap to Grid off) or a size under 1 changes nothing; and
/// `next_row` takes the grid. Fails to build on d30865f7a: there is no `snap_up` or `next_row`.
#[test]
fn a_first_place_rounds_up_to_the_grid() {
    let at = |x: i32, y: i32| Place { x, y };
    assert_eq!(snap_up(at(24, 132), Some(16)), at(32, 144));
    assert_eq!(snap_up(at(32, 144), Some(16)), at(32, 144));
    assert_eq!(snap_up(at(-5, -17), Some(8)), at(0, -16));
    assert_eq!(snap_up(at(24, 133), Some(1)), at(24, 133));
    assert_eq!(snap_up(at(24, 133), None), at(24, 133));
    assert_eq!(snap_up(at(24, 133), Some(0)), at(24, 133));
    let laid = laid(&profile_of(false));
    let row = laid.next_row(None);
    assert_eq!(row, at(LEFT, TOP + 2 * ROW + BOX.h + UNDER_ROW));
    assert_eq!(laid.next_row(Some(48)), snap_up(row, Some(48)));
}
