// SPDX-License-Identifier: GPL-3.0-only

//! Undo and Restore of a Device Pack import.

use super::*;
use crate::profile_model::LoadContext;
use std::fs;
use std::sync::Mutex;

/// What a module file changed on disk, as the Device Mapping Editor would save it.
fn touch(path: &Path) {
    let mut bytes = fs::read(path).unwrap();
    bytes.push(b' ');
    fs::write(path, bytes).unwrap();
}

/// Applies one recorded import, then Restore Import, and compares each step with the saved answers.
fn run_undo(
    g: &Golden,
    target: &str,
    guid: &str,
    items: &[&str],
    outputs: &[(&str, &str)],
    asks: bool,
) {
    let want: Value = serde_json::from_str(g.json).unwrap();
    let u = &want["undo"];
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next);
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let mut undo = ImportUndo::new();
    assert!(!undo.can_undo());
    let sel = selection_for(items, outputs);
    let (out, can) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        target,
        &sel,
        Some(&mut profile),
        false,
        guid,
    );
    assert!(out.ok, "{}: {}", g.name, out.error);
    assert_eq!(can, want["answer"]["ok"].as_bool().unwrap());
    assert_eq!(undo.can_undo(), u["can_undo"].as_bool().unwrap());
    let after_import = tree_files(&dir.0);
    let wanted = b64(&u["files_after_import"]);
    assert_eq!(
        after_import.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files after the import",
        g.name
    );
    let module = store.module_file(target, "");
    if asks {
        touch(&module);
        let shown = shown_path(&module);
        assert_eq!(undo.changed_since_import(&store), strings(&u["changed"]));
        assert_eq!(undo.changed_since_import(&store), vec![shown]);
        let asked = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
        assert!(!asked.ok && asked.ask);
        assert_eq!(asked.changed, strings(&u["asked"]["changed"]));
        assert_eq!(asked.error, u["asked"]["error"].as_str().unwrap());
        assert_eq!(undo.can_undo(), u["still_can_undo"].as_bool().unwrap());
        let forced = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
        assert!(forced.ok);
        assert_eq!(forced.report, u["forced"]["report"].as_str().unwrap());
    } else {
        assert!(undo.changed_since_import(&store).is_empty());
        let done = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
        assert!(done.ok);
        assert_eq!(done.report, u["done"]["report"].as_str().unwrap());
    }
    assert_eq!(undo.can_undo(), u["can_undo_after"].as_bool().unwrap());
    let again = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
    assert!(!again.ok && !again.ask);
    assert_eq!(again.error, u["again"]["error"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&u["files_after_undo"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{}: files after the undo",
        g.name
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{} undone {rel}", g.name), &got[rel], bytes);
    }
    let undone: &'static [u8] = match g.name {
        "und1" => include_bytes!("../testdata/und1_undone.xml"),
        _ => include_bytes!("../testdata/und2_undone.xml"),
    };
    // The golden kept the device entry the import added; this program takes it out (W3f, the
    // lead's call, 08 S80): the golden minus that entry, on purpose.
    same_text(
        &format!("{} profile undone", g.name),
        &saved_bytes(&mut profile),
        &without_added_device(undone),
    );
}

