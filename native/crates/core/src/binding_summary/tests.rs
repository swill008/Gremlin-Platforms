// SPDX-License-Identifier: GPL-3.0-only

//! `binding_summary` against the old program it ports: `testdata/expected.json` holds saved answers, kept
//! by hand, from commit 4cb9187a's `gremlin/
//! binding_summary.py` and the old sensitivity shape module, over the usages fixtures and
//! `testdata/shapes.xml` (written by that the old program from its own action objects, then
//! updated to version 17 by the one-time converter), under the usages generator's faked
//! program states. The leaves are read through connections now: a Tempo's short point comes
//! before its long one (the kind's point order, 16 S19), where the old editors listed long
//! first. The answers the conversion changed were given again by this program and checked to
//! differ only there (U1 a): no Root box, an input whose binding reached nothing is not written
//! (04 S68), a shared box counts once (06 S200), and what came after a Merge Axis or a curve in an
//! old list is after its out point (16 S290). The row walks on through a Merge Axis's out point
//! (16 S18), so it names what follows it, in the order of its connections, and what sat inside its
//! old list too, as Search does (Round 6).

use serde_json::{json, Value};

use super::*;
use crate::profile_model::{LoadContext, ProfileModel};
use crate::usages::tests::{fake_from, repo_file};

const EXPECTED: &str = include_str!("testdata/expected.json");

fn leaves_json(leaves: &[Leaf]) -> Value {
    json!(leaves
        .iter()
        .map(|(t, l, d)| json!([t, l, d]))
        .collect::<Vec<_>>())
}

#[test]
fn every_input_and_action_reads_as_saved() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    assert_eq!(json!(type_filter_names()), expected["type_filter_names"]);
    let no_names = |_: &str, _: InputType, _: i64| None;
    for run in expected["runs"].as_array().unwrap() {
        let rel = run["profile"].as_str().unwrap();
        let scenario = run["scenario"].as_str().unwrap();
        let facts = fake_from(&expected["scenarios"][scenario], &expected["key_names"]);
        let text = repo_file(rel);
        let model = ProfileModel::load(
            text.trim_start_matches('\u{feff}'),
            None,
            &LoadContext::default(),
        )
        .unwrap();
        let profile = model.document();
        let want_inputs = run["inputs"].as_array().unwrap();
        assert_eq!(profile.inputs.len(), want_inputs.len(), "{rel} {scenario}");
        for (item, want) in profile.inputs.iter().zip(want_inputs) {
            let at = format!(
                "{rel} {scenario} {} {} {}",
                item.device_id, item.input_type, item.input_id
            );
            let leaves = item_leaves(&facts, profile, item);
            let count = i64::try_from(item.bindings.len()).unwrap();
            let got = json!({
                "device": item.device_id,
                "type": item.input_type,
                "id": item.input_id.parse::<i64>().unwrap(),
                "mode": item.mode,
                "sequences": sequences_for_item(&facts, profile, item, &no_names)
                    .into_iter()
                    .map(|(i, l, d)| json!([i, l, d]))
                    .collect::<Vec<_>>(),
                "note": item_note(profile, item, None),
                "note_first": item_note(profile, item, Some(&[0])),
                "leaves": leaves_json(&leaves),
                "targets": binding_targets(&leaves),
                "types": action_types(&leaves),
                "simple": (-1..=count).map(|i| sequence_is_simple(profile, item, i)).collect::<Vec<_>>(),
            });
            assert_eq!(&got, want, "{at}");
        }
        for want in run["library"].as_array().unwrap() {
            let id = want["id"].as_str().unwrap();
            let action = profile
                .library
                .iter()
                .find(|a| a.attribute("id").is_some_and(|i| normalize_uuid(i) == id))
                .unwrap_or_else(|| panic!("{rel}: no action {id}"));
            let (label, dest) = summarize_action(&facts, action);
            assert_eq!(
                json!([label, dest]),
                want["summary"],
                "{rel} {scenario} {id}"
            );
        }
    }
}

#[test]
fn a_stick_with_its_own_input_names_names_the_precision_button() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let facts = fake_from(&expected["scenarios"]["partly"], &expected["key_names"]);
    let text = repo_file("native/crates/core/src/binding_summary/testdata/shapes.xml");
    let model = ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let profile = model.document();
    let held = &profile.inputs[1];
    let named = |_: &str, kind: InputType, id: i64| {
        (kind == InputType::JoystickButton).then(|| format!("Trigger {id}"))
    };
    assert_eq!(
        shape_summary(&facts, profile, &held.bindings[0], &named),
        "Sensitivity \u{b7} Precision: Trigger 5 (hold)"
    );
}
