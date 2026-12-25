// SPDX-License-Identifier: GPL-3.0-only

//! Importing a pack as a new device: folder, name, peek and XML error words.

use super::*;
use std::fs;

/// Imports a pack as a new device and compares everything with the saved answers: the files,
/// the folders and the profile after the import (`profile_after`) and after Restore Import
/// (`profile_undone`).
fn run_new(
    name: &'static str,
    items: &[&str],
    taken: bool,
    saved: (&str, &[u8], &[u8]),
    profile_after: &[u8],
    profile_undone: &[u8],
) {
    let (json, pack, input) = saved;
    let want: Value = serde_json::from_str(json).unwrap();
    let dir = Dir::new();
    if taken {
        let other = dir.0.join("Left stick");
        fs::create_dir_all(&other).unwrap();
        fs::write(
            other.join("device.json"),
            "{\n  \"format\": 1,\n  \"id\": \"name:other\",\n  \"name\": \"Other\"\n}\n",
        )
        .unwrap();
    }
    let store = FakeStore::new(&dir.0);
    let world = FakeWorld::default();
    let (_n, next) = counter();
    let mut profile = load_profile(input, next);
    let importer = PackImport {
        store: &store,
        world: &world,
        places: Places::default(),
    };
    let (_pd, path) = write_pack_file(pack);
    let sel = selection_for(items, &[]);
    let w = &want["window"];
    same_json(
        &format!("{name} preview_new"),
        &Value::Object(
            importer
                .preview_new(&path, "", &sel, Some(&profile))
                .unwrap(),
        ),
        &w["preview_new"],
    );
    same_json(
        &format!("{name} describe"),
        &norm_urls(&Value::Object(importer.describe(&path).unwrap())),
        &w["describe"],
    );
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    let ans = &want["answer"];
    assert_eq!(
        out.ok,
        ans["ok"].as_bool().unwrap(),
        "{name}: {}",
        out.error
    );
    assert_eq!(out.report, ans["report"].as_str().unwrap());
    assert_eq!(out.device, ans["device"].as_str().unwrap());
    assert_eq!(folder, ans["folder"].as_str().unwrap());
    let got = tree_files(&dir.0);
    let wanted = b64(&want["files_after"]);
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{name}: files"
    );
    for (rel, bytes) in &wanted {
        same_text(&format!("{name} {rel}"), &got[rel], bytes);
    }
    let folders = |root: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(root)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(folders(&dir.0), strings(&want["folders_after"]));
    same_text(
        &format!("{name} profile"),
        &saved_bytes(&mut profile),
        profile_after,
    );
    assert_eq!(undo.can_undo(), want["can_undo"].as_bool().unwrap());
    // Restore Import removes the folder it made, the files and the wires.
    let undone = undo.undo_import(false, &store, &world, Some(("p", &mut profile)));
    assert!(undone.ok, "{name}: {}", undone.report);
    assert_eq!(undone.report, want["undone"]["report"].as_str().unwrap());
    let after = tree_files(&dir.0);
    let wanted = b64(&want["files_after_undo"]);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>(),
        "{name}: files after the undo"
    );
    assert_eq!(
        folders(&dir.0),
        strings(&want["folders_after_undo"]),
        "{name}: folders after the undo"
    );
    // The golden kept the device entry the import added; this program takes it out (W3f, the
    // lead's call, 08 S80): the golden minus that entry, on purpose.
    same_text(
        &format!("{name} profile undone"),
        &saved_bytes(&mut profile),
        &without_added_device(profile_undone),
    );
    // The import again, then once more: the device has a folder by its id now.
    let (again, _) = importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    assert!(again.ok, "{name}: {}", again.error);
    let (refused, none) =
        importer.import_as_new(&mut undo, "p", &path, "", &sel, Some(&mut profile));
    assert!(!refused.ok && none.is_empty());
    assert_eq!(refused.error, want["refused"]["error"].as_str().unwrap());
    assert_eq!(folders(&dir.0), strings(&want["folders_final"]));
}

