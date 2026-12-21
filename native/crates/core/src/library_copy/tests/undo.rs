// SPDX-License-Identifier: GPL-3.0-only

//! Undo and Redo, also after Save Profile As (10 S41, LIB-UNDO-SAVE-AS).

use super::*;

#[test]
fn undo_with_nothing_to_undo_and_with_a_gone_autosave() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    assert_eq!(rig.copier().undo_last().error, "There's nothing to undo.");
    lib.set_last_change("copy", &["set-nope".to_owned()], "x", None, false);
    assert_eq!(
        rig.copier().undo_last().error,
        "An autosave this needs is no longer in the Device Library, so nothing was put back."
    );
}

#[test]
fn undo_puts_the_module_file_back_exactly_and_flips_the_redo_flag() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let there = write(&dir, "there.xml", XML.as_bytes());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before Copy from X",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        &[there],
    );
    lib.set_last_change(
        "copy",
        std::slice::from_ref(&key),
        "Copy X to Stick A",
        None,
        false,
    );
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    // Its own autosave first.
    assert_eq!(rig.build.calls()[0].reason, "Autosave: before Undo");
    assert_eq!(rig.build.calls()[0].trigger, "copy");
    // The module file exactly as the pack kept it, and the picture beside it.
    let module = lock(&rig.sticks.modules).get("Stick A").cloned().unwrap();
    assert_eq!(module, exact_module_bytes(GMAP, "module.json").unwrap());
    assert_eq!(
        lock(&rig.sticks.pictures)
            .get("Stick A/pictures/photo.png")
            .cloned()
            .unwrap(),
        exact_folder_files(GMAP)["pictures/photo.png"]
    );
    assert!(r
        .notes
        .contains(&"Restored Stick A's module file.".to_owned()));
    // The bindings: every pack mode into the profile it came from.
    assert!(rig
        .packs
        .applied()
        .iter()
        .any(|a| a.items == vec!["wire:Default", "wire:Landing"] && a.profile));
    // Undo is a change too: the Edit item reads Redo.
    let last = lib.last_change().unwrap();
    assert_eq!(last["label"], "Copy X to Stick A");
    assert_eq!(last["undone"], true);
    assert_ne!(last["autosaves"], serde_json::json!([key]));
}

#[test]
fn undo_removes_a_module_file_the_stick_did_not_have() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    lock(&rig.sticks.modules).insert("Stick A".to_owned(), b"{}".to_vec());
    let key = keep(
        &lib,
        "Stick A",
        A,
        "Autosave: before X",
        true,
        &["bindings"],
        Some(&["setup"]),
        "",
        &[],
    );
    lib.set_last_change("copy", &[key], "X", None, false);
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert!(!lock(&rig.sticks.modules).contains_key("Stick A"));
    assert!(r
        .notes
        .contains(&"Removed Stick A's module file, because it had none before.".to_owned()));
}

/// The (type, id) of each of a device's inputs in a saved profile.
fn where_of(bytes: &[u8], device: &str) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(bytes);
    let model = ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &LoadContext::default(),
    )
    .unwrap();
    let mut v: Vec<(String, String)> = model
        .inputs()
        .filter(|i| i.device_id == device)
        .map(|i| (i.input_type.clone(), i.input_id.clone()))
        .collect();
    v.sort();
    v
}

