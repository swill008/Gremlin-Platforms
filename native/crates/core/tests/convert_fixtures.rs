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
//! - `.xml`: an old profile is converted.
//! - `.gmap` and `.zip`: an old pack is converted (`convert_pack`).
//! - `.json`: every string that is an old profile (a recovery copy's `xml`, a golden's text), every
//!   `{input, actions}` History snapshot and every `{modes, actions}` pack wires object inside is
//!   converted; the file keeps its indent. A string that is a lone old block is left and listed.
//! - Anything else (the `.md` and `.txt` files with old XML) is listed for FIXTURES to do by hand.
//!
//! Every conversion is checked with the converter's own `same_meaning` before it is kept (a pack
//! and a wires object by their input and box blocks, a History snapshot as its input and boxes): a
//! refused one stays old and is listed. `CONVERT_FIXTURES_DRY` set makes a dry run
//! that writes nothing, and `CONVERT_FIXTURES_ROOT` names another tree to read (a copy of the old
//! test data), so the conversion can be checked again after it was done.
//!
//! The report, also written to `<target>/tmp/convert_fixtures_report.txt`, lists what was
//! converted, what failed and why, and every file still holding old-layout text: old XML, or in a
//! JSON file an old-layout key (`root_action`, `action-configuration`, an old list tag) or a text
//! naming `root_action` / `RootAction` (an expected output), each with where it was found. Ids are made
//! by the converter's own id functions: a connection's, a copy's and a start's that can't keep its
//! root's from the link itself (the lead's D-1 b), so an input fixture and its expected file,
//! converted apart, give the same link the same id; a box nothing reaches that can't keep its own
//! from a seed (`ids_from`). The seeds are not always the program's: an `.xml` file is seeded with
//! its text after the byte order mark (Convert seeds with the whole file's bytes), and a wires
//! object with its compact JSON; a History snapshot is read by History's own
//! `snapshot_in_new_layout`, so it gets History's ids. A second run on the same tree gives the same
//! files.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io::Write;
use std::path::{Path, PathBuf};

mod common;
use common::install_registry;

use gremlin_core::converter::{
    convert_pack, convert_profile_text, convert_wires, ids_from, is_old_layout_pack,
    is_old_layout_profile, same_meaning,
};
use gremlin_core::device_zip::WIRES_ENTRY;
use gremlin_core::history_profile::old_entry::snapshot_in_new_layout;
use gremlin_core::profile_model::InputSnapshot;
use gremlin_core::profile_xml::CURRENT_VERSION;
use gremlin_core::stores::PackMembers;
use serde_json::Value;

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

/// The tree the tool reads: the repository, or `CONVERT_FIXTURES_ROOT`.
fn repo() -> PathBuf {
    std::env::var_os("CONVERT_FIXTURES_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."),
        PathBuf::from,
    )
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

#[derive(Default)]
struct Run {
    /// Writes nothing (`CONVERT_FIXTURES_DRY`).
    dry: bool,
    converted: Vec<String>,
    failed: Vec<String>,
    still_old: Vec<String>,
}

impl Run {
    fn write(&self, path: &Path, bytes: &[u8]) {
        if !self.dry {
            std::fs::write(path, bytes).expect("written");
        }
    }
}

/// One document of input blocks and box blocks, for `same_meaning` (`version` for the new one).
fn document(version: Option<u32>, inputs: &[String], boxes: &[String]) -> String {
    let version = version.map_or_else(String::new, |v| format!(" version=\"{v}\""));
    format!(
        "<profile{version}><inputs>{}</inputs><library>{}</library></profile>",
        inputs.concat(),
        boxes.concat()
    )
}

