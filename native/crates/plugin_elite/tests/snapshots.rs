// SPDX-License-Identifier: GPL-3.0-only
//! Watching the Bindings folder, dated snapshots, restore, and the `watch` / `lastTab` settings
//! (gripe list 2, item 9), over small fake folders. All of these fail on the old code: the plugin
//! has no `tick`, `snapshots`, `restore_plan` or `save_settings` method (every call answers
//! `unknown_method`) and its settings have no `watch`.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, result, started};
use elite_dangerous::dispatch::Plugin;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

const BASE: u64 = 1_700_000_000;
const FILE: &str = "T.4.0.binds";

fn binds(text: &str) -> String {
    format!("<Root PresetName=\"T\">\n<!-- {text} -->\n</Root>\n")
}

/// Writes a file and gives it a modified time `BASE + offset` seconds.
fn put(path: &Path, text: &str, offset: u64) {
    fs::write(path, text).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(UNIX_EPOCH + Duration::from_secs(BASE + offset))
        .unwrap();
}

fn setup(name: &str) -> (Plugin, PathBuf, PathBuf) {
    let (p, bindings, data) = started(name, &[]);
    put(&bindings.join("StartPreset.4.start"), "T\nT\nT\nT\n", 0);
    put(&bindings.join(FILE), &binds("original"), 0);
    (p, bindings, data)
}

fn tick(p: &mut Plugin) -> Value {
    result(&call(p, "tick", json!({}))).clone()
}

/// A change outside Gremlin counts on the second call that sees the same file (Q11): the first
/// call only notes it.
fn settle(p: &mut Plugin) -> Value {
    let r = tick(p);
    assert_eq!(r["changed"], json!(false), "noted, not taken yet: {r}");
    assert!(r.get("snapshot").is_none(), "{r}");
    tick(p)
}

fn items(p: &mut Plugin) -> Vec<Value> {
    result(&call(p, "snapshots", json!({})))["items"]
        .as_array()
        .unwrap()
        .clone()
}

fn stamp_dirs(data: &Path) -> usize {
    fs::read_dir(data.join("snapshots"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("20"))
        .count()
}

#[test]
fn the_first_call_only_remembers_and_a_quiet_folder_gives_nothing() {
    let (mut p, _, _) = setup("snap_first");
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false), "{r}");
    assert!(r.get("notices").is_none());
    let list = items(&mut p);
    assert_eq!(list.len(), 1, "one 'first seen' snapshot to restore to");
    assert_eq!(list[0]["reason"], json!("first seen"));
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false));
    assert!(r.get("snapshot").is_none(), "{r}");
    assert_eq!(items(&mut p).len(), 1);
}

#[test]
fn a_change_outside_gremlin_keeps_the_earlier_state_and_says_so() {
    let (mut p, bindings, data) = setup("snap_outside");
    tick(&mut p);
    put(&bindings.join(FILE), &binds("elite saved this"), 60);
    let r = settle(&mut p);
    assert_eq!(r["changed"], json!(true), "{r}");
    let name = r["snapshot"].as_str().unwrap().to_string();
    assert_eq!(r["notices"][0]["level"], json!("info"));
    assert!(r["notices"][0]["text"].as_str().unwrap().contains(FILE));
    let kept = fs::read_to_string(data.join("snapshots").join(&name).join(FILE)).unwrap();
    assert_eq!(
        kept,
        binds("original"),
        "the snapshot holds the state before"
    );
    let list = items(&mut p);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["name"], json!(name), "newest first");
    assert_eq!(list[0]["files"][0]["name"], json!(FILE));
    assert_eq!(list[0]["files"][0]["sameAsCurrent"], json!(false));
    assert!(list[0]["when"].as_str().unwrap().ends_with('Z'));
    // Nothing more happened.
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false));
    assert!(r.get("snapshot").is_none());
}

