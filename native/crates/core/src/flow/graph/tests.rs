// SPDX-License-Identifier: GPL-3.0-only

//! The walker of connections, on graphs built by hand with `FlowGraph::from_parts`. `test-box`
//! is an undeclared kind (its points are its connections' points in file order); `wait` is the
//! Wait box; `tempo`'s points (short, then long) come from the registry's frozen table.

use super::*;
use crate::profile_xml::parse_element;

fn start(id: &str, n: u32) -> StartRef {
    StartRef {
        device: "11111111-1111-4111-8111-111111111111".to_owned(),
        input_type: "button".to_owned(),
        input_id: n.to_string(),
        mode: "Default".to_owned(),
        start: id.to_owned(),
        n,
    }
}

/// A start with one connection to each of `to`, numbered in order.
fn start_to(id: &str, n: u32, to: &[&str]) -> (StartRef, Vec<BoxConnection>) {
    let connections = to
        .iter()
        .enumerate()
        .map(|(i, to)| BoxConnection {
            id: format!("{id}-{to}"),
            from: id.to_owned(),
            point: OUT.to_owned(),
            to: (*to).to_owned(),
            order: u32::try_from(i + 1).unwrap(),
            look: crate::flow::LeaderLook::default(),
        })
        .collect();
    (start(id, n), connections)
}

/// A box of `kind` with a connection from point `out` to each of `to`; a connection's id is
/// `<from>-<to>`.
fn node(id: &str, kind: &str, to: &[&str]) -> String {
    let connects: String = to
        .iter()
        .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
        .collect();
    format!(r#"<action id="{id}" type="{kind}">{connects}</action>"#)
}

fn boxes(nodes: &[String]) -> Vec<Element> {
    let library = parse_element(&format!("<library>{}</library>", nodes.concat())).unwrap();
    library.elements().cloned().collect()
}

fn graph(starts: Vec<(StartRef, Vec<BoxConnection>)>, nodes: &[String]) -> FlowGraph {
    FlowGraph::from_parts(starts, &boxes(nodes))
}

fn ids(list: &[&str]) -> Vec<BoxId> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

fn set(list: &[&str]) -> HashSet<String> {
    list.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn reach_on_a_looped_graph_ends_and_lists_each_box_once() {
    // s1 → a → b → c → a (a loop with no Wait box, as a damaged file may hold), and a → d.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[
            node("a", "test-box", &["b", "d"]),
            node("b", "test-box", &["c"]),
            node("c", "test-box", &["a"]),
            node("d", "test-box", &[]),
        ],
    );
    assert_eq!(g.reach(&["s1"]), ids(&["a", "b", "c", "d"]));
    assert_eq!(g.reach(&["c"]), ids(&["c", "a", "b", "d"]));
    assert_eq!(g.reach(&["d", "s1", "d"]), ids(&["d", "a", "b", "c"]));
    assert_eq!(g.reach(&["missing"]), Vec::<BoxId>::new());
}

#[test]
fn reach_runs_each_connection_to_its_end_before_the_next() {
    // 16 S19: s1's first connection goes to a, whose whole path runs before s1's second (to e).
    let g = graph(
        vec![start_to("s1", 1, &["a", "e"])],
        &[
            node("e", "test-box", &[]),
            node("a", "test-box", &["b"]),
            node("b", "test-box", &["c"]),
            node("c", "test-box", &[]),
        ],
    );
    assert_eq!(g.reach(&["s1"]), ids(&["a", "b", "c", "e"]));
}

#[test]
fn would_loop_without_wait_is_true_for_a_to_b_to_a_and_false_through_a_wait() {
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &["b"]), node("b", "test-box", &[])],
    );
    assert!(g.would_loop_without_wait("b", "a"));
    assert!(g.would_loop_without_wait("a", "a"), "a box to itself");
    assert!(
        !g.would_loop_without_wait("a", "b"),
        "a second a → b is no loop"
    );
    assert!(
        !g.would_loop_without_wait("s1", "b"),
        "nothing leads into a start"
    );
    assert!(!g.would_loop_without_wait("b", "missing"));

    // a → w (a Wait box) → b: b → a would loop through the Wait box.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[
            node("a", "test-box", &["w"]),
            node("w", "wait", &["b"]),
            node("b", "test-box", &[]),
        ],
    );
    assert!(!g.would_loop_without_wait("b", "a"));
    assert!(!g.would_loop_without_wait("b", "w"), "into the Wait box");
    assert!(!g.would_loop_without_wait("w", "a"), "out of the Wait box");
    assert!(!g.would_loop_without_wait("w", "w"));

    // Two ways back from b to a, one through the Wait box and one not: still a loop without one.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[
            node("a", "test-box", &["w", "x"]),
            node("w", "wait", &["b"]),
            node("x", "test-box", &["b"]),
            node("b", "test-box", &[]),
        ],
    );
    assert!(g.would_loop_without_wait("b", "a"));
}

