// SPDX-License-Identifier: GPL-3.0-only

//! Tests: several configurations of one device (S72-S82).

use super::*;

/// R7 (J2W8-LIB-IMPORT-TEXT): a file the Library can't read is refused in
/// `_read_pack`'s own words (and `_too_new`'s), for every kind of unreadable pack.
#[test]
fn an_unreadable_pack_is_refused_in_pythons_words() {
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
        "../../../../../../test/golden_files/library_import_text_expected.json"
    ))
    .unwrap();
    assert!(cases.len() >= 19);
    let mut bad = Vec::new();
    for case in &cases {
        let hex = case["hex"].as_str().unwrap();
        let data: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        let got = fx()
            .lib
            .import_pack("case.gmap", "case", &data, &ImportTexts::default());
        // Gripe 92: this golden pins the old program's words; the plain sentence stands in for the
        // part after "it can read." (a too-big file keeps its own sentence).
        let python = case["error"].as_str().unwrap();
        let want = match python.strip_prefix("case.gmap is not a device file (.gmap) it can read. ")
        {
            Some(rest) if rest.starts_with("This file is too big to read") => rest.to_owned(),
            Some(rest) => plain_read_reason(FileKind::DeviceFile, rest),
            None => python.to_owned(),
        };
        let want = want.as_str();
        if got.ok || got.error != want {
            bad.push(format!(
                "{}\n  Python {want}\n  Rust   {} (ok {})",
                case["name"], got.error, got.ok
            ));
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

fn active(setup: &str, profile: &str, bindings: &str) -> Active {
    Active {
        setup: setup.to_owned(),
        profile: profile.to_owned(),
        module: "m1".to_owned(),
        bindings: bindings.to_owned(),
        model: String::new(),
    }
}

/// A device file of "Stick A" with a name, a note, Made by and the date it was saved.
fn named_file(guid: &str) -> Vec<u8> {
    let mut pack = PackMembers::read(&device_file(guid)).unwrap();
    let mut head: Value = serde_json::from_slice(pack.get("gmap.json").unwrap()).unwrap();
    head["device"] = json!("Sam's stick");
    head["name"] = json!("  Combat   flight ");
    head["note"] = json!(" For the F-16.\n");
    head["madeBy"] = json!("Sam  W");
    head["savedAt"] = json!("2026-12-02T08:00:00");
    head["exportedAt"] = json!("2026-12-05T09:00:00");
    pack.members[0].1 = head.to_string().into_bytes();
    pack.write().unwrap()
}

/// S73. Old code refused "" and had no limit.
#[test]
fn a_configuration_can_go_without_a_name_and_a_long_one_is_cut() {
    let f = fx();
    f.module(NAME, GUID);
    let mut unnamed = draft("", "user", true, "");
    unnamed.description = " Two lines\nof text ".to_owned();
    unnamed.made_by = "Alex".to_owned();
    unnamed.made = "2026-12-05T08:00:00".to_owned();
    let out = f.lib.keep_setups(NAME, GUID, &[unnamed], false, "Saved");
    assert!(out.ok, "{}", out.error);
    assert!(out.paths[0].ends_with("Configuration 2026-12-11 103000.gmap"));
    let key = out.keys[0].clone();
    let row = f.first().setups[0].clone();
    assert_eq!((row.name.as_str(), row.made_by.as_str()), ("", "Alex"));
    assert_eq!(row.description, "Two lines\nof text");
    assert_eq!(row.created, "2026-12-11T10:30:00");
    assert_eq!(setup_title(&row), "2026-12-05");
    assert_eq!(f.lib.search("2026-12-05").last(), Some(&key));
    assert_eq!(f.lib.search("alex").last(), Some(&key));

    let out = f.lib.rename(&key, &"y".repeat(60));
    assert!(out.titles[0].starts_with("Renamed configuration 2026-12-05 to y"));
    assert_eq!(f.first().setups[0].name, "y".repeat(NAME_LIMIT));
    let out = f.lib.rename(&key, "  ");
    assert!(out.ok, "{}", out.error);
    assert!(out.titles[0].starts_with("Removed the name of configuration yyy"));
    assert_eq!(setup_title(&f.first().setups[0]), "2026-12-05");
    // A device always has a name.
    assert_eq!(f.lib.rename(&f.first().key, " ").error, "Type a name.");
}

/// S75. Old code took no name or description.
#[test]
fn an_autosaved_configuration_is_kept_under_the_name_and_description_typed() {
    let f = fx();
    f.module(NAME, GUID);
    let key = autosave(&f, "Autosave: before Swap").keys[0].clone();
    let out = f.lib.keep(&key, "Combat", "Works well");
    assert!(out.ok, "{}", out.error);
    let row = f.first().setups[0].clone();
    assert!(row.own);
    assert_eq!(row.name, "Combat");
    assert_eq!(row.description, "Works well");
    assert_eq!(st(row.history.last().unwrap(), "text"), "Kept as your own");
}

/// S81, S82. Old code had no active configuration: the limit, Tidy and Delete took it.
#[test]
fn the_active_configuration_is_marked_kept_by_the_limit_and_cleared_by_its_delete() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let first = autosave(&f, "one").keys[0].clone();
    let device = f.first().key;
    assert_eq!(f.first().active, None);
    let mark = active(&first, "C:/p/a.xml", "b1");
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    assert_eq!(f.first().active, Some(mark.clone()));
    // Nothing to change: nothing is written.
    f.fail_list.store(true, Ordering::SeqCst);
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    f.fail_list.store(false, Ordering::SeqCst);
    assert!(
        !f.lib
            .set_active(&device, Some(&active("set-nope", "", "")))
            .ok
    );
    assert!(f.lib.set_active("dev-nope", None).ok);

    f.clock.step(Duration::from_secs(183 * 86_400));
    autosave(&f, "two");
    f.clock.step(Duration::from_secs(1));
    let third = autosave(&f, "three").keys[0].clone();
    assert_eq!(setup_keys(&f), [third.clone(), first.clone()]);
    assert!(f.lib.tidy_preview(3).is_empty());
    assert!(!f.lib.tidy(std::slice::from_ref(&first)).warnings.is_empty());

    // Another one's delete leaves it; its own clears it; so does deleting them all.
    assert!(f.lib.delete(&third).ok);
    assert_eq!(f.first().active, Some(mark));
    assert!(f.lib.delete(&first).ok);
    assert!(!list_text(&f).contains("\"active\""));
    let again = save(&f, "Mine").keys[0].clone();
    assert!(f.lib.set_active(&device, Some(&active(&again, "", ""))).ok);
    assert!(f.lib.delete_saved_setups(&device).ok);
    assert!(!list_text(&f).contains("\"active\""));
}

/// S82. Old code left the stick's configuration active after its setup was deleted. The mark
/// goes in the same action, so History brings it back.
#[test]
fn deleting_a_sticks_setup_clears_the_active_one_and_history_brings_it_back() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let mark = active(&key, "C:/p/a.xml", "b1");
    assert!(f.lib.set_active(&f.first().key, Some(&mark)).ok);
    let before = list_text(&f);
    let gone = draft("Autosave: stick deleted", "autosave", false, "");
    assert!(f.lib.keep_setups(NAME, GUID, &[gone], true, "Deleted").ok);
    assert_eq!(f.first().active, None);
    let mut entry = Map::new();
    entry.insert("before".into(), json!({"text": before, "files": []}));
    entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
    let kept = KeptMap(HashMap::new());
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    assert_eq!(f.first().active, Some(mark));
}

