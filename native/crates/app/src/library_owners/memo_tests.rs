// SPDX-License-Identifier: GPL-3.0-only

//! What the Device Library's owners remember (10 S78, S82): an unchanged saved profile is
//! never parsed again for "Used in these profiles"; a changed one is.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::history::{FolderFiles, History};
use gremlin_core::library::DiskFs;
use gremlin_core::library_profiles::ProfileFiles;

use super::*;
use crate::library_host::HistorySteps;
use crate::library_store::tests::{shared_store, write_layout, NoHistoryHost};
use crate::library_store::EnvOf;
use crate::profile_host::tests::{world, TestHistory, World};
use crate::profile_host::AppProfileFiles;

const PROFILE: &[u8] = include_bytes!("../library_store/testdata/e2e_in.xml");
const GUID: &str = "97b77b40-07d8-11f0-8028-444553540000";

struct NoOs;

impl LibraryOs for NoOs {
    fn forget(&self, _name: &str, _guid: &str) {}
    fn vjoy_ids(&self) -> Vec<i64> {
        Vec::new()
    }
    fn split_ratio(&self, _name: &str, default: f64) -> f64 {
        default
    }
    fn save_split(&self, _name: &str, _value: f64) {}
    fn move_folder(&self, _target: &str) -> Result<(), gremlin_core::library::MoveError> {
        Ok(())
    }
    fn logical_changed(&self) {}
}

/// The profile files, counting every file read.
struct Counting {
    inner: AppProfileFiles,
    reads: Arc<AtomicUsize>,
}

impl ProfileFiles for Counting {
    fn profile_files(&self) -> io::Result<Vec<String>> {
        self.inner.profile_files()
    }
    fn recent(&self) -> Vec<String> {
        self.inner.recent()
    }
    fn is_file(&self, path: &str) -> bool {
        self.inner.is_file(path)
    }
    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.read(path)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<()> {
        self.inner.write(path, bytes)
    }
}

/// 10 S78: "Used in these profiles" reads a saved profile's file once while it is as it
/// was (path, time, size), and again when it changed. Fails on the old code: every read
/// parsed every saved profile, and the matching ones twice.
#[test]
fn an_unchanged_saved_profile_is_not_read_again_and_a_changed_one_is() {
    let (owners, reads, file, root, _world) = rig();
    let path = file.display().to_string();
    let first = owners.saved_row(&path, GUID);
    let after_first = reads.load(Ordering::SeqCst);
    assert!(after_first > 0, "the first look reads the file");
    let again = owners.saved_row(&path, GUID);
    assert_eq!(again, first);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        after_first,
        "an unchanged file is not read again"
    );
    let mut longer = PROFILE.to_vec();
    longer.extend_from_slice(b"\n<!-- changed -->\n");
    std::fs::write(&file, longer).unwrap();
    owners.saved_row(&path, GUID);
    assert!(
        reads.load(Ordering::SeqCst) > after_first,
        "a changed file is read again"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 10 S78: a profile file that isn't there is asked again, not remembered; the taken-out
/// pictures remembered are bounded; the stick's settings now are read with the open profile
/// when the active mark's profile is gone. Each fails on the old code.
#[test]
fn failures_are_not_remembered_pictures_are_bounded_and_a_gone_profile_is_the_open_one() {
    let (owners, _reads, file, root, _world) = rig();
    let gone = root.join("gone.xml").display().to_string();
    assert_eq!(owners.saved_row(&gone, GUID), None);
    assert_eq!(owners.memo().counts().2, 0, "a failed read is not kept");
    for n in 0..(super::configs::KEPT_PICTURES + 50) {
        owners
            .memo()
            .keep_picture(format!("k{n}"), file.clone(), format!("u{n}"));
    }
    assert_eq!(owners.memo().counts().1, super::configs::KEPT_PICTURES);
    owners.memo().clear_readings();
    assert_eq!(owners.memo().counts().0, 0);
    let stick = gremlin_core::library::DeviceRow {
        key: "k".into(),
        name: "Stick".into(),
        description: String::new(),
        state: "connected".into(),
        guid: GUID.into(),
        module: String::new(),
        built_in: false,
        own_name: "Stick".into(),
        renamed: false,
        seen: String::new(),
        setups: Vec::new(),
        active: Some(gremlin_core::library::Active {
            setup: "s".into(),
            profile: gone,
            module: String::new(),
            bindings: "b".into(),
            model: String::new(),
        }),
    };
    assert_eq!(owners.host.named_profile(&stick), None);
    let _ = std::fs::remove_dir_all(&root);
}

/// The owners over a saved profile file; the world holds that file's folder while it lives.
fn rig() -> (AppLibraryOwners, Arc<AtomicUsize>, PathBuf, PathBuf, World) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "gremlin-libmemo-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let (modules, library): (PathBuf, PathBuf) = (root.join("modules"), root.join("library"));
    for dir in [&modules, &library] {
        std::fs::create_dir_all(dir).unwrap();
    }
    write_layout(&modules);
    let store = shared_store(modules.clone());
    let w = world("libmemo", 0);
    let file = w.dir.0.join("e2e.xml");
    std::fs::write(&file, PROFILE).unwrap();
    let shared: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let history = History::shared(
        Box::new(FolderFiles::new(w.dir.0.join("history"))),
        Arc::new(NoHistoryHost),
        Arc::clone(&shared),
    );
    let reads = Arc::new(AtomicUsize::new(0));
    let host = LibraryHost::new(
        Box::new(DiskFs::new(&library)),
        Box::new(EnvOf(Arc::clone(&store))),
        Arc::clone(&shared),
        Arc::clone(&w.host),
        Arc::new(Counting {
            inner: AppProfileFiles::new(w.dir.0.clone(), Vec::new(), Arc::clone(&shared)),
            reads: Arc::clone(&reads),
        }),
        Arc::new(TestHistory(Arc::clone(&w.env))),
        Arc::new(HistorySteps::new(Arc::clone(&history))),
        None,
    );
    let owners = AppLibraryOwners::new(
        Arc::new(host),
        store,
        history,
        shared,
        modules,
        library,
        root.join("photos"),
        Arc::new(NoOs),
    );
    (owners, reads, file, root, w)
}