#[test]
fn undo_of_a_swap_swaps_the_bindings_back_with_the_recorded_controls() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let has_a: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5].into()),
        ("axis".to_owned(), [1, 2, 3].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let has_b: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    // The profile as the swap left it: swapped here the way the Swap code does.
    let path = write(&dir, "sw.xml", XML.as_bytes());
    let swapped = rig
        .profiles
        .batch(std::slice::from_ref(&path), "swap", &mut |p, _| {
            p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
                .unwrap();
            BatchAnswer::done()
        });
    assert_eq!(swapped.changed.len(), 1);
    let before = where_of(XML.as_bytes(), LEFT_ID);
    assert_ne!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
    let k1 = keep(
        &lib,
        "Left stick",
        LEFT_ID,
        "Autosave: before Swap with Right stick",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    let k2 = keep(
        &lib,
        "Right stick",
        RIGHT_ID,
        "Autosave: before Swap with Left stick",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    let detail = serde_json::json!({
        "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
        "parts": ["bindings"], "profiles": [path],
        "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
    });
    lib.set_last_change(
        "swap",
        &[k1, k2],
        "Swap Left stick with Right stick",
        Some(detail),
        false,
    );
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    // As the old program: the batch's notes aren't part of the answer, the changed profile is.
    assert_eq!(r.changed, vec![path.clone()]);
    assert_eq!(where_of(&fs::read(&path).unwrap(), LEFT_ID), before);
    // Both sticks autosaved first, and the redo detail names only the profile put back.
    let calls = rig.build.calls();
    assert_eq!(
        calls.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>(),
        vec!["Autosave: before Undo"; 2]
    );
    let last = lib.last_change().unwrap();
    assert_eq!(last["op"], "swap");
    assert_eq!(last["undone"], true);
    assert_eq!(last["detail"]["profiles"], serde_json::json!([path]));
}

/// A Copy or Change vJoy Output (`op`) of Stick A over `profiles`, as the last change.
fn kept_change(lib: &Library, op: &str, profiles: &[String]) -> String {
    let key = keep(
        lib,
        "Stick A",
        A,
        "Autosave: before X",
        true,
        &["setup", "bindings"],
        Some(&["setup", "bindings"]),
        "module.json",
        profiles,
    );
    lib.set_last_change(op, std::slice::from_ref(&key), "X to Stick A", None, false);
    key
}

/// A Swap of Left and Right as it stands after it ran over `files` (swapped here the
/// way the Swap code does); the change records only the first file, as the profile that
/// was open. Returns the bindings before the swap.
fn swapped_change(lib: &Library, rig: &Rig, files: &[String]) -> Vec<(String, String)> {
    let has_a: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5].into()),
        ("axis".to_owned(), [1, 2, 3].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let has_b: Controls = Controls::from([
        ("button".to_owned(), [1, 2, 3, 4, 5, 6].into()),
        ("axis".to_owned(), [1, 2].into()),
        ("hat".to_owned(), [1].into()),
    ]);
    let swapped = rig.profiles.batch(files, "swap", &mut |p, _| {
        p.swap_devices(LEFT_ID, RIGHT_ID, Some((&has_a, &has_b)))
            .unwrap();
        BatchAnswer::done()
    });
    assert_eq!(swapped.changed.len(), files.len());
    let mut keys = Vec::new();
    for (name, guid, other) in [
        ("Left stick", LEFT_ID, "Right stick"),
        ("Right stick", RIGHT_ID, "Left stick"),
    ] {
        keys.push(keep(
            lib,
            name,
            guid,
            &format!("Autosave: before Swap with {other}"),
            true,
            &["setup"],
            Some(&["setup"]),
            "",
            &[],
        ));
    }
    let detail = serde_json::json!({
        "first": ["Left stick", LEFT_ID], "second": ["Right stick", RIGHT_ID],
        "parts": ["bindings"], "profiles": [files[0]],
        "has": [{"button": [1,2,3,4,5], "axis": [1,2,3], "hat": [1]},
                {"button": [1,2,3,4,5,6], "axis": [1,2], "hat": [1]}],
    });
    lib.set_last_change(
        "swap",
        &keys,
        "Swap Left stick with Right stick",
        Some(detail),
        false,
    );
    where_of(XML.as_bytes(), LEFT_ID)
}

fn left_of(path: &str) -> Vec<(String, String)> {
    where_of(&fs::read(path).unwrap(), LEFT_ID)
}

#[test]
fn undo_of_a_swap_follows_the_profile_saved_under_another_name() {
    // Old code: Undo changed only the file the swap recorded; the open profile (saved
    // as another file since) kept the swap while the window said it was undone.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb) = (
        write(&dir, "sw.xml", XML.as_bytes()),
        write(&dir, "sw-after.xml", XML.as_bytes()),
    );
    let before = swapped_change(&lib, &rig, &[pa.clone(), pb.clone()]);
    let swapped = left_of(&pb);
    assert_ne!(swapped, before);
    // Save Profile As: the open profile is sw-after.xml now.
    assert!(lib.note_profile_renamed(&pa, &pb, "").ok);
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(left_of(&pa), before);
    assert_eq!(left_of(&pb), before, "the renamed profile is put back too");
    assert_eq!(r.changed, vec![pa.clone(), pb.clone()]);
    assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
    // The message names the profiles, as one builder says it.
    assert!(
        r.notes
            .contains(&"Bindings put back in sw and sw-after.".to_owned()),
        "{:?}",
        r.notes
    );
    // Undo's own autosave covers both, so Redo reaches both.
    for call in rig.build.calls() {
        assert_eq!(call.profiles, vec![pa.clone(), pb.clone()]);
    }
    // Redo (Undo of the Undo) swaps both again, each once.
    let again = rig.copier().undo_last();
    assert!(again.ok, "{}", again.error);
    assert_eq!(left_of(&pa), swapped);
    assert_eq!(left_of(&pb), swapped);
}

