// SPDX-License-Identifier: GPL-3.0-only

//! Tests: restoring one change of the list (_merge).

use super::*;

fn list_with(setups: &[&str]) -> String {
    let setups: Vec<Value> = setups
        .iter()
        .map(|k| json!({"key": k, "file": format!("D/{k}.gmap")}))
        .collect();
    let mut doc = empty_doc();
    doc.insert(
        "devices".into(),
        json!([{"key": "dev-1", "name": "D", "setups": setups}]),
    );
    LibraryFile { doc }.write()
}

fn keys_of(text: &str) -> Vec<String> {
    let doc: Value = serde_json::from_str(text).unwrap();
    doc["devices"][0]["setups"]
        .as_array()
        .map(|a| a.iter().map(key_of).collect())
        .unwrap_or_default()
}

#[test]
fn restoring_an_older_delete_brings_back_only_that_setup() {
    // test_library_restore_one_change.py: test1 then test2 deleted;
    // restoring the first delete ("before" = to -> was reversed) brings
    // back test1 only.
    let both = list_with(&["test1", "test2"]);
    let only2 = list_with(&["test2"]);
    let none = list_with(&[]);
    let merged = merged_list(Some(&none), Some(&only2), Some(&both))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1"]);
}

#[test]
fn a_later_save_stays_when_an_older_delete_is_restored() {
    let before = list_with(&["test1"]);
    let after = list_with(&[]);
    let now = list_with(&["test3"]);
    let merged = merged_list(Some(&now), Some(&after), Some(&before))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1", "test3"]);
}

#[test]
fn reapply_deletes_only_that_setup_again() {
    let before = list_with(&["test1", "test2"]);
    let after = list_with(&["test2"]);
    let merged = merged_list(Some(&before), Some(&before), Some(&after))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test2"]);
    // A test3 saved since stays.
    let now = list_with(&["test1", "test2", "test3"]);
    let merged = merged_list(Some(&now), Some(&before), Some(&after))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test2", "test3"]);
}

#[test]
fn a_removed_device_comes_back_with_only_the_restored_setup() {
    let was = list_with(&["test1", "test2"]);
    let to = list_with(&["test2"]);
    // Later the device went too.
    let mut gone = empty_doc();
    gone.insert("devices".into(), json!([]));
    let now = LibraryFile { doc: gone }.write();
    let merged = merged_list(Some(&now), Some(&to), Some(&was))
        .unwrap()
        .unwrap();
    assert_eq!(keys_of(&merged), ["test1"]);
}

#[test]
fn a_list_the_entry_made_goes_when_nothing_changed_since() {
    let first = list_with(&["a"]);
    assert_eq!(merged_list(Some(&first), Some(&first), None).unwrap(), None);
    assert!(merged_list(Some("{ no"), Some(&first), Some(&first)).is_err());
    assert!(merged_list(Some(&first), Some("[1]"), Some(&first)).is_err());
}
