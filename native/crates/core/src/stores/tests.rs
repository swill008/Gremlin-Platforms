// SPDX-License-Identifier: GPL-3.0-only

use std::collections::BTreeMap;

use serde_json::json;

use super::*;
use crate::fingerprint::{
    background_key, history_picture_name, library_device_key, profile_recovery_key, stored_guid_key,
};

macro_rules! sample {
    ($rel:literal) => {
        include_str!(concat!(
            "../../../../../test/golden_files/stores/samples/",
            $rel
        ))
    };
}

const GUID: &str = "{6C3D1E20-1111-2222-3333-444455556666}";
const STICK: &str = "Stick Größe 日本";
const PNG_HEX: &str = "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360f8cfc0f01f0005000201a5f645400000000049454e44ae426082";

fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn assert_same(a: &Value, b: &Value) {
    assert_eq!(same_json(a, b), Vec::<String>::new());
}

// -- same_json, the port of compare.py --

#[test]
fn same_json_follows_compare_py() {
    assert!(same_json(
        &json!({"a": 1, "b": [1, 2]}),
        &json!({"b": [1, 2], "a": 1.0})
    )
    .is_empty());
    assert!(same_json(&value("1"), &value("1.0")).is_empty());
    assert!(same_json(&value("1e16"), &value("10000000000000000")).is_empty());
    assert!(!same_json(&json!(true), &json!(1)).is_empty());
    assert!(!same_json(&json!(null), &json!(0)).is_empty());
    assert!(!same_json(&json!("1"), &json!(1)).is_empty());
    assert!(!same_json(&json!([1, 2]), &json!([2, 1])).is_empty());
    let diffs = same_json(&json!({"a": 1, "b": 2}), &json!({"b": 2, "c": 3}));
    assert_eq!(
        diffs,
        vec!["$.a: only in the first", "$.c: only in the second"]
    );
    let long: Vec<Value> = (0..200)
        .collect::<Vec<i32>>()
        .into_iter()
        .map(Value::from)
        .collect();
    let other: Vec<Value> = (1..201)
        .collect::<Vec<i32>>()
        .into_iter()
        .map(Value::from)
        .collect();
    assert_eq!(
        same_json(&Value::Array(long), &Value::Array(other)).len(),
        MAX_DIFFS
    );
}

// -- settings --

#[test]
fn settings_round_trip_and_values() {
    let sample = sample!("configuration.json");
    let cfg = ConfigFile::read(sample).unwrap();
    let g = |name: &str| cfg.get("global", "general", name).unwrap();
    assert_eq!(g("count").as_int(), Some(42));
    assert_eq!(g("ratio").as_float(), Some(1e-05));
    assert_eq!(g("big").as_float(), Some(1e16));
    assert_eq!(g("whole").as_float(), Some(1.0));
    assert_eq!(g("on").as_bool(), Some(true));
    assert_eq!(g("off").as_bool(), Some(false));
    assert!(g("off").expose);
    assert_eq!(g("title").value, "Größe 日本 \"q\"");
    assert_eq!(g("hat").value, "north-east");
    assert_eq!(g("big").properties["max"], json!(1e17));
    let placed = cfg.get("display", "window", "placement").unwrap();
    assert_eq!(
        value(&placed.value),
        json!({"screen": "DISPLAY1", "x": 10, "y": 20})
    );
    let again = ConfigFile::read(&cfg.write()).unwrap();
    assert_same(&value(sample), &again.to_value());
}

#[test]
fn settings_value_forms_are_python_str_forms() {
    assert_eq!(python_float_text(1e-05), "1e-05");
    assert_eq!(python_float_text(1e16), "1e+16");
    assert_eq!(python_float_text(1.0), "1.0");
    assert_eq!(
        python_float_text(0.30000000000000004),
        "0.30000000000000004"
    );
    assert_eq!(python_float_text(f64::INFINITY), "inf");
    assert_eq!(python_bool_text(true), "True");
    let cfg = ConfigFile::read(sample!("configuration.json")).unwrap();
    for (name, f) in [("ratio", 1e-05), ("big", 1e16), ("whole", 1.0)] {
        assert_eq!(
            cfg.get("global", "general", name).unwrap().value,
            python_float_text(f)
        );
    }
}

