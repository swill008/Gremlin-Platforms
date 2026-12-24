// SPDX-License-Identifier: GPL-3.0-only

//! The load rules of `OscRows.load_dict` (the old-checked case is
//! `health::tests::rows_findings_and_count_match_the_saved_answers`, scenario `macro_osc_steps`).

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

// -- C2 (Q3c): a number two entries have -----------------------------------------------------

fn loaded(data: &Value) -> OscRows {
    let mut rows = OscRows::new(Arc::new(String::new));
    rows.load_dict(data, false);
    rows
}

fn numbers(rows: &OscRows) -> Vec<(String, i64)> {
    rows.to_dict()["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["label"].as_str().unwrap().to_owned(),
                e["id"].as_i64().unwrap(),
            )
        })
        .collect()
}

/// Q3c's O1: `/a` and `/b` are both Button 1, `/c` is Button 2. `/b` gets a number no entry
/// has, once, and the load warning names it; `/c` keeps 2, so the Save writes it as it was.
#[test]
fn a_duplicate_number_is_renumbered_once_and_named_and_no_later_input_moves() {
    let file = crate::pyjson::parse(include_str!(
        "testdata/q3c-O1-osc-two-inputs-one-number.json"
    ))
    .expect("the file reads");
    let rows = loaded(&file);
    let want = [("/a", 1), ("/b", 3), ("/c", 2)].map(|(a, n)| (a.to_owned(), n));
    assert_eq!(numbers(&rows), want);
    assert_eq!(
        rows.load_warnings,
        [
            "1 OSC input had the same number as another; it was given a new number and kept: \
          /b (Button 1 is now Button 3)."
        ]
    );
    assert!(rows.unreadable.is_empty());
}

/// Several copies, of two types, and an entry with no number before the number it would have
/// taken: each copy is named once, in file order; no entry that was fine moves.
#[test]
fn every_renumbered_input_is_named_and_an_input_with_no_number_takes_none_a_later_one_has() {
    let rows = loaded(&json!({"inputs": [
        {"uid": "a", "type": "button", "id": 1, "label": "/a"},
        {"uid": "n", "type": "button", "label": "/none"},
        {"uid": "b", "type": "button", "id": 1, "label": "/b"},
        {"uid": "x", "type": "axis", "id": 1, "label": "/x", "mode": "axis"},
        {"uid": "y", "type": "axis", "id": 1, "label": "/y", "mode": "axis"},
        {"uid": "c", "type": "button", "id": 2, "label": "/c"},
        {"uid": "d", "type": "button", "id": 3, "label": "/d"},
    ]}));
    let want = [
        ("/a", 1),
        ("/none", 4),
        ("/b", 5),
        ("/x", 1),
        ("/y", 2),
        ("/c", 2),
        ("/d", 3),
    ]
    .map(|(a, n)| (a.to_owned(), n));
    assert_eq!(numbers(&rows), want);
    assert_eq!(
        rows.load_warnings,
        [
            "2 OSC inputs had the same number as others; they were given new numbers and kept: \
          /b (Button 1 is now Button 5), /y (Axis 1 is now Axis 2)."
        ]
    );
}

/// A file with no number twice gives no line.
#[test]
fn a_file_with_no_shared_number_gives_no_line() {
    let rows = loaded(&json!({"inputs": [
        {"uid": "a", "type": "button", "id": 1, "label": "/a"},
        {"uid": "b", "type": "button", "id": 2, "label": "/b"},
    ]}));
    assert!(rows.load_warnings.is_empty());
    assert_eq!(renumbered_line("OSC input", "OSC inputs", &[]), None);
}

/// rv4-N2: OSC's load and the Logical Device's (editor and Run) take one number rule
/// (`number_at_load`), so the same duplicates in the same order give the same numbers in all
/// three, and the same moved names.
#[test]
fn osc_and_the_logical_device_give_the_same_numbers_for_the_same_duplicates() {
    // (type, number) in file order: two copies of Button 1, one of Axis 2, a later Button 2 and
    // Button 3, and an Axis 1 after its number was wanted.
    let file = [
        ("button", 1),
        ("button", 1),
        ("axis", 2),
        ("axis", 2),
        ("button", 2),
        ("button", 1),
        ("button", 3),
        ("axis", 1),
    ];
    let osc = loaded(&json!({"inputs": file
        .iter()
        .enumerate()
        .map(|(i, (t, n))| json!({"uid": format!("u{i}"), "type": t, "id": n,
            "label": format!("/c{i}"), "mode": if *t == "axis" { "axis" } else { "button" }}))
        .collect::<Vec<_>>()}));
    let controls: Vec<Value> = file
        .iter()
        .enumerate()
        .map(|(i, (t, n))| json!({"type": t, "id": n, "label": format!("C{i}")}))
        .collect();
    let mut editor = crate::logical_rows::LogicalRows::new(
        Arc::new(String::new),
        crate::wiring::LogicalValues::default(),
    );
    editor.load_dict(&json!({"controls": controls, "groups": []}), false);
    let (run, _) = crate::wiring::LogicalDevice::from_rows(&controls);
    let by_osc: Vec<i64> = osc.rows().iter().map(|r| r.input_id).collect();
    let by_editor: Vec<i64> = (0..file.len())
        .map(|i| {
            editor
                .ordered()
                .iter()
                .find(|r| r.label == format!("C{i}"))
                .map(|r| r.id)
                .unwrap()
        })
        .collect();
    let by_run: Vec<i64> = (0..file.len())
        .map(|i| i64::from(run.by_label(&format!("C{i}")).unwrap().1))
        .collect();
    assert_eq!(by_osc, [1, 4, 2, 3, 2, 5, 3, 1]);
    assert_eq!(by_editor, by_osc);
    assert_eq!(by_run, by_osc);
    let moves =
        "(Button 1 is now Button 4), {p}3 (Axis 2 is now Axis 3), {p}5 (Button 1 is now Button 5).";
    let line = |noun: &str, p: &str| {
        format!(
            "3 {noun} had the same number as others; they were given new numbers and kept: {p}1 {}",
            moves.replace("{p}", p)
        )
    };
    assert_eq!(osc.load_warnings, [line("OSC inputs", "/c")]);
    assert_eq!(editor.load_warnings, [line("Logical Device controls", "C")]);
}