#[test]
fn undo_follows_a_chain_of_renames_and_skips_a_file_that_is_gone() {
    // Old code: only the first name was put back. b was never kept as a file.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb, pc) = (
        dir.path("sw.xml"),
        dir.path("sw-b.xml"),
        write(&dir, "sw-c.xml", XML.as_bytes()),
    );
    write(&dir, "sw.xml", XML.as_bytes());
    let before = swapped_change(&lib, &rig, &[pa.clone(), pc.clone()]);
    lib.note_profile_renamed(&pa, &pb, "");
    lib.note_profile_renamed(&pb, &pc, "");
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(left_of(&pa), before);
    assert_eq!(left_of(&pc), before);
    assert!(r.failed.is_empty() && r.warnings.is_empty(), "{r:?}");
    assert_eq!(r.changed, vec![pa, pc]);
    assert!(r
        .notes
        .contains(&"Bindings put back in sw and sw-c.".to_owned()));
}

#[test]
fn undo_follows_three_names_in_words_and_never_lists_a_name_twice() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let files: Vec<String> = ["sw.xml", "sw-b.xml", "sw-c.xml"]
        .iter()
        .map(|n| write(&dir, n, XML.as_bytes()))
        .collect();
    let before = swapped_change(&lib, &rig, &files);
    lib.note_profile_renamed(&files[0], &files[1], "");
    lib.note_profile_renamed(&files[1], &files[2], "");
    // A second record of the same rename adds nothing.
    lib.note_profile_renamed(&files[0], &files[1], "");
    let r = rig.copier().undo_last();
    assert!(r.ok, "{}", r.error);
    for f in &files {
        assert_eq!(left_of(f), before);
    }
    assert_eq!(r.changed, files);
    assert!(r
        .notes
        .contains(&"Bindings put back in sw, sw-b and sw-c.".to_owned()));
}

#[test]
fn undo_of_a_copy_and_of_change_output_follows_a_save_as() {
    // Old code: the batch and Undo's autosave listed only the path the autosave kept.
    for op in ["copy", "output"] {
        let dir = Dir::new();
        let lib = library(&dir, &[]);
        let rig = Rig::new(&lib);
        let (pa, pb) = (
            write(&dir, "a.xml", XML.as_bytes()),
            write(&dir, "b.xml", XML.as_bytes()),
        );
        kept_change(&lib, op, std::slice::from_ref(&pa));
        lib.note_profile_renamed(&pa, &pb, "");
        let spy = Spy::new(true);
        let r = rig.copier_over(&spy).undo_last();
        assert!(r.ok, "{op}: {}", r.error);
        assert_eq!(spy.batches(), vec![vec![pa.clone(), pb.clone()]], "{op}");
        assert_eq!(rig.build.calls()[0].profiles, vec![pa, pb], "{op}");
    }
}