#[test]
fn settings_unknown_fields_and_new_settings_survive() {
    let text = r#"{"a":{"b":{"x":{"data_type":"int","expose":false,"properties":{},"value":"1","note":"hi"}}},"other":5}"#;
    let mut cfg = ConfigFile::read(text).unwrap();
    let mut s = cfg.get("a", "b", "x").unwrap();
    assert_eq!(s.extra["note"], json!("hi"));
    s.value = "2".into();
    cfg.set("a", "b", "x", &s);
    cfg.set("n", "g", "y", &s);
    let again = ConfigFile::read(&cfg.write()).unwrap();
    assert_eq!(again.get("a", "b", "x").unwrap().extra["note"], json!("hi"));
    assert_eq!(again.get("n", "g", "y").unwrap().as_int(), Some(2));
    assert_eq!(again.to_value()["other"], json!(5));
    assert!(ConfigFile::read("[1]").is_err());
}

// -- module files --

#[test]
fn module_files_round_trip_in_order() {
    for sample in [
        sample!("modules/stick/module.json"),
        sample!("modules/osc/module.json"),
    ] {
        let module = ModuleFile::read(sample).unwrap();
        let text = module.write();
        let again = ModuleFile::read(&text).unwrap();
        assert_same(&value(sample), &Value::Object(again.doc.clone()));
        let keys: Vec<&String> = again.doc.keys().collect();
        let want: Vec<&String> = module.doc.keys().collect();
        assert_eq!(keys, want, "insertion order is kept");
        assert_eq!(again.kind(), Some("control.hardware"));
    }
}

#[test]
fn module_file_values() {
    let module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
    assert_eq!(module.device(), Some(STICK));
    assert_eq!(
        module.doc["calibration"],
        json!({"1": [0, 100.5, 1e-05, 1e16]})
    );
    assert_eq!(
        module.doc["flags"],
        json!({"on": true, "off": false, "none": null})
    );
    assert_eq!(module.doc["claim"]["friendly"]["btn:2"], json!("Größe"));
    assert_eq!(module.nodes().map(Vec::len), Some(2));
    let osc = ModuleFile::read(sample!("modules/osc/module.json")).unwrap();
    let server = osc.server().unwrap();
    assert_eq!(server["port"], json!(9001));
    assert_eq!(server["allow_senders"], json!(["10.0.0.0/8"]));
    let ident = DeviceIdentity::read(sample!("modules/stick/device.json")).unwrap();
    assert_eq!(
        ident,
        DeviceIdentity {
            format: 1,
            id: "6C3D1E20111122223333444455556666".into(),
            name: STICK.into()
        }
    );
    assert_same(
        &value(sample!("modules/stick/device.json")),
        &value(&ident.write()),
    );
    assert_eq!(stored_guid_key(GUID), ident.id);
    assert!(ModuleFile::read("not json").is_err());
}

#[test]
fn module_unknown_fields_survive() {
    let mut module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
    module.doc.insert("futureField".into(), json!({"x": [1]}));
    let again = ModuleFile::read(&module.write()).unwrap();
    assert_eq!(again.doc["futureField"], json!({"x": [1]}));
}

// -- History --

#[test]
fn history_lines_round_trip() {
    for text in [
        sample!("history/modules.jsonl"),
        sample!("history/profile.jsonl"),
        sample!("history/settings.jsonl"),
    ] {
        let entries = history_parse(text);
        assert_eq!(entries.len(), 1);
        let written: String = entries.iter().map(history_line).collect();
        let want: Vec<Value> = text.lines().map(value).collect();
        let got: Vec<Value> = written.lines().map(value).collect();
        assert_same(&Value::Array(want), &Value::Array(got));
        assert!(written.ends_with('\n') && written.matches('\n').count() == 1);
    }
    let raw = history_line(&history_parse(sample!("history/modules.jsonl"))[0]);
    assert!(raw.contains("Größe 日本") && !raw.contains("\\u00f6"));
}