#[test]
fn loops_without_wait_on_a_three_box_loop_lists_its_boxes() {
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["w"])],
        &[
            node("a", "test-box", &["b"]),
            node("b", "test-box", &["c", "d"]),
            node("c", "test-box", &["a"]),
            node("d", "test-box", &[]),
            // A loop through a Wait box is allowed (16 S24).
            node("w", "wait", &["x"]),
            node("x", "test-box", &["w"]),
            // A box connected to itself.
            node("e", "test-box", &["e"]),
        ],
    );
    assert_eq!(
        g.loops_without_wait(),
        vec![ids(&["a", "b", "c"]), ids(&["e"])]
    );
}

#[test]
fn loops_without_wait_name_each_loop_in_walk_order_from_its_first_box() {
    // Given in the order c, a, b: the loop starts at c and is walked c → a → b.
    let g = graph(
        vec![],
        &[
            node("c", "test-box", &["a"]),
            node("a", "test-box", &["b"]),
            node("b", "test-box", &["c"]),
            node("p", "test-box", &["q"]),
            node("q", "test-box", &["p"]),
        ],
    );
    assert_eq!(
        g.loops_without_wait(),
        vec![ids(&["c", "a", "b"]), ids(&["p", "q"])]
    );
    assert!(graph(vec![], &[node("w", "wait", &["w"])])
        .loops_without_wait()
        .is_empty());
}

#[test]
fn a_long_chain_and_a_long_loop_are_walked_without_deep_recursion() {
    // 06 S200: no walk recurses, so a chain of 50 000 boxes neither hangs nor overflows.
    let count = 50_000;
    let nodes: Vec<String> = (0..count)
        .map(|i| {
            node(
                &format!("b{i}"),
                "test-box",
                &[&format!("b{}", (i + 1) % count)],
            )
        })
        .collect();
    let g = graph(vec![start_to("s1", 1, &["b0"])], &nodes);
    assert_eq!(g.reach(&["s1"]).len(), count);
    let loops = g.loops_without_wait();
    assert_eq!(loops.len(), 1);
    assert_eq!(loops[0].len(), count);
    assert!(g.would_loop_without_wait("b5", "b6"));
    assert!(g.loop_returns().is_empty());
}

#[test]
fn loop_returns_name_the_connection_a_wait_box_sends_back_round_a_loop() {
    // s1 -> w -> x -> w: the Wait box's connection that leads back to it is w -> x.
    let g = graph(
        vec![start_to("s1", 1, &["w"])],
        &[node("w", "wait", &["x"]), node("x", "test-box", &["w"])],
    );
    assert_eq!(g.loop_returns(), set(&["w-x"]));

    // s1 -> a -> w -> a (16 S79): the Wait box sends back to the earlier box.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &["w"]), node("w", "wait", &["a"])],
    );
    assert_eq!(g.loop_returns(), set(&["w-a"]));

    // A longer way round: a -> b -> w -> c -> a; the return is w -> c.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[
            node("a", "test-box", &["b"]),
            node("b", "test-box", &["w"]),
            node("w", "wait", &["c"]),
            node("c", "test-box", &["a"]),
        ],
    );
    assert_eq!(g.loop_returns(), set(&["w-c"]));

    // A loop no start reaches gives the same answer.
    let g = graph(
        vec![],
        &[
            node("x", "test-box", &["w"]),
            node("w", "wait", &["x"]),
            node("in", "test-box", &["w"]),
        ],
    );
    assert_eq!(g.loop_returns(), set(&["w-x"]));

    // A Wait box's connection that leads on, not back, is no return.
    let g = graph(
        vec![start_to("s1", 1, &["w"])],
        &[
            node("w", "wait", &["x", "y"]),
            node("x", "test-box", &["w"]),
            node("y", "test-box", &[]),
        ],
    );
    assert_eq!(g.loop_returns(), set(&["w-x"]));

    // A loop without a Wait box has no return.
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &["b"]), node("b", "test-box", &["a"])],
    );
    assert!(g.loop_returns().is_empty());
}