// -- the editable rows against what the old program's OscRows did (osc_rows_expected.json) ----

mod golden {
    use super::*;
    use crate::osc_device::testkit::{counting_ids, golden, take_logs};

    fn map(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap_or_default()
    }

    /// The old program's answer shape for a result of ours.
    fn answer<T>(result: Result<T, RowError>, ok: impl FnOnce(T) -> Value) -> Value {
        match result {
            Ok(value) => json!({"ok": ok(value)}),
            Err(e) => json!({"error": e.to_string(), "value": e.value}),
        }
    }

    #[test]
    fn every_call_gives_python_s_answer_and_leaves_python_s_rows() {
        let golden = golden();
        let mut checked = 0;
        for (name, ops) in golden["rows"].as_object().unwrap() {
            let mut rows = OscRows::new(counting_ids());
            for (n, step) in ops.as_array().unwrap().iter().enumerate() {
                let case = format!("{name} #{n} {}", step["op"]);
                let op = &step["op"];
                take_logs();
                let got: Option<Value> = match op[0].as_str().unwrap() {
                    "create" => {
                        let kind = to_enum(op[1].as_str().unwrap()).unwrap();
                        Some(answer(
                            rows.create(
                                kind,
                                op[2].as_str().unwrap(),
                                op[3].as_str(),
                                op[4].as_i64(),
                                &map(&op[5]),
                            ),
                            |r| r.to_json(),
                        ))
                    }
                    "update" => Some(answer(
                        rows.update(op[1].as_str().unwrap(), &map(&op[2])),
                        |r| r.to_json(),
                    )),
                    "set_label" => Some(answer(
                        rows.set_label(op[1].as_str().unwrap(), op[2].as_str().unwrap()),
                        |()| Value::Null,
                    )),
                    "delete" => Some(answer(rows.delete(op[1].as_str().unwrap()), |()| {
                        Value::Null
                    })),
                    "set_layout" => {
                        rows.set_layout(map(&op[1]), map(&op[2]));
                        None
                    }
                    "mark_dirty" => {
                        rows.mark_dirty();
                        None
                    }
                    "mark_saved" => {
                        rows.mark_saved();
                        None
                    }
                    "reset" => {
                        rows.reset();
                        None
                    }
                    "load" | "load_raw" => {
                        let data = if op[0] == "load" {
                            json!({"inputs": op[1]})
                        } else {
                            op[1].clone()
                        };
                        rows.load_dict(&data, op[2].as_bool().unwrap());
                        Some(json!({"ok": null}))
                    }
                    "by_number" => {
                        let kind = to_enum(op[1].as_str().unwrap()).unwrap();
                        Some(json!({"ok": rows.uid_of(kind, op[2].as_i64().unwrap())}))
                    }
                    "identifier_of_uid" => Some(json!({"ok": rows
                        .identifier_of_uid(op[1].as_str().unwrap())
                        .map(|(t, id)| json!([t.name(), id]))})),
                    "by_uid" => Some(json!({"ok": rows
                        .by_uid(op[1].as_str().unwrap())
                        .map(|r| r.label.clone())})),
                    other => panic!("unknown op {other}"),
                };
                match (&got, &step["result"]) {
                    (Some(got), want) => assert_eq!(got, want, "{case}"),
                    (None, want) => assert!(want.is_null(), "{case}"),
                }
                let want = &step["state"];
                assert_eq!(rows.to_dict()["inputs"], want["inputs"], "{case}");
                assert_eq!(rows.dirty(), want["dirty"], "{case}");
                assert_eq!(Value::Object(rows.layout.clone()), want["layout"], "{case}");
                assert_eq!(Value::Object(rows.names.clone()), want["names"], "{case}");
                let unreadable: Vec<Value> =
                    rows.unreadable.iter().map(|(i, e)| json!([i, e])).collect();
                assert_eq!(Value::Array(unreadable), want["unreadable"], "{case}");
                assert_eq!(json!(rows.load_warnings), want["warnings"], "{case}");
                assert_eq!(json!(take_logs()), step["logs"], "{case}");
                checked += 1;
            }
        }
        assert!(checked > 150, "{checked}");
    }

    #[test]
    fn a_save_that_started_before_an_edit_leaves_the_edit_to_save() {
        let mut rows = OscRows::new(counting_ids());
        rows.create(InputType::JoystickButton, "/a", None, None, &Map::new())
            .unwrap();
        let revision = rows.revision();
        rows.create(InputType::JoystickButton, "/b", None, None, &Map::new())
            .unwrap();
        rows.mark_saved_at(revision);
        assert!(rows.dirty());
        rows.mark_saved_at(rows.revision());
        assert!(!rows.dirty());
    }
}
