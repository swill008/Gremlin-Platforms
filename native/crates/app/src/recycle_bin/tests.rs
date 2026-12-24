// SPDX-License-Identifier: GPL-3.0-only

//! The one Recycle Bin owner: refused outside the real program, and in test mode every caller's
//! path goes to test mode's own Recycle Bin (W-13). Nothing here reaches the real Recycle Bin or
//! the user's own folders: the homes are temporary and marked.

use std::path::PathBuf;

use super::*;

/// A folder of its own inside the test processes' one fake home.
fn inside(bin: &FakeBin, tag: &str) -> PathBuf {
    let dir = bin
        .folder()
        .parent()
        .unwrap()
        .join(format!("recycle-bin-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A test is never the real program, so with no test-mode Recycle Bin the real one is refused
/// and the file stays where it is (the plugin copy had no such guard). Fails on the old code:
/// there is no `recycle_bin` module, and the plugin host's copy went straight to the shim.
#[test]
fn refuses_when_real_mode_is_refused() {
    let dir = std::env::temp_dir().join(format!("recycle-bin-refuses-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("keep.txt");
    std::fs::write(&file, b"x").unwrap();
    assert_eq!(
        recycle_with(None, &file),
        Err(real_mode::REFUSED_TEXT.to_owned())
    );
    assert!(file.exists(), "a refused call moved the file");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// W-13: test mode switches its own Recycle Bin on at its start, right after the home passed the
/// marker check (13 S137) and before anything else is made, so no press in a test copy can reach
/// the real Recycle Bin. Fails on 3c6f96331: test mode's Recycle Bin was the real port.
#[test]
fn test_mode_switches_its_recycle_bin_on_after_the_marked_home_check() {
    let program = include_str!("../shell/program.rs");
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    let checked = at("test_home::check_marked(&self.user_profile)");
    let switched = at("fake_bin::switch_on(&self.user_profile)");
    assert!(checked < switched);
    assert!(switched < at("std::fs::create_dir_all(&self.user_folder)"));
}

/// W-13: with test mode's Recycle Bin on, [`recycle`] moves the path into it and records it; a
/// path outside the test home is refused by the fake itself (never handed to the real one, so the
/// answer is not the real port's refusal) and stays.
#[test]
fn in_test_mode_recycle_reaches_the_fake_and_never_the_real_one() {
    let bin = fake_bin::test_bin();
    let dir = inside(bin, "direct");
    let file = dir.join("old.log");
    std::fs::write(&file, b"x").unwrap();
    recycle(&file).unwrap();
    assert!(!file.exists());
    assert!(bin.sent().iter().any(|s| s.path == file));
    let outside = std::env::temp_dir().join(format!("recycle-bin-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let kept = outside.join("keep.txt");
    std::fs::write(&kept, b"x").unwrap();
    let why = recycle(&kept).unwrap_err();
    assert_ne!(why, real_mode::REFUSED_TEXT);
    assert!(why.contains("only what is inside the test home"), "{why}");
    assert!(kept.is_file());
    assert!(!bin.sent().iter().any(|s| s.path == kept));
    let _ = std::fs::remove_dir_all(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Guard 3: in test mode the other two callers reach the fake too: Log Files' Clear (the ports
/// the program installs) and a plugin's Remove (the plugin host's own error text kept for a
/// refusal).
#[test]
fn log_files_clear_and_plugin_remove_reach_the_fake_in_test_mode() {
    let bin = fake_bin::test_bin();
    let dir = inside(bin, "callers");
    let folders = gremlin_core::data_folder::DataFolders::new(dir.clone(), None);
    folders.ensure_data_folders();
    let log = folders.logs_dir().join("old.log");
    std::fs::create_dir_all(folders.logs_dir()).unwrap();
    std::fs::write(&log, b"line").unwrap();
    let ports = crate::log_files_host::ports(&folders, None);
    (ports.recycle)(&log).unwrap();
    assert!(!log.exists());
    let plugin = folders.plugins_dir().join("Some Plugin");
    std::fs::create_dir_all(&plugin).unwrap();
    std::fs::write(plugin.join("plugin.json"), b"{}").unwrap();
    crate::plugin_host::program::folder_to_recycle_bin(&plugin).unwrap();
    assert!(!plugin.exists());
    let sent: Vec<PathBuf> = bin.sent().into_iter().map(|s| s.path).collect();
    assert!(sent.contains(&log), "{sent:?}");
    assert!(sent.contains(&plugin), "{sent:?}");
    // A refusal keeps the plugin host's own words around the fake's.
    let outside = std::env::temp_dir().join(format!("recycle-bin-plugin-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let why = crate::plugin_host::program::folder_to_recycle_bin(&outside).unwrap_err();
    assert!(
        why.starts_with("The plugin's folder could not go to the Recycle Bin: "),
        "{why}"
    );
    assert!(outside.is_dir());
    let _ = std::fs::remove_dir_all(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}
