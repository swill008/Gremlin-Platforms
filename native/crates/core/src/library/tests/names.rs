// SPDX-License-Identifier: GPL-3.0-only

//! Tests: names (S7).

use super::*;

#[test]
fn renaming_a_set_up_device_renames_its_home_card() {
    // test_renaming_a_set_up_device_renames_its_home_card
    let f = fx();
    f.module(NAME, GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Left Stick").ok);
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
        "Left Stick"
    );
    assert_eq!(f.row(&key).name, "Left Stick");
    assert!(f.lib.describe(&key, "  The old one ").ok);
    assert_eq!(f.row(&key).description, "The old one");
    // A refused alias changes nothing.
    lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
    let out = f.lib.rename(&key, "Other");
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "A file is open elsewhere.")
    );
    assert_eq!(f.row(&key).name, "Left Stick");
}

#[test]
fn renaming_a_set_up_device_titles_history_with_the_old_name() {
    // Full check 2026-12-14 (3a): the alias was saved first, so the title read
    // "Renamed Ace Stick to Ace Stick".
    let f = fx();
    f.module("Test Stick", GUID);
    let key = f.first().key;
    let out = f.lib.rename(&key, "Ace Stick");
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.titles,
        ["Renamed Test Stick to Ace Stick in the Device Library"]
    );
}

#[test]
fn a_record_made_by_a_rename_holds_the_id_in_the_one_stored_form() {
    // Full check 2026-12-14 (5a): the list held "7E57...01" and
    // "7E570002-0002-...". One form: upper case, no braces, no dashes.
    let f = fx();
    f.module(NAME, "7E570002-0002-7E57-7E57-000000000002");
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Ace Stick").ok);
    let doc = f.lib.read();
    let guids: Vec<String> = devices_of(&doc).iter().map(|r| st(r, "guid")).collect();
    assert_eq!(guids, ["7E57000200027E577E57000000000002"]);
    assert_eq!(f.row(&key).guid, "7E57000200027E577E57000000000002");
}

#[test]
fn an_empty_name_is_refused() {
    // test_an_empty_name_is_refused
    let f = fx();
    f.module(NAME, GUID);
    let out = f.lib.rename(&f.first().key, "  ");
    assert_eq!((out.ok, out.error.as_str()), (false, "Type a name."));
}

#[test]
fn renaming_a_device_with_no_card_changes_its_record() {
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let out = f.lib.rename(&key, "  Big   Stick ");
    assert!(out.ok, "{}", out.error);
    assert_eq!(f.row(&key).name, "Big Stick");
    assert_eq!(
        out.titles,
        ["Renamed Stick Größe 日本 to Big Stick in the Device Library"]
    );
    let gone = f.lib.rename("dev-nope", "X");
    assert!(!gone.ok);
    assert_eq!(gone.error, "That's no longer in the Device Library.");
}

#[test]
fn renaming_a_library_only_device_saves_the_users_name() {
    // Spec 10 S7/S67, gap RENAME-LIBRARY-ONLY. The golden list's device is only in
    // the Library: not connected, no module file. Old code called set_alias only
    // for a connected device or one with a module, so no alias was saved and Home,
    // Search and Health kept the old name.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    assert!(!guid.is_empty());
    assert!(lock(&f.env).aliases.is_empty());
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(&guid)).unwrap(),
        "Big Stick"
    );
    // A refused alias changes nothing, here too.
    lock(&f.env).alias_refusal = "A file is open elsewhere.".into();
    let out = f.lib.rename(&key, "Other");
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "A file is open elsewhere.")
    );
    assert_eq!(f.row(&key).name, "Big Stick");
}

