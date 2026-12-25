// SPDX-License-Identifier: GPL-3.0-only

//! The layout of the Binding Flow Editor's chart (16 S99-S103, S121), on version 17 profiles
//! written here. Kinds' points come from the registry's frozen table (core's unit tests):
//! Tempo's short then long, a Wait box's and a Smart Toggle's one point. Old code: no layout
//! code exists, so every test here fails to build on it.

use std::collections::HashMap;

use super::*;
use crate::clock::{Clock, SystemClock};
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

/// A button input of `device` in `mode` with its binding starts, each `(start, [box it
/// connects to, in order])`.
fn button_of(device: &str, n: u32, mode: &str, starts: &[(&str, &[&str])]) -> String {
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

fn button(n: u32, mode: &str, starts: &[(&str, &[&str])]) -> String {
    button_of(DEV, n, mode, starts)
}

/// A box with its connections, each `(point, to)`; a connection's id is `<id>-<to>`.
fn node(id: &str, kind: &str, outs: &[(&str, &str)]) -> String {
    let connects: String = outs
        .iter()
        .map(|(point, to)| format!(r#"<connect id="{id}-{to}" point="{point}" to="{to}"/>"#))
        .collect();
    format!(r#"<action id="{id}" type="{kind}">{connects}</action>"#)
}

/// A box nothing reaches, with its `<lane>` (04 S14).
fn lone(id: &str, kind: &str, mode: &str, binding: Option<&str>) -> String {
    let binding = binding
        .map(|b| format!(r#" binding="{b}""#))
        .unwrap_or_default();
    format!(r#"<action id="{id}" type="{kind}"><lane mode="{mode}"{binding}/></action>"#)
}

const TWO_MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;

fn profile(inputs: &[String], boxes: &[String], modes: &str) -> Profile {
    read(&format!(
        r#"<profile version="17"><inputs>{}</inputs><library>{}</library><modes>{modes}</modes></profile>"#,
        inputs.concat(),
        boxes.concat()
    ))
    .unwrap()
}

/// A profile with what a layout reads of it.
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

    fn input(&self, shown: Shown) -> LayoutInput<'_> {
        LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown,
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

    fn laid(&self) -> Laid {
        lay_out(&self.input(Shown::Everything))
    }
}

fn at(laid: &Laid, id: &str) -> Place {
    *laid
        .places
        .get(id)
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn place(x: i32, y: i32) -> Place {
    Place { x, y }
}

/// The places `laid` drew its boxes and starts at, as saved (the model's first places).
fn first_places(laid: &Laid) -> HashMap<BoxId, Place> {
    laid.places
        .iter()
        .map(|(id, drawn)| (id.clone(), laid.saved_place(id, *drawn).unwrap()))
        .collect()
}

/// Button 1: its start s1 into a Tempo; Tempo's short way to a Smart Toggle and on to Map to
/// vJoy, its long way to a Wait box that sends back into the Tempo (a loop through Wait, 16 S24).
fn tempo_chart() -> Chart {
    Chart::new(profile(
        &[button(1, "Default", &[("s1", &["t"])])],
        &[
            node("t", "tempo", &[("short", "st"), ("long", "w")]),
            node("st", "smart-toggle", &[("out", "vj")]),
            node("vj", "map-to-vjoy", &[]),
            node("w", "wait", &[("out", "t")]),
        ],
        "<mode>Default</mode>",
    ))
}

/// 16 S99: "The same profile should always give the same layout". Two reads of one profile,
/// with hash maps of their own, give equal charts, and Tidy answers in the same order.
#[test]
fn the_same_profile_laid_out_twice_gives_equal_places() {
    let make = || {
        Chart::new(profile(
            &[
                button(1, "Default", &[("s1", &["t"]), ("s1b", &["vj"])]),
                button(2, "Combat", &[("s2", &["vj", "st"])]),
            ],
            &[
                node("t", "tempo", &[("short", "st"), ("long", "w")]),
                node("st", "smart-toggle", &[("out", "vj")]),
                node("vj", "map-to-vjoy", &[]),
                node("w", "wait", &[("out", "t")]),
                lone("u", "map-to-vjoy", "Combat", None),
            ],
            TWO_MODES,
        ))
    };
    let (first, second) = (make(), make());
    assert_eq!(first.laid(), second.laid());
    assert_eq!(first.laid(), first.laid());
    assert_eq!(
        tidy(&first.input(Shown::Everything), None),
        tidy(&second.input(Shown::Everything), None)
    );
    assert_eq!(first.laid().places.len(), 8);
}

/// 16 S99: left to right from the top left of the map (D-16-NO-BANDS: no title row): the
/// control, its two gates, then each box by its depth from the control (16 S70: the gates come
/// before the boxes).
#[test]
fn boxes_go_left_to_right_by_depth_from_the_control() {
    let laid = tempo_chart().laid();
    let top = TOP;
    assert_eq!(at(&laid, "s1"), place(LEFT, top));
    assert_eq!(
        laid.gates.get("s1"),
        Some(&(place(LEFT + COLUMN, top), place(LEFT + 2 * COLUMN, top)))
    );
    assert_eq!(at(&laid, "t"), place(LEFT + 3 * COLUMN, top));
    assert_eq!(at(&laid, "st"), place(LEFT + 4 * COLUMN, top));
    assert_eq!(at(&laid, "vj"), place(LEFT + 5 * COLUMN, top));
    assert_eq!(laid.modes.len(), 1);
    assert_eq!(laid.modes[0].mode, "Default");
}

/// 16 S99 "ordered so that connections cross as little as possible": a box's first way out
/// goes straight on; its second starts a row of its own below what the first one drew.
#[test]
fn the_first_way_out_goes_straight_on_and_the_next_starts_a_row_below() {
    let laid = tempo_chart().laid();
    assert_eq!(at(&laid, "st").y, at(&laid, "t").y);
    assert_eq!(at(&laid, "w"), place(LEFT + 4 * COLUMN, TOP + ROW));
    assert_eq!(
        laid.next_row(None),
        place(LEFT, TOP + ROW + BOX.h + UNDER_ROW)
    );
}

/// 16 S79, S24-S26: a Wait loop's return doesn't count for depth (the Tempo stays in the first
/// column after the gates), and a loop with no Wait box neither hangs the layout nor pushes its
/// first box right.
#[test]
fn a_loop_neither_hangs_the_layout_nor_pushes_its_first_box_right() {
    let laid = tempo_chart().laid();
    assert_eq!(at(&laid, "t").x, LEFT + 3 * COLUMN);
    let without_wait = Chart::new(profile(
        &[button(1, "Default", &[("s1", &["a"])])],
        &[
            node("a", "smart-toggle", &[("out", "b")]),
            node("b", "smart-toggle", &[("out", "a")]),
            node("c", "smart-toggle", &[("out", "d")]),
            node("d", "smart-toggle", &[("out", "c")]),
        ],
        "<mode>Default</mode>",
    ));
    let laid = without_wait.laid();
    assert_eq!(at(&laid, "a").x, LEFT + 3 * COLUMN);
    assert_eq!(at(&laid, "b").x, LEFT + 4 * COLUMN);
    // c and d loop with nothing reaching them: drawn once each, on the next row below the
    // binding.
    assert_eq!(at(&laid, "c").x, LEFT + 3 * COLUMN);
    assert_eq!(at(&laid, "d").x, LEFT + 4 * COLUMN);
    assert_eq!(laid.members.get("c").unwrap().binding, None);
    assert_eq!(at(&laid, "c").y, TOP + ROW);
}

/// 16 S99, S121, S79 (D-3): a loop through a Wait box (w -> sm -> w, and sm on to vj) is drawn
/// whole in its binding's band wherever its binding enters it, in all three views: entered
/// before the Wait box, at sm, and at the Wait box, w; each box by its depth along the way in.
/// Fails on the old code for the entry at w: the walk skipped `loop_returns` (here w -> sm, the
/// connection that leaves the Wait box), so sm and vj were not drawn in the control's and the
/// hover's views, and were put in the lane's rest rows, with no binding, in the view of
/// everything.
#[test]
fn a_wait_loop_is_drawn_whole_wherever_its_binding_enters_it() {
    for (entry, columns) in [
        ("sm", [("sm", 3), ("w", 4), ("vj", 4)]),
        ("w", [("w", 3), ("sm", 4), ("vj", 5)]),
    ] {
        let chart = Chart::new(profile(
            &[button(1, "Default", &[("s1", &[entry])])],
            &[
                node("w", "wait", &[("out", "sm")]),
                node("sm", "smart-toggle", &[("out", "w"), ("out", "vj")]),
                node("vj", "map-to-vjoy", &[]),
            ],
            "<mode>Default</mode>",
        ));
        let views = [
            Shown::Everything,
            Shown::Control {
                device: DEV.to_owned(),
                control: "button 1".to_owned(),
            },
            Shown::Binding {
                start: "s1".to_owned(),
            },
        ];
        for shown in views {
            let laid = lay_out(&chart.input(shown.clone()));
            assert_eq!(laid.places.len(), 4, "entered at {entry}, {shown:?}");
            for (id, column) in columns {
                let member = laid
                    .members
                    .get(id)
                    .unwrap_or_else(|| panic!("{id} is not drawn (entered at {entry}, {shown:?})"));
                assert_eq!(
                    (member.mode, member.binding.as_deref()),
                    (0, Some("s1")),
                    "{id}, entered at {entry}, {shown:?}"
                );
                assert_eq!(
                    at(&laid, id).x,
                    LEFT + column * COLUMN,
                    "{id}, entered at {entry}, {shown:?}"
                );
            }
        }
    }
}

/// 16 S96, S99: a box with a saved place keeps it, and the boxes laid out round it stay where
/// they were first laid out (their first places, which the profile's model keeps; D-16-NO-BANDS:
/// a block with no place at all goes below the lowest item).
#[test]
fn a_placed_box_keeps_its_place_and_the_others_stay() {
    let mut chart = tempo_chart();
    let before = chart.laid();
    chart.placed = first_places(&before);
    let dropped = place(at(&before, "st").x + 40, at(&before, "st").y + 10);
    let saved = before.saved_place("st", dropped).unwrap();
    chart.placed.insert("st".to_owned(), saved);
    let after = chart.laid();
    assert_eq!(at(&after, "st"), dropped);
    for id in ["s1", "t", "vj", "w"] {
        assert_eq!(at(&after, id), at(&before, id), "{id} moved");
    }
    // Dropped where the Wait box was (the Wait box with no place of its own), it takes that
    // place, and no box is laid over it.
    let onto = before.saved_place("st", at(&before, "w")).unwrap();
    chart.placed.insert("st".to_owned(), onto);
    chart.placed.remove("w");
    let over = chart.laid();
    assert_eq!(at(&over, "st"), at(&before, "w"));
    for id in ["s1", "t", "vj", "w"] {
        assert_ne!(
            at(&over, id),
            at(&over, "st"),
            "{id} is laid over the moved box"
        );
    }
}

/// 16 S96, S99 (D-16-WORLD-CANVAS): a saved place is a point on the world plane: when a binding
/// above it gets another row, the moved box stays at its world point while its control, which
/// has no place, is laid out a row lower (the name is from the band-relative places, kept while
/// page 16's section 11 tags it), and the view of its control alone draws it at the same point.
/// Fails on the old code: the place was measured from its binding's band, so the box went down
/// a row with it.
#[test]
fn a_moved_box_keeps_its_place_beside_its_control_when_a_binding_above_grows() {
    let with = |above: &[&str]| {
        let mut boxes: Vec<String> = above
            .iter()
            .map(|id| node(id, "map-to-vjoy", &[]))
            .collect();
        boxes.push(node("t", "tempo", &[("short", "st")]));
        boxes.push(node("st", "smart-toggle", &[]));
        let mut chart = Chart::new(profile(
            &[
                button(1, "Default", &[("s0", above)]),
                button(2, "Default", &[("s1", &["t"])]),
            ],
            &boxes,
            "<mode>Default</mode>",
        ));
        chart
            .placed
            .insert("st".to_owned(), place(LEFT + 5 * COLUMN, 637));
        chart
    };
    let small = with(&["a"]).laid();
    let grown = with(&["a", "b"]).laid();
    assert_eq!(at(&grown, "s1").y - at(&small, "s1").y, ROW);
    assert_eq!(at(&small, "st"), place(LEFT + 5 * COLUMN, 637));
    assert_eq!(at(&grown, "st"), at(&small, "st"), "the moved box moved");
    let chart = with(&["a", "b"]);
    let alone = lay_out(&chart.input(Shown::Control {
        device: DEV.to_owned(),
        control: "button 2".to_owned(),
    }));
    assert_eq!(at(&alone, "st"), at(&grown, "st"));
    assert_eq!(at(&alone, "s1"), at(&grown, "s1"));
}

/// 16 S100: Tidy Selection answers places for the selected boxes only; the other moved box
/// keeps its saved place, and the selected box goes back beside its control.
#[test]
fn tidy_selection_moves_only_the_selected() {
    let mut chart = tempo_chart();
    let fresh = chart.laid();
    chart.placed = first_places(&fresh);
    chart.placed.insert("st".to_owned(), place(3000, 900));
    chart.placed.insert("vj".to_owned(), place(3400, 1200));
    let tidied = tidy(&chart.input(Shown::Everything), Some(&["st"][..]));
    assert_eq!(tidied.len(), 1);
    assert_eq!(tidied[0].0, "st");
    assert_eq!(Some(tidied[0].1), fresh.saved_place("st", at(&fresh, "st")));
    assert_eq!(chart.placed.get("vj"), Some(&place(3400, 1200)));
    assert!(tidy(&chart.input(Shown::Everything), Some(&["missing"][..])).is_empty());
}

/// 16 S100: Tidy Everything answers a saved place for every shown box, start and gate (each
/// gate at its home after its start, D-16-MOVE-ANY), and with them saved the chart is drawn as
/// the automatic layout draws it.
#[test]
fn tidy_everything_saves_places_that_draw_the_automatic_layout() {
    let mut chart = tempo_chart();
    let automatic = chart.laid();
    chart.placed.insert("t".to_owned(), place(5000, 5000));
    chart.placed.insert("s1/mode".to_owned(), place(30, 400));
    let tidied = tidy(&chart.input(Shown::Everything), None);
    let ids: Vec<&str> = tidied.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["s1", "s1/mode", "s1/claim", "t", "st", "vj", "w"]);
    assert_eq!(tidied[1].1, gate_home(Gate::Mode, BOX.w, BOX.w));
    chart.placed = tidied.into_iter().collect();
    assert_eq!(chart.laid().places, automatic.places);
    assert_eq!(chart.laid().modes, automatic.modes);
}

/// 16 S121: a row's hover picture (`Shown::Binding`) draws one binding's boxes only, with its
/// gates, each where the view of everything draws it (one world, D-16-WORLD-CANVAS; one layout,
/// D-16-NO-BANDS: the view of everything with the rest left out).
#[test]
fn a_hover_picture_lays_out_one_bindings_boxes_only() {
    let chart = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &["t"])]),
            button(2, "Combat", &[("s2", &["vj"])]),
        ],
        &[
            node("t", "tempo", &[("short", "st")]),
            node("st", "smart-toggle", &[]),
            node("vj", "map-to-vjoy", &[]),
            lone("kept", "map-to-vjoy", "Combat", Some("s2")),
        ],
        TWO_MODES,
    ));
    let laid = lay_out(&chart.input(Shown::Binding {
        start: "s2".to_owned(),
    }));
    let mut ids: Vec<&str> = laid.places.keys().map(String::as_str).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["kept", "s2", "vj"]);
    let world = chart.laid();
    let modes: Vec<&str> = laid.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(modes, ["Default", "Combat"]);
    assert!(laid.modes.iter().all(|m| m.inherited.is_empty()));
    assert!(laid.modes.iter().all(|m| m.inherited_place.is_none()));
    for id in ["s2", "vj", "kept"] {
        assert_eq!(at(&laid, id), at(&world, id), "{id}");
    }
    assert!(laid.gates.contains_key("s2"));
    let none = lay_out(&chart.input(Shown::Binding {
        start: "missing".to_owned(),
    }));
    assert!(none.places.is_empty() && none.gates.is_empty() && none.members.is_empty());
    assert!(none.modes.iter().all(|m| m.inherited_place.is_none()));
}