#[test]
fn files_changed_does_the_same_as_tick() {
    let (mut p, bindings, _) = setup("snap_files_changed");
    tick(&mut p);
    put(&bindings.join(FILE), &binds("edited"), 60);
    let r = result(&call(&mut p, "files_changed", json!({"paths": []}))).clone();
    assert_eq!(r["changed"], json!(false), "noted on the first call: {r}");
    let r = result(&call(&mut p, "files_changed", json!({"paths": []}))).clone();
    assert_eq!(r["changed"], json!(true), "{r}");
    assert!(r["snapshot"].is_string());
}

#[test]
fn what_gremlin_wrote_is_ours_and_gets_no_snapshot() {
    let (mut p, bindings, data) = setup("snap_ours");
    tick(&mut p);
    put(&bindings.join(FILE), &binds("elite saved this"), 60);
    let r = settle(&mut p);
    let outside = r["snapshot"].as_str().unwrap().to_string();
    assert_eq!(items(&mut p).len(), 2);

    // Restore the snapshot: the plan is for the original bytes, with the current ones expected.
    let reply = call(&mut p, "restore_plan", json!({"name": outside}));
    let plan = result(&reply);
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{plan}");
    assert_eq!(files[0]["create"], json!(false));
    assert!(Path::new(files[0]["path"].as_str().unwrap()).starts_with(&bindings));
    assert!(plan["label"]
        .as_str()
        .unwrap()
        .starts_with("Restore the Elite keybinds from"));
    // The host writes exactly the planned bytes.
    put(&bindings.join(FILE), &binds("original"), 120);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(true), "the window reads again: {r}");
    assert!(r.get("snapshot").is_none(), "ours: {r}");
    assert!(r.get("notices").is_none(), "ours: {r}");
    assert_eq!(items(&mut p).len(), 2);
    assert_eq!(stamp_dirs(&data), 2);

    // An Undo writes the replaced bytes back: also ours.
    put(&bindings.join(FILE), &binds("elite saved this"), 180);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(true));
    assert!(r.get("snapshot").is_none(), "{r}");
    assert_eq!(items(&mut p).len(), 2);
}

#[test]
fn an_empty_start_preset_is_ignored_while_elite_rewrites_it() {
    let (mut p, bindings, _) = setup("snap_empty");
    tick(&mut p);
    put(&bindings.join("StartPreset.4.start"), "", 30);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false), "{r}");
    assert_eq!(items(&mut p).len(), 1);
    // Rewritten with the same lines: nothing changed.
    put(&bindings.join("StartPreset.4.start"), "T\nT\nT\nT\n", 31);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false), "{r}");
    assert_eq!(items(&mut p).len(), 1);
}

#[test]
fn only_the_newest_thirty_snapshots_are_kept() {
    let (mut p, bindings, data) = setup("snap_prune");
    tick(&mut p);
    for i in 1..=32u64 {
        put(&bindings.join(FILE), &binds(&format!("edit {i}")), i * 100);
        let r = settle(&mut p);
        assert_eq!(r["changed"], json!(true), "edit {i}: {r}");
    }
    let list = items(&mut p);
    assert_eq!(list.len(), 30);
    assert_eq!(stamp_dirs(&data), 30);
    // Q11. Fails on the old code: the oldest went first, the user's original keybinds with them.
    let oldest = list.last().unwrap();
    assert_eq!(oldest["reason"], json!("first seen"), "{list:?}");
    let original = fs::read_to_string(
        data.join("snapshots")
            .join(oldest["name"].as_str().unwrap())
            .join(FILE),
    )
    .unwrap();
    assert_eq!(original, binds("original"));
    // The newest 29 of the rest stay: the one kept before edit 32 is first.
    let newest = fs::read_to_string(
        data.join("snapshots")
            .join(list[0]["name"].as_str().unwrap())
            .join(FILE),
    )
    .unwrap();
    assert_eq!(newest, binds("edit 31"));
    assert!(
        data.join("snapshots").join("_last").is_dir(),
        "the last-seen copies are not snapshots and are never pruned"
    );
}