#[test]
fn loop_returns_are_the_same_whichever_box_a_loop_is_entered_at() {
    // 16 S79: s1 -> a -> w -> a, plus s2 -> w; and s3 -> a -> b -> w -> c -> a with s4 -> c.
    // The second entry into the loop changes nothing.
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["w"])],
        &[node("a", "test-box", &["w"]), node("w", "wait", &["a"])],
    );
    assert_eq!(g.loop_returns(), set(&["w-a"]));

    let loop_boxes = [
        node("a", "test-box", &["b"]),
        node("b", "test-box", &["w"]),
        node("w", "wait", &["c"]),
        node("c", "test-box", &["a"]),
    ];
    for entry in ["a", "b", "w", "c"] {
        let g = graph(vec![start_to("s1", 1, &[entry])], &loop_boxes);
        assert_eq!(g.loop_returns(), set(&["w-c"]), "entered at {entry}");
    }
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["c"])],
        &loop_boxes,
    );
    assert_eq!(g.loop_returns(), set(&["w-c"]));
}

#[test]
fn ids_are_compared_the_way_the_profile_reader_compares_them() {
    // A hand-edited file: a connection's `to` written with braces and capitals, a box's id plain.
    let id = "1a1c0000-0000-4000-8000-00000000000a";
    let other = "1a1c0000-0000-4000-8000-00000000000b";
    let braced = format!("{{{}}}", id.to_uppercase());
    let g = graph(
        vec![start_to("s1", 1, &[braced.as_str()])],
        &[
            node(id, "test-box", &[other]),
            node(&other.to_uppercase(), "test-box", &[]),
        ],
    );
    assert_eq!(g.reach(&["s1"]), ids(&[id, &other.to_uppercase()]));
    assert_eq!(g.ins(id).len(), 1);
    assert_eq!(g.ins(&braced).len(), 1);
    assert_eq!(g.kind(&braced.to_lowercase()), Some("test-box"));
    assert_eq!(g.starts_reaching(other).len(), 1);
}

#[test]
fn a_box_keeps_its_lane_for_the_layout() {
    let g = graph(
        vec![],
        &[
            r#"<action id="a" type="test-box"><lane mode="Flight" binding="s9"/></action>"#
                .to_owned(),
            r#"<action id="b" type="test-box"><lane mode="Ground"/></action>"#.to_owned(),
            node("c", "test-box", &[]),
        ],
    );
    let lane = g.lane("a").unwrap();
    assert_eq!(
        (lane.mode.as_str(), lane.binding.as_deref()),
        ("Flight", Some("s9"))
    );
    let lane = g.lane("b").unwrap();
    assert_eq!(
        (lane.mode.as_str(), lane.binding.as_deref()),
        ("Ground", None)
    );
    assert_eq!(g.lane("c"), None);
    assert_eq!(g.lane("missing"), None);
}

/// 08 S2, S142 (Y-4): what an input covers is what its starts reach, then the boxes their lane
/// keeps with what those reach, each once; another start's lane box and a box no one keeps are
/// not covered.
#[test]
fn covered_by_is_the_reach_then_the_boxes_the_starts_lanes_keep() {
    let laned = |id: &str, binding: &str, to: &[&str]| {
        let connects: String = to
            .iter()
            .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
            .collect();
        format!(
            r#"<action id="{id}" type="test-box">{connects}<lane mode="Default" binding="{binding}"/></action>"#
        )
    };
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["b"])],
        &[
            node("a", "test-box", &["b"]),
            node("b", "test-box", &[]),
            laned("kept", "s1", &["after", "a"]),
            node("after", "test-box", &[]),
            laned("other", "s2", &[]),
            node("loose", "test-box", &[]),
        ],
    );
    assert_eq!(g.covered_by(&["s1"]), ids(&["a", "b", "kept", "after"]));
    assert_eq!(
        g.reach(&["s1"]),
        ids(&["a", "b"]),
        "reach alone leaves the lane out"
    );
    assert_eq!(g.covered_by(&["s2"]), ids(&["b", "other"]));
    assert_eq!(
        g.covered_by(&["s1", "s2"]),
        ids(&["a", "b", "kept", "after", "other"])
    );
    assert_eq!(g.covered_by(&[]), Vec::<BoxId>::new());
}

