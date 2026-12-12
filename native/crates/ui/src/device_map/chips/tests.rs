// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: `testdata/chips_golden.json` was made by running the real `pairing.py`,
//! `input_pairing.py` and `hardware_profile.py` (`testdata/gen_chips.py`) over fake profile
//! items and a fake store described in the same data this test reads.

use gremlin_core::references::{IdKey, Target};
use gremlin_core::usages::Usage;

use super::*;

const GOLDEN: &str = include_str!("../testdata/chips_golden.json");

struct World {
    w: Value,
    logged: std::cell::RefCell<Vec<String>>,
}

impl World {
    /// What was logged since the last call, as the case's `logged` (absent when nothing).
    fn take_logged(&self) -> Value {
        let logged = std::mem::take(&mut *self.logged.borrow_mut());
        if logged.is_empty() {
            Value::Null
        } else {
            json!(logged)
        }
    }
}

fn type_number(name: &str) -> i64 {
    match name {
        "key" => 1,
        "axis" => 2,
        "button" => 3,
        "hat" => 4,
        "mouse" => 5,
        _ => 99,
    }
}

fn kind_of(name: &str) -> ItemKind {
    match name {
        "button" => ItemKind::Button,
        "axis" => ItemKind::Axis,
        "hat" => ItemKind::Hat,
        "key" => ItemKind::Key,
        _ => ItemKind::Mouse,
    }
}

fn ref_of(spec: &Value) -> Ref {
    let target = match spec["target"].as_array() {
        None => Target::Mode(String::new()),
        Some(t) if t[0] == "vjoy" => Target::Vjoy(
            t[1].as_i64().unwrap(),
            type_number(t[2].as_str().unwrap()),
            t[3].as_i64().unwrap(),
        ),
        Some(t) => Target::Xbox(t[1].as_i64().unwrap(), t[2].as_str().unwrap().to_owned()),
    };
    let role = match spec["role"].as_str().unwrap() {
        "sends-output" => "sends-output",
        _ => "reads-input",
    };
    Ref {
        target,
        usage: Usage {
            device_guid: String::new(),
            device_name: String::new(),
            mode: String::new(),
            input_type: 0,
            input_id: IdKey::Num(0),
            input_label: String::new(),
            binding_index: 0,
            role,
            text: String::new(),
            path: Vec::new(),
            not_found: false,
            why: String::new(),
            action_tag: spec["tag"].as_str().unwrap().to_owned(),
            own: spec["own"].as_bool().unwrap(),
            texts: Vec::new(),
        },
    }
}

fn item_of(spec: &Value) -> ItemView {
    ItemView {
        kind: kind_of(spec["kind"].as_str().unwrap()),
        input_id: spec["id"].as_i64(),
        refs: spec["refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(ref_of)
            .collect(),
        sequences: spec["seqs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|seq| {
                seq.as_array().map(|a| {
                    a.iter()
                        .map(|p| {
                            (
                                p[0].as_str().unwrap().to_owned(),
                                p[1].as_str().unwrap().to_owned(),
                            )
                        })
                        .collect()
                })
            })
            .collect(),
    }
}

fn uuid_key(guid: &str) -> Option<String> {
    super::super::labels::guid_key(guid)
}

fn ids(v: &Value) -> Vec<i64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_i64().unwrap())
        .collect()
}

impl Pairing for World {
    fn items_for_guid(&self, guid: &str) -> Vec<ItemView> {
        let Some(key) = uuid_key(guid) else {
            return Vec::new();
        };
        for (g, items) in self.w["items"].as_object().unwrap() {
            if uuid_key(g).as_deref() == Some(&key) {
                return items.as_array().unwrap().iter().map(item_of).collect();
            }
        }
        Vec::new()
    }
    fn vjoy_guid(&self, id: i64) -> String {
        self.w["vjoy_guids"][id.to_string()]
            .as_str()
            .unwrap_or("")
            .to_owned()
    }
    fn device_name(&self, guid: &str) -> String {
        self.w["names"][guid].as_str().unwrap_or(guid).to_owned()
    }
    fn vjoy_module_name(&self, vjoy_id: i64) -> String {
        self.w["vjoy_modules"][vjoy_id.to_string()]
            .as_str()
            .unwrap_or("")
            .to_owned()
    }
    fn vjoy_claim(&self, vjoy_id: i64) -> Value {
        self.w["vjoy_claims"]
            .get(vjoy_id.to_string())
            .cloned()
            .unwrap_or_else(|| json!({}))
    }
    fn gremlin_error(&self, text: &str) {
        self.logged.borrow_mut().push(text.to_owned());
    }
    fn read_doc(&self, name: &str, _guid: &str) -> Map<String, Value> {
        self.w["docs"][name]
            .as_object()
            .cloned()
            .unwrap_or_default()
    }
    fn reported_ids(&self, guid: &str) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
        match self.w["reported"].get(guid) {
            Some(r) => (ids(&r[0]), ids(&r[1]), ids(&r[2])),
            None => (vec![], vec![], vec![]),
        }
    }
    fn connected_ids(&self, guid: &str) -> Option<(BTreeSet<i64>, BTreeSet<i64>, BTreeSet<i64>)> {
        if self.w["connected"][guid].as_bool() != Some(true) {
            return None;
        }
        let (b, a, h) = self.reported_ids(guid);
        Some((
            b.into_iter().collect(),
            a.into_iter().collect(),
            h.into_iter().collect(),
        ))
    }
    fn osc_names(&self, guid: &str) -> BTreeMap<String, String> {
        self.w["osc"][guid]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                    .collect()
            })
            .unwrap_or_default()
    }
    fn module_stamp(&self, name: &str, _guid: &str) -> Option<(i128, u64)> {
        let s = self.w["stamps"][name].as_array()?;
        Some((i128::from(s[0].as_i64()?), s[1].as_u64()?))
    }
    fn profile_generation(&self) -> u64 {
        self.w["generation"].as_u64().unwrap()
    }
}

