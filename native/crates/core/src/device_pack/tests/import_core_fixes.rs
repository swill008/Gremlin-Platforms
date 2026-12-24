// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device fixes, agent X1 (D-XI-FIXES; audit A1): the import core. Each
//! test says why it fails on the code before the fix.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;
use std::sync::{Arc, Mutex};

use super::*;
use crate::clock::VirtualClock;
use crate::module_store::{ModuleStore, ModuleStoreHooks, NoModuleHistory};
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const RIGHT: &str = "{12345678-1234-1234-1234-1234567890AB}";
const LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;
/// The box the input's start connects to; its one connection goes on to the Map to vJoy.
const WIRE_ROOT: &str = "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"smart-toggle\"><property type=\"string\"><name>action-label</name><value>toggle</value></property><connect id=\"c0c0c0c0-0000-4000-8000-00000000c001\" point=\"out\" to=\"22222222-2222-4222-8222-222222222222\"/></action>";
const WIRE_CHILD_ON_1: &str = "<action id=\"22222222-2222-4222-8222-222222222222\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>1</value></property></action>";
const STICK_MODULE: &str = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;

fn pack_bytes(members: &[(&str, &str)]) -> Vec<u8> {
    PackMembers {
        members: members
            .iter()
            .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
            .collect(),
    }
    .write()
    .unwrap()
}

fn selection(items: &[&str]) -> Selection {
    Selection {
        items: items.iter().map(|s| (*s).to_owned()).collect(),
        ..Selection::default()
    }
}

fn empty_profile() -> ProfileModel {
    ProfileModel::load(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library/><inputs/></profile>",
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// Every file under `root` by its path from `root`.
fn files_under(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, at: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn wires_with(child: &str) -> String {
    let inputs = vec![
        "<input><device-id>97b77b40-07d8-11f0-8028-444553540000</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"50000001-0000-4000-8000-000000000000\"><behavior>button</behavior><connect id=\"c0000001-0000-4000-8000-000000000000\" to=\"11111111-1111-4111-8111-111111111111\"/></binding></input>",
    ];
    serde_json::json!({
        "modes": [{"name": "Default", "inputs": inputs}],
        "actions": [WIRE_ROOT, child],
        "tree": {"Default": ""},
    })
    .to_string()
}

fn module_json(store: &FakeStore, name: &str) -> Value {
    let path = store.module_file(name, "");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

// ---- 4 (A1-11): the Keyboard's chosen keys ----------------------------------------------

/// Fails on the old code: `item_ids` offered no "Checked controls" row for a file that has
/// only keys, and `merge_module` kept the target's `keys` and never wrote `keysChosen`.
#[test]
fn the_keyboards_chosen_keys_are_checked_controls_and_are_merged() {
    let keys_file = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[],"axes":[],"hats":[],"keys":[57,30],"keysChosen":true,"friendly":{}},"nodes":[]}"#;
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", keys_file)]);
    let ids = item_ids(&read_zip(&pack).unwrap()).unwrap();
    assert!(
        ids.input.contains(&"in.checks".to_owned()),
        "{:?}",
        ids.input
    );
    assert_eq!(
        checked_keys(&read_zip(&pack).unwrap().doc),
        (vec![57, 30], true)
    );

    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    put(
        &store.module_file("Right stick", ""),
        r#"{"kind":"control.hardware","device":"Right stick","claim":{"buttons":[],"axes":[],"hats":[],"keys":[1],"friendly":{}},"nodes":[]}"#,
    );
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let module = module_json(&store, "Right stick");
    assert_eq!(module["claim"]["keys"], serde_json::json!([1, 57, 30]));
    assert_eq!(module["claim"]["keysChosen"], serde_json::json!(true));
}

// ---- 25 (A1-9): calibration of an axis that isn't checked is said ------------------------

/// Fails on the old code: the skipped axis was dropped with no note.
#[test]
fn calibration_of_an_axis_that_is_not_chosen_is_said() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let incoming: Doc = serde_json::from_str(
        r#"{"device":"Left stick","claim":{"buttons":[],"axes":[],"hats":[],"keys":[],"friendly":{}},"calibration":{"3":{"points":[]}},"nodes":[]}"#,
    )
    .unwrap();
    let chosen: HashSet<String> = ["in.calibration".to_owned()].into();
    let (_, notes) = imp
        .merge_module(None, &incoming, &chosen, "in.", "Right stick", "", None)
        .unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("Calibration for axes you didn't select was left out:")),
        "{notes:?}"
    );
}