/// 16 S9, 04 S14, 3.1 (the one delete rule): a box stays while the file holds it: a start
/// reaches it, or a box with a lane leads to it, whether the lane names a start, a start that is
/// gone, or none; only a box nothing holds is not covered. Fails on 463e249a6: `is_covered` was
/// `covered_by` over every start, so a box held only by a lane with no binding or a gone start's
/// lane (`mode-only`, `under`, `orphan`), which a save writes, was not covered.
#[test]
fn is_covered_is_what_every_start_and_every_lane_box_hold() {
    let laned = |id: &str, lane: &str, to: &[&str]| {
        let connects: String = to
            .iter()
            .map(|to| format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#))
            .collect();
        format!(r#"<action id="{id}" type="test-box">{connects}{lane}</action>"#)
    };
    let uuid = "1a1c0000-0000-4000-8000-00000000000c";
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &[])],
        &[
            node("a", "test-box", &[]),
            laned("kept", r#"<lane mode="Default" binding="s2"/>"#, &["after"]),
            node("after", "test-box", &[uuid]),
            node(uuid, "test-box", &[]),
            laned("mode-only", r#"<lane mode="Default"/>"#, &["under"]),
            node("under", "test-box", &[]),
            laned("orphan", r#"<lane mode="Default" binding="gone"/>"#, &[]),
            node("loose", "test-box", &[]),
        ],
    );
    for covered in ["a", "kept", "after", "mode-only", "under", "orphan"] {
        assert!(g.is_covered(covered), "{covered} is covered");
    }
    assert!(
        g.is_covered(&format!("{{{}}}", uuid.to_uppercase())),
        "ids compare as the reader compares them"
    );
    for loose in ["loose", "missing"] {
        assert!(!g.is_covered(loose), "{loose} is not covered");
    }
    assert_eq!(
        g.held(),
        ids(&["a", "kept", "after", uuid, "mode-only", "under", "orphan"]),
        "the starts' reach first, then the lane boxes' in box order"
    );
}

/// 04 S14, S46; 05 S48 (the one rule, split by holder): `held_by` is what the holders it
/// accepts reach, starts and lane boxes alike, so "the boxes only these hold" is one holder set
/// less the others. Fails on 463e249a6: there was no `held_by` (each caller listed its own
/// sources).
#[test]
fn held_by_takes_only_the_holders_it_accepts() {
    let g = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["b"])],
        &[
            node("a", "test-box", &["shared"]),
            node("b", "test-box", &["shared"]),
            node("shared", "test-box", &[]),
            node("parked", "test-box", &["after"])
                .replace("</action>", r#"<lane mode="Combat"/></action>"#),
            node("after", "test-box", &["a"]),
        ],
    );
    let combat =
        g.held_by(&|holder| matches!(holder, Holder::Laned(_, lane) if lane.mode == "Combat"));
    assert_eq!(combat, ids(&["parked", "after", "a", "shared"]));
    let s1 = g.held_by(&|holder| matches!(holder, Holder::Start(start) if start.start == "s1"));
    assert_eq!(s1, ids(&["a", "shared"]));
    assert_eq!(g.held_by(&|_| false), Vec::<BoxId>::new());
    assert_eq!(g.held(), ids(&["a", "shared", "b", "parked", "after"]));
}

/// 16 S5: a box of a kind the Run doesn't know passes nothing on. On the Run's graph (told its
/// unknown boxes) a press reaches the box but nothing past it, and a Pause box only past it opens
/// no way while paused; what the file holds still goes past it, so the save keeps those boxes.
/// Fails on 463e249a6: there was no `passing_nothing_on`, and `reach` and `on_paths_to` went
/// past an unknown box ("past" was in s1's reach and "p" opened the way u -> p while paused).
#[test]
fn a_box_that_passes_nothing_on_stops_what_a_press_reaches_but_not_what_the_file_holds() {
    let make = || {
        graph(
            vec![start_to("s1", 1, &["a", "u"])],
            &[
                node("a", "test-box", &["p2"]),
                node("u", "gizmo", &["past", "p"]),
                node("past", "test-box", &[]),
                node("p", "pause-resume", &[]),
                node("p2", "pause-resume", &[]),
            ],
        )
    };
    let plain = make();
    assert_eq!(plain.reach(&["s1"]), ids(&["a", "p2", "u", "past", "p"]));
    let keeps_running = |id: &str| id == "p" || id == "p2";
    assert_eq!(
        plain.on_paths_to("s1", &keeps_running),
        set(&["a", "p2", "u", "p"])
    );

    let run = make().passing_nothing_on(["u"]);
    assert_eq!(
        run.reach(&["s1"]),
        ids(&["a", "p2", "u"]),
        "u is reached; nothing past it"
    );
    assert_eq!(run.reach(&["past"]), ids(&["past"]));
    assert_eq!(run.on_paths_to("s1", &keeps_running), set(&["a", "p2"]));
    assert!(
        run.on_paths_to("s1", &|id: &str| id == "p").is_empty(),
        "a Pause box only past u opens no way"
    );
    assert_eq!(
        run.covered_by(&["s1"]),
        plain.covered_by(&["s1"]),
        "an input still holds the boxes past u"
    );
    assert_eq!(run.held(), plain.held(), "the save still writes them");
}

