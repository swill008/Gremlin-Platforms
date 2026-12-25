// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the gate leaders' XML (16 S96, S366; gates pass 35 a, 41 a). Each fails on
//! a9e14cddf: there was no `flow::gate_leader`, and a `<binding>` had no `<gate-leader>`.

use super::*;
use crate::profile_xml::parse_element;

const P: Place = Place { x: 610, y: 350 };
const Q: Place = Place { x: 40, y: -8 };

fn start(children: &str) -> Element {
    parse_element(&format!(
        r#"<binding id="s1"><behavior>button</behavior><place x="0" y="0"/><place gate="mode" x="200" y="0"/>{children}<connect id="c1" to="b1"/></binding>"#
    ))
    .unwrap()
}

fn tags(element: &Element) -> Vec<String> {
    element.elements().map(|e| e.tag.clone()).collect()
}

/// A whole leader with the default look writes nothing; a cut one or one with a look writes
/// one `<gate-leader>` after the gate places and before the connections, the Mode gate's first,
/// and reads back as it was.
#[test]
fn a_cut_or_styled_gate_leader_round_trips_after_the_gate_places() {
    let mut element = start("");
    set_gate_leaders(&mut element, &GateLeaders::default());
    assert_eq!(element, start(""), "every binding is whole by default");

    let look = LeaderLook {
        color: "#ff0000".to_owned(),
        ..LeaderLook::default()
    };
    let leaders = GateLeaders {
        mode: GateLeader { cut: None, look },
        claim: GateLeader {
            cut: Some(GateCut::Both { out: Q, into: P }),
            look: LeaderLook::default(),
        },
    };
    set_gate_leaders(&mut element, &leaders);
    assert_eq!(
        tags(&element),
        [
            "behavior",
            "place",
            "place",
            "gate-leader",
            "gate-leader",
            "connect"
        ]
    );
    let claim = element.elements().nth(4).unwrap();
    assert_eq!(claim.attribute("into"), Some("claim"));
    assert_eq!(claim.attribute("cut"), Some("both"));
    assert_eq!(
        (claim.attribute("out-x"), claim.attribute("in-y")),
        (Some("40"), Some("350"))
    );
    assert!(element.elements().nth(3).unwrap().child("look").is_some());
    assert_eq!(gate_leaders_of(&element), leaders);

    // Written again, the old elements go: one per gate, never two.
    set_gate_leaders(&mut element, &leaders);
    assert_eq!(
        tags(&element).iter().filter(|t| *t == GATE_LEADER).count(),
        2
    );
    set_gate_leaders(&mut element, &GateLeaders::default());
    assert_eq!(
        element,
        start(""),
        "rejoined and plain again, nothing is left"
    );
}

/// Each cut writes its free ends only: output `out-x`/`out-y`, input `in-x`/`in-y`, gone none.
#[test]
fn each_cut_writes_only_its_free_ends() {
    for (cut, attributes) in [
        (GateCut::Output(Q), vec!["into", "cut", "out-x", "out-y"]),
        (GateCut::Input(P), vec!["into", "cut", "in-x", "in-y"]),
        (GateCut::Gone, vec!["into", "cut"]),
    ] {
        let mut element = start("");
        let mut leaders = GateLeaders::default();
        leaders.mode.cut = Some(cut);
        set_gate_leaders(&mut element, &leaders);
        let node = element.child(GATE_LEADER).unwrap();
        let names: Vec<&str> = node.attributes.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, attributes, "{cut:?}");
        assert_eq!(gate_leaders_of(&element), leaders);
        assert!(!leaders.is_whole(Gate::Mode) && leaders.is_whole(Gate::Claim));
    }
}

/// A cut the reader can't read (a free end that isn't two numbers, an unknown word) is still
/// cut: it reads as gone, never as whole. An unknown gate is left out; the first for a gate wins.
#[test]
fn a_cut_that_cant_be_read_stays_cut() {
    let element = start(concat!(
        r#"<gate-leader into="mode" cut="output" out-x="a" out-y="1"/>"#,
        r#"<gate-leader into="claim" cut="sideways"/>"#,
        r#"<gate-leader into="claim"/>"#,
        r#"<gate-leader into="pause" cut="gone"/>"#,
    ));
    let leaders = gate_leaders_of(&element);
    assert_eq!(leaders.mode.cut, Some(GateCut::Gone));
    assert_eq!(leaders.claim.cut, Some(GateCut::Gone));
}

/// Freeing an end keeps the other: whole → that end free; one free + the other → both; both
/// free, one put back → the other stays free; a gone leader has no ends.
#[test]
fn freeing_and_putting_back_an_end_keeps_the_other() {
    let whole = GateLeader::default();
    assert_eq!(
        whole.with_free_end(End::Output, Some(Q)),
        Some(Some(GateCut::Output(Q)))
    );
    let out = GateLeader {
        cut: Some(GateCut::Output(Q)),
        ..GateLeader::default()
    };
    assert_eq!(
        out.with_free_end(End::Input, Some(P)),
        Some(Some(GateCut::Both { out: Q, into: P }))
    );
    assert_eq!(out.with_free_end(End::Output, None), Some(None), "rejoined");
    let both = GateLeader {
        cut: Some(GateCut::Both { out: Q, into: P }),
        ..GateLeader::default()
    };
    assert_eq!(
        both.with_free_end(End::Output, None),
        Some(Some(GateCut::Input(P)))
    );
    let gone = GateLeader {
        cut: Some(GateCut::Gone),
        ..GateLeader::default()
    };
    assert_eq!(gone.with_free_end(End::Input, Some(P)), None);
    assert_eq!(GateCut::Gone.free_end(End::Output), None);
}
