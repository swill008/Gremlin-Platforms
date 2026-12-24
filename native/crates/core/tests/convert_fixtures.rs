// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): the tool the lead runs once, at checkpoint B, to convert the test data to the
//! new layout with the converter itself (16 S290, BF-G30; contract section 6):
//!
//! ```text
//! cargo test -p gremlin_core --test convert_fixtures -- --ignored --nocapture
//! ```
//!
//! It converts in place every old-layout file in the named test folders:
//! `native/crates/*/src/**/testdata/`, `native/crates/*/testdata/`,
//! `native/crates/*/tests/**/testdata/`, `test/behaviour/profiles/`, `test/golden_files/` and
//! `test/unit/xml/` (box job 51: the wider crate folders hold old files too). The old-shape copies under
//! `native/crates/core/src/converter/testdata/` are left as they are (16 RB5).
//!
//! - `.xml`: an old profile is converted and checked (`same_meaning`).
//! - `.gmap` and `.zip`: an old pack is converted (`convert_pack`).
//! - `.json`: every string that is an old profile (a recovery copy's `xml`, a golden's text), every
//!   `{input, actions}` History snapshot and every `{modes, actions}` pack wires object inside is
//!   converted; the file keeps its indent. A string that is a lone old block is left and listed.
//! - Anything else (the `.md` and `.txt` files with old XML) is listed for FIXTURES to do by hand.
//!
//! The report, also written to `<target>/tmp/convert_fixtures_report.txt`, lists what was
//! converted, what failed and why, and every file still holding old-layout text: old XML, or in a
//! JSON file an old-layout key (`root_action`, `action-configuration`, an old list tag) or a text
//! naming `root_action` / `RootAction` (an expected output), each with where it was found. Ids come
//! from the converter's own rule, `ids_from` the unit's old text (box review E-16; job 56): the same
//! seed the program uses (a profile's text, a pack's bytes, a History entry's input and box texts),
//! so the same old text gets the same ids wherever it appears and a second run gives the same files.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io::Write;
use std::path::{Path, PathBuf};

use gremlin_core::action_registry::{self, ActionDeclaration, Heading, Points};
use gremlin_core::converter::{
    convert_pack, convert_profile_text, convert_snapshot, convert_wires, ids_from,
    is_old_layout_pack, is_old_layout_profile, same_meaning,
};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::InputSnapshot;
use gremlin_core::profile_xml::Element;
use serde_json::Value;