/// 16 S69 (answer 17): a box bindings of two modes reach is drawn once, with the first binding
/// that reaches it in Manage Modes' order (D-16-NO-BANDS: on its row, in its mode).
#[test]
fn a_box_two_modes_reach_is_drawn_once_with_the_first_modes_binding() {
    let make = |modes: &str| {
        Chart::new(profile(
            &[
                button(2, "Combat", &[("s2", &["x"])]),
                button(1, "Default", &[("s1", &["x"])]),
            ],
            &[node("x", "map-to-vjoy", &[])],
            modes,
        ))
    };
    let laid = make(TWO_MODES).laid();
    let names: Vec<&str> = laid.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(names, ["Default", "Combat"]);
    let x = laid.members.get("x").unwrap();
    assert_eq!((x.mode, x.binding.as_deref()), (0, Some("s1")));
    assert_eq!(at(&laid, "x").y, at(&laid, "s1").y);
    assert!(at(&laid, "x").y < at(&laid, "s2").y);
    let laid = make("<mode>Combat</mode><mode>Default</mode>").laid();
    let x = laid.members.get("x").unwrap();
    assert_eq!(laid.modes[x.mode].mode, "Combat");
    assert_eq!(x.binding.as_deref(), Some("s2"));
}

/// 04 S14, 16 S69: a box nothing reaches lives in the mode its `<lane mode>` names: with its
/// binding when it names one, else in the rows after the mode's bindings (D-16-NO-BANDS: the
/// next free row below what is drawn, after the mode's inherited chip); a view of one control
/// draws the ones that belong to it, and the ones in no binding only with Show Unbound Items on
/// (69 a: unbound.rs), never one that is another control's.
#[test]
fn a_box_nothing_reaches_is_drawn_in_its_mode_and_with_its_binding() {
    let chart = Chart::new(profile(
        &[button(1, "Default", &[("s1", &["vj"])])],
        &[
            node("vj", "map-to-vjoy", &[]),
            lone("after", "map-to-vjoy", "Default", Some("s1")),
            lone("spare", "map-to-vjoy", "Combat", None),
        ],
        TWO_MODES,
    ));
    let laid = chart.laid();
    let after = laid.members.get("after").unwrap();
    assert_eq!((after.mode, after.binding.as_deref()), (0, Some("s1")));
    assert_eq!(at(&laid, "after"), place(LEFT + 3 * COLUMN, TOP + ROW));
    let spare = laid.members.get("spare").unwrap();
    assert_eq!((spare.mode, spare.binding.as_deref()), (1, None));
    // Combat runs Default's Button 1: its chip first, then its loose box.
    assert_eq!(
        laid.modes[1].inherited_place,
        Some(place(LEFT, TOP + 2 * ROW))
    );
    assert_eq!(at(&laid, "spare"), place(LEFT + 3 * COLUMN, TOP + 3 * ROW));
    let shown = Shown::Control {
        device: DEV.to_owned(),
        control: "button 1".to_owned(),
    };
    let one = lay_out(&chart.input(shown.clone()));
    assert!(one.places.contains_key("after"));
    assert!(
        !one.places.contains_key("spare"),
        "a box in no binding is left out while Show Unbound Items is off (69 a)"
    );
    let with = lay_out(&LayoutInput {
        unbound: true,
        ..chart.input(shown)
    });
    assert!(with.places.contains_key("spare"), "and shown with it on");
    assert_eq!(
        with.places["spare"], laid.places["spare"],
        "where it was put"
    );
}