/// 04 S49, S47 (D-04-NO-PROFILE-EDITS-RUNNING): while a Run goes, an import that would add a mode
/// is refused and writes nothing, and Restore Import (which would delete the modes the import
/// made) does nothing at all, not even the files; after Stop both work.
#[test]
fn an_import_and_a_restore_that_edit_modes_are_refused_while_a_run_goes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let g = golden!("und1");
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next);
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    profile.set_edit_lock(Some(Box::new(move || flag.load(Ordering::SeqCst))));
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let mut undo = ImportUndo::new();
    let sel = selection_for(&ALL_ITEMS, &[]);
    let files_before = tree_files(&dir.0);
    let names_before = profile.mode_names();
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(
        !out.ok,
        "an import that adds a mode is refused while running"
    );
    assert_eq!(
        out.error, "The profile is running.",
        "the window says why (D-XI-FIXES 2)"
    );
    assert_eq!(profile.mode_names(), names_before);
    assert_eq!(tree_files(&dir.0), files_before, "nothing written");
    assert!(!undo.can_undo());

    // After Stop it imports; running again, Restore Import does nothing.
    running.store(false, Ordering::SeqCst);
    let (out, _) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert!(profile.mode_exists("Combat"));
    let files_imported = tree_files(&dir.0);
    running.store(true, Ordering::SeqCst);
    let refused = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
    assert!(!refused.ok && !refused.ask);
    assert!(refused.error.is_empty(), "the window says nothing");
    assert!(undo.can_undo(), "the import can still be restored");
    assert!(profile.mode_exists("Combat"));
    assert_eq!(tree_files(&dir.0), files_imported, "not even the files");
    running.store(false, Ordering::SeqCst);
    let done = undo.undo_import(true, &store, &world, Some(("profile-1", &mut profile)));
    assert!(done.ok, "{}", done.error);
    assert!(!profile.mode_exists("Combat"));
}

/// 04 S44, S48: Restore Import puts a replaced input back under its mode's new name after a
/// rename (it went to the old name, which no longer exists, and the error was swallowed), and
/// never into a mode that is gone: that one is named, once.
#[test]
fn restore_import_follows_a_renamed_mode_and_leaves_out_a_deleted_one() {
    let g = golden!("und1");
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next);
    let first = profile
        .inputs()
        .find(|i| !i.bindings.is_empty())
        .map(key_of)
        .expect("an input with actions");
    let uid = first.device_id.clone();
    let before = profile.input_snapshot_keeping_empty(&first).unwrap();
    let restore = vec![InputBack {
        key: first.clone(),
        snapshot: before.clone(),
    }];
    profile.add_mode("Spare").unwrap();

    // Renamed since the import: it comes back under the new name.
    profile.drop_inputs(&uid, std::slice::from_ref(&first));
    profile.rename_mode(&first.mode, "Renamed").unwrap();
    let left_out = put_inputs_back(&mut profile, &uid, &restore, &[]);
    assert!(left_out.is_empty(), "{left_out:?}");
    let renamed = InputKey {
        mode: "Renamed".into(),
        ..first.clone()
    };
    let back = profile
        .input_snapshot_keeping_empty(&renamed)
        .expect("put back");
    assert_eq!(back.actions, before.actions);
    assert!(
        profile.input(&first).is_none(),
        "nothing under the old name"
    );

    // The mode is gone: nothing is put back, and the message names it once.
    profile.drop_inputs(&uid, std::slice::from_ref(&renamed));
    profile.delete_mode("Renamed").unwrap();
    let two = vec![restore[0].clone(), restore[0].clone()];
    let left_out = put_inputs_back(&mut profile, &uid, &two, &[]);
    assert_eq!(left_out, vec!["Renamed".to_owned()]);
    assert!(profile.inputs().all(|i| i.mode != "Renamed"));
    assert!(!profile.mode_exists("Renamed"));
}

#[test]
fn undo_import_asks_about_a_later_save_then_puts_everything_back() {
    // test_undo_import_puts_everything_back, test_undo_import_asks_before_losing_a_later_save,
    // test_undo_import_deletes_a_mode_everywhere: Combat, made by the import, goes again.
    run_undo(
        &golden!("und1"),
        "Right stick",
        RIGHT,
        &ALL_ITEMS,
        &[],
        true,
    );
}

#[test]
fn undo_import_without_later_saves_does_not_ask() {
    // test_undo_import_without_later_saves_does_not_ask, with an output module put on
    // another vJoy.
    run_undo(
        &golden!("und2"),
        "Right stick",
        RIGHT,
        &["in.checks", "out:vJoy 1.checks", "wire:Default"],
        &[("vJoy 1", "vJoy 2")],
        false,
    );
}