/// 16 S5: a way into a Pause box that runs back through an unknown box is cut there too: the
/// unknown box is not on the way, though it leads to a box that is. Fails on 463e249a6 (no
/// `passing_nothing_on`; `u` was on the way, `u -> x -> b -> p`).
#[test]
fn a_way_back_through_a_box_that_passes_nothing_on_is_no_way() {
    let g = graph(
        vec![start_to("s1", 1, &["u", "b"])],
        &[
            node("u", "gizmo", &["x"]),
            node("x", "test-box", &["b"]),
            node("b", "test-box", &["p"]),
            node("p", "pause-resume", &[]),
        ],
    )
    .passing_nothing_on(["u"]);
    assert_eq!(g.on_paths_to("s1", &|id: &str| id == "p"), set(&["b", "p"]));
}

#[test]
fn out_and_outs_follow_the_kinds_point_order_then_the_numbers() {
    let tempo = r#"<action id="t" type="tempo">
        <connect id="l1" point="long" to="x"/>
        <connect id="s1" point="short" to="y"/>
        <connect id="l2" point="long" to="z"/>
        <connect id="s2" point="short" to="x"/>
    </action>"#;
    let g = graph(
        vec![start_to("st", 1, &["t"])],
        &[
            tempo.to_owned(),
            node("x", "test-box", &[]),
            node("y", "test-box", &[]),
            node("z", "test-box", &[]),
        ],
    );
    let named = |list: Vec<&BoxConnection>| -> Vec<(String, u32)> {
        list.into_iter().map(|c| (c.id.clone(), c.order)).collect()
    };
    assert_eq!(
        named(g.outs("t")),
        [("s1", 1), ("s2", 2), ("l1", 1), ("l2", 2)].map(|(id, n)| (id.to_owned(), n))
    );
    assert_eq!(
        named(g.out("t", "long").iter().collect()),
        [("l1".to_owned(), 1), ("l2".to_owned(), 2)]
    );
    assert!(g.out("t", "nowhere").is_empty());
    assert!(g.out("missing", OUT).is_empty());
    assert_eq!(g.out("st", OUT).len(), 1);
    assert_eq!(g.out("st", OUT)[0].from, "st");

    let into_x: Vec<&str> = g.ins("x").iter().map(|c| c.id.as_str()).collect();
    assert_eq!(into_x, ["s2", "l1"]);
    assert_eq!(g.ins("t").len(), 1);
    assert!(g.ins("st").is_empty());
}

#[test]
fn a_start_connection_takes_its_from_from_the_start() {
    let mut list = start_to("s1", 1, &["a"]);
    list.1[0].from = "someone-else".to_owned();
    let g = graph(vec![list], &[node("a", "test-box", &[])]);
    assert_eq!(g.ins("a")[0].from, "s1");
    assert_eq!(g.starts_reaching("a"), vec![start("s1", 1)]);
}

#[test]
fn kind_is_the_boxs_type_and_none_for_a_start() {
    let g = graph(
        vec![start_to("s1", 1, &["w"])],
        &[node("w", "wait", &[]), node("w", "test-box", &[])],
    );
    assert_eq!(
        g.kind("w"),
        Some("wait"),
        "the first box with an id is kept"
    );
    assert_eq!(g.kind("s1"), None);
    assert_eq!(g.kind("missing"), None);
    assert_eq!(g.boxes(), ids(&["w"]).as_slice());
    assert_eq!(g.starts(), &[start("s1", 1)]);
}

