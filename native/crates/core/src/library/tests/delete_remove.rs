// SPDX-License-Identifier: GPL-3.0-only

//! Tests: delete and remove (S15, S52).

use super::*;

#[test]
fn delete_keeps_a_set_up_device_and_removes_its_setups() {
    // test_delete_keeps_a_set_up_device_and_removes_its_setups
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    let key = f.first().key;
    let out = f.lib.delete(&key);
    assert!(out.ok && !out.notes.is_empty(), "{}", out.error);
    assert!(f.lib.device(&key).is_some());
    assert!(f.row(&key).setups.is_empty());
    assert_eq!(f.gmaps(), 0);
    // Its folder, left empty, is dropped too.
    assert!(f.lib.fs.dirs().is_empty());
}

#[test]
fn delete_removes_a_deleted_device_and_a_single_setup() {
    // test_delete_removes_a_deleted_device_and_a_single_setup
    let f = fx();
    f.module(NAME, GUID);
    let mk = |n: &str| {
        f.lib.keep_setups(
            NAME,
            GUID,
            &[draft(n, "autosave", false, "stick deleted")],
            true,
            "t",
        )
    };
    let one = mk("x");
    f.clock.step(Duration::from_secs(1));
    let two = mk("y");
    lock(&f.env).set_up.clear();
    let out = f.lib.delete(&one.keys[0]);
    assert!(out.ok);
    assert_eq!(out.titles, ["Deleted configuration x"]);
    let setups: Vec<String> = f.first().setups.iter().map(|s| s.key.clone()).collect();
    assert_eq!(setups, two.keys);
    // A deleted device goes with its record and its folder.
    let key = f.first().key;
    let out = f.lib.delete(&key);
    assert!(out.ok);
    assert!(out.titles[0].starts_with("Removed "), "{:?}", out.titles);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
    assert!(f.lib.fs.dirs().is_empty());
}

#[test]
fn a_connected_device_is_refused_and_delete_saved_setups_works_for_it() {
    let f = fx();
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    save(&f, "One");
    save(&f, "Two");
    let key = f.first().key;
    let refused = f.lib.delete(&key);
    assert!(!refused.ok && refused.error.contains("plugged in"));
    let out = f.lib.delete_saved_setups(&key);
    assert!(out.ok, "{}", out.error);
    assert_eq!(out.titles, ["Deleted the configurations of Stick A"]);
    assert!(f.row(&key).setups.is_empty());
    assert_eq!(f.row(&key).state, "connected");
    // Not plugged in and not set up: Remove from Library is the way.
    let f = fx();
    f.write_list(GOLDEN_LIST);
    let out = f.lib.delete_saved_setups(&f.first().key);
    assert!(
        !out.ok && out.error.contains("Remove from Library"),
        "{}",
        out.error
    );
}

#[test]
fn remove_device_waits_for_delete_device_and_removes_the_folder() {
    // test_library_device_folders.py::test_remove_from_library_waits_for_delete_device
    let f = fx();
    f.module(NAME, GUID);
    save(&f, "One");
    let key = f.first().key;
    let out = f.lib.remove_device(&key);
    assert!(!out.ok && out.module_file);
    assert!(out.error.contains("Delete Device removes it first"));
    // The module file is gone (Delete Device ran); its folder can't be removed.
    lock(&f.env).set_up.clear();
    lock(&f.env).folder_refusal = "Stick A's folder could not be removed (in use).".into();
    let out = f.lib.remove_device(&key);
    assert!(
        !out.ok && out.error.contains("could not be removed"),
        "{}",
        out.error
    );
    assert_eq!(f.row(&key).setups.len(), 1);
    lock(&f.env).folder_refusal.clear();
    let out = f.lib.remove_device(&key);
    assert!(out.ok, "{}", out.error);
    assert_eq!(lock(&f.env).removed_folders, ["Stick A"]);
    assert!(f.lib.devices().iter().all(|r| r.built_in));
    assert_eq!(f.gmaps(), 0);
}

#[test]
fn delete_many_takes_setups_first_and_names_the_refused() {
    let f = fx();
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    let a = save(&f, "A").keys[0].clone();
    f.add_records(vec![
        json!({"key": "dev-gone", "name": "Gone", "guid": "", "kind": "deleted", "setups": []}),
    ]);
    let device = f
        .lib
        .devices()
        .into_iter()
        .find(|r| r.state == "connected")
        .unwrap()
        .key;
    let out = f
        .lib
        .delete_many(&[device.clone(), "dev-gone".into(), a.clone(), a.clone()]);
    assert!(out.ok);
    assert_eq!(out.removed, [a, "dev-gone".to_owned()]);
    assert_eq!(out.refused.len(), 1);
    assert_eq!(out.refused[0].0, device);
    assert_eq!(out.warnings.len(), 1);
    let none = f.lib.delete_many(&[device]);
    assert!(!none.ok && none.error.contains("plugged in"));
    assert_eq!(f.lib.delete_many(&[]).error, "Nothing was chosen.");
}