#[test]
fn a_pack_imported_as_a_new_device_and_undone() {
    // test_import_as_new_device_and_undo, test_import_as_new_device_refused_when_its_id_has_a_folder.
    run_new(
        "new1",
        &["in.checks", "in.names", "in.calibration", "wire:Default"],
        false,
        (
            include_str!("../testdata/new1.json"),
            include_bytes!("../testdata/new1_pack.gmap"),
            include_bytes!("../testdata/new1_in.xml"),
        ),
        include_bytes!("../testdata/new1_profile.xml"),
        include_bytes!("../testdata/new1_undone.xml"),
    );
}

#[test]
fn a_new_device_whose_name_is_taken_gets_a_number() {
    // 03 S132: another device's folder holds the name, so the new one is "Left stick (2)".
    run_new(
        "new2",
        &["in.checks", "wire:Default"],
        true,
        (
            include_str!("../testdata/new2.json"),
            include_bytes!("../testdata/new2_pack.gmap"),
            include_bytes!("../testdata/new2_in.xml"),
        ),
        include_bytes!("../testdata/new2_profile.xml"),
        include_bytes!("../testdata/new2_undone.xml"),
    );
}

#[test]
fn a_pack_of_only_bindings_makes_no_folder_and_a_nothing_ticked_is_refused() {
    // device_zip.import_device: no "folder" part means no device folder; import_as_new
    // refuses an empty selection before it makes one.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let label = LABEL.replace(
        "\"parts\":[\"folder\",\"bindings\"]",
        "\"parts\":[\"bindings\"]",
    );
    let pack = pack_bytes(&[
        ("gmap.json", &label),
        ("bindings/wires.json", &simple_wires()),
    ]);
    let made = importer.import_device(
        &pack,
        "Left stick",
        "{97B77B40-07D8-11F0-8028-444553540000}",
        None,
    );
    assert_eq!(made.error, "");
    assert_eq!(made.key, "97B77B4007D811F08028444553540000");
    assert!(made.folder.is_none() && made.written.is_empty());
    assert!(tree_files(&dir.0).is_empty());
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &selection(&[]), None);
    assert_eq!(out.error, "Select at least one piece to import.");
    assert!(folder.is_empty() && !undo.can_undo());
    // No name in the file and none given.
    let (_d2, unnamed) = write_pack_file(&pack_bytes(&[
        ("gmap.json", &LABEL.replace("Left stick", "")),
        ("module.json", "{}"),
    ]));
    let (out, _) = importer.import_as_new(
        &mut undo,
        "p",
        &unnamed,
        "",
        &selection(&["in.checks"]),
        None,
    );
    assert_eq!(
        out.error,
        "This file has no device name, so it can't be imported."
    );
}

/// 03 S153: the new folder of a stick that isn't here waits for one of its kind: who made the
/// file, its name and the day. Not for a stick plugged in now, nor a device of the program.
/// Fails on the old code: `device.json` said nothing of the import.
#[test]
fn an_import_as_new_marks_the_folder_of_a_stick_that_is_not_here() {
    let label = LABEL.replace("\"parts\"", "\"madeBy\":\"Sam\",\"parts\"");
    let pack = pack_bytes(&[
        ("gmap.json", &label),
        ("module.json", SIMPLE_MODULE),
        ("bindings/wires.json", &simple_wires()),
    ]);
    let (_d, path) = write_pack_file(&pack);
    let import = |here: bool, kind: &str| -> Option<crate::imported_setup::Mark> {
        let dir = Dir::new();
        let mut store = FakeStore::new(&dir.0);
        let own = "97B77B40-07D8-11F0-8028-444553540000";
        if here {
            store.live[0].guid = own.to_owned();
        }
        store.kinds = [own.to_owned(), format!("{{{own}}}")]
            .map(|id| (id, kind.to_owned()))
            .into();
        let importer = PackImport::new(&store, &NoWorld);
        let mut undo = ImportUndo::new();
        let (out, folder) =
            importer.import_as_new(&mut undo, "p", &path, "", &selection(&["in.checks"]), None);
        assert!(out.ok, "{}", out.error);
        let home = dir.0.join(folder);
        let mark = crate::imported_setup::mark_of(&home);
        assert!(undo.undo_import(false, &store, &NoWorld, None).ok);
        assert!(!home.exists(), "Restore Import takes it with the folder");
        mark
    };
    let mark = import(false, "").expect("the mark");
    assert_eq!(
        (mark.from.as_str(), mark.file.as_str(), mark.at.as_str()),
        ("Sam", "pack.gmap", "2026-01-JAN")
    );
    assert_eq!(import(true, ""), None, "the stick is plugged in");
    assert_eq!(import(false, "keyboard"), None, "a device of the program");
}

