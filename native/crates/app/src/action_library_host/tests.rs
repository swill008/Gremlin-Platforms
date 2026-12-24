// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library over the test-mode program, on real folders in a temporary home
//! (contract A 5.4): the store the program installs, its folder beside the Device Library's,
//! its change notice. Nothing here touches the user's own folders.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use gremlin_core::action_library::{
    read_gflow, write_gflow, FileUse, ItemOrigin, NameClash, SavedAt, SavedFlow,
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
    assert!(library.action_library.items().is_empty());
    put_file(&folder, "Mine one");
    assert!(library.action_library.reload());
    let items = library.action_library.items();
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
