// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library window's rules. `testdata/golden.json` holds saved answers, kept by hand from
//! the old program's Library model (since removed): every helper that did not change on
//! many inputs, and every library state with a list of model operations whose filters,
//! search, sticks and queries must come out as the old program made them (text compared with key
//! order). What 10 S72-S82 changed (the rows, the details, the status line, the selection
//! over the folded autosaves) is tested below with hand-made devices.

#[cfg(feature = "qt_base")]
use std::collections::HashMap;

use serde_json::{json, Value};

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
    assert!(counts.len() >= 15, "functions covered: {counts:?}");
}

/// The backend's additions to a device of the old data (10 S72-S82): each configuration's
/// `title` (its name, its date when it has none), the date it was `made`, who `madeBy`.
fn as_the_backend_lists(devices: &[Value]) -> Vec<Value> {
    let mut devices = devices.to_vec();
    for device in &mut devices {
        for setup in device["setups"].as_array_mut().into_iter().flatten() {
            // The old data has names that aren't text (a number, a flag): shown as the old program wrote them.
            let name = match &setup["name"] {
                Value::Null => String::new(),
                other => py_str(other),
            };
            let name = if name == "None" { String::new() } else { name };
            let created = setup["created"].as_str().unwrap_or("").to_owned();
            setup["title"] = json!(if name.is_empty() {
                created.get(..10).unwrap_or("").to_owned()
            } else {
                name
            });
            setup["made"] = json!(created);
            setup["madeBy"] = json!("");
        }
    }
    devices
}

