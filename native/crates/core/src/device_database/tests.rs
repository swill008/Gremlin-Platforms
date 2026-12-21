// SPDX-License-Identifier: GPL-3.0-only

//! The device database against `test/golden_files/device_database_expected.json` (made by
//! The old program's `DeviceDatabase`, `DeviceMapping` and `layout_of` over the real
//! `device_db.json` and made-up files), plus the shipped file loading from disk.

use serde_json::Value as Json;

use super::*;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/device_database_expected.json");
const MODES: [Option<&str>; 5] = [
    Some("Numerical"),
    Some("Numerical and Label"),
    Some("Label"),
    Some("Other"),
    None,
];

fn kind_of(text: &str) -> InputType {
    match text {
        "axis" => InputType::JoystickAxis,
        "button" => InputType::JoystickButton,
        "hat" => InputType::JoystickHat,
        other => panic!("kind {other}"),
    }
}

#[test]
fn every_database_of_the_golden_file_answers_as_python_does() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let mut asked = 0;
    for case in golden["databases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let database = match case["text"].as_str() {
            None => DeviceDatabase::empty(),
            Some(text) => match DeviceDatabase::parse(text.as_bytes()) {
                Ok(database) => {
                    assert!(
                        case["loaded"].as_bool().unwrap(),
                        "{name}: Python refused it"
                    );
                    database
                }
                Err(_) => {
                    assert!(!case["loaded"].as_bool().unwrap(), "{name}: Python took it");
                    assert_eq!(case["load_log"][0][0], "ERROR", "{name}");
                    DeviceDatabase::empty()
                }
            },
        };
        for query in case["queries"].as_array().unwrap() {
            let vendor = query["vendor_id"].as_i64().unwrap();
            let product = query["product_id"].as_i64().unwrap();
            let found = database.lookup(vendor, product);
            let logged = query["log"].as_array().unwrap();
            if found == Lookup::MappingMissing {
                assert_eq!(logged.len(), 1, "{name}");
                assert_eq!(logged[0][0], "WARNING");
                assert_eq!(
                    logged[0][1],
                    missing_mapping_text(vendor, product),
                    "{name}"
                );
            } else {
                assert!(logged.is_empty(), "{name}: {logged:?}");
            }
            let Lookup::Found(mapping) = found else {
                assert!(
                    !query["found"].as_bool().unwrap(),
                    "{name} {vendor}/{product}"
                );
                assert!(query["rows"].is_null());
                continue;
            };
            assert!(
                query["found"].as_bool().unwrap(),
                "{name} {vendor}/{product}"
            );
            for row in query["rows"].as_array().unwrap() {
                let kind = kind_of(row[0].as_str().unwrap());
                let index = row[1].as_i64().unwrap();
                for (mode, want) in MODES.iter().zip(row[2].as_array().unwrap()) {
                    let mode = mode.map_or(DisplayMode::of(&Json::Null), |m| {
                        DisplayMode::of(&Json::String(m.to_owned()))
                    });
                    assert_eq!(
                        mapping.input_name(kind, index, mode).as_deref(),
                        want.as_str(),
                        "{name} {vendor}/{product} {kind:?} {index} {mode:?}"
                    );
                    asked += 1;
                }
            }
        }
    }
    assert!(asked > 5_000, "only {asked} names asked");
}

#[test]
fn layouts_are_what_python_reports() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    for case in golden["layouts"].as_array().unwrap() {
        let map: Vec<i64> = case["axis_map"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let got = layout_of(
            &map,
            case["axis_count"].as_i64().unwrap(),
            case["buttons"].as_i64().unwrap(),
            case["hats"].as_i64().unwrap(),
        );
        let want = match &case["layout"] {
            Json::Null => None,
            layout => Some((
                layout[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap())
                    .collect::<Vec<_>>(),
                layout[1].as_i64().unwrap(),
                layout[2].as_i64().unwrap(),
            )),
        };
        assert_eq!(got, want, "{case}");
    }
}

#[test]
fn the_shipped_file_loads_from_disk_and_a_missing_one_is_empty() {
    let shipped = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../device_db.json");
    let database = DeviceDatabase::load_file(&shipped);
    assert_eq!(database.device_count(), 12);
    assert!(database.get_mapping(16536, 48902).is_some());
    assert!(database.get_mapping(1, 1).is_none());
    let missing = DeviceDatabase::load_file(&shipped.with_file_name("nothing_here.json"));
    assert_eq!(missing, DeviceDatabase::empty());
    // A folder is not a file: empty, as the old program's isfile check.
    assert_eq!(
        DeviceDatabase::load_file(shipped.parent().unwrap()),
        DeviceDatabase::empty()
    );
}

#[test]
fn the_error_lines_start_as_pythons() {
    assert_eq!(
        load_error_text("C:\\x\\device_db.json", "boom"),
        "There was an error loading device database C:\\x\\device_db.json: boom"
    );
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let bad = golden["databases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "not json")
        .unwrap();
    let want = bad["load_log"][0][1].as_str().unwrap();
    assert!(load_error_text("{path}", "").starts_with(&want[..want.len() - 2]));
}

#[test]
fn display_mode_reads_only_the_three_texts() {
    assert_eq!(DisplayMode::of(&Json::from("Label")), DisplayMode::Label);
    assert_eq!(DisplayMode::of(&Json::from("label")), DisplayMode::Other);
    assert_eq!(DisplayMode::of(&Json::from(3)), DisplayMode::Other);
    assert_eq!(DisplayMode::of(&Json::Null), DisplayMode::Other);
}