#[test]
fn peek_says_which_device_the_file_goes_onto_at_first() {
    // 08 S59a: the file's own device when its id has a folder here, else the one device of its
    // name. Fails on the old code: it answered only whether the id has a folder, so a file from
    // another PC never found the stick here.
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let matched = |store: &FakeStore| {
        let importer = PackImport::new(store, &NoWorld);
        importer.describe(&path).unwrap()["match"].clone()
    };
    let row = |name: &str, guid: &str| serde_json::json!({"name": name, "guid": guid});
    assert_eq!(matched(&store), Value::Null, "no device of that name");
    // One plugged in and never set up; the spaces and the case of its name don't matter.
    let twin = |guid: &str, connected: bool| KnownDevice {
        name: "left  Stick".into(),
        guid: guid.into(),
        connected,
    };
    store.known = vec![twin(RIGHT, true)];
    assert_eq!(matched(&store), row("left  Stick", RIGHT));
    // One only the open profile remembers isn't here.
    store.known.push(twin(THIRD, false));
    assert_eq!(matched(&store), row("left  Stick", RIGHT));
    // Two of the name: the user picks.
    store.known[1].connected = true;
    assert_eq!(matched(&store), Value::Null);
    // The file's own id with a folder here wins, by its id.
    let folder = dir.0.join("Left stick");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("module.json"), "{}").unwrap();
    assert_eq!(
        matched(&store),
        Value::Null,
        "a folder without the id isn't it"
    );
    fs::write(
        folder.join("device.json"),
        "{\"format\":1,\"id\":\"97B77B4007D811F08028444553540000\",\"name\":\"Left stick\"}",
    )
    .unwrap();
    assert_eq!(
        matched(&store),
        row("Left stick", "{97B77B40-07D8-11F0-8028-444553540000}")
    );
}

#[test]
fn xml_errors_are_worded_as_elementtree_words_them() {
    // `_needs` raises ElementTree's ParseError for a wire action that is not XML, and the
    // window says "This file can't be read (<that text>)."
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../testdata/xml_errors.json")).unwrap();
    for case in cases {
        let text = case["text"].as_str().unwrap();
        let got = xml_error::parse_error_text(text);
        assert_eq!(got.as_deref(), case["error"].as_str(), "{text:?}");
    }
    let err = needs(&["<a></b>".to_owned()]).unwrap_err();
    assert_eq!(err, "mismatched tag: line 1, column 5");
}

#[test]
fn the_new_device_files_are_written_as_device_export() {
    // `device_zip.import_device` names "Device Export" in History (the apply after it
    // names the Device Pack's own, covered by the golden imports).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let made = importer.import_device(
        &simple_pack(SIMPLE_MODULE, &simple_wires()),
        "Left stick",
        "{97B77B40-07D8-11F0-8028-444553540000}",
        None,
    );
    assert_eq!(made.error, "");
    assert!(lock(&store.history)
        .iter()
        .any(|h| h.ends_with("module.json by Device Export")));
}

#[test]
fn a_later_apply_records_the_device_packs_who() {
    // `import_as_new` writes the folder as "Device Export" (import_device) and the selected
    // pieces as "Export / Import Device" (apply_zip).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let (_d, path) = write_pack_file(&simple_pack(SIMPLE_MODULE, &simple_wires()));
    let mut sel = selection(&["in.checks", "in.names"]);
    sel.target_guid = "{97B77B40-07D8-11F0-8028-444553540000}".into();
    let mut undo = ImportUndo::new();
    let (out, folder) = importer.import_as_new(&mut undo, "p", &path, "", &sel, None);
    assert!(out.ok, "{}", out.error);
    assert_eq!(folder, "Left stick");
    let history = lock(&store.history).clone();
    assert!(
        history.contains(&"replace Left stick/module.json by Export / Import Device".to_owned()),
        "{history:?}"
    );
}