/// Every state and step of the old run, made again, gives what was recorded when this was last
/// reviewed against the spec (the filters, search, sticks and queries as the old program made them;
/// the rows, details, status line and selection as 10 S72-S82 makes them). To record again run
/// this test once with `GREMLIN_RECORD_GOLDEN=1` and read the diff of `testdata/golden.json`.
#[test]
fn scenarios_give_the_recorded_rows_details_and_status() {
    let mut g = golden();
    let record = std::env::var_os("GREMLIN_RECORD_GOLDEN").is_some();
    let mut recorded: Vec<(Vec<Value>, serde_json::Map<String, Value>)> = Vec::new();
    let mut compared = 0;
    for scenario in arr(&g["scenarios"]) {
        recorded.push((Vec::new(), serde_json::Map::new()));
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
        let mut devices: Vec<Value> = as_the_backend_lists(arr(&scenario["devices"]));
        let steps = arr(&scenario["steps"]);
        let after = arr(&scenario["after"]);
        assert_eq!(steps.len(), after.len(), "{name}");
        for (i, (step, want)) in steps.iter().zip(after).enumerate() {
            let at = format!("{name} step {i} {}", text(step));
            let mut noted: Value = Value::Null;
            match st(&step["op"]) {
                "refresh" => {
                    if let Some(d) = step.get("devices") {
                        devices = as_the_backend_lists(arr(d));
                    }
                    let given = (!settings_fail).then(|| settings.clone());
                    let told = lib.refresh(Some(devices.clone()), given, &mut reads);
                    // The old program only tells the Library when its owner has `note_seen`.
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
            let got = json!({
                "rows": lib.rows.clone(),
                "selected": lib.selected,
                "selectedKeys": lib.picked,
                "details": lib.details(&mut reads),
                "filters": lib.filters_map(),
                "searchText": lib.search,
                "statusText": lib.status_text(),
                "folderText": lib.folder_text(),
                "sticks": lib.connected_sticks(),
                "noteSeen": noted,
            });
            if record {
                recorded.last_mut().unwrap().0.push(got);
                compared += 1;
                continue;
            }
            for key in got.as_object().unwrap().keys() {
                same(&format!("{at}: {key}"), &got[key], &want[key]);
            }
            compared += 1;
        }
        // The queries, on the full list again.
        lib.busy = false;
        lib.refresh(
            Some(as_the_backend_lists(arr(&scenario["devices"]))),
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
            if record {
                recorded
                    .last_mut()
                    .unwrap()
                    .1
                    .insert(key.clone(), json!(lib.shown(key)));
            } else {
                assert_eq!(&lib.shown(key), st(want), "{name} shown {key}");
            }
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
    if record {
        for (scenario, after) in g["scenarios"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(recorded)
        {
            scenario["after"] = Value::Array(after.0);
            scenario["queries"]["shown"] = Value::Object(after.1);
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/device_library_window/testdata/golden.json");
        std::fs::write(path, serde_json::to_string(&g).unwrap()).unwrap();
    }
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
/// by Qt for Python's `QUrl`, odd forms included): the path is the golden's local file through the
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

// ---- 10 S72-S82: several configurations per device -------------------------------------------

/// Reads with a stick whose active configuration was edited (or not).
struct Edits {
    answer: Value,
    asked: Vec<String>,
}

impl Reads for Edits {
    fn search(&mut self, text: &str) -> Option<Vec<String>> {
        Some(
            [("auto", vec!["a1"]), ("hat", vec!["c1"])]
                .iter()
                .find(|(t, _)| *t == text)
                .map(|(_, keys)| keys.iter().map(|k| (*k).to_owned()).collect())
                .unwrap_or_default(),
        )
    }
    fn inputs(&mut self, _: &str) -> Option<Value> {
        Some(json!({"buttons": 29, "axes": 6, "hats": 1}))
    }
    fn photo(&mut self, key: &str) -> Option<String> {
        (key == "c1").then(|| "C:/lib/c1.png".to_owned())
    }
    fn device_photo(&mut self, folder: &str) -> Option<String> {
        Some(format!("C:/mod/{folder}.png"))
    }
    fn edited(&mut self, device_key: &str) -> Option<Value> {
        self.asked.push(device_key.to_owned());
        Some(self.answer.clone())
    }
}

fn edits(answer: Value) -> Edits {
    Edits {
        answer,
        asked: Vec::new(),
    }
}

fn config(key: &str, name: &str, title: &str, made: &str, created: &str) -> Value {
    json!({"key": key, "name": name, "title": title, "description": "", "origin": "user",
           "own": true, "made": made, "created": created, "madeBy": "", "holds": ["setup"],
           "profiles": [], "vjoys": {}, "history": []})
}

fn evo() -> Value {
    let mut imported = config(
        "c2",
        "Two-stage trigger",
        "Two-stage trigger",
        "2026-12-02T10:00:00",
        "2026-12-18T17:20:00",
    );
    imported["origin"] = json!("pack");
    imported["madeBy"] = json!("Alex");
    let mut a1 = config(
        "a1",
        "Autosave: before making \u{201c}Hat layer\u{201d} active",
        "Autosave: before making \u{201c}Hat layer\u{201d} active",
        "2026-12-18T17:40:00",
        "2026-12-18T17:40:00",
    );
    a1["origin"] = json!("autosave");
    a1["own"] = json!(false);
    let mut a2 = config(
        "a2",
        "Autosave: before Copy",
        "Autosave: before Copy",
        "",
        "2026-12-11T20:15:00",
    );
    a2["origin"] = json!("autosave");
    a2["own"] = json!(false);
    json!({"key": "d1", "name": "VKBsim Gladiator EVO R", "state": "not_connected",
           "guid": "{A}", "module": "evo", "active": "c1",
           "setups": [
               config("c1", "Hat layer", "Hat layer", "2026-12-18T17:41:00", "2026-12-18T17:41:00"),
               imported,
               config("c3", "", "2026-12-05", "2026-12-05T19:02:00", "2026-12-05T19:02:00"),
               a1, a2]})
}

fn evo_library(reads: &mut Edits) -> Library {
    let mut lib = Library::new();
    lib.refresh(Some(vec![evo()]), None, reads);
    lib
}

fn row<'a>(lib: &'a Library, key: &str) -> &'a Value {
    lib.rows
        .iter()
        .find(|r| r["key"] == json!(key))
        .unwrap_or_else(|| panic!("no row {key}: {:?}", lib.rows))
}

fn keys(lib: &Library) -> Vec<String> {
    lib.rows.iter().map(|r| st(&r["key"]).to_owned()).collect()
}

/// S72, S74: the count is of the configurations only; a device is closed at first.
/// Old code: "3 saved setups" counted the autosaves and the autosaves were setups in the list.
#[test]
fn a_device_counts_its_configurations_not_its_autosaves() {
    let mut reads = edits(json!({}));
    let lib = evo_library(&mut reads);
    assert_eq!(keys(&lib), ["d1"]);
    let d = row(&lib, "d1");
    assert_eq!(d["countText"], json!("3 configurations"));
    assert_eq!(d["count"], json!(3));
    assert_eq!(d["hasChildren"], json!(true));
    assert_eq!(count_text(0), "No configurations");
    assert_eq!(count_text(1), "1 configuration");
    assert_eq!(count_text(2), "2 configurations");
}

/// S74: open, the device lists its configurations in order, then one folding line.
#[test]
fn an_open_device_shows_its_configurations_then_the_folded_autosaved_line() {
    let mut reads = edits(json!({"setup": "c1", "module": false, "bindings": true}));
    let mut lib = evo_library(&mut reads);
    lib.toggle_open("d1", &mut reads);
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3", "fold:d1"]);
    let hat = row(&lib, "c1");
    assert_eq!(hat["title"], json!("Hat layer"));
    assert_eq!(hat["active"], json!(true));
    assert_eq!(hat["edited"], json!(true));
    assert_eq!(
        hat["sub"],
        json!("Saved 2026-12-18 \u{b7} edited since saved")
    );
    assert_eq!(hat["autosave"], json!(false));
    let imported = row(&lib, "c2");
    assert_eq!(imported["active"], json!(false));
    assert_eq!(imported["edited"], json!(false));
    assert_eq!(
        imported["sub"],
        json!("From Alex \u{b7} created 2026-12-02 \u{b7} imported 2026-12-18")
    );
    let unnamed = row(&lib, "c3");
    assert_eq!(unnamed["title"], json!("2026-12-05"));
    assert_eq!(unnamed["unnamed"], json!(true));
    assert_eq!(unnamed["sub"], json!("Saved \u{b7} no name"));
    let fold = row(&lib, "fold:d1");
    assert_eq!(fold["kind"], json!("fold"));
    assert_eq!(fold["label"], json!("Autosaved Configurations (2)"));
    assert_eq!(fold["date"], json!("2026-12-18"));
    assert_eq!(fold["open"], json!(false));
    assert_eq!(fold["device"], json!("d1"));
}

/// S74: the fold opens with toggleOpen on its key and is remembered while the window is open
/// (a refresh keeps it); a device with no autosaves forgets it.
#[test]
fn the_fold_opens_and_stays_open() {
    let mut reads = edits(json!({}));
    let mut lib = evo_library(&mut reads);
    lib.toggle_open("d1", &mut reads);
    lib.toggle_open("fold:d1", &mut reads);
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3", "fold:d1", "a1", "a2"]);
    let a1 = row(&lib, "a1");
    assert_eq!(a1["autosave"], json!(true));
    assert_eq!(a1["sub"], json!("2026-12-18 17:40"));
    assert_eq!(a1["active"], json!(false));
    lib.refresh(Some(vec![evo()]), None, &mut reads);
    assert_eq!(row(&lib, "fold:d1")["open"], json!(true));
    // No autosaves left: the fold's key is let go.
    let mut dev = evo();
    dev["setups"]
        .as_array_mut()
        .unwrap()
        .retain(|s| s["origin"] != json!("autosave"));
    lib.refresh(Some(vec![dev]), None, &mut reads);
    assert!(!lib.open.contains("fold:d1"));
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3"]);
    lib.refresh(Some(vec![evo()]), None, &mut reads);
    assert_eq!(row(&lib, "fold:d1")["open"], json!(false));
}

/// S74: a search match inside the fold opens the device and its fold; one in a configuration
/// opens the device only. Old code: the autosaves filter, no fold.
#[test]
fn a_search_match_opens_the_fold_of_an_autosaved_configuration() {
    let mut reads = edits(json!({}));
    let mut lib = evo_library(&mut reads);
    lib.set_search("auto", &mut reads);
    assert_eq!(keys(&lib), ["d1", "fold:d1", "a1"]);
    assert_eq!(
        row(&lib, "fold:d1")["label"],
        json!("Autosaved Configurations (1)")
    );
    assert_eq!(row(&lib, "fold:d1")["open"], json!(true));
    lib.set_search("hat", &mut reads);
    assert_eq!(keys(&lib), ["d1", "c1"]);
    lib.set_search("", &mut reads);
    assert_eq!(keys(&lib), ["d1"]);
}

/// Selecting an autosaved configuration opens its device and its fold; the fold's own line is
/// never selected.
#[test]
fn selecting_an_autosaved_configuration_opens_its_fold() {
    let mut reads = edits(json!({}));
    let mut lib = evo_library(&mut reads);
    assert!(lib.select("a2", &mut reads));
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3", "fold:d1", "a1", "a2"]);
    assert_eq!(lib.selected, "a2");
    assert!(!lib.select("fold:d1", &mut reads));
    assert_eq!(lib.selected, "a2");
    // Expand All leaves the folds as they are; Collapse All closes everything.
    lib.set_all_open(false, &mut reads);
    assert_eq!(keys(&lib), ["d1"]);
    lib.set_all_open(true, &mut reads);
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3", "fold:d1"]);
}

/// S82: nothing is asked for a closed device, once for an open one per read of the Library,
/// and not at all for a stick with no active configuration.
#[test]
fn edits_are_asked_of_open_devices_once_per_read() {
    let mut reads = edits(json!({"setup": "c1", "bindings": true}));
    let mut lib = evo_library(&mut reads);
    assert!(reads.asked.is_empty());
    lib.toggle_open("d1", &mut reads);
    lib.toggle_open("fold:d1", &mut reads);
    assert_eq!(reads.asked, ["d1"]);
    // An answer about another configuration is not an edit of this one.
    let mut other = edits(json!({"setup": "c2", "module": true}));
    lib.refresh(Some(vec![evo()]), None, &mut other);
    assert_eq!(row(&lib, "c1")["edited"], json!(false));
    let mut none = evo();
    none["active"] = json!("");
    let mut quiet = edits(json!({"setup": "c1", "module": true}));
    lib.refresh(Some(vec![none]), None, &mut quiet);
    assert!(quiet.asked.is_empty());
    assert_eq!(row(&lib, "c1")["active"], json!(false));
}

/// The status line counts configurations and says "Autosaved" (S74, S72).
#[test]
fn the_status_line_counts_configurations() {
    let mut reads = edits(json!({}));
    let mut lib = evo_library(&mut reads);
    lib.take_size(2_200_000);
    assert_eq!(
        lib.status_text(),
        "1 device \u{b7} 3 configurations     Autosaved: the newest 10 per stick     Library: 2.1 MB"
    );
    assert_eq!(lib.filters_map().as_object().unwrap().len(), 3);
}

/// S78: a device's details: its active configuration (with the edit mark), its picture and
/// its Activity, newest first.
#[test]
fn a_devices_details_carry_the_active_configuration_and_its_activity() {
    let mut reads = edits(json!({"setup": "c1", "module": true}));
    let mut lib = evo_library(&mut reads);
    lib.select("d1", &mut reads);
    let d = lib.details(&mut reads);
    assert_eq!(
        d["active"],
        json!({"key": "c1", "title": "Hat layer", "edited": true})
    );
    assert_eq!(d["countText"], json!("3 configurations"));
    assert_eq!(d["photo"], json!("file:///C:/mod/evo.png"));
    let lines: Vec<(&str, &str)> = arr(&d["activity"])
        .iter()
        .map(|a| (st(&a["text"]), st(&a["at"])))
        .collect();
    assert_eq!(
        lines,
        [
            ("Saved \u{201c}Hat layer\u{201d}", "2026-12-18 17:41"),
            (
                "Imported \u{201c}Two-stage trigger\u{201d} from Alex",
                "2026-12-18 17:20"
            ),
            ("Saved a configuration with no name", "2026-12-05 19:02"),
        ]
    );
    // No active configuration: null.
    let mut none = evo();
    none["active"] = json!("");
    lib.refresh(Some(vec![none]), None, &mut reads);
    assert_eq!(lib.details(&mut reads)["active"], Value::Null);
}

/// S73, S74, S78: a configuration's details: title, marks, Made by, dates, Activity (newest
/// first), picture (its own, else its stick's).
#[test]
fn a_configurations_details_have_title_marks_dates_and_activity() {
    let mut reads = edits(json!({"setup": "c1", "bindings": true}));
    let mut dev = evo();
    dev["setups"][0]["history"] = json!([
        {"at": "2026-12-18T17:20:00", "text": "Description edited"},
        {"at": "2026-12-18T17:41:00", "text": "Saved"}
    ]);
    let mut lib = Library::new();
    lib.refresh(Some(vec![dev]), None, &mut reads);
    lib.select("c1", &mut reads);
    let d = lib.details(&mut reads);
    assert_eq!(d["kind"], json!("setup"));
    assert_eq!(d["title"], json!("Hat layer"));
    assert_eq!(d["unnamed"], json!(false));
    assert_eq!(d["active"], json!(true));
    assert_eq!(d["edited"], json!(true));
    assert_eq!(d["autosave"], json!(false));
    assert_eq!(d["madeText"], json!(""));
    assert_eq!(d["datesText"], json!("Saved 2026-12-18 17:41"));
    assert_eq!(
        d["crumb"],
        json!("VKBsim Gladiator EVO R \u{203a} configuration")
    );
    assert_eq!(d["photo"], json!("file:///C:/lib/c1.png"));
    assert_eq!(d["activity"][0]["text"], json!("Saved"));
    assert_eq!(d["activity"][1]["at"], json!("2026-12-18 17:20"));

    lib.select("c2", &mut reads);
    let d = lib.details(&mut reads);
    assert_eq!(d["madeBy"], json!("Alex"));
    assert_eq!(d["madeText"], json!("Made by Alex"));
    assert_eq!(
        d["datesText"],
        json!("Created 2026-12-02 \u{b7} Imported 2026-12-18")
    );
    assert_eq!(d["active"], json!(false));
    assert_eq!(d["edited"], json!(false));
    // No picture of its own: its stick's.
    assert_eq!(d["photo"], json!("file:///C:/mod/evo.png"));

    lib.select("c3", &mut reads);
    let d = lib.details(&mut reads);
    assert_eq!(d["unnamed"], json!(true));
    assert_eq!(d["title"], json!("2026-12-05"));

    lib.select("a1", &mut reads);
    let d = lib.details(&mut reads);
    assert_eq!(d["autosave"], json!(true));
    assert_eq!(
        d["datesText"],
        json!("Kept by the program 2026-12-18 17:40")
    );
    assert_eq!(
        d["crumb"],
        json!("VKBsim Gladiator EVO R \u{203a} autosaved configuration")
    );
}

/// A kept autosave is the user's own configuration (own): it shows in the list, not the fold.
#[test]
fn a_kept_autosave_is_listed_with_the_configurations() {
    let mut reads = edits(json!({}));
    let mut dev = evo();
    dev["setups"][3]["own"] = json!(true);
    dev["setups"][3]["name"] = json!("Before the hat");
    dev["setups"][3]["title"] = json!("Before the hat");
    let mut lib = Library::new();
    lib.refresh(Some(vec![dev]), None, &mut reads);
    lib.toggle_open("d1", &mut reads);
    assert_eq!(keys(&lib), ["d1", "c1", "c2", "c3", "a1", "fold:d1"]);
    assert_eq!(row(&lib, "d1")["countText"], json!("4 configurations"));
    assert_eq!(
        row(&lib, "fold:d1")["label"],
        json!("Autosaved Configurations (1)")
    );
    assert_eq!(row(&lib, "a1")["autosave"], json!(false));
    assert_eq!(row(&lib, "a1")["sub"], json!("Saved 2026-12-18"));
}

/// `configurationsOf` for the Compare choice, `ownSticks` for Import's "Add it to", `shown`
/// for the step titles.
#[test]
fn the_lookups_for_the_pages() {
    let mut reads = edits(json!({}));
    let mut lib = evo_library(&mut reads);
    let list = lib.configurations_of("d1");
    let got: Vec<(&str, &str, bool, bool)> = arr(&list)
        .iter()
        .map(|c| {
            (
                st(&c["key"]),
                st(&c["title"]),
                c["active"].as_bool().unwrap(),
                c["autosave"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(got.len(), 5);
    assert_eq!(got[0], ("c1", "Hat layer", true, false));
    assert_eq!(got[3].0, "a1");
    assert!(got[3].3 && !got[3].2);
    assert_eq!(lib.configurations_of("nope"), json!([]));
    assert_eq!(lib.shown("c3"), "2026-12-05");
    assert_eq!(lib.shown("zzz"), "a configuration");
    let mut here = evo();
    here["key"] = json!("d2");
    here["name"] = json!("Here stick");
    here["state"] = json!("connected");
    here["guid"] = json!("{B}");
    here["setups"] = json!([]);
    lib.refresh(Some(vec![evo(), here]), None, &mut reads);
    assert_eq!(
        lib.own_sticks(),
        json!([
            {"key": "d2", "guid": "{B}", "label": "Here stick"},
            {"key": "d1", "guid": "{A}", "label": "VKBsim Gladiator EVO R (Not connected)"}
        ])
    );
}

/// A built-in input with nothing saved says how to save one (10 S6, S75).
#[test]
fn the_empty_built_in_line_names_save_configuration() {
    assert!(NOTHING_SAVED.contains("Save Configuration to Library\u{2026}"));
}

/// The edits asked of the owners are kept while only the selection, search, filter or folds
/// change; a new read of the Library asks again.
#[test]
fn edits_are_kept_until_the_library_is_read_again() {
    let mut reads = edits(json!({"setup": "c1", "bindings": true}));
    let mut lib = evo_library(&mut reads);
    lib.toggle_open("d1", &mut reads);
    lib.toggle_open("fold:d1", &mut reads);
    lib.select("c2", &mut reads);
    lib.set_search("hat", &mut reads);
    lib.set_search("", &mut reads);
    lib.set_filter("connected", false, &mut reads);
    lib.set_filter("connected", true, &mut reads);
    lib.pick("c3", "toggle", &mut reads);
    lib.details(&mut reads);
    assert_eq!(reads.asked, ["d1"]);
    lib.refresh(Some(vec![evo()]), None, &mut reads);
    assert_eq!(reads.asked, ["d1", "d1"]);
}
