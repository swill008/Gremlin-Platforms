// SPDX-License-Identifier: GPL-3.0-only

//! J2-W8: the owners Export / Import Device reads and writes through, for the window's Rust
//! backend (`gremlin_ui::backends::device_pack`): [`AppPackOwners`] implements `PackOwners`
//! over the module store ([`LibraryStore`]: `PackStore`, `PackWorld`, `GmapEnv`), the open
//! profile ([`ProfileHost`]), the disk (`DiskExport`) and the few things only the running
//! program does ([`PackOs`]: the autosave, the folder window, the signals, the activity
//! log). Permanent: the J3 assembly builds one over the real owners.
// TEMP (TMP-62): removed at J3 (the switch): the `allow(dead_code)` below goes at J3: the owners are
// built and tested here, and the app builds `AppPackOwners` over the real ones at J3.
#![cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "built over the real owners at the switch (J3), TMP-62"
    )
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gremlin_core::device_pack::{ExportWorld, PackStore, PackWorld};
use gremlin_core::device_zip::GmapEnv;
use gremlin_core::library_build::{DiskExport, ExportPort};
use gremlin_ui::backends::device_pack::{Changed, OpenProfile, PackOwners};
use serde_json::{Map, Value};

use crate::library_store::{find_picture, LibraryStore};
use crate::profile_host::ProfileHost;

/// What only the running program does for Export / Import Device.
pub trait PackOs: Send + Sync {
    /// `hardware_profile._autosave(name, guid, "pack", label, open profile paths)`: why it
    /// was not kept, or "".
    fn autosave(&self, name: &str, guid: &str, label: &str) -> String;
    /// `QDesktopServices.openUrl(QUrl(folder_url))`.
    fn show_folder(&self, folder_url: &str);
    /// The signals after an import or a Restore Import.
    fn announce(&self, changed: Changed);
    /// `activity_log.trace("SAVE", WHO, function, path, result)`.
    fn trace_save(&self, function: &str, path: &Path, result: &str);
}

/// `Export / Import Device`'s owners over the app's.
pub struct AppPackOwners {
    store: Arc<LibraryStore>,
    profile: Arc<ProfileHost>,
    export: DiskExport,
    export_dir: PathBuf,
    /// The program's own folder: pictures it ships (`_install_root`).
    install_root: PathBuf,
    os: Arc<dyn PackOs>,
}

impl AppPackOwners {
    pub fn new(
        store: Arc<LibraryStore>,
        profile: Arc<ProfileHost>,
        modules: PathBuf,
        export_dir: PathBuf,
        install_root: PathBuf,
        os: Arc<dyn PackOs>,
    ) -> Self {
        Self {
            store,
            profile,
            export: DiskExport { modules },
            export_dir,
            install_root,
            os,
        }
    }
}

impl ExportWorld for AppPackOwners {
    fn live_device_names(&self) -> Vec<(String, String)> {
        self.store.live_names()
    }
    fn known_devices(&self) -> Vec<Map<String, Value>> {
        self.store.known_rows()
    }
    /// `HardwareProfile._resolver_for(name, guid)(reference)`: the device's own pictures,
    /// else one of the program's.
    fn resolve(&self, name: &str, guid: &str, reference: &str) -> Option<PathBuf> {
        let folded = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let dir = PackStore::device_dir(&*self.store, &folded, guid);
        if let Some(found) = find_picture(&dir, reference) {
            // As `Path` writes it: one separator, whichever the reference used.
            return Some(found.components().collect());
        }
        let s = reference.trim().replace('\\', "/");
        if s.is_empty() || s.starts_with("file:") || Path::new(&s).is_absolute() {
            return None;
        }
        let installed: PathBuf = self.install_root.join(&s).components().collect();
        installed.is_file().then_some(installed)
    }
    fn trace_save(&self, function: &str, path: &Path, result: &str) {
        self.os.trace_save(function, path, result);
    }
}

impl PackOwners for AppPackOwners {
    fn store(&self) -> &dyn PackStore {
        &*self.store
    }
    fn world(&self) -> &dyn PackWorld {
        &*self.store
    }
    fn export_world(&self) -> &dyn ExportWorld {
        self
    }
    fn gmap_env(&self) -> &dyn GmapEnv {
        &*self.store
    }
    fn export_port(&self) -> &dyn ExportPort {
        &self.export
    }
    fn with_profile(&self, f: &mut dyn FnMut(OpenProfile<'_>)) {
        let token = self
            .profile
            .profile_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.profile.with_open(|model| f(Some((&token, model))));
    }
    fn export_dir(&self) -> String {
        self.export_dir.display().to_string()
    }
    fn match_device(&self, name: &str, guid: &str) -> Option<Map<String, Value>> {
        self.store.match_row(name, guid)
    }
    fn autosave(&self, name: &str, guid: &str, label: &str) -> String {
        self.os.autosave(name, guid, label)
    }
    fn drop_preview(&self) {
        self.store.drop_preview();
    }
    fn show_folder(&self, folder_url: &str) {
        self.os.show_folder(folder_url);
    }
    fn announce(&self, changed: Changed) {
        self.os.announce(changed);
    }
}

#[cfg(test)]
mod tests;