/// 16 S63 (the one-control view's shown boxes): a box in no binding that a connection reaches
/// (here from another control's path) is that path's, so the view of one control leaves it out;
/// one nothing reaches is drawn there with Show Unbound Items on (69 a). Fails on ff881a065, which drew neither.
#[test]
fn the_view_of_one_control_shows_a_box_in_no_binding_nothing_reaches() {
    let chart = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &[])]),
            button(2, "Default", &[("s2", &["theirs"])]),
        ],
        &[
            r#"<action id="theirs" type="map-to-vjoy"><lane mode="Default"/></action>"#.to_owned(),
            lone("mine", "map-to-vjoy", "Default", None),
        ],
        TWO_MODES,
    ));
    let shown = Shown::Control {
        device: DEV.to_owned(),
        control: "button 1".to_owned(),
    };
    let off = lay_out(&chart.input(shown.clone()));
    assert!(
        !off.places.contains_key("mine"),
        "69 a: off, only its paths"
    );
    let one = lay_out(&LayoutInput {
        unbound: true,
        ..chart.input(shown)
    });
    assert!(one.places.contains_key("mine"));
    assert!(!one.places.contains_key("theirs"));
}

/// 04 S14, 16 S24, S69, S121: a box keeps its `<lane>` when a connection from what
/// only it reaches comes back into it (a parked Wait loop), and it still heads its part of the
/// chart: with its binding in every view, else in its mode's lane, which is drawn even when the
/// mode list doesn't name it. Fails on 463e249a6: lane heads were the boxes no connection
/// reaches, so `w` (reached from `c`) was left out of the control's view and the hover picture,
/// drawn with no binding in the view of everything, and the lane Landing was not drawn.
#[test]
fn a_lane_box_a_connection_reaches_still_heads_its_part_of_the_chart() {
    let parked = |id: &str, to: &str, lane: &str| {
        format!(
            r#"<action id="{id}" type="wait"><connect id="{id}-{to}" point="out" to="{to}"/>{lane}</action>"#
        )
    };
    let chart = Chart::new(profile(
        &[button(1, "Default", &[("s1", &["vj"])])],
        &[
            node("vj", "map-to-vjoy", &[]),
            parked("w", "c", r#"<lane mode="Default" binding="s1"/>"#),
            node("c", "smart-toggle", &[("out", "w")]),
            parked("w2", "c2", r#"<lane mode="Landing"/>"#),
            node("c2", "smart-toggle", &[("out", "w2")]),
        ],
        TWO_MODES,
    ));
    let everything = chart.laid();
    for id in ["w", "c"] {
        let member = everything.members.get(id).unwrap();
        assert_eq!(
            (member.mode, member.binding.as_deref()),
            (0, Some("s1")),
            "{id}"
        );
    }
    let names: Vec<&str> = everything.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(names, ["Default", "Combat", "Landing"]);
    for id in ["w2", "c2"] {
        let member = everything.members.get(id).unwrap();
        assert_eq!((member.mode, member.binding.as_deref()), (2, None), "{id}");
    }
    let views = [
        Shown::Control {
            device: DEV.to_owned(),
            control: "button 1".to_owned(),
        },
        Shown::Binding {
            start: "s1".to_owned(),
        },
    ];
    for shown in views {
        let laid = lay_out(&chart.input(shown.clone()));
        let mut ids: Vec<&str> = laid.places.keys().map(String::as_str).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["c", "s1", "vj", "w"], "{shown:?}");
    }
}

/// 16 S63, S69 (D-16-WORLD-CANVAS, D-16-NO-BANDS): the view of one control has every mode, with
/// only that control's bindings, each where the view of everything draws it (one world plane,
/// the rest left out); "" shows the whole device, never another device's.
#[test]
fn the_view_of_one_control_draws_every_mode_with_that_controls_bindings() {
    let chart = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &[])]),
            button(2, "Default", &[("s2", &[]), ("s2b", &[])]),
            button(2, "Combat", &[("s3", &[])]),
            button_of(OTHER, 2, "Default", &[("s4", &[])]),
        ],
        &[],
        TWO_MODES,
    ));
    let laid = lay_out(&chart.input(Shown::Control {
        device: DEV.to_owned(),
        control: "button 2".to_owned(),
    }));
    let modes: Vec<&str> = laid.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(modes, ["Default", "Combat"]);
    let mut ids: Vec<&str> = laid.places.keys().map(String::as_str).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["s2", "s2b", "s3"]);
    let world = chart.laid();
    for id in ids {
        assert_eq!(at(&laid, id), at(&world, id), "{id}");
    }
    let device = lay_out(&chart.input(Shown::Control {
        device: DEV.to_owned(),
        control: String::new(),
    }));
    assert_eq!(device.places.len(), 4);
    assert!(!device.places.contains_key("s4"));
}

