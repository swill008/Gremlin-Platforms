// SPDX-License-Identifier: GPL-3.0-only

//! J1-E finish: what the app does around the module store's writes (`StoreEnv`) and what the
//! module History reads of the store (`ModuleHistoryEnv`), for `core::store_host::StoreHost`
//! in the program. The pending layout changes the Device Bindings page holds
//! (`held_parts_of`, `drop_replaced`) are that page's: they join when the page is a Rust
//! screen (J2 wave 3), so a save drops none today.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::activity_log::{self, ActivityLog};
use gremlin_core::device_class::{can_kind, Can};
use gremlin_core::device_zip;
use gremlin_core::device_zip::truthy;
use gremlin_core::history_modules::ModuleHistoryEnv;
use gremlin_core::modules::{is_output_name, DeviceContext};
use gremlin_core::notices::{MainThread, Notice, NoticeHub, Origin, Topic};
use gremlin_core::py_repr::value_str;
use gremlin_core::store_host::StoreEnv;
use serde_json::Value;

/// What the connected devices, their twin names and aliases are now (`DeviceContext`).
pub(crate) type Devices = Arc<dyn Fn() -> DeviceContext + Send + Sync>;

/// `Output.refresh()` and its failure, as the store's saved hook calls it.
pub(crate) type Refresh = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// What the device list does when a device's folder is made (name, id) or gone (id key).
pub(crate) type FolderMade = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub(crate) type FolderGone = Arc<dyn Fn(&str) + Send + Sync>;

/// The store's environment in the program.
pub(crate) struct AppStoreEnv {
    devices: Devices,
    activity: Arc<ActivityLog>,
    hub: Arc<dyn NoticeHub>,
    main: Arc<dyn MainThread>,
    refresh: Refresh,
    /// A `ModuleFilesChanged` is waiting for the main thread's next turn (`BurstNotice`).
    pending: Arc<AtomicBool>,
    /// The Device Bindings page's unsaved layouts (`held_parts_of`, `drop_replaced`).
    held: crate::layout_pages::HeldSlot,
    /// The device list's steps for a folder made or gone (02 S13); none until it is built.
    folders: Option<(FolderMade, FolderGone)>,
}

impl AppStoreEnv {
    pub(crate) fn new(
        devices: Devices,
        activity: Arc<ActivityLog>,
        hub: Arc<dyn NoticeHub>,
        main: Arc<dyn MainThread>,
        refresh: Refresh,
    ) -> Self {
        Self {
            devices,
            activity,
            hub,
            main,
            refresh,
            pending: Arc::new(AtomicBool::new(false)),
            held: crate::layout_pages::HeldSlot::default(),
            folders: None,
        }
    }

    /// The device list's steps for a folder made or gone (run on the main thread).
    pub(crate) fn with_folders(mut self, made: FolderMade, gone: FolderGone) -> Self {
        self.folders = Some((made, gone));
        self
    }

    /// The slot the binding pages' `HeldLayouts` is set in when they are installed.
    pub(crate) fn with_held(mut self, held: crate::layout_pages::HeldSlot) -> Self {
        self.held = held;
        self
    }
}

impl StoreEnv for AppStoreEnv {
    /// R26: Qt's `QImageReader` reads the picture headers (the Qt application exists before
    /// the module store is used).
    #[cfg(feature = "qt")]
    fn picture_probe(&self) -> &dyn gremlin_core::module_pictures::PictureProbe {
        gremlin_ui::qt_picture_probe::qt_picture_probe()
    }

    /// `registry.trace`: one line in the activity log.
    fn trace(&self, action: &str, who: &str, function: &str, path: &Path, result: &str) {
        self.activity.push(activity_log::line(
            action,
            who,
            function,
            &activity_log::shown_path(path),
            result,
        ));
    }

    /// `module_file.report_refused`: `signal.display_error(message, path)`, the main window's
    /// error box; sent on the main thread (a save may run on any thread).
    fn report_refused(&self, title: &str, text: &str) {
        let hub = Arc::clone(&self.hub);
        let (message, details) = (title.to_owned(), text.to_owned());
        self.main.post(Box::new(move || {
            hub.send(Notice::ShowError { message, details }, Origin::Rust);
        }));
    }