// ---- 8 (A1-13): "Import Ignored" compares documents --------------------------------------

/// Fails on the old code: the merge adds `boundName`, `boundGuidLocal`, empty `keys` and
/// `friendly` and sorts the claim, so the bytes differed on the first import of a file that
/// holds the same controls; and with "Create missing" off the Logical Device inputs it would
/// not make still counted as a change.
#[test]
fn an_import_that_changes_nothing_is_found_on_the_first_import_too() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    put(
        &store.module_file("Right stick", RIGHT),
        r#"{"kind":"control.hardware","device":"Right stick","direction":"source","claim":{"buttons":[2,1],"axes":[],"hats":[]},"nodes":[]}"#,
    );
    let imp = PackImport::new(&store, &NoWorld);
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", STICK_MODULE)]);
    let loaded = read_zip(&pack).unwrap();
    let chosen: HashSet<String> = ["in.checks".to_owned()].into();
    let sel = selection(&["in.checks"]);
    assert!(imp.changes_nothing(
        &loaded,
        "Right stick",
        RIGHT,
        RIGHT,
        &sel,
        &chosen,
        &Plan::default(),
        None,
        None
    ));
    // A control the device doesn't claim yet is a change.
    let more = STICK_MODULE.replace("[1,2]", "[1,2,3]");
    let loaded = read_zip(&pack_bytes(&[("gmap.json", LABEL), ("module.json", &more)])).unwrap();
    assert!(!imp.changes_nothing(
        &loaded,
        "Right stick",
        RIGHT,
        RIGHT,
        &sel,
        &chosen,
        &Plan::default(),
        None,
        None
    ));

    // Wires that send to a Logical Device input this profile lacks: with "Create missing"
    // off nothing is made, so nothing changes; selected, the input is a change.
    let plan = Plan {
        modes: vec!["Default".into()],
        missing_logical: vec![("button".into(), 5, String::new())],
        ..Plan::default()
    };
    let profile = empty_profile();
    let nothing: HashSet<String> = HashSet::new();
    let mut off = selection(&[]);
    off.create_logical = false;
    assert!(imp.changes_nothing(
        &loaded,
        "Right stick",
        RIGHT,
        RIGHT,
        &off,
        &nothing,
        &plan,
        None,
        Some(&profile)
    ));
    off.create_logical = true;
    assert!(!imp.changes_nothing(
        &loaded,
        "Right stick",
        RIGHT,
        RIGHT,
        &off,
        &nothing,
        &plan,
        None,
        Some(&profile)
    ));
}

// ---- 29 (A1-8): the folder an import made goes with Restore Import ------------------------

/// Fails on the old code: only "As a new device" put its folder in the record; onto a
/// device with no folder yet the folder and its `device.json` stayed.
#[test]
fn restore_import_removes_the_folder_an_import_onto_a_device_made() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", STICK_MODULE)]);
    let mut undo = ImportUndo::new();
    let (out, _) = imp.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.made_dirs.len(), 1);
    assert!(dir.0.join("Right stick").is_dir());
    let done = undo.undo_import(false, &store, &NoWorld, None);
    assert!(done.ok && !done.incomplete, "{}", done.report);
    assert!(!dir.0.join("Right stick").exists());
}

// ---- 30 (A1-3, A1-15): outputs merged before anything is written ---------------------------

/// Fails on the old code: the main module was written, then an output whose merge failed
/// returned early with the module left on disk and no record.
#[test]
fn an_output_that_cannot_be_merged_stops_the_import_before_any_write() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[],"friendly":{"button:1":"Fire"}},"nodes":[{"kind":"btn","hwId":"x1"}]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", STICK_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks", "out:vJoy 1.names", "out:vJoy 1.layout"]),
        None,
        false,
        RIGHT,
    );
    assert!(!out.ok);
    assert_eq!(
        out.error,
        "the number 'x1' in the file isn't a whole number"
    );
    assert!(
        files_under(&dir.0).is_empty(),
        "{:?}",
        files_under(&dir.0).keys()
    );
}