#[test]
fn undo_of_a_rename_puts_the_old_name_back_and_redo_renames_again() {
    // Spec 10 S67a (D-UNDO-RENAME). Old code: the rename's History entry held only the
    // list, so its Restore ("before", as Edit > Undo runs it) took the record back and
    // left the user's name (and with it the folder and device.json) on the new name.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    let old = f.first().name;
    assert!(!guid.is_empty());
    let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert!(f.lib.rename(&key, "Epsilon Stick").ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
    lock(&f.env).alias_calls.clear();
    let kept = KeptMap(HashMap::new());
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    // The old name first (the folder and device.json follow it through the one
    // rename owner), then the user's name removed: there was none.
    assert_eq!(
        lock(&f.env).alias_calls,
        [(guid.clone(), old.clone()), (guid.clone(), String::new())]
    );
    assert_eq!(alias(), None);
    assert_eq!(f.row(&key).name, old);
    // The undo's own entry carries the name too.
    let undone = lock(&rec.0).last().cloned().unwrap();
    assert_eq!(undone["after"]["name"]["name"], json!(old));
    // Redo renames again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias().as_deref(), Some("Epsilon Stick"));
    assert_eq!(f.row(&key).name, "Epsilon Stick");
    // A refused folder rename puts nothing back, in the rename's own words.
    lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert_eq!(
        (ok, text.as_str()),
        (false, "The folder X could not be renamed to Y.")
    );
    assert_eq!(f.row(&key).name, "Epsilon Stick");
}

#[test]
fn undo_of_a_rename_gives_back_the_users_old_name() {
    // Spec 10 S67a: a device that had a user's name gets it back.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.lib.rename(&key, "Epsilon Stick").ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    let (ok, text) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok, "{text}");
    let alias = lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert_eq!(alias.as_deref(), Some("Big Stick"));
    assert_eq!(f.row(&key).name, "Big Stick");
}

#[test]
fn reset_name_takes_the_users_name_off_a_plugged_in_device() {
    // Spec 10 S68 (D-NEW-RESET-NAME). Old code: no `reset_name`; the only way back
    // was typing the original name, which kept the user's name saved.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(f.row(&key).name, "Big Stick");
    let out = f.lib.reset_name(&key);
    assert!(out.ok, "{}", out.error);
    // The user's name is gone, the device and its Library record read its own name,
    // and History gets a line in the rename's style.
    assert!(lock(&f.env).aliases.is_empty());
    assert_eq!(f.row(&key).name, "Ace Stick");
    let doc = f.lib.read();
    assert_eq!(st(&devices_of(&doc)[0], "name"), "Ace Stick");
    assert_eq!(
        out.titles,
        ["Reset the name of Big Stick to Ace Stick in the Device Library"]
    );
    // The same path as a rename: the empty name went through `set_alias`.
    assert_eq!(
        lock(&f.env).alias_calls.last().cloned(),
        Some((stored_guid_key(GUID), String::new()))
    );
}

#[test]
fn reset_name_refused_by_the_folder_changes_nothing() {
    // Spec 10 S68 with S67 step 2 (03 S131). Old code: no `reset_name`.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    lock(&f.env).alias_refusal = "The folder X could not be renamed to Y.".into();
    let out = f.lib.reset_name(&key);
    assert_eq!(
        (out.ok, out.error.as_str()),
        (false, "The folder X could not be renamed to Y.")
    );
    assert_eq!(
        lock(&f.env).aliases.get(&stored_guid_key(GUID)).unwrap(),
        "Big Stick"
    );
    assert_eq!(f.row(&key).name, "Big Stick");
    assert!(f.row(&key).renamed);
}

#[test]
fn reset_name_of_a_device_with_no_name_of_the_users_is_refused() {
    // Spec 10 S68: the menu shows it only for a renamed device; the owner agrees.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    let out = f.lib.reset_name(&key);
    assert!(!out.ok);
    assert_eq!(f.row(&key).name, "Ace Stick");
}

#[test]
fn reset_name_of_an_unplugged_device_takes_the_next_name_the_rule_finds() {
    // Spec 10 S68. The golden list's device is only in the Library: its own name
    // is the record's. Old code: no `reset_name`.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let own = f.first().name;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert_eq!(f.row(&key).name, "Big Stick");
    let out = f.lib.reset_name(&key);
    assert!(out.ok, "{}", out.error);
    assert!(lock(&f.env).aliases.is_empty());
    assert_eq!(f.row(&key).name, own);
    // Its folder has only the user's name left, so it takes its own name first.
    let calls: Vec<String> = lock(&f.env)
        .alias_calls
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    assert_eq!(calls, ["Big Stick", own.as_str(), ""]);
}

#[test]
fn undo_of_a_reset_gives_the_users_name_back() {
    // Spec 10 S68 with S67a: Undo works as a rename's does. Old code: no entry.
    let f = fx();
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    f.write_list(GOLDEN_LIST);
    let key = f.first().key;
    let guid = f.first().guid;
    let own = f.first().name;
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.lib.reset_name(&key).ok);
    let entry = lock(&rec.0).last().cloned().unwrap();
    let alias = || lock(&f.env).aliases.get(&stored_guid_key(&guid)).cloned();
    assert_eq!(alias(), None);
    let kept = KeptMap(HashMap::new());
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias().as_deref(), Some("Big Stick"));
    assert_eq!(f.row(&key).name, "Big Stick");
    // Redo resets again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok, "{text}");
    assert_eq!(alias(), None);
    assert_eq!(f.row(&key).name, own);
}

#[test]
fn the_row_says_renamed_only_for_a_device_with_the_users_name() {
    // Spec 10 S68: the menu entry's flag comes from the one owner of aliases.
    // Old code: `DeviceRow` had no such flag.
    let f = fx();
    f.plug("Ace Stick", GUID);
    let key = f.first().key;
    assert!(!f.row(&key).renamed);
    assert_eq!(
        crate::library_json::device_json(&f.row(&key))["renamed"],
        json!(false)
    );
    assert!(f.lib.rename(&key, "Big Stick").ok);
    assert!(f.row(&key).renamed);
    assert_eq!(
        crate::library_json::device_json(&f.row(&key))["renamed"],
        json!(true)
    );
    assert!(f.lib.reset_name(&key).ok);
    assert!(!f.row(&key).renamed);
}

#[test]
fn own_name_finds_the_module_files_name_by_id() {
    let f = fx();
    assert_eq!(f.lib.own_name("  Home   Name ", ""), "Home Name");
    assert_eq!(f.lib.own_name("Alias", GUID), "Alias");
    f.write_list(GOLDEN_LIST);
    let golden = "{6C3D1E20-1111-2222-3333-444455556666}";
    assert_eq!(f.lib.own_name("Alias", golden), "Stick Größe 日本");
    f.plug("Plugged Name", GUID);
    assert_eq!(f.lib.own_name("Alias", GUID), "Plugged Name");
    f.module("Module Name", GUID);
    assert_eq!(f.lib.own_name("Alias", GUID), "Module Name");
}