#[test]
fn a_failed_import_leaves_the_last_one_undoable_and_a_new_one_replaces_it() {
    // test_a_failed_import_leaves_the_last_one_undoable and
    // test_an_import_that_wrote_nothing_keeps_undo_import.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut undo = ImportUndo::new();
    let (first, can) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(first.ok && can && undo.can_undo());
    let kept = undo.last().unwrap().files.clone();
    // The disk now refuses the module file: nothing is written, the last import stays.
    lock(&store.fail_replace).push("module.json".into());
    let (second, can) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(!second.ok && !can);
    assert_eq!(undo.last().unwrap().files, kept);
    lock(&store.fail_replace).clear();
    // A new import that changed something replaces the record.
    let (third, _) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.names"]),
        None,
        false,
        "",
    );
    assert!(third.ok);
    assert_ne!(undo.last().unwrap().files, kept);
    // `drop_import_undo` keeps the import and stops offering Restore Import.
    undo.drop_import_undo();
    assert!(!undo.can_undo());
}

#[test]
fn an_undo_that_cannot_put_a_file_back_says_which() {
    // test_undo_import_of_a_locked_new_file_isnt_recorded_as_deleted: the file stays and
    // the answer names it; the rest is put back.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut undo = ImportUndo::new();
    let (first, _) = importer.apply_recorded(
        &mut undo,
        "p",
        &pack,
        "Right stick",
        &selection(&["in.checks"]),
        None,
        false,
        "",
    );
    assert!(first.ok);
    let module = store.module_file("Right stick", "");
    // Held open elsewhere: the file is a folder now, so deleting it fails.
    fs::remove_file(&module).unwrap();
    fs::create_dir_all(module.join("held")).unwrap();
    let outcome = undo.undo_import(true, &store, &NoWorld, None);
    assert!(outcome.ok);
    assert!(outcome
        .report
        .contains(&format!("{} couldn't be restored.", shown_path(&module))));
}

#[test]
fn the_wires_are_not_put_back_into_another_profile() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let pack = simple_pack(SIMPLE_MODULE, &simple_wires());
    let mut profile = empty_profile();
    let mut undo = ImportUndo::new();
    let uid = "97b77b40-07d8-11f0-8028-444553540000";
    let (done, _) = importer.apply_recorded(
        &mut undo,
        "mine",
        &pack,
        "Right stick",
        &selection(&["wire:Default"]),
        Some(&mut profile),
        false,
        uid,
    );
    assert!(done.ok, "{}", done.error);
    assert!(profile.inputs().count() > 0);
    let mut other = empty_profile();
    let out = undo.undo_import(false, &store, &NoWorld, Some(("theirs", &mut other)));
    assert!(out.ok);
    assert_eq!(
        out.report,
        "Restored the device as it was before the import.\nA different profile is open now, so the \
         actions weren't restored."
    );
    // The profile that was imported into keeps its wires: nothing was put back there.
    assert!(profile.inputs().count() > 0);
}

