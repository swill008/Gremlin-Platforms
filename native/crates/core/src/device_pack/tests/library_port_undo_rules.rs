// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's Undo of a Copy or Make Active puts its files back by Restore Import's
//! rules, through the one Undo owner (10 S41; user 2026-12-21, questions 6 a, 8 a-11 a). Each
//! record goes through `library.json` (the change's "detail") first, as after a restart.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::*;
use crate::library_copy::PackPort;
use crate::library_made::Made;

const STICK_ID: &str = "123456781234123412341234567890AB";

/// The modules folder with the stick's own folder in it.
fn store(dir: &Dir) -> (FakeStore, PathBuf) {
    let root = dir.0.join("modules");
    let folder = root.join("Right stick");
    device_folder(&folder, STICK_ID);
    (FakeStore::new(&root), folder)
}

fn device_folder(folder: &Path, id: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("device.json"), json!({"id": id}).to_string()).unwrap();
}

/// What a change recorded, read back from its `library.json` text.
fn kept(made: &Made) -> Made {
    let mut change = Map::new();
    change.insert("detail".into(), made.detail().unwrap());
    let text = Value::Object(change).to_string();
    let Value::Object(change) = serde_json::from_str(&text).unwrap() else {
        panic!("a change is an object");
    };
    Made::of_change(&change)
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// Fails on the old code: a picture a Copy added to the stick's folder was left to the
/// autosave, which doesn't know it, so it stayed, named by nothing (question 6 a).
#[test]
fn undo_removes_the_pictures_the_change_added_to_the_stick() {
    let dir = Dir::new();
    let (store, stick) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let (module, added, earlier) = (
        stick.join("module.json"),
        stick.join("pictures").join("added.png"),
        stick.join("pictures").join("earlier.png"),
    );
    write(&module, b"{}");
    write(&added, b"PNG new");
    write(&earlier, b"PNG changed");
    let out = ApplyOutcome {
        ok: true,
        files: vec![
            (module.clone(), None),
            (added.clone(), None),
            (earlier.clone(), Some(b"PNG old".to_vec())),
        ],
        ..ApplyOutcome::default()
    };
    let made = kept(&Made::of(&out, &stick, ""));
    let back = PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(back.notes.is_empty(), "{back:?}");
    assert!(!added.exists(), "the picture it added goes");
    // The module file and an earlier picture are the autosave's to put back.
    assert!(module.is_file());
    assert_eq!(fs::read(&earlier).unwrap(), b"PNG changed");
}

/// Fails on the old code: an output module's device folder a Copy made stayed, holding only
/// its `device.json` (question 6 a).
#[test]
fn undo_removes_a_device_folder_the_change_made() {
    let dir = Dir::new();
    let (store, stick) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let vjoy = dir.0.join("modules").join("vJoy 1");
    device_folder(&vjoy, "name:vjoy_1");
    write(&vjoy.join("module.json"), b"{\"device\":\"vJoy 1\"}");
    let out = ApplyOutcome {
        ok: true,
        files: vec![(vjoy.join("module.json"), None)],
        made_dirs: vec![vjoy.clone()],
        ..ApplyOutcome::default()
    };
    let made = kept(&Made::of(&out, &stick, ""));
    PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(!vjoy.exists(), "the folder it made goes");
    assert!(stick.is_dir());
}

/// Fails on the old code: the sounds folder a Copy's sound was in stayed, empty.
#[test]
fn undo_removes_a_sounds_folder_it_left_empty() {
    let dir = Dir::new();
    let (store, stick) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let sound = stick.join("sounds").join("beep.wav");
    write(&sound, b"RIFF");
    let out = ApplyOutcome {
        ok: true,
        files: vec![(sound.clone(), None)],
        ..ApplyOutcome::default()
    };
    let made = kept(&Made::of(&out, &stick, ""));
    PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(!stick.join("sounds").exists());
}

/// Fails on the old code: a file whose device's folder is gone was skipped without a word.
#[test]
fn a_file_whose_device_folder_is_gone_is_named() {
    let dir = Dir::new();
    let (store, _) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let mut change = Map::new();
    change.insert(
        "detail".into(),
        json!({"made": {"files": [{"device": "name:gone", "file": "module.json",
            "folder": "Old stick", "before": "e30=", "wrote": "x"}]}}),
    );
    let made = Made::of_change(&change);
    let back = PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert_eq!(
        back.notes,
        ["Old stick\\module.json couldn't be restored because the device's folder is gone."]
    );
}

/// A file saved again since the change is named for Undo's question, also after its device's
/// folder was renamed; after a yes it goes back as it was (question 8 a). Fails on the old
/// code: it had no such check (this does not compile on it), and its Undo left the file.
#[test]
fn a_file_saved_again_since_is_asked_about_then_put_back() {
    let dir = Dir::new();
    let (store, stick) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let vjoy = dir.0.join("modules").join("vJoy 1");
    device_folder(&vjoy, "name:vjoy_1");
    let module = vjoy.join("module.json");
    write(&module, b"{\"new\":1}");
    let out = ApplyOutcome {
        ok: true,
        files: vec![(module.clone(), Some(b"{\"old\":1}".to_vec()))],
        ..ApplyOutcome::default()
    };
    let made = kept(&Made::of(&out, &stick, ""));
    assert!(PackPort::changed_since(&imp, &made, &BTreeSet::new()).is_empty());
    write(&module, b"{\"saved\":1}");
    let renamed = dir.0.join("modules").join("vJoy one");
    fs::rename(&vjoy, &renamed).unwrap();
    assert_eq!(
        PackPort::changed_since(&imp, &made, &BTreeSet::new()),
        ["vJoy one\\module.json"]
    );
    let back = PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(back.notes.is_empty(), "{back:?}");
    assert_eq!(
        fs::read(renamed.join("module.json")).unwrap(),
        b"{\"old\":1}"
    );
}

/// The question names only files Undo will change (review 2026-12-21). Fails on the old code:
/// a file the change made that the user deleted since, a file whose mark couldn't be read,
/// and a sound an action keeps playing were all named, though Undo leaves each as it is.
#[test]
fn the_question_names_only_files_undo_will_change() {
    let dir = Dir::new();
    let (store, stick) = store(&dir);
    let world = FakeWorld::default();
    let imp = PackImport::new(&store, &world);
    let vjoy = dir.0.join("modules").join("vJoy 1");
    device_folder(&vjoy, "name:vjoy_1");
    let (module, sound) = (
        vjoy.join("module.json"),
        stick.join("sounds").join("beep.wav"),
    );
    write(&module, b"{\"new\":1}");
    write(&sound, b"RIFF");
    let out = ApplyOutcome {
        ok: true,
        files: vec![(module.clone(), None), (sound.clone(), None)],
        ..ApplyOutcome::default()
    };
    let made = kept(&Made::of(&out, &stick, ""));
    // Made by the change and deleted since: nothing for Undo to do.
    fs::remove_file(&module).unwrap();
    // Saved again since, and an action that stays plays it: Undo keeps it.
    write(&sound, b"RIFF edited");
    let sound_id = format!("{}/sounds/beep.wav", crate::modules::norm_id(STICK_ID));
    let used: BTreeSet<String> = [sound_id].into_iter().collect();
    assert!(PackPort::changed_since(&imp, &made, &used).is_empty());
    assert_eq!(
        PackPort::changed_since(&imp, &made, &BTreeSet::new()),
        ["sounds\\beep.wav"]
    );

    // A file whose mark couldn't be read when the change wrote it is not checked.
    write(&module, b"{\"saved\":1}");
    let mut change = Map::new();
    change.insert(
        "detail".into(),
        json!({"made": {"files": [{"device": "name:vjoy_1", "file": "module.json",
            "folder": "vJoy 1", "before": "e30=", "wrote": ""}]}}),
    );
    let unread = Made::of_change(&change);
    assert!(PackPort::changed_since(&imp, &unread, &BTreeSet::new()).is_empty());
}
