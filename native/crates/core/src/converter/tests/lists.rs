// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): lists become numbered connections (16 S290, S314), old files of every old
//! version are found and converted (16 S279), and the old fixtures pass the check (16 S292).

use super::*;
use crate::converter::{convert_profile_text, is_old_layout_profile, same_meaning, ConvertError};
use crate::flow::OUT;

/// 16 S290: a root's list is the start's connections, numbered in the list's order; the start
/// keeps the root's id and the root's label is its Note.
#[test]
fn a_root_list_becomes_the_start_connections_in_order() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "Fire", &["v1", "v2"]),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let (done, new) = converted(&old);
    assert!(!is_old_layout_profile(&done.text), "nothing old is left");
    assert!(done.text.contains("<profile version=\"17\">"));
    let binding = &new.inputs[0].bindings[0];
    assert_eq!(
        binding.id, "r1",
        "a converted file keeps the old Root's id as the start's id"
    );
    assert_eq!(binding.note, "Fire");
    assert_eq!(binding.behavior, "button");
    let to: Vec<&str> = binding.connections.iter().map(|c| c.to.as_str()).collect();
    assert_eq!(to, ["v1", "v2"]);
    assert_eq!(binding.connections[1].order, 2);
    assert!(new.action("r1").is_none(), "the Root is not a box any more");
    assert!(
        done.kept.is_empty(),
        "nothing kept by hand: no extra words (16 S297)"
    );
    same_meaning(&old, &done.text).expect("same controls, actions and outputs");
}

/// Stage 1 question 1 a: the old program's default label "Root" is not carried as a Note;
/// any other label is (above), and the check agrees.
#[test]
fn the_default_root_label_is_not_a_note() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "Root", &["v1"]), vjoy("v1", 1)],
    );
    let (done, new) = converted(&old);
    assert_eq!(new.inputs[0].bindings[0].note, "");
    assert!(!done.text.contains("<note>"), "{}", done.text);
    same_meaning(&old, &done.text).expect("the check drops the default label too");
}

/// 16 S290: named lists become the kind's points, found by their tag (a Tempo's long list
/// first in the file still becomes `long`).
#[test]
fn named_lists_become_points_found_by_tag() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["t1"]),
            tempo("t1", &["v1"], &["v2", "v3"]),
            vjoy("v1", 1),
            vjoy("v2", 2),
            vjoy("v3", 3),
        ],
    );
    let (_, new) = converted(&old);
    let short: Vec<String> = outs(&new, "t1", "short")
        .into_iter()
        .map(|c| c.to)
        .collect();
    let long: Vec<String> = outs(&new, "t1", "long").into_iter().map(|c| c.to).collect();
    assert_eq!(short, ["v1"]);
    assert_eq!(long, ["v2", "v3"]);
    let tempo = new.action("t1").expect("the Tempo box");
    assert!(
        tempo.child("short-actions").is_none() && tempo.child("long-actions").is_none(),
        "no box keeps a list (16 S1)"
    );
}

/// 16 S23: a Chain's `chain-N` lists become its steps, empty ones counted, and `steps` is set.
#[test]
fn a_chain_gets_steps_and_numbered_points() {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}{}{}",
            list("chain-0", &["v1"]),
            list("chain-1", &[]),
            list("chain-2", &["v2"]),
            prop("float", "timeout", "0.0")
        ),
    );
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["c1"]), chain, vjoy("v1", 1), vjoy("v2", 2)],
    );
    let (_, new) = converted(&old);
    let chain = new.action("c1").expect("the Chain box");
    assert_eq!(
        crate::converter::old_reader::property_value(chain, "steps").as_deref(),
        Some("3")
    );
    assert_eq!(kinds_after(&new, "c1", "1"), ["map-to-vjoy"]);
    assert!(
        outs(&new, "c1", "2").is_empty(),
        "the empty step stays a step"
    );
    assert_eq!(outs(&new, "c1", "3")[0].to, "v2");
}

/// Job 56: the converted Chain holds `steps` where its writer puts it (after `timeout`, before
/// the label and activation mode), so a converted file and a written one agree.
#[test]
fn a_converted_chain_puts_steps_where_its_writer_does() {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}{}{}",
            list("chain-0", &["v1"]),
            prop("float", "timeout", "0.2"),
            prop("string", "action-label", "Chain"),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    );
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["c1"]), chain, vjoy("v1", 1)],
    );
    let (_, new) = converted(&old);
    let names: Vec<String> = new
        .action("c1")
        .expect("the Chain box")
        .elements()
        .filter(|e| e.tag == "property")
        .filter_map(|p| p.child("name").and_then(crate::profile_xml::Element::text))
        .collect();
    assert_eq!(
        names,
        ["timeout", "steps", "action-label", "activation-mode"]
    );
}

/// 05 S152, 16 S17, S314: an action after a Response Curve got the curved value, so it is
/// connected from the curve's out point; one before it keeps the start.
#[test]
fn actions_after_a_value_changer_follow_its_out_point() {
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["v0", "rc", "v1", "v2"]),
            vjoy("v0", 9),
            curve("rc"),
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(
        kinds_after(&new, "r1", OUT),
        ["map-to-vjoy", "response-curve"]
    );
    let after: Vec<String> = outs(&new, "rc", OUT).into_iter().map(|c| c.to).collect();
    assert_eq!(after, ["v1", "v2"], "in the old order, after the curve");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S314: a Merge Axis set the merged value before its own list ran, and the actions after it