#[test]
fn undo_import_keeps_a_logical_input_that_has_actions() {
    // test_undo_import_keeps_a_logical_input_that_has_actions: a made Logical Device input
    // that has actions now stays, and the answer says so; one without actions goes and its
    // file is saved.
    struct Logical {
        gone: Mutex<Vec<i64>>,
        saved: Mutex<u32>,
    }
    impl PackWorld for Logical {
        fn logical_by_uid(&self, _: &str) -> bool {
            false
        }
        fn logical_exists(&self, _: InputType, _: i64) -> bool {
            false
        }
        fn logical_create(
            &self,
            _: InputType,
            _: i64,
            _: Option<&str>,
        ) -> Result<(String, i64), String> {
            Err("no".into())
        }
        fn logical_remove(&self, _: &str) {}
        fn logical_save(&self) -> Result<(), String> {
            *lock(&self.saved) += 1;
            Ok(())
        }
        fn osc_resolve(
            &self,
            _: Option<&str>,
            _: InputType,
            _: i64,
        ) -> (Option<OscIdent>, Option<String>) {
            (None, None)
        }
        fn osc_create(&self, _: &Doc) -> Option<String> {
            None
        }
        fn osc_save(&self) -> Result<(), String> {
            Ok(())
        }
        fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
            let n: i64 = uid.strip_prefix("L")?.parse().ok()?;
            Some((InputType::JoystickButton, n))
        }
        fn logical_delete(&self, _: InputType, number: i64) {
            lock(&self.gone).push(number);
        }
        fn osc_row_of_uid(&self, _: &str) -> Option<(OscIdent, String)> {
            None
        }
        fn osc_delete(&self, _: &str) {}
        fn osc_targets(&self) -> Vec<Doc> {
            Vec::new()
        }
        fn osc_target_add(&self, _: &Doc) -> Result<(), String> {
            Err("no".into())
        }
        fn osc_target_remove(&self, _: &str) {}
        fn vjoy_driver_problem(&self) -> (String, String) {
            (String::new(), String::new())
        }
        fn vjoy_exists(&self, _: i64) -> bool {
            true
        }
        fn xbox_driver_problem(&self) -> (String, String) {
            (String::new(), String::new())
        }
        fn key_label(&self, ident: &str) -> String {
            ident.to_owned()
        }
    }
    let logical_device = "f0af472f-8e17-493b-a1eb-7333ee8543f2";
    let text = format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library>{WIRE_ACTION}{WIRE_CHILD}</library><inputs>{}</inputs></profile>",
        input_block("button", 7, "Default", logical_device)
    );
    let mut profile = ProfileModel::load(&text, None, &LoadContext::default()).unwrap();
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let world = Logical {
        gone: Mutex::new(Vec::new()),
        saved: Mutex::new(0),
    };
    let mut undo = ImportUndo::new();
    undo.record(
        Vec::new(),
        Some(WiresUndo {
            uid: "97b77b40-07d8-11f0-8028-444553540000".into(),
            logical: vec!["L7".into(), "L8".into()],
            ..WiresUndo::default()
        }),
        "p",
    );
    // Button 7 has actions now: it stays and is named; Button 8 has none: it goes, and
    // the Logical Device's file is saved.
    let out = undo.undo_import(false, &store, &world, Some(("p", &mut profile)));
    assert!(out.ok && out.logical_changed);
    assert_eq!(*lock(&world.gone), vec![8]);
    assert_eq!(*lock(&world.saved), 1);
    assert_eq!(
        out.report,
        "Restored the device as it was before the import.\nThese stay on the Logical Device because they have actions now: Button 7."
    );
}

#[test]
fn driver_notes_use_the_output_modules_words() {
    // test_the_xbox_driver_is_checked_when_wires_send_to_xbox.
    let world = FakeWorld {
        xbox_problem: ("ViGEmBus isn't installed.".into(), "Install it.".into()),
        ..FakeWorld::default()
    };
    let xbox = r#"<action id="a" type="map-to-xbox"></action>"#.to_owned();
    let vjoy = r#"<action id="b" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property></action>"#.to_owned();
    let (devices, uses_xbox) = needs(&[xbox, vjoy]).unwrap();
    assert_eq!(devices, BTreeSet::from([1]));
    assert!(uses_xbox);
    assert_eq!(
        driver_notes(&world, &devices, true),
        vec!["ViGEmBus isn't installed. Actions that send to Xbox won't work. Install it."]
    );
    assert!(driver_notes(&world, &BTreeSet::new(), false).is_empty());
    // Several vJoy devices missing: plural verb, names in order.
    let world = FakeWorld {
        vjoy_absent: vec![2, 3],
        ..FakeWorld::default()
    };
    assert_eq!(
        driver_notes(&world, &BTreeSet::from([1, 2, 3]), false),
        vec![
            "vJoy 2, vJoy 3 aren't set up in the vJoy driver, so actions that send to it won't \
             work. Add it in Tools › Drivers."
        ]
    );
    // A block that is not XML is an error; describe says it can't read it.
    assert!(needs(&["<oops".to_owned()]).is_err());
}

