// SPDX-License-Identifier: GPL-3.0-only

//! The connections drawn going back round a loop (16 S79, [`Laid::loop_backs`]): the layout's
//! own walk marks them, in the view of everything (every view is it with the rest left out,
//! D-16-NO-BANDS: a view keeps the marks of the connections it draws), and History reads the same walk
//! ([`loop_backs_of`]). They are not the Run's and the Wait box's rule (16 S31, S108,
//! `FlowGraph::loop_returns`), which every Wait box of a loop has, whichever box the loop is
//! entered at. The profiles are written here as in `tests.rs`.
//!
//! Old code: the mark was `FlowGraph::loop_backs`, a second copy of this walk over every start in
//! the profile's order, so in the view of one control or of one binding, and when Manage Modes'
//! order is not the order the bindings are listed in, it could mark a connection the view draws
//! going forward. `Laid::loop_backs` did not exist, so these tests don't build on it; the chart's
//! `chart::tests_loop` (gremlin_ui) is the test that builds and fails on it.

use std::collections::HashSet;

use super::*;
use crate::profile_xml::read;

const DEV: &str = "11111111-1111-4111-8111-111111111111";
const DEFAULT: &str = "<mode>Default</mode>";
const TWO_MODES: &str = r#"<mode>Default</mode><mode parent="Default">Combat</mode>"#;
/// A box that is no Wait box.
const PLAIN: &str = "smart-toggle";

/// A box of `kind` with a connection from point `out` to each of `to`; a connection's id is
/// `<from>-<to>`.
fn node(id: &str, kind: &str, to: &[&str]) -> String {
    laned_in(id, kind, "", to)
}

