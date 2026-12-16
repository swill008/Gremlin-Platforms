// SPDX-License-Identifier: GPL-3.0-only

//! QML-TYPES (J3): `OscDeviceManagementModel` (`gremlin/ui/osc_device_model.py`) and
//! `OscBulkCapture` (`gremlin/ui/osc_bulk.py`), registered in `Gremlin.Device` by
//! `program_types` and made by `ModelFactory` only. The OSC page's Add, Import, Listen and
//! Bulk capture windows call them (`OscPage.qml`, `OscAddDialog.qml`, `OscImportDialog.qml`,
//! `WindowOscMonitor.qml`). The rules are `gremlin_core::osc_device_model`,
//! `gremlin_core::osc_bulk` and `gremlin_core::osc_device_model::tosc`; what the model reads
//! is [`crate::osc_model_host`], installed by the app with [`install`].
//!
//! Differences from Python: a message the runtime's Listen caught reaches the model through
//! the Qt event loop with the owner that started the Listen taken when it was caught, not read
//! again afterwards. `inputIdentifier(index)` is not here: no QML file, Python model or the
//! control API calls it on this model (`DeviceBindingsPage.qml` calls it on `Device`; the OSC
//! page's inputs are the Rust `OscLayoutModel`'s); only Python's own unit test did.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("gremlin_ui_program_types.h");

        #[cxx_name = "gremlin_ui_new_osc_device_model"]
        fn new_osc_device_model(parent: usize) -> *mut OscDeviceManagementModel;
        #[cxx_name = "gremlin_ui_new_osc_bulk_capture"]
        fn new_osc_bulk_capture(parent: usize) -> *mut OscBulkCapture;
        /// Calls `startBulk(settings)` on the QObject held by `model` (`program_types.cpp`).
        #[cxx_name = "gremlin_ui_osc_bulk_start"]
        fn osc_bulk_start(model: &QVariant, settings: &QVariant);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qproperty(QString, guid, READ = guid_get, CONSTANT)]
        #[qproperty(bool, listening, READ = listening_get, NOTIFY = listen_changed)]
        #[qproperty(i32, bulk_skipped, READ = bulk_skipped_get, NOTIFY = bulk_skipped_changed)]
        type OscDeviceManagementModel = super::OscDeviceManagementModelRust;

        #[qsignal]
        fn listen_changed(self: Pin<&mut OscDeviceManagementModel>);

        #[qsignal]
        fn command_captured(
            self: Pin<&mut OscDeviceManagementModel>,
            address: QString,
            shown: QString,
        );

        /// An input was added (Add, Listen, Import): the OSC page selects it.
        #[qsignal]
        fn input_added(self: Pin<&mut OscDeviceManagementModel>, uid: QString);

        #[qsignal]
        fn bulk_skipped_changed(self: Pin<&mut OscDeviceManagementModel>);

        fn guid_get(self: &OscDeviceManagementModel) -> QString;
        fn listening_get(self: &OscDeviceManagementModel) -> bool;
        fn bulk_skipped_get(self: &OscDeviceManagementModel) -> i32;

        #[cxx_override]
        fn row_count(self: &OscDeviceManagementModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &OscDeviceManagementModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_override]
        fn role_names(self: &OscDeviceManagementModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn check_new_input(
            self: &OscDeviceManagementModel,
            settings: &QMap_QString_QVariant,
        ) -> QString;

        #[qinvokable]
        fn create_configured_input(
            self: Pin<&mut OscDeviceManagementModel>,
            settings: &QMap_QString_QVariant,
        ) -> bool;

        #[qinvokable]
        fn create_mapped_input(
            self: Pin<&mut OscDeviceManagementModel>,
            type_str: &QString,
            label: &QString,
        );

        #[qinvokable]
        fn import_inputs(self: Pin<&mut OscDeviceManagementModel>, text: &QString) -> QString;

        #[qinvokable]
        fn read_import_text(
            self: &OscDeviceManagementModel,
            path: &QString,
        ) -> QMap_QString_QVariant;

        #[qinvokable]
        fn preview_touch_osc(
            self: &OscDeviceManagementModel,
            path: &QString,
        ) -> QMap_QString_QVariant;

        #[qinvokable]
        fn import_touch_osc(
            self: Pin<&mut OscDeviceManagementModel>,
            path: &QString,
            chosen: &QList_QVariant,
        ) -> QString;

        #[qinvokable]
        fn set_capture_settings(
            self: Pin<&mut OscDeviceManagementModel>,
            settings: &QMap_QString_QVariant,
        );

        #[qinvokable]
        fn listen_for_input(self: Pin<&mut OscDeviceManagementModel>);

        /// Python's `@Slot()` form: no settings, the capture settings stay as they are.
        #[qinvokable]
        #[cxx_name = "listenForCommand"]
        fn listen_for_command_plain(self: Pin<&mut OscDeviceManagementModel>);

        /// Python's `@Slot("QVariantMap")` form: the Add window's settings are kept first.
        #[qinvokable]
        #[cxx_name = "listenForCommand"]
        fn listen_for_command(self: Pin<&mut OscDeviceManagementModel>, settings: &QVariant);

        #[qinvokable]
        fn cancel_listen(self: Pin<&mut OscDeviceManagementModel>);

        /// Bulk capture's start (`OscBulkCapture.start` calls it; Python's `start_bulk`).
        #[qinvokable]
        fn start_bulk(self: Pin<&mut OscDeviceManagementModel>, settings: &QVariant);

        #[qinvokable]
        fn matches_seen(self: &OscDeviceManagementModel, address: &QString) -> i32;

        #[qinvokable]
        fn copy_text(self: &OscDeviceManagementModel, text: &QString) -> bool;

        #[qinvokable]
        fn set_mode(self: Pin<&mut OscDeviceManagementModel>, mode: &QString);

        #[qinvokable]
        fn refresh_input(self: Pin<&mut OscDeviceManagementModel>, index: i32);
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_reset_model(self: Pin<&mut OscDeviceManagementModel>);

        #[inherit]
        fn end_reset_model(self: Pin<&mut OscDeviceManagementModel>);

        #[inherit]
        fn index(
            self: &OscDeviceManagementModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[inherit]
        #[qsignal]
        fn data_changed(
            self: Pin<&mut OscDeviceManagementModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for OscDeviceManagementModel {}
    impl cxx_qt::Initialize for OscDeviceManagementModel {}

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        type OscBulkCapture = super::OscBulkCaptureRust;

        /// `start(model, settings)`: Bulk capture on `model` with the Add window's settings.
        #[qinvokable]
        fn start(self: &OscBulkCapture, model: &QVariant, settings: &QVariant);
    }
}

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QMap, QMapPair_QString_QVariant,
    QModelIndex, QString, QVariant,
};
use gremlin_core::clock;
use gremlin_core::notices::{Delivery, Notice, Origin, Topic};
use gremlin_core::osc::{self, py_str};
use gremlin_core::osc_bulk::{BulkCapture, BulkOutcome};
use gremlin_core::osc_device_model::{normalize_settings, AddOutcome};
use gremlin_core::sync::lock;
use gremlin_core::trace::{self, OscArea, OscOpts};
use serde_json::{Map, Value};

