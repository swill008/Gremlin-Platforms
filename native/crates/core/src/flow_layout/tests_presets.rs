// SPDX-License-Identifier: GPL-3.0-only

//! The four layouts and what they give (63 a, 65 a): Left to Right, Top to Bottom, Bands by Mode
//! and Bands by Device. Old code: `Preset`, `lay_out_preset`, `BandKind` and `LayoutInput`'s
//! `preset` do not exist, so none of these builds on the base (each test says what it holds).

use std::collections::HashMap;

use super::*;
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

fn button(device: &str, n: u32, mode: &str, starts: &[(&str, &[&str])]) -> String {
    let bindings: String = starts
        .iter()
        .map(|(start, to)| {
            let connects: String = to
                .iter()
                .map(|to| format!(r#"<connect id="{start}-{to}" to="{to}"/>"#))
                .collect();
            format!(r#"<binding id="{start}"><behavior>button</behavior>{connects}</binding>"#)
        })
        .collect();
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>{mode}</mode>\
         <input-id>{n}</input-id>{bindings}</input>"
    )
}

fn node(id: &str, kind: &str, outs: &[(&str, &str)]) -> String {
    let connects: String = outs
        .iter()
        .map(|(point, to)| format!(r#"<connect id="{id}-{to}" point="{point}" to="{to}"/>"#))
        .collect();
    format!(r#"<action id="{id}" type="{kind}">{connects}</action>"#)
}

fn profile(inputs: &[String], boxes: &[String], modes: &str) -> Profile {
    read(&format!(
        r#"<profile version="17"><inputs>{}</inputs><library>{}</library><modes>{modes}</modes></profile>"#,
        inputs.concat(),
        boxes.concat()
    ))
    .unwrap()
}

const TWO_MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;

struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
    heights: HashMap<BoxId, i32>,
    sizes: HashMap<BoxId, crate::flow::SavedSize>,
}

impl Chart {
    fn new(profile: Profile) -> Self {
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            heights: HashMap::new(),
            sizes: HashMap::new(),
            profile,
        }
    }

    fn input(&self, preset: Preset) -> LayoutInput<'_> {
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
            preset,
            unbound: false,
        }
    }
}

fn at(laid: &Laid, id: &str) -> Place {
    *laid
        .places
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn saved(places: &[(BoxId, Place)], id: &str) -> Place {
    places
        .iter()
        .find(|(item, _)| item == id)
        .unwrap_or_else(|| panic!("{id} has no place"))
        .1
}

/// Button 1: s1 into a Tempo; its short way to `a`, its long way to `b`, which goes on to `c`.
fn tempo_chart() -> Chart {
    Chart::new(profile(
        &[button(DEV, 1, "Default", &[("s1", &["t"])])],
        &[
            node("t", "tempo", &[("short", "a"), ("long", "b")]),
            node("a", "map-to-vjoy", &[]),
            node("b", "smart-toggle", &[("out", "c")]),
            node("c", "map-to-vjoy", &[]),
        ],
        TWO_MODES,
    ))
}

/// Two bindings of two devices in two modes, in the profile's order: DEV Default (s1),
/// OTHER Default (s2), DEV Combat (s3).
fn banded_chart() -> Chart {
    Chart::new(profile(
        &[
            button(DEV, 1, "Default", &[("s1", &["a"])]),
            button(OTHER, 1, "Default", &[("s2", &["b"])]),
            button(DEV, 2, "Combat", &[("s3", &["c"])]),
        ],
        &[
            node("a", "map-to-vjoy", &[]),
            node("b", "map-to-vjoy", &[]),
            node("c", "map-to-vjoy", &[]),
        ],
        TWO_MODES,
    ))
}

/// The rectangle an item is drawn in, a start with its gates.
fn rect(laid: &Laid, id: &str) -> (i32, i32, i32, i32) {
    let place = at(laid, id);
    let size = laid.size_of(id);
    let (mut right, mut bottom) = (place.x + size.w, place.y + size.h);
    if let Some((mode, claim)) = laid.gates.get(id) {
        for (gate, p) in [(Gate::Mode, mode), (Gate::Claim, claim)] {
            let s = laid.size_of(&flow::gate_id(id, gate));
            right = right.max(p.x + s.w);
            bottom = bottom.max(p.y + s.h);
        }
    }
    (place.x, place.y, right - place.x, bottom - place.y)
}

fn inside(band: &Band, r: (i32, i32, i32, i32)) -> bool {
    let b = band.rect;
    r.0 >= b.0 && r.1 >= b.1 && r.0 + r.2 <= b.0 + b.2 && r.1 + r.3 <= b.1 + b.3
}

fn apart(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
}

/// The chart drawn once the layout's places are saved.
fn after(chart: &Chart, preset: Preset, places: &[(BoxId, Place)]) -> Laid {
    let mut placed = chart.placed.clone();
    for (id, p) in places {
        placed.insert(id.clone(), *p);
    }
    lay_out(&LayoutInput {
        placed: &placed,
        ..chart.input(preset)
    })
}

#[test]
fn presets_are_named_by_their_option_values() {
    // Old code: no `Preset`. The keys are the option's `valid_options` (contract 2.1).
    let keys: Vec<&str> = Preset::ALL.iter().map(|p| p.key()).collect();
    assert_eq!(
        keys,
        [
            "left-to-right",
            "top-to-bottom",
            "bands-by-mode",
            "bands-by-device"
        ]
    );
    for preset in Preset::ALL {
        assert_eq!(Preset::of_key(preset.key()), Some(preset));
    }
    assert_eq!(Preset::of_key("sideways"), None);
    assert_eq!(Preset::default(), Preset::LeftToRight);
    assert_eq!(Preset::BandsByDevice.label(), "Bands by Device");
}

#[test]
fn left_to_right_is_tidy_with_no_bands() {
    // Old code: no `lay_out_preset`. Left to Right is today's Tidy.
    let chart = tempo_chart();
    let input = chart.input(Preset::LeftToRight);
    let (places, bands) = lay_out_preset(&input, None);
    assert_eq!(places, tidy(&input, None));
    assert!(bands.is_empty());
}

#[test]
fn top_to_bottom_puts_the_control_on_top_and_depth_going_down() {
    // Old code: `preset` is ignored, so s1, t and b would sit in one row.
    let chart = tempo_chart();
    let (places, bands) = lay_out_preset(&chart.input(Preset::TopToBottom), None);
    assert!(bands.is_empty());
    let laid = after(&chart, Preset::TopToBottom, &places);
    let (s1, t, a, b, c) = (
        at(&laid, "s1"),
        at(&laid, "t"),
        at(&laid, "a"),
        at(&laid, "b"),
        at(&laid, "c"),
    );
    assert_eq!(s1.x, t.x, "the first box is straight under the control");
    assert!(t.y > s1.y && a.y > t.y && b.y == a.y && c.y > b.y);
    assert_eq!(c.x, b.x);
}

#[test]
fn top_to_bottom_gives_each_way_out_a_column() {
    // Old code: ways out go on new rows below, not new columns.
    let chart = tempo_chart();
    let (places, _) = lay_out_preset(&chart.input(Preset::TopToBottom), None);
    let laid = after(&chart, Preset::TopToBottom, &places);
    assert_eq!(
        at(&laid, "a").x,
        at(&laid, "s1").x,
        "the first way goes straight down"
    );
    assert!(
        at(&laid, "b").x > at(&laid, "a").x + BOX.w,
        "the second way is a column to the right"
    );
}

#[test]
fn top_to_bottom_stands_blocks_side_by_side() {
    // Old code: blocks go on the next row below the one before.
    let chart = banded_chart();
    let (places, _) = lay_out_preset(&chart.input(Preset::TopToBottom), None);
    let laid = after(&chart, Preset::TopToBottom, &places);
    let (s1, s2, s3) = (rect(&laid, "s1"), rect(&laid, "s2"), rect(&laid, "s3"));
    assert_eq!(s1.1, s2.1, "the controls of Default are on the top row");
    // Combat inherits Default, so its chip stands on top of its block.
    let chip = laid.modes[1].inherited_place.expect("a chip");
    assert_eq!(
        (chip.y, s3.1),
        (s1.1, s1.1 + ROW),
        "the chip is on top, the control under it"
    );
    assert_eq!(chip.x, s3.0);
    assert!(
        s2.0 >= s1.0 + s1.2 && s3.0 >= s2.0 + s2.2,
        "each block is to the right of the one before"
    );
}

#[test]
fn the_first_layout_follows_top_to_bottom_but_never_moves_a_placed_item() {
    // Old code: no preset. New items with no place take the shape; an item with a place stays.
    let mut chart = tempo_chart();
    chart.placed.insert("s1".into(), Place { x: 600, y: 400 });
    chart.placed.insert("t".into(), Place { x: 1000, y: 400 });
    let laid = lay_out(&chart.input(Preset::TopToBottom));
    assert_eq!(at(&laid, "s1"), Place { x: 600, y: 400 });
    assert_eq!(at(&laid, "t"), Place { x: 1000, y: 400 });
}

#[test]
fn tidy_follows_the_preset() {
    // Old code: Tidy is always Left to Right (answer 2 a: Tidy follows Default Layout).
    let chart = tempo_chart();
    let ltr = tidy(&chart.input(Preset::LeftToRight), None);
    let ttb = tidy(&chart.input(Preset::TopToBottom), None);
    assert_ne!(ltr, ttb);
    assert_eq!(saved(&ltr, "s1").y, saved(&ltr, "t").y);
    assert!(saved(&ttb, "t").y > saved(&ttb, "s1").y);
}

#[test]
fn bands_by_mode_frames_each_mode_in_manage_modes_order() {
    // Old code: no bands.
    let chart = banded_chart();
    let (places, bands) = lay_out_preset(&chart.input(Preset::BandsByMode), None);
    let labels: Vec<&str> = bands.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, ["Default", "Combat"]);
    assert!(bands.iter().all(|b| b.band == BandKind::Mode));
    let laid = after(&chart, Preset::BandsByMode, &places);
    assert!(inside(&bands[0], rect(&laid, "s1")) && inside(&bands[0], rect(&laid, "a")));
    assert!(inside(&bands[0], rect(&laid, "s2")) && inside(&bands[0], rect(&laid, "b")));
    assert!(inside(&bands[1], rect(&laid, "s3")) && inside(&bands[1], rect(&laid, "c")));
    assert!(
        apart(bands[0].rect, bands[1].rect),
        "the bands do not overlap"
    );
    assert!(
        bands[1].rect.1 > bands[0].rect.1,
        "the second mode is below the first"
    );
}

#[test]
fn bands_by_device_groups_a_devices_bindings_in_one_band() {
    // Old code: no bands. The walk's order is s1 (DEV), s2 (OTHER), s3 (DEV): DEV's two are
    // brought together under one frame, OTHER's is the second band.
    let chart = banded_chart();
    let (places, bands) = lay_out_preset(&chart.input(Preset::BandsByDevice), None);
    assert!(bands.iter().all(|b| b.band == BandKind::Device));
    let labels: Vec<&str> = bands.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(labels, [DEV, OTHER]);
    let laid = after(&chart, Preset::BandsByDevice, &places);
    assert!(inside(&bands[0], rect(&laid, "s1")) && inside(&bands[0], rect(&laid, "a")));
    assert!(inside(&bands[0], rect(&laid, "s3")) && inside(&bands[0], rect(&laid, "c")));
    assert!(inside(&bands[1], rect(&laid, "s2")) && inside(&bands[1], rect(&laid, "b")));
    assert!(apart(bands[0].rect, bands[1].rect));
    assert!(
        apart(rect(&laid, "s1"), rect(&laid, "s3")),
        "stacked blocks never overlap"
    );
}

#[test]
fn a_layout_of_named_items_leaves_the_others_alone() {
    // Old code: no `lay_out_preset`. With `which`, only the named items get places.
    let chart = banded_chart();
    let (places, _) = lay_out_preset(&chart.input(Preset::BandsByMode), Some(&["s1", "a"]));
    assert!(places
        .iter()
        .all(|(id, _)| id == "s1" || id == "a" || id.starts_with("s1/")));
}

#[test]
fn a_band_frame_is_saved_with_its_kind() {
    // Old code: `Frame` has no `band`.
    let frame = |band| crate::flow::frames::Frame {
        id: "f1".into(),
        label: "Default".into(),
        x: 0,
        y: 0,
        width: 400,
        height: 300,
        band,
    };
    for band in [Some(BandKind::Mode), Some(BandKind::Device), None] {
        let section = crate::flow::frames::frames_element(&[frame(band)]).unwrap();
        let read = crate::flow::frames::frames_of(std::iter::once(&section));
        assert_eq!(read, vec![frame(band)]);
    }
    assert_eq!(BandKind::of_key("device"), Some(BandKind::Device));
    assert_eq!(BandKind::of_key("other"), None);
}