/// Fails on the old code: the wires moved onto a vJoy whose module file was not written
/// (`vJoy 1` to `vJoy 2` here; the action's number became 2).
#[test]
fn wires_stay_off_an_output_that_could_not_be_written() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    // A file where vJoy 2's folder would go: the folder can't be made.
    put(&dir.0.join("vJoy 2"), "in the way");
    let out_doc = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", STICK_MODULE),
        ("bindings/outputs/vJoy 1.json", out_doc),
        ("bindings/wires.json", &wires_with(WIRE_CHILD_ON_1)),
    ]);
    let mut sel = selection(&["wire:Default", "out:vJoy 1.checks"]);
    sel.outputs.insert("vJoy 1".into(), "vJoy 2".into());
    let mut profile = empty_profile();
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
    assert!(out.ok, "{}", out.error);
    assert!(out
        .report
        .contains("vJoy 2 wasn't written, so its actions stay on their own vJoy."));
    let library: String = profile.library().iter().map(et_tostring).collect();
    assert!(
        library.contains("<name>vjoy-device-id</name><value>1</value>"),
        "{library}"
    );
}

/// Fails on the old code: two outputs put on one vJoy were not refused.
#[test]
fn two_outputs_on_one_vjoy_are_refused_and_nothing_is_written() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let one = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1],"axes":[],"hats":[]},"nodes":[]}"#;
    let three = one.replace("vJoy 1", "vJoy 3");
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", STICK_MODULE),
        ("bindings/outputs/vJoy 1.json", one),
        ("bindings/outputs/vJoy 3.json", &three),
    ]);
    let mut sel = selection(&["in.checks", "out:vJoy 1.checks", "out:vJoy 3.checks"]);
    sel.outputs.insert("vJoy 1".into(), "vJoy 2".into());
    sel.outputs.insert("vJoy 3".into(), "vJoy 2".into());
    let imp = PackImport::new(&store, &NoWorld);
    let text =
        "vJoy 1 and vJoy 3 can't both go onto vJoy 2. Choose another output for one of them.";
    assert_eq!(imp.refusal(&pack, "Right stick", RIGHT, &sel, None), text);
    let out = imp.apply_zip(&pack, "Right stick", &sel, None, false, RIGHT);
    assert!(!out.ok);
    assert_eq!(out.error, text);
    assert!(files_under(&dir.0).is_empty());
}

// ---- 31 (A1-6, A1-7): Restore Import tells what it could not put back --------------------

/// Fails on the old code: the answer said "Restored the device as it was before the import."
/// and the record was gone, so a failed file could not be tried again.
#[test]
fn a_failed_restore_is_named_and_the_record_is_kept_for_another_try() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", STICK_MODULE)]);
    let mut undo = ImportUndo::new();
    let (first, _) = imp.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(first.ok, "{}", first.error);
    let module = store.module_file("Right stick", "");
    // The file is a folder now, so deleting it fails.
    fs::remove_file(&module).unwrap();
    fs::create_dir_all(module.join("held")).unwrap();
    let outcome = undo.undo_import(true, &store, &NoWorld, None);
    assert!(outcome.ok && outcome.incomplete);
    assert!(outcome
        .report
        .starts_with("Not everything could be put back."));
    assert!(outcome
        .report
        .contains(&format!("{} couldn't be restored.", shown_path(&module))));
    assert!(undo.can_undo(), "the record is kept");
    // Once the file can be removed, the second try finishes.
    fs::remove_dir_all(&module).unwrap();
    fs::write(&module, "x").unwrap();
    let again = undo.undo_import(true, &store, &NoWorld, None);
    assert!(again.ok && !again.incomplete, "{}", again.report);
    assert!(!undo.can_undo());
    assert!(!module.exists());
}

