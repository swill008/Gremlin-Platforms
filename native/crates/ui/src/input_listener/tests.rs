// SPDX-License-Identifier: GPL-3.0-only

//! The rules against saved answers of the old program's `InputListenerModel` (golden.json, saved answers, kept by hand; first recorded over an old copy): every scripted call's program calls, emitted
//! inputs, signals and properties.

use super::*;
use serde_json::Value;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

fn heard_of(spec: &Value) -> Heard {
    Heard {
        guid: spec["g"].as_str().unwrap().to_owned(),
        event_type: spec["t"].as_str().unwrap().to_owned(),
        identifier: spec["id"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect(),
        direction: None,
    }
}

/// What an op did, in the golden record's shape: (calls, emitted lists).
fn names(effects: &[Effect]) -> (Vec<String>, Vec<Vec<Value>>) {
    let mut calls = Vec::new();
    let mut emitted = Vec::new();
    for effect in effects {
        match effect {
            Effect::Hold => calls.push("Hold".to_owned()),
            Effect::Connect => calls.push("Connect".to_owned()),
            Effect::CancelAbort => calls.push("CancelAbort".to_owned()),
            Effect::Disconnect => calls.push("Disconnect".to_owned()),
            Effect::Release => calls.push("Release".to_owned()),
            Effect::Terminated(inputs) => emitted.push(inputs.iter().map(Heard::to_json).collect()),
        }
    }
    (calls, emitted)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn rules_match_the_python_class_for_every_script() {
    let g = golden();
    let esc: Vec<i64> = g["esc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let wheels: Vec<i64> = g["wheels"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_i64().unwrap())
        .collect();
    let mut scripts = 0;
    for (name, script) in g["scripts"].as_object().unwrap() {
        scripts += 1;
        let mut rules = ListenerRules::new();
        let records = script["records"].as_array().unwrap();
        for (i, op) in script["ops"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} op {i} {op}");
            let want = &records[i];
            let mut effects: Vec<Effect> = Vec::new();
            let mut signals = (0, 0, 0);
            let mut errored = false;
            match op["op"].as_str().unwrap() {
                "types" => match rules.set_event_types(&strings(&op["v"])) {
                    Ok(changed) => signals.1 = i64::from(changed),
                    Err(_) => errored = true,
                },
                "multiple" => {
                    signals.2 = i64::from(rules.set_multiple_inputs(op["v"].as_bool().unwrap()))
                }
                "enable" => {
                    let out = rules.set_enabled(op["v"].as_bool().unwrap());
                    signals.0 = i64::from(out.changed);
                    effects = out.effects;
                }
                "button" => {
                    let h = heard_of(&op["e"]);
                    effects = rules.button(h, op["e"]["p"].as_bool().unwrap());
                }
                "single" => effects = rules.single(heard_of(&op["e"])),
                "key" => {
                    let h = heard_of(&op["e"]);
                    let is_esc = h.event_type == "key" && h.identifier == esc;
                    let pressed = op["e"]["p"].as_bool().unwrap();
                    // The relay cancels the abort timer when Esc is let go, first.
                    if is_esc && !pressed {
                        effects.push(Effect::CancelAbort);
                    }
                    effects.extend(rules.key(h, pressed, is_esc));
                }
                "mouse" => {
                    let h = heard_of(&op["e"]);
                    if rules.event_types().iter().any(|t| t == "mouse") {
                        effects = if wheels.contains(&h.identifier[0]) {
                            rules.single(h)
                        } else {
                            rules.button(h, op["e"]["p"].as_bool().unwrap())
                        };
                    }
                }
                "abort" => {
                    // The relay clears its timer and disconnects first.
                    effects = vec![Effect::Disconnect];
                    effects.extend(rules.aborted());
                }
                other => panic!("{at}: unknown op {other}"),
            }
            let (calls, emitted) = names(&effects);
            assert_eq!(strings(&want["calls"]), calls, "{at}: calls");
            let want_emitted: Vec<Vec<Value>> = want["emitted"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l.as_array().unwrap().clone())
                .collect();
            assert_eq!(want_emitted, emitted, "{at}: emitted");
            assert_eq!(!want["error"].is_null(), errored, "{at}: error");
            assert_eq!(
                want["signals"]["enabled"].as_i64().unwrap(),
                signals.0,
                "{at}: enabledChanged"
            );
            assert_eq!(
                want["signals"]["types"].as_i64().unwrap(),
                signals.1,
                "{at}: eventTypesChanged"
            );
            assert_eq!(
                want["signals"]["multiple"].as_i64().unwrap(),
                signals.2,
                "{at}: multipleInputsChanged"
            );
            assert_eq!(
                strings(&want["types"]),
                rules.event_types(),
                "{at}: eventTypes"
            );
            assert_eq!(
                want["multiple"].as_bool().unwrap(),
                rules.multiple_inputs(),
                "{at}: multipleInputs"
            );
            assert_eq!(
                want["enabled"].as_bool().unwrap(),
                rules.enabled(),
                "{at}: enabled"
            );
            assert_eq!(
                want["inputs"].as_u64().unwrap() as usize,
                rules.inputs().len(),
                "{at}: inputs"
            );
        }
    }
    assert!(scripts >= 10, "scripts: {scripts}");
}

#[test]
fn heard_reads_the_relays_text_and_writes_the_plain_map() {
    let v: Value = serde_json::from_str(r#"{"g":"abc","t":"key","id":[30,1]}"#).unwrap();
    let h = Heard::from_json(&v).unwrap();
    assert_eq!(
        h.to_json(),
        serde_json::json!({"deviceGuid": "abc", "eventType": "key", "identifier": [30, 1]})
    );
    assert!(Heard::from_json(&serde_json::json!({"g": "x"})).is_none());
}
