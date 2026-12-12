// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use serde_json::Value;

/// What the real Python list model gave for fake rows (`testdata/gen_golden.py`, over the
/// frozen copy of `gremlin/ui/auto_mapping_tool_modules.py`).
const GOLDEN: &str = include_str!("testdata/golden.json");

struct Fake {
    rows: Vec<RawRow>,
    fail: Mutex<bool>,
}

impl AutoMappingBackend for Fake {
    fn modules(&self, _kind: Kind) -> Result<Vec<RawRow>, String> {
        if *self.fail.lock().unwrap() {
            return Err("KeyError: 'slug'".to_string());
        }
        Ok(self.rows.clone())
    }
}

fn raw_of(row: &Value) -> RawRow {
    RawRow {
        name: row["name"].as_str().unwrap().to_string(),
        slug: row["slug"].as_str().unwrap().to_string(),
        guid: row.get("guid").and_then(Value::as_str).map(str::to_string),
        // `int(row.get("vjoyId") or 0)`: absent and null both read as 0
        vjoy_id: row.get("vjoyId").and_then(Value::as_i64),
    }
}

fn cell_json(cell: Option<Cell>) -> Value {
    match cell {
        None => Value::Null,
        Some(Cell::Text(t)) => Value::String(t),
        Some(Cell::Int(n)) => Value::from(n),
    }
}

#[test]
fn every_row_role_and_count_matches_the_python_model() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden.as_object().unwrap();
    assert_eq!(cases.len(), 4);
    let mut checked = 0;
    for (name, case) in cases {
        let rows: Vec<RawRow> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(raw_of)
            .collect();
        let fake = Fake {
            rows,
            fail: Mutex::new(false),
        };
        let mut list = ModuleList::new(Kind::Input);
        list.reload(&fake).unwrap();
        assert_eq!(
            list.row_count() as i64,
            case["row_count"],
            "{name}: rowCount"
        );
        assert_eq!(i64::from(list.count()), case["count"], "{name}: count");
        for entry in case["data"].as_array().unwrap() {
            let row = entry["row"].as_i64().unwrap();
            for (role, want) in entry["roles"].as_object().unwrap() {
                let role: i32 = role.parse().unwrap();
                let got = usize::try_from(row).ok().and_then(|r| list.data(r, role));
                assert_eq!(cell_json(got), *want, "{name}: row {row} role {role}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 153);
}

#[test]
fn the_role_names_and_ids_match_the_python_model() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let names = golden["inputs"]["role_names"].as_object().unwrap();
    assert_eq!(names.len(), ROLES.len());
    for (id, name) in names {
        assert_eq!(role_id(name.as_str().unwrap()), Some(id.parse().unwrap()));
    }
    assert_eq!(role_id("key"), None);
}

#[test]
fn a_reload_replaces_the_rows_and_the_two_lists_ask_their_own_loader() {
    struct Both;
    impl AutoMappingBackend for Both {
        fn modules(&self, kind: Kind) -> Result<Vec<RawRow>, String> {
            Ok(match kind {
                Kind::Input => vec![RawRow {
                    name: "Stick".into(),
                    slug: "stick".into(),
                    ..RawRow::default()
                }],
                Kind::Output => vec![
                    RawRow {
                        name: "vJoy 1".into(),
                        slug: "v1".into(),
                        vjoy_id: Some(1),
                        ..RawRow::default()
                    },
                    RawRow {
                        name: "vJoy 2".into(),
                        slug: "v2".into(),
                        vjoy_id: Some(2),
                        ..RawRow::default()
                    },
                ],
            })
        }
    }
    let (mut inputs, mut outputs) = (ModuleList::new(Kind::Input), ModuleList::new(Kind::Output));
    assert_eq!((inputs.count(), outputs.count()), (0, 0));
    inputs.reload(&Both).unwrap();
    outputs.reload(&Both).unwrap();
    assert_eq!((inputs.count(), outputs.count()), (1, 2));
    assert_eq!(
        outputs.data(1, role_id("vjoyId").unwrap()),
        Some(Cell::Int(2))
    );
    assert_eq!(
        inputs.data(0, role_id("guid").unwrap()),
        Some(Cell::Text(String::new()))
    );
}

#[test]
fn a_loader_that_raised_leaves_the_rows_and_returns_its_text() {
    let fake = Fake {
        rows: vec![RawRow {
            name: "A".into(),
            slug: "a".into(),
            ..RawRow::default()
        }],
        fail: Mutex::new(false),
    };
    let mut list = ModuleList::new(Kind::Output);
    list.reload(&fake).unwrap();
    *fake.fail.lock().unwrap() = true;
    assert_eq!(list.reload(&fake), Err("KeyError: 'slug'".to_string()));
    assert_eq!(list.count(), 1);
}