use crate::osc_model_host::{self as hosts, OscModelHost};
use crate::qjson::{json_map, json_of, map_of};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// `QtCore.Qt.ItemDataRole.UserRole`.
const USER_ROLE: i32 = 256;
/// The roles' names, by role number (`OscDeviceManagementModel.roles`).
const ROLES: [(i32, &str); 5] = [
    (USER_ROLE + 1, "name"),
    (USER_ROLE + 2, "label"),
    (USER_ROLE + 6, "description"),
    (USER_ROLE + 7, "uid"),
    (USER_ROLE + 8, "mode"),
];

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::OscDeviceManagementModel>>> =
    Mutex::new(Vec::new());

/// Rust state behind `OscDeviceManagementModel`.
pub struct OscDeviceManagementModelRust {
    /// `_mode`: the profile mode the description role reads (`setMode`).
    mode: String,
    /// `_capture_only`: the next message is only reported, not added.
    capture_only: bool,
    /// `_capture`: the Add window's settings used by Listen and Bulk capture.
    capture: Map<String, Value>,
    /// `_bulk`: Bulk capture listens.
    bulk_active: bool,
    /// The last Bulk capture's state (kept after it stops: `bulkSkipped` still reads it).
    bulk: Option<BulkCapture>,
    /// `_bulk_skipped`.
    skipped: i32,
}