/// Fails on the old code: the recorded path no longer existed after the device folder was
/// renamed, so the old bytes were written into a stray folder at the old path and the
/// renamed folder kept the imported file.
#[test]
fn restore_import_follows_a_device_folder_renamed_since() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let key = store.id_key("Right stick", RIGHT);
    let folder = dir.0.join("Right stick");
    put(
        &folder.join("device.json"),
        &format!("{{\"id\": \"{key}\"}}"),
    );
    let old = r#"{"kind":"control.hardware","device":"Right stick","nodes":[]}"#;
    put(&folder.join("module.json"), old);
    let imp = PackImport::new(&store, &NoWorld);
    let pack = pack_bytes(&[("gmap.json", LABEL), ("module.json", STICK_MODULE)]);
    let mut undo = ImportUndo::new();
    let (out, _) = imp.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    fs::rename(&folder, dir.0.join("Renamed")).unwrap();
    assert!(undo.changed_since_import(&store).is_empty());
    let done = undo.undo_import(false, &store, &NoWorld, None);
    assert!(done.ok && !done.incomplete, "{}", done.report);
    assert_eq!(
        fs::read_to_string(dir.0.join("Renamed/module.json")).unwrap(),
        old
    );
    assert!(!dir.0.join("Right stick").exists(), "no stray folder");
}

// ---- 32: files written, wires not --------------------------------------------------------

/// Fails on the old code: `ApplyOutcome` had no `partial`.
#[test]
fn an_import_with_files_written_and_no_wires_is_partial() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", STICK_MODULE),
        ("bindings/wires.json", &wires_with(WIRE_CHILD_ON_1)),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks", "wire:Default"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok && out.partial, "{}", out.error);
    assert!(out
        .report
        .contains("The actions weren't imported because no profile is open. Open a profile first if you want them."));
    // Everything written: not partial.
    let all = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        RIGHT,
    );
    assert!(all.ok && !all.partial);
}

// ---- 33: a refused import writes nothing ---------------------------------------------------

/// Fails on the old code: there was no `refusal`, a running profile gave a silent empty
/// answer, and "As a new device" made its folder before it found out.
#[test]
fn a_refused_import_writes_nothing_and_says_why() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", STICK_MODULE),
        ("bindings/wires.json", &wires_with(WIRE_CHILD_ON_1)),
    ]);
    let mut profile = empty_profile();
    profile.set_edit_lock(Some(Box::new(|| true)));
    let imp = PackImport::new(&store, &NoWorld);
    let sel = selection(&["in.checks", "wire:Default"]);
    assert_eq!(
        imp.refusal(&pack, "Right stick", RIGHT, &sel, Some(&profile)),
        "The profile is running."
    );
    assert_eq!(imp.refusal(&pack, "Right stick", RIGHT, &sel, None), "");
    let out = imp.apply_zip(&pack, "Right stick", &sel, Some(&mut profile), false, RIGHT);
    assert!(!out.ok);
    assert_eq!(out.error, "The profile is running.");
    assert!(files_under(&dir.0).is_empty());

    let file = dir.0.join("incoming.gmap");
    fs::write(&file, &pack).unwrap();
    let mut undo = ImportUndo::new();
    let (made, _) = imp.import_as_new(
        &mut undo,
        "p",
        file.to_str().unwrap(),
        "",
        &sel,
        Some(&mut profile),
    );
    assert!(!made.ok);
    assert_eq!(made.error, "The profile is running.");
    let folders = fs::read_dir(&dir.0)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .count();
    assert_eq!(folders, 0, "no device folder was made");
}

// ---- G15 (A1-17): an image with the same name and other bytes ------------------------------

/// Fails on the old code: the incoming image replaced the one here, so every chip that used
/// the name showed the new image.
#[test]
fn an_image_with_the_same_name_and_other_bytes_gets_a_free_name() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let folder = dir.0.join("Right stick");
    fs::create_dir_all(folder.join("pictures")).unwrap();
    fs::write(folder.join("pictures/pic.png"), "OLD").unwrap();
    put(
        &folder.join("module.json"),
        r#"{"kind":"control.hardware","device":"Right stick","nodes":[]}"#,
    );
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[{"kind":"image","src":"pictures/pic.png"}]}"#;
    let pack = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("pictures/pic.png", "NEW"),
    ]);
    let imp = PackImport::new(&store, &NoWorld);
    let out = imp.apply_zip(
        &pack,
        "Right stick",
        &selection(&["in.checks", "in.layout", "pic:pic.png"]),
        None,
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        fs::read_to_string(folder.join("pictures/pic.png")).unwrap(),
        "OLD"
    );
    assert_eq!(
        fs::read_to_string(folder.join("pictures/pic (2).png")).unwrap(),
        "NEW"
    );
    let text = fs::read_to_string(folder.join("module.json")).unwrap();
    assert!(text.contains("pic (2).png"), "{text}");
}