/// S82. Old code kept no profile of an active configuration, so it was not followed.
#[test]
fn the_active_configurations_profile_follows_a_save_under_another_name() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let device = f.first().key;
    let profile = |f: &Fx| f.first().active.unwrap().profile;
    // A first save: the profile was never saved.
    assert!(f.lib.set_active(&device, Some(&active(&key, ".", "b1"))).ok);
    assert!(
        f.lib
            .note_profile_renamed("C:/p/other.xml", "C:/p/no.xml", "")
            .ok
    );
    assert_eq!(profile(&f), ".");
    assert!(f.lib.note_profile_renamed("", "C:/p/One.xml", "").ok);
    assert_eq!(profile(&f), "C:/p/One.xml");
    assert!(
        f.lib
            .note_profile_renamed("c:/P/one.xml", "C:/p/Two.xml", "")
            .ok
    );
    assert_eq!(profile(&f), "C:/p/Two.xml");
    // No bindings: it has no profile.
    assert!(f.lib.set_active(&device, Some(&active(&key, "", ""))).ok);
    assert!(f.lib.note_profile_renamed("", "C:/p/Three.xml", "").ok);
    assert_eq!(profile(&f), "");
}

/// S82. Old code took any first save for the never-saved profile of the mark: after File >
/// New, saving the new profile moved the active configuration's bindings onto it.
#[test]
fn only_the_never_saved_profile_the_mark_was_taken_in_follows_its_first_save() {
    let f = fx();
    f.module(NAME, GUID);
    let key = save(&f, "Mine").keys[0].clone();
    let device = f.first().key;
    let mark = Active {
        model: "run-1".to_owned(),
        ..active(&key, ".", "b1")
    };
    assert!(f.lib.set_active(&device, Some(&mark)).ok);
    assert_eq!(
        f.first().active.unwrap().model,
        "run-1",
        "kept in library.json"
    );
    assert!(f.lib.note_profile_renamed("", "C:/p/Other.xml", "run-2").ok);
    assert_eq!(f.first().active.unwrap().profile, ".");
    assert!(f.lib.note_profile_renamed("", "C:/p/Mine.xml", "run-1").ok);
    let now = f.first().active.unwrap();
    assert_eq!(
        (now.profile.as_str(), now.model.as_str()),
        ("C:/p/Mine.xml", "")
    );
}