impl Default for OscDeviceManagementModelRust {
    fn default() -> Self {
        Self {
            mode: "Default".to_owned(),
            capture_only: false,
            capture: Map::new(),
            bulk_active: false,
            bulk: None,
            skipped: 0,
        }
    }
}

/// Rust state behind `OscBulkCapture` (none).
#[derive(Default)]
pub struct OscBulkCaptureRust;

impl cxx_qt::Initialize for qobject::OscDeviceManagementModel {
    fn initialize(self: Pin<&mut Self>) {
        lock(&LIVE).push(self.qt_thread());
    }
}

/// Runs `call` on every live model, on the main thread.
fn for_each_live(
    call: impl Fn(Pin<&mut qobject::OscDeviceManagementModel>) + Clone + Send + 'static,
) {
    lock(&LIVE).retain(|handle| {
        let call = call.clone();
        handle.queue(call).is_ok()
    });
}

/// The OSC runtime caught a message in a Listen: each model takes it when it started that
/// Listen (any thread; the models read it on the main thread).
fn learned(address: &str, args: &[osc::Value], owner: Option<u64>) {
    lock(&LIVE).retain(|handle| {
        let (address, args) = (address.to_owned(), args.to_vec());
        handle
            .queue(move |model| model.on_learned(&address, &args, owner))
            .is_ok()
    });
}

/// Installs what the OSC models read and follows the runtime's `learned` and `listenChanged`
/// (the app, once, with the program's rows and OSC manager).
pub fn install(host: OscModelHost) {
    let signals = host.manager.shared().signals().clone();
    hosts::install(host);
    signals.on_learned(Arc::new(learned));
    signals.on_listen_changed(Arc::new(|| for_each_live(|m| m.listen_changed())));
}

fn text(value: &str) -> QString {
    QString::from(value)
}

impl qobject::OscDeviceManagementModel {
    /// The owner id a Listen of this model carries (Python passed `owner=self`).
    fn owner(&self) -> u64 {
        (self as *const Self) as usize as u64
    }

    fn guid_get(&self) -> QString {
        text(gremlin_core::modules::UUID_OSC)
    }

    fn listening_get(&self) -> bool {
        hosts::host().is_some_and(|h| h.manager.is_listening())
    }