#[test]
fn starts_reaching_lists_the_users_of_a_shared_box_in_start_order() {
    let g = graph(
        vec![
            start_to("s1", 1, &["a"]),
            start_to("s2", 2, &["b"]),
            start_to("s3", 3, &["d"]),
        ],
        &[
            node("a", "test-box", &["c"]),
            node("b", "test-box", &["c"]),
            node("c", "test-box", &["b"]),
            node("d", "test-box", &[]),
        ],
    );
    assert_eq!(g.starts_reaching("c"), vec![start("s1", 1), start("s2", 2)]);
    assert_eq!(g.starts_reaching("d"), vec![start("s3", 3)]);
    assert!(g.starts_reaching("missing").is_empty());
}

#[test]
fn on_paths_to_keeps_only_the_way_to_a_target() {
    // 06 S36: while paused, s1 runs only a → p (p keeps running); v and its box after are left.
    let g = graph(
        vec![start_to("s1", 1, &["a", "v"])],
        &[
            node("a", "test-box", &["p", "v"]),
            node("p", "pause-resume", &[]),
            node("v", "test-box", &["after"]),
            node("after", "test-box", &[]),
        ],
    );
    let keeps_running = |id: &str| id == "p";
    assert_eq!(g.on_paths_to("s1", &keeps_running), set(&["a", "p"]));
    assert!(g.on_paths_to("s1", &|_: &str| false).is_empty());
    assert_eq!(
        g.on_paths_to("v", &|id: &str| id == "after"),
        set(&["v", "after"])
    );
}

#[test]
fn a_connection_to_a_missing_box_is_kept_but_leads_nowhere() {
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &["gone"])],
    );
    assert_eq!(g.reach(&["s1"]), ids(&["a"]));
    assert_eq!(g.outs("a").len(), 1);
    assert_eq!(g.ins("gone").len(), 1);
    assert!(g.loops_without_wait().is_empty());
    assert!(g.loop_returns().is_empty());
}

/// 16 S70 (gates as leaders): a start whose gate leader is not whole is cut. The press reaches
/// nothing from it, what the file holds still goes past it, and the Mode gate counts before the
/// Claim gate. Fails without the cut: `reach` followed every connection.
#[test]
fn a_cut_start_reaches_nothing_but_its_boxes_are_still_held() {
    let nodes = [
        node("a", "test-box", &["b"]),
        node("b", "test-box", &[]),
        node("c", "test-box", &[]),
    ];
    let whole = graph(
        vec![start_to("s1", 1, &["a"]), start_to("s2", 2, &["c"])],
        &nodes,
    );
    assert_eq!(whole.gate_cut("s1"), None);
    assert_eq!(whole.reach(&["s1"]), ids(&["a", "b"]));
    let g = whole.with_detached_gates([("s1", vec![Gate::Claim, Gate::Mode])]);
    assert_eq!(g.gate_cut("s1"), Some(Gate::Mode));
    assert_eq!(g.gate_cut("s2"), None);
    assert!(g.reach(&["s1"]).is_empty());
    assert_eq!(g.reach(&["s2"]), ids(&["c"]));
    assert_eq!(g.covered_by(&["s1"]), ids(&["a", "b"]));
    assert!(g.is_covered("b"));
    assert!(g.on_paths_to("s1", &|_: &str| true).is_empty());
}

/// 16 S71, 40 a: a Claim cut counts only while the path has a Claim gate. An Xbox-only path keeps
/// the cut but unused; a vJoy output on it brings the cut back.
#[test]
fn a_claim_cut_counts_only_while_the_path_has_a_claim_gate() {
    let detached = [("s1", vec![Gate::Claim])];
    let xbox = graph(
        vec![start_to("s1", 1, &["x"])],
        &[node("x", "map-to-xbox", &[])],
    )
    .with_detached_gates(detached.clone());
    assert!(!xbox.has_claim_gate("s1"));
    assert_eq!(xbox.gate_cut("s1"), None);
    assert_eq!(xbox.reach(&["s1"]), ids(&["x"]));
    let both = graph(
        vec![start_to("s1", 1, &["x", "v"])],
        &[node("x", "map-to-xbox", &[]), node("v", "map-to-vjoy", &[])],
    )
    .with_detached_gates(detached);
    assert!(both.has_claim_gate("s1"));
    assert_eq!(both.gate_cut("s1"), Some(Gate::Claim));
    assert!(both.reach(&["s1"]).is_empty());
}

/// The Xbox-only rule needs outputs: a path with none has its Claim gate.
#[test]
fn a_path_with_no_output_has_a_claim_gate() {
    let g = graph(
        vec![start_to("s1", 1, &["a"])],
        &[node("a", "test-box", &[])],
    );
    assert!(g.has_claim_gate("s1"));
}