#[test]
fn history_damaged_lines_are_skipped() {
    let good = sample!("history/settings.jsonl").trim_end().to_string();
    let text = format!(
        "{good}\n\n{{\"id\": \"a\", \"at\": 1e12}}\n{{\"id\": 5}}\n[1]\n{{\"id\": \"b\", \"subject\": 3}}\n{{cut\n{{\"id\": \"g\", \"kind\": \"group\", \"before\": [{{\"subject\": 1}}]}}\n{{\"id\": \"ok\", \"at\": null, \"subject\": null, \"later\": 1}}\n"
    );
    let entries = history_parse(&text);
    let ids: Vec<&str> = entries.iter().filter_map(|e| e["id"].as_str()).collect();
    assert_eq!(ids, vec!["00000000000000000000000000000003", "ok"]);
    assert_eq!(entries[1]["later"], json!(1));
    let deep = format!(
        "{{\"id\": \"d\", \"x\": {}1{}}}",
        "[".repeat(70),
        "]".repeat(70)
    );
    assert!(history_parse(&deep).is_empty());
}

#[test]
fn history_picture_name_matches_sample() {
    let png = hex::decode(PNG_HEX).unwrap();
    let fp = value(sample!("fingerprints.json"));
    assert_eq!(
        history_picture_name(&png, "Photo.PNG"),
        fp["history_picture_name"].as_str().unwrap()
    );
    let entry = &history_parse(sample!("history/modules.jsonl"))[0];
    assert_eq!(entry["after"]["file"], fp["history_picture_name"]);
}

// -- Device Library --

#[test]
fn library_round_trips_and_key_matches() {
    let sample = sample!("library/library.json");
    let lib = LibraryFile::read(sample).unwrap();
    assert_eq!(lib.format(), Some(1));
    assert_eq!(lib.device_keys(), vec!["dev-6d30b8b5"]);
    let origins: Vec<&str> = lib
        .setups("dev-6d30b8b5")
        .iter()
        .filter_map(|s| s["origin"].as_str())
        .collect();
    assert_eq!(origins, vec!["user", "autosave"]);
    assert_same(&value(sample), &value(&lib.write()));
    let fp = value(sample!("fingerprints.json"));
    let device = &lib.devices()[0];
    let key = device["key"].as_str().unwrap();
    assert_eq!(key, fp["library_key_by_guid"].as_str().unwrap());
    assert_eq!(
        library_device_key(
            device["name"].as_str().unwrap(),
            device["guid"].as_str().unwrap()
        ),
        key
    );
    assert_eq!(
        library_device_key("  Some   Stick ", ""),
        fp["library_key_by_name"].as_str().unwrap()
    );
}

#[test]
fn library_unknown_fields_survive() {
    let mut lib = LibraryFile::read(sample!("library/library.json")).unwrap();
    lib.doc.insert("future".into(), json!(true));
    assert_eq!(
        LibraryFile::read(&lib.write()).unwrap().doc["future"],
        json!(true)
    );
}

#[test]
fn library_index_round_trips() {
    let sample = sample!("library/index.json");
    let index = library_index_read(sample).unwrap();
    assert_eq!(index.len(), 2);
    assert_eq!(index[0].0, "setup1.gmap.members.json");
    assert_same(&value(sample), &value(&library_index_write(&index)));
}

