// SPDX-License-Identifier: GPL-3.0-only

//! Move... (10 S36): the copy, the undo of a failed copy and the removal of the old own files,
//! on real temporary folders. (`Library::move_to` over the program's owners is tested in
//! `app/src/library_wiring/tests.rs`.)

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-libmove-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_folder_inside_the_library_folder_is_inside_it() {
    let base = temp("inside");
    assert!(is_inside(&base.join("a").join("b"), &base));
    assert!(is_inside(&base, &base));
    assert!(!is_inside(&temp("inside-other"), &base));
    // A folder that only starts with the same letters is not inside it.
    assert!(!is_inside(&base.with_file_name("gremlin-libmove-inside-x"), &base));
}

#[test]
fn sync_copies_what_is_missing_or_differs_and_keeps_the_time() {
    let dir = temp("sync");
    let (source, target) = (dir.join("from"), dir.join("to"));
    fs::create_dir_all(source.join("Stick A")).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(source.join("library.json"), b"{}").unwrap();
    fs::write(source.join("Stick A").join("one.gmap"), b"pack").unwrap();
    sync(&source, &target).unwrap();
    assert_eq!(fs::read(target.join("Stick A").join("one.gmap")).unwrap(), b"pack");
    assert_eq!(
        fs::metadata(source.join("library.json")).unwrap().modified().unwrap(),
        fs::metadata(target.join("library.json")).unwrap().modified().unwrap()
    );
    // A changed file is copied again.
    fs::write(source.join("library.json"), b"{\"a\": 1}").unwrap();
    sync(&source, &target).unwrap();
    assert_eq!(fs::read(target.join("library.json")).unwrap(), b"{\"a\": 1}");
}

#[test]
fn a_failed_copy_takes_away_only_what_it_copied() {
    let dir = temp("undo");
    let target = dir.join("to");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("mine.txt"), b"mine").unwrap();
    let before = below(&target);
    fs::create_dir_all(target.join("Stick A")).unwrap();
    fs::write(target.join("Stick A").join("one.gmap"), b"pack").unwrap();
    undo_copy(&target, &before, false);
    assert!(target.join("mine.txt").is_file());
    assert!(!target.join("Stick A").exists());
    // A folder this made goes too.
    undo_copy(&target, &below(&target), true);
    assert!(target.join("mine.txt").is_file(), "what was there stays");
}

#[test]
fn the_old_folder_loses_only_the_librarys_own_files() {
    let dir = temp("own");
    let source = dir.join("old");
    fs::create_dir_all(source.join("Stick A")).unwrap();
    fs::create_dir_all(source.join("Other")).unwrap();
    fs::write(
        source.join("library.json"),
        br#"{"format": 1, "devices": [{"name": "Stick A", "setups": []}]}"#,
    )
    .unwrap();
    fs::write(source.join("Stick A").join("one.gmap"), b"pack").unwrap();
    fs::write(source.join("Other").join("keep.txt"), b"not ours").unwrap();
    remove_own(&source);
    assert!(!source.join("library.json").exists());
    assert!(!source.join("Stick A").exists());
    assert!(source.join("Other").join("keep.txt").is_file(), "anything else stays");
    assert!(source.is_dir(), "the folder stays while something else is in it");
}