/// 16 S69, S73, S74 (D-16-NO-BANDS, answer 14 a): a child mode's chip of the bindings it
/// inherits (the parent's, for the controls it has none of its own for) is laid out first in its
/// mode's rows, at the left, before its own bindings; a mode with no bindings is still a mode.
#[test]
fn a_child_modes_chip_is_laid_out_first_in_its_modes_rows() {
    let chart = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &[])]),
            button(2, "Default", &[("s2", &[])]),
            button(2, "Combat", &[("s3", &[])]),
        ],
        &[],
        r#"<mode>Default</mode><mode parent="Default">Combat</mode><mode>Spare</mode>"#,
    ));
    let laid = chart.laid();
    let names: Vec<&str> = laid.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(names, ["Default", "Combat", "Spare"]);
    let combat = &laid.modes[1];
    let inherited: Vec<&str> = combat.inherited.iter().map(|s| s.start.as_str()).collect();
    assert_eq!(inherited, ["s1"]);
    assert_eq!(at(&laid, "s2").y, TOP + ROW);
    assert_eq!(combat.inherited_place, Some(place(LEFT, TOP + 2 * ROW)));
    assert_eq!(at(&laid, "s3"), place(LEFT, TOP + 3 * ROW));
    assert_eq!(laid.modes[0].inherited_place, None);
    assert_eq!(laid.modes[2].inherited_place, None);
}

