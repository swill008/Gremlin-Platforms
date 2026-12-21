// SPDX-License-Identifier: GPL-3.0-only

//! Tests: keeping configurations and autosaves.

use super::*;

#[test]
fn keeping_writes_the_pack_and_lists_it() {
    let f = fx();
    f.module(NAME, GUID);
    let out = save(&f, "My setup");
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.keys, ["set-00000001"]);
    assert_eq!(out.titles, ["Saved"]);
    let row = f.first();
    assert_eq!(out.device, row.key);
    assert_eq!(row.key, library_device_key(NAME, GUID));
    let setup = &row.setups[0];
    assert_eq!(setup.name, "My setup");
    assert!(setup.own);
    assert_eq!(setup.history[0]["text"], "Saved");
    assert_eq!(setup.created, "2026-12-11T10:30:00");
    // "<device folder>/<name> <time>.gmap", written whole and readable.
    let rel = "Stick A/My setup 2026-12-11 103000.gmap";
    assert_eq!(f.lib.fs.read(rel).unwrap().unwrap(), GMAP);
    assert!(out.paths[0].ends_with("My setup 2026-12-11 103000.gmap"));
    // Saved in the same second again: numbered, never overwritten.
    assert!(save(&f, "My setup").ok);
    assert!(f.lib.fs.exists("Stick A/My setup 2026-12-11 103000 2.gmap"));
}

#[test]
fn an_autosave_file_is_named_autosave_and_keeps_its_covers() {
    let f = fx();
    f.module(NAME, GUID);
    let out = autosave(&f, &"a very long reason ".repeat(20));
    assert!(out.ok, "{}", out.error);
    assert!(out.paths[0].ends_with("Autosave 2026-12-11 103000.gmap"));
    let setup = &f.first().setups[0];
    assert_eq!(setup.origin, "autosave");
    assert!(!setup.own);
    assert_eq!(setup.reason, setup.name);
    assert_eq!(setup.covers.as_ref().unwrap(), &["setup", "bindings"]);
    assert_eq!(setup.module_file, "module.json");
}

#[test]
fn the_limit_keeps_the_newest_autosaves_and_never_the_users_own() {
    // test_device_library_LS_store::
    //   test_the_limit_keeps_the_newest_autosaves_and_never_the_users_own
    let f = fx();
    f.module(NAME, GUID);
    let own = save(&f, "Mine").keys[0].clone();
    let mut keys = Vec::new();
    for n in 0..12 {
        f.clock.step(Duration::from_secs(1));
        let out = autosave(&f, &format!("Autosave: {n}"));
        assert!(out.ok, "{}", out.error);
        keys.push(out.keys[0].clone());
    }
    let setups = f.first().setups;
    let autos: Vec<&str> = setups
        .iter()
        .filter(|s| s.origin == "autosave")
        .map(|s| s.key.as_str())
        .collect();
    let want: Vec<&str> = keys.iter().rev().take(10).map(String::as_str).collect();
    assert_eq!(autos, want);
    assert!(setups.iter().any(|s| s.key == own));
    // The removed autosaves' packs are gone from the folder too.
    assert_eq!(f.gmaps(), 11);
}

#[test]
fn lowering_the_limit_removes_the_dropped_autosaves_files() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(3), None).ok);
    for n in 0..3 {
        autosave(&f, &format!("a{n}"));
        f.clock.step(Duration::from_secs(1));
    }
    let before = f.gmaps();
    assert!(f.lib.set_settings(Some(1), None).ok);
    assert_eq!(
        f.first()
            .setups
            .iter()
            .filter(|s| s.origin == "autosave")
            .count(),
        1
    );
    assert_eq!(f.gmaps(), before - 2);
}

#[test]
fn the_last_changes_autosaves_survive_the_limit() {
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let first = autosave(&f, "one").keys[0].clone();
    f.lib
        .set_last_change("copy", std::slice::from_ref(&first), "Copy x", None, false);
    f.clock.step(Duration::from_secs(1));
    let second = autosave(&f, "two").keys[0].clone();
    f.clock.step(Duration::from_secs(1));
    let third = autosave(&f, "three").keys[0].clone();
    let keys: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(keys, [third, first]);
    assert!(!keys.contains(&second));
}

