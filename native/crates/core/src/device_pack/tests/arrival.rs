// SPDX-License-Identifier: GPL-3.0-only

//! Places that come from another profile (16 S97; 08 S148; D-16-WORLD-CANVAS, "2a, 3a" question
//! 2 a) restated by D-16-NO-BANDS): a Device Pack's and a Device Library configuration's boxes,
//! starts and free control boxes keep their shape and land as one block on the first free rows
//! below everything here, its left on the left edge, never over an item with a place. A restore and a pack's Restore Import keep every
//! point as it was saved. A child of `tests`, for its rig.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use super::*;
use crate::flow::xml::place_of;
use crate::flow::Place;
use crate::flow_layout::{
    lanes_of, lay_out, places_of, LayoutInput, Shown, BOX, LEFT, TOP, UNDER_ROW,
};
use crate::library_copy::{Choices, Onto, PackPort};
use std::fs;

const OTHER: &str = "22222222-2222-2222-2222-222222222222";

/// A profile with Default and Combat whose Combat mode already has a start (Button 5 of another
/// stick, no place: laid out on the map's first row) and nothing placed anywhere.
fn target() -> ProfileModel {
    ProfileModel::load(
        &format!(
            "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
             <modes><mode>Default</mode><mode>Combat</mode></modes>\
             <inputs><input><device-id>{OTHER}</device-id><input-type>button</input-type>\
             <mode>Combat</mode><input-id>5</input-id>\
             <binding id=\"eeeeeeee-0000-4000-8000-0000000000e1\"><behavior>button</behavior>\
             </binding></input></inputs><library/></profile>"
        ),
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// The y of the next free row below everything in the view of everything (`Laid::next_row`).
fn next_free_row(profile: &ProfileModel) -> i32 {
    let doc = profile.document();
    let graph = crate::flow::FlowGraph::of(doc);
    let placed = places_of(doc);
    let lanes = lanes_of(doc);
    let laid = lay_out(&LayoutInput {
        graph: &graph,
        modes: profile.mode_list(),
        shown: Shown::Everything,
        placed: &placed,
        lanes: &lanes,
        heights: &Default::default(),
        sizes: &Default::default(),
        central: &[],
        grid: None,
        preset: crate::flow_layout::Preset::LeftToRight,
        unbound: false,
    });
    laid.next_row(None).y
}

/// The wires of one Combat control: its start leads to a Smart Toggle at (40, 2000) and on to a
/// Map to vJoy at (400, 1940), far below this profile's items; `free` is a free
/// control box of the stick (button 3) at that point.
fn combat_wires(free: Option<(i64, i64)>) -> String {
    let toggle = WIRE_ACTION.replace(
        "<place x=\"40\" y=\"120\"/>",
        "<place x=\"40\" y=\"2000\"/>",
    );
    let child = WIRE_CHILD.replace("</action>", "<place x=\"400\" y=\"1940\"/></action>");
    let mut mode = serde_json::json!({
        "name": "Combat",
        "inputs": [input_block("button", 1, "Combat", "97b77b40-07d8-11f0-8028-444553540000")],
    });
    if let Some((x, y)) = free {
        mode["free"] = serde_json::json!([{"inputType": "button", "inputId": "3", "x": x, "y": y}]);
    }
    serde_json::json!({
        "modes": [mode],
        "actions": [toggle, child],
        "tree": {"Combat": ""},
    })
    .to_string()
}

fn box_place(profile: &ProfileModel, kind: &str) -> Place {
    let found: Vec<Place> = profile
        .library()
        .iter()
        .filter(|a| a.attribute("type") == Some(kind))
        .filter_map(place_of)
        .collect();
    assert_eq!(found.len(), 1, "one {kind} with a place: {found:?}");
    found[0]
}

/// 16 S97, 08 S148 (question 2 a, D-16-NO-BANDS): a Device Pack's boxes arrive as one block,
/// with the same offsets between them, its left on the left edge and its top on the next free
/// row below everything here (the Combat start already on the first row), though the file had
/// them far below. Fails on d30865f7a: the block went to the first free row of Combat's band
/// and kept the file's x.
#[test]
fn a_device_pack_lands_its_block_below_everything_from_the_left_edge() {
    let pack = simple_pack(SIMPLE_MODULE, &combat_wires(None));
    let mut profile = target();
    assert_eq!(next_free_row(&profile), TOP + BOX.h + UNDER_ROW);
    let top = next_free_row(&profile);
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let out = PackImport::new(&store, &NoWorld).apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Combat"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let toggle = box_place(&profile, "smart-toggle");
    let vjoy = box_place(&profile, "map-to-vjoy");
    // The vJoy box is the block's top, the toggle its left.
    assert_eq!(toggle.x, LEFT, "{toggle:?} {vjoy:?}");
    assert_eq!(vjoy.y, top, "{toggle:?} {vjoy:?}");
    // The same offsets as in the file: the toggle 60 below and 360 to the left of the vJoy box.
    assert_eq!(
        (toggle.x - vjoy.x, toggle.y - vjoy.y),
        (40 - 400, 2000 - 1940),
        "{toggle:?} {vjoy:?}"
    );
}

/// 16 S97, 08 S148 (question 2 a, D-16-NO-BANDS): a Device Library configuration (the Library's
/// port) lands the same way, and its free control box moves with the block: the free box is the
/// block's top here (y 1900), the toggle its left, and every offset is kept. Fails on
/// d30865f7a: the block went to Combat's band's second row with the file's x.
#[test]
fn a_library_configuration_lands_its_boxes_and_free_control_box_as_one_block() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let file = dir.0.join("combat.gmap");
    fs::write(
        &file,
        simple_pack(SIMPLE_MODULE, &combat_wires(Some((700, 1900)))),
    )
    .unwrap();
    let mut profile = target();
    let top = next_free_row(&profile);
    let choices = Choices::default();
    let onto = Onto {
        guid: RIGHT,
        choices: &choices,
        keep_links: true,
        keep_places: false,
    };
    let port: &dyn PackPort = &imp;
    let applied = port.apply(
        &file.to_string_lossy(),
        "Right stick",
        &["wire:Combat".to_owned()],
        Some(&mut profile),
        false,
        &onto,
    );
    assert!(applied.ok, "{}", applied.error);
    let free = &profile.document().free_controls;
    assert_eq!(free.len(), 1, "{}", profile.xml_text());
    let dx = LEFT - 40;
    assert_eq!(
        free[0].place,
        Place {
            x: 700 + dx,
            y: top
        },
        "{free:?}"
    );
    assert_eq!(
        box_place(&profile, "map-to-vjoy"),
        Place {
            x: 400 + dx,
            y: top + 40
        }
    );
    assert_eq!(
        box_place(&profile, "smart-toggle"),
        Place {
            x: LEFT,
            y: top + 100
        }
    );
}

/// The `<input>` text of Button `n` of the other stick in `mode`, its binding placed at (x, y).
fn placed_input(n: u32, mode: &str, start: &str, x: i32, y: i32) -> String {
    format!(
        "<input><device-id>{OTHER}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <place x=\"{x}\" y=\"{y}\"/></binding></input>"
    )
}

/// 16 S97, 08 S148 (D-16-NO-BANDS, Q4): items from another profile of two modes keep their
/// shape together, Default's and Combat's offsets as they came, and land as one block, its top
/// on the next free row below everything here and its left on the left edge. Fails on
/// d30865f7a (pf9/world2's rule): each mode's items moved separately into their own band's first
/// free row, so the offset between them changed.
#[test]
fn items_from_another_profile_land_as_one_block_below_everything() {
    let profile = target();
    let top = next_free_row(&profile);
    let inputs = [
        placed_input(
            7,
            "Default",
            "aaaaaaaa-0000-4000-8000-0000000000a7",
            300,
            3000,
        ),
        placed_input(
            8,
            "Combat",
            "aaaaaaaa-0000-4000-8000-0000000000a8",
            100,
            3200,
        ),
    ];
    let (moved, _) = profile.place_arrivals(&inputs, &[], &mut []).unwrap();
    let at = |text: &str| {
        let el = crate::profile_xml::parse_element(text).unwrap();
        let binding = el.elements().find(|e| e.tag == "binding").unwrap();
        place_of(binding).unwrap()
    };
    let (default, combat) = (at(&moved[0]), at(&moved[1]));
    assert_eq!(
        combat,
        Place {
            x: LEFT,
            y: top + 200
        },
        "{default:?} {combat:?}"
    );
    assert_eq!(
        default,
        Place {
            x: LEFT + 200,
            y: top
        },
        "{default:?} {combat:?}"
    );
}

/// 16 S340 (LEAD ADDENDUM 1, Q1 a): while Snap to Grid is on, the block's top left lands on the
/// grid, rounded up to its next line, so it never meets the row above. Fails to build on
/// d30865f7a: the profile has no `new_item_grid`.
#[test]
fn an_import_block_lands_on_the_grid_while_snap_to_grid_is_on() {
    let mut profile = target();
    let top = next_free_row(&profile);
    profile.set_new_item_grid(Some(16));
    let inputs = [placed_input(
        7,
        "Default",
        "aaaaaaaa-0000-4000-8000-0000000000a7",
        300,
        3000,
    )];
    let (moved, _) = profile.place_arrivals(&inputs, &[], &mut []).unwrap();
    let el = crate::profile_xml::parse_element(&moved[0]).unwrap();
    let at = place_of(el.elements().find(|e| e.tag == "binding").unwrap()).unwrap();
    let up = |v: i32| (v + 15).div_euclid(16) * 16;
    assert_eq!(
        at,
        Place {
            x: up(LEFT),
            y: up(top)
        }
    );
    assert_ne!((at.x, at.y), (LEFT, top), "the case is off the grid");
}

/// 16 S97 (question 2 a: "Restore and a whole-profile import keep their points unchanged"): an
/// input put back from its snapshot (what a History restore and an Undo do) keeps every point as
/// it was saved, though there is room the shift would use. It passes on 8c688a1c9 too:
/// it pins that the shift is for arrivals only.
#[test]
fn a_restore_keeps_the_points_as_they_were_saved() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let pack = simple_pack(SIMPLE_MODULE, &combat_wires(None));
    let mut profile = target();
    let out = PackImport::new(&store, &NoWorld).apply_zip(
        &pack,
        "Right stick",
        &selection(&["wire:Combat"]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let (toggle, vjoy) = (
        box_place(&profile, "smart-toggle"),
        box_place(&profile, "map-to-vjoy"),
    );
    let key = InputKey::new(
        &parse_guid(RIGHT).unwrap(),
        crate::event::InputType::JoystickButton,
        1,
        "Combat",
    );
    let snapshot = profile.input_snapshot(&key).expect("the imported input");
    profile.put_input(&key, None, false).unwrap();
    profile.put_input(&key, Some(&snapshot), false).unwrap();
    assert_eq!(box_place(&profile, "smart-toggle"), toggle);
    assert_eq!(box_place(&profile, "map-to-vjoy"), vjoy);
}

/// 16 S97, 10 S87 (the user, question 36 a: "the Swap's automatic backup puts its boxes back
/// where they were, like a restore"): an import asked to keep its places (Make Active of the
/// program's own autosave, `Selection::keep_places`) puts every box back at the point it was
/// saved at, though the block would land elsewhere. Fails to build on d30865f7a: there is no
/// `keep_places`; the library_store tests (app) are the ones red there.
#[test]
fn make_active_of_an_autosave_keeps_the_saved_places() {
    let pack = simple_pack(SIMPLE_MODULE, &combat_wires(None));
    let mut profile = target();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let keep = Selection {
        keep_places: true,
        ..selection(&["wire:Combat"])
    };
    let out = PackImport::new(&store, &NoWorld).apply_zip(
        &pack,
        "Right stick",
        &keep,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        box_place(&profile, "smart-toggle"),
        Place { x: 40, y: 2000 }
    );
    assert_eq!(
        box_place(&profile, "map-to-vjoy"),
        Place { x: 400, y: 1940 }
    );
}
