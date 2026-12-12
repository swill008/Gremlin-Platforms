// SPDX-License-Identifier: GPL-3.0-only

//! `HardwareProfile`: the Device Mapping Editor's files, edit, pictures and chip labels for
//! QML. Moved from `gremlin/ui/hardware_profile.py` (`HardwareProfile`); the rules are
//! [`crate::device_map`] (`HardwareRules` over the module store, the chips, the labels).
//!
//! Not a registered QML type yet (H23 slice a): the Python class still serves the pages until
//! the one switch commit (slice c); Python makes this one with
//! `gremlin_ui.new_hardware_profile()` for the tests. Every QML-facing name is kept.
//!
//! What it works through: the module store over Python ([`PyMapStore`], `update_path` /
//! `commit_edit` calling back into the Rust change under the store's own lock), the settings
//! of the options model (the recent colours, the picture folder), the pairing backend (the
//! chips) and Python's open profile (the labels). Python's `signal.bindingsChanged`
//! (`gremlin_ui.hardware_bindings_changed()`) restarts every live model's labels timer
//! (`_LABELS_DELAY_MS`, single shot): `profileLabelsChanged` once the edits stop.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("cxx-qt-lib/qimage.h");
        type QImage = cxx_qt_lib::QImage;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("gremlin_ui_device_map.h");

        /// A picture's raw pixels: width, height, bytes per line, format (four little-endian
        /// i32), then the bits; empty for a null picture.
        #[cxx_name = "gremlin_ui_image_raw"]
        fn image_raw(image: &QImage) -> QByteArray;
        /// The address of the QObject a QVariant holds (0 when none).
        #[cxx_name = "gremlin_ui_object_address"]
        fn object_address(value: &QVariant) -> u64;
        /// Calls `method` on every listed HardwareProfile, now, in the order they were made.
        #[cxx_name = "gremlin_ui_hp_deliver"]
        fn hp_deliver(method: &QString) -> bool;
        /// Sends model `id`'s signal `name(bool, QString)` now.
        #[cxx_name = "gremlin_ui_hp_emit_bool_text"]
        fn hp_emit_bool_text(id: u64, name: &QString, flag: bool, text: &QString) -> bool;

        /// A new model for Python (`gremlin_ui.new_hardware_profile`), owned by the caller.
        #[cxx_name = "gremlin_ui_new_hardware_profile"]
        fn new_hardware_profile() -> *mut HardwareProfile;
        /// Lists a model (an id above 0) for the signals sent at the point Python sent them.
        #[cxx_name = "gremlin_ui_hp_register"]
        fn hp_register(model: &HardwareProfile, id: u64);
        /// Sends the model's signal `name` (no arguments) now, on the Qt thread; false when
        /// the model is gone or this is not the Qt thread.
        #[cxx_name = "gremlin_ui_hp_emit"]
        fn hp_emit(id: u64, name: &QString) -> bool;
        /// The same for a signal with one text argument.
        #[cxx_name = "gremlin_ui_hp_emit_text"]
        fn hp_emit_text(id: u64, name: &QString, text: &QString) -> bool;
        /// A JavaScript array or object QML handed a QVariant slot, as a plain QVariant.
        #[cxx_name = "gremlin_ui_plain_variant"]
        fn plain_variant(value: &QVariant) -> QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(QString, path, READ = get_path, NOTIFY = path_changed)]
        #[qproperty(QString, text, READ = get_text, NOTIFY = document_changed)]
        #[qproperty(QList_QVariant, recent_colours, READ = get_recent_colours, NOTIFY = recent_colours_changed)]
        #[qproperty(bool, pack_exporting, READ = get_pack_exporting, NOTIFY = pack_exporting_changed)]
        #[qproperty(bool, exporting, READ = get_exporting, NOTIFY = exporting_changed)]
        #[qproperty(i32, clipboard_serial, READ = get_clipboard_serial, NOTIFY = clipboard_changed)]
        #[qproperty(bool, clipboard_has_image, READ = get_clipboard_has_image, NOTIFY = clipboard_changed)]
        type HardwareProfile = super::HardwareProfileRust;

        #[qsignal]
        fn pack_exporting_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn pack_exported(self: Pin<&mut HardwareProfile>, result: QString);
        fn get_pack_exporting(self: &HardwareProfile) -> bool;
        #[qsignal]
        fn exporting_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn area_saved(self: Pin<&mut HardwareProfile>, ok: bool, error: QString);
        #[qsignal]
        fn clipboard_changed(self: Pin<&mut HardwareProfile>);
        fn get_exporting(self: &HardwareProfile) -> bool;
        fn get_clipboard_serial(self: &HardwareProfile) -> i32;
        fn get_clipboard_has_image(self: &HardwareProfile) -> bool;
        #[qinvokable]
        fn color_at(self: &HardwareProfile, window: &QVariant, x: f64, y: f64) -> QString;
        #[qinvokable]
        fn save_area_async(
            self: &HardwareProfile,
            image: &QImage,
            width: i32,
            height: i32,
            url: &QString,
            fmt: &QString,
            setup_json: &QString,
        ) -> bool;
        /// `_export_done`: the export worker's result, on the main thread (queued).
        #[qinvokable]
        #[cxx_name = "_export_done"]
        fn export_done(self: &HardwareProfile, ok: bool, error: &QString);
        #[qinvokable]
        fn export_error(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn print_image(
            self: &HardwareProfile,
            image: &QImage,
            width: i32,
            height: i32,
            title: &QString,
            setup_json: &QString,
        ) -> bool;
        /// `_clipboard_changed`: the clipboard changed.
        #[qinvokable]
        #[cxx_name = "_clipboard_changed"]
        fn clipboard_tick(self: &HardwareProfile);
        #[qinvokable]
        fn paste_clipboard_pictures(
            self: &HardwareProfile,
            device_name: &QString,
        ) -> QList_QVariant;
        /// `savePastedImage(image, device_name)` (a public method of the Python object).
        #[qinvokable]
        fn save_pasted_image(
            self: &HardwareProfile,
            image: &QImage,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn adjusted_photo_url(self: &HardwareProfile, url: &QString, look: &QVariant) -> QString;
        /// `_pack_done`: the pack worker's result, on the main thread (queued).
        #[qinvokable]
        #[cxx_name = "_pack_done"]
        fn pack_done(self: &HardwareProfile, result: &QString);
        #[qinvokable]
        fn default_export_url(self: &HardwareProfile, device_name: &QString) -> QString;
        #[qinvokable]
        fn pack_devices(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn peek_pack_device_by_id(
            self: &HardwareProfile,
            device_name: &QString,
            device_guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn peek_pack_zip(self: &HardwareProfile, zip_url: &QString) -> QString;
        #[qinvokable]
        fn export_pack(
            self: &HardwareProfile,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;
        #[qinvokable]
        fn export_pack_async(
            self: &HardwareProfile,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;
        #[qinvokable]
        fn import_pack(
            self: &HardwareProfile,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;
        #[qinvokable]
        fn preview_pack_import(
            self: &HardwareProfile,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;
        /// `undoPackImport()`.
        #[qinvokable]
        #[cxx_name = "undoPackImport"]
        fn undo_pack_import(self: &HardwareProfile) -> QString;
        /// `undoPackImport(force)`.
        #[qinvokable]
        #[cxx_name = "undoPackImport"]
        fn undo_pack_import_force(self: &HardwareProfile, force: bool) -> QString;
        #[qinvokable]
        fn keep_pack_import(self: &HardwareProfile);
        #[qinvokable]
        fn drop_pack_preview(self: &HardwareProfile);
        #[qinvokable]
        fn can_undo_pack_import(self: &HardwareProfile) -> bool;

        #[qsignal]
        fn document_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn path_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn recent_colours_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn profile_labels_changed(self: Pin<&mut HardwareProfile>);

        fn get_path(self: &HardwareProfile) -> QString;
        fn get_text(self: &HardwareProfile) -> QString;
        fn get_recent_colours(self: &HardwareProfile) -> QList_QVariant;

        /// `_bindings_changed`: (re)starts the labels timer.
        #[qinvokable]
        #[cxx_name = "_bindings_changed"]
        fn bindings_changed(self: &HardwareProfile);
        #[qinvokable]
        fn action_labels(
            self: &HardwareProfile,
            guid: &QString,
            mode: &QString,
            prefer_description: bool,
            join_all: bool,
        ) -> QMap_QString_QVariant;
        #[qinvokable]
        fn profile_modes(self: &HardwareProfile) -> QList_QVariant;
        #[qinvokable]
        fn note_colour(self: &HardwareProfile, hex_colour: &QString);
        #[qinvokable]
        fn image_aspect(self: &HardwareProfile, stored: &QString) -> f64;
        #[qinvokable]
        fn chips(self: &HardwareProfile, guid: &QString) -> QVariant;
        #[qinvokable]
        fn chips_key(self: &HardwareProfile, guid: &QString) -> QString;
        #[qinvokable]
        fn set_device_guid(self: &HardwareProfile, guid: &QString);
        #[qinvokable]
        fn saved_layouts(self: &HardwareProfile, device_name: &QString) -> QList_QVariant;
        #[qinvokable]
        fn layout_nodes(self: &HardwareProfile, slug: &QString, device_name: &QString) -> QString;
        #[qinvokable]
        fn templates(self: &HardwareProfile) -> QList_QVariant;
        #[qinvokable]
        fn template_exists(self: &HardwareProfile, name: &QString) -> bool;
        #[qinvokable]
        fn save_template(
            self: &HardwareProfile,
            name: &QString,
            nodes_json: &QString,
            device_name: &QString,
        ) -> bool;
        #[qinvokable]
        fn template_nodes(self: &HardwareProfile, name: &QString, device_name: &QString)
            -> QString;
        #[qinvokable]
        fn device_controls(self: &HardwareProfile, guid: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn delete_template(self: &HardwareProfile, name: &QString) -> bool;
        #[qinvokable]
        fn template_error(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn rename_template(self: &HardwareProfile, name: &QString, new_name: &QString) -> bool;
        #[qinvokable]
        fn save_recovery(self: &HardwareProfile, device_name: &QString, payload: &QString) -> bool;
        #[qinvokable]
        fn load_recovery(self: &HardwareProfile, device_name: &QString) -> QString;
        #[qinvokable]
        fn clear_recovery(self: &HardwareProfile, device_name: &QString);
        #[qinvokable]
        fn load(self: &HardwareProfile, device_name: &QString) -> QString;
        #[qinvokable]
        fn save(self: &HardwareProfile, device_name: &QString, json_text: &QString) -> bool;
        #[qinvokable]
        fn save_ui(self: &HardwareProfile, device_name: &QString, json_text: &QString) -> bool;
        #[qinvokable]
        fn copy_overlay(
            self: &HardwareProfile,
            source_url: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn keep_image(
            self: &HardwareProfile,
            device_name: &QString,
            source_url: &QString,
        ) -> QString;
        #[qinvokable]
        fn keep_photo(
            self: &HardwareProfile,
            device_name: &QString,
            source_url: &QString,
        ) -> QString;
        #[qinvokable]
        fn copy_image(
            self: &HardwareProfile,
            source_url: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn choose_picture_for(
            self: &HardwareProfile,
            reference: &QString,
            url: &QString,
        ) -> QString;
        #[qinvokable]
        fn begin_edit_for(self: &HardwareProfile, device_name: &QString, owner: &QString);
        #[qinvokable]
        fn edit_active_for(self: &HardwareProfile, device_name: &QString, owner: &QString) -> bool;
        #[qinvokable]
        fn cancel_edit(self: &HardwareProfile, device_name: &QString) -> bool;
        #[qinvokable]
        fn cancel_edit_for(self: &HardwareProfile, device_name: &QString, owner: &QString) -> bool;
        #[qinvokable]
        fn recover_edit(self: &HardwareProfile, device_name: &QString) -> QString;
        #[qinvokable]
        fn recover_edit_for(
            self: &HardwareProfile,
            device_name: &QString,
            owner: &QString,
        ) -> QString;
        #[qinvokable]
        fn commit_edit_for(
            self: &HardwareProfile,
            device_name: &QString,
            owner: &QString,
        ) -> QString;
        #[qinvokable]
        fn images_folder_url(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn note_picture_folder(self: &HardwareProfile, file_url: &QString);
        #[qinvokable]
        fn image_url(self: &HardwareProfile, stored: &QString) -> QString;
        #[qinvokable]
        fn has_device_image(self: &HardwareProfile, device_name: &QString) -> bool;
        /// `profilePhotoUrl(device_name)`.
        #[qinvokable]
        #[cxx_name = "profilePhotoUrl"]
        fn profile_photo_url(self: &HardwareProfile, device_name: &QString) -> QString;
        /// `profilePhotoUrl(device_name, guid)`: the device with that id becomes this object's.
        #[qinvokable]
        #[cxx_name = "profilePhotoUrl"]
        fn profile_photo_url_for(
            self: &HardwareProfile,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn generated_photo_url(self: &HardwareProfile, device_name: &QString) -> QString;
        #[qinvokable]
        fn picture_size(self: &HardwareProfile, url: &QString) -> QVariant;
        #[qinvokable]
        fn has_picture_files(self: &HardwareProfile, urls: &QVariant) -> bool;
        #[qinvokable]
        fn import_picture_files(
            self: &HardwareProfile,
            urls: &QList_QVariant,
            device_name: &QString,
        ) -> QList_QVariant;
        #[qinvokable]
        fn export_folder_url(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn show_folder(self: &HardwareProfile, folder_url: &QString);
        #[qinvokable]
        fn export_template(self: &HardwareProfile, name: &QString, url: &QString) -> bool;
        #[qinvokable]
        fn import_template(self: &HardwareProfile, url: &QString) -> QString;
    }

    impl cxx_qt::Threading for HardwareProfile {}
    impl cxx_qt::Initialize for HardwareProfile {}
}

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cxx_qt::Threading;
use cxx_qt_lib::{QImage, QList, QString, QVariant};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::py_repr::str_repr;
use serde_json::Value;

use crate::device_map::hardware::{HardwareRules, MapStore, DEFAULT_DEVICE};
use crate::device_map::photo_url::PlaneStore;
use crate::device_map::{chips, edit, labels};
use crate::qjson::{self, VariantMap};

/// `_LABELS_DELAY_MS`.
const LABELS_DELAY: Duration = Duration::from_millis(100);

/// What the model reads besides the store (`rust_install._HardwareBackend`).
pub trait HardwareHost: Send + Sync {
    fn store(&self) -> &dyn MapStore;
    /// `datetime.now().isoformat(timespec="seconds")`.
    fn now(&self) -> String;
    /// `_install_root()`.
    fn install_root(&self) -> PathBuf;
    /// `persist_log(message)`.
    fn persist_log(&self, message: &str);
    /// `to_local_path(url)`.
    fn to_local_path(&self, url: &str) -> PathBuf;
    /// `_local_image(url)`: the picture file a URL names.
    fn local_image(&self, url: &str) -> Option<PathBuf>;
    /// `QStandardPaths` Pictures ("" when none).
    fn pictures_location(&self) -> String;
    /// `Path.home()`.
    fn home(&self) -> PathBuf;
    /// The open profile for the labels (`labels::profile_from_json`'s form).
    fn label_profile(&self, guid: &str) -> Value;
    /// `_hook_profile_generation()`: the chips' profile generation follows the profile.
    fn hook_profile_generation(&self);
    /// The store's background-plane decisions and the photo maker's `want`.
    fn plane(&self) -> &dyn PlaneStore;
    /// `_image_files(_as_urls(urls))`.
    fn picture_files(&self, urls: &Value) -> Vec<PathBuf>;
    /// Qt's size of a program resource (`qrc:`).
    fn qrc_size(&self, source: &str) -> (i64, i64);
    /// `_export_dir()`.
    fn export_dir(&self) -> PathBuf;
    /// `QDesktopServices.openUrl(QUrl(url))`.
    fn show_folder(&self, url: &str);
    /// exportTemplate's file part: "" when written, else the template error.
    fn export_template(&self, name: &str, url: &str) -> String;
    /// importTemplate's file part: the name, "" when not a template.
    fn import_template(&self, url: &str) -> String;
    /// The Device Pack slots for one model (`hardware_profile.PackSlots`, Python until
    /// H23B): its id now, the export worker's result, and packExportingChanged at once.
    /// The clipboard's dataChanged reaches every model (`hardware_clipboard_changed`, once).
    fn hook_clipboard(&self);
    /// colorAt over the window at this address.
    fn color_at(&self, address: u64, x: f64, y: f64) -> String;
    /// saveAreaAsync's worker start; `done(ok, error)` from the worker. False: not started.
    #[allow(clippy::too_many_arguments)]
    fn start_area_export(
        &self,
        raw: &[u8],
        width: i32,
        height: i32,
        url: &str,
        fmt: &str,
        setup_json: &str,
        done: Box<dyn Fn(bool, String) + Send + Sync>,
    ) -> bool;
    /// printImage: the printer dialog, then the area on the paper.
    fn print_area(&self, raw: &[u8], width: i32, height: i32, title: &str, setup: &str) -> bool;
    fn clipboard_has_image(&self) -> bool;
    /// (data there, picture files, the picture as savePastedImage's PNG).
    fn clipboard_pictures(&self) -> (bool, Vec<PathBuf>, Option<Vec<u8>>);
    /// savePastedImage's PNG of a picture's raw pixels.
    fn png_of(&self, raw: &[u8]) -> Option<Vec<u8>>;
    /// adjustedPhotoUrl.
    fn adjusted_photo_url(&self, url: &str, look: &Value) -> String;
    fn new_pack_slots(
        &self,
        device_guid: Box<dyn Fn() -> String + Send + Sync>,
        done: Box<dyn Fn(String) + Send + Sync>,
        changed: Box<dyn Fn() + Send + Sync>,
    ) -> Option<Arc<dyn PackForward>>;
}

/// One model's Device Pack slots in Python.
pub trait PackForward: Send + Sync {
    /// `slots.<name>(*args)`; its result (`Null` when the call raised, logged).
    fn call(&self, name: &str, args: Vec<Value>) -> Value;
}

/// What the Python pack slots read back from the model while a slot runs: its device id,
/// and that packExportingChanged is due (sent once the Python call returned).
#[derive(Default)]
struct PackMirror {
    guid: Mutex<String>,
}

thread_local! {
    /// `_PICTURE_SIZES`: pictureSize's answers (the Qt thread's; no lock across Python).
    static PICTURE_SIZES: std::cell::RefCell<edit::PictureSizes> =
        std::cell::RefCell::new(edit::PictureSizes::default());
}

static HOST: Mutex<Option<Arc<dyn HardwareHost>>> = Mutex::new(None);

/// Sets what the models work through (`gremlin_ui.set_hardware_backend`).
pub fn set_host(host: Arc<dyn HardwareHost>) {
    *HOST.lock().unwrap_or_else(|e| e.into_inner()) = Some(host);
}

/// The host, cloned out so no lock is held across a Python call.
fn host() -> Option<Arc<dyn HardwareHost>> {
    HOST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Handles to the models that exist (for the bindings notice).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::HardwareProfile>>> = Mutex::new(Vec::new());

/// The Python object's own fields.
#[derive(Clone)]
struct State {
    device_name: String,
    device_guid: String,
    owner: String,
    template_error: String,
    path: String,
    text: String,
    /// Which start of the labels timer a tick belongs to (`QTimer.start` restarts).
    labels_gen: u64,
    /// `_exporting`, `_export_error`, `_clipboard_serial`.
    exporting: bool,
    export_error: String,
    clipboard_serial: i32,
}

/// Rust state behind `HardwareProfile`. Slots take `&self` and borrow the state only for
/// short reads and writes, never across a Python call or a signal: a QML handler that calls
/// back into this object while a slot runs (a signal it sent, a dialog Python showed) works
/// as it did in Python.
pub struct HardwareProfileRust {
    st: RefCell<State>,
    /// This model's number in the C++ list the signals go through.
    id: u64,
    /// The Device Pack slots (Python until H23B) and the id they read back.
    pack: RefCell<Option<Arc<dyn PackForward>>>,
    pack_mirror: Arc<PackMirror>,
}

impl Default for HardwareProfileRust {
    fn default() -> Self {
        Self {
            st: RefCell::new(State {
                device_name: DEFAULT_DEVICE.to_owned(),
                device_guid: String::new(),
                owner: String::new(),
                template_error: String::new(),
                path: String::new(),
                text: "{}".to_owned(),
                labels_gen: 0,
                exporting: false,
                export_error: String::new(),
                clipboard_serial: 0,
            }),
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            pack: RefCell::new(None),
            pack_mirror: Arc::new(PackMirror::default()),
        }
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Sends model `id`'s signal now (`gremlin_ui_hp_emit`), at the point Python sent it.
fn emit(id: u64, name: &str) {
    qobject::hp_emit(id, &QString::from(name));
}

impl cxx_qt::Initialize for qobject::HardwareProfile {
    fn initialize(self: Pin<&mut Self>) {
        qobject::hp_register(self.as_ref().get_ref(), self.id);
        // First: the generation is new before any card asks for its rows.
        if let Some(h) = host() {
            h.hook_profile_generation();
            h.hook_clipboard();
            let mirror = self.pack_mirror.clone();
            let id = self.id;
            let handle = self.qt_thread();
            let pack = h.new_pack_slots(
                Box::new(move || {
                    mirror
                        .guid
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone()
                }),
                Box::new(move |result| {
                    // Queued to the main thread, as Python's queued _packDone was.
                    let _ = handle.queue(move |m| m.pack_done(&QString::from(result.as_str())));
                }),
                // packExportingChanged at once, inside exportPackAsync, as Python sent it.
                Box::new(move || emit(id, "packExportingChanged")),
            );
            *self.pack.borrow_mut() = pack;
        }
        LIVE.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.qt_thread());
    }
}

/// A new model for Python (not a QML type until slice c).
pub fn new_address() -> usize {
    qobject::new_hardware_profile() as usize
}

/// The clipboard changed: every live model runs `_clipboard_changed`, at once, in the order
/// they were made (Python's per-object connections).
pub fn clipboard_changed() {
    qobject::hp_deliver(&QString::from("_clipboard_changed"));
}

/// Python's `signal.bindingsChanged`: every live model restarts its labels timer (queued,
/// as Python's connected slot only started a timer).
pub fn bindings_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|m| m.bindings_changed()).is_ok());
}

fn qs(text: &str) -> QString {
    QString::from(text)
}

fn variant_list(items: &[Value]) -> QList<QVariant> {
    qjson::list_of(items)
}

/// The options model's settings (the recent colours, the picture folder).
fn settings_host() -> Option<Arc<dyn crate::device_map_options_model::OptionsHost>> {
    crate::device_map_options_model::host()
}

impl qobject::HardwareProfile {
    /// Runs rules over a copy of this object's state; a signal the rules send goes out at that
    /// point (the state it reports written first), and the fields the call changed are
    /// written back after it. No borrow is held across the call: a slot QML runs from inside
    /// it (a handler of that signal, a dialog Python showed) sees and changes the state as
    /// in Python.
    fn rules<T>(
        &self,
        default: T,
        f: impl FnOnce(&mut HardwareRules<'_>, &dyn HardwareHost) -> T,
    ) -> T {
        let Some(host) = host() else {
            return default;
        };
        let now = || host.now();
        let before = self.st.borrow().clone();
        let id = self.id;
        let st = &self.st;
        let mut on_signal = |name: &'static str, path: &str, text: &str| {
            {
                let mut s = st.borrow_mut();
                s.path = path.to_owned();
                s.text = text.to_owned();
            }
            emit(id, name);
        };
        let mut r = HardwareRules::new(host.store(), &now, host.install_root());
        r.device_name = before.device_name.clone();
        r.device_guid = before.device_guid.clone();
        r.owner = before.owner.clone();
        r.template_error = before.template_error.clone();
        r.path = before.path.clone();
        r.text = before.text.clone();
        r.on_signal = Some(&mut on_signal);
        let out = f(&mut r, host.as_ref());
        let after = (
            r.device_name.clone(),
            r.device_guid.clone(),
            r.owner.clone(),
            r.template_error.clone(),
            r.path.clone(),
            r.text.clone(),
        );
        drop(r);
        {
            let mut s = self.st.borrow_mut();
            if after.0 != before.device_name {
                s.device_name = after.0;
            }
            if after.1 != before.device_guid {
                s.device_guid = after.1;
            }
            if after.2 != before.owner {
                s.owner = after.2;
            }
            if after.3 != before.template_error {
                s.template_error = after.3;
            }
            if after.4 != before.path {
                s.path = after.4;
            }
            if after.5 != before.text {
                s.text = after.5;
            }
            *self
                .pack_mirror
                .guid
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = s.device_guid.clone();
        }
        out
    }

    fn get_path(&self) -> QString {
        qs(&self.st.borrow().path)
    }

    fn get_text(&self) -> QString {
        qs(&self.st.borrow().text)
    }

    fn get_recent_colours(&self) -> QList<QVariant> {
        let Some(h) = settings_host() else {
            return QList::default();
        };
        let colours: Vec<Value> = edit::recent_colours(h.settings())
            .into_iter()
            .map(Value::String)
            .collect();
        variant_list(&colours)
    }

    fn bindings_changed(&self) {
        let generation = {
            let mut s = self.st.borrow_mut();
            s.labels_gen += 1;
            s.labels_gen
        };
        let handle = self.qt_thread();
        SystemClock.call_after(
            "Device Map labels",
            LABELS_DELAY,
            Box::new(move || {
                // The window may have closed and the model gone: nothing then (Python's
                // timer was the object's child and went with it).
                let _ = handle.queue(move |model| {
                    let current = model.st.borrow().labels_gen;
                    if current == generation {
                        model.profile_labels_changed();
                    }
                });
            }),
        );
    }

    fn action_labels(
        &self,
        guid: &QString,
        mode: &QString,
        prefer_description: bool,
        join_all: bool,
    ) -> VariantMap {
        let Some(h) = host() else {
            return VariantMap::default();
        };
        let guid = guid.to_string();
        let profile = labels::profile_from_json(&h.label_profile(&guid));
        let mut map = VariantMap::default();
        for (key, text) in labels::action_labels(
            profile.as_ref(),
            &guid,
            &mode.to_string(),
            prefer_description,
            join_all,
        ) {
            map.insert(qs(&key), QVariant::from(&qs(&text)));
        }
        map
    }

    fn profile_modes(&self) -> QList<QVariant> {
        let Some(h) = host() else {
            return QList::default();
        };
        let modes: Vec<Value> = match labels::profile_from_json(&h.label_profile("")) {
            Some(profile) => labels::mode_order(&profile)
                .into_iter()
                .map(Value::String)
                .collect(),
            None => Vec::new(),
        };
        variant_list(&modes)
    }

    fn note_colour(&self, hex_colour: &QString) {
        let Some(h) = settings_host() else {
            return;
        };
        if edit::note_colour(h.settings(), &hex_colour.to_string()) {
            emit(self.id, "recentColoursChanged");
        }
    }

    fn image_aspect(&self, stored: &QString) -> f64 {
        let stored = stored.to_string();
        self.rules(1.0, |r, _| r.image_aspect(&stored))
    }

    fn chips(&self, guid: &QString) -> QVariant {
        let Some(p) = crate::mapped_model::pairing() else {
            return QVariant::from(&QList::<QVariant>::default());
        };
        match chips::chips_for_guid(p.as_ref(), &guid.to_string()) {
            Ok(rows) => QVariant::from(&variant_list(&rows)),
            Err(e) => {
                log::error!("chips raised: {}: {}", e.class, e.text);
                QVariant::default()
            }
        }
    }

    fn chips_key(&self, guid: &QString) -> QString {
        let Some(p) = crate::mapped_model::pairing() else {
            return QString::default();
        };
        qs(&chips::chips_key(p.as_ref(), &guid.to_string()))
    }

    fn set_device_guid(&self, guid: &QString) {
        let guid = guid.to_string();
        self.rules((), |r, _| r.set_device_guid(&guid));
    }

    fn saved_layouts(&self, device_name: &QString) -> QList<QVariant> {
        let name = device_name.to_string();
        let rows = self.rules(Vec::new(), |r, _| r.saved_layouts(&name));
        variant_list(&rows)
    }

    fn layout_nodes(&self, slug: &QString, device_name: &QString) -> QString {
        let (slug, name) = (slug.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, _| r.layout_nodes(&slug, &name)))
    }

    fn templates(&self) -> QList<QVariant> {
        let rows = self.rules(Vec::new(), |r, _| r.templates());
        variant_list(&rows)
    }

    fn template_exists(&self, name: &QString) -> bool {
        let name = name.to_string();
        self.rules(false, |r, _| r.template_exists(&name))
    }

    fn save_template(&self, name: &QString, nodes_json: &QString, device_name: &QString) -> bool {
        let (name, nodes, device) = (
            name.to_string(),
            nodes_json.to_string(),
            device_name.to_string(),
        );
        self.rules(false, |r, _| r.save_template(&name, &nodes, &device))
    }

    fn template_nodes(&self, name: &QString, device_name: &QString) -> QString {
        let (name, device) = (name.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, _| r.template_nodes(&name, &device)))
    }

    fn device_controls(&self, guid: &QString) -> VariantMap {
        let Some(p) = crate::mapped_model::pairing() else {
            return VariantMap::default();
        };
        match chips::device_controls(p.as_ref(), &guid.to_string()) {
            Ok(Value::Object(map)) => qjson::map_of(&map),
            Ok(_) => VariantMap::default(),
            Err(e) => {
                log::error!("deviceControls raised: {}: {}", e.class, e.text);
                VariantMap::default()
            }
        }
    }

    fn delete_template(&self, name: &QString) -> bool {
        let name = name.to_string();
        self.rules(false, |r, _| r.delete_template(&name))
    }

    fn template_error(&self) -> QString {
        qs(&self.st.borrow().template_error)
    }

    fn rename_template(&self, name: &QString, new_name: &QString) -> bool {
        let (name, new_name) = (name.to_string(), new_name.to_string());
        self.rules(false, |r, _| r.rename_template(&name, &new_name))
    }

    fn save_recovery(&self, device_name: &QString, payload: &QString) -> bool {
        let (name, payload) = (device_name.to_string(), payload.to_string());
        self.rules(false, |r, _| r.save_recovery(&name, &payload))
    }

    fn load_recovery(&self, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self.rules(String::new(), |r, _| r.load_recovery(&name)))
    }

    fn clear_recovery(&self, device_name: &QString) {
        let name = device_name.to_string();
        self.rules((), |r, _| r.clear_recovery(&name));
    }

    fn load(&self, device_name: &QString) -> QString {
        let name = device_name.to_string();
        let text = self.rules(String::new(), |r, h| {
            let (text, _) = r.load(&name);
            h.persist_log(&format!(
                "Persist map load name={} guid={} path={} bytes={}",
                str_repr(&r.device_name),
                str_repr(&r.device_guid),
                r.path,
                r.text.chars().count()
            ));
            text
        });
        qs(&text)
    }

    fn save(&self, device_name: &QString, json_text: &QString) -> bool {
        let (name, text) = (device_name.to_string(), json_text.to_string());
        self.rules(false, |r, _| r.save(&name, &text))
    }

    fn save_ui(&self, device_name: &QString, json_text: &QString) -> bool {
        let (name, text) = (device_name.to_string(), json_text.to_string());
        self.rules(false, |r, _| r.save_ui(&name, &text))
    }

    fn copy_overlay(&self, source_url: &QString, device_name: &QString) -> QString {
        let (url, name) = (source_url.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, h| {
            r.copy_overlay(&h.to_local_path(&url), &name)
        }))
    }

    fn keep_image(&self, device_name: &QString, source_url: &QString) -> QString {
        let (name, url) = (device_name.to_string(), source_url.to_string());
        qs(&self.rules(String::new(), |r, h| {
            let src = h.local_image(&url);
            let rel = r.keep_image(&name, src.as_deref());
            if !rel.is_empty() {
                let path = h.store().module_file(&r.device_name, &r.device_guid);
                h.persist_log(&format!(
                    "Persist device image name={} guid={} path={} image={}",
                    str_repr(&r.device_name),
                    str_repr(&r.device_guid),
                    path.display(),
                    str_repr(&rel)
                ));
            }
            rel
        }))
    }

    fn keep_photo(&self, device_name: &QString, source_url: &QString) -> QString {
        self.copy_image(source_url, device_name)
    }

    fn copy_image(&self, source_url: &QString, device_name: &QString) -> QString {
        let (url, name) = (source_url.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, h| {
            let src = h.local_image(&url);
            let rel = r.copy_image(src.as_deref(), &name);
            if !rel.is_empty() {
                h.persist_log(&format!(
                    "Persist photo name={} guid={} path={} image={}",
                    str_repr(&r.device_name),
                    str_repr(&r.device_guid),
                    r.path,
                    str_repr(&rel)
                ));
            }
            rel
        }))
    }

    fn choose_picture_for(&self, _reference: &QString, url: &QString) -> QString {
        let url = url.to_string();
        qs(&self.rules(String::new(), |r, h| {
            let src = h.local_image(&url);
            r.choose_picture_for(src.as_deref())
        }))
    }

    fn begin_edit_for(&self, device_name: &QString, owner: &QString) {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules((), |r, _| r.begin_edit_for(&name, &owner));
    }

    fn edit_active_for(&self, device_name: &QString, owner: &QString) -> bool {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules(false, |r, _| r.edit_active_for(&name, &owner))
    }

    fn cancel_edit(&self, device_name: &QString) -> bool {
        self.cancel_edit_for(device_name, &QString::default())
    }

    fn cancel_edit_for(&self, device_name: &QString, owner: &QString) -> bool {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules(false, |r, _| r.cancel_edit_for(&name, &owner))
    }

    fn recover_edit(&self, device_name: &QString) -> QString {
        self.recover_edit_for(device_name, &QString::default())
    }

    fn recover_edit_for(&self, device_name: &QString, owner: &QString) -> QString {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        qs(&self.rules(String::new(), |r, _| r.recover_edit_for(&name, &owner)))
    }

    fn commit_edit_for(&self, device_name: &QString, owner: &QString) -> QString {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        qs(&self.rules(String::new(), |r, _| r.commit_edit_for(&name, &owner)))
    }

    fn images_folder_url(&self) -> QString {
        let (Some(h), Some(s)) = (host(), settings_host()) else {
            return QString::default();
        };
        let pictures = h.pictures_location();
        let pictures = (!pictures.is_empty()).then(|| PathBuf::from(pictures));
        let folder = edit::picture_folder(s.settings(), pictures.as_deref(), &h.home());
        cxx_qt_lib::QUrl::from_local_file(&qs(&folder.display().to_string())).to_qstring()
    }

    fn note_picture_folder(&self, file_url: &QString) {
        let (Some(h), Some(s)) = (host(), settings_host()) else {
            return;
        };
        let chosen = h.to_local_path(&file_url.to_string());
        edit::note_picture_folder(s.settings(), Path::new(&chosen));
    }

    fn image_url(&self, stored: &QString) -> QString {
        let stored = stored.to_string();
        qs(&self.rules(String::new(), |r, _| r.image_url(&stored)))
    }

    fn has_device_image(&self, device_name: &QString) -> bool {
        let name = device_name.to_string();
        self.rules(false, |r, _| r.has_device_image(&name))
    }

    fn profile_photo_url(&self, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self.rules(String::new(), |r, h| r.photo_url(h.plane(), &name, true)))
    }

    fn profile_photo_url_for(&self, device_name: &QString, guid: &QString) -> QString {
        self.set_device_guid(guid);
        self.profile_photo_url(device_name)
    }

    fn generated_photo_url(&self, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self.rules(String::new(), |r, h| r.photo_url(h.plane(), &name, false)))
    }

    fn picture_size(&self, url: &QString) -> QVariant {
        let Some(h) = host() else {
            return QVariant::from(&qjson::map_of(json_map(
                &serde_json::json!({"w": 0, "h": 0}),
            )));
        };
        let url = url.to_string();
        let size = PICTURE_SIZES.with(|cache| {
            cache
                .borrow_mut()
                .size_of(&url, &|u| h.to_local_path(u), &|s| h.qrc_size(s), &|p| {
                    let folder = p.parent().map(Path::to_path_buf).unwrap_or_default();
                    h.store().picture_size(&folder, &p.display().to_string())
                })
        });
        QVariant::from(&qjson::map_of(json_map(&size)))
    }

    fn has_picture_files(&self, urls: &QVariant) -> bool {
        let Some(h) = host() else {
            return false;
        };
        let urls = qjson::json_of(&qobject::plain_variant(urls));
        !h.picture_files(&urls).is_empty()
    }

    fn import_picture_files(
        &self,
        urls: &QList<QVariant>,
        device_name: &QString,
    ) -> QList<QVariant> {
        let Some(h) = host() else {
            return QList::default();
        };
        let urls = Value::Array(urls.iter().map(qjson::json_of).collect());
        let mut out = Vec::new();
        for path in h.picture_files(&urls) {
            let rel = self
                .copy_overlay(&qs(&edit::as_uri(&path)), device_name)
                .to_string();
            if !rel.is_empty() {
                out.push(Value::String(rel));
            }
        }
        variant_list(&out)
    }

    fn export_folder_url(&self) -> QString {
        host().map_or_else(QString::default, |h| qs(&edit::as_uri(&h.export_dir())))
    }

    fn show_folder(&self, folder_url: &QString) {
        if let Some(h) = host() {
            h.show_folder(&folder_url.to_string());
        }
    }

    fn export_template(&self, name: &QString, url: &QString) -> bool {
        let Some(h) = host() else {
            return false;
        };
        let error = h.export_template(&name.to_string(), &url.to_string());
        self.st.borrow_mut().template_error = error.clone();
        error.is_empty()
    }

    fn import_template(&self, url: &QString) -> QString {
        let Some(h) = host() else {
            return QString::default();
        };
        let name = h.import_template(&url.to_string());
        if !name.is_empty() && self.template_exists(&qs(&name)) {
            qs(&name)
        } else {
            QString::default()
        }
    }
}

fn json_map(v: &Value) -> &serde_json::Map<String, Value> {
    static EMPTY: std::sync::OnceLock<serde_json::Map<String, Value>> = std::sync::OnceLock::new();
    v.as_object()
        .unwrap_or_else(|| EMPTY.get_or_init(serde_json::Map::new))
}

impl qobject::HardwareProfile {
    /// One Device Pack slot in Python; then packExportingChanged when it asked for one.
    fn pack(&self, name: &str, args: Vec<Value>) -> Value {
        let Some(pack) = self.pack.borrow().clone() else {
            return Value::Null;
        };
        // The id the slot reads is this object's now.
        let guid = self.st.borrow().device_guid.clone();
        *self
            .pack_mirror
            .guid
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = guid;
        pack.call(name, args)
    }

    fn pack_text(&self, name: &str, args: Vec<Value>) -> QString {
        match self.pack(name, args) {
            Value::String(text) => qs(&text),
            _ => QString::default(),
        }
    }

    fn get_pack_exporting(&self) -> bool {
        let pack = self.pack.borrow().clone();
        pack.is_some_and(|p| p.call("packExporting", Vec::new()) == Value::Bool(true))
    }

    fn pack_done(&self, result: &QString) {
        self.pack("pack_done", Vec::new());
        emit(self.id, "packExportingChanged");
        qobject::hp_emit_text(self.id, &QString::from("packExported"), result);
    }

    fn default_export_url(&self, device_name: &QString) -> QString {
        self.pack_text(
            "defaultExportUrl",
            vec![Value::String(device_name.to_string())],
        )
    }

    fn pack_devices(&self) -> QString {
        self.pack_text("packDevices", Vec::new())
    }

    fn peek_pack_device_by_id(&self, device_name: &QString, device_guid: &QString) -> QString {
        self.pack_text(
            "peekPackDeviceById",
            vec![
                Value::String(device_name.to_string()),
                Value::String(device_guid.to_string()),
            ],
        )
    }

    fn peek_pack_zip(&self, zip_url: &QString) -> QString {
        self.pack_text("peekPackZip", vec![Value::String(zip_url.to_string())])
    }

    fn export_pack(&self, device_name: &QString, dest_url: &QString, options: &QString) -> QString {
        self.pack_text("exportPack", strings(&[device_name, dest_url, options]))
    }

    fn export_pack_async(
        &self,
        device_name: &QString,
        dest_url: &QString,
        options: &QString,
    ) -> QString {
        self.pack_text(
            "exportPackAsync",
            strings(&[device_name, dest_url, options]),
        )
    }

    fn import_pack(
        &self,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        self.pack_text("importPack", strings(&[zip_url, target_name, selection]))
    }

    fn preview_pack_import(
        &self,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        self.pack_text(
            "previewPackImport",
            strings(&[zip_url, target_name, selection]),
        )
    }

    fn undo_pack_import(&self) -> QString {
        self.pack_text("undoPackImport", Vec::new())
    }

    fn undo_pack_import_force(&self, force: bool) -> QString {
        self.pack_text("undoPackImport", vec![Value::Bool(force)])
    }

    fn keep_pack_import(&self) {
        self.pack("keepPackImport", Vec::new());
    }

    fn drop_pack_preview(&self) {
        self.pack("dropPackPreview", Vec::new());
    }

    fn can_undo_pack_import(&self) -> bool {
        self.pack("canUndoPackImport", Vec::new()) == Value::Bool(true)
    }
}

fn strings(values: &[&QString]) -> Vec<Value> {
    values
        .iter()
        .map(|v| Value::String(v.to_string()))
        .collect()
}

impl qobject::HardwareProfile {
    fn get_exporting(&self) -> bool {
        self.st.borrow().exporting
    }

    fn get_clipboard_serial(&self) -> i32 {
        self.st.borrow().clipboard_serial
    }

    fn get_clipboard_has_image(&self) -> bool {
        host().is_some_and(|h| h.clipboard_has_image())
    }

    fn color_at(&self, window: &QVariant, x: f64, y: f64) -> QString {
        let address = qobject::object_address(window);
        host().map_or_else(QString::default, |h| qs(&h.color_at(address, x, y)))
    }

    #[allow(clippy::too_many_arguments)]
    fn save_area_async(
        &self,
        image: &QImage,
        width: i32,
        height: i32,
        url: &QString,
        fmt: &QString,
        setup_json: &QString,
    ) -> bool {
        let Some(h) = host() else {
            return false;
        };
        {
            let mut s = self.st.borrow_mut();
            if s.exporting {
                return false;
            }
            s.exporting = true;
            s.export_error = String::new();
        }
        let raw = qobject::image_raw(image);
        let handle = self.qt_thread();
        let started = h.start_area_export(
            raw.as_slice(),
            width,
            height,
            &url.to_string(),
            &fmt.to_string(),
            &setup_json.to_string(),
            // The worker's result, queued to the main thread as Python's _exportDone was.
            Box::new(move |ok, error| {
                let _ = handle.queue(move |m| m.export_done(ok, &QString::from(error.as_str())));
            }),
        );
        if !started {
            self.st.borrow_mut().exporting = false;
            return false;
        }
        emit(self.id, "exportingChanged");
        true
    }

    fn export_done(&self, ok: bool, error: &QString) {
        let error = if ok { String::new() } else { error.to_string() };
        {
            let mut s = self.st.borrow_mut();
            s.export_error = error.clone();
            s.exporting = false;
        }
        emit(self.id, "exportingChanged");
        qobject::hp_emit_bool_text(self.id, &qs("areaSaved"), ok, &qs(&error));
    }

    fn export_error(&self) -> QString {
        qs(&self.st.borrow().export_error)
    }

    fn print_image(
        &self,
        image: &QImage,
        width: i32,
        height: i32,
        title: &QString,
        setup_json: &QString,
    ) -> bool {
        let raw = qobject::image_raw(image);
        host().is_some_and(|h| {
            h.print_area(
                raw.as_slice(),
                width,
                height,
                &title.to_string(),
                &setup_json.to_string(),
            )
        })
    }

    fn clipboard_tick(&self) {
        self.st.borrow_mut().clipboard_serial += 1;
        emit(self.id, "clipboardChanged");
    }

    fn paste_clipboard_pictures(&self, device_name: &QString) -> QList<QVariant> {
        let Some(h) = host() else {
            return QList::default();
        };
        let (there, files, png) = h.clipboard_pictures();
        if !there {
            return QList::default();
        }
        if !files.is_empty() {
            let mut urls = QList::<QVariant>::default();
            for f in &files {
                urls.append(QVariant::from(&qs(&edit::as_uri(f))));
            }
            return self.import_picture_files(&urls, device_name);
        }
        let rel = self.stage_png(png, device_name);
        if rel.is_empty() {
            QList::default()
        } else {
            variant_list(&[Value::String(rel)])
        }
    }

    fn save_pasted_image(&self, image: &QImage, device_name: &QString) -> QString {
        let Some(h) = host() else {
            return QString::default();
        };
        let raw = qobject::image_raw(image);
        let png = if raw.as_slice().is_empty() {
            None
        } else {
            h.png_of(raw.as_slice())
        };
        qs(&self.stage_png(png, device_name))
    }

    /// savePastedImage's staging: pasted.png, pasted_1.png... in the edit ("" for none).
    fn stage_png(&self, png: Option<Vec<u8>>, device_name: &QString) -> String {
        let Some(png) = png else {
            return String::new();
        };
        let name = device_name.to_string();
        self.rules(String::new(), |r, _| {
            r.stage(
                &name,
                crate::device_map::hardware::StageSrc::Bytes(&png),
                "pasted.png",
            )
        })
    }

    fn adjusted_photo_url(&self, url: &QString, look: &QVariant) -> QString {
        let look = qjson::json_of(&qobject::plain_variant(look));
        host().map_or_else(QString::default, |h| {
            qs(&h.adjusted_photo_url(&url.to_string(), &look))
        })
    }
}