    fn refresh_output(&self) -> Result<(), String> {
        (self.refresh)()
    }

    /// Once for a burst, on the main thread: a second ask before the job runs adds nothing.
    fn notify_module_files(&self) {
        if self.pending.swap(true, Ordering::SeqCst) {
            return;
        }
        let (pending, hub) = (Arc::clone(&self.pending), Arc::clone(&self.hub));
        self.main.post(Box::new(move || {
            pending.store(false, Ordering::SeqCst);
            hub.send(Notice::Plain(Topic::ModuleFilesChanged), Origin::Rust);
        }));
    }

    /// A stick's numbered name follows its new folder (02 S13), on the main thread: a write
    /// may hold locks the device list's notices need.
    fn folder_made(&self, name: &str, guid: &str) {
        if let Some((made, _)) = &self.folders {
            let (made, name, guid) = (Arc::clone(made), name.to_owned(), guid.to_owned());
            self.main.post(Box::new(move || made(&name, &guid)));
        }
    }

    fn folder_gone(&self, key: &str) {
        if let Some((_, gone)) = &self.folders {
            let (gone, key) = (Arc::clone(gone), key.to_owned());
            self.main.post(Box::new(move || gone(&key)));
        }
    }

    fn warn(&self, message: &str) {
        ::log::warn!(target: "system", "{message}");
    }

    fn error(&self, message: &str) {
        ::log::error!(target: "system", "{message}");
    }

    fn devices(&self) -> DeviceContext {
        (self.devices)()
    }

    fn held_parts_of(&self, path: &Path) -> gremlin_core::module_store::HeldParts {
        self.held.held_parts_of(path)
    }

    fn drop_replaced(&self, held: &gremlin_core::module_store::HeldParts, text: Option<&str>) {
        self.held.drop_replaced(held, text);
    }
}

/// The module History's view of the store: the modules folder, and the pictures a document
/// names (`store.named_refs`), the device photo only for an input device
/// (`store.makes_device_photo`).
pub(crate) struct AppModuleHistoryEnv {
    folder: PathBuf,
    devices: Devices,
}

impl AppModuleHistoryEnv {
    pub(crate) fn new(folder: PathBuf, devices: Devices) -> Self {
        Self { folder, devices }
    }
}

/// `store.doc_direction(doc)`, "dest" or "source", for a module document.
fn is_destination(doc: &Value) -> bool {
    let text = |value: Option<&Value>| match value {
        Some(v) if truthy(Some(v)) => value_str(v),
        _ => String::new(),
    };
    let pack = doc.get("pack").filter(|p| p.is_object());
    let named = {
        let device = text(doc.get("device"));
        if device.is_empty() {
            text(pack.and_then(|p| p.get("exportedName")))
        } else {
            device
        }
    };
    if is_output_name(&named) {
        return true;
    }
    let raw = text(doc.get("direction")).trim().to_lowercase();
    raw == "dest"
}

impl ModuleHistoryEnv for AppModuleHistoryEnv {
    fn modules_folder(&self) -> PathBuf {
        self.folder.clone()
    }

    fn named_refs(&self, doc: &Value) -> BTreeSet<String> {
        let ctx = (self.devices)();
        device_zip::named_refs_with(doc, &|d| makes_device_photo(&ctx, d))
    }
}

/// `store.makes_device_photo(doc)` (without a folder): input modules only; outputs and the
/// Logical Device never get the background picture.
fn makes_device_photo(ctx: &DeviceContext, doc: &Value) -> bool {
    if !doc.is_object() {
        return true;
    }
    if is_destination(doc) {
        return false;
    }
    let text = |key: &str| match doc.get(key) {
        Some(v) if truthy(Some(v)) => value_str(v),
        _ => String::new(),
    };
    let device = text("device");
    let name = if device.is_empty() {
        text("boundName")
    } else {
        device
    };
    let guid = text("boundGuidLocal");
    can_kind(Can::DevicePhoto, ctx.device_kind(&guid, &name))
}

#[cfg(test)]
mod tests;