/// 16 S101 (07 S118, S134): Align and Distribute work as the Device Mapping Editor's
/// (`qml/rig_align.js`): to the selection's edges or middles; equal gaps with the first and
/// last kept; too few boxes stay put; the order given comes back.
#[test]
fn align_and_distribute_work_as_the_device_mapping_editors() {
    let two = [
        ("a".to_owned(), place(10, 0), BOX),
        ("b".to_owned(), place(50, 30), BOX),
    ];
    let xy = |how: Align| -> Vec<(i32, i32)> {
        align(&two, how).iter().map(|(_, p)| (p.x, p.y)).collect()
    };
    assert_eq!(xy(Align::Left), [(10, 0), (10, 30)]);
    assert_eq!(xy(Align::Right), [(50, 0), (50, 30)]);
    assert_eq!(xy(Align::Center), [(30, 0), (30, 30)]);
    assert_eq!(xy(Align::Top), [(10, 0), (50, 0)]);
    assert_eq!(xy(Align::Bottom), [(10, 30), (50, 30)]);
    assert_eq!(xy(Align::Middle), [(10, 15), (50, 15)]);
    assert_eq!(
        align(&two[..1], Align::Left),
        [("a".to_owned(), place(10, 0))]
    );
    let three = [
        ("c".to_owned(), place(1000, 7), BOX),
        ("a".to_owned(), place(0, 0), BOX),
        ("b".to_owned(), place(100, 3), BOX),
    ];
    assert_eq!(
        distribute(&three, Distribute::Horizontal),
        [
            ("c".to_owned(), place(1000, 7)),
            ("a".to_owned(), place(0, 0)),
            ("b".to_owned(), place(500, 3)),
        ]
    );
    let down = [
        ("a".to_owned(), place(0, 0), Size { w: 10, h: 10 }),
        ("b".to_owned(), place(0, 5), Size { w: 10, h: 20 }),
        ("c".to_owned(), place(0, 100), Size { w: 10, h: 10 }),
    ];
    let ys: Vec<i32> = distribute(&down, Distribute::Vertical)
        .iter()
        .map(|(_, p)| p.y)
        .collect();
    assert_eq!(ys, [0, 45, 100]);
    assert_eq!(distribute(&three[..2], Distribute::Vertical).len(), 2);
}