/// [`node`] with its `<lane>` in the Default mode, naming `binding` when given (04 S14).
fn laned(id: &str, kind: &str, binding: Option<&str>, to: &[&str]) -> String {
    let binding = binding
        .map(|b| format!(r#" binding="{b}""#))
        .unwrap_or_default();
    laned_in(id, kind, &format!(r#"<lane mode="Default"{binding}/>"#), to)
}

fn laned_in(id: &str, kind: &str, lane: &str, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
        .collect();
    format!(r#"<action id="{id}" type="{kind}">{connects}{lane}</action>"#)
}

/// One binding: its start, its button's number, its mode and the boxes it connects to, in order.
type Bind<'a> = (&'a str, u32, &'a str, &'a [&'a str]);

/// A profile with one button input of the device per binding, and these boxes and modes.
fn profile(binds: &[Bind], boxes: &[String], modes: &str) -> Profile {
    let inputs: String = binds
        .iter()
        .map(|(start, n, mode, to)| {
            let connects: String = to
                .iter()
                .map(|to| format!(r#"<connect id="{start}-{to}" to="{to}"/>"#))
                .collect();
            format!(
                "<input><device-id>{DEV}</device-id><input-type>button</input-type>\
                 <mode>{mode}</mode><input-id>{n}</input-id><binding id=\"{start}\">\
                 <behavior>button</behavior>{connects}</binding></input>"
            )
        })
        .collect();
    read(&format!(
        r#"<profile version="17"><inputs>{inputs}</inputs><library>{}</library><modes>{modes}</modes></profile>"#,
        boxes.concat()
    ))
    .unwrap()
}

/// A binding start and the boxes it connects to, in order.
type Start<'a> = (&'a str, &'a [&'a str]);

/// A Default-mode profile: Buttons 1, 2, ... in order, one binding each.
fn in_default(starts: &[Start], boxes: &[String]) -> Profile {
    let binds: Vec<Bind> = starts
        .iter()
        .zip(1..)
        .map(|((start, to), n)| (*start, n, "Default", *to))
        .collect();
    profile(&binds, boxes, DEFAULT)
}

fn set(list: &[&str]) -> HashSet<String> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

/// w1 -> w2 -> w1, two Wait boxes.
fn two_waits() -> Vec<String> {
    vec![node("w1", "wait", &["w2"]), node("w2", "wait", &["w1"])]
}

/// A profile with what a layout reads of it.
struct Chart {
    profile: Profile,
    graph: FlowGraph,
    placed: HashMap<BoxId, Place>,
    lanes: HashMap<BoxId, Lane>,
}

impl Chart {
    fn new(profile: Profile) -> Self {
        Self {
            graph: FlowGraph::of(&profile),
            placed: places_of(&profile),
            lanes: lanes_of(&profile),
            profile,
        }
    }

    fn laid(&self, shown: Shown) -> Laid {
        lay_out(&LayoutInput {
            graph: &self.graph,
            modes: &self.profile.modes,
            shown,
            placed: &self.placed,
            lanes: &self.lanes,
            heights: &HashMap::new(),
            sizes: &HashMap::new(),
            central: &[],
            grid: None,
            preset: Preset::LeftToRight,
            unbound: false,
        })
    }

    /// The marks of the view of everything. With one mode, History's walk ([`loop_backs_of`],
    /// which walks the starts in their order) gives the same.
    fn marks(&self) -> HashSet<String> {
        let marks = self.laid(Shown::Everything).loop_backs;
        if self.profile.modes.len() == 1 {
            assert_eq!(loop_backs_of(&self.graph), marks, "History's walk");
        }
        marks
    }

    /// The connections `laid` draws (both ends shown) from right to left: into the same column
    /// or one further left.
    fn leftward(&self, laid: &Laid) -> HashSet<String> {
        let x = |id: &str| laid.places.get(id).map(|place| place.x);
        let starts = self.graph.starts().iter().map(|start| &start.start);
        let mut leftward = HashSet::new();
        for from in starts.chain(self.graph.boxes()) {
            for connection in self.graph.outs(from) {
                if let (Some(from_x), Some(to_x)) = (x(from.as_str()), x(connection.to.as_str())) {
                    if to_x <= from_x {
                        leftward.insert(connection.id.clone());
                    }
                }
            }
        }
        leftward
    }

    /// Every view of the chart: everything, each binding's control (16 S63) and each binding's
    /// hover picture (16 S121).
    fn views(&self) -> Vec<Shown> {
        let mut views = vec![Shown::Everything];
        for start in self.graph.starts() {
            views.push(Shown::Control {
                device: start.device.clone(),
                control: format!("button {}", start.input_id),
            });
            views.push(Shown::Binding {
                start: start.start.clone(),
            });
        }
        views
    }
}

fn control(n: u32) -> Shown {
    Shown::Control {
        device: DEV.to_owned(),
        control: format!("button {n}"),
    }
}

#[test]
fn the_mark_is_only_the_connection_back_between_two_wait_boxes() {
    // 16 S79: s1 -> w1 -> w2 -> w1. Only w2 -> w1 goes back; w1 -> w2 leads on.
    let chart = Chart::new(in_default(&[("s1", &["w1"])], &two_waits()));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
    // The Run's rule is unchanged: both Wait boxes are on the loop (16 S31, S108).
    assert_eq!(chart.graph.loop_returns(), set(&["w1-w2", "w2-w1"]));
}

#[test]
fn the_mark_is_only_the_connection_back_past_a_box_between_two_wait_boxes() {
    // s1 -> w1 -> b -> w2 -> w1: w1 -> b leads on although b is no Wait box.
    let chart = Chart::new(in_default(
        &[("s1", &["w1"])],
        &[
            node("w1", "wait", &["b"]),
            node("b", PLAIN, &["w2"]),
            node("w2", "wait", &["w1"]),
        ],
    ));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
    assert_eq!(chart.graph.loop_returns(), set(&["w1-b", "w2-w1"]));
}

#[test]
fn the_mark_does_not_follow_the_order_the_file_lists_the_boxes_in() {
    // The same two loops with the boxes listed the other way round: the walk goes from the
    // start, so the mark stays on the connection back.
    let boxes: Vec<String> = two_waits().into_iter().rev().collect();
    let chart = Chart::new(in_default(&[("s1", &["w1"])], &boxes));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
    let chart = Chart::new(in_default(
        &[("s1", &["w1"])],
        &[
            node("w2", "wait", &["w1"]),
            node("b", PLAIN, &["w2"]),
            node("w1", "wait", &["b"]),
        ],
    ));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
}

#[test]
fn the_mark_of_a_loop_entered_at_its_second_wait_box_is_the_connection_drawn_back() {
    // w1 -> w2 -> w1 entered at w2: the walk meets w2 then w1, so w1 -> w2 goes back, in
    // either file order.
    for boxes in [two_waits(), two_waits().into_iter().rev().collect()] {
        let chart = Chart::new(in_default(&[("s1", &["w2"])], &boxes));
        assert_eq!(chart.marks(), set(&["w1-w2"]));
    }
    // Entered at both: the first start's way in draws the loop (16 S69), the second leads in.
    let chart = Chart::new(in_default(
        &[("s1", &["w1"][..]), ("s2", &["w2"][..])],
        &two_waits(),
    ));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
    let chart = Chart::new(in_default(
        &[("s1", &["w2"][..]), ("s2", &["w1"][..])],
        &two_waits(),
    ));
    assert_eq!(chart.marks(), set(&["w1-w2"]));
}

#[test]
fn the_mark_of_a_loop_entered_at_its_wait_box_is_the_connection_drawn_back() {
    // Map gap BF-W1-25 (a): s1 -> w -> x -> w. The chart draws x -> w right to left; the Run's
    // return is still w -> x (what leaves the Wait box round the loop).
    let chart = Chart::new(in_default(
        &[("s1", &["w"])],
        &[node("w", "wait", &["x"]), node("x", PLAIN, &["w"])],
    ));
    assert_eq!(chart.marks(), set(&["x-w"]));
    assert_eq!(chart.graph.loop_returns(), set(&["w-x"]));

    // a -> b -> w -> c -> a: the connection back into the box the start enters at.
    let loop_boxes = [
        node("a", PLAIN, &["b"]),
        node("b", PLAIN, &["w"]),
        node("w", "wait", &["c"]),
        node("c", PLAIN, &["a"]),
    ];
    for (entry, back) in [("a", "c-a"), ("b", "a-b"), ("w", "b-w"), ("c", "w-c")] {
        let chart = Chart::new(in_default(&[("s1", &[entry])], &loop_boxes));
        assert_eq!(chart.marks(), set(&[back]), "entered at {entry}");
        assert_eq!(
            chart.graph.loop_returns(),
            set(&["w-c"]),
            "entered at {entry}"
        );
    }
}

#[test]
fn the_mark_of_a_loop_no_start_reaches_walks_the_lane_boxes_first_then_the_box_order() {
    // No start: x is first in box order, so x -> w -> x marks w -> x.
    let chart = Chart::new(in_default(
        &[],
        &[
            node("x", PLAIN, &["w"]),
            node("w", "wait", &["x"]),
            node("in", PLAIN, &["w"]),
        ],
    ));
    assert_eq!(chart.marks(), set(&["w-x"]));
    // A lane box heads its part (04 S14): w is walked first, so x -> w is the one back.
    let chart = Chart::new(in_default(
        &[],
        &[node("x", PLAIN, &["w"]), laned("w", "wait", None, &["x"])],
    ));
    assert_eq!(chart.marks(), set(&["x-w"]));
    // A lane box naming a binding is walked straight after that binding's start, before the
    // next start: s3 -> x comes after it and only leads in.
    let chart = Chart::new(in_default(
        &[("s1", &[][..]), ("s2", &[][..]), ("s3", &["x"][..])],
        &[
            node("x", PLAIN, &["w"]),
            laned("w", "wait", Some("s2"), &["x"]),
        ],
    ));
    assert_eq!(chart.marks(), set(&["x-w"]));
}

#[test]
fn no_mark_on_a_loop_without_a_wait_box() {
    // a -> b -> a has no Wait box (Health names it): nothing is marked. Beside it a -> w -> a is
    // the loop the program allows: only w -> a is.
    let chart = Chart::new(in_default(
        &[("s1", &["a"])],
        &[node("a", PLAIN, &["b"]), node("b", PLAIN, &["a"])],
    ));
    assert!(chart.marks().is_empty());
    let chart = Chart::new(in_default(
        &[("s1", &["a"])],
        &[
            node("a", PLAIN, &["b", "w"]),
            node("b", PLAIN, &["a"]),
            node("w", "wait", &["a"]),
        ],
    ));
    assert_eq!(chart.marks(), set(&["w-a"]));
    // A Wait box connected to itself goes back; any other box connected to itself does not.
    let chart = Chart::new(in_default(
        &[("s1", &["w", "a"])],
        &[node("w", "wait", &["w"]), node("a", PLAIN, &["a"])],
    ));
    assert_eq!(chart.marks(), set(&["w-w"]));
}

/// 16 S63, S79, map gap BF-W1-25 (a), D-16-NO-BANDS: Buttons 1 and 2 enter the loop w1 -> w2
/// -> w1 at different boxes. The view of everything walks Button 1 first and draws w2 -> w1
/// going back; every view is that layout with the rest left out, so the view of Button 2 and its
/// hover picture draw the loop at the same places, w2 -> w1 going back, and that is their mark
/// too. (Before no bands each view walked only its own bindings, and Button 2's marked w1 ->
/// w2.)
#[test]
fn the_view_of_one_control_marks_the_connection_it_draws_going_back() {
    let chart = Chart::new(in_default(
        &[("s1", &["w1"][..]), ("s2", &["w2"][..])],
        &two_waits(),
    ));
    assert_eq!(chart.marks(), set(&["w2-w1"]));
    let button2 = chart.laid(control(2));
    assert_eq!(button2.loop_backs, set(&["w2-w1"]));
    assert_eq!(chart.leftward(&button2), set(&["w2-w1"]));
    assert_eq!(chart.laid(control(1)).loop_backs, set(&["w2-w1"]));
    let hover = chart.laid(Shown::Binding {
        start: "s2".to_owned(),
    });
    assert_eq!(hover.loop_backs, set(&["w2-w1"]));
}

/// 16 S69, S79: the modes are walked in Manage Modes' order, not in the order the file lists
/// the bindings in. Button 1's binding (Combat, listed first) enters the loop at w1, Button 2's
/// (Default, the first mode) at w2: Default's binding draws the loop, so w1 -> w2 is drawn going
/// back and is the mark. Old code: the mark followed the file's order and stayed on w2 -> w1,
/// drawn going forward.
#[test]
fn the_modes_are_walked_in_manage_modes_order_for_the_mark() {
    let chart = Chart::new(profile(
        &[
            ("s1", 1, "Combat", &["w1"][..]),
            ("s2", 2, "Default", &["w2"][..]),
        ],
        &two_waits(),
        TWO_MODES,
    ));
    let laid = chart.laid(Shown::Everything);
    assert_eq!(laid.loop_backs, set(&["w1-w2"]));
    assert_eq!(chart.leftward(&laid), set(&["w1-w2"]));
}

/// 16 S79, S99: in every view (everything, each control, each binding's hover picture) the
/// marked connections are exactly the ones the view draws from right to left, for every shape
/// above that has a Wait box on each loop.
#[test]
fn the_marks_are_the_connections_each_view_draws_right_to_left() {
    let between = || {
        vec![
            node("w1", "wait", &["b"]),
            node("b", PLAIN, &["w2"]),
            node("w2", "wait", &["w1"]),
        ]
    };
    let round = || {
        vec![
            node("a", PLAIN, &["b"]),
            node("b", PLAIN, &["w"]),
            node("w", "wait", &["c"]),
            node("c", PLAIN, &["a"]),
        ]
    };
    let mut charts: Vec<Profile> = vec![
        in_default(&[("s1", &["w1"])], &two_waits()),
        in_default(
            &[("s1", &["w1"])],
            &two_waits().into_iter().rev().collect::<Vec<_>>(),
        ),
        in_default(&[("s1", &["w1"])], &between()),
        in_default(
            &[("s1", &["w1"])],
            &between().into_iter().rev().collect::<Vec<_>>(),
        ),
        in_default(&[("s1", &["w2"])], &two_waits()),
        in_default(&[("s1", &["w1"][..]), ("s2", &["w2"][..])], &two_waits()),
        in_default(&[("s1", &["w2"][..]), ("s2", &["w1"][..])], &between()),
        in_default(
            &[("s1", &["w"])],
            &[node("w", "wait", &["x"]), node("x", PLAIN, &["w"])],
        ),
        in_default(
            &[("s1", &[][..]), ("s2", &[][..]), ("s3", &["x"][..])],
            &[
                node("x", PLAIN, &["w"]),
                laned("w", "wait", Some("s2"), &["x"]),
            ],
        ),
        profile(
            &[
                ("s1", 1, "Combat", &["w1"][..]),
                ("s2", 2, "Default", &["w2"][..]),
            ],
            &two_waits(),
            TWO_MODES,
        ),
    ];
    for entry in ["a", "b", "w", "c"] {
        charts.push(in_default(&[("s1", &[entry])], &round()));
    }
    for profile in charts {
        let chart = Chart::new(profile);
        for shown in chart.views() {
            let laid = chart.laid(shown.clone());
            let leftward = chart.leftward(&laid);
            if shown == Shown::Everything {
                assert!(!leftward.is_empty(), "no loop drawn: {:?}", chart.graph);
            }
            assert_eq!(laid.loop_backs, leftward, "{shown:?} {:?}", chart.graph);
        }
    }
}
