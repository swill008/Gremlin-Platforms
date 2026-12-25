// SPDX-License-Identifier: GPL-3.0-only

//! Move... (contract A 3.7, 10 S36, S84): the store's own steps around the Device Library's
//! folder setting. LIBHOST calls them from `move_folder`; these are the store's part.

use std::fs;

use crate::action_library::{ItemKey, NameClash};

use super::support::{press, World};

#[test]
fn moving_copies_switches_and_finish_removes_the_old_copies() {
    let w = World::new("move", vec![]);
    let old = w.folder();
    w.lib.save_to_mine(press("One"), NameClash::Ask).unwrap();
    w.lib.save_to_mine(press("Two"), NameClash::Ask).unwrap();
    fs::write(old.join("Broken.gflow"), "{ broken").unwrap();
    fs::write(old.join("notes.txt"), "kept").unwrap();
    let one_bytes = fs::read(old.join("One.gflow")).unwrap();

    let new = w.dir.path().join("Libs").join("action library");
    let moved = w.lib.follow_move(&new).unwrap();
    assert_eq!(moved.old, old);
    assert_eq!(moved.new, new);
    assert_eq!(moved.copied.len(), 3, "every .gflow, readable or not");
    assert_eq!(w.lib.folder(), new, "the store's folder is switched");
    assert_eq!(fs::read(new.join("One.gflow")).unwrap(), one_bytes);
    assert!(new.join("Broken.gflow").is_file());
    assert!(
        !new.join("notes.txt").exists(),
        "other files stay where they are"
    );
    assert_eq!(w.names(), vec!["One", "Two"], "same time: by name");

    // A write after the switch lands in the new folder.
    let three = w.lib.save_to_mine(press("Three"), NameClash::Ask).unwrap();
    assert_eq!(w.lib.path_of(&three), Some(new.join("Three.gflow")));
    assert!(new.join("Three.gflow").is_file());
    assert!(!old.join("Three.gflow").exists());

    w.lib.finish_move(moved);
    assert!(!old.join("One.gflow").exists() && !old.join("Broken.gflow").exists());
    assert!(
        old.join("notes.txt").is_file(),
        "the old folder keeps what isn't the store's"
    );
    fs::remove_file(old.join("notes.txt")).unwrap();

    // With nothing else in it, the old folder goes too.
    let w2 = World::new("move-empty", vec![]);
    let old2 = w2.folder();
    w2.lib.save_to_mine(press("Only"), NameClash::Ask).unwrap();
    let moved2 = w2
        .lib
        .follow_move(&w2.dir.path().join("elsewhere"))
        .unwrap();
    w2.lib.finish_move(moved2);
    assert!(!old2.exists(), "the empty old folder is removed");
    assert_eq!(w2.names(), vec!["Only"]);
}

#[test]
fn undo_move_puts_the_folder_back() {
    let w = World::new("move-undo", vec![]);
    let old = w.folder();
    let key = w.lib.save_to_mine(press("One"), NameClash::Ask).unwrap();
    let new = w.dir.path().join("Libs").join("action library");
    let moved = w.lib.follow_move(&new).unwrap();
    let copies = moved.copied.clone();
    assert!(copies.iter().all(|c| c.is_file()));
    w.lib.undo_move(moved);
    assert_eq!(w.lib.folder(), old);
    assert!(copies.iter().all(|c| !c.exists()), "the copies go");
    assert!(old.join("One.gflow").is_file());
    assert_eq!(w.lib.path_of(&key), Some(old.join("One.gflow")));
}

#[test]
fn a_move_into_a_folder_that_has_files_adds_beside_them() {
    let w = World::new("move-beside", vec![]);
    w.lib.save_to_mine(press("A"), NameClash::Ask).unwrap();
    let new = w.dir.path().join("Libs").join("action library");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("A.gflow"), "theirs").unwrap();
    let moved = w.lib.follow_move(&new).unwrap();
    assert_eq!(moved.copied, vec![new.join("A (2).gflow")]);
    assert_eq!(
        fs::read(new.join("A.gflow")).unwrap(),
        b"theirs",
        "no file is replaced"
    );
    assert_eq!(
        w.lib
            .items()
            .iter()
            .map(|i| i.key.clone())
            .collect::<Vec<_>>(),
        vec![ItemKey::File("A (2).gflow".to_owned())]
    );
    w.lib.finish_move(moved);
}

#[test]
fn a_move_inside_the_same_folder_copies_and_switches_nothing() {
    let w = World::new("move-same", vec![]);
    w.lib.save_to_mine(press("A"), NameClash::Ask).unwrap();
    let here = w.folder();
    let moved = w.lib.follow_move(&here).unwrap();
    assert!(moved.copied.is_empty());
    assert_eq!(w.lib.folder(), here);
    w.lib.finish_move(moved);
    assert!(here.join("A.gflow").is_file(), "finish removes nothing");
}
