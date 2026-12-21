// SPDX-License-Identifier: GPL-3.0-only

//! Tests of restoring from History: the restore result text and the failures it words in plain
//! language.

use super::*;

/// The History entry `_finish` makes for deleting setup `rel`.
fn delete_entry(before: &str, after: &str, rel: &str, kept: &str) -> Map<String, Value> {
    let mut e = Map::new();
    e.insert(
        "before".into(),
        json!({"text": before, "files": [{"file": rel, "exists": true, "keptFile": kept}]}),
    );
    e.insert(
        "after".into(),
        json!({"text": after, "files": [{"file": rel, "exists": false, "keptFile": ""}]}),
    );
    e
}

fn two_setups(f: &Fx) -> (String, String, String, String) {
    let one = save(f, "test1");
    let key1 = one.keys[0].clone();
    let two = save(f, "test2");
    let key2 = two.keys[0].clone();
    let rel1 = rel_of(f, &key1);
    let rel2 = rel_of(f, &key2);
    (key1, key2, rel1, rel2)
}

#[test]
fn files_and_list_restoring_an_older_delete_brings_back_only_that_setup() {
    let f = fx();
    f.module(NAME, GUID);
    let (key1, key2, rel1, rel2) = two_setups(&f);
    let both = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let after_first = list_text(&f);
    let entry = delete_entry(&both, &after_first, &rel1, "k1");
    assert!(f.lib.delete(&key2).ok);
    assert!(!f.lib.fs.exists(&rel1) && !f.lib.fs.exists(&rel2));
    let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    assert!(ok, "{text}");
    assert_eq!(
        text,
        "Restored the Device Library change; later changes stay."
    );
    assert_eq!(
        setup_keys(&f),
        [key1],
        "test2 stays deleted (a later change)"
    );
    assert_eq!(f.lib.fs.read(&rel1).unwrap().unwrap(), GMAP);
    assert!(!f.lib.fs.exists(&rel2));
    // Done again: only that setup goes again.
    let (ok, text) = f.lib.restore_history(&entry, "after", &kept);
    assert!(
        ok && text.starts_with("Reapplied the Device Library change"),
        "{text}"
    );
    assert!(setup_keys(&f).is_empty());
    assert!(!f.lib.fs.exists(&rel1));
}

#[test]
fn files_and_list_a_later_save_stays_when_an_older_delete_is_restored() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let key1 = one.keys[0].clone();
    let rel1 = rel_of(&f, &key1);
    let before = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let entry = delete_entry(&before, &list_text(&f), &rel1, "k1");
    let three = save(&f, "test3");
    let key3 = three.keys[0].clone();
    let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
    assert!(f.lib.restore_history(&entry, "before", &kept).0);
    let mut keys = setup_keys(&f);
    keys.sort();
    let mut want = vec![key1, key3];
    want.sort();
    assert_eq!(keys, want);
}

#[test]
fn a_pack_with_no_kept_copy_is_named_and_the_rest_goes_on() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let key1 = one.keys[0].clone();
    let rel1 = rel_of(&f, &key1);
    let before = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let entry = delete_entry(&before, &list_text(&f), &rel1, "gone");
    let (ok, text) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok);
    assert_eq!(
        text,
        format!(
            "Restored the Device Library change, without these configurations (no copy was kept): {rel1}."
        )
    );
    // The list is back, the pack file is not.
    assert_eq!(setup_keys(&f), [key1]);
    assert!(!f.lib.fs.exists(&rel1));
}

#[test]
fn nothing_to_put_back_and_paths_outside_the_library_are_left_alone() {
    let f = fx();
    let mut entry = Map::new();
    entry.insert("before".into(), json!({}));
    entry.insert(
        "after".into(),
        json!({"files": [
            {"file": "../escape.gmap", "exists": true, "keptFile": "k"},
            {"file": "library.json", "exists": true, "keptFile": "k"},
            {"file": "", "exists": true, "keptFile": "k"},
        ]}),
    );
    let kept = KeptMap(HashMap::from([("k".to_owned(), b"x".to_vec())]));
    assert_eq!(
        f.lib.restore_history(&entry, "before", &kept),
        (false, "There's nothing to put back.".to_owned())
    );
    let (ok, _) = f.lib.restore_history(&entry, "after", &kept);
    assert!(ok);
    assert!(!f.lib.fs.exists("../escape.gmap"));
    assert!(
        !f.lib.fs.exists(LIST_NAME),
        "library.json is only put back as the list"
    );
}

#[test]
fn a_list_the_entry_made_goes_when_the_entry_is_restored_and_nothing_changed_since() {
    let f = fx();
    f.module(NAME, GUID);
    let one = save(&f, "test1");
    let _ = one;
    let made = list_text(&f);
    let mut entry = Map::new();
    entry.insert("before".into(), json!({"text": null, "files": []}));
    entry.insert("after".into(), json!({"text": made, "files": []}));
    let (ok, _) = f
        .lib
        .restore_history(&entry, "before", &KeptMap(HashMap::new()));
    assert!(ok);
    assert!(!f.lib.fs.exists(LIST_NAME));
}

/// Question 22 a: a file that can't be put back says why in plain words with the file's name,
/// never the old program's `[Errno ...]` text. Fails on the old code: the text carried it.
#[test]
fn a_file_that_cant_be_put_back_says_why_in_plain_words() {
    let f = fx();
    f.module(NAME, GUID);
    let (key1, _key2, rel1, _rel2) = two_setups(&f);
    let both = list_text(&f);
    assert!(f.lib.delete(&key1).ok);
    let entry = delete_entry(&both, &list_text(&f), &rel1, "k1");
    // A folder where the file belongs: it can't be written.
    std::fs::create_dir_all(f.lib.fs.display(&rel1)).unwrap();
    let kept = KeptMap(HashMap::from([("k1".to_owned(), GMAP.to_vec())]));
    let (ok, text) = f.lib.restore_history(&entry, "before", &kept);
    let name = rel1.rsplit(['/', '\\']).next().unwrap();
    assert!(
        !ok && text.starts_with(&format!("{name} couldn't be put back: ")),
        "{text}"
    );
    assert!(text.ends_with(&format!("({name}).")), "{text}");
    assert!(
        !text.contains("WinError") && !text.contains("Errno"),
        "{text}"
    );
}
