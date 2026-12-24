// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): an action used in several places (16 S307-S310): one box per place when it
//! keeps a memory, with copies of the memories below it; one shared box when it keeps none.

use super::*;
use crate::converter::{same_meaning, split_ids, KeptByHand};
use crate::flow::OUT;

fn two_buttons(actions: &[String]) -> String {
    profile(
        16,
        &[
            input("button", "1", "Default", &["r1"]),
            input("button", "2", "Default", &["r2"]),
        ],
        actions,
    )
}

/// 16 S307, S297: a Tempo shared by two buttons keeps a memory, so each button gets its own
/// box with the Tempo's settings; the first keeps the old id, and the report counts the copies.
#[test]
fn a_shared_tempo_becomes_one_box_per_place() {
    let old = two_buttons(&[
        root("r1", "", &["t1"]),
        root("r2", "", &["t1"]),
        tempo("t1", &["v1"], &["v2"]),
        vjoy("v1", 1),
        vjoy("v2", 2),
    ]);
    let (done, new) = converted(&old);
    let tempos = boxes_of_kind(&new, "tempo");
    assert_eq!(tempos.len(), 2, "one Tempo per place");
    let ids = copies_of(&done, "t1");
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], "t1", "the first place keeps the old id");
    assert_eq!(
        done.kept,
        [KeptByHand {
            kind: "tempo".to_owned(),
            places: 2
        }]
    );
    let first = outs(&new, "r1", OUT)[0].to.clone();
    let second = outs(&new, "r2", OUT)[0].to.clone();
    assert_ne!(first, second, "each button reaches its own Tempo");
    assert_eq!(
        crate::converter::old_reader::property_value(tempos[1], "threshold").as_deref(),
        Some("0.5"),
        "the copy has the action's settings"
    );
    assert_eq!(
        boxes_of_kind(&new, "map-to-vjoy").len(),
        2,
        "the outputs stay shared"
    );
    assert_eq!(FlowGraph::of(&new).ins("v1").len(), 2);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S307: a Condition keeps the list the last press took (`condition.rs:531`), so a shared
/// Condition is split too.
#[test]
fn a_shared_condition_becomes_one_box_per_place() {
    let condition = action(
        "k1",
        "condition",
        &format!(
            "{}{}",
            list("true-actions", &["v1"]),
            list("false-actions", &["v2"])
        ),
    );
    let old = two_buttons(&[
        root("r1", "", &["k1"]),
        root("r2", "", &["k1"]),
        condition,
        vjoy("v1", 1),
        vjoy("v2", 2),
    ]);
    let (done, new) = converted(&old);
    assert_eq!(boxes_of_kind(&new, "condition").len(), 2);
    assert_eq!(done.kept.len(), 1);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S309 (question 15 a): a shared Map to vJoy keeps no memory of its own: one box with a
/// connection from each place, and no extra words in the report.
#[test]
fn a_shared_map_to_vjoy_stays_one_box_with_several_connections_in() {
    let old = two_buttons(&[
        root("r1", "", &["v1"]),
        root("r2", "", &["v1"]),
        vjoy("v1", 1),
    ]);
    let (done, new) = converted(&old);
    assert_eq!(boxes_of_kind(&new, "map-to-vjoy").len(), 1);
    assert_eq!(FlowGraph::of(&new).ins("v1").len(), 2);
    assert!(done.kept.is_empty());
    assert!(done.copies.is_empty());
}

/// 16 S308: a shared Chain whose step is a Tempo: each place's Chain has its own Tempo; the
/// output below, with no memory, stays one box.
#[test]
fn copies_carry_their_own_copies_of_the_memories_below() {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}",
            list("chain-0", &["t1"]),
            prop("float", "timeout", "0.0")
        ),
    );
    let old = two_buttons(&[
        root("r1", "", &["c1"]),
        root("r2", "", &["c1"]),
        chain,
        tempo("t1", &["v1"], &[]),
        vjoy("v1", 1),
    ]);
    let (done, new) = converted(&old);
    assert_eq!(boxes_of_kind(&new, "chain").len(), 2);
    assert_eq!(
        boxes_of_kind(&new, "tempo").len(),
        2,
        "no memory shared between places"
    );
    assert_eq!(
        boxes_of_kind(&new, "map-to-vjoy").len(),
        1,
        "no memory below: not copied"
    );
    assert_eq!(done.kept.len(), 2, "the Chain and the Tempo");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S307: the same action twice in one list was two run objects; it is two boxes.
#[test]
fn an_action_twice_in_one_list_is_two_boxes_when_it_keeps_a_memory() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1", "t1"]),
            tempo("t1", &["v1"], &[]),
            vjoy("v1", 1),
        ],
    );
    let (_, new) = converted(&old);
    assert_eq!(boxes_of_kind(&new, "tempo").len(), 2);
}

/// 16 S311, S312: the split ids come back for the OSC rows, every copy's id under the old id.
#[test]
fn the_split_ids_come_back_for_osc_rows() {
    let old = two_buttons(&[
        root("r1", "", &["t1"]),
        root("r2", "", &["t1"]),
        tempo("t1", &["v1"], &[]),
        vjoy("v1", 1),
    ]);
    let (done, new) = converted(&old);
    let ids = split_ids(&done);
    let all = ids.get("t1").expect("t1 was split");
    assert_eq!(all.len(), 2);
    for id in all {
        assert_eq!(
            new.action(id).and_then(|a| a.attribute("type")),
            Some("tempo")
        );
    }
}

/// 16 S307, S309, S297 (checkpoint C, D7): in actions_all the shared Change Mode ("mode-sw", a
/// Switch) and the shared Map to Mouse ("mouse-a", Motion) keep a memory by their kinds'
/// declarations (`keeps_memory`), so each becomes one box per place and the report counts both;
/// a shared box that keeps none (the vJoy "vjoy-b", used in 4 places) stays one box.
#[test]
fn actions_all_keeps_its_shared_change_mode_and_map_to_mouse_as_one_box_per_place() {
    let old = String::from_utf8(fixture("actions_all_v16.xml")).expect("UTF-8");
    let old = old.strip_prefix('\u{feff}').unwrap_or(&old).to_owned();
    let (done, new) = converted(&old);
    assert_eq!(
        done.kept,
        [
            KeptByHand {
                kind: "change-mode".to_owned(),
                places: 2
            },
            KeptByHand {
                kind: "map-to-mouse".to_owned(),
                places: 2
            }
        ]
    );
    let mode_sw = "18ab5d14-88e9-5e8a-b667-25f1885a0912";
    let mouse_a = "2f703ab6-2887-50ae-a0c0-900aa89a057b";
    for (id, kind) in [(mode_sw, "change-mode"), (mouse_a, "map-to-mouse")] {
        let ids = copies_of(&done, id);
        assert_eq!(ids.len(), 2, "{kind}: one box per place");
        let graph = FlowGraph::of(&new);
        for copy in &ids {
            assert_eq!(graph.ins(copy).len(), 1, "{kind} {copy}: one connection in");
            assert_eq!(
                new.action(copy).and_then(|a| a.attribute("type")),
                Some(kind)
            );
        }
    }
    let vjoy_b = "f5380bc0-e5c4-525a-a2af-657080a53ac5";
    assert!(copies_of(&done, vjoy_b).is_empty(), "no memory: not copied");
    assert_eq!(
        FlowGraph::of(&new).ins(vjoy_b).len(),
        4,
        "one box, 4 connections in"
    );
    same_meaning(&old, &done.text).expect("same meaning");
}