/// 16 S96: the saved places and lanes a layout reads come from the profile's `<place>` and
/// `<lane>` children.
#[test]
fn places_and_lanes_are_read_from_the_profile() {
    let profile = read(
        r#"<profile version="17"><inputs><input><device-id>d</device-id><input-type>button</input-type>
        <mode>Default</mode><input-id>1</input-id><binding id="s1"><behavior>button</behavior>
        <place x="40" y="-12"/><connect id="c1" to="a"/></binding></input></inputs><library>
        <action id="a" type="map-to-vjoy"><place x="220" y="120"/></action>
        <action id="b" type="map-to-vjoy"><lane mode="Default" binding="s1"/></action>
        </library><modes><mode>Default</mode></modes></profile>"#,
    )
    .unwrap();
    let places = places_of(&profile);
    assert_eq!(places.len(), 2);
    assert_eq!(places.get("s1"), Some(&place(40, -12)));
    assert_eq!(places.get("a"), Some(&place(220, 120)));
    let lanes = lanes_of(&profile);
    assert_eq!(lanes.len(), 1);
    assert_eq!(
        lanes.get("b"),
        Some(&Lane {
            mode: "Default".to_owned(),
            binding: Some("s1".to_owned()),
        })
    );
}

/// The proposed test figure for 16 S103 ("hundreds of bindings ... without the window
/// freezing"; the figure is fixed at the build and the user approves it): 500 bindings of four
/// boxes each, in two modes, are laid out within this many milliseconds in a test build.
const LAYOUT_500_BINDINGS_MS: u128 = 250;

/// 500 bindings of four boxes each (a Tempo, a Smart Toggle, Map to vJoy and Map to Keyboard),
/// 400 in Default and 100 in Combat.
fn five_hundred_bindings() -> Chart {
    let mut inputs = Vec::new();
    let mut boxes = Vec::new();
    for n in 1..=500u32 {
        let mode = if n <= 400 { "Default" } else { "Combat" };
        let start = format!("s{n}");
        let (t, st, vj, k) = (
            format!("t{n}"),
            format!("st{n}"),
            format!("vj{n}"),
            format!("k{n}"),
        );
        inputs.push(button(n, mode, &[(start.as_str(), &[t.as_str()])]));
        boxes.push(node(
            &t,
            "tempo",
            &[("short", st.as_str()), ("long", k.as_str())],
        ));
        boxes.push(node(&st, "smart-toggle", &[("out", vj.as_str())]));
        boxes.push(node(&vj, "map-to-vjoy", &[]));
        boxes.push(node(&k, "map-to-keyboard", &[]));
    }
    Chart::new(profile(&inputs, &boxes, TWO_MODES))
}

/// 16 S103: a profile of 500 bindings (2,000 boxes) lays out within the proposed figure, every
/// box drawn once.
#[test]
fn five_hundred_bindings_lay_out_within_the_proposed_figure() {
    let chart = five_hundred_bindings();
    let input = chart.input(Shown::Everything);
    let began = SystemClock.monotonic();
    let laid = lay_out(&input);
    let took = SystemClock.monotonic().saturating_sub(began).as_millis();
    assert_eq!(laid.places.len(), 2500);
    let modes: Vec<&str> = laid.modes.iter().map(|m| m.mode.as_str()).collect();
    assert_eq!(modes, ["Default", "Combat"]);
    assert!(
        took <= LAYOUT_500_BINDINGS_MS,
        "500 bindings took {took} ms to lay out (the proposed figure is {LAYOUT_500_BINDINGS_MS} ms)"
    );
}

