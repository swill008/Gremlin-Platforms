// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library over the test-mode program, on real folders in a temporary home
//! (contract A 5.4): the store the program installs, its folder beside the Device Library's,
//! its change notice. Nothing here touches the user's own folders.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use gremlin_core::action_library::{
    read_gflow, write_gflow, FileUse, ItemOrigin, LibraryItem, NameClash, SavedAt, SavedFlow,
};
use gremlin_core::notices::{Delivery, Topic};

use crate::program_screens::tests::{world, World};

/// The golden flow (`test/golden_files/flows/short_long_press.gflow`).
const GOLDEN: &str = include_str!("../../../../../test/golden_files/flows/short_long_press.gflow");

fn flow(name: &str) -> SavedFlow {
    let mut flow = read_gflow(GOLDEN).unwrap().0;
    flow.name = name.to_owned();
    flow
}

/// A Mine file as the store writes it, put in `folder` with `std::fs` (a file put there by hand).
fn put_file(folder: &Path, name: &str) -> Vec<u8> {
    std::fs::create_dir_all(folder).unwrap();
    let text = write_gflow(
        &flow(name),
        FileUse::Folder(ItemOrigin::Mine, SavedAt(1_766_577_600)),
        "1.2.3",
    );
    std::fs::write(folder.join(format!("{name}.gflow")), &text).unwrap();
    text.into_bytes()
}

/// Counts the notices of [`Topic::ActionLibraryChanged`] the world's hub carries.
fn count_changes(w: &World) -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    w.notices.subscribe(
        Topic::ActionLibraryChanged,
        Delivery::Direct,
        Arc::new(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
        }),
    );
    count
}

fn changes(count: &AtomicUsize) -> usize {
    count.load(Ordering::SeqCst)
}

/// The store's Mine and Imported items: the folder's files, without E's built-in flows, which
/// every store lists from the start (16 S165).
fn folder_items(store: &ActionLibrary) -> Vec<LibraryItem> {
    store
        .items()
        .into_iter()
        .filter(|item| item.origin != ItemOrigin::BuiltIn)
        .collect()
}

/// 10 S84, 16 S170: the program's store is over the folder beside the Device Library's; a file
/// put there by hand shows after `reload()`. Fails on the old code: no store was installed
/// (`ProgramLibrary` had no `action_library`).
#[test]
fn the_installed_store_reads_the_folder_beside_the_device_library() {
    let w = world("al-install");
    let library = w.install();
    let folder = w.folders.action_library_dir();
    assert_eq!(library.action_library.folder(), folder);
    assert_eq!(folder.parent(), w.folders.library_dir().parent());
    assert!(folder_items(&library.action_library).is_empty());
    put_file(&folder, "Mine one");
    assert!(library.action_library.reload());
    let items = folder_items(&library.action_library);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].flow.name, "Mine one");
    w.finish();
}

/// 3.8: `Topic::ActionLibraryChanged` once per save, rename, delete, import and changed reload,
/// and none for a reload that found nothing new. Fails on the old code: no topic, no store.
#[test]
fn the_change_notice_follows_each_change() {
    let w = world("al-notice");
    let library = w.install();
    let store = &library.action_library;
    let count = count_changes(&w);
    let key = store.save_to_mine(flow("Toggle"), NameClash::Ask).unwrap();
    assert_eq!(changes(&count), 1, "save");
    let key = store.rename(&key, "Toggle two").unwrap();
    assert_eq!(changes(&count), 2, "rename");
    let exported: PathBuf = w.dir.join("out.gflow");
    store.export(&key, &exported).unwrap();
    assert_eq!(changes(&count), 2, "export changes no list");
    let report = store.import_files(&[exported]);
    assert_eq!(report.added.len(), 1, "{report:?}");
    assert_eq!(changes(&count), 3, "import");
    store.delete(&key).unwrap();
    assert_eq!(changes(&count), 4, "delete");
    assert!(!store.reload());
    assert_eq!(changes(&count), 4, "a reload that found nothing");
    put_file(&w.folders.action_library_dir(), "By hand");
    assert!(store.reload());
    assert_eq!(changes(&count), 5, "a reload that found a file");
    w.finish();
}

// ---- Move... (10 S36, S84; contract A 3.7) ------------------------------------------------

use gremlin_core::config::Value as Setting;
use gremlin_ui::backends::device_library::{LibraryOwners, SettingsChange};