#[test]
fn a_pack_that_cannot_be_described_says_why() {
    // test_a_newer_pack_is_refused (describe side) and test_old_zip_pack_is_not_read.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let newer = pack_bytes(&[
        (
            "gmap.json",
            &LABEL.replace("\"version\":1", "\"version\":9,\"app\":\"9.0.0\""),
        ),
        ("module.json", "{}"),
    ]);
    let (_d, path) = write_pack_file(&newer);
    assert_eq!(
        importer.describe(&path).unwrap_err(),
        "This file was made by a newer Gremlin-Platforms (version 9.0.0). Update the program \
         to import it."
    );
    let preview = importer
        .preview_import(&path, "Right stick", &selection(&["in.checks"]), "", None)
        .unwrap();
    assert_eq!(preview["ok"], Value::Bool(false));
    let (_d2, junk) = write_pack_file(b"not a zip");
    assert_eq!(
        importer.describe(&junk).unwrap_err(),
        "This isn't a device file."
    );
    let missing = importer.describe("no/such/file.gmap").unwrap_err();
    assert_eq!(
        missing,
        "This file can't be read. Check that it's the right file and try again."
    );
}

/// 08 gap #22 (user 2026-12-21, questions 33 e, 37 a, 39 a): Module Setup's "Import from" and
/// Export / Import Device keep their Undo in one book, each window in its own slot. A Module
/// Setup import and then a Device Pack import onto the same device: Module Setup's Undo stays
/// offered but asks first while the pack's file is there (nothing is overwritten silently);
/// Restore Import undoes the pack import only (the module file holds what Module Setup wrote);
/// then Module Setup's Undo puts its own previous file back. (Old code: the two were separate
/// owners, `ModuleImport` and `ImportUndo`, and the book had no Module Setup slots, so this
/// does not compile on it; its Undo overwrote the pack's file without asking.)
#[test]
fn one_book_keeps_module_setups_undo_beside_restore_import() {
    use crate::import_undo::{ModuleUndone, PackFiles};
    let g = golden!("und1");
    let want: Value = serde_json::from_str(g.json).unwrap();
    let dir = Dir::new();
    for (rel, bytes) in b64(&want["files_before"]) {
        let path = dir.0.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(g.input, next);
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let module = store.module_file("Right stick", "");
    let original = fs::read(&module).unwrap();
    // Module Setup's "Import from" onto Right stick (what it wrote: still a module file).
    let mut from_module_setup = original.clone();
    from_module_setup.push(b' ');
    fs::write(&module, &from_module_setup).unwrap();
    let mut undo = ImportUndo::new();
    undo.record_module(
        "Right stick",
        "",
        "Configure Module",
        vec![(module.clone(), Some(original.clone()))],
        None,
    );
    // Then Export / Import Device onto the same device.
    let (out, can) = importer.apply_recorded(
        &mut undo,
        "profile-1",
        g.pack,
        "Right stick",
        &selection_for(&ALL_ITEMS, &[]),
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok && can, "{}", out.error);
    assert!(undo.can_undo());
    assert!(undo.can_undo_module("Right stick", "", "Configure Module"));
    let after_pack = fs::read(&module).unwrap();
    assert_ne!(after_pack, from_module_setup);
    // Module Setup's Undo asks first: the pack wrote the file since.
    let (key, record) = undo
        .module_record("Right stick", "", "Configure Module")
        .unwrap();
    assert_eq!(
        ImportUndo::undo_module(&record, &PackFiles(&store), false),
        ModuleUndone::Ask(format!(
            "These files changed after the import: {}. Undo discards those changes.",
            shown_path(&module)
        ))
    );
    assert_eq!(fs::read(&module).unwrap(), after_pack);
    // Restore Import undoes the pack import only.
    let restored = undo.undo_import(false, &store, &world, Some(("profile-1", &mut profile)));
    assert!(restored.ok, "{}", restored.error);
    assert!(!undo.can_undo());
    assert_eq!(fs::read(&module).unwrap(), from_module_setup);
    assert!(undo.can_undo_module("Right stick", "", "Configure Module"));
    // Module Setup's Undo now puts its own previous file back, without a question.
    assert_eq!(
        ImportUndo::undo_module(&record, &PackFiles(&store), false),
        ModuleUndone::Done {
            was_new: false,
            notes: Vec::new()
        }
    );
    undo.forget_module(&key);
    assert_eq!(fs::read(&module).unwrap(), original);
    assert!(!undo.can_undo_module("", "", "Configure Module"));
}