/// S81. Old code had no way to change what a configuration holds.
#[test]
fn replacing_a_configuration_keeps_its_name_and_place_and_undo_brings_the_old_one_back() {
    let f = fx();
    f.module(NAME, GUID);
    let mut imported = draft("Combat", "pack", true, "");
    imported.description = "For the F-16".to_owned();
    imported.made_by = "Sam".to_owned();
    let key = f
        .lib
        .keep_setups(NAME, GUID, &[imported], false, "Saved")
        .keys[0]
        .clone();
    let before = f.first().setups[0].clone();
    let (text, rel) = (list_text(&f), rel_of(&f, &key));
    f.clock.step(Duration::from_secs(60));

    // A pack that can't be written leaves it as it was.
    let mut edits = draft("ignored", "user", true, "");
    edits.holds = vec!["setup".to_owned(), "bindings".to_owned()];
    edits.profiles = vec![json!({"name": "P", "path": "C:/p.xml", "modes": ["Default"]})];
    f.fail.store(true, Ordering::SeqCst);
    assert!(!f.lib.replace_setup(&key, &edits).ok);
    f.fail.store(false, Ordering::SeqCst);
    assert_eq!(list_text(&f), text);

    let out = f.lib.replace_setup(&key, &edits);
    assert!(out.ok, "{}", out.error);
    assert_eq!(
        out.titles,
        ["Replaced configuration Combat with your edits"]
    );
    let row_of = |key: &str| {
        let rows = f.first().setups;
        rows.into_iter().find(|s| s.key == key).unwrap()
    };
    let row = row_of(&key);
    assert_eq!(out.setups, std::slice::from_ref(&row));
    assert_eq!((&row.key, &row.name), (&before.key, &before.name));
    assert_eq!(row.description, before.description);
    assert_eq!(row.made_by, before.made_by);
    assert_eq!(row.created, before.created);
    assert_eq!(row.made, "2026-12-11T10:31:00");
    assert_eq!(row.holds, ["setup", "bindings"]);
    assert_eq!(row.profiles, edits.profiles);
    assert_eq!(row.origin, "user", "an export hides the user's paths again");
    assert_eq!(
        st(row.history.last().unwrap(), "text"),
        "Replaced with your edits"
    );
    // What it held is an autosaved configuration now, with the same file, and Undo puts
    // all of it back: no row and no file is left over.
    let held = row_of(&out.keys[1]);
    assert_eq!(
        held.name,
        "Autosave: before replacing \u{201c}Combat\u{201d}"
    );
    assert_eq!((&held.origin[..], held.own), ("autosave", false));
    assert!(held.from_file, "its programs still wait for a link");
    assert_eq!((&held.pack, &held.holds), (&before.pack, &before.holds));
    assert_eq!(f.gmaps(), 2);
    let back = f.lib.put_replaced_back(&key, &held.key);
    assert!(back.ok, "{}", back.error);
    let mut row = row_of(&key);
    assert_eq!(row.history.pop().unwrap()["text"], "Put back by Undo");
    row.history.pop();
    assert_eq!(row, before);
    assert_eq!((f.first().setups.len(), f.gmaps()), (1, 1));
    assert!(f.lib.fs.exists(&rel));
    // Once: there is nothing to put back any more.
    assert!(!f.lib.put_replaced_back(&key, &held.key).ok);

    // Tools > History takes a replace back too.
    assert!(f.lib.replace_setup(&key, &edits).ok);
    let mut entry = Map::new();
    entry.insert(
        "before".into(),
        json!({"text": text, "files": [{"file": rel, "exists": true, "keptFile": "k"}]}),
    );
    entry.insert("after".into(), json!({"text": list_text(&f), "files": []}));
    let kept = KeptMap(HashMap::from([("k".to_owned(), GMAP.to_vec())]));
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    assert_eq!(f.first().setups.len(), 1);
    assert_eq!(row_of(&key).holds, before.holds);
    assert!(f.lib.fs.exists(&rel));
    assert!(!f.lib.replace_setup("set-nope", &edits).ok);
}

