// SPDX-License-Identifier: GPL-3.0-only

//! The control picker's rules against the answers of Python's `ControlPicker`
//! (`action_editors/testdata/control_picker_golden.json`, made by `gen_control_picker.py`):
//! the choices, the selected row, the can't-send text, the missing label and what each row
//! picks.

use serde_json::Value;

use gremlin_core::event::InputType;

use super::*;

fn kind_of(name: &Value) -> InputType {
    InputType::from_name(name.as_str().unwrap()).unwrap()
}

#[test]
fn the_picker_answers_as_pythons_control_picker() {
    let golden: Value = serde_json::from_str(include_str!(
        "../../action_editors/testdata/control_picker_golden.json"
    ))
    .unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let kind = kind_of(&case["kind"]);
        let target = case["target"].as_i64().unwrap();
        let facts = PickerFacts {
            controls: case["controls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| (c[0].as_i64().unwrap(), c[1].as_str().unwrap().to_owned()))
                .collect(),
            own: case["own"]
                .as_array()
                .map(|o| (kind_of(&o[0]), o[1].as_i64().unwrap())),
            missing: case["missing"].as_bool().unwrap(),
        };
        let state = picker_state(&facts, kind, target);
        let said = format!("case {case}");
        let choices: Vec<&str> = case["choices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        assert_eq!(state.choices, choices, "{said}");
        assert_eq!(state.index, case["index"].as_i64().unwrap(), "{said}");
        assert_eq!(
            state.cant_send_text,
            case["cantSendText"].as_str().unwrap(),
            "{said}"
        );
        assert_eq!(
            state.missing_label,
            case["missingLabel"].as_str().unwrap(),
            "{said}"
        );
        // `pick(row)` for rows -1 ..= count: the control of a row in range, else nothing.
        let picks = case["picks"].as_array().unwrap();
        assert_eq!(picks.len(), choices.len() + 2, "{said}");
        for (n, expected) in picks.iter().enumerate() {
            let row = n as i64 - 1;
            let got = usize::try_from(row)
                .ok()
                .and_then(|r| state.targets.get(r))
                .map(|(k, id)| serde_json::json!([k.name(), id]));
            assert_eq!(got.unwrap_or(Value::Null), *expected, "{said} row {row}");
        }
    }
}