#[test]
fn restore_refuses_bad_names_and_recreates_a_missing_file() {
    let (mut p, bindings, _) = setup("snap_restore");
    tick(&mut p);
    for bad in ["../x", "", "2020-01-01", "C:\\Windows"] {
        let reply = call(&mut p, "restore_plan", json!({"name": bad}));
        assert_eq!(reply["error"]["code"], json!("bad_snapshot"), "{bad}");
    }
    let reply = call(
        &mut p,
        "restore_plan",
        json!({"name": "2020-01-01_00-00-00"}),
    );
    assert_eq!(reply["error"]["code"], json!("no_snapshot"));

    let name = items(&mut p)[0]["name"].as_str().unwrap().to_string();
    // Everything already matches: no files to write.
    let reply = call(&mut p, "restore_plan", json!({"name": name}));
    assert!(result(&reply)["files"].as_array().unwrap().is_empty());
    // The file was deleted: the plan creates it.
    fs::remove_file(bindings.join(FILE)).unwrap();
    let reply = call(&mut p, "restore_plan", json!({"name": name}));
    let files = result(&reply)["files"].as_array().unwrap().clone();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0]["create"], json!(true));
    assert_eq!(files[0]["expectHash"], json!(""));
}

#[test]
fn watch_is_on_by_default_and_off_means_skipped() {
    let (mut p, bindings, data) = setup("snap_setting");
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["watch"], json!(true));
    assert_eq!(result(&reply)["lastTab"], json!(""));

    let reply = call(
        &mut p,
        "save_settings",
        json!({"watch": false, "lastTab": "ship"}),
    );
    assert_eq!(result(&reply)["watch"], json!(false));
    let reply = call(&mut p, "settings", json!({}));
    let s = result(&reply);
    assert_eq!(s["watch"], json!(false));
    assert_eq!(s["lastTab"], json!("ship"));
    assert_eq!(
        s["bindingsFolder"],
        json!(bindings.to_string_lossy()),
        "saving the window's settings changes no folder"
    );
    let r = tick(&mut p);
    assert_eq!(r["skipped"], json!(true), "{r}");
    assert_eq!(r["changed"], json!(false));
    assert!(!data.join("snapshots").exists(), "nothing was watched");

    // Back on.
    call(&mut p, "save_settings", json!({"watch": true}));
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["watch"], json!(true));
    assert_eq!(result(&reply)["lastTab"], json!("ship"), "lastTab kept");
}

#[test]
fn save_settings_refuses_odd_values_and_ignores_folders() {
    let (mut p, bindings, _) = setup("snap_bad_values");
    let reply = call(&mut p, "save_settings", json!({"watch": "yes"}));
    assert_eq!(reply["error"]["code"], json!("bad_value"));
    let reply = call(&mut p, "save_settings", json!({"lastTab": "../x"}));
    assert_eq!(reply["error"]["code"], json!("bad_value"));
    let elsewhere = bindings.parent().unwrap().to_string_lossy().to_string();
    call(
        &mut p,
        "save_settings",
        json!({"bindingsFolder": elsewhere}),
    );
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(
        result(&reply)["bindingsFolder"],
        json!(bindings.to_string_lossy())
    );
}