/// A wires object's input blocks (every mode's) and box blocks, as the converter's check reads them.
fn wires_blocks(wires: &Value) -> (Vec<String>, Vec<String>) {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let inputs = wires["modes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|m| m["inputs"].as_array().into_iter().flatten())
        .map(text)
        .collect();
    let boxes = wires["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    (inputs, boxes)
}

/// `same_meaning` of a wires object before and after its conversion.
fn same_wires_meaning(old: &Value, new: &Value) -> Result<(), String> {
    let (old_inputs, old_boxes) = wires_blocks(old);
    let (new_inputs, new_boxes) = wires_blocks(new);
    same_meaning(
        &document(None, &old_inputs, &old_boxes),
        &document(Some(CURRENT_VERSION), &new_inputs, &new_boxes),
    )
}

/// A pack's wires (none: nothing to compare).
fn pack_wires(bytes: &[u8]) -> Result<Value, String> {
    let pack = PackMembers::read(bytes).map_err(|e| e.to_string())?;
    pack.members
        .iter()
        .find(|(name, _)| name == WIRES_ENTRY)
        .map_or(Ok(Value::Null), |(_, member)| {
            serde_json::from_slice(member).map_err(|e| e.to_string())
        })
}

/// `same_meaning` of a pack before and after its conversion, by its wires.
fn same_pack_meaning(old: &[u8], new: &[u8]) -> Result<(), String> {
    same_wires_meaning(&pack_wires(old)?, &pack_wires(new)?)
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
            let converted = convert_profile_text(text, &mut ids_from(text));
            match converted.map_err(|e| e.to_string()).and_then(|done| {
                same_meaning(text, &done.text)?;
                Ok(done)
            }) {
                Ok(done) => {
                    *text = done.text;
                    changed = true;
                }
                Err(e) => failed.push(e),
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
                    // History's own reading of an old entry, so both give the same ids.
                    let old = InputSnapshot { input, actions };
                    let checked = snapshot_in_new_layout(&old).and_then(|new| {
                        same_meaning(
                            &document(None, std::slice::from_ref(&old.input), &old.actions),
                            &document(
                                Some(CURRENT_VERSION),
                                std::slice::from_ref(&new.input),
                                &new.actions,
                            ),
                        )?;
                        Ok(new)
                    });
                    match checked {
                        Ok(new) => {
                            map.insert("input".into(), Value::String(new.input));
                            let new: Vec<Value> =
                                new.actions.into_iter().map(Value::String).collect();
                            map.insert("actions".into(), Value::Array(new));
                            return true;
                        }
                        Err(e) => failed.push(e),
                    }
                }
            }
            if map.contains_key("modes") && actions.is_some() {
                let wires = Value::Object(map.clone());
                let text = wires.to_string();
                if OLD_MARKS.iter().any(|m| text.contains(m)) {
                    match convert_wires(&wires, &mut ids_from(&text)) {
                        Ok((Value::Object(new), _)) => {
                            match same_wires_meaning(&wires, &Value::Object(new.clone())) {
                                Ok(()) => {
                                    *map = new;
                                    return true;
                                }
                                Err(why) => failed.push(why),
                            }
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
    // What the file holds after this run (a dry run writes nothing, but is checked the same way).
    let mut kept: Option<Vec<u8>> = None;
    match extension.as_str() {
        "gmap" | "zip" => {
            if !is_old_layout_pack(&bytes) {
                return;
            }
            let converted = convert_pack(&bytes, &mut ids_from(&String::from_utf8_lossy(&bytes)))
                .map_err(|e| e.to_string())
                .and_then(|(new, _)| {
                    same_pack_meaning(&bytes, &new)?;
                    Ok(new)
                });
            match converted {
                Ok(new) => {
                    run.write(path, &new);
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
                            let new = format!("{bom}{}", done.text).into_bytes();
                            run.write(path, &new);
                            kept = Some(new);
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
                        let new = format!("{bom}{out}").into_bytes();
                        run.write(path, &new);
                        kept = Some(new);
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
    let after = kept.unwrap_or(bytes);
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
    let mut run = Run {
        dry: std::env::var_os("CONVERT_FIXTURES_DRY").is_some(),
        ..Run::default()
    };
    for path in &files {
        convert_file(path, &mut run);
    }
    let mut report = format!(
        "{}Converted {} files; {} failed; {} still hold old-layout text.\n",
        if run.dry {
            "Dry run, nothing written. "
        } else {
            ""
        },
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

/// Box job 51: the tool reads every crate's test data folders (`core/tests/testdata` and
/// `actions/tests/testdata` hold test data), and reports old shapes in a JSON file's keys and
/// expected texts, not only its XML.
#[test]
fn the_tool_reads_every_test_data_folder_and_reports_old_json_keys() {
    let folders = folders();
    let has = |rel: &str| folders.iter().any(|f| f.ends_with(rel));
    assert!(has("native/crates/core/tests/testdata"));
    assert!(has("native/crates/actions/tests/testdata"));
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