/// got it too: they follow its own connections on its out point.
#[test]
fn actions_after_a_merge_axis_follow_its_own_connections() {
    let merge = action(
        "m1",
        "merge-axis",
        &format!(
            "{}{}",
            list("actions", &["v1"]),
            prop("string", "operation", "average")
        ),
    );
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["m1", "v2"]),
            merge,
            vjoy("v1", 1),
            vjoy("v2", 2),
        ],
    );
    let (_, new) = converted(&old);
    let after: Vec<String> = outs(&new, "m1", OUT).into_iter().map(|c| c.to).collect();
    assert_eq!(after, ["v1", "v2"]);
    assert!(kinds_after(&new, "r1", OUT) == ["merge-axis"]);
}

/// 16 S314, S296: a value changer inside a Condition changed what the actions after the
/// Condition got; connections can't keep that, so the file fails with the reason.
#[test]
fn a_value_changer_inside_a_condition_with_actions_after_it_fails_the_file() {
    let condition = action(
        "k1",
        "condition",
        &format!(
            "{}{}",
            list("true-actions", &["rc"]),
            list("false-actions", &[])
        ),
    );
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k1", "v1"]),
            condition,
            curve("rc"),
            vjoy("v1", 1),
        ],
    );
    let failed = convert_profile_text(&old, &mut counter()).expect_err("can't keep it");
    assert!(matches!(failed, ConvertError::CheckFailed(_)));
    assert!(failed.to_string().contains("inside a Condition"));
}

/// 16 S310, 05 Q3: a Reference placeholder ran nothing and leaves nothing; sharing is a second
/// connection into the shared box.
#[test]
fn a_reference_placeholder_leaves_nothing() {
    let reference = action(
        "ref",
        "reference",
        &prop("activation-mode", "activation-mode", "disallowed"),
    );
    let old = profile(
        16,
        &[
            input("button", "1", "Default", &["r1"]),
            input("button", "2", "Default", &["r2"]),
        ],
        &[
            root("r1", "", &["ref", "v1"]),
            root("r2", "", &["v1"]),
            reference,
            vjoy("v1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert!(
        boxes_of_kind(&new, "reference").is_empty(),
        "the Reference is gone"
    );
    assert_eq!(
        boxes_of_kind(&new, "map-to-vjoy").len(),
        1,
        "one shared box"
    );
    assert_eq!(FlowGraph::of(&new).ins("v1").len(), 2, "two connections in");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S279: profiles of version 14, 15 and 16 are found and converted, an old profile with no
/// list too; a version 17 file is never found or converted.
#[test]
fn versions_14_15_and_16_convert_and_17_is_left_alone() {
    for version in [14, 15, 16] {
        let old = profile(
            version,
            &[input("button", "1", "Default", &["r1"])],
            &[root("r1", "", &["v1"]), vjoy("v1", 1)],
        );
        assert!(is_old_layout_profile(&old), "version {version} is found");
        let (done, _) = converted(&old);
        same_meaning(&old, &done.text).expect("same meaning");
        let empty = profile(version, &[], &[]);
        assert!(
            is_old_layout_profile(&empty),
            "an empty version {version} is found"
        );
        converted(&empty);
    }
    let (done, _) = converted(&profile(16, &[], &[]));
    assert!(
        !is_old_layout_profile(&done.text),
        "the new file is not listed again"
    );
    assert_eq!(
        convert_profile_text(&done.text, &mut counter()),
        Err(ConvertError::NotOldLayout)
    );
}

/// 16 S292: every old fixture kept for the converter converts and passes the check.
#[test]
fn every_old_fixture_converts_and_passes_the_check() {
    for name in [
        "actions_all_v16.xml",
        "devices_mixed_v16.xml",
        "raw_xml_v16.xml",
        "empty_v16.xml",
    ] {
        let old = String::from_utf8(fixture(name)).expect("UTF-8");
        let old = old.strip_prefix('\u{feff}').unwrap_or(&old).to_owned();
        assert!(is_old_layout_profile(&old), "{name} is found");
        let done = convert_profile_text(&old, &mut counter())
            .unwrap_or_else(|e| panic!("{name} converts: {e}"));
        profile_xml::read(&done.text).unwrap_or_else(|e| panic!("{name} reads back: {e}"));
        same_meaning(&old, &done.text).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// 16 S5: a kind this program doesn't know keeps its settings, and its list becomes connections
/// on a point named by the list (they carry nothing, as before).
#[test]
fn an_unknown_kind_keeps_its_settings_and_its_list_as_a_point() {
    let gizmo = action(
        "g1",
        "future-gizmo",
        &format!(
            "{}{}",
            prop("string", "mood", "calm"),
            list("things", &["v1"])
        ),
    );
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["g1"]), gizmo, vjoy("v1", 1)],
    );
    let (done, new) = converted(&old);
    assert_eq!(outs(&new, "g1", "things")[0].to, "v1");
    let gizmo = new.action("g1").expect("kept");
    assert!(gizmo.child("things").is_none());
    assert_eq!(
        crate::converter::old_reader::property_value(gizmo, "mood").as_deref(),
        Some("calm")
    );
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S292: the check finds a converted file that lost an output.
#[test]
fn the_check_finds_a_lost_output() {
    let old = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["v1", "v2"]), vjoy("v1", 1), vjoy("v2", 2)],
    );
    let lost = profile(
        16,
        &[input("button", "1", "Default", &["r1"])],
        &[root("r1", "", &["v1"]), vjoy("v1", 1)],
    );
    let (done, _) = converted(&lost);
    let why = same_meaning(&old, &done.text).expect_err("an output is missing");
    assert!(why.contains("same actions"), "{why}");
}
