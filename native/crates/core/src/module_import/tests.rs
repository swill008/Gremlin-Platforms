// SPDX-License-Identifier: GPL-3.0-only

//! `module_import` against `gremlin/modules/store.py`'s rules (read from the old program source
//! line by line: the texts, the order of the steps and what each step leaves). Each test fails
//! on the old code, which had no `module_import` (the store's import and undo half answered
//! null in the program).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::cell::RefCell;
use std::fs;
use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::clock::VirtualClock;
use crate::module_store::{ModuleStore, NoHooks, NoModuleHistory};

/// A modules folder on disk with a fixed archive stamp.
struct Fake {
    root: PathBuf,
    limits: Option<Limits>,
    kind: String,
    traces: RefCell<Vec<String>>,
}

impl Fake {
    fn new(tag: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("gremlin-import-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self {
            root,
            limits: Some(limits(&[1, 2], &[1], &[1])),
            kind: String::new(),
            traces: RefCell::new(Vec::new()),
        }
    }

    fn put(&self, folder: &str, doc: &Value) -> PathBuf {
        let dir = self.root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(MODULE_FILE);
        fs::write(&path, doc.to_string()).unwrap();
        path
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn limits(buttons: &[i64], axes: &[i64], hats: &[i64]) -> Limits {
    Limits {
        buttons: buttons.iter().copied().collect(),
        axes: axes.iter().copied().collect(),
        hats: hats.iter().copied().collect(),
    }
}

impl ImportEnv for Fake {
    fn module_files(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = fs::read_dir(&self.root)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path().join(MODULE_FILE))
            .filter(|p| p.is_file())
            .collect();
        found.sort();
        found
    }
    fn device_dir(&self, name: &str, _guid: &str) -> PathBuf {
        self.root.join(name)
    }
    fn module_file(&self, name: &str, guid: &str) -> PathBuf {
        self.device_dir(name, guid).join(MODULE_FILE)
    }
    fn named_dir(&self, name: &str) -> Option<PathBuf> {
        fs::read_dir(&self.root)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| name_of(p).to_lowercase() == name.to_lowercase())
    }
    fn ensure_device_dir(&self, name: &str, guid: &str) -> io::Result<PathBuf> {
        let dir = self.device_dir(name, guid);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    fn read_doc(&self, path: &Path) -> Option<Doc> {
        match serde_json::from_slice::<Value>(&fs::read(path).ok()?).ok()? {
            Value::Object(doc) => Some(doc),
            _ => None,
        }
    }
    fn replace(&self, path: &Path, data: &[u8], who: &str, _force: bool) -> io::Result<()> {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)?;
        self.trace("SAVE", who, "replace", path, "ok");
        Ok(())
    }
    fn delete_path(&self, path: &Path, _who: &str) -> io::Result<()> {
        fs::remove_file(path)
    }
    fn copy_pictures(
        &self,
        _src_dir: &Path,
        _refs: &[String],
        _dest_dir: &Path,
    ) -> io::Result<BTreeMap<String, String>> {
        Ok(BTreeMap::new())
    }
    fn named_refs(&self, _doc: &Value) -> BTreeSet<String> {
        BTreeSet::new()
    }
    fn connected_limits(&self, _guid: &str) -> Option<Limits> {
        self.limits.clone()
    }
    fn device_kind(&self, _guid: &str, _name: &str) -> String {
        self.kind.clone()
    }
    fn archive_stamp(&self) -> String {
        "2026-13-DEC_07_00_00".to_owned()
    }
    fn bad_stamp(&self) -> String {
        "20261213-070000".to_owned()
    }
    fn move_aside_path(&self, path: &Path, stamp: &str) -> io::Result<PathBuf> {
        let copy = path.with_file_name(format!("{}.bad-{stamp}", name_of(path)));
        fs::rename(path, &copy)?;
        Ok(copy)
    }
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.traces.borrow_mut().push(format!(
            "{action}|{who}|{function}|{}|{result}",
            name_of(path)
        ));
    }
}