#[test]
fn chips_match_python() {
    let golden: Value = gremlin_core::pyjson::parse(GOLDEN).unwrap();
    let mut world = World {
        w: golden["world"].clone(),
        logged: std::cell::RefCell::default(),
    };
    let logged = |world: &World, c: &Value| {
        assert_eq!(
            world.take_logged(),
            c.get("logged").cloned().unwrap_or(Value::Null),
            "logs of {c}"
        );
    };
    let cases = &golden["cases"];
    for c in cases["mapped"].as_array().unwrap() {
        let guid = c["guid"].as_str().unwrap();
        let got = mapped_rows(&world, guid, kind_of(c["kind"].as_str().unwrap()));
        match c.get("raised") {
            Some(_) => assert!(got.is_err(), "{c}"),
            None => {
                let rows: Vec<Value> = got.unwrap().iter().map(MappedRow::to_value).collect();
                assert_eq!(Value::Array(rows), c["rows"], "{c}");
            }
        }
        logged(&world, c);
    }
    for c in cases["dest"].as_array().unwrap() {
        let rows = mapped_rows(
            &world,
            c["guid"].as_str().unwrap(),
            kind_of(c["kind"].as_str().unwrap()),
        )
        .unwrap();
        assert_eq!(
            dest_label(&rows, c["identifier"].as_i64().unwrap()),
            c["text"].as_str().unwrap(),
            "{c}"
        );
        logged(&world, c);
    }
    for c in cases["labels"].as_array().unwrap() {
        let guid = c["guid"].as_str().unwrap();
        if let Some(i) = c.get("item") {
            let items = world.items_for_guid(guid);
            let item = &items[i[0].as_u64().unwrap() as usize];
            if c.get("raised").is_some() {
                world.take_logged();
                continue;
            }
            assert_eq!(
                output_labels(item, &world),
                c["text"].as_str().unwrap(),
                "{c}"
            );
        } else {
            let got = label_for(
                &world,
                guid,
                c["kind"].as_str().unwrap(),
                c["hw"].as_i64().unwrap(),
            );
            assert_eq!(got, c["text"].as_str().unwrap(), "{c}");
        }
        logged(&world, c);
    }
    for c in cases["chips"].as_array().unwrap() {
        match chips_for_guid(&world, c["guid"].as_str().unwrap()) {
            Ok(rows) => assert_eq!(Value::Array(rows), c["rows"], "{c}"),
            Err(e) => assert_eq!(json!([e.class, e.text]), c["raised"], "{c}"),
        }
        logged(&world, c);
    }
    for c in cases["controls"].as_array().unwrap() {
        match device_controls(&world, c["guid"].as_str().unwrap()) {
            Ok(v) => assert_eq!(v, c["controls"], "{c}"),
            Err(e) => assert_eq!(json!([e.class, e.text]), c["raised"], "{c}"),
        }
        logged(&world, c);
    }
    for c in cases["keys"].as_array().unwrap() {
        if let Some(g) = c.get("generation") {
            world.w["generation"] = g.clone();
        }
        assert_eq!(
            chips_key(&world, c["guid"].as_str().unwrap()),
            c["key"].as_str().unwrap(),
            "{c}"
        );
        logged(&world, c);
    }
}

#[test]
fn a_claim_bucket_that_is_a_number_raises_like_python() {
    let golden: Value = gremlin_core::pyjson::parse(GOLDEN).unwrap();
    let world = World {
        w: golden["world"].clone(),
        logged: std::cell::RefCell::default(),
    };
    let err = chips_for_guid(&world, "44444444-0000-0000-0000-000000000004").unwrap_err();
    assert_eq!(
        (err.class, err.text.as_str()),
        ("TypeError", "'int' object is not iterable")
    );
    // A string bucket is its characters, a dict its keys, 0 is empty (Python's iteration).
    let rows = chips_for_guid(&world, "55555555-0000-0000-0000-000000000005").unwrap();
    let ids: Vec<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                r["kind"].as_str().unwrap().to_owned(),
                r["hwId"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        ids,
        vec![("btn".into(), 1), ("btn".into(), 3), ("axis".into(), 2)]
    );
}

#[test]
fn small_rules() {
    assert_eq!(short_axis(1), "X");
    assert_eq!(short_axis(8), "S2");
    assert_eq!(short_axis(9), "A9");
    assert_eq!(short_axis(0), "A0");
    assert_eq!(short_axis(-3), "A-3");
}
