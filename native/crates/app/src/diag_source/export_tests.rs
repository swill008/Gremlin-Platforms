// SPDX-License-Identifier: GPL-3.0-only

//! The zip's device exports (D-THREADS-S3) over the app's real owners: the module store on a
//! temporary modules folder and the open profile's owner, watched for when the profile is lent
//! and when a .gmap is built.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::device_pack::{ExportWorld, PackStore, PackWorld};
use gremlin_core::device_zip::GmapEnv;
use gremlin_core::file_refs::Places;
use gremlin_core::import_undo::ImportUndo;
use gremlin_core::library_build::{ExportPort, SaveFailure};
use gremlin_ui::backends::device_pack::{Changed, OpenProfile};

use super::*;
use crate::library_store::tests::{shared_store, write_layout};
use crate::pack_owners::PackOs;

type Events = Arc<Mutex<Vec<&'static str>>>;

struct Os;

impl PackOs for Os {
    fn autosave(&self, _name: &str, _guid: &str, _label: &str) -> String {
        String::new()
    }
    fn show_folder(&self, _folder_url: &str) {}
    fn announce(&self, _changed: Changed) {}
    fn trace_save(&self, _function: &str, _path: &Path, _result: &str) {}
}

/// The real export port; `places` is read once per .gmap, at the end of its build, so each call
/// is one build.
struct WatchedPort {
    inner: Arc<AppPackOwners>,
    events: Events,
}

impl ExportPort for WatchedPort {
    fn is_inside_modules(&self, dest: &Path) -> bool {
        self.inner.export_port().is_inside_modules(dest)
    }
    fn write_checked(
        &self,
        dest: &Path,
        data: &[u8],
        check: &dyn Fn(&[u8]) -> Result<(), String>,
    ) -> Result<(), SaveFailure> {
        self.inner.export_port().write_checked(dest, data, check)
    }
    fn write_problem(&self, dest: &Path, fallback: &str) -> String {
        self.inner.export_port().write_problem(dest, fallback)
    }
    fn places(&self) -> Places {
        self.events.lock().unwrap().push("built");
        self.inner.export_port().places()
    }
}

/// The app's owners, with each lend of the open profile and each build noted.
struct Watched {
    inner: Arc<AppPackOwners>,
    port: WatchedPort,
    events: Events,
}

impl PackOwners for Watched {
    fn store(&self) -> &dyn PackStore {
        self.inner.store()
    }
    fn world(&self) -> &dyn PackWorld {
        self.inner.world()
    }
    fn export_world(&self) -> &dyn ExportWorld {
        self.inner.export_world()
    }
    fn gmap_env(&self) -> &dyn GmapEnv {
        self.inner.gmap_env()
    }
    fn export_port(&self) -> &dyn ExportPort {
        &self.port
    }
    fn with_profile(&self, f: &mut dyn FnMut(OpenProfile<'_>)) {
        self.events.lock().unwrap().push("lent");
        self.inner.with_profile(f);
        self.events.lock().unwrap().push("let go");
    }
    fn export_dir(&self) -> String {
        self.inner.export_dir()
    }
    fn match_device(&self, name: &str, guid: &str) -> Option<Map<String, Value>> {
        self.inner.match_device(name, guid)
    }
    fn autosave(&self, name: &str, guid: &str, label: &str) -> String {
        self.inner.autosave(name, guid, label)
    }
    fn drop_preview(&self) {
        self.inner.drop_preview();
    }
    fn show_folder(&self, folder_url: &str) {
        self.inner.show_folder(folder_url);
    }
    fn announce(&self, changed: Changed) {
        self.inner.announce(changed);
    }
    fn import_undo(&self) -> Arc<Mutex<ImportUndo>> {
        self.inner.import_undo()
    }
}

/// 01 S212, S254 and the thread rules (D-THREADS-S3): the zip's device exports take the open
/// profile only while each device's plan reads its wires; every .gmap is built after the lend
/// ends, so the window's thread, which lends the profile for every edit, never waits for a build
/// (the module, its pictures, the zip). One lend per device with a module file. Fails on the old
/// code: `assemble` ran inside the lend, so every build fell between "lent" and "let go".
#[test]
fn the_exports_do_not_hold_the_profile_while_they_build() {
    let root = std::env::temp_dir().join(format!("diag-exports-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let modules = root.join("modules");
    std::fs::create_dir_all(&modules).unwrap();
    write_layout(&modules);
    let w = crate::profile_host::tests::world("diag-exports", 0);
    let inner = Arc::new(AppPackOwners::new(
        shared_store(modules.clone()),
        Arc::clone(&w.host),
        modules,
        root.join("exports"),
        root.join("install"),
        Arc::new(Os),
    ));
    let events: Events = Arc::default();
    let owners = Watched {
        port: WatchedPort {
            inner: Arc::clone(&inner),
            events: Arc::clone(&events),
        },
        inner,
        events: Arc::clone(&events),
    };
    let with_files = owners
        .export_world()
        .known_devices()
        .iter()
        .filter(|row| device_zip::truthy(row.get("hasFile")))
        .count();
    assert_ne!(with_files, 0, "the layout has devices with module files");

    let items = exports_of(&owners);

    let events = events.lock().unwrap().clone();
    let shown: Vec<(&str, Result<usize, &str>)> = items
        .iter()
        .map(|(name, result)| {
            (
                name.as_str(),
                result.as_ref().map(Vec::len).map_err(String::as_str),
            )
        })
        .collect();
    let built = items.iter().filter(|(_, result)| result.is_ok()).count();
    assert_ne!(built, 0, "a device was exported: {shown:?}");
    // Every exported device was built (a build may still fail after `places`).
    assert!(
        events.iter().filter(|e| **e == "built").count() >= built,
        "{events:?}"
    );
    assert_eq!(
        events.iter().filter(|e| **e == "lent").count(),
        with_files,
        "one lend per device: {events:?}"
    );
    let mut lent = false;
    for event in &events {
        match *event {
            "lent" => lent = true,
            "let go" => lent = false,
            _ => assert!(
                !lent,
                "a .gmap was built while the profile was lent: {events:?}"
            ),
        }
    }
    drop(w);
    let _ = std::fs::remove_dir_all(&root);
}