fn move_to(library: &crate::library_wiring::ProgramLibrary, folder: &Path) -> Result<(), String> {
    library
        .library_owners
        .set_settings(&SettingsChange {
            keep: None,
            default_parts: None,
            folder: Some(folder.display().to_string()),
        })
        .map_err(|error| error.to_string())
}

/// The files named `*.gflow` in a folder that may not exist.
fn gflow_files(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".gflow"))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// 10 S84, 16 S170, 01 S124: Move... of the Device Library takes the Action Library's files to
/// the folder beside the new one, byte for byte; the old folder is gone and the store lists the
/// file from its new place. Fails on the old code: `move_folder` wrote only the folder setting,
/// so the file stayed in the old folder (this test compiles there: an old-code proof).
#[test]
fn moving_the_device_library_moves_the_action_library() {
    let w = world("al-move");
    crate::shell::start_steps::register_settings(&w.config, &w.folders).expect("registered");
    let library = w.install();
    let old = w.folders.action_library_dir();
    let bytes = put_file(&old, "Mine one");
    assert!(library.action_library.reload());
    let target = w.dir.join("moved library");
    move_to(&library, &target).unwrap();
    let new = w.dir.join("action library");
    assert_eq!(std::fs::read(new.join("Mine one.gflow")).unwrap(), bytes);
    assert!(!old.exists(), "the old Action Library folder is gone");
    assert_eq!(library.action_library.folder(), new);
    let items = folder_items(&library.action_library);
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].flow.name, "Mine one");
    assert_eq!(
        w.folders.action_library_dir(),
        new,
        "the rule follows the setting"
    );
    w.finish();
}

/// 3.7 steps 1-3 through `move_folder` itself: after an Ok move the old folder is gone (so
/// `finish_move` got the copy result out of the closure); when the folder setting can't be kept
/// the old folder keeps its files, the new one holds none, and the store is still on the old one.
/// Fails on the old code: `move_folder` had no store steps.
#[test]
fn the_copy_result_leaves_the_closure_for_finish_move() {
    // The setting is not registered, so writing it fails: the move is undone.
    let w = world("al-move-undo");
    let library = w.install();
    let old = w.folders.action_library_dir();
    let bytes = put_file(&old, "Keep me");
    let target = w.dir.join("refused library");
    assert!(
        move_to(&library, &target).is_err(),
        "the setting can't be kept"
    );
    assert_eq!(std::fs::read(old.join("Keep me.gflow")).unwrap(), bytes);
    assert!(gflow_files(&w.dir.join("action library")).is_empty());
    assert_eq!(library.action_library.folder(), old);
    assert!(!target.join("library.json").exists(), "nothing moved");
    w.finish();

    // The setting is kept: the copies are removed from the old folder at the end.
    let w = world("al-move-finish");
    crate::shell::start_steps::register_settings(&w.config, &w.folders).expect("registered");
    let library = w.install();
    let old = w.folders.action_library_dir();
    put_file(&old, "One");
    put_file(&old, "Two");
    std::fs::write(old.join("notes.txt"), "stays").unwrap();
    move_to(&library, &w.dir.join("kept library")).unwrap();
    let new = w.dir.join("action library");
    assert_eq!(gflow_files(&new), ["One.gflow", "Two.gflow"]);
    assert!(gflow_files(&old).is_empty());
    assert!(
        old.join("notes.txt").exists(),
        "other files stay where they are"
    );
    assert_eq!(
        w.config
            .value("global", "files", "device-library-folder")
            .unwrap(),
        Setting::path(&w.dir.join("kept library").display().to_string())
    );
    w.finish();
}

/// 3.7 step 1: the Device Library moved within one parent (`device library` to `other
/// library`) leaves the Action Library where it is, its file untouched. Fails on the old code:
/// the rule that names the folder from the Device Library's did not exist.
#[test]
fn a_move_inside_the_same_parent_leaves_the_action_library_where_it_is() {
    let w = world("al-move-same");
    crate::shell::start_steps::register_settings(&w.config, &w.folders).expect("registered");
    let library = w.install();
    let old = w.folders.action_library_dir();
    let bytes = put_file(&old, "Stay");
    let parent = w.folders.library_dir().parent().unwrap().to_path_buf();
    move_to(&library, &parent.join("other library")).unwrap();
    assert_eq!(w.folders.action_library_dir(), old);
    assert_eq!(library.action_library.folder(), old);
    assert_eq!(std::fs::read(old.join("Stay.gflow")).unwrap(), bytes);
    w.finish();
}