// ---- a box's own height (16 S324, C-4: a box shows its value lines; edit-on-chart contract 2.2) ----

/// C-4: a box drawn 88 tall (two more value lines) makes its block's rows 32 taller, so the next
/// row of its block moves down, and the next block starts on the next free row below the lowest
/// box (D-16-NO-BANDS); the boxes on its own row stay. Boxes with no height of their own (or
/// `BOX.h`) keep today's places.
#[test]
fn a_taller_box_moves_the_rows_below_it_down() {
    let chart = || {
        Chart::new(profile(
            &[
                button(1, "Default", &[("s1", &["t"])]),
                button(2, "Default", &[("s2", &["vj2"])]),
            ],
            &[
                node("t", "tempo", &[("short", "st"), ("long", "w")]),
                node("st", "smart-toggle", &[("out", "vj")]),
                node("vj", "map-to-vjoy", &[]),
                node("w", "wait", &[]),
                node("vj2", "map-to-vjoy", &[]),
            ],
            "<mode>Default</mode>",
        ))
    };
    let today = chart().laid();
    let mut tall = chart();
    tall.heights.insert("st".to_owned(), 88);
    let laid = tall.laid();
    for id in ["s1", "t", "st", "vj"] {
        assert_eq!(
            at(&laid, id),
            at(&today, id),
            "{id} is on the tall box's row"
        );
    }
    assert_eq!(at(&laid, "w").y, at(&today, "w").y + 32, "the next row");
    assert_eq!(at(&laid, "w").y - at(&laid, "t").y, 88 + ROW - BOX.h);
    assert_eq!(
        at(&laid, "s2").y,
        at(&laid, "w").y + BOX.h + UNDER_ROW,
        "the next block, below the lowest box"
    );
    assert_eq!(at(&laid, "s2").y, at(&today, "s2").y + 32);
    assert_eq!(at(&laid, "vj2").y, at(&laid, "s2").y);
    let mut same = chart();
    for id in ["s1", "t", "st", "vj", "w", "s2", "vj2"] {
        same.heights.insert(id.to_owned(), BOX.h);
    }
    assert_eq!(same.laid(), today);
}

/// README-C ("Their connector stays at the top line"): a taller box keeps the top of its row, so
/// its way in, `BOX.h / 2` from its top, stays level with the out point of the box before it; a
/// taller control box keeps its gates and its first box level with it. Fails on the old code:
/// `LayoutInput` has no `heights`.
#[test]
fn the_way_in_stays_at_the_first_line() {
    let mut chart = tempo_chart();
    chart.heights.insert("st".to_owned(), 104);
    chart.heights.insert("s1".to_owned(), 72);
    let laid = chart.laid();
    let way_in = |id: &str| at(&laid, id).y + BOX.h / 2;
    assert_eq!(way_in("st"), way_in("t"), "the Smart Toggle's way in");
    assert_eq!(way_in("vj"), way_in("st"));
    assert_eq!(way_in("t"), way_in("s1"), "the control's way out");
    let (mode_gate, claim_gate) = laid.gates["s1"];
    assert_eq!(mode_gate.y, at(&laid, "s1").y);
    assert_eq!(claim_gate.y, at(&laid, "s1").y);
}

/// 16 S96, S100: a saved place is kept as it is beside a taller box (a point on the world
/// plane, D-16-WORLD-CANVAS), and Tidy of a taller box spaces the rows by its height. Fails on
/// the old code: `LayoutInput` has no `heights`.
#[test]
fn saved_places_and_tidy_keep_their_rule() {
    let mut chart = tempo_chart();
    chart.heights.insert("t".to_owned(), 88);
    chart
        .placed
        .insert("vj".to_owned(), place(LEFT + 6 * COLUMN, 200));
    let laid = chart.laid();
    assert_eq!(at(&laid, "vj"), place(LEFT + 6 * COLUMN, 200));
    assert_eq!(
        laid.saved_place("vj", at(&laid, "vj")),
        Some(place(LEFT + 6 * COLUMN, 200))
    );
    let mut fresh = tempo_chart();
    let today: HashMap<BoxId, Place> = tidy(&fresh.input(Shown::Everything), None)
        .into_iter()
        .collect();
    assert_eq!(today["w"].y - today["t"].y, ROW);
    fresh.heights.insert("t".to_owned(), 88);
    let tidied: HashMap<BoxId, Place> = tidy(&fresh.input(Shown::Everything), None)
        .into_iter()
        .collect();
    assert_eq!(
        tidied["w"].y - tidied["t"].y,
        88 + ROW - BOX.h,
        "Tidy spaces by the tall box"
    );
    assert_eq!(tidied["st"], today["st"]);
}