const GOLDEN: &str = include_str!("../../../../test/golden_files/action_registry.json");
const KEPT_OLD: &str = "native/crates/core/src/converter/testdata";
/// Text that only the old layout holds.
const OLD_MARKS: [&str; 3] = ["<action-configuration", "<root-action", "<action-id"];
/// JSON keys of the old layout, compared with `-` and `_` left out and in lower case: the root
/// action and its binding entry, and the old list tags (contract 3.13; box job 51).
const OLD_KEYS: [&str; 16] = [
    "rootaction",
    "rootactions",
    "actionconfiguration",
    "actionconfigurations",
    "positiveactions",
    "negativeactions",
    "trueactions",
    "falseactions",
    "singleactions",
    "doubleactions",
    "output1actions",
    "output2actions",
    "loweractions",
    "upperactions",
    "shortactions",
    "longactions",
];
/// The code names of the old root in a JSON text (an expected output that names it).
const OLD_NAMES: [&str; 2] = ["root_action", "RootAction"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

// ---- the registry, from the golden table (no actions crate here) -----------------------------

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn property_int(settings: &Element, name: &str) -> Option<i64> {
    settings
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
        .and_then(|v| v.trim().parse().ok())
}

fn steps(settings: &Element) -> Vec<String> {
    let n = property_int(settings, "steps").unwrap_or(1).max(1);
    (1..=n).map(|n| n.to_string()).collect()
}

fn directions(settings: &Element) -> Vec<String> {
    let names: &[&str] = if property_int(settings, "button-count") == Some(8) {
        &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ]
    } else {
        &["North", "East", "South", "West", "Center"]
    };
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// The golden table as declarations: the converter's split rule reads `keeps_memory` and its
/// writer the points' order.
fn install_registry() {
    let rows: Vec<Value> = serde_json::from_str(GOLDEN).expect("the golden registry");
    let declarations = rows
        .iter()
        .map(|row| {
            let text = |key: &str| leak(row[key].as_str().unwrap_or(""));
            let flag = |key: &str| row[key].as_bool().unwrap_or(false);
            let inputs: Vec<InputType> = row["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| InputType::from_name(v.as_str()?).ok())
                .collect();
            let points = match &row["points"] {
                Value::Object(set) => {
                    let set = leak(set["set"].as_str().unwrap_or(""));
                    let names: fn(&Element) -> Vec<String> =
                        if set == "steps" { steps } else { directions };
                    Points::FromSettings { set, names }
                }
                Value::Array(names) if names.is_empty() => Points::None,
                Value::Array(names) if names.len() == 1 && names[0] == "out" => Points::Out,
                Value::Array(names) => {
                    let names: Vec<&'static str> = names
                        .iter()
                        .map(|n| leak(n.as_str().unwrap_or("")))
                        .collect();
                    Points::Named(Box::leak(names.into_boxed_slice()))
                }
                _ => Points::None,
            };
            ActionDeclaration {
                tag: text("tag"),
                name: text("name"),
                heading: match row["heading"].as_str().unwrap_or("") {
                    "map_to" => Heading::MapTo,
                    "axis_and_hat" => Heading::AxisAndHat,
                    "logic_and_timing" => Heading::LogicAndTiming,
                    _ => Heading::Other,
                },
                inputs: Box::leak(inputs.into_boxed_slice()),
                points,
                point_type: row["point_type"]
                    .as_str()
                    .and_then(|n| InputType::from_name(n).ok()),
                changes_value: flag("changes_value"),
                runs_while_paused: flag("runs_while_paused"),
                keeps_memory: flag("keeps_memory"),
                has_feedback_state: flag("has_feedback_state"),
                is_timing_box: flag("is_timing_box"),
                what_it_does: text("what_it_does"),
                form: text("form"),
                icon: text("icon"),
            }
        })
        .collect();
    action_registry::install(declarations);
}

// ---- the files -------------------------------------------------------------------------------

fn folders() -> Vec<PathBuf> {
    let root = repo();
    let mut out = vec![
        root.join("test/behaviour/profiles"),
        root.join("test/golden_files"),
        root.join("test/unit/xml"),
    ];
    for entry in std::fs::read_dir(root.join("native/crates")).expect("the crates") {
        let crate_dir = entry.expect("a crate").path();
        out.push(crate_dir.join("testdata"));
        let mut pending = vec![crate_dir.join("src"), crate_dir.join("tests")];
        while let Some(dir) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if path.file_name().is_some_and(|n| n == "testdata") {
                    out.push(path);
                } else {
                    pending.push(path);
                }
            }
        }
    }
    out
}

fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out
}

fn shown(path: &Path) -> String {
    let root = repo().canonicalize().unwrap_or_else(|_| repo());
    let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    full.strip_prefix(&root)
        .unwrap_or(&full)
        .to_string_lossy()
        .replace('\\', "/")
}

/// One counter for every id made, so the same tree gives the same files.
#[derive(Default)]
struct Run {
    converted: Vec<String>,
    failed: Vec<String>,
    still_old: Vec<String>,
}

fn split_bom(text: &str) -> (&str, &str) {
    match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    }
}