#[test]
fn pack_member_lists_name_the_files() {
    // Zip reading is not in core; the sample lists what a pack holds.
    for (sample, exact) in [
        (sample!("library/setup1.gmap.members.json"), true),
        (sample!("library/setup2.gmap.members.json"), false),
    ] {
        let members = value(sample);
        let names: Vec<&str> = members
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        for want in ["gmap.json", "module.json", "pictures/photo.png"] {
            assert!(names.contains(&want), "{want}");
        }
        assert_eq!(names.contains(&"exact/module.json"), exact);
        let head = value(members["gmap.json"].as_str().unwrap());
        assert_eq!(head["format"], json!("gremlin-device"));
        assert_eq!(head["id"], json!("6C3D1E20111122223333444455556666"));
        let module = ModuleFile::read(members["module.json"].as_str().unwrap()).unwrap();
        assert_eq!(module.device(), Some(STICK));
        assert_eq!(
            hex::decode(members["pictures/photo.png"]["hex"].as_str().unwrap()).unwrap(),
            hex::decode(PNG_HEX).unwrap()
        );
    }
}

#[test]
fn background_key_from_module_matches_sample() {
    let module = ModuleFile::read(sample!("modules/stick/module.json")).unwrap();
    let png = hex::decode(PNG_HEX).unwrap();
    let nodes: Vec<Value> = module
        .nodes()
        .unwrap()
        .iter()
        .filter(|n| n["plane"] == json!("background"))
        .cloned()
        .collect();
    let sizes = BTreeMap::from([("pictures/photo.png".to_string(), png.len() as i64)]);
    assert_eq!(
        background_key(1, &Value::Array(nodes), &sizes),
        value(sample!("fingerprints.json"))["background_key"]
            .as_str()
            .unwrap()
    );
}

// -- recovery, endpoint --

#[test]
fn recovery_copy_round_trips_and_name_matches() {
    let sample = sample!("recovery/profile-my_profile-b7082928bd7ebe14.json");
    let copy = RecoveryCopy::read(sample).unwrap();
    assert_eq!(copy.saved_at, "2026-12-11T10:30:00");
    assert!(copy.xml.contains("Größe 日本"));
    let text = copy.write();
    assert_eq!(RecoveryCopy::read(&text).unwrap(), copy);
    assert!(text.find("\"path\"") < text.find("\"savedAt\""));
    assert_same(&value(sample), &value(&text));
    let fp = value(sample!("fingerprints.json"));
    let key = profile_recovery_key(&copy.path, "C:\\Windows");
    assert_eq!(format!("{key}.json"), fp["recovery_name"].as_str().unwrap());
}

#[test]
fn endpoint_round_trips() {
    let sample = sample!("api/endpoint.json");
    let ep = Endpoint::read(sample).unwrap();
    assert_eq!(ep.address, "\\\\.\\pipe\\gremlin-golden");
    assert_eq!((ep.version, ep.pid), (2, 4242));
    assert_eq!(ep.key_bytes().unwrap(), (0u8..16).collect::<Vec<_>>());
    let text = ep.write();
    assert_same(&value(sample), &value(&text));
    let order: Vec<String> = value(&text).as_object().unwrap().keys().cloned().collect();
    assert_eq!(order, ["address", "key", "version", "pid"]);
    assert!(Endpoint::read("{}").is_err());
}

// -- driver files --

