// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Reference editor over a fake library, binding and place names, step by
//! step, against the saved answers in `testdata/reference_golden.json`.

use super::*;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/reference_golden.json");

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect()
}

fn acts(v: &Value) -> Vec<Act> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|a| Act {
            id: a["id"].as_str().unwrap().to_owned(),
            tag: a["tag"].as_str().unwrap().to_owned(),
            behavior: It::from_name(a["behavior"].as_str().unwrap()).unwrap(),
            label: a["label"].as_str().unwrap().to_owned(),
            icon: a["icon"].as_str().unwrap().to_owned(),
            children: strs(&a["children"]),
        })
        .collect()
}

fn inputs(v: &Value) -> Vec<Input> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|i| Input {
            mode: i["mode"].as_str().unwrap().to_owned(),
            device: i["device"].as_str().unwrap().to_owned(),
            name: i["name"].as_str().unwrap().to_owned(),
            uid: i["uid"].as_str().unwrap().to_owned(),
            roots: strs(&i["roots"]),
            is_item: i["is_item"].as_bool().unwrap(),
        })
        .collect()
}

/// `uuid.UUID(int=n + delta)` as text.
fn shifted(id: &str, delta: u128) -> String {
    if id.is_empty() {
        return String::new();
    }
    let n = u128::from_str_radix(&id.replace('-', ""), 16).unwrap() + delta;
    let h = format!("{n:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps = 0;
    let mut listed = 0;
    let mut reused = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let ini = &sc["initial"];
        let mut library = acts(&ini["acts"]);
        let mut ins = inputs(&ini["inputs"]);
        let pool = strs(&ini["pool"]);
        let mut behavior = ini["behavior"].as_str().unwrap().to_owned();
        let own = ini["me"].as_str().unwrap().to_owned();
        let mut e = ReferenceEditor::new();
        for (n, (step, want)) in sc["steps"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let step = step.as_array().unwrap();
            let ctx = format!("{label} step {n} {step:?}");
            let mut ret = Value::Null;
            let o: Outcome = match step[0].as_str().unwrap() {
                "list" => {
                    let item = ins.iter().find(|i| i.is_item).cloned();
                    let lib = library.clone();
                    let pick = |selector: &dyn Fn(&Act) -> bool| -> Vec<Act> {
                        let mut seen = HashSet::new();
                        let mut found = Vec::new();
                        for id in &pool {
                            let a = lib.iter().find(|a| a.id == *id).unwrap();
                            if seen.contains(&a.id) || !selector(a) {
                                continue;
                            }
                            seen.insert(a.id.clone());
                            found.push(a.clone());
                        }
                        found
                    };
                    let o = e.actions(&own, &behavior, &library, &pick, item.as_ref(), &ins);
                    let result = o.result.map(|l| {
                        ret = serde_json::json!({
                            "labels": l.entries.iter().map(|x| x.label.clone()).collect::<Vec<_>>(),
                            "values": l.entries.iter().map(|x| x.value.clone()).collect::<Vec<_>>(),
                            "bootstrap": l.entries.iter().map(|x| x.icon.clone()).collect::<Vec<_>>(),
                            "reused": l.reused,
                            "selected": l.selected,
                        });
                    });
                    Outcome {
                        effects: o.effects,
                        result,
                    }
                }
                "behavior" => {
                    behavior = step[1].as_str().unwrap().to_owned();
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                "select" => {
                    e.select(step[1].as_u64().unwrap() as usize);
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                "rename" => {
                    library = acts(&want["acts"]);
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                "item" => {
                    ins = inputs(&want["inputs"]);
                    Outcome {
                        effects: Vec::new(),
                        result: Ok(()),
                    }
                }
                kind @ ("ref" | "dup") => {
                    let text = step[1].as_str().unwrap();
                    let known = py_uuid(text)
                        .ok()
                        .and_then(|id| library.iter().find(|a| a.id == id).cloned());
                    let id = known.as_ref().map(|a| a.id.clone()).unwrap_or_default();
                    if kind == "ref" {
                        e.reference_action(text, known.is_some(), &shifted(&id, 100))
                    } else {
                        let dup = known
                            .as_ref()
                            .filter(|a| a.label != "x")
                            .map(|a| shifted(&a.id, 200));
                        e.duplicate_action(text, known.is_some(), dup.as_deref())
                    }
                }
                other => panic!("unknown op {other}"),
            };
            let effects: Vec<String> = o.effects.iter().map(Effect::text).collect();
            assert_eq!(effects, strs(&want["effects"]), "effects: {ctx}");
            let error = o.result.err().map(|e| format!("{}: {}", e.class, e.text));
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            assert_eq!(ret, want["ret"], "return: {ctx}");
            if ret["labels"].as_array().is_some_and(|l| l.len() >= 2) {
                listed += 1;
            }
            if ret["reused"] == true {
                reused += 1;
            }
            steps += 1;
        }
    }
    assert!(steps > 300, "{steps} steps");
    assert!(listed > 8, "{listed} lists with two or more entries");
    assert!(reused > 5, "{reused} reused lists");
}

#[test]
fn uuid_text_goes_through_pythons_int_forms() {
    let five = |head: &str, n: usize| format!("{head}{}5", "0".repeat(n));
    let want = "00000000-0000-0000-0000-000000000005";
    // A "-" is dropped with the hyphens, so a negative number never gets through.
    assert_eq!(py_uuid(&five("-", 31)).unwrap(), want);
    assert_eq!(py_uuid(&five("0x", 29)).unwrap(), want);
    assert_eq!(py_uuid(&five("+", 30)).unwrap(), want);
    assert_eq!(py_uuid(&five("0x_", 28)).unwrap(), want);
}

#[test]
fn a_uuid_with_the_top_bit_set_reads() {
    // `int(hex, 16)` reaches 2**128 - 1; a signed 128-bit read lost these.
    assert_eq!(
        py_uuid("99490b5b598f4ce0a84a97ffff6c6f70").unwrap(),
        "99490b5b-598f-4ce0-a84a-97ffff6c6f70"
    );
    assert_eq!(
        py_uuid("ffffffffffffffffffffffffffffffff").unwrap(),
        "ffffffff-ffff-ffff-ffff-ffffffffffff"
    );
}
