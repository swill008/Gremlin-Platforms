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
        include!("gremlin_ui_device_map.h");

        /// A new model for Python (`gremlin_ui.new_hardware_profile`), owned by the caller.
        #[cxx_name = "gremlin_ui_new_hardware_profile"]
        fn new_hardware_profile() -> *mut HardwareProfile;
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
        type HardwareProfile = super::HardwareProfileRust;

        #[qsignal]
        fn pack_exporting_changed(self: Pin<&mut HardwareProfile>);
        #[qsignal]
        fn pack_exported(self: Pin<&mut HardwareProfile>, result: QString);
        fn get_pack_exporting(self: &HardwareProfile) -> bool;
        /// `_pack_done`: the pack worker's result, on the main thread (queued).
        #[qinvokable]
        #[cxx_name = "_pack_done"]
        fn pack_done(self: Pin<&mut HardwareProfile>, result: &QString);
        #[qinvokable]
        fn default_export_url(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        #[qinvokable]
        fn pack_devices(self: Pin<&mut HardwareProfile>) -> QString;
        #[qinvokable]
        fn peek_pack_device_by_id(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            device_guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn peek_pack_zip(self: Pin<&mut HardwareProfile>, zip_url: &QString) -> QString;
        #[qinvokable]
        fn export_pack(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;
        #[qinvokable]
        fn export_pack_async(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            dest_url: &QString,
            options: &QString,
        ) -> QString;
        #[qinvokable]
        fn import_pack(
            self: Pin<&mut HardwareProfile>,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;
        #[qinvokable]
        fn preview_pack_import(
            self: Pin<&mut HardwareProfile>,
            zip_url: &QString,
            target_name: &QString,
            selection: &QString,
        ) -> QString;
        /// `undoPackImport()`.
        #[qinvokable]
        #[cxx_name = "undoPackImport"]
        fn undo_pack_import(self: Pin<&mut HardwareProfile>) -> QString;
        /// `undoPackImport(force)`.
        #[qinvokable]
        #[cxx_name = "undoPackImport"]
        fn undo_pack_import_force(self: Pin<&mut HardwareProfile>, force: bool) -> QString;
        #[qinvokable]
        fn keep_pack_import(self: Pin<&mut HardwareProfile>);
        #[qinvokable]
        fn drop_pack_preview(self: Pin<&mut HardwareProfile>);
        #[qinvokable]
        fn can_undo_pack_import(self: Pin<&mut HardwareProfile>) -> bool;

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
        fn bindings_changed(self: Pin<&mut HardwareProfile>);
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
        fn note_colour(self: Pin<&mut HardwareProfile>, hex_colour: &QString);
        #[qinvokable]
        fn image_aspect(self: Pin<&mut HardwareProfile>, stored: &QString) -> f64;
        #[qinvokable]
        fn chips(self: &HardwareProfile, guid: &QString) -> QVariant;
        #[qinvokable]
        fn chips_key(self: &HardwareProfile, guid: &QString) -> QString;
        #[qinvokable]
        fn set_device_guid(self: Pin<&mut HardwareProfile>, guid: &QString);
        #[qinvokable]
        fn saved_layouts(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QList_QVariant;
        #[qinvokable]
        fn layout_nodes(
            self: Pin<&mut HardwareProfile>,
            slug: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn templates(self: Pin<&mut HardwareProfile>) -> QList_QVariant;
        #[qinvokable]
        fn template_exists(self: Pin<&mut HardwareProfile>, name: &QString) -> bool;
        #[qinvokable]
        fn save_template(
            self: Pin<&mut HardwareProfile>,
            name: &QString,
            nodes_json: &QString,
            device_name: &QString,
        ) -> bool;
        #[qinvokable]
        fn template_nodes(
            self: Pin<&mut HardwareProfile>,
            name: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn device_controls(self: &HardwareProfile, guid: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn delete_template(self: Pin<&mut HardwareProfile>, name: &QString) -> bool;
        #[qinvokable]
        fn template_error(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn rename_template(
            self: Pin<&mut HardwareProfile>,
            name: &QString,
            new_name: &QString,
        ) -> bool;
        #[qinvokable]
        fn save_recovery(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            payload: &QString,
        ) -> bool;
        #[qinvokable]
        fn load_recovery(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        #[qinvokable]
        fn clear_recovery(self: Pin<&mut HardwareProfile>, device_name: &QString);
        #[qinvokable]
        fn load(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        #[qinvokable]
        fn save(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            json_text: &QString,
        ) -> bool;
        #[qinvokable]
        fn save_ui(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            json_text: &QString,
        ) -> bool;
        #[qinvokable]
        fn copy_overlay(
            self: Pin<&mut HardwareProfile>,
            source_url: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn keep_image(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            source_url: &QString,
        ) -> QString;
        #[qinvokable]
        fn keep_photo(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            source_url: &QString,
        ) -> QString;
        #[qinvokable]
        fn copy_image(
            self: Pin<&mut HardwareProfile>,
            source_url: &QString,
            device_name: &QString,
        ) -> QString;
        #[qinvokable]
        fn choose_picture_for(
            self: Pin<&mut HardwareProfile>,
            reference: &QString,
            url: &QString,
        ) -> QString;
        #[qinvokable]
        fn begin_edit_for(self: Pin<&mut HardwareProfile>, device_name: &QString, owner: &QString);
        #[qinvokable]
        fn edit_active_for(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            owner: &QString,
        ) -> bool;
        #[qinvokable]
        fn cancel_edit(self: Pin<&mut HardwareProfile>, device_name: &QString) -> bool;
        #[qinvokable]
        fn cancel_edit_for(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            owner: &QString,
        ) -> bool;
        #[qinvokable]
        fn recover_edit(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        #[qinvokable]
        fn recover_edit_for(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            owner: &QString,
        ) -> QString;
        #[qinvokable]
        fn commit_edit_for(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            owner: &QString,
        ) -> QString;
        #[qinvokable]
        fn images_folder_url(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn note_picture_folder(self: &HardwareProfile, file_url: &QString);
        #[qinvokable]
        fn image_url(self: Pin<&mut HardwareProfile>, stored: &QString) -> QString;
        #[qinvokable]
        fn has_device_image(self: Pin<&mut HardwareProfile>, device_name: &QString) -> bool;
        /// `profilePhotoUrl(device_name)`.
        #[qinvokable]
        #[cxx_name = "profilePhotoUrl"]
        fn profile_photo_url(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        /// `profilePhotoUrl(device_name, guid)`: the device with that id becomes this object's.
        #[qinvokable]
        #[cxx_name = "profilePhotoUrl"]
        fn profile_photo_url_for(
            self: Pin<&mut HardwareProfile>,
            device_name: &QString,
            guid: &QString,
        ) -> QString;
        #[qinvokable]
        fn generated_photo_url(self: Pin<&mut HardwareProfile>, device_name: &QString) -> QString;
        #[qinvokable]
        fn picture_size(self: &HardwareProfile, url: &QString) -> QVariant;
        #[qinvokable]
        fn has_picture_files(self: &HardwareProfile, urls: &QVariant) -> bool;
        #[qinvokable]
        fn import_picture_files(
            self: Pin<&mut HardwareProfile>,
            urls: &QList_QVariant,
            device_name: &QString,
        ) -> QList_QVariant;
        #[qinvokable]
        fn export_folder_url(self: &HardwareProfile) -> QString;
        #[qinvokable]
        fn show_folder(self: &HardwareProfile, folder_url: &QString);
        #[qinvokable]
        fn export_template(self: Pin<&mut HardwareProfile>, name: &QString, url: &QString) -> bool;
        #[qinvokable]
        fn import_template(self: Pin<&mut HardwareProfile>, url: &QString) -> QString;
    }

    impl cxx_qt::Threading for HardwareProfile {}
    impl cxx_qt::Initialize for HardwareProfile {}
}

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QVariant};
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
    changed: std::sync::atomic::AtomicBool,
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

/// Rust state behind `HardwareProfile` (the Python object's own fields).
pub struct HardwareProfileRust {
    device_name: String,
    device_guid: String,
    owner: String,
    template_error: String,
    path: String,
    text: String,
    /// Which start of the labels timer a tick belongs to (`QTimer.start` restarts).
    labels_gen: u64,
    /// The Device Pack slots (Python until H23B) and what they read back.
    pack: Option<Arc<dyn PackForward>>,
    pack_mirror: Arc<PackMirror>,
}

impl Default for HardwareProfileRust {
    fn default() -> Self {
        Self {
            device_name: DEFAULT_DEVICE.to_owned(),
            device_guid: String::new(),
            owner: String::new(),
            template_error: String::new(),
            path: String::new(),
            text: "{}".to_owned(),
            labels_gen: 0,
            pack: None,
            pack_mirror: Arc::new(PackMirror::default()),
        }
    }
}

impl cxx_qt::Initialize for qobject::HardwareProfile {
    fn initialize(mut self: Pin<&mut Self>) {
        // First: the generation is new before any card asks for its rows.
        if let Some(h) = host() {
            h.hook_profile_generation();
            let mirror = self.pack_mirror.clone();
            let changed = self.pack_mirror.clone();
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
                Box::new(move || {
                    changed
                        .changed
                        .store(true, std::sync::atomic::Ordering::SeqCst);
                }),
            );
            self.as_mut().rust_mut().get_mut().pack = pack;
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
    /// Runs rules over this object's state, then emits the signals the call collected, in
    /// order (the Python slot emitted them as it went).
    fn rules<T>(
        mut self: Pin<&mut Self>,
        default: T,
        f: impl FnOnce(&mut HardwareRules<'_>, &dyn HardwareHost) -> T,
    ) -> T {
        let Some(host) = host() else {
            return default;
        };
        let now = || host.now();
        let (out, signals) = {
            let mut r = HardwareRules::new(host.store(), &now, host.install_root());
            r.device_name = self.device_name.clone();
            r.device_guid = self.device_guid.clone();
            r.owner = self.owner.clone();
            r.template_error = self.template_error.clone();
            r.path = self.path.clone();
            r.text = self.text.clone();
            let out = f(&mut r, host.as_ref());
            let state = &mut self.as_mut().rust_mut().get_mut();
            state.device_name = r.device_name;
            state.device_guid = r.device_guid;
            state.owner = r.owner;
            state.template_error = r.template_error;
            state.path = r.path;
            state.text = r.text;
            *state
                .pack_mirror
                .guid
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = state.device_guid.clone();
            (out, r.signals)
        };
        for signal in signals {
            match signal {
                "pathChanged" => self.as_mut().path_changed(),
                "documentChanged" => self.as_mut().document_changed(),
                "recentColoursChanged" => self.as_mut().recent_colours_changed(),
                _ => {}
            }
        }
        out
    }

    fn get_path(&self) -> QString {
        qs(&self.path)
    }

    fn get_text(&self) -> QString {
        qs(&self.text)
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

    fn bindings_changed(mut self: Pin<&mut Self>) {
        let generation = {
            let state = &mut self.as_mut().rust_mut().get_mut();
            state.labels_gen += 1;
            state.labels_gen
        };
        let handle = self.qt_thread();
        SystemClock.call_after(
            "Device Map labels",
            LABELS_DELAY,
            Box::new(move || {
                // The window may have closed and the model gone: nothing then (Python's
                // timer was the object's child and went with it).
                let _ = handle.queue(move |model| {
                    if model.labels_gen == generation {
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

    fn note_colour(self: Pin<&mut Self>, hex_colour: &QString) {
        let Some(h) = settings_host() else {
            return;
        };
        if edit::note_colour(h.settings(), &hex_colour.to_string()) {
            self.recent_colours_changed();
        }
    }

    fn image_aspect(self: Pin<&mut Self>, stored: &QString) -> f64 {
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

    fn set_device_guid(self: Pin<&mut Self>, guid: &QString) {
        let guid = guid.to_string();
        self.rules((), |r, _| r.set_device_guid(&guid));
    }

    fn saved_layouts(self: Pin<&mut Self>, device_name: &QString) -> QList<QVariant> {
        let name = device_name.to_string();
        let rows = self.rules(Vec::new(), |r, _| r.saved_layouts(&name));
        variant_list(&rows)
    }

    fn layout_nodes(self: Pin<&mut Self>, slug: &QString, device_name: &QString) -> QString {
        let (slug, name) = (slug.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, _| r.layout_nodes(&slug, &name)))
    }

    fn templates(self: Pin<&mut Self>) -> QList<QVariant> {
        let rows = self.rules(Vec::new(), |r, _| r.templates());
        variant_list(&rows)
    }

    fn template_exists(self: Pin<&mut Self>, name: &QString) -> bool {
        let name = name.to_string();
        self.rules(false, |r, _| r.template_exists(&name))
    }

    fn save_template(
        self: Pin<&mut Self>,
        name: &QString,
        nodes_json: &QString,
        device_name: &QString,
    ) -> bool {
        let (name, nodes, device) = (
            name.to_string(),
            nodes_json.to_string(),
            device_name.to_string(),
        );
        self.rules(false, |r, _| r.save_template(&name, &nodes, &device))
    }

    fn template_nodes(self: Pin<&mut Self>, name: &QString, device_name: &QString) -> QString {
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

    fn delete_template(self: Pin<&mut Self>, name: &QString) -> bool {
        let name = name.to_string();
        self.rules(false, |r, _| r.delete_template(&name))
    }

    fn template_error(&self) -> QString {
        qs(&self.template_error)
    }

    fn rename_template(self: Pin<&mut Self>, name: &QString, new_name: &QString) -> bool {
        let (name, new_name) = (name.to_string(), new_name.to_string());
        self.rules(false, |r, _| r.rename_template(&name, &new_name))
    }

    fn save_recovery(self: Pin<&mut Self>, device_name: &QString, payload: &QString) -> bool {
        let (name, payload) = (device_name.to_string(), payload.to_string());
        self.rules(false, |r, _| r.save_recovery(&name, &payload))
    }

    fn load_recovery(self: Pin<&mut Self>, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self.rules(String::new(), |r, _| r.load_recovery(&name)))
    }

    fn clear_recovery(self: Pin<&mut Self>, device_name: &QString) {
        let name = device_name.to_string();
        self.rules((), |r, _| r.clear_recovery(&name));
    }

    fn load(self: Pin<&mut Self>, device_name: &QString) -> QString {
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

    fn save(self: Pin<&mut Self>, device_name: &QString, json_text: &QString) -> bool {
        let (name, text) = (device_name.to_string(), json_text.to_string());
        self.rules(false, |r, _| r.save(&name, &text))
    }

    fn save_ui(self: Pin<&mut Self>, device_name: &QString, json_text: &QString) -> bool {
        let (name, text) = (device_name.to_string(), json_text.to_string());
        self.rules(false, |r, _| r.save_ui(&name, &text))
    }

    fn copy_overlay(self: Pin<&mut Self>, source_url: &QString, device_name: &QString) -> QString {
        let (url, name) = (source_url.to_string(), device_name.to_string());
        qs(&self.rules(String::new(), |r, h| {
            r.copy_overlay(&h.to_local_path(&url), &name)
        }))
    }

    fn keep_image(self: Pin<&mut Self>, device_name: &QString, source_url: &QString) -> QString {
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

    fn keep_photo(self: Pin<&mut Self>, device_name: &QString, source_url: &QString) -> QString {
        self.copy_image(source_url, device_name)
    }

    fn copy_image(self: Pin<&mut Self>, source_url: &QString, device_name: &QString) -> QString {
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

    fn choose_picture_for(self: Pin<&mut Self>, _reference: &QString, url: &QString) -> QString {
        let url = url.to_string();
        qs(&self.rules(String::new(), |r, h| {
            let src = h.local_image(&url);
            r.choose_picture_for(src.as_deref())
        }))
    }

    fn begin_edit_for(self: Pin<&mut Self>, device_name: &QString, owner: &QString) {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules((), |r, _| r.begin_edit_for(&name, &owner));
    }

    fn edit_active_for(self: Pin<&mut Self>, device_name: &QString, owner: &QString) -> bool {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules(false, |r, _| r.edit_active_for(&name, &owner))
    }

    fn cancel_edit(self: Pin<&mut Self>, device_name: &QString) -> bool {
        self.cancel_edit_for(device_name, &QString::default())
    }

    fn cancel_edit_for(self: Pin<&mut Self>, device_name: &QString, owner: &QString) -> bool {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        self.rules(false, |r, _| r.cancel_edit_for(&name, &owner))
    }

    fn recover_edit(self: Pin<&mut Self>, device_name: &QString) -> QString {
        self.recover_edit_for(device_name, &QString::default())
    }

    fn recover_edit_for(self: Pin<&mut Self>, device_name: &QString, owner: &QString) -> QString {
        let (name, owner) = (device_name.to_string(), owner.to_string());
        qs(&self.rules(String::new(), |r, _| r.recover_edit_for(&name, &owner)))
    }

    fn commit_edit_for(self: Pin<&mut Self>, device_name: &QString, owner: &QString) -> QString {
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

    fn image_url(self: Pin<&mut Self>, stored: &QString) -> QString {
        let stored = stored.to_string();
        qs(&self.rules(String::new(), |r, _| r.image_url(&stored)))
    }

    fn has_device_image(self: Pin<&mut Self>, device_name: &QString) -> bool {
        let name = device_name.to_string();
        self.rules(false, |r, _| r.has_device_image(&name))
    }

    fn profile_photo_url(self: Pin<&mut Self>, device_name: &QString) -> QString {
        let name = device_name.to_string();
        qs(&self.rules(String::new(), |r, h| r.photo_url(h.plane(), &name, true)))
    }

    fn profile_photo_url_for(
        mut self: Pin<&mut Self>,
        device_name: &QString,
        guid: &QString,
    ) -> QString {
        self.as_mut().set_device_guid(guid);
        self.profile_photo_url(device_name)
    }

    fn generated_photo_url(self: Pin<&mut Self>, device_name: &QString) -> QString {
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
        mut self: Pin<&mut Self>,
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
                .as_mut()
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

    fn export_template(mut self: Pin<&mut Self>, name: &QString, url: &QString) -> bool {
        let Some(h) = host() else {
            return false;
        };
        let error = h.export_template(&name.to_string(), &url.to_string());
        self.as_mut().rust_mut().get_mut().template_error = error.clone();
        error.is_empty()
    }

    fn import_template(mut self: Pin<&mut Self>, url: &QString) -> QString {
        let Some(h) = host() else {
            return QString::default();
        };
        let name = h.import_template(&url.to_string());
        if !name.is_empty() && self.as_mut().template_exists(&qs(&name)) {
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
    fn pack(mut self: Pin<&mut Self>, name: &str, args: Vec<Value>) -> Value {
        let Some(pack) = self.pack.clone() else {
            return Value::Null;
        };
        // The id the slot reads is this object's now.
        *self
            .pack_mirror
            .guid
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = self.device_guid.clone();
        let out = pack.call(name, args);
        if self
            .pack_mirror
            .changed
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            self.as_mut().pack_exporting_changed();
        }
        out
    }

    fn pack_text(self: Pin<&mut Self>, name: &str, args: Vec<Value>) -> QString {
        match self.pack(name, args) {
            Value::String(text) => qs(&text),
            _ => QString::default(),
        }
    }

    fn get_pack_exporting(&self) -> bool {
        self.pack
            .as_ref()
            .is_some_and(|p| p.call("packExporting", Vec::new()) == Value::Bool(true))
    }

    fn pack_done(mut self: Pin<&mut Self>, result: &QString) {
        self.as_mut().pack("pack_done", Vec::new());
        self.as_mut().pack_exporting_changed();
        self.pack_exported(result.clone());
    }

    fn default_export_url(self: Pin<&mut Self>, device_name: &QString) -> QString {
        self.pack_text(
            "defaultExportUrl",
            vec![Value::String(device_name.to_string())],
        )
    }

    fn pack_devices(self: Pin<&mut Self>) -> QString {
        self.pack_text("packDevices", Vec::new())
    }

    fn peek_pack_device_by_id(
        self: Pin<&mut Self>,
        device_name: &QString,
        device_guid: &QString,
    ) -> QString {
        self.pack_text(
            "peekPackDeviceById",
            vec![
                Value::String(device_name.to_string()),
                Value::String(device_guid.to_string()),
            ],
        )
    }

    fn peek_pack_zip(self: Pin<&mut Self>, zip_url: &QString) -> QString {
        self.pack_text("peekPackZip", vec![Value::String(zip_url.to_string())])
    }

    fn export_pack(
        self: Pin<&mut Self>,
        device_name: &QString,
        dest_url: &QString,
        options: &QString,
    ) -> QString {
        self.pack_text("exportPack", strings(&[device_name, dest_url, options]))
    }

    fn export_pack_async(
        self: Pin<&mut Self>,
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
        self: Pin<&mut Self>,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        self.pack_text("importPack", strings(&[zip_url, target_name, selection]))
    }

    fn preview_pack_import(
        self: Pin<&mut Self>,
        zip_url: &QString,
        target_name: &QString,
        selection: &QString,
    ) -> QString {
        self.pack_text(
            "previewPackImport",
            strings(&[zip_url, target_name, selection]),
        )
    }

    fn undo_pack_import(self: Pin<&mut Self>) -> QString {
        self.pack_text("undoPackImport", Vec::new())
    }

    fn undo_pack_import_force(self: Pin<&mut Self>, force: bool) -> QString {
        self.pack_text("undoPackImport", vec![Value::Bool(force)])
    }

    fn keep_pack_import(self: Pin<&mut Self>) {
        self.pack("keepPackImport", Vec::new());
    }

    fn drop_pack_preview(self: Pin<&mut Self>) {
        self.pack("dropPackPreview", Vec::new());
    }

    fn can_undo_pack_import(self: Pin<&mut Self>) -> bool {
        self.pack("canUndoPackImport", Vec::new()) == Value::Bool(true)
    }
}

fn strings(values: &[&QString]) -> Vec<Value> {
    values
        .iter()
        .map(|v| Value::String(v.to_string()))
        .collect()
}