fn stick_file() -> Value {
    json!({
        "kind": "control.hardware",
        "device": "Other Stick",
        "claim": {
            "buttons": [1, 2, 3],
            "axes": [1, 2],
            "hats": [],
            "keys": [],
            "friendly": {"button:1": "Fire", "button:3": "Gone", "axis:2": "Gone too"}
        },
        "calibration": {"1": {"min": 1}, "2": {"min": 2}},
        "view": {"meters": [0, 1, 2]},
        "nodes": [
            {"kind": "button", "hwId": 1},
            {"kind": "button", "hwId": 3},
            {"kind": "label", "text": "kept"},
            {"kind": "button", "hwId": 2, "plane": "background"}
        ]
    })
}

fn nodes_of(doc: &Value) -> Vec<Value> {
    doc["nodes"].as_array().unwrap().clone()
}

/// The old program's `import_choices` leaves a device's own folder out.
#[test]
fn the_choices_are_every_other_devices_folder() {
    let env = Fake::new("choices");
    env.put("Stick A", &stick_file());
    env.put("Stick B", &stick_file());
    assert_eq!(import_choices(&env, "", ""), ["Stick A", "Stick B"]);
    assert_eq!(import_choices(&env, "Stick A", ""), ["Stick B"]);
    // Case is ignored in a path on Windows.
    assert_eq!(import_choices(&env, "stick a", ""), ["Stick B"]);
}

/// `resolve_import_source`: a folder's name, an absolute path, a `file:` URL; never a
/// reserved folder or something that is not a file.
#[test]
fn a_source_is_a_folders_name_or_a_file() {
    let env = Fake::new("resolve");
    let file = env.put("Stick A", &stick_file());
    env.put("Cache", &stick_file());
    assert_eq!(resolve_import_source(&env, " stick a "), Some(file.clone()));
    assert_eq!(resolve_import_source(&env, ""), None);
    assert_eq!(resolve_import_source(&env, "Nope"), None);
    assert_eq!(resolve_import_source(&env, "cache"), None);
    assert_eq!(
        resolve_import_source(&env, &file.to_string_lossy()),
        Some(file.clone())
    );
    let url = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
    assert_eq!(resolve_import_source(&env, &url), Some(file));
    assert_eq!(
        resolve_import_source(&env, "file:///no/such/file.json"),
        None
    );
}

/// `filter_nodes`: the controls the device has stay; a chip of a group stays by its own kind;
/// a group with no member left goes; a node of no control stays.
#[test]
fn nodes_keep_only_the_controls_the_device_has() {
    let nodes = vec![
        json!({"kind": "button", "hwId": 1}),
        json!({"kind": "button", "hwId": 9}),
        json!({"kind": "axis", "hwId": 1}),
        json!({"kind": "hat", "hwId": 2}),
        json!({"kind": "key", "hwId": 5}),
        json!({"kind": "label"}),
        json!({"kind": "mystery", "hwId": 3}),
        json!({"kind": "axis_stack", "members": [{"hwId": 1}, {"hwId": 7}, {"kind": "btn", "hwId": 1}]}),
        json!({"kind": "stack", "members": [{"hwId": 8}]}),
        json!("not a node"),
    ];
    let set = |v: &[i64]| v.iter().copied().collect::<BTreeSet<i64>>();
    let kept = filter_nodes(&nodes, &set(&[1]), &set(&[1]), &set(&[]), &set(&[5]));
    assert_eq!(
        kept,
        vec![
            json!({"kind": "button", "hwId": 1}),
            json!({"kind": "axis", "hwId": 1}),
            json!({"kind": "key", "hwId": 5}),
            json!({"kind": "label"}),
            json!({"kind": "axis_stack", "members": [{"hwId": 1}, {"kind": "btn", "hwId": 1}]}),
        ]
    );
}