/// Converts every old profile, History snapshot and pack wires object inside a JSON value.
fn convert_json(value: &mut Value, failed: &mut Vec<String>) -> bool {
    let mut changed = false;
    match value {
        Value::String(text) if is_old_layout_profile(text) => {
            match convert_profile_text(text, &mut ids_from(text)) {
                Ok(done) => {
                    *text = done.text;
                    changed = true;
                }
                Err(e) => failed.push(e.to_string()),
            }
        }
        Value::Object(map) => {
            let snapshot = map.get("input").and_then(Value::as_str).map(str::to_owned);
            let actions: Option<Vec<String>> = map.get("actions").and_then(|a| {
                a.as_array()?
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect()
            });
            if let (Some(input), Some(actions)) = (snapshot, actions.clone()) {
                if OLD_MARKS.iter().any(|m| input.contains(m)) {
                    // The History entry's seed, as history_profile/old_entry.rs makes it.
                    let seed = format!("{input}\n{}", actions.join("\n"));
                    let old = InputSnapshot { input, actions };
                    match convert_snapshot(&old, &mut ids_from(&seed)) {
                        Ok(new) => {
                            map.insert("input".into(), Value::String(new.input));
                            let new: Vec<Value> =
                                new.actions.into_iter().map(Value::String).collect();
                            map.insert("actions".into(), Value::Array(new));
                            return true;
                        }
                        Err(e) => failed.push(e.to_string()),
                    }
                }
            }
            if map.contains_key("modes") && actions.is_some() {
                let wires = Value::Object(map.clone());
                let text = wires.to_string();
                if OLD_MARKS.iter().any(|m| text.contains(m)) {
                    match convert_wires(&wires, &mut ids_from(&text)) {
                        Ok((Value::Object(new), _)) => {
                            *map = new;
                            return true;
                        }
                        Ok(_) => {}
                        Err(e) => failed.push(e.to_string()),
                    }
                }
            }
            for item in map.values_mut() {
                changed |= convert_json(item, failed);
            }
        }
        Value::Array(items) => {
            for item in items {
                changed |= convert_json(item, failed);
            }
        }
        _ => {}
    }
    changed
}

/// Where a JSON value holds the old layout outside its XML (box job 51): a key of the old
/// layout, or a text that names the old root (an expected output), each with its place.
fn old_json_shapes(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, item) in map {
                let flat: String = key
                    .chars()
                    .filter(|c| *c != '-' && *c != '_')
                    .collect::<String>()
                    .to_lowercase();
                let chain = flat
                    .strip_prefix("chain")
                    .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
                let place = format!("{at}/{key}");
                if chain || OLD_KEYS.contains(&flat.as_str()) {
                    out.push(format!("old-layout key {place}"));
                }
                old_json_shapes(item, &place, out);
            }
        }
        Value::Array(items) => {
            for (n, item) in items.iter().enumerate() {
                old_json_shapes(item, &format!("{at}/{n}"), out);
            }
        }
        Value::String(text) if OLD_NAMES.iter().any(|n| text.contains(n)) => {
            out.push(format!("text naming the old root at {at}"));
        }
        _ => {}
    }
}

/// The indent of a JSON file's text (0: one line).
fn indent_of(text: &str) -> usize {
    text.lines()
        .nth(1)
        .map_or(0, |line| line.len() - line.trim_start().len())
}

fn convert_file(path: &Path, run: &mut Run) {
    let name = shown(path);
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    match extension.as_str() {
        "gmap" | "zip" => {
            if !is_old_layout_pack(&bytes) {
                return;
            }
            match convert_pack(&bytes, &mut ids_from(&String::from_utf8_lossy(&bytes))) {
                Ok((new, _)) => {
                    std::fs::write(path, new).expect("written");
                    run.converted.push(name);
                }
                Err(e) => run.failed.push(format!("{name}: {e}")),
            }
            return;
        }
        "xml" => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let (bom, body) = split_bom(&text);
            if is_old_layout_profile(body) {
                match convert_profile_text(body, &mut ids_from(body)) {
                    Ok(done) => match same_meaning(body, &done.text) {
                        Ok(()) => {
                            std::fs::write(path, format!("{bom}{}", done.text)).expect("written");
                            run.converted.push(name.clone());
                        }
                        Err(why) => run.failed.push(format!("{name}: {why}")),
                    },
                    Err(e) => run.failed.push(format!("{name}: {e}")),
                }
            }
        }
        "json" => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let (bom, body) = split_bom(&text);
            if OLD_MARKS.iter().any(|m| body.contains(m)) || body.contains("version=\\\"1") {
                if let Ok(mut value) = serde_json::from_str::<Value>(body) {
                    let mut failed = Vec::new();
                    if convert_json(&mut value, &mut failed) {
                        let indent = indent_of(body);
                        let mut out = if indent == 0 {
                            value.to_string()
                        } else {
                            gremlin_core::device_zip::dumps_indent(&value, indent)
                        };
                        if body.ends_with('\n') {
                            out.push('\n');
                        }
                        std::fs::write(path, format!("{bom}{out}")).expect("written");
                        run.converted.push(name.clone());
                    }
                    for why in failed {
                        run.failed.push(format!("{name}: {why}"));
                    }
                }
            }
        }
        _ => {}
    }
    let after = std::fs::read(path).unwrap_or_default();
    let after = String::from_utf8_lossy(&after);
    let mut why = Vec::new();
    if OLD_MARKS.iter().any(|m| after.contains(m)) {
        why.push("old-layout XML".to_owned());
    }
    if extension == "json" {
        if let Ok(value) = serde_json::from_str::<Value>(split_bom(&after).1) {
            old_json_shapes(&value, "", &mut why);
        }
    }
    if !why.is_empty() {
        let more = why.len().saturating_sub(5);
        why.truncate(5);
        if more > 0 {
            why.push(format!("and {more} more"));
        }
        run.still_old.push(format!("{name}: {}", why.join("; ")));
    }
}

