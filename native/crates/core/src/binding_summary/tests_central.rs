// SPDX-License-Identifier: GPL-3.0-only

//! A gate drawn once for several paths (the Binding Flow Editor's central box, 16 S70-S75, S109):
//! the top says what most paths have, a differing path has its own words, the Pause gate's
//! words, and the gate that holds a "not run" reason. Each test fails on the code before the
//! central box: there was no `central` module, and `Gates.pause` was a bool.

use super::central::{central_words, holding_gate};
use super::*;
use crate::flow::StartRef;
use crate::flow_layout::GateKind;
use crate::profile_xml::read;
use crate::usages::tests::{fake_from, Fake};
use crate::wiring::path_record::Reason;
use serde_json::Value;

const DEV: &str = "11111111-1111-4111-8111-111111111111";

fn facts() -> Fake {
    let expected: Value = serde_json::from_str(include_str!("testdata/expected.json")).unwrap();
    fake_from(
        &expected["scenarios"]["everything_there"],
        &expected["key_names"],
    )
}

fn gate(text: &str, state: &str) -> GateText {
    GateText {
        text: text.to_owned(),
        state: state.to_owned(),
    }
}

fn labels(words: &[central::CentralWords]) -> Vec<&str> {
    words.iter().map(|w| w.label.as_str()).collect()
}

/// Combat is current; Default's 6 paths: 4 inherited by Combat, 2 that Combat binds itself
/// (not active). The top has the 4's words and "4 paths" (the number with the top's state).
#[test]
fn the_top_says_what_most_paths_have_and_a_differing_path_has_its_words() {
    let inherited = gate("active (inherited by Combat)", "inherited");
    let off = gate("not active", "not active");
    let rows = [
        ("p1", &inherited),
        ("p2", &inherited),
        ("p3", &inherited),
        ("p4", &inherited),
        ("p5", &off),
        ("p6", &off),
    ];
    let (top, words) = central_words(GateKind::Mode, "Default", &rows);
    assert_eq!(top.title, "Mode: Default");
    assert_eq!(top.state, inherited);
    assert_eq!(top.count, "4 paths");
    assert_eq!(
        top.tip,
        "Mode: Default \u{b7} active (inherited by Combat) \u{b7} 4 paths"
    );
    assert_eq!(labels(&words), ["", "", "", "", "not active", "not active"]);
    let starts: Vec<&str> = words.iter().map(|w| w.start.as_str()).collect();
    assert_eq!(starts, ["p1", "p2", "p3", "p4", "p5", "p6"]);
    assert_eq!(words[4].state, off);
    assert_eq!(words[0].state, inherited);
}

/// 2 against 2: the top path's state, "2 paths"; a one-path gate says "1 path".
#[test]
fn a_tie_takes_the_top_paths_state() {
    let off = gate("not active", "not active");
    let on = gate("active", "active");
    let rows = [("a", &off), ("b", &on), ("c", &on), ("d", &off)];
    let (top, words) = central_words(GateKind::Mode, "Default", &rows);
    assert_eq!(top.state, off);
    assert_eq!(top.count, "2 paths");
    assert_eq!(labels(&words), ["", "active", "active", ""]);
    let (top, _) = central_words(GateKind::Claim, "Default", &[("a", &on)]);
    assert_eq!(
        (top.title.as_str(), top.count.as_str()),
        ("Claim", "1 path")
    );
    let (top, words) = central_words(GateKind::Pause, "Default", &[]);
    assert_eq!(
        (top.title.as_str(), top.count.as_str()),
        ("Pause", "0 paths")
    );
    assert!(words.is_empty());
}

fn pause_profile() -> Profile {
    let text = format!(
        "<profile version=\"17\"><inputs>\
         <input><device-id>{DEV}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"s1-pr\" to=\"pr\"/></binding>\
         <binding id=\"s2\"><behavior>button</behavior><connect id=\"s2-k\" to=\"k\"/></binding>\
         </input></inputs><settings><startup-mode>Last Active</startup-mode></settings>\
         <library><action id=\"pr\" type=\"pause-resume\"/>\
         <action id=\"k\" type=\"map-to-keyboard\"><input>\
         <property type=\"int\"><name>scan-code</name><value>30</value></property>\
         <property type=\"bool\"><name>is-extended</name><value>False</value></property>\
         </input></action></library>\
         <modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    );
    read(&text).unwrap()
}

/// 16 S75: while paused, a path to Pause and Resume says "runs while paused" (active) and
/// another "paused" (not active); while running there is no Pause gate.
#[test]
fn the_pause_gate_says_paused_or_runs_while_paused() {
    let (profile, facts) = (pause_profile(), facts());
    let graph = FlowGraph::of(&profile);
    let start_of = |id: &str| -> StartRef {
        graph
            .starts()
            .iter()
            .find(|s| s.start == id)
            .cloned()
            .unwrap()
    };
    let pause = |id: &str, paused: bool| {
        gates_in(&graph, &profile, &start_of(id), &facts, "Default", paused).pause
    };
    assert_eq!(pause("s1", true), Some(gate("runs while paused", "active")));
    assert_eq!(pause("s2", true), Some(gate("paused", "not active")));
    assert_eq!(pause("s1", false), None);
    assert_eq!(pause("s2", false), None);
    let json = serde_json::to_value(gates_in(
        &graph,
        &profile,
        &start_of("s2"),
        &facts,
        "Default",
        false,
    ))
    .unwrap();
    assert!(json.get("pause").is_none(), "{json}");
}

/// 16 S109: Paused is held by the Pause gate; the other reasons by the Mode gate.
#[test]
fn paused_is_held_by_the_pause_gate() {
    assert_eq!(holding_gate(&Reason::Paused), GateKind::Pause);
    let others = [
        Reason::AnotherMode {
            mode: "Combat".to_owned(),
        },
        Reason::OutOfRange,
        Reason::LeftOut {
            boxes: vec!["Wait".to_owned()],
        },
    ];
    for reason in &others {
        assert_eq!(holding_gate(reason), GateKind::Mode, "{reason:?}");
    }
}

/// 16 S109, 43 a: a detached leader's reason sits on the gate that leader goes into.
#[test]
fn a_detached_leader_is_held_by_its_own_gate() {
    use crate::flow::Gate;
    let claim = Reason::GateDetached { gate: Gate::Claim };
    assert_eq!(holding_gate(&claim), GateKind::Claim);
    let mode = Reason::GateDetached { gate: Gate::Mode };
    assert_eq!(holding_gate(&mode), GateKind::Mode);
}