// ---- 28 (core): a deleted module file is told like a replaced one --------------------------

#[derive(Default)]
struct Reloads(Mutex<Vec<PathBuf>>);

impl ModuleStoreHooks for Reloads {
    fn reload_internal(&self, path: &Path) {
        self.0.lock().unwrap().push(path.to_path_buf());
    }
}

/// Fails on the old code: `delete_path` and `move_aside_path` never called
/// `reload_internal`, so the Logical Device and OSC kept their rows in memory.
#[test]
fn a_deleted_or_moved_aside_module_file_is_told_to_the_reload_listeners() {
    let dir = Dir::new();
    let hooks = Arc::new(Reloads::default());
    let store = ModuleStore::with_history(
        Arc::new(NoModuleHistory),
        Arc::new(VirtualClock::starting_now()),
        hooks.clone(),
    );
    let one = dir.0.join("one/module.json");
    let two = dir.0.join("two/module.json");
    put(&one, "{}");
    put(&two, "{}");
    store.delete_path(&one, "test").unwrap();
    store.move_aside_path(&two, "20260101-000000").unwrap();
    assert_eq!(*hooks.0.lock().unwrap(), vec![one, two]);
}

/// Fails on the first form of the fix: a device id in capitals and a name with extra spaces
/// (as the driver gives it) counted as a change, so "Import Ignored" missed the user's own files.
#[test]
fn this_pcs_binding_is_not_a_difference() {
    let doc = |text: &str| {
        crate::pyjson::parse(text)
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    };
    let here =
        doc(r#"{"device":" Stick  A ","boundName":" Stick  A ","boundGuidLocal":"87FDB100"}"#);
    let merged = doc(r#"{"device":"Stick A","boundName":"Stick A","boundGuidLocal":"87fdb100"}"#);
    assert!(same_document(&here, &merged));
    assert!(!same_document(&here, &doc(r#"{"device":"Stick B"}"#)));
}

// ---- 08 S59b / 07 S155 (user, question 43): the Width / Height link travels ---------------

/// Fails on the old code: `linkSize` was not in `MAP_VIEW_KEYS`, so the map view row of a
/// pack dropped it (and a file holding only `linkSize` was not seen as a map view at all).
#[test]
fn the_map_views_width_height_link_is_carried_by_the_map_view_row() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let incoming: Doc = serde_json::from_str(
        r#"{"device":"Left stick","claim":{"buttons":[],"axes":[],"hats":[],"keys":[],"friendly":{}},"ui":{"gridOn":true,"linkSize":false},"nodes":[]}"#,
    )
    .unwrap();
    let chosen: HashSet<String> = ["in.mapview".to_owned()].into();
    let (merged, _) = imp
        .merge_module(None, &incoming, &chosen, "in.", "Right stick", "", None)
        .unwrap();
    assert_eq!(merged["ui"]["linkSize"], serde_json::json!(false));
    assert_eq!(merged["ui"]["gridOn"], serde_json::json!(true));
}

/// 08 S60 (CP-21): a pack from a newer program and one with nothing chosen are refused by
/// `refusal`, the question the window's backend asks before its autosave, so a refused import
/// leaves no History line. Fails on the old code: `refusal` answered "" for both and the import
/// went on to the autosave before `apply_zip` refused it.
#[test]
fn refusals_the_import_makes_are_asked_before_the_autosave() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let sel = selection(&["in.checks"]);
    let newer = LABEL.replace("\"version\":1", "\"version\":4");
    let pack = pack_bytes(&[("gmap.json", &newer), ("module.json", STICK_MODULE)]);
    let said = imp.refusal(&pack, "Right stick", RIGHT, &sel, None);
    assert!(
        said.starts_with("This file was made by a newer Gremlin-Platforms"),
        "{said}"
    );
    let plain = pack_bytes(&[("gmap.json", LABEL), ("module.json", STICK_MODULE)]);
    assert_eq!(
        imp.refusal(&plain, "Right stick", RIGHT, &selection(&[]), None),
        "Select at least one piece to import."
    );
    assert_eq!(imp.refusal(&plain, "Right stick", RIGHT, &sel, None), "");
    assert!(files_under(&dir.0).is_empty());
}