#[test]
fn preview_fails_where_python_raises_and_answers_where_python_answers() {
    // A pack that can't be read is an `{ok: false}` answer; only an exception (an action
    // block that is not XML, from `_needs`) is an `Err`, with the exception's text.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let importer = PackImport::new(&store, &NoWorld);
    let (_d, junk) = write_pack_file(b"not a zip");
    let answer = importer
        .preview_import(&junk, "Right stick", &selection(&["in.checks"]), "", None)
        .unwrap();
    assert_eq!(answer["ok"], Value::Bool(false));
    assert_eq!(answer["error"], Value::from("This isn't a device file."));
    assert_eq!(
        needs(&["<a></b>".to_owned()]).unwrap_err(),
        "mismatched tag: line 1, column 5"
    );
}

#[test]
fn an_import_that_changes_nothing_is_found_before_it_is_asked() {
    // Gripe 11: the file's selected pieces already are on the device, whatever the file's
    // name; the window then shows "Import Ignored" instead of the Replace question.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let first = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(first["unchanged"], Value::Bool(false), "{first:?}");
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    // The same file again, and a copy of it under another name: nothing would change.
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    let (_d2, copy) = write_pack_file(&bytes);
    let other = imp
        .preview_import(&copy, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(other["unchanged"], Value::Bool(true), "{other:?}");
    // A file that selects a button the device doesn't have yet is a change.
    let wider = module.replace("[1,2]", "[1,2,3]");
    let (_d3, wide) = write_pack_file(&pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", &wider),
    ]));
    let changed = imp
        .preview_import(&wide, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}

#[test]
fn as_a_new_device_an_identical_file_is_never_ignored() {
    // Gripe 11: "As a new device" makes a new folder, so a file the existing device already
    // holds is not "Import Ignored" there (old code: preview_new answered unchanged = true).
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[("gmap.json", LABEL), ("module.json", module)]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    let existing = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(existing["unchanged"], Value::Bool(true), "{existing:?}");
    let mut as_new = selection(&["in.checks"]);
    as_new.target_guid = RIGHT.into();
    let new = imp
        .preview_new(&path, "Right stick", &as_new, None)
        .unwrap();
    assert_eq!(new["unchanged"], Value::Bool(false), "{new:?}");
}

#[test]
fn a_file_with_wires_imported_twice_changes_nothing_the_second_time() {
    // Gripe 11 with actions selected: the profile after the import is what the file makes of
    // it, so the same file again changes nothing; a changed or an added action does.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = simple_pack(SIMPLE_MODULE, &simple_wires());
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let first = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(first["unchanged"], Value::Bool(false), "{first:?}");
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    // The window opened from the menu passes the device's name only, no id.
    let by_name = imp
        .preview_import(&path, "Right stick", &sel, "", Some(&profile))
        .unwrap();
    assert_eq!(by_name["unchanged"], Value::Bool(true), "{by_name:?}");
    // The preview worked on a copy: the open profile is as it was.
    assert_eq!(profile.inputs().filter(|i| i.device_id == mine).count(), 1);
    // The user adds an action on another input of the device: the import would replace it.
    let extra = [
        WIRE_ACTION
            .replace("1111", "3333")
            .replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
        WIRE_CHILD.replace("2222-4222-8222-222222222222", "2222-4222-8222-333333333333"),
    ];
    profile
        .add_inputs(
            mine,
            &[input_block("button", 2, "Default", mine)],
            &extra,
            // Its input links to the box the import added, as it is.
            &HashSet::from(["11111111-1111-4111-8111-111111111111".to_owned()]),
        )
        .unwrap();
    let added = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(added["unchanged"], Value::Bool(false), "{added:?}");
}

#[test]
fn a_changed_action_makes_the_same_file_ask_again() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = simple_pack(SIMPLE_MODULE, &simple_wires());
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The user replaces the imported input's action with another one.
    let key: Vec<_> = profile
        .inputs()
        .filter(|i| i.device_id == mine)
        .map(key_of)
        .collect();
    profile.drop_inputs(mine, &key);
    let other = [
        WIRE_ACTION.to_owned(),
        WIRE_CHILD.replace("<value>2</value>", "<value>3</value>"),
    ];
    profile
        .add_inputs(
            mine,
            &[input_block("button", 1, "Default", mine)],
            &other,
            &HashSet::new(),
        )
        .unwrap();
    let changed = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&profile))
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}
