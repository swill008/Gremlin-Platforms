// SPDX-License-Identifier: GPL-3.0-only

//! Move... (10 S36): the copy, the undo of a failed copy and the removal of the old own files,
//! on real temporary folders. (`Library::move_to` over the program's owners is tested in
//! `app/src/library_wiring/tests.rs`.)

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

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
    assert!(!is_inside(
        &base.with_file_name("gremlin-libmove-inside-x"),
        &base
    ));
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
    assert_eq!(
        fs::read(target.join("Stick A").join("one.gmap")).unwrap(),
        b"pack"
    );
    assert_eq!(
        fs::metadata(source.join("library.json"))
            .unwrap()
            .modified()
            .unwrap(),
        fs::metadata(target.join("library.json"))
            .unwrap()
            .modified()
            .unwrap()
    );
    // A changed file is copied again.
    fs::write(source.join("library.json"), b"{\"a\": 1}").unwrap();
    sync(&source, &target).unwrap();
    assert_eq!(
        fs::read(target.join("library.json")).unwrap(),
        b"{\"a\": 1}"
    );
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
    assert!(
        source.join("Other").join("keep.txt").is_file(),
        "anything else stays"
    );
    assert!(
        source.is_dir(),
        "the folder stays while something else is in it"
    );
}

fn old_folder_with_own_files(tag: &str) -> PathBuf {
    let source = temp(tag).join("old");
    fs::create_dir_all(source.join("Stick A")).unwrap();
    fs::write(
        source.join("library.json"),
        br#"{"format": 1, "devices": [{"name": "Stick A", "setups": []}]}"#,
    )
    .unwrap();
    fs::write(source.join("Stick A").join("one.gmap"), b"pack").unwrap();
    source
}

#[test]
fn the_move_returns_before_the_slow_removal_finishes_and_the_removal_still_happens() {
    use crate::sync::Event;
    use std::sync::Arc;
    use std::time::Duration;
    let source = old_folder_with_own_files("slow");
    let target = temp("slow-target");
    let gate = Arc::new(Event::new());
    let handle = Arc::new(std::sync::Mutex::new(None));
    let (gate_in, handle_in) = (Arc::clone(&gate), Arc::clone(&handle));
    // A removal held back by the gate, started on the program's thread owner.
    let slow = move |path: PathBuf| -> CoreResult<()> {
        let gate = Arc::clone(&gate_in);
        let started = threads::start(
            "Device Library test slow removal",
            move || {
                gate.wait_timeout(Duration::from_secs(10));
                remove_own(&path);
            },
            None,
        )?;
        *handle_in.lock().unwrap() = Some(started);
        Ok(())
    };
    after_switch(&source, &target, &slow);
    // Returned with the removal still waiting: nothing has been removed yet.
    assert!(source.join("library.json").is_file());
    assert!(source.join("Stick A").join("one.gmap").is_file());
    gate.set();
    let started = handle
        .lock()
        .unwrap()
        .take()
        .expect("the removal was started");
    assert!(started.wait(Duration::from_secs(10)), "the removal ends");
    assert!(!source.join("library.json").exists());
    assert!(!source.exists(), "the empty old folder goes too");
}

#[test]
fn the_real_removal_runs_on_a_named_program_thread() {
    use std::time::Duration;
    let source = old_folder_with_own_files("real");
    start_removal(source.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while source.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!source.exists());
}

#[test]
fn a_removal_that_could_not_start_is_logged_as_pythons_step_failure_and_not_raised() {
    let source = old_folder_with_own_files("fail");
    let target = temp("fail-target");
    let error = GremlinError::ThreadStart {
        name: "x".into(),
        source: io::Error::new(io::ErrorKind::OutOfMemory, "no memory"),
    };
    assert_eq!(
        removal_failure_text(&error),
        "Device Library: remove old Device Library failed (can't start new thread)"
    );
    let called = std::sync::atomic::AtomicBool::new(false);
    after_switch(&source, &target, &|_| {
        called.store(true, std::sync::atomic::Ordering::SeqCst);
        Err(GremlinError::ThreadStart {
            name: "x".into(),
            source: io::Error::new(io::ErrorKind::OutOfMemory, "no memory"),
        })
    });
    assert!(called.load(std::sync::atomic::Ordering::SeqCst));
    assert!(
        source.join("library.json").is_file(),
        "nothing removed when it could not start"
    );
}
