// SPDX-License-Identifier: GPL-3.0-only

//! Tests: search, tidy, size, settings, seen, last change.

use super::*;

#[test]
fn search_matches_names_contents_profiles_modes_vjoy_and_reasons() {
    // test_device_library_LS_store::
    //   test_search_matches_names_contents_profiles_modes_vjoy_and_reasons
    let f = fx();
    f.module(NAME, GUID);
    let mut saved = draft("Flight", "user", true, "");
    saved.holds = vec!["setup".into(), "bindings".into(), "calibration".into()];
    saved.profiles =
        vec![json!({"name": "Default", "path": "p.xml", "modes": ["Combat"], "actions": 3})];
    saved.vjoys = serde_json::from_str(r#"{"2": 5}"#).unwrap();
    let saved = f.lib.keep_setups(NAME, GUID, &[saved], false, "Saved");
    f.clock.step(Duration::from_secs(1));
    let auto = f.lib.keep_setups(
        NAME,
        GUID,
        &[draft(
            "Autosave: before Swap with Bob",
            "autosave",
            false,
            "Autosave: before Swap with Bob",
        )],
        false,
        "t",
    );
    let device = f.first().key;
    let (s, a) = (saved.keys[0].clone(), auto.keys[0].clone());
    assert_eq!(f.lib.search("stick a"), std::slice::from_ref(&device));
    assert_eq!(f.lib.search("flight"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("vjoy 2"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("default"), [device.clone(), s.clone()]);
    assert_eq!(f.lib.search("combat"), [device.clone(), s.clone()]);
    // The autosave is newest, so it lists first.
    assert_eq!(
        f.lib.search("calibration"),
        [device.clone(), a.clone(), s.clone()]
    );
    assert_eq!(f.lib.search("swap with bob"), [device.clone(), a.clone()]);
    // Tags (01 S141): exactly what they say, all of them; the device may hold one and
    // its setup another.
    assert_eq!(f.lib.search("Combat\u{1}"), [device.clone(), s.clone()]);
    assert!(f.lib.search("Comba\u{1}").is_empty());
    assert_eq!(
        f.lib.search("Stick A\u{1}Combat\u{1}"),
        [device.clone(), s.clone()]
    );
    assert_eq!(f.lib.search("Stick A\u{1}swap"), [device, a]);
    assert!(f.lib.search("Combat\u{1}swap").is_empty());
    assert!(f.lib.search("nothing like it").is_empty());
    assert!(f.lib.search("   ").is_empty());
}

#[test]
fn tidy_lists_old_autosaves_and_empty_deleted_devices() {
    // test_device_library_LS_store::test_tidy_lists_old_autosaves_and_empty_deleted_devices
    let f = fx();
    f.module(NAME, GUID);
    let old = autosave(&f, "before Copy");
    let own = save(&f, "Mine");
    // Six months later.
    f.clock.step(Duration::from_secs(183 * 86_400));
    let new = autosave(&f, "before Copy");
    let preview = f.lib.tidy_preview(3);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].0, old.keys[0]);
    assert_eq!(preview[0].1, "Stick A › before Copy (2026-12-11)");
    assert_eq!(preview[0].2, u64::try_from(GMAP.len()).unwrap());
    assert!(f.lib.tidy_preview(12).is_empty());
    // The user's own setup is never tidied.
    let out = f.lib.tidy(&[old.keys[0].clone(), own.keys[0].clone()]);
    assert!(!out.warnings.is_empty());
    let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(keys, [new.keys[0].clone(), own.keys[0].clone()]);
    // A deleted device with no configurations is listed too.
    lock(&f.env).set_up.clear();
    f.lib.delete(&new.keys[0]);
    f.lib.delete(&own.keys[0]);
    let mut doc = f.lib.read();
    devices_mut(&mut doc)[0]["kind"] = json!("deleted");
    f.lib.save(&doc).ok().unwrap();
    let preview = f.lib.tidy_preview(3);
    assert_eq!(preview.len(), 1);
    assert_eq!(preview[0].0, f.first().key);
    let out = f.lib.tidy(&[preview[0].0.clone()]);
    assert_eq!(out.notes, ["1"]);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
}

#[test]
fn size_counts_only_the_librarys_own_files() {
    // test_size_counts_the_library_folder
    let f = fx();
    assert_eq!(f.lib.size_bytes(), 0);
    f.module(NAME, GUID);
    save(&f, "One");
    // Something else in the folder is not counted (Move… into Documents).
    f.lib
        .fs
        .write("Other things/notes.txt", b"hello hello")
        .unwrap();
    let own: u64 = f.lib.fs.size(LIST_NAME) + f.lib.fs.size("Stick A/One 2026-12-11 103000.gmap");
    assert!(own > u64::try_from(GMAP.len()).unwrap());
    assert_eq!(f.lib.size_bytes(), own);
}

#[test]
fn settings_default_and_change() {
    // test_settings_default_and_change
    let f = fx();
    let s = f.lib.settings();
    assert_eq!(s.keep, 10);
    assert_eq!(
        s.default_parts,
        ["setup", "device_map", "appearance", "bindings"]
    );
    let parts = vec![
        "bindings".to_owned(),
        "calibration".to_owned(),
        "nonsense".to_owned(),
    ];
    assert!(f.lib.set_settings(Some(4), Some(&parts)).ok);
    let s = f.lib.settings();
    assert_eq!(s.keep, 4);
    assert_eq!(s.default_parts, ["calibration", "bindings"]);
    assert!(f.lib.set_settings(Some(0), None).ok);
    assert_eq!(f.lib.settings().keep, 1);
    // A stored text number or a bad value reads as the old program's int() does.
    f.write_list(r#"{"settings": {"keep": "7"}, "devices": []}"#);
    assert_eq!(f.lib.settings().keep, 7);
    f.write_list(r#"{"settings": {"keep": "x", "default_parts": "no"}, "devices": []}"#);
    assert_eq!(f.lib.settings().keep, DEFAULT_KEEP);
    assert_eq!(f.lib.settings().default_parts.len(), 4);
}

#[test]
fn last_change_survives_a_reload() {
    // test_last_change_survives_a_reload
    let f = fx();
    assert!(f.lib.last_change().is_none());
    let keys = vec!["set-1".to_owned(), "set-2".to_owned()];
    f.lib.set_last_change(
        "swap",
        &keys,
        "Swap Stick A and Stick B",
        Some(json!({"a": [1, 2]})),
        false,
    );
    let doc: Value = serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
    assert_eq!(doc["lastChange"]["autosaves"], json!(["set-1", "set-2"]));
    let change = f.lib.last_change().unwrap();
    assert_eq!(change["op"], "swap");
    assert_eq!(change["label"], "Swap Stick A and Stick B");
    assert_eq!(change["at"], "2026-12-11T10:30:00");
    assert_eq!(change["undone"], false);
    assert_eq!(change["detail"], json!({"a": [1, 2]}));
}

#[test]
fn profile_renames_keep_the_newest_fifty_and_can_be_read_from_a_time() {
    // 10 S41: Undo follows a profile saved under another path.
    let f = fx();
    f.lib.note_profile_renamed("a", "a", "");
    assert!(
        f.lib.profile_renames_since("").is_empty(),
        "same path: no record"
    );
    for n in 0..MAX_PROFILE_RENAMES + 5 {
        f.lib
            .note_profile_renamed(&format!("a{n}"), &format!("a{}", n + 1), "");
    }
    let all = f.lib.profile_renames_since("");
    assert_eq!(all.len(), MAX_PROFILE_RENAMES);
    assert_eq!(all[0].from, "a5", "the oldest were dropped");
    f.clock.step(Duration::from_secs(60));
    f.lib.note_profile_renamed("x", "y", "");
    assert_eq!(
        f.lib.profile_renames_since("2026-12-11T10:30:30"),
        vec![ProfileRename {
            from: "x".to_owned(),
            to: "y".to_owned(),
            model: String::new(),
        }]
    );
    let doc: Value = serde_json::from_slice(&f.lib.fs.read(LIST_NAME).unwrap().unwrap()).unwrap();
    assert_eq!(
        doc["profileRenames"].as_array().unwrap().len(),
        MAX_PROFILE_RENAMES
    );
    assert_eq!(
        doc["profileRenames"][MAX_PROFILE_RENAMES - 1]["at"],
        "2026-12-11T10:31:00"
    );
}

#[test]
fn note_seen_keeps_when_without_adding_a_device() {
    let f = fx();
    f.lib.note_seen(&[
        "{aaaa-bbbb}".to_owned(),
        "AAAABBBB".to_owned(),
        String::new(),
    ]);
    let doc = f.lib.read();
    assert_eq!(doc["seen"], json!({"AAAABBBB": "2026-12-11T10:30:00"}));
    assert!(devices_of(&doc).is_empty());
    f.clock.step(Duration::from_secs(60));
    // A stick unplugged now: a record with that id shows when it was seen.
    f.add_records(vec![
        json!({"key": "dev-1", "name": "S", "guid": "{AAAABBBB}",
        "kind": "setup", "seen": "2020-01-01T00:00:00"}),
    ]);
    assert_eq!(f.row("dev-1").seen, "2026-12-11T10:30:00");
}

/// The Trace tab's last-seen time falls back to this for a stick the device history never saw
/// (01 S146 (3), tour T24). Does not compile on the old code: there was no `seen_at`, so only
/// the Library's own window could read the seen list. One call answers several sticks, in
/// their order, from one read of the file (review nit 2: the old `seen_at` took one guid and
/// read the file for each).
#[test]
fn seen_at_gives_when_the_library_last_saw_a_stick() {
    let f = fx();
    let seen = |guids: &[&str]| {
        f.lib
            .seen_at(&guids.iter().map(|g| g.to_string()).collect::<Vec<_>>())
    };
    assert_eq!(seen(&["{AAAA-BBBB}"]), [None]);
    assert!(seen(&[]).is_empty());
    f.lib.note_seen(&["AAAABBBB".to_owned()]);
    assert_eq!(
        seen(&["{aaaa-bbbb}"]),
        [Some("2026-12-11T10:30:00".to_owned())]
    );
    // A record's own time counts when it is the newer one.
    f.add_records(vec![
        json!({"key": "dev-2", "name": "T", "guid": "{CCCCDDDD}",
        "kind": "setup", "seen": "2026-12-12T08:00:00"}),
    ]);
    assert_eq!(
        seen(&["cccc-dddd", "", "{aaaa-bbbb}"]),
        [
            Some("2026-12-12T08:00:00".to_owned()),
            None,
            Some("2026-12-11T10:30:00".to_owned())
        ]
    );
}