// S34. Fails on the old code: save_settings kept only known fields, so Keep Both was lost.
#[test]
fn accepted_conflicts_are_kept_and_odd_values_refused() {
    let (mut p, _, _) = setup("snap_accepted");
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(result(&reply)["acceptedConflicts"], json!([]));
    let keys = json!([
        "a|b|Key_W|k:W|k:W",
        "c|d|Key_X|k:X|k:X",
        "a|b|Key_W|k:W|k:W"
    ]);
    let reply = call(&mut p, "save_settings", json!({"acceptedConflicts": keys}));
    assert_eq!(
        result(&reply)["acceptedConflicts"],
        json!(["a|b|Key_W|k:W|k:W", "c|d|Key_X|k:X|k:X"]),
        "a repeated key is kept once"
    );
    call(&mut p, "save_settings", json!({"watch": false}));
    let reply = call(&mut p, "settings", json!({}));
    assert_eq!(
        result(&reply)["acceptedConflicts"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "other saves keep the list"
    );
    let reply = call(&mut p, "save_settings", json!({"acceptedConflicts": [1]}));
    assert_eq!(reply["error"]["code"], json!("bad_value"));
    let reply = call(&mut p, "save_settings", json!({"acceptedConflicts": []}));
    assert_eq!(result(&reply)["acceptedConflicts"], json!([]));
}

// Q11. Fails on the old code: the first call that saw the half-written file took it as the new
// state (and kept a snapshot at once), so the next whole save kept the half file as "before".
#[test]
fn a_change_counts_only_when_whole_and_the_same_on_two_calls() {
    let (mut p, bindings, data) = setup("snap_steady");
    tick(&mut p);
    // Elite half-way through writing: not XML yet.
    put(
        &bindings.join(FILE),
        "<Root PresetName=\"T\">\n<!-- half",
        30,
    );
    for _ in 0..3 {
        let r = tick(&mut p);
        assert_eq!(
            r["changed"],
            json!(false),
            "a half file is never taken: {r}"
        );
        assert!(r.get("snapshot").is_none(), "{r}");
    }
    // Whole now: noted on the first call, taken on the second.
    put(&bindings.join(FILE), &binds("elite saved this"), 60);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(false), "{r}");
    assert_eq!(items(&mut p).len(), 1);
    let r = tick(&mut p);
    assert_eq!(r["changed"], json!(true), "{r}");
    let name = r["snapshot"].as_str().unwrap().to_string();
    let kept = fs::read_to_string(data.join("snapshots").join(&name).join(FILE)).unwrap();
    assert_eq!(
        kept,
        binds("original"),
        "the state before is the whole original"
    );
    // A file that changes again before the second call waits for a steady read.
    put(&bindings.join(FILE), &binds("one"), 90);
    assert_eq!(tick(&mut p)["changed"], json!(false));
    put(&bindings.join(FILE), &binds("two"), 95);
    assert_eq!(tick(&mut p)["changed"], json!(false));
    assert_eq!(tick(&mut p)["changed"], json!(true));
}

// Q11. Fails on the old code: snapshots were ordered by name, so "-10" came before "-9" and the
// newest was not first (and pruning took the wrong ones).
#[test]
fn snapshots_are_ordered_by_when_they_were_made_not_by_name() {
    let (mut p, bindings, _) = setup("snap_order");
    tick(&mut p);
    // Twelve saves with the same modified time: names <stamp>, <stamp>-2 ... <stamp>-12.
    for i in 1..=12u64 {
        put(&bindings.join(FILE), &binds(&format!("edit {i}")), 60);
        settle(&mut p);
    }
    let list = items(&mut p);
    assert_eq!(list.len(), 13);
    let newest = list[0]["name"].as_str().unwrap();
    assert!(newest.ends_with("-12"), "newest first: {list:?}");
    assert_eq!(list[12]["reason"], json!("first seen"));
}

// Low. Fails on the old code: a planned hash stayed "ours" for good, so the same bytes written
// later by Elite (or an editor) got no snapshot.
#[test]
fn a_planned_hash_is_forgotten_once_seen() {
    let (mut p, bindings, _) = setup("snap_forget");
    tick(&mut p);
    put(&bindings.join(FILE), &binds("elite saved this"), 60);
    let outside = settle(&mut p)["snapshot"].as_str().unwrap().to_string();
    result(&call(&mut p, "restore_plan", json!({"name": outside})));
    // The host writes the restore: ours.
    put(&bindings.join(FILE), &binds("original"), 120);
    assert!(tick(&mut p).get("snapshot").is_none());
    // Elite saves something else, then the same bytes as the restore: an outside change now.
    put(&bindings.join(FILE), &binds("elite again"), 180);
    assert!(settle(&mut p)["snapshot"].is_string());
    put(&bindings.join(FILE), &binds("original"), 240);
    let r = settle(&mut p);
    assert!(r["snapshot"].is_string(), "not ours any more: {r}");
}