#[test]
#[ignore = "a tool: the lead runs it once at checkpoint B to convert the test data"]
fn convert_the_test_data() {
    install_registry();
    let kept = repo()
        .join(KEPT_OLD)
        .canonicalize()
        .expect("the kept old fixtures");
    let mut files: Vec<PathBuf> = folders()
        .iter()
        .flat_map(|f| files_under(f))
        .filter(|p| {
            p.canonicalize()
                .map(|full| !full.starts_with(&kept))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    files.dedup();
    let mut run = Run::default();
    for path in &files {
        convert_file(path, &mut run);
    }
    let mut report = format!(
        "Converted {} files; {} failed; {} still hold old-layout text.\n",
        run.converted.len(),
        run.failed.len(),
        run.still_old.len()
    );
    for (title, lines) in [
        ("Converted", &run.converted),
        ("Failed", &run.failed),
        ("Still old (by hand)", &run.still_old),
    ] {
        report.push_str(&format!("\n{title}:\n"));
        for line in lines {
            report.push_str(&format!("  {line}\n"));
        }
    }
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("convert_fixtures_report.txt");
    std::fs::write(&out, &report).expect("the report");
    let mut stdout = std::io::stdout();
    stdout.write_all(report.as_bytes()).expect("printed");
    writeln!(stdout, "Report: {}", out.display()).expect("printed");
}

/// Box job 51: the tool reads every crate's test data folders (`core/tests/testdata` holds an old
/// profile), and reports old shapes in a JSON file's keys and expected texts, not only its XML.
#[test]
fn the_tool_reads_every_test_data_folder_and_reports_old_json_keys() {
    let folders = folders();
    let has = |rel: &str| folders.iter().any(|f| f.ends_with(rel));
    assert!(has("native/crates/core/tests/testdata"));
    assert!(has("native/crates/actions/testdata"));
    assert!(
        has("native/crates/core/src/converter/testdata"),
        "left out by name later"
    );
    let value = serde_json::json!({
        "rows": [{"root_action": {"chain-0": []}, "error": "the binding has no root_action"}],
        "action_id": "w-1",
        "actions": ["<binding id=\"a\"/>"],
    });
    let mut why = Vec::new();
    old_json_shapes(&value, "", &mut why);
    why.sort();
    assert_eq!(
        why,
        [
            "old-layout key /rows/0/root_action",
            "old-layout key /rows/0/root_action/chain-0",
            "text naming the old root at /rows/0/error",
        ]
    );
}

/// Job 56 (one id source, E-16): the same old profile text converts to the same text wherever it
/// appears, with the ids the program's own conversion gives it, so a fixture made from one old file
/// in two places (a pack's wires and its profile) agrees with itself.
#[test]
fn the_same_old_text_gets_the_same_ids_wherever_it_appears() {
    install_registry();
    let old = "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs><input>\
        <device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><action-configuration>\
        <root-action>r1</root-action><behavior>button</behavior></action-configuration></input>\
        </inputs><library><action id=\"r1\" type=\"root\"><actions><action-id>d1</action-id>\
        <action-id>d2</action-id></actions></action><action id=\"d1\" type=\"description\"/>\
        <action id=\"d2\" type=\"description\"/></library><modes><mode>Default</mode></modes>\
        </profile>";
    let mut value = serde_json::json!({ "first": old, "again": [old] });
    let mut failed = Vec::new();
    assert!(convert_json(&mut value, &mut failed), "{failed:?}");
    let first = value["first"].as_str().unwrap();
    assert_eq!(Some(first), value["again"][0].as_str());
    let program = convert_profile_text(old, &mut ids_from(old)).unwrap().text;
    assert_eq!(first, program, "the program's own ids for this text");
}