/// `prepare_imported_doc`: its own name and id, only its controls, its own background, the
/// file's foreground, and the words for what was left out.
#[test]
fn a_prepared_file_has_this_devices_name_and_only_its_controls() {
    let doc = stick_file();
    let (payload, left) = prepare_imported_doc(
        doc.as_object().unwrap(),
        "My Stick",
        "GUID-1",
        "source",
        &limits(&[1, 2], &[1], &[1]),
        false,
        &[json!({"kind": "image", "plane": "background", "src": "mine.png"})],
    );
    let payload = Value::Object(payload);
    assert_eq!(payload["device"], "My Stick");
    assert_eq!(payload["boundName"], "My Stick");
    assert_eq!(payload["boundGuidLocal"], "GUID-1");
    assert_eq!(payload["direction"], "source");
    assert_eq!(payload["claim"]["buttons"], json!([1, 2]));
    assert_eq!(payload["claim"]["axes"], json!([1]));
    assert_eq!(payload["claim"]["friendly"], json!({"button:1": "Fire"}));
    assert_eq!(payload["calibration"], json!({"1": {"min": 1}}));
    assert_eq!(payload["view"]["meters"], json!([0, 1]));
    assert_eq!(
        nodes_of(&payload),
        vec![
            json!({"kind": "image", "plane": "background", "src": "mine.png"}),
            json!({"kind": "button", "hwId": 1}),
            json!({"kind": "label", "text": "kept"}),
        ]
    );
    assert_eq!(
        left,
        " Button 3 and Gone too weren't copied. This device doesn't have them."
    );
    let (_, one) = prepare_imported_doc(
        doc.as_object().unwrap(),
        "My Stick",
        "",
        "dest",
        &limits(&[1, 2, 3], &[1, 2], &[]),
        false,
        &[],
    );
    assert_eq!(one, "");
}

/// A file with no device id drops the old binding; a key is kept only for a keyboard.
#[test]
fn no_id_drops_the_binding_and_keys_need_a_keyboard() {
    let doc = json!({"kind": "control.hardware", "boundName": "x", "boundGuidLocal": "y",
                     "claim": {"keys": [30, 31]}});
    let (without, left) = prepare_imported_doc(
        doc.as_object().unwrap(),
        "K",
        "",
        "source",
        &Limits::default(),
        false,
        &[],
    );
    assert!(!without.contains_key("boundName") && !without.contains_key("boundGuidLocal"));
    assert_eq!(without["claim"]["keys"], json!([]));
    assert_eq!(
        left,
        " Key 30 and Key 31 weren't copied. This device doesn't have them."
    );
    let (with, left) = prepare_imported_doc(
        doc.as_object().unwrap(),
        "K",
        "",
        "source",
        &Limits::default(),
        true,
        &[],
    );
    assert_eq!(with["claim"]["keys"], json!([30, 31]));
    assert_eq!(left, "");
}

/// The first import writes the file, says what was copied and keeps Undo; undo removes it.
#[test]
fn an_import_into_a_new_device_is_written_and_undone() {
    let env = Fake::new("first");
    env.put("Other Stick", &stick_file());
    let imports = ModuleImport::new();
    let said = imports.import_file(
        &env,
        "My Stick",
        "G",
        "Other Stick",
        "source",
        "Configure Module",
    );
    assert_eq!(
        said,
        "Imported into My Stick.\n\
         Copied 2 buttons, and 1 axis.\n\
         1 name was copied.\n\
         Button 3 and Gone too weren't copied. This device doesn't have them.\n\
         No background was copied from the chosen file.\n\
         Your profile's actions weren't changed.\n\
         The chosen file was left where it was."
    );
    let written: Value =
        serde_json::from_slice(&fs::read(env.module_file("My Stick", "G")).unwrap()).unwrap();
    assert_eq!(written["device"], "My Stick");
    assert!(imports.can_undo("My Stick", "G", "Configure Module"));
    assert!(imports.can_undo("", "", "Configure Module"));
    assert!(!imports.can_undo("Another", "", "Configure Module"));
    assert_eq!(
        imports.undo(&env, "My Stick", "G", "Configure Module"),
        "Undone. The new module file was removed."
    );
    assert!(!env.module_file("My Stick", "G").exists());
    assert!(!imports.can_undo("", "", "Configure Module"));
    assert_eq!(
        imports.undo(&env, "My Stick", "G", "Configure Module"),
        "There's nothing to undo."
    );
}