#[test]
fn undo_after_a_first_save_goes_to_the_new_file_and_leaves_the_blank_name() {
    // Old code: "" was asked for, a file that never existed: a failure, the profile unchanged.
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let pb = write(&dir, "first.xml", XML.as_bytes());
    kept_change(&lib, "copy", &[String::new()]);
    lib.note_profile_renamed("", &pb, "");
    let spy = Spy::new(false);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pb.clone()]]);
    assert_eq!(rig.build.calls()[0].profiles, vec![pb]);
    // While "" is still the open, never-saved profile, it stays.
    let dir2 = Dir::new();
    let lib2 = library(&dir2, &[]);
    let rig2 = Rig::new(&lib2);
    let pb2 = write(&dir2, "first.xml", XML.as_bytes());
    kept_change(&lib2, "copy", &[String::new()]);
    lib2.note_profile_renamed("", &pb2, "");
    let spy2 = Spy::new(true);
    rig2.copier_over(&spy2).undo_last();
    assert_eq!(spy2.batches(), vec![vec![String::new(), pb2]]);
}

#[test]
fn only_renames_made_after_the_change_are_followed() {
    // Old code: none were. A rename before the change is another profile's history.
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, py, pz) = (
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "y.xml", XML.as_bytes()),
        write(&dir, "z.xml", XML.as_bytes()),
    );
    lib.note_profile_renamed(&pa, &py, "");
    clock.step(std::time::Duration::from_secs(10));
    kept_change(&lib, "copy", std::slice::from_ref(&pa));
    clock.step(std::time::Duration::from_secs(10));
    lib.note_profile_renamed(&pa, &pz, "");
    let spy = Spy::new(true);
    let r = rig.copier_over(&spy).undo_last();
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pa, pz]]);
}

#[test]
fn the_history_windows_copy_of_a_change_follows_the_records_too() {
    // The History window hands undo_change the change it kept; its "at" decides.
    let dir = Dir::new();
    let (lib, clock) = library_clocked(&dir, &[]);
    let rig = Rig::new(&lib);
    let (pa, pb) = (
        write(&dir, "a.xml", XML.as_bytes()),
        write(&dir, "b.xml", XML.as_bytes()),
    );
    kept_change(&lib, "copy", std::slice::from_ref(&pa));
    let kept = lib.last_change().unwrap();
    clock.step(std::time::Duration::from_secs(5));
    lib.note_profile_renamed(&pa, &pb, "");
    lib.set_last_change("copy", &["set-other".to_owned()], "newer", None, false);
    let spy = Spy::new(true);
    let r = rig.copier_over(&spy).undo_change(Some(&kept));
    assert!(r.ok, "{}", r.error);
    assert_eq!(spy.batches(), vec![vec![pa, pb]]);
}

#[test]
fn the_words_after_an_undo_name_the_profiles_or_say_none_could_be_changed() {
    let mut out = OpResult::good();
    out.changed = vec![
        String::new(),
        "C:\\p\\v2.xml".to_owned(),
        "C:\\q\\v2-after.xml".to_owned(),
    ];
    Copier::say_bindings(&mut out);
    assert_eq!(
        out.notes,
        vec!["Bindings put back in Untitled, v2 and v2-after."]
    );
    let mut one = OpResult::good();
    one.changed = vec!["C:\\p\\v2.xml".to_owned()];
    Copier::say_bindings(&mut one);
    assert_eq!(one.notes, vec!["Bindings put back in v2."]);
    let mut none = OpResult::good();
    none.failed = vec!["C:\\p\\v2.xml".to_owned()];
    Copier::say_bindings(&mut none);
    assert!(none.notes.is_empty());
    assert_eq!(
        none.warnings,
        vec!["No profile's bindings could be put back."]
    );
}

