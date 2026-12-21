// SPDX-License-Identifier: GPL-3.0-only

//! Tests: keys and names (fingerprint recipes).

use super::*;

#[test]
fn keys_follow_the_fingerprint_recipes() {
    // test_golden_stores.py "FINGERPRINTS": the golden list's key is the
    // recipe's key for its device.
    let list = LibraryFile::read(GOLDEN_LIST).unwrap();
    let rec = &list.devices()[0];
    assert_eq!(
        st(rec, "key"),
        library_device_key(&st(rec, "name"), &st(rec, "guid"))
    );
    assert_eq!(st(rec, "key"), "dev-6d30b8b5");
    // A device the list doesn't hold gets that key from record().
    let f = fx();
    let mut doc = empty_doc();
    let at = f.lib.record(&mut doc, "  Some   Stick ", "");
    assert_eq!(
        st(&devices_of(&doc)[at], "key"),
        library_device_key("Some Stick", "")
    );
    let at = f.lib.record(&mut doc, NAME, GUID);
    assert_eq!(
        st(&devices_of(&doc)[at], "key"),
        library_device_key(NAME, GUID)
    );
    // Asked again, by name or by id, the same record.
    assert_eq!(f.lib.record(&mut doc, "stick  a", ""), at);
    assert_eq!(f.lib.record(&mut doc, "other", GUID), at);
    assert_eq!(devices_of(&doc).len(), 2);
}

#[test]
fn a_taken_key_gets_a_new_dev_key() {
    let f = fx();
    let mut doc = empty_doc();
    let key = library_device_key("Stick A", "");
    devices_mut(&mut doc).push(json!({"key": key, "name": "Elsewhere", "guid": ""}));
    let at = f.lib.record(&mut doc, "Stick A", "");
    assert_ne!(st(&devices_of(&doc)[at], "key"), key);
    assert!(st(&devices_of(&doc)[at], "key").starts_with("dev-"));
}

#[test]
fn file_names_are_cut_to_80_characters() {
    // test_store_folders.py::test_folder_name_is_cut_to_80_characters
    let long = "x".repeat(200);
    assert_eq!(file_name(&long).chars().count(), 80);
    assert_eq!(file_name("A<B>:C"), "A B C");
    assert_eq!(file_name("  . "), "device");
    assert_eq!(file_name(&format!("{} .", "y".repeat(79))), "y".repeat(79));
}

#[test]
fn short_id_tells_twins_apart() {
    assert_eq!(short_id(TWIN_2), "EEEEEEEE");
    assert_eq!(short_id("{ab-12}"), "AB12");
}
