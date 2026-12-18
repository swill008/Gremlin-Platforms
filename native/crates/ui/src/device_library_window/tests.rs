// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library window's rules against `testdata/golden.json`, made by `gen_golden.py`
//! from `gremlin/ui/device_library_model.py` itself: every helper on many inputs, and every
//! library state with a list of model operations whose rows, details, selection and status
//! must come out exactly as Python made them (text compared with key order).

#[cfg(feature = "qt_base")]
use std::collections::HashMap;

use super::*;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).expect("golden.json parses")
}

fn text(v: &Value) -> String {
    serde_json::to_string(v).unwrap()
}

fn arr(v: &Value) -> &Vec<Value> {
    v.as_array().expect("an array")
}

fn st(v: &Value) -> &str {
    v.as_str().expect("a string")
}

/// The owner reads of one scenario, from its recorded answers.
struct Fake<'a> {
    sc: &'a Value,
    no_readers: bool,
}

impl Fake<'_> {
    fn listed(&self, key: &str, who: &str) -> bool {
        get(self.sc, key)
            .and_then(Value::as_array)
            .is_some_and(|l| l.iter().any(|k| k.as_str() == Some(who)))
    }
}

impl Reads for Fake<'_> {
    fn search(&mut self, text: &str) -> Option<Vec<String>> {
        if text == "fail" {
            return None;
        }
        Some(
            get(self.sc, "search")
                .and_then(|m| get(m, text))
                .map(|l| arr(l).iter().map(|k| st(k).to_owned()).collect())
                .unwrap_or_default(),
        )
    }

    fn inputs(&mut self, key: &str) -> Option<Value> {
        if self.no_readers || self.listed("inputs_fail", key) {
            return None;
        }
        get(self.sc, "inputs").and_then(|m| get(m, key)).cloned()
    }

    fn photo(&mut self, key: &str) -> Option<String> {
        if self.no_readers || self.listed("photo_fail", key) {
            return None;
        }
        get(self.sc, "photos")
            .and_then(|m| get(m, key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn device_photo(&mut self, folder: &str) -> Option<String> {
        if self.no_readers || self.listed("thumb_fail", folder) {
            return None;
        }
        get(self.sc, "thumbs")
            .and_then(|m| get(m, folder))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }
}

fn same(what: &str, got: &Value, want: &Value) {
    let (a, b) = (text(got), text(want));
    if a != b {
        let at = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
        let from = a.floor_char_boundary(at.saturating_sub(60));
        let (ea, eb) = (
            a.floor_char_boundary(at + 80),
            b.floor_char_boundary(at + 80),
        );
        panic!(
            "{what}
  got  ...{}
  want ...{}",
            &a[from..ea],
            &b[b.floor_char_boundary(from)..eb]
        );
    }
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn helpers_match_python() {
    let g = golden();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for case in arr(&g["functions"]) {
        let name = st(&case["fn"]);
        let input = &case["in"];
        let want = &case["out"];
        let got: Value = match name {
            "size_text" => json!(size_text(input.as_i64().unwrap())),
            "count_text" => json!(count_text(input.as_i64().unwrap())),
            "image_url" => json!(image_url(st(input))),
            "file_url" => json!(file_url(st(input))),
            "date" => json!(date(Some(input))),
            "date_time" => json!(date_time(Some(input))),
            "inputs_text" => json!(inputs_text(Some(input))),
            "short_id" => json!(short_id(input)),
            "py_str" => json!(py_str(input)),
            "twin_label" => {
                let names: Vec<String> = arr(&input["names"])
                    .iter()
                    .map(|n| st(n).to_owned())
                    .collect();
                json!(twin_label(&input["dev"], &names))
            }
            "and_words" => {
                let words: Vec<String> = arr(input).iter().map(|n| st(n).to_owned()).collect();
                json!(and_words(&words))
            }
            "also_move_text" => json!(also_move_text(arr(input))),
            "setup_sub" => setup_sub(input),
            "is_autosave" => json!(is_autosave(input)),
            "vjoy_text" => json!(vjoy_text(input)),
            "export_dest" => json!(export_dest(st(input))),
            "result" => result(st(&input["op"]), &input["value"]),
            "clamp_split" => json!(clamp_split(input.as_f64().unwrap())),
            "clean_settings" => Value::Object(clean_settings(input).expect("valid")),
            "moves" => match moves(input) {
                Some(list) => Value::Object(
                    list.into_iter()
                        .map(|(k, v)| (k.to_string(), json!(v)))
                        .collect(),
                ),
                None => Value::Null,
            },
            "profiles_using" => {
                let row = (!input["row"].is_null()).then(|| input["row"].clone());
                let (_, kept) = profiles_open_row(row.as_ref(), input["always"].as_bool().unwrap());
                profiles_result(kept.as_ref(), arr(&input["found"]))
            }
            other => panic!("unknown golden function {other}"),
        };
        same(&format!("{name}({})", text(input)), &got, want);
        *counts.entry(name.to_owned()).or_default() += 1;
    }
    assert!(counts.len() >= 20, "functions covered: {counts:?}");
}

#[test]
fn scenarios_match_python() {
    let g = golden();
    let mut compared = 0;
    for scenario in arr(&g["scenarios"]) {
        let name = st(&scenario["name"]);
        let sc = &scenario["scenario"];
        let mut reads = Fake {
            sc,
            no_readers: sc["no_readers"].as_bool().unwrap_or(false),
        };
        let settings_fail = sc["settings_fail"].as_bool().unwrap_or(false);
        let settings = sc["settings"].as_object().unwrap().clone();
        let mut lib = Library::new();
        if settings_fail {
            lib.settings =
                serde_json::from_str(r#"{"keep":3,"default_parts":[],"folder":"C:/Old"}"#).unwrap();
        }
        let mut devices: Vec<Value> = arr(&scenario["devices"]).clone();
        let steps = arr(&scenario["steps"]);
        let after = arr(&scenario["after"]);
        assert_eq!(steps.len(), after.len(), "{name}");
        for (i, (step, want)) in steps.iter().zip(after).enumerate() {
            let at = format!("{name} step {i} {}", text(step));
            let mut noted: Value = Value::Null;
            match st(&step["op"]) {
                "refresh" => {
                    if let Some(d) = step.get("devices") {
                        devices = arr(d).clone();
                    }
                    let given = (!settings_fail).then(|| settings.clone());
                    let told = lib.refresh(Some(devices.clone()), given, &mut reads);
                    // Python only tells the Library when its owner has `note_seen`.
                    if let (Some(list), false) = (told, reads.no_readers) {
                        noted = json!(list);
                    }
                }
                "toggleOpen" => lib.toggle_open(st(&step["key"]), &mut reads),
                "setAllOpen" => lib.set_all_open(step["on"].as_bool().unwrap(), &mut reads),
                "select" => {
                    lib.select(st(&step["key"]), &mut reads);
                }
                "pick" => lib.pick(st(&step["key"]), st(&step["how"]), &mut reads),
                "setFilter" => {
                    lib.set_filter(st(&step["name"]), step["on"].as_bool().unwrap(), &mut reads)
                }
                "setSearch" => lib.set_search(st(&step["text"]), &mut reads),
                "busy" => lib.busy = step["on"].as_bool().unwrap(),
                "size" => lib.take_size(step["value"].as_i64().unwrap()),
                other => panic!("unknown step {other}"),
            }
            same(
                &format!("{at}: rows"),
                &Value::Array(lib.rows.clone()),
                &want["rows"],
            );
            same(
                &format!("{at}: selected"),
                &json!(lib.selected),
                &want["selected"],
            );
            same(
                &format!("{at}: selectedKeys"),
                &json!(lib.picked),
                &want["selectedKeys"],
            );
            same(
                &format!("{at}: details"),
                &lib.details(&mut reads),
                &want["details"],
            );
            same(
                &format!("{at}: filters"),
                &lib.filters_map(),
                &want["filters"],
            );
            same(
                &format!("{at}: searchText"),
                &json!(lib.search),
                &want["searchText"],
            );
            same(
                &format!("{at}: statusText"),
                &json!(lib.status_text()),
                &want["statusText"],
            );
            same(
                &format!("{at}: folderText"),
                &json!(lib.folder_text()),
                &want["folderText"],
            );
            same(
                &format!("{at}: sticks"),
                &lib.connected_sticks(),
                &want["sticks"],
            );
            same(&format!("{at}: noteSeen"), &noted, &want["noteSeen"]);
            compared += 1;
        }
        // The queries, on the full list again.
        lib.busy = false;
        lib.refresh(
            Some(arr(&scenario["devices"]).clone()),
            Some(settings.clone()),
            &mut reads,
        );
        let q = &scenario["queries"];
        for f in arr(&q["find"]) {
            assert_eq!(
                lib.find_device(st(&f["name"]), st(&f["guid"])),
                st(&f["key"]),
                "{name} find {}",
                text(f)
            );
        }
        for (key, want) in q["newest"].as_object().unwrap() {
            assert_eq!(&lib.newest_setup(key), st(want), "{name} newest {key}");
        }
        for (key, want) in q["target"].as_object().unwrap() {
            let (n, gd) = lib.target(key);
            same(&format!("{name} target {key}"), &json!([n, gd]), want);
        }
        for (key, want) in q["shown"].as_object().unwrap() {
            assert_eq!(&lib.shown(key), st(want), "{name} shown {key}");
        }
        for (key, want) in q["deviceTarget"].as_object().unwrap() {
            same(
                &format!("{name} deviceTarget {key}"),
                &lib.device_target(key),
                want,
            );
        }
        for (key, want) in q["kind"].as_object().unwrap() {
            assert_eq!(lib.kind(key), st(want), "{name} kind {key}");
        }
    }
    assert!(compared > 400, "only {compared} steps compared");
}

#[test]
fn guids_and_fallbacks() {
    assert_eq!(
        clean_guids(&[json!("{G1}"), json!(""), json!(null), json!(2)]),
        ["{G1}", "None", "2"]
    );
    assert_eq!(removal_plan_fallback(None), json!({"module_file": ""}));
    assert_eq!(
        removal_plan_fallback(Some(&json!({"module": "m"}))),
        json!({"module_file": "m"})
    );
    assert_eq!(
        part_list()[4],
        json!({"key": "bindings", "label": "Bindings"})
    );
}

#[test]
fn busy_refresh_waits() {
    struct None_;
    impl Reads for None_ {
        fn search(&mut self, _: &str) -> Option<Vec<String>> {
            None
        }
        fn inputs(&mut self, _: &str) -> Option<Value> {
            None
        }
        fn photo(&mut self, _: &str) -> Option<String> {
            None
        }
        fn device_photo(&mut self, _: &str) -> Option<String> {
            None
        }
    }
    let mut lib = Library::new();
    lib.busy = true;
    let dev =
        json!({"key": "dev-1", "name": "A", "state": "connected", "guid": "{1}", "setups": []});
    assert_eq!(lib.refresh(Some(vec![dev.clone()]), None, &mut None_), None);
    assert!(lib.devices.is_empty() && lib.rows.is_empty());
    lib.busy = false;
    assert_eq!(
        lib.refresh(Some(vec![dev]), None, &mut None_),
        Some(vec!["{1}".to_owned()])
    );
    assert_eq!(lib.rows.len(), 1);
}

/// D-OFFLINE-EDIT (10 S22): the To list of Copy has the connected sticks first, then the ones
/// that aren't connected but have a module here, each with " (Not connected)" after the name in
/// its label only. A stick with no module here (from a pack, deleted), a built-in input and a
/// stick with no id aren't listed. The Swap list stays the connected sticks. On the old code
/// there was no such list: the To list was the connected sticks alone.
#[test]
fn the_copy_to_list_has_connected_sticks_first_then_the_unplugged_ones() {
    struct No;
    impl Reads for No {
        fn search(&mut self, _: &str) -> Option<Vec<String>> {
            None
        }
        fn inputs(&mut self, _: &str) -> Option<Value> {
            None
        }
        fn photo(&mut self, _: &str) -> Option<String> {
            None
        }
        fn device_photo(&mut self, _: &str) -> Option<String> {
            None
        }
    }
    let row = |key: &str, name: &str, state: &str, guid: &str, module: &str| {
        json!({"key": key, "name": name, "state": state, "guid": guid, "module": module,
               "setups": []})
    };
    let mut lib = Library::new();
    lib.refresh(
        Some(vec![
            row("d1", "Away stick", "not_connected", "{A}", "Away stick"),
            row("d2", "Here stick", "connected", "{B}", "Here stick"),
            row("d3", "Pack stick", "not_connected", "{C}", ""),
            row("d4", "Gone stick", "deleted", "{D}", "Gone stick"),
            row("d5", "No id stick", "not_connected", "", "No id stick"),
            json!({"key": "d6", "name": "Keyboard", "state": "builtin", "guid": "{E}",
                   "module": "Keyboard", "builtIn": true, "setups": []}),
            row("d7", "Far stick", "not_connected", "{F}", "Far stick"),
        ]),
        None,
        &mut No,
    );
    let targets = lib.copy_targets();
    let labels: Vec<&str> = arr(&targets).iter().map(|t| st(&t["label"])).collect();
    assert_eq!(
        labels,
        [
            "Here stick",
            "Away stick (Not connected)",
            "Far stick (Not connected)"
        ]
    );
    // What is passed on stays plain.
    let names: Vec<&str> = arr(&targets).iter().map(|t| st(&t["name"])).collect();
    assert_eq!(names, ["Here stick", "Away stick", "Far stick"]);
    let guids: Vec<&str> = arr(&targets).iter().map(|t| st(&t["guid"])).collect();
    assert_eq!(guids, ["{B}", "{A}", "{F}"]);
    // Swap's list: only the connected sticks.
    assert_eq!(arr(&lib.connected_sticks()).len(), 1);
}

/// A `file:` URL reads as Qt's `QUrl(url).toLocalFile()` (the 45 URLs of the golden file made
/// by PySide6's `QUrl`, odd forms included): the path is the golden's local file through the
/// module's own path rules, "." where Qt names no file.
#[cfg(feature = "qt_base")]
#[test]
fn file_urls_read_as_qt_reads_them_library() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_setup_expected.json"
    );
    let g: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).unwrap();
    let rows = g["to_local_file"].as_array().expect("rows");
    assert!(rows.len() > 40, "the odd URLs are in the golden file");
    for row in rows {
        let (url, local) = (row[0].as_str().unwrap(), row[1].as_str().unwrap());
        if !url.starts_with("file:") {
            continue;
        }
        let want = to_local_path(if local.is_empty() { "." } else { local });
        assert_eq!(to_local_path(url), want, "{row}");
    }
}