#[test]
fn a_rename_survives_a_restart_and_the_same_path_leaves_no_record() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    assert!(
        lib.note_profile_renamed("C:\\p\\a.xml", "C:\\p\\a.xml", "")
            .ok
    );
    assert!(lib.profile_renames_since("").is_empty());
    assert!(lib.note_profile_renamed("", "C:\\p\\a.xml", "").ok);
    let again = library(&dir, &[]);
    assert_eq!(
        again.profile_renames_since(""),
        vec![crate::library::ProfileRename {
            from: String::new(),
            to: "C:\\p\\a.xml".to_owned(),
            model: String::new(),
        }]
    );
}

#[test]
fn undo_of_a_swap_that_isnt_recorded_fully_is_refused() {
    let dir = Dir::new();
    let lib = library(&dir, &[]);
    let rig = Rig::new(&lib);
    let k1 = keep(
        &lib,
        "Left stick",
        LEFT_ID,
        "Autosave: x",
        true,
        &["setup"],
        Some(&["setup"]),
        "",
        &[],
    );
    lib.set_last_change(
        "swap",
        &[k1],
        "Swap",
        Some(serde_json::json!({"first": ["a"]})),
        false,
    );
    assert_eq!(
        rig.copier().undo_last().error,
        "The swap wasn't recorded completely, so it can't be undone and nothing was put back."
    );
}

#[test]
fn with_folder_adds_the_folder_exactly_and_names_the_module_file() {
    let head = PackMembers {
        members: vec![("gmap.json".to_owned(), b"{}".to_vec())],
    }
    .write()
    .unwrap();
    let files = vec![
        ("device.json".to_owned(), b"id".to_vec()),
        ("module.json".to_owned(), b"mod".to_vec()),
        ("pictures/a.png".to_owned(), b"png".to_vec()),
    ];
    let (bytes, exact) = with_folder(&head, &files).unwrap();
    assert_eq!(
        exact,
        Some(("exact/module.json".to_owned(), b"mod".to_vec()))
    );
    assert_eq!(exact_module_bytes(&bytes, "module.json").unwrap(), b"mod");
    let kept = exact_folder_files(&bytes);
    assert_eq!(
        kept.keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["device.json", "module.json", "pictures/a.png"]
    );
    // A folder with no module file gives none.
    assert_eq!(with_folder(&head, &files[..1]).unwrap().1, None);
    // The golden pack's own folder reads back the same way.
    assert_eq!(exact_folder_files(GMAP).len(), 3);
    assert!(with_folder(b"not a zip", &files).is_err());
}

#[test]
fn module_items_and_wire_items_follow_the_parts() {
    let ids: Vec<String> = parts(&[
        "in.checks",
        "in.layout",
        "pic:a.png",
        "in.logical",
        "in.mapview",
        "in.image",
    ]);
    assert_eq!(
        module_items(&ids, &parts(&["setup"]), false, false),
        vec!["in.checks"]
    );
    assert_eq!(
        module_items(&ids, &parts(&["device_map"]), false, false),
        vec!["in.layout", "pic:a.png"]
    );
    assert_eq!(
        module_items(&ids, &parts(&["device_map"]), true, false),
        vec![
            "in.layout",
            "pic:a.png",
            "in.logical",
            "in.mapview",
            "in.image"
        ]
    );
    assert_eq!(
        wire_items(&parts(&["A", "B"]), &parts(&["setup"]), None),
        Vec::<String>::new()
    );
    assert_eq!(
        wire_items(
            &parts(&["A", "B"]),
            &parts(&["bindings"]),
            Some(&parts(&["B"]))
        ),
        vec!["wire:B"]
    );
    assert_eq!(profile_name("C:\\x\\My profile.xml"), "My profile");
    assert_eq!(profile_name(""), "Untitled");
    assert!(uid("{97B77B40-07D8-11F0-8028-444553540000}").is_some());
    assert!(uid("nope").is_none());
}
