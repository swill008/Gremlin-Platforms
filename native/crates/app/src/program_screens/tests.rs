// SPDX-License-Identifier: GPL-3.0-only

//! The History, Library, Export / Import Device, What's New and edit-lock installs over the
//! test-mode runtime (fake drivers, no window).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;

use super::*;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};
use crate::search_health;

/// The program over its fakes in a temporary folder.
pub(crate) struct World {
    pub(crate) dir: PathBuf,
    pub(crate) runtime: Runtime,
    pub(crate) config: Arc<Config>,
    pub(crate) notices: Arc<dyn NoticeHub>,
    pub(crate) folders: Arc<DataFolders>,
    pub(crate) clock: Arc<dyn Clock>,
}

pub(crate) fn world(tag: &str) -> World {
    let dir = std::env::temp_dir().join(format!("gremlin-j3-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let folders = Arc::new(DataFolders::new(dir.clone(), Some(Arc::clone(&config))));
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = Runtime::build_test_mode(
        TestInputs {
            clock: Arc::clone(&clock),
            config: Arc::clone(&config),
            notices: Arc::clone(&notices),
            main,
        },
        &Options {
            no_hooks: true,
            user_folder: dir.clone(),
            folders: Some(Arc::clone(&folders)),
        },
    )
    .unwrap();
    World {
        dir,
        runtime,
        config,
        notices,
        folders,
        clock,
    }
}

impl World {
    pub(crate) fn finish(self) {
        self.runtime.shutdown(Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    /// The history, library and pack installs over the program's one open profile.
    pub(crate) fn install(&self) -> ProgramLibrary {
        let profile = search_health::install_program(
            &self.runtime,
            &self.config,
            &self.notices,
            Some(&self.folders),
            &self.clock,
        )
        .expect("the open profile");
        let history = self.runtime.history().expect("History");
        let names = install_device_names(
            &self.runtime,
            &self.config,
            &self.notices,
            &profile,
            &self.dir,
        )
        .expect("the device names");
        let owners = install_owners(&self.runtime, &self.notices, &profile).expect("the owners");
        install_history_library(HistoryLibraryParts {
            runtime: &self.runtime,
            config: &self.config,
            notices: &self.notices,
            folders: &self.folders,
            clock: &self.clock,
            profile,
            record: search_health::program_recorder(&history.history),
            aliases: names.aliases,
            owners,
            install_root: &self.dir,
            version: "1.2.3",
            modules: self.dir.join("modules"),
            test_mode: true,
        })
        .expect("the install")
    }
}

#[test]
fn history_the_library_and_the_pack_window_are_installed() {
    let w = world("install");
    let library = w.install();
    assert!(gremlin_ui::history_window::backend().is_some());
    assert!(gremlin_ui::device_pack_window::backend().is_some());
    // The Device Library's model is made over the owners; with no QML engine (address 0) the
    // context property cannot be set, and nothing else goes wrong.
    assert!(!install_library_model(0, &w.runtime, &w.notices, &library));
    // Models that do not run on a Qt loop here: a refresh and History's Clear reach none.
    gremlin_ui::device_library_model::refresh_all();
    gremlin_ui::device_library_model::history_cleared();
    // The Device Mapping Editor's pairing: the mapped-control models read the open profile.
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
    )
    .expect("the open profile");
    install_device_map_pairing(&w.runtime, &profile, &library);
    assert!(gremlin_ui::mapped_model::pairing().is_some());
    // No QML engine: the model's context property cannot be set.
    assert!(!install_updater_model(0));
    w.finish();
}

#[test]
fn a_module_file_written_through_the_store_is_kept_by_the_programs_history() {
    let w = world("module-history");
    let _library = w.install();
    let store = w.runtime.store().expect("the module store");
    let history = &w.runtime.history().expect("History").history;
    let dir = store
        .ensure_device_dir("Left stick", "00000000-0000-0000-0000-0000000000a1")
        .unwrap();
    let path = dir.join("module.json");
    let changed = store
        .update_path(
            &path,
            &mut |doc| {
                doc.insert("kind".into(), "control.hardware".into());
                doc.insert("device".into(), "Left stick".into());
                true
            },
            "test",
            false,
        )
        .unwrap();
    assert!(changed);
    // A deleted module file is kept (08 S12): the whole file is the entry.
    store.delete_path(&path, "test").unwrap();
    history.flush();
    assert!(
        !history.entries(Some("modules")).is_empty(),
        "the write is a History entry"
    );
    w.finish();
}

#[test]
fn the_edit_lock_follows_the_run() {
    let w = world("lock");
    install_edit_lock(&w.runtime);
    let backend = edit_lock::backend().expect("the lock");
    assert!(!backend.locked(), "nothing runs");
    assert_eq!(backend.owner(), 0, "no main window backend yet");
    set_backend_owner(7);
    assert_eq!(backend.owner(), 7);
    set_backend_owner(0);
    w.finish();
}

#[test]
fn the_device_names_and_the_viewer_are_installed_over_the_programs_owners() {
    let w = world("names");
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
    )
    .expect("the open profile");
    // The shipped database is read from the program's folder (the repository root here).
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = install_device_names(&w.runtime, &w.config, &w.notices, &profile, &root)
        .expect("the device names");
    assert!(device_names::program().is_some());
    // No alias: the shown name is the default; one set through the owner is read back.
    let key = "00000000-0000-0000-0000-0000000000a1";
    assert_eq!(names.aliases.display_name(key, "Stick").unwrap(), "Stick");
    assert_eq!(names.aliases.set_alias(key, "My stick").unwrap(), "");
    assert_eq!(
        names.aliases.display_name(key, "Stick").unwrap(),
        "My stick"
    );
    // The vJoy Viewer's lists read the same owners.
    let owners = install_owners(&w.runtime, &w.notices, &profile).expect("the owners");
    assert!(install_viewer(
        &w.runtime,
        &profile,
        &names,
        &owners,
        &w.dir.join("modules")
    )
    .is_some());
    w.finish();
}