/// S76. Old code named it by the file, took today as its date and chose the device alone.
#[test]
fn a_device_file_is_looked_at_and_imported_onto_the_stick_chosen() {
    let f = fx();
    f.module(NAME, GUID);
    let file = named_file(TWIN_1);
    let look = f.lib.look_at_pack("combat.gmap", "combat", &file).unwrap();
    assert_eq!(look.name, "Combat flight");
    assert_eq!(look.made_by, "Sam W");
    assert_eq!(look.description, "For the F-16.");
    assert_eq!(look.made, "2026-12-02T08:00:00");
    assert_eq!(look.device, "Sam's stick");
    assert_eq!(look.guid, stored_guid_key(TWIN_1));
    let own = f.first().key;
    assert_eq!(look.suggested, own, "the one stick of that model");
    assert!(
        f.lib.fs.read(LIST_NAME).unwrap().is_none(),
        "nothing is kept"
    );

    let mut texts = ImportTexts {
        name: "Mine now".to_owned(),
        made_by: " Alex  B ".to_owned(),
        description: "Edited\n".to_owned(),
        onto: Some((NAME.to_owned(), GUID.to_owned())),
    };
    let out = f.lib.import_pack("combat.gmap", "combat", &file, &texts);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.device, own);
    let row = &f.row(&own).setups[0];
    assert_eq!(row.name, "Mine now");
    assert_eq!(row.made_by, "Alex B");
    assert_eq!(row.description, "Edited");
    assert_eq!(row.made, "2026-12-02T08:00:00");
    assert_eq!(row.created, "2026-12-11T10:30:00");
    assert_eq!(f.row(&own).active, None);

    // A separate device, also when the file has no id and the user's stick that name; a
    // file of the user's own stick goes under it.
    texts.onto = None;
    for id in [TWIN_1, "name:stick_a"] {
        let out = f.lib.import_pack("x.gmap", "x", &named_file(id), &texts);
        assert_ne!(out.device, own, "{id}");
    }
    let out = f.lib.import_pack("x.gmap", "x", &named_file(GUID), &texts);
    assert_eq!(out.device, own);

    // Two sticks of the model: none is suggested, but for the one with the id.
    f.module(NAME, TWIN_2);
    let look = |id: &str| f.lib.look_at_pack("x.gmap", "x", &named_file(id)).unwrap();
    assert_eq!(look(TWIN_1).suggested, "");
    assert_eq!(look(GUID).suggested, own);
    // No name, no date of its own: the date it was exported, else none.
    let bare = f
        .lib
        .look_at_pack("x.gmap", "x", &device_file(TWIN_1))
        .unwrap();
    assert_eq!((bare.name.as_str(), bare.made.as_str()), ("", ""));
    let exported = json!({"exportedAt": "2026-12-05T09:00:00"});
    assert_eq!(LabelTexts::of(&exported).made, "2026-12-05T09:00:00");
    assert_eq!(LabelTexts::of(&json!({"savedAt": "soon"})).made, "");
}

/// The old code removed the folder first: a list that couldn't be saved kept the device,
/// but its folder was gone.
#[test]
fn a_device_keeps_its_folder_when_the_list_cant_be_saved() {
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    lock(&f.env).set_up.clear();
    f.fail_list.store(true, Ordering::SeqCst);
    let out = f.lib.remove_device(&f.first().key);
    assert!(!out.ok && out.error.contains("couldn't be saved"));
    assert!(lock(&f.env).removed_folders.is_empty());
    assert_eq!(f.gmaps(), 1);
}
