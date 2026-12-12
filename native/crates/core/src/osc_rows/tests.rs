// SPDX-License-Identifier: GPL-3.0-only

//! The load rules of `OscRows.load_dict` (the Python-checked case is
//! `health::tests::rows_findings_and_count_match_python`, scenario `macro_osc_steps`).

use serde_json::json;

use serde_json::Value;

use super::*;

fn ids(entries: serde_json::Value) -> Vec<(Option<String>, InputType, i64)> {
    load_inputs(&entries)
        .rows
        .into_iter()
        .map(|r| (r.uid_text().map(str::to_owned), r.input_type, r.id))
        .collect()
}

#[test]
fn an_encoders_type_follows_its_output_and_a_taken_id_becomes_the_lowest_free() {
    let rows = ids(json!([
        {"uid": "a", "type": "axis", "id": 2, "label": "/a"},
        {"uid": "b", "type": "button", "mode": "encoder", "enc_output": "axis", "id": 2, "label": "/b"},
        {"uid": "c", "type": "button", "mode": "encoder", "enc_output": "pulse_cw", "label": "/c"},
    ]));
    assert_eq!(
        rows,
        vec![
            (Some("a".into()), InputType::JoystickAxis, 2),
            (Some("b".into()), InputType::JoystickAxis, 1),
            (Some("c".into()), InputType::JoystickButton, 1),
        ]
    );
}

#[test]
fn an_entry_that_cannot_be_added_is_skipped() {
    let rows = ids(json!([
        {"uid": "a", "label": "nope"},
        {"uid": "b", "label": "/b", "mode": "bogus"},
        {"uid": "c", "label": "/c", "range_min": 1, "range_max": 1},
        {"uid": "d", "label": "/d"},
        {"uid": "d", "label": "/e"},
        {"uid": "f", "label": "/D"},
        {"uid": "g", "label": "/g", "type": "hat"},
        "not an entry",
        {"uid": "h", "label": "/h", "id": "7"},
    ]));
    assert_eq!(
        rows,
        vec![
            (Some("d".into()), InputType::JoystickButton, 1),
            (Some("h".into()), InputType::JoystickButton, 7),
        ]
    );
}

#[test]
fn a_number_uid_is_kept_as_it_is_and_equal_numbers_collide() {
    let loaded = load_inputs(&json!([
        {"uid": 5, "label": "/a"},
        {"uid": 5.0, "label": "/b"},
        {"uid": 0, "label": "/c"},
        {"uid": true, "label": "/d"},
        {"uid": 1, "label": "/e"},
    ]));
    let uids: Vec<Option<Value>> = loaded.rows.iter().map(|r| r.uid.clone()).collect();
    // 5.0 == 5 collides; 0 is falsy (a fresh id); true is kept, and 1 == True collides.
    assert_eq!(uids, vec![Some(json!(5)), None, Some(json!(true))]);
    assert_eq!(loaded.skipped.len(), 2);
}

#[test]
fn data_lists_compare_as_pythons_repr_does() {
    // [1] and ["1"]: str([1]) is "[1]", the same text as the string "[1]"; 1.0 and 1 are both
    // the number 1 once read back, but the text "[1.0]" is not "[1]".
    let loaded = load_inputs(&json!([
        {"label": "/a", "cmd_mode": "data", "data": [[1]]},
        {"label": "/a", "cmd_mode": "data", "data": ["[1]"]},
        {"label": "/a", "cmd_mode": "data", "data": [[1.0]]},
        {"label": "/a", "cmd_mode": "data", "data": [{"k": "it's"}]},
        {"label": "/a", "cmd_mode": "data", "data": ["{'k': \"it's\"}"]},
    ]));
    assert_eq!(loaded.rows.len(), 3);
    assert_eq!(
        loaded.skipped.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        vec![1, 4]
    );
}

#[test]
fn skipped_entries_come_back_in_file_order_with_their_place() {
    let entries = json!([
        {"uid": "a", "label": "/a"},
        {"uid": "b", "label": "nope"},
        "text",
        {"uid": "c", "label": "/c"},
        {"uid": "d", "label": "/c"},
    ]);
    let loaded = load_inputs(&entries);
    assert_eq!(loaded.rows.len(), 2);
    assert_eq!(
        loaded.skipped,
        vec![
            (1, entries[1].clone()),
            (2, entries[2].clone()),
            (4, entries[4].clone()),
        ]
    );
}