    fn bulk_skipped_get(&self) -> i32 {
        self.rust().skipped
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        hosts::host().map_or(0, |h| i32::try_from(h.device.len()).unwrap_or(i32::MAX))
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(&(_, name)) = ROLES.iter().find(|(r, _)| *r == role) else {
            return QVariant::from(&text("Unknown"));
        };
        let Some(host) = hosts::host() else {
            return QVariant::from(&text(""));
        };
        let row = usize::try_from(index.row())
            .ok()
            .and_then(|i| hosts::ordered(&host.device).into_iter().nth(i));
        let Some(row) = row else {
            return QVariant::from(&text(""));
        };
        let uid = row
            .uid
            .as_str()
            .map_or_else(|| row.uid.to_string(), str::to_owned);
        let shown = match name {
            "name" => hosts::row_name(&row),
            "label" => row.label.clone(),
            "uid" => uid,
            "mode" => row.mode.clone(),
            // `_description_from_item(profile.get_input_item(...))`.
            "description" => (host.description)(
                gremlin_core::modules::UUID_OSC,
                row.input_type,
                row.input_id,
                &self.rust().mode,
            ),
            _ => String::new(),
        };
        QVariant::from(&text(&shown))
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in ROLES {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    /// Shows every row again (`beginResetModel` / `endResetModel`).
    fn reset_rows(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().end_reset_model();
    }

    /// What a page edit asked for: the rows are shown again after an add, and the page selects
    /// the input (`inputAdded`). Answers whether an input was added.
    fn after_add(mut self: Pin<&mut Self>, out: AddOutcome) -> bool {
        if out.added {
            self.as_mut().reset_rows();
        }
        if let Some(uid) = &out.select {
            self.as_mut().input_added(text(uid));
        }
        out.added
    }

    /// Why these settings can't become a new input ("" when they can): the Add window asks
    /// it before it closes, so a refused address leaves it open (82).
    fn check_new_input(&self, settings: &VariantMap) -> QString {
        let why = hosts::host()
            .map(|host| host.device.new_input_problem(&json_map(settings)))
            .unwrap_or_default();
        text(&why)
    }

    fn create_configured_input(mut self: Pin<&mut Self>, settings: &VariantMap) -> bool {
        let Some(host) = hosts::host() else {
            return false;
        };
        let out = host.device.create_configured_input(&json_map(settings));
        self.as_mut().after_add(out)
    }

    fn create_mapped_input(mut self: Pin<&mut Self>, type_str: &QString, label: &QString) {
        let Some(host) = hosts::host() else {
            return;
        };
        match host
            .device
            .create_mapped_input(&type_str.to_string(), &label.to_string())
        {
            Ok(out) => {
                self.as_mut().after_add(out);
            }
            // Python let it rise into Qt, which printed it.
            Err(error) => log::error!(target: "system", "createMappedInput: {error}"),
        }
    }

    /// After an import: the rows are shown again and the page selects the last one added.
    fn after_import(mut self: Pin<&mut Self>, select: Option<String>) {
        if let Some(uid) = select {
            self.as_mut().reset_rows();
            self.as_mut().input_added(text(&uid));
        }
    }

    fn import_inputs(mut self: Pin<&mut Self>, input: &QString) -> QString {
        let Some(host) = hosts::host() else {
            return text("");
        };
        let (result, select) = host.device.import_inputs(&input.to_string());
        self.as_mut().after_import(select);
        text(&result)
    }

    fn read_import_text(&self, path: &QString) -> VariantMap {
        let (body, error) = hosts::read_import_text(&path.to_string());
        let mut map = Map::new();
        map.insert("text".into(), Value::from(body));
        map.insert("error".into(), Value::from(error));
        map_of(&map)
    }

    fn preview_touch_osc(&self, path: &QString) -> VariantMap {
        match hosts::host().map(|h| h.device.touchosc_preview(&path.to_string())) {
            Some(Value::Object(map)) => map_of(&map),
            _ => VariantMap::default(),
        }
    }

    fn import_touch_osc(
        mut self: Pin<&mut Self>,
        path: &QString,
        chosen: &QList<QVariant>,
    ) -> QString {
        let Some(host) = hosts::host() else {
            return text("");
        };
        // `int(i)` of each ticked row number.
        let chosen: Vec<i64> = chosen
            .iter()
            .filter_map(|v| match json_of(v) {
                Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
                _ => None,
            })
            .collect();
        let (result, select) = host
            .device
            .import_touchosc_inputs(&path.to_string(), &chosen);
        self.as_mut().after_import(select);
        text(&result)
    }

    fn set_capture_settings(mut self: Pin<&mut Self>, settings: &VariantMap) {
        self.as_mut().rust_mut().capture = normalize_settings(&json_map(settings));
    }

    fn listen_for_input(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().capture_only = false;
        let owner = self.owner();
        if let Some(host) = hosts::host() {
            host.manager.listen_once(false, Some(owner));
        }
    }

    fn listen_for_command_plain(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().bulk_active = false;
        self.as_mut().rust_mut().capture_only = true;
        let owner = self.owner();
        if let Some(host) = hosts::host() {
            host.manager.listen_once(false, Some(owner));
        }
    }

    fn listen_for_command(mut self: Pin<&mut Self>, settings: &QVariant) {
        self.as_mut().rust_mut().bulk_active = false;
        if let Value::Object(map) = json_of(settings) {
            self.as_mut().rust_mut().capture = normalize_settings(&map);
        }
        self.as_mut().rust_mut().capture_only = true;
        let owner = self.owner();
        if let Some(host) = hosts::host() {
            host.manager.listen_once(false, Some(owner));
        }
    }

    fn cancel_listen(mut self: Pin<&mut Self>) {
        let owner = self.owner();
        let Some(host) = hosts::host() else {
            return;
        };
        if !host.manager.listens_for(owner) {
            return; // another window's Listen
        }
        {
            let mut state = self.as_mut().rust_mut();
            state.bulk_active = false;
            state.capture_only = false;
        }
        host.manager.cancel_listen(Some(owner));
    }

    /// `start_bulk(model, settings)`: every new address becomes an input with the Add window's
    /// settings (D-09-OSC-INPUT). `settings` is the window's map; an old caller's type text
    /// ("Button" / "Axis") still works.
    fn start_bulk(mut self: Pin<&mut Self>, settings: &QVariant) {
        let given = json_of(settings);
        let (map, legacy) = match &given {
            Value::Object(map) => (Some(map.clone()), String::new()),
            Value::String(text) => (None, text.clone()),
            _ => (None, String::new()),
        };
        {
            let mut state = self.as_mut().rust_mut();
            state.capture_only = true;
            state.bulk_active = true;
            if let Some(map) = &map {
                state.capture = normalize_settings(map);
            }
            state.bulk = Some(BulkCapture::start(map.as_ref(), &legacy));
        }
        self.as_mut().set_skipped(0);
        let owner = self.owner();
        if let Some(host) = hosts::host() {
            host.manager.listen_bulk(Some(owner));
        }
    }

    /// `_bulk_skipped = value`: says `bulkSkippedChanged` when it moved.
    fn set_skipped(mut self: Pin<&mut Self>, value: i32) {
        if self.rust().skipped != value {
            self.as_mut().rust_mut().skipped = value;
            self.bulk_skipped_changed();
        }
    }

    fn matches_seen(&self, address: &QString) -> i32 {
        hosts::host().map_or(0, |h| {
            i32::try_from(h.device.seen_matching(&address.to_string(), None).len())
                .unwrap_or(i32::MAX)
        })
    }

    fn copy_text(&self, body: &QString) -> bool {
        let body = body.to_string();
        let clipboard = hosts::host().and_then(|h| h.clipboard.clone());
        match clipboard {
            Some(clipboard) if !body.is_empty() => {
                clipboard.set_text(&body);
                true
            }
            _ => false,
        }
    }

    fn set_mode(mut self: Pin<&mut Self>, mode: &QString) {
        self.as_mut().rust_mut().mode = mode.to_string();
        let count = self.row_count(&QModelIndex::default());
        if count > 0 {
            self.as_mut().changed_rows(0, count - 1);
        }
    }

    fn refresh_input(self: Pin<&mut Self>, index: i32) {
        self.changed_rows(index, index);
    }

    fn changed_rows(mut self: Pin<&mut Self>, first: i32, last: i32) {
        let top = self.index(first, 0, &QModelIndex::default());
        let bottom = self.index(last, 0, &QModelIndex::default());
        self.as_mut()
            .data_changed(&top, &bottom, &QList::<i32>::default());
    }

    /// `_on_learned(address, args)`: a message the runtime's Listen caught (main thread).
    fn on_learned(
        mut self: Pin<&mut Self>,
        address: &str,
        args: &[osc::Value],
        owner: Option<u64>,
    ) {
        if owner.is_some_and(|held| held != self.owner()) {
            // Another model's Listen (the OSC Monitor has its own).
            trace::global().osc(
                OscArea::Setup,
                &format!("Listen: {address} not taken (another window listens)"),
                OscOpts {
                    rate: true,
                    key: Some("listen-owner"),
                    ..OscOpts::default()
                },
            );
            return;
        }
        let Some(host) = hosts::host() else {
            return;
        };
        if self.rust().bulk_active {
            self.as_mut().bulk_learned(&host, address, args);
            return;
        }
        if self.rust().capture_only {
            self.as_mut().rust_mut().capture_only = false;
            let shown = args.iter().map(py_str).collect::<Vec<_>>().join(", ");
            self.command_captured(text(address), text(&shown));
            return;
        }
        let settings = hosts::learned_settings(&self.rust().capture, address, args);
        let out = host.device.create_configured_input(&settings);
        if self.as_mut().after_add(out) {
            if let Some(program) = crate::program_types::hosts() {
                program.notices.send(
                    Notice::ShowNotification {
                        title: format!("Bound OSC input {address}"),
                        text: "Map it to vJoy on the right, then run the profile.".to_owned(),
                    },
                    Origin::Rust,
                );
            }
        }
    }

    /// `on_bulk_learned`: a repeat within the debounce or an address an input already
    /// answers is skipped; otherwise it becomes an input.
    fn bulk_learned(
        mut self: Pin<&mut Self>,
        host: &OscModelHost,
        address: &str,
        args: &[osc::Value],
    ) {
        let Some(mut bulk) = self.as_mut().rust_mut().bulk.take() else {
            return;
        };
        let now = clock::program();
        let outcome = host.device.bulk_learned(&mut bulk, &*now, address, args);
        let skipped = i32::try_from(bulk.skipped()).unwrap_or(i32::MAX);
        self.as_mut().rust_mut().bulk = Some(bulk);
        match outcome {
            BulkOutcome::Repeat => {}
            BulkOutcome::Answered => self.as_mut().set_skipped(skipped),
            BulkOutcome::Captured { shown, created } => {
                self.as_mut().command_captured(text(address), text(&shown));
                match created {
                    Ok(out) => {
                        self.as_mut().after_add(out);
                    }
                    // Python let it rise out of `on_bulk_learned`.
                    Err(error) => log::error!(target: "system", "Bulk capture: {error}"),
                }
            }
        }
    }
}

/// The mode of the capture settings the model holds (tests).
#[cfg(test)]
pub fn capture_mode(model: &qobject::OscDeviceManagementModel) -> Option<String> {
    model
        .rust()
        .capture
        .get("mode")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

impl qobject::OscBulkCapture {
    fn start(&self, model: &QVariant, settings: &QVariant) {
        if model.is_null() {
            return;
        }
        qobject::osc_bulk_start(model, settings);
    }
}

/// A new `OscDeviceManagementModel` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_model_address(parent: usize) -> usize {
    qobject::new_osc_device_model(parent) as usize
}

/// A new `OscBulkCapture` as a `QObject*` address, owned by the QObject at `parent`.
pub fn new_bulk_address(parent: usize) -> usize {
    qobject::new_osc_bulk_capture(parent) as usize
}

/// Puts both types in `ModelFactory`'s list and follows the notices that show the rows again
/// (`profileChanged`, `oscDeviceModified`, `oscDeviceReloaded`, `inputItemChanged(int)`) on
/// the installed hub (`program_types::install` calls it once the hosts are installed).
pub fn register() {
    crate::program_types::factory_register("OscDeviceManagementModel", new_model_address);
    crate::program_types::factory_register("OscBulkCapture", new_bulk_address);
    let Some(program) = crate::program_types::hosts() else {
        return;
    };
    // For the program's life (the hub closes at quit, S13).
    for topic in [
        Topic::ProfileChanged,
        Topic::OscDeviceModified,
        Topic::OscDeviceReloaded,
    ] {
        let _ = program.notices.subscribe(
            topic,
            Delivery::Auto,
            Arc::new(|_| for_each_live(|m| m.reset_rows())),
        );
    }
    let _ = program.notices.subscribe(
        Topic::InputItemChanged,
        Delivery::Auto,
        Arc::new(|notice| {
            if let Notice::InputItemChanged(index) = notice {
                let index = *index;
                for_each_live(move |m| m.refresh_input(index));
            }
        }),
    );
}