/// An import over a file keeps this device's background, saves the previous file in
/// `imported/` and Undo puts it back byte for byte.
#[test]
fn an_import_over_a_file_keeps_the_background_and_the_old_file() {
    let env = Fake::new("second");
    env.put("Other Stick", &stick_file());
    let old = json!({"kind": "control.hardware", "device": "My Stick",
        "nodes": [{"kind": "image", "plane": "background", "src": "mine.png"}]});
    let path = env.put("My Stick", &old);
    let before = fs::read(&path).unwrap();
    let imports = ModuleImport::new();
    let said = imports.import_file(
        &env,
        "My Stick",
        "G",
        "Other Stick",
        "source",
        "Configure Module",
    );
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[4], "This device's background was kept.");
    assert_eq!(lines[7], "The previous file was saved as");
    assert_eq!(lines[8], "module 2026\u{2011}13\u{2011}DEC_07_00_00.json");
    assert_eq!(
        fs::read(
            path.parent()
                .unwrap()
                .join("imported")
                .join("module 2026-13-DEC_07_00_00.json")
        )
        .unwrap(),
        before
    );
    let now: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(nodes_of(&now)[0]["src"], "mine.png");
    assert_eq!(
        imports.undo(&env, "My Stick", "G", "Configure Module"),
        "Undone. The previous module file was put back."
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

/// D-OFFLINE-EDIT (03 S57, S150): a device that isn't plugged in takes an import under its own
/// id. Its whole stored list, when known, checks the file as a live list does; with only its
/// ticked controls known, the file keeps all of its own. (On the old code both were refused with
/// "This device isn't connected, so the file can't be checked.")
#[test]
fn an_import_onto_a_device_that_isnt_plugged_in_is_not_refused() {
    let mut env = Fake::new("unplugged");
    env.put("Other Stick", &stick_file());
    env.put("My Stick", &stick_file());
    let imports = ModuleImport::new();
    let go = |env: &Fake| {
        imports.import_file(
            env,
            "My Stick",
            "G",
            "Other Stick",
            "source",
            "Configure Module",
        )
    };
    env.limits = Some(limits(&[1, 2], &[1], &[]));
    assert!(go(&env).starts_with("Imported into My Stick."));
    let written: Value =
        serde_json::from_slice(&fs::read(env.module_file("My Stick", "G")).unwrap()).unwrap();
    assert_eq!(written["claim"]["buttons"], json!([1, 2]));
    assert_eq!(written["boundGuidLocal"], "G");
    env.limits = None;
    assert!(go(&env).starts_with("Imported into My Stick."));
    let written: Value =
        serde_json::from_slice(&fs::read(env.module_file("My Stick", "G")).unwrap()).unwrap();
    assert_eq!(written["claim"]["buttons"], json!([1, 2, 3]));
    assert_eq!(written["claim"]["axes"], json!([1, 2]));
    assert_eq!(written["boundGuidLocal"], "G");
}

/// The refusals, each with the old program's words.
#[test]
fn the_import_refusals_say_why() {
    let mut env = Fake::new("refuse");
    let own = env.put("My Stick", &stick_file());
    env.put("Other Stick", &stick_file());
    env.put(
        "vJoy 1",
        &json!({"kind": "control.hardware", "direction": "dest"}),
    );
    env.put("Plain", &json!({"kind": "something else"}));
    let imports = ModuleImport::new();
    let go = |env: &Fake, name: &str, from: &str, direction: &str| {
        imports.import_file(env, name, "G", from, direction, "Configure Module")
    };
    assert_eq!(
        go(&env, "", "Other Stick", "source"),
        "That file couldn't be read."
    );
    assert_eq!(
        go(&env, "My Stick", "Missing", "source"),
        "That file couldn't be read."
    );
    assert_eq!(
        go(&env, "My Stick", "My Stick", "source"),
        "That file is already this device's file."
    );
    assert_eq!(
        go(&env, "My Stick", "Plain", "source"),
        "That file isn't a module file."
    );
    assert_eq!(
        go(&env, "My Stick", "vJoy 1", "source"),
        "This file is for a vJoy, so it can't be imported onto a stick."
    );
    assert_eq!(
        go(&env, "My Vjoy", "Other Stick", "dest"),
        "This file is for a stick, so it can't be imported onto a vJoy."
    );
    // D-OFFLINE-EDIT: not plugged in with no whole list known is no longer a refusal while
    // the device has a module file here (03 S57); one with none is refused in true words.
    env.limits = None;
    assert!(go(&env, "My Stick", "Other Stick", "source").starts_with("Imported into My Stick."));
    assert_eq!(
        go(&env, "Nobody", "Other Stick", "source"),
        "This device isn't set up on this PC, so the file can't be imported onto it."
    );
    // A built-in with no hardware has no limits to check against.
    env.kind = "logical_device".into();
    assert!(go(&env, "My Stick", "Other Stick", "source").starts_with("Imported into My Stick."));
    // A damaged current file is refused and left alone.
    env.kind.clear();
    env.limits = Some(Limits::default());
    fs::write(&own, "{ not json").unwrap();
    assert_eq!(
        go(&env, "My Stick", "Other Stick", "source"),
        "The current file couldn't be read, so it wasn't replaced."
    );
    assert_eq!(fs::read_to_string(&own).unwrap(), "{ not json");
}

/// "OK" in the notice drops the Undo; with no device named, every one.
#[test]
fn keeping_an_import_drops_its_undo() {
    let env = Fake::new("drop");
    env.put("Other Stick", &stick_file());
    let imports = ModuleImport::new();
    imports.import_file(&env, "A", "", "Other Stick", "source", "Configure Module");
    imports.import_file(&env, "B", "", "Other Stick", "source", "Configure Module");
    imports.drop_undo("A", "", "Configure Module");
    assert!(!imports.can_undo("A", "", "Configure Module"));
    assert!(imports.can_undo("B", "", "Configure Module"));
    // The latest one answers when no device is named.
    imports.import_file(&env, "C", "", "Other Stick", "source", "Configure Module");
    assert_eq!(
        imports.undo(&env, "", "", "Configure Module"),
        "Undone. The new module file was removed."
    );
    assert!(!env.module_file("C", "").exists());
    assert!(env.module_file("B", "").exists());
    imports.drop_undo("", "", "Configure Module");
    assert!(!imports.can_undo("", "", "Configure Module"));
}

/// Start Fresh moves only a damaged file aside, as `<name>.bad-<stamp>`.
#[test]
fn start_fresh_moves_a_damaged_file_aside_and_leaves_a_good_one() {
    let env = Fake::new("fresh");
    let path = env.put("My Stick", &stick_file());
    assert_eq!(move_aside(&env, "My Stick", "").unwrap(), None);
    assert!(path.is_file());
    fs::write(&path, "{ broken").unwrap();
    let copy = move_aside(&env, "My Stick", "").unwrap().unwrap();
    assert_eq!(name_of(&copy), "module.json.bad-20261213-070000");
    assert!(!path.exists());
    assert_eq!(fs::read_to_string(copy).unwrap(), "{ broken");
    assert_eq!(move_aside(&env, "Nobody", "").unwrap(), None);
}

/// The store's own move: the copy is named by the stamp and the module file is gone.
#[test]
fn the_store_moves_a_file_aside_under_its_stamp() {
    let dir = std::env::temp_dir().join(format!("gremlin-aside-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(MODULE_FILE);
    fs::write(&path, "{ broken").unwrap();
    let store = ModuleStore::with_history(
        Arc::new(NoModuleHistory),
        Arc::new(VirtualClock::starting_now()),
        Arc::new(NoHooks),
    );
    let copy = store.move_aside_path(&path, "20261213-070000").unwrap();
    assert_eq!(copy, dir.join("module.json.bad-20261213-070000"));
    assert!(!path.exists() && copy.is_file());
    let _ = fs::remove_dir_all(&dir);
}

/// The sentences of what was copied.
#[test]
fn the_copied_sentence_counts_each_kind() {
    assert_eq!(
        copied_sentence(0, 0, 0, 0),
        "No buttons, axes, or hats were copied."
    );
    assert_eq!(copied_sentence(1, 0, 0, 0), "Copied 1 button.");
    assert_eq!(copied_sentence(0, 2, 0, 0), "Copied 2 axes.");
    assert_eq!(
        copied_sentence(3, 1, 1, 0),
        "Copied 3 buttons, 1 axis, and 1 hat."
    );
    assert_eq!(
        copied_sentence(1, 1, 1, 1),
        "Copied 1 button, 1 axis, 1 hat, and 1 key."
    );
}

/// 08 gap #22 (user 2026-12-21, questions 35-38 a): Module Setup's Undo by Restore Import's
/// file rules.
mod undo_rules;