#[test]
fn a_change_that_failed_leaves_the_list_the_files_and_the_history_as_they_were() {
    // 03 S63: a failed Delete File. The autosave it took also changed the record (seen,
    // ownName) and pruned the older autosave; all of it goes back, with no History line.
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(1), None).ok);
    let old = autosave(&f, "a0").keys[0].clone();
    f.clock.step(Duration::from_secs(60));
    let rec = Arc::new(Entries::default());
    f.lib
        .fs
        .set_recorder(Some(Arc::clone(&rec) as Arc<dyn LibraryRecorder>));
    let (list, packs) = (list_text(&f), f.gmaps());
    let answer = f.lib.changing_together(|| {
        let made = autosave(&f, "a1");
        assert!(made.ok);
        assert!(
            !setup_keys(&f).contains(&old),
            "the older autosave was pruned"
        );
        "The module file couldn't be deleted.".to_owned()
    });
    assert_eq!(answer, "The module file couldn't be deleted.");
    assert_eq!(list_text(&f), list);
    assert_eq!(f.gmaps(), packs);
    assert_eq!(setup_keys(&f), std::slice::from_ref(&old));
    assert!(lock(&rec.0).is_empty(), "no History line");
    // A change that went keeps its one line.
    f.lib.changing_together(|| {
        autosave(&f, "a2");
        String::new()
    });
    assert_eq!(lock(&rec.0).len(), 1);
    assert!(!setup_keys(&f).contains(&old));
}

#[test]
fn a_renamed_or_described_autosave_becomes_own_and_stays() {
    // test_device_library_LS_store::test_a_renamed_or_described_autosave_becomes_own_and_stays
    let f = fx();
    f.module(NAME, GUID);
    assert!(f.lib.set_settings(Some(2), None).ok);
    let first = autosave(&f, "before Swap").keys[0].clone();
    f.clock.step(Duration::from_secs(1));
    let second = autosave(&f, "before Swap").keys[0].clone();
    let renamed = f.lib.rename(&first, "Good bindings");
    assert!(renamed.ok, "{}", renamed.error);
    assert!(renamed.titles[0].starts_with("Renamed configuration "));
    assert!(f.lib.describe(&second, "Before the trip").ok);
    for n in 0..3 {
        f.clock.step(Duration::from_secs(1));
        autosave(&f, &format!("before Change {n}"));
    }
    let setups = f.first().setups;
    let by = |k: &str| setups.iter().find(|s| s.key == k).unwrap();
    assert!(by(&first).own);
    assert_eq!(by(&first).name, "Good bindings");
    assert_eq!(by(&second).description, "Before the trip");
    assert_eq!(setups.iter().filter(|s| !s.own).count(), 2);
    let history: Vec<String> = by(&second).history.iter().map(|h| st(h, "text")).collect();
    assert!(history.contains(&"Description edited".to_owned()));
    // Saved by its button: one step; a user's own one is refused.
    let third = setups.iter().find(|s| !s.own).unwrap().key.clone();
    assert!(f.lib.keep(&third, "", "").ok);
    assert!(
        f.first()
            .setups
            .iter()
            .find(|s| s.key == third)
            .unwrap()
            .own
    );
    let own_row = f.lib.keep(&save(&f, "Plain").keys[0], "", "");
    assert!(!own_row.ok && own_row.error.contains("Only an autosave"));
    assert!(!f.lib.keep("set-nope", "", "").ok);
}

#[test]
fn a_failed_write_refuses_the_autosave() {
    // test_a_failed_write_refuses_the_autosave
    let f = fx();
    f.module(NAME, GUID);
    f.fail.store(true, Ordering::SeqCst);
    let out = autosave(&f, "stick deleted");
    assert!(!out.ok);
    assert!(out.error.contains("couldn't be written"), "{}", out.error);
    assert!(f.lib.devices().iter().all(|r| r.setups.is_empty()));
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn a_pack_that_cant_be_read_back_refuses_the_autosave() {
    // test_a_pack_that_cant_be_read_back_refuses_the_autosave
    let f = fx();
    f.module(NAME, GUID);
    f.garble.store(true, Ordering::SeqCst);
    let out = autosave(&f, "before Copy");
    assert!(!out.ok);
    assert!(out.error.contains("couldn't be read back"), "{}", out.error);
    assert!(f.first().setups.is_empty());
    assert_eq!(f.gmaps(), 0);
    // The second of two profiles failing leaves none of the first.
    f.garble.store(false, Ordering::SeqCst);
    let good = draft("a", "user", true, "");
    let mut bad = draft("b", "user", true, "");
    bad.pack = b"not a zip".to_vec();
    let out = f.lib.keep_setups(NAME, GUID, &[good, bad], false, "Saved");
    assert!(!out.ok);
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn an_unknown_trigger_is_refused_and_the_plan_follows_the_trigger() {
    // test_an_unknown_trigger_is_refused, S16, S20a
    assert!(Library::autosave_plan("nonsense", "x").is_err());
    let plan = Library::autosave_plan("module_file", "  ").unwrap();
    assert_eq!(plan.parts.as_deref(), Some(&["setup".to_owned()][..]));
    assert_eq!(plan.reason, "Autosave");
    assert!(!plan.with_profiles && plan.mark_deleted);
    let plan = Library::autosave_plan("copy", "Autosave:  before   Copy").unwrap();
    assert!(plan.parts.is_none() && plan.with_profiles && !plan.mark_deleted);
    assert_eq!(plan.reason, "Autosave: before Copy");
}