/// 16 S103 on the path a chart opened again takes (D-16-WORLD-CANVAS): every item of the 500
/// bindings has its place but the last binding's (just added), so the view of everything lays
/// out the last binding below every placed item; and the view of one control does the same. Each within the proposed figure, every
/// item drawn where it was. The figure was only measured with no places before (one pass).
#[test]
fn five_hundred_placed_bindings_lay_out_within_the_proposed_figure() {
    let mut chart = five_hundred_bindings();
    let first = chart.laid();
    let added = ["s500", "t500", "st500", "vj500", "k500"];
    chart.placed = first
        .places
        .iter()
        .filter(|(id, _)| !added.contains(&id.as_str()))
        .map(|(id, drawn)| (id.clone(), first.saved_place(id, *drawn).unwrap()))
        .collect();
    assert_eq!(chart.placed.len(), 2495);
    for shown in [
        Shown::Everything,
        Shown::Control {
            device: DEV.to_owned(),
            control: "button 7".to_owned(),
        },
    ] {
        let input = chart.input(shown.clone());
        let began = SystemClock.monotonic();
        let laid = lay_out(&input);
        let took = SystemClock.monotonic().saturating_sub(began).as_millis();
        for (id, at) in &laid.places {
            if chart.placed.contains_key(id) {
                assert_eq!(*at, first.places[id], "{id} moved, {shown:?}");
            }
        }
        assert!(
            took <= LAYOUT_500_BINDINGS_MS,
            "{shown:?} took {took} ms (the proposed figure is {LAYOUT_500_BINDINGS_MS} ms)"
        );
    }
}

/// Two bindings laid out once: Button 1's s1 → a → c, Button 2's s2 → x below it; with `n`
/// added to Button 1 by `chain` (its boxes), every other item keeps its first place.
fn added_to_a_drawn_chain(chain: &[String]) -> (Laid, Laid) {
    let before = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &["a"])]),
            button(2, "Default", &[("s2", &["x"])]),
        ],
        &[
            node("a", "smart-toggle", &[("out", "c")]),
            node("c", "map-to-vjoy", &[]),
            node("x", "map-to-vjoy", &[]),
        ],
        "<mode>Default</mode>",
    ));
    let first = before.laid();
    let mut after = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &["a"])]),
            button(2, "Default", &[("s2", &["x"])]),
        ],
        &[chain.to_vec(), vec![node("x", "map-to-vjoy", &[])]].concat(),
        "<mode>Default</mode>",
    ));
    after.placed = first_places(&first);
    let laid = after.laid();
    (first, laid)
}

/// L16 a (2026-12-25, the user: "it shoudl have just been put into the row sequence
/// instead."): a box inserted between two drawn boxes lands in their row at the spot it joins,
/// and the boxes after it in that row move right one column; never below everything. Old code:
/// the new box went to the first free row below every drawn item.
#[test]
fn an_inserted_box_joins_its_chains_row_and_the_boxes_after_it_move_right() {
    let (first, laid) = added_to_a_drawn_chain(&[
        node("a", "smart-toggle", &[("out", "n")]),
        node("n", "smart-toggle", &[("out", "c")]),
        node("c", "map-to-vjoy", &[]),
    ]);
    let (a, c) = (at(&first, "a"), at(&first, "c"));
    assert_eq!(
        at(&laid, "n"),
        place(a.x + COLUMN, a.y),
        "n joins a's row after a"
    );
    assert_eq!(
        at(&laid, "c"),
        place(c.x + COLUMN, c.y),
        "c moved right to make room"
    );
    assert_eq!(laid.room, vec![("c".to_owned(), place(c.x + COLUMN, c.y))]);
    assert_eq!(at(&laid, "x"), at(&first, "x"), "the other binding stays");
}

/// L16 a: a box added after the last box of a drawn chain lands right of it; nothing moves.
#[test]
fn a_box_added_after_the_last_box_lands_right_of_it() {
    let (first, laid) = added_to_a_drawn_chain(&[
        node("a", "smart-toggle", &[("out", "c")]),
        node("c", "smart-toggle", &[("out", "n")]),
        node("n", "map-to-vjoy", &[]),
    ]);
    let c = at(&first, "c");
    assert_eq!(at(&laid, "n"), place(c.x + COLUMN, c.y));
    assert!(laid.room.is_empty());
}

/// L16 a: when something else is in the way of the spot a box joins at, it takes the next free
/// spot to the right on that row, not a row below everything.
#[test]
fn a_box_added_where_something_is_in_the_way_takes_the_next_free_spot_right() {
    let before = Chart::new(profile(
        &[button(1, "Default", &[("s1", &["a"])])],
        &[node("a", "map-to-vjoy", &[])],
        "<mode>Default</mode>",
    ));
    let first = before.laid();
    let a = at(&first, "a");
    let mut after = Chart::new(profile(
        &[
            button(1, "Default", &[("s1", &["a"])]),
            button(2, "Default", &[("s2", &["x"])]),
        ],
        &[
            node("a", "smart-toggle", &[("out", "n")]),
            node("n", "map-to-vjoy", &[]),
            node("x", "map-to-vjoy", &[]),
        ],
        "<mode>Default</mode>",
    ));
    after.placed = first_places(&first);
    // Button 2's box was put by hand right after a.
    after
        .placed
        .insert("x".to_owned(), place(a.x + COLUMN, a.y));
    let laid = after.laid();
    assert_eq!(at(&laid, "n"), place(a.x + 2 * COLUMN, a.y));
    assert!(laid.room.is_empty(), "x is not n's chain: it doesn't move");
}