// Low. Fails on the old code: snapshot folders were written in place, and `write_atomic` left its
// temporary file behind when the rename failed.
#[test]
fn snapshot_folders_are_complete_and_a_failed_write_leaves_no_temporary_file() {
    let (mut p, _, data) = setup("snap_atomic");
    tick(&mut p);
    let names: Vec<String> = fs::read_dir(data.join("snapshots"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        names.iter().all(|n| !n.starts_with("_new-")),
        "no half-made folder: {names:?}"
    );
    let meta: Value = serde_json::from_str(
        &fs::read_to_string(
            data.join("snapshots")
                .join(items(&mut p)[0]["name"].as_str().unwrap())
                .join("snapshot.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(meta["n"], json!(1));
    assert_eq!(meta["firstOf"].as_array().unwrap().len(), 2, "{meta}");

    // A rename onto a folder fails: the file stays as it was and no .tmp is left.
    let dir = data.join("atomic");
    let target = dir.join("target.json");
    fs::create_dir_all(target.join("inside")).unwrap();
    assert!(elite_dangerous::util::write_atomic(&target, "text").is_err());
    let left: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(
        left,
        vec!["target.json".to_string()],
        "no temporary file left"
    );
}

/// `delete_snapshot` removes that one snapshot folder and answers the list that is left. It
/// refuses a name that isn't a snapshot (a path, `_last`, an unknown stamp) and touches nothing
/// else. Fails on the old code: no `delete_snapshot` method (`unknown_method`).
#[test]
fn delete_snapshot_removes_only_that_one() {
    let (mut p, bindings, data) = setup("snap_delete");
    tick(&mut p);
    put(&bindings.join(FILE), &binds("edit one"), 60);
    let first = settle(&mut p)["snapshot"].as_str().unwrap().to_string();
    put(&bindings.join(FILE), &binds("edit two"), 120);
    let second = settle(&mut p)["snapshot"].as_str().unwrap().to_string();
    let before = items(&mut p).len();
    assert!(before >= 2);

    // A file next to the snapshot folder, and the bindings file, must survive.
    let bait = data.join("keep-me.txt");
    fs::write(&bait, "x").unwrap();
    let bind_bytes = fs::read(bindings.join(FILE)).unwrap();

    for bad in [
        "../keep-me.txt",
        "..",
        "_last",
        "snapshots",
        "2020-01-01_00-00-00",
        "",
        "C:\\Windows",
    ] {
        let reply = call(&mut p, "delete_snapshot", json!({"snapshot": bad}));
        assert!(
            reply.get("error").is_some(),
            "{bad} must be refused: {reply}"
        );
    }
    assert!(call(&mut p, "delete_snapshot", json!({}))
        .get("error")
        .is_some());
    assert_eq!(items(&mut p).len(), before, "refusals delete nothing");
    assert!(bait.is_file());

    let reply = call(&mut p, "delete_snapshot", json!({"snapshot": first}));
    let left = result(&reply)["items"].as_array().unwrap().clone();
    assert_eq!(left.len(), before - 1, "{reply}");
    assert!(left.iter().all(|i| i["name"] != json!(first)));
    assert!(left.iter().any(|i| i["name"] == json!(second)));
    assert!(!data.join("snapshots").join(&first).exists());
    assert!(data.join("snapshots").join(&second).is_dir());
    assert!(bait.is_file());
    assert_eq!(fs::read(bindings.join(FILE)).unwrap(), bind_bytes);
    assert_eq!(items(&mut p).len(), before - 1, "the list after");

    // Deleting it twice: unknown now.
    let again = call(&mut p, "delete_snapshot", json!({"snapshot": first}));
    assert!(again.get("error").is_some(), "{again}");
}