// ---- Working beside the running profile (16 S174, S175, S179) -----------------------------

use gremlin_core::action_library::ActionLibrary;
use gremlin_core::clock::Clock;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::file_refs::Places;
use gremlin_core::notices::NoticeHub;
use gremlin_ui::backends::main_backend::RunPort;

use crate::main_run::tests::World as RunWorld;

const PROFILE: &str = include_str!("../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");

/// The store the program installs, over the folders of a Run test world (its own temporary home).
fn store_of(rig: &RunWorld) -> (Arc<ActionLibrary>, DataFolders) {
    let folders = DataFolders::new(rig.dir.clone(), None);
    let clock: Arc<dyn Clock> = Arc::new(rig.clock.clone());
    let notices: Arc<dyn NoticeHub> = Arc::clone(&rig.notices);
    let places = Places::new(r"C:\Users\Zed", r"C:\Users\Zed\profiles");
    let store = super::install_action_library(&folders, "1.2.3", places, notices, clock);
    (store, folders)
}

/// Every call the Library makes, each of which must answer Ok.
fn every_call(store: &ActionLibrary, dir: &Path) {
    let key = store.save_to_mine(flow("Toggle"), NameClash::Ask).unwrap();
    let copy = store.duplicate_to_mine(&key).unwrap();
    let copy = store.rename(&copy, "Toggle renamed").unwrap();
    store.describe(&copy, "Changed words").unwrap();
    let out = dir.join("out.gflow");
    store.export(&copy, &out).unwrap();
    let report = store.import_files(&[out]);
    assert!(report.refused.is_empty(), "{report:?}");
    for item in folder_items(store) {
        store.delete(&item.key).unwrap();
    }
    assert!(folder_items(store).is_empty());
}

/// A listing of a folder's files with their sizes (a folder that is not there is empty).
fn listing(folder: &Path) -> Vec<(String, u64)> {
    let mut rows: Vec<(String, u64)> = std::fs::read_dir(folder)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        e.metadata().map(|m| m.len()).unwrap_or(0),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    rows.sort();
    rows
}

fn start_rig(tag: &str) -> RunWorld {
    let rig = RunWorld::new(tag);
    let path = rig.host.dir.0.join("open.xml");
    std::fs::write(&path, PROFILE).unwrap();
    rig.host.host.load(&path).unwrap();
    rig.engine.follow_open_profile(
        rig.host.host.snapshot_text().unwrap(),
        rig.host.host.profile_path(),
    );
    rig
}

/// 16 S175: with the Run going, save, duplicate, rename, describe, import, export and delete all
/// answer Ok, and the Run (state, mode) and the open profile (text, changed mark) are as they were.
/// Fails on the old code: no store.
#[test]
fn the_library_works_while_the_profile_is_running() {
    let rig = start_rig("al-run");
    let (store, _folders) = store_of(&rig);
    rig.start(&rig.run.current_mode()).unwrap();
    rig.heard();
    assert!(rig.run.is_running());
    let text = rig.host.host.snapshot_text().unwrap();
    let unsaved = rig.host.host.has_unsaved_changes();
    let state = rig.engine.state()["run"].clone();
    every_call(&store, &rig.dir);
    assert!(rig.run.is_running(), "the Run goes on");
    assert_eq!(rig.engine.state()["run"], state);
    assert_eq!(rig.host.host.snapshot_text().unwrap(), text);
    assert_eq!(rig.host.host.has_unsaved_changes(), unsaved);
    rig.run
        .input_call(&gremlin_ui::main_window::backend::InputCommand::Stop)
        .unwrap();
    rig.heard();
}

/// 16 S174 (last sentence), S179: after every store call the history folder's files and the open
/// profile's text and changed mark are as before. Fails on the old code: no store.
#[test]
fn the_library_writes_nothing_to_history_and_changes_no_profile() {
    let rig = start_rig("al-history");
    let (store, folders) = store_of(&rig);
    let history = folders.history_dir();
    let before = listing(&history);
    let text = rig.host.host.snapshot_text().unwrap();
    let unsaved = rig.host.host.has_unsaved_changes();
    every_call(&store, &rig.dir);
    assert_eq!(listing(&history), before, "History's files");
    assert!(
        std::fs::read_dir(&history).map_or(true, |mut rd| rd.next().is_none()),
        "History's folder holds nothing"
    );
    assert_eq!(rig.host.host.snapshot_text().unwrap(), text);
    assert_eq!(rig.host.host.has_unsaved_changes(), unsaved);
}