#[test]
fn driver_jobs_round_trip() {
    let sample = sample!("drivers/jobs.json");
    let jobs = jobs_read(sample).unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].op, "vjoy_setup");
    assert_eq!(jobs[0].devices[0].id, 1);
    assert_eq!(jobs[0].files[0].kind, "bundled");
    assert_eq!(jobs[1].driver, "hidhide");
    assert_same(&value(sample), &value(&jobs_write(&jobs)));
    assert!(jobs_read(r#"{"version": 2, "jobs": []}"#).is_err());
    assert!(jobs_read(r#"{"version": 1, "jobs": [{"op": "x", "driver": "vjoy"}]}"#).is_err());
    assert!(jobs_read(
        r#"{"version": 1, "jobs": [{"op": "install", "driver": "v", "devices": [{"id": true}]}]}"#
    )
    .is_err());
}

#[test]
fn driver_results_round_trip() {
    let sample = sample!("drivers/jobs-results.json");
    let (results, finished) = results_read(sample);
    assert!(finished);
    assert_eq!(
        results.iter().map(|r| r.state.as_str()).collect::<Vec<_>>(),
        ["done", "failed"]
    );
    assert!(results[0].restart);
    assert_eq!(results[0].added, vec![1]);
    assert_eq!(results[1].message, "Größe");
    assert_same(&value(sample), &value(&results_write(&results, finished)));
    assert_eq!(
        results_read(r#"{"version": 1, "jobs": [{"state": "bogus"}]}"#),
        (vec![], false)
    );
    assert_eq!(results_read("nonsense"), (vec![], false));
}

#[test]
fn driver_lost_and_pending_round_trip() {
    let sample = sample!("drivers/vjoy_lost.json");
    let lost = lost_read(sample);
    assert_eq!(lost.iter().map(|d| d.id).collect::<Vec<_>>(), vec![1]);
    assert_eq!(lost[0].axes, ["x", "y", "z"]);
    assert_same(&value(sample), &value(&lost_write(&lost)));
    assert!(lost_read("{}").is_empty());
    let sample = sample!("drivers/pending.json");
    let pending = pending_read(sample).unwrap();
    assert_eq!(pending["step"], json!(2));
    assert_same(&value(sample), &value(&pending_write(&pending)));
    assert!(pending_read("{}").is_none());
}

// -- device journal --

#[test]
fn device_journal_round_trips() {
    let sample = sample!("devices.json");
    let journal = DeviceJournal::read(sample).unwrap();
    assert_eq!(
        journal.state("HID\\VID_1234&PID_5678\\7&1"),
        Some("disabled")
    );
    let text = journal.write();
    assert!(text.contains("Größe"));
    assert_same(&value(sample), &value(&text));
    let mut kept =
        DeviceJournal::read(r#"{"a":{"name":"n","state":"s","time":"t","result":"r","more":1}}"#)
            .unwrap();
    kept.entries[0].1.state = "enabled".into();
    let again = DeviceJournal::read(&kept.write()).unwrap();
    assert_eq!(again.entries[0].1.extra["more"], json!(1));
    assert_eq!(again.state("a"), Some("enabled"));
}
#[test]
fn golden_packs_read_to_their_member_lists() {
    for (pack, list) in [
        (
            &include_bytes!(concat!(
                "../../../../../test/golden_files/stores/samples/",
                "library/setup1.gmap"
            ))[..],
            sample!("library/setup1.gmap.members.json"),
        ),
        (
            &include_bytes!(concat!(
                "../../../../../test/golden_files/stores/samples/",
                "library/setup2.gmap"
            ))[..],
            sample!("library/setup2.gmap.members.json"),
        ),
    ] {
        let want = value(list);
        let got = PackMembers::read(pack).unwrap();
        let want = want.as_object().unwrap();
        assert_eq!(got.names().len(), want.len());
        for (name, expect) in want {
            let bytes = got.get(name).unwrap_or_else(|| panic!("{name}"));
            match expect {
                Value::String(text) => assert_eq!(bytes, text.as_bytes(), "{name}"),
                other => assert_eq!(hex::encode(bytes), other["hex"].as_str().unwrap()),
            }
        }
        let read = DevicePack::read(pack).unwrap();
        assert_eq!(read.gmap["format"], json!("gremlin-device"));
        assert_eq!(read.pictures["photo.png"], hex::decode(PNG_HEX).unwrap());
        assert!(read.module.unwrap().is_object());
    }
}

#[test]
fn written_pack_reads_back_the_same() {
    let pack = PackMembers {
        members: vec![
            (
                "gmap.json".into(),
                br#"{"format":"gremlin-device","version":1,"parts":["folder"]}"#.to_vec(),
            ),
            (
                "module.json".into(),
                b"{\"kind\":\"control.hardware\"}".to_vec(),
            ),
            ("pictures/a.png".into(), vec![0, 1, 2, 255, 0, 1, 2, 255]),
            ("bindings/outputs/x.json".into(), b"{}".to_vec()),
            ("bindings/outputs/x/pictures/b.png".into(), vec![9, 9]),
            ("bindings/outputs/y/pictures/c.png".into(), vec![1]),
        ],
    };
    let bytes = pack.write().unwrap();
    assert_eq!(PackMembers::read(&bytes).unwrap(), pack);
    let read = DevicePack::read(&bytes).unwrap();
    assert_eq!(read.pictures.len(), 1);
    assert_eq!(read.output_pictures.len(), 1);
    assert_eq!(read.output_pictures["x"]["b.png"], vec![9, 9]);
    assert_eq!(read.bytes, bytes.len());
}

#[test]
fn pack_safe_member_matches_python() {
    assert_eq!(pack_safe_member("pictures/a.png"), "a.png");
    for bad_name in [
        "pictures/",
        "pictures/..",
        "pictures/.",
        "pictures/a/b",
        "pictures\\a",
        "pictures/a\\b",
        "other/a.png",
        "pictures/dir/",
    ] {
        assert_eq!(pack_safe_member(bad_name), "", "{bad_name}");
    }
}

#[test]
fn pack_refusals_use_python_texts() {
    let msg = |members: Vec<(&str, &str)>| {
        let pack = PackMembers {
            members: members
                .into_iter()
                .map(|(n, d)| (n.to_string(), d.as_bytes().to_vec()))
                .collect(),
        };
        DevicePack::read(&pack.write().unwrap())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        PackMembers::read(b"nope").unwrap_err().to_string(),
        "pack: Not a valid zip."
    );
    assert_eq!(
        DevicePack::read(b"nope").unwrap_err().to_string(),
        "This isn't a device file."
    );
    assert_eq!(msg(vec![("x", "")]), "This isn't a device file.");
    assert_eq!(
        msg(vec![("gmap.json", r#"{"format":"x"}"#)]),
        "This isn't a device file."
    );
    assert_eq!(
        msg(vec![("gmap.json", r#"{"format":"gremlin-device","version":2,"app":"9.9"}"#)]),
        "This file was made by a newer Gremlin-Platforms (version 9.9). Update the program to import it."
    );
    assert_eq!(
        msg(vec![("gmap.json", r#"{"format":"gremlin-device"}"#)]),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        msg(vec![
            ("gmap.json", r#"{"format":"gremlin-device"}"#),
            ("module.json", "[]")
        ]),
        "This file can't be read. Check that it's the right file and try again."
    );
}

#[test]
fn pack_too_big_is_refused_before_reading() {
    let big = vec![0u8; 65 * 1024 * 1024];
    let bytes = PackMembers {
        members: vec![("a".into(), big)],
    }
    .write()
    .unwrap();
    assert!(bytes.len() < 1024 * 1024);
    let err = PackMembers::read(&bytes).unwrap_err().to_string();
    assert!(
        err.contains("unpacks to 65 MB and the most is 64 MB"),
        "{err}"
    );
}

#[test]
fn history_snapshot_golden_and_round_trip() {
    let entry = history_parse(sample!("history/profile.jsonl"));
    let before = entry[0]["before"].as_str().unwrap();
    let after = entry[0]["after"].as_str().unwrap();
    let text = history_unpack_text(before).unwrap().unwrap();
    assert!(text.starts_with('<'), "{text}");
    assert_ne!(history_unpack_text(after).unwrap().unwrap(), text);
    for t in [text.as_str(), "", "größe 日本 ".repeat(500).as_str()] {
        assert_eq!(
            history_unpack_text(&history_pack_text(t)).unwrap().unwrap(),
            t
        );
    }
    assert_eq!(history_unpack_text("").unwrap(), None);
    assert!(history_unpack_text("!!!").is_err());
    assert!(history_unpack_text("AAAA").is_err());
}
