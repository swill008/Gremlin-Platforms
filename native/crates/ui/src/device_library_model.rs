// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceLibraryModel`: Tools > Device Library's model (10), the context property
//! `deviceLibrary` (`WindowDeviceLibrary.qml` and its dialogs). Moved from
//! `gremlin/ui/device_library_model.py`; every QML-facing property, slot and signal keeps its
//! name, arguments and value. The list rules are in [`crate::device_library_window`], the
//! changes, plans and Undo steps in [`crate::device_library_ops`]; this file is the Qt shell:
//! it hands QML's values to the state, performs the state's effects (signals, queued work,
//! timers) and converts JSON to and from `QVariant`.
//!
//! Python start-up code makes it with `gremlin_ui.new_device_library_model(backend, watch)`
//! (`gremlin.ui.rust_install.new_device_library_model`); the backend is that model's own
//! (`_DeviceLibraryBackend`, one Python call per method). `deviceNamesChanged` reaches every
//! model, a device change only the ones made with `watch` (`device_library_names_changed`,
//! `device_library_devices_changed`); History's Clear empties every model's Undo steps
//! (`device_library_history_cleared`). Those arrive queued on the Qt thread.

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
        include!("gremlin_ui_device_library.h");

        /// A new `DeviceLibraryModel` with no parent, made in C++; the caller owns it.
        #[cxx_name = "gremlin_ui_new_device_library_model"]
        fn new_device_library_model() -> *mut DeviceLibraryModel;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QList_QVariant, rows, READ = get_rows, NOTIFY = changed)]
        #[qproperty(QString, selected, READ = get_selected, NOTIFY = changed)]
        #[qproperty(QMap_QString_QVariant, details, READ = get_details, NOTIFY = changed)]
        #[qproperty(QMap_QString_QVariant, filters, READ = get_filters, NOTIFY = changed)]
        #[qproperty(QString, search_text, READ = get_search_text, NOTIFY = changed)]
        #[qproperty(QString, status_text, READ = get_status_text, NOTIFY = changed)]
        #[qproperty(QString, folder_text, READ = get_folder_text, NOTIFY = changed)]
        #[qproperty(bool, busy, READ = get_busy, NOTIFY = busy_changed)]
        #[qproperty(QList_QVariant, selected_keys, READ = get_selected_keys, NOTIFY = changed)]
        #[qproperty(QList_QVariant, busy_keys, READ = get_busy_keys, NOTIFY = busy_changed)]
        #[qproperty(QString, undo_text, READ = get_undo_text, NOTIFY = steps_changed)]
        #[qproperty(QString, redo_text, READ = get_redo_text, NOTIFY = steps_changed)]
        #[qproperty(QList_QVariant, part_list, READ = get_part_list, CONSTANT)]
        #[qproperty(bool, planning, READ = get_planning, NOTIFY = planning_changed)]
        #[qproperty(f64, split_ratio, READ = get_split_ratio, CONSTANT)]
        type DeviceLibraryModel = super::DeviceLibraryModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn result(self: Pin<&mut DeviceLibraryModel>, value: &QMap_QString_QVariant);
        #[qsignal]
        fn busy_changed(self: Pin<&mut DeviceLibraryModel>);
        /// Undo or Redo changed (undoText, redoText).
        #[qsignal]
        fn steps_changed(self: Pin<&mut DeviceLibraryModel>);
        #[qsignal]
        fn planning_changed(self: Pin<&mut DeviceLibraryModel>);

        fn get_rows(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_selected(self: &DeviceLibraryModel) -> QString;
        fn get_details(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        fn get_filters(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        fn get_search_text(self: &DeviceLibraryModel) -> QString;
        fn get_status_text(self: &DeviceLibraryModel) -> QString;
        fn get_folder_text(self: &DeviceLibraryModel) -> QString;
        fn get_busy(self: &DeviceLibraryModel) -> bool;
        fn get_selected_keys(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_busy_keys(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_undo_text(self: &DeviceLibraryModel) -> QString;
        fn get_redo_text(self: &DeviceLibraryModel) -> QString;
        fn get_part_list(self: &DeviceLibraryModel) -> QList_QVariant;
        fn get_planning(self: &DeviceLibraryModel) -> bool;
        fn get_split_ratio(self: &DeviceLibraryModel) -> f64;

        #[qinvokable]
        fn refresh(self: Pin<&mut DeviceLibraryModel>);
        #[qinvokable]
        fn toggle_open(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn set_all_open(self: Pin<&mut DeviceLibraryModel>, on: bool);
        #[qinvokable]
        fn select(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn pick(self: Pin<&mut DeviceLibraryModel>, key: &QString, how: &QString);
        #[qinvokable]
        fn device_target(self: &DeviceLibraryModel, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn removal_plan(self: &DeviceLibraryModel, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn find_device(self: &DeviceLibraryModel, name: &QString, guid: &QString) -> QString;
        #[qinvokable]
        fn newest_setup(self: &DeviceLibraryModel, device_key: &QString) -> QString;
        #[qinvokable]
        fn set_filter(self: Pin<&mut DeviceLibraryModel>, name: &QString, on: bool);
        #[qinvokable]
        fn set_search(self: Pin<&mut DeviceLibraryModel>, text: &QString);
        #[qinvokable]
        fn rename(self: Pin<&mut DeviceLibraryModel>, key: &QString, name: &QString) -> bool;
        #[qinvokable]
        fn reset_name(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> bool;
        #[qinvokable]
        fn describe(self: Pin<&mut DeviceLibraryModel>, key: &QString, text: &QString) -> bool;
        /// Save Configuration to Library (S75): a device's settings, or on an autosaved
        /// configuration keep it. `profile_path`: "" no bindings, "." the open never-saved profile.
        #[qinvokable]
        fn save_configuration(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            profile_path: &QString,
            name: &QString,
            description: &QString,
        ) -> i32;
        #[qinvokable]
        fn plan_copy(
            self: Pin<&mut DeviceLibraryModel>,
            source_key: &QString,
            target_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
            modes: &QList_QVariant,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        #[qinvokable]
        fn copy(
            self: Pin<&mut DeviceLibraryModel>,
            source_key: &QString,
            target_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
            modes: &QList_QVariant,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        #[qinvokable]
        fn plan_swap(
            self: Pin<&mut DeviceLibraryModel>,
            first_key: &QString,
            second_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn swap(
            self: Pin<&mut DeviceLibraryModel>,
            first_key: &QString,
            second_key: &QString,
            parts: &QList_QVariant,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn plan_output(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            moves: &QMap_QString_QVariant,
            swap_other: bool,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn change_output(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            moves: &QMap_QString_QVariant,
            swap_other: bool,
            profiles: &QList_QVariant,
        ) -> i32;
        #[qinvokable]
        fn undo(self: Pin<&mut DeviceLibraryModel>) -> i32;
        #[qinvokable]
        fn redo(self: Pin<&mut DeviceLibraryModel>) -> i32;
        #[qinvokable]
        fn export_setup(self: Pin<&mut DeviceLibraryModel>, key: &QString, url: &QString) -> i32;
        /// Import Device (S76): the file's configuration, added to a stick (`stick_key`) or, with
        /// no key, a separate device.
        #[qinvokable]
        fn import_configuration(
            self: Pin<&mut DeviceLibraryModel>,
            url: &QString,
            stick_key: &QString,
            name: &QString,
            made_by: &QString,
            description: &QString,
        ) -> i32;
        /// What a file holds, for the Import page: answers `result` with op "lookAtFile".
        #[qinvokable]
        fn look_at_file(self: Pin<&mut DeviceLibraryModel>, url: &QString) -> i32;
        /// What a configuration (or a device's settings now) holds: op "contents".
        #[qinvokable]
        fn contents(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        /// The Device Map of a configuration for a mode: op "mapDoc".
        #[qinvokable]
        fn map_doc(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            mode: &QString,
            show: &QString,
        ) -> i32;
        /// Every difference between two configurations (`now:<device key>` is a stick's
        /// settings now): op "compare".
        #[qinvokable]
        fn compare(self: Pin<&mut DeviceLibraryModel>, left: &QString, right: &QString) -> i32;
        #[qinvokable]
        fn delete_item(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn begin_remove(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant);
        #[qinvokable]
        fn begin_clear_setup(self: Pin<&mut DeviceLibraryModel>, key: &QString);
        #[qinvokable]
        fn end_remove(self: Pin<&mut DeviceLibraryModel>);
        #[qinvokable]
        fn remove_device(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn delete_saved_setups(self: Pin<&mut DeviceLibraryModel>, key: &QString) -> i32;
        #[qinvokable]
        fn delete_many(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant) -> i32;
        /// What Make Active would do (S81): op "planActive".
        #[qinvokable]
        fn plan_active(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            choices: &QMap_QString_QVariant,
        ) -> i32;
        /// Make Active (S81). `edits`: "new", "replace" or "drop" what was edited since.
        #[qinvokable]
        fn make_active(
            self: Pin<&mut DeviceLibraryModel>,
            key: &QString,
            choices: &QMap_QString_QVariant,
            edits: &QString,
        ) -> i32;
        #[qinvokable]
        fn export_current(self: Pin<&mut DeviceLibraryModel>, key: &QString, url: &QString) -> i32;
        #[qinvokable]
        fn tidy_preview(self: &DeviceLibraryModel, months: i32) -> QList_QVariant;
        #[qinvokable]
        fn tidy(self: Pin<&mut DeviceLibraryModel>, keys: &QList_QVariant) -> i32;
        #[qinvokable]
        fn settings(self: &DeviceLibraryModel) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_settings(self: Pin<&mut DeviceLibraryModel>, values: &QMap_QString_QVariant) -> i32;
        #[qinvokable]
        fn connected_sticks(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn copy_targets(self: &DeviceLibraryModel) -> QList_QVariant;
        /// A device's configurations, `[{key, title, active, autosave}]`.
        #[qinvokable]
        fn configurations_of(self: &DeviceLibraryModel, device_key: &QString) -> QList_QVariant;
        /// The user's sticks an import can be added to, `[{key, label}]`.
        #[qinvokable]
        fn own_sticks(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn profiles_using(
            self: Pin<&mut DeviceLibraryModel>,
            guids: &QList_QVariant,
            always_open: bool,
        ) -> i32;
        /// `profilesUsing(guids)`: Python's second slot, `alwaysOpen` false.
        #[qinvokable]
        #[cxx_name = "profilesUsing"]
        fn profiles_using_saved(self: Pin<&mut DeviceLibraryModel>, guids: &QList_QVariant) -> i32;
        #[qinvokable]
        fn also_move_text(self: &DeviceLibraryModel, others: &QList_QVariant) -> QString;
        #[qinvokable]
        fn vjoy_numbers(self: &DeviceLibraryModel) -> QList_QVariant;
        #[qinvokable]
        fn set_split_ratio(self: &DeviceLibraryModel, ratio: f64);
        #[qinvokable]
        fn file_url(self: &DeviceLibraryModel, path: &QString) -> QString;
    }

    impl cxx_qt::Threading for DeviceLibraryModel {}
    impl cxx_qt::Initialize for DeviceLibraryModel {}
}

use std::cell::{Cell, RefCell};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use cxx_qt::Threading;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::threads::TimerHandle;
use serde_json::{json, Map, Value};

use crate::device_library_ops::{
    self as ops, call, raised, Backend, Effect, Failure, Host, Ops, Work, GROUP_LIMIT_MS,
};
use crate::device_library_window::{self as win, py_str, truthy};

pub(crate) type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `DeviceLibraryModel`.
pub struct DeviceLibraryModelRust {
    ops: RefCell<Ops>,
    backend: Option<Arc<dyn Backend>>,
    /// Each plan op's settle timer (a new ask cancels the last).
    timers: RefCell<Vec<(String, TimerHandle)>>,
    /// A refresh asked for while the state was borrowed (`device_library_ops::refresh`).
    refresh_later: Cell<bool>,
}

impl Default for DeviceLibraryModelRust {
    fn default() -> Self {
        Self {
            ops: RefCell::new(Ops::new()),
            backend: NEXT.with(|next| next.borrow_mut().take()),
            timers: RefCell::new(Vec::new()),
            refresh_later: Cell::new(false),
        }
    }
}

thread_local! {
    /// The backend of the model [`new_address`] is making.
    static NEXT: RefCell<Option<Arc<dyn Backend>>> = const { RefCell::new(None) };
}

/// A new `DeviceLibraryModel` over `backend` as a `QObject*` address, for
/// `shiboken6.wrapInstance(ptr, QObject)`.
pub fn new_address(backend: Arc<dyn Backend>) -> usize {
    NEXT.with(|next| *next.borrow_mut() = Some(backend));
    qobject::new_device_library_model() as usize
}

// ---- JSON and QVariant ---------------------------------------------------------------------

fn text(value: &str) -> QVariant {
    QVariant::from(&QString::from(value))
}

/// A JSON value as Python's value reached QML (an int fits 32 bits where it can).
pub(crate) fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        Value::String(t) => text(t),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

pub(crate) fn map_value(value: &Value) -> VariantMap {
    match value {
        Value::Object(map) => map_of(map),
        _ => VariantMap::default(),
    }
}

fn list_value(value: &Value) -> QList<QVariant> {
    match value {
        Value::Array(items) => list_of(items),
        _ => QList::default(),
    }
}

/// What QML handed in, as JSON (Python got the same values from PySide6).
pub(crate) fn json_of(variant: &QVariant) -> Value {
    match variant.type_name() {
        "" | "std::nullptr_t" => Value::Null,
        "bool" => json!(variant.value::<bool>().unwrap_or(false)),
        "int" | "short" | "qlonglong" | "uint" | "ushort" | "long" | "char" | "schar" | "uchar" => {
            json!(variant.value::<i64>().unwrap_or(0))
        }
        "qulonglong" | "ulong" => json!(variant.value::<u64>().unwrap_or(0)),
        "double" | "float" => {
            let f = variant.value::<f64>().unwrap_or(0.0);
            serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
        }
        "QVariantList" => json_list(&variant.value::<QList<QVariant>>().unwrap_or_default()),
        "QVariantMap" => json_map(&variant.value::<VariantMap>().unwrap_or_default()),
        "QStringList" => Value::Array(
            variant
                .value::<cxx_qt_lib::QStringList>()
                .map(|l| {
                    QList::<QString>::from(&l)
                        .iter()
                        .map(|s| json!(s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        "QUrl" => json!(variant
            .value::<cxx_qt_lib::QUrl>()
            .map(|u| u.to_string())
            .unwrap_or_default()),
        _ => variant
            .value::<QString>()
            .map_or(Value::Null, |t| json!(t.to_string())),
    }
}

fn json_list(list: &QList<QVariant>) -> Value {
    Value::Array(list.iter().map(json_of).collect())
}

fn json_items(list: &QList<QVariant>) -> Vec<Value> {
    list.iter().map(json_of).collect()
}

pub(crate) fn json_map(map: &VariantMap) -> Value {
    Value::Object(
        map.iter()
            .map(|(k, v)| (k.to_string(), json_of(v)))
            .collect(),
    )
}

fn strings(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(text(item));
    }
    list
}

/// `_paths(urls)`: the ticked profiles as local paths; "" is the open profile never saved.
fn paths(urls: &QList<QVariant>) -> Value {
    Value::Array(
        json_items(urls)
            .iter()
            .map(|u| {
                let s = py_str(u);
                json!(if s.is_empty() {
                    String::new()
                } else {
                    win::to_local_path(&s).0
                })
            })
            .collect(),
    )
}

// ---- The host ------------------------------------------------------------------------------

/// The model performing its state's effects.
struct QtHost<'a> {
    model: Pin<&'a mut qobject::DeviceLibraryModel>,
    backend: Arc<dyn Backend>,
}

impl<'a> QtHost<'a> {
    /// `None` for a model made without a backend (it stays empty).
    fn new(model: Pin<&'a mut qobject::DeviceLibraryModel>) -> Option<QtHost<'a>> {
        let backend = model.backend.clone()?;
        Some(QtHost { model, backend })
    }

    fn queue(&self, task: impl FnOnce(&mut QtHost<'_>) + Send + 'static) {
        // The window closed and the model is gone: the work's value is dropped.
        let _ = self.model.qt_thread().queue(move |model| {
            if let Some(mut host) = QtHost::new(model) {
                task(&mut host);
            }
        });
    }

    fn after(
        &self,
        name: &str,
        delay: Duration,
        task: impl FnOnce(&mut QtHost<'_>) + Send + 'static,
    ) -> TimerHandle {
        let handle = self.model.qt_thread();
        // The program clock (Python's `gremlin.clock`): tests swap in a virtual one.
        gremlin_core::clock::program().call_after(
            name,
            delay,
            Box::new(move || {
                let _ = handle.queue(move |model| {
                    if let Some(mut host) = QtHost::new(model) {
                        task(&mut host);
                    }
                });
            }),
        )
    }
}

impl Host for QtHost<'_> {
    fn ops(&self) -> &RefCell<Ops> {
        &self.model.ops
    }

    fn backend(&self) -> Arc<dyn Backend> {
        Arc::clone(&self.backend)
    }

    fn refresh_later(&self) -> &Cell<bool> {
        &self.model.refresh_later
    }

    fn perform(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Changed => self.model.as_mut().changed(),
                Effect::BusyChanged => self.model.as_mut().busy_changed(),
                Effect::StepsChanged => self.model.as_mut().steps_changed(),
                Effect::PlanningChanged => self.model.as_mut().planning_changed(),
                Effect::Result(value) => {
                    let map = map_value(&value);
                    self.model.as_mut().result(&map);
                }
                Effect::Main(job) => self.queue(move |host| ops::run_main(host, job)),
                Effect::Thread(job) => {
                    let backend = Arc::clone(&self.backend);
                    let handle = self.model.qt_thread();
                    let spare = (job.op.clone(), job.ticket, job.change);
                    let name = format!("Device Library {}", job.op);
                    let token = track(backend.as_ref(), &name);
                    let held = token.clone();
                    let started = gremlin_core::threads::start(
                        &name,
                        move || {
                            let value = job.execute(backend.as_ref());
                            let _ = handle.queue(move |model| {
                                if let Some(mut host) = QtHost::new(model) {
                                    ops::finish(&mut host, &job.op, job.ticket, &value, job.change);
                                }
                            });
                            untrack(backend.as_ref(), token);
                        },
                        None,
                    );
                    if let Err(e) = started {
                        untrack(self.backend.as_ref(), held);
                        let value = json!({"ok": false, "error": e.to_string()});
                        ops::finish(self, &spare.0, spare.1, &value, spare.2);
                    }
                }
                Effect::PlanTimer {
                    op,
                    generation,
                    delay_ms,
                } => {
                    let name = op.clone();
                    let timer = self.after(
                        "Device Library plan",
                        Duration::from_millis(delay_ms),
                        move |host| ops::plan_timeout(host, &name, generation),
                    );
                    let mut timers = self.model.timers.borrow_mut();
                    if let Some(at) = timers.iter().position(|(o, _)| *o == op) {
                        timers[at].1.cancel();
                        timers[at].1 = timer;
                    } else {
                        timers.push((op, timer));
                    }
                }
                Effect::GroupTimer { token } => {
                    // Never cancelled: a stale token is ignored, as Python's single shot did.
                    let _ = self.after(
                        "Device Library group",
                        Duration::from_millis(GROUP_LIMIT_MS),
                        move |host| ops::group_timeout(host, &token),
                    );
                }
                Effect::Measure => {
                    let backend = Arc::clone(&self.backend);
                    let handle = self.model.qt_thread();
                    let token = track(backend.as_ref(), "Device Library size");
                    let held = token.clone();
                    let started = gremlin_core::threads::start(
                        "Device Library size",
                        move || {
                            let value = ops::measure(backend.as_ref());
                            let _ = handle.queue(move |model| {
                                if let Some(mut host) = QtHost::new(model) {
                                    ops::take_size(&mut host, value);
                                }
                            });
                            untrack(backend.as_ref(), token);
                        },
                        None,
                    );
                    if started.is_err() {
                        untrack(self.backend.as_ref(), held);
                        ops::with(self, |ops, _| ops.measure_failed());
                    }
                }
            }
        }
    }
}

/// The background work as Python's `gremlin.threads` lists it (`threads.running()`, and
/// `threads.shutdown()` waits for it), as when Python started the thread.
fn track(backend: &dyn Backend, name: &str) -> Value {
    backend
        .call("track", vec![json!(name)])
        .unwrap_or_else(|f| {
            f.log("Device Library: background work not listed");
            Value::Null
        })
}

fn untrack(backend: &dyn Backend, token: Value) {
    if token.is_null() {
        return;
    }
    if let Err(f) = backend.call("untrack", vec![token]) {
        f.log("Device Library: background work not unlisted");
    }
}

impl qobject::DeviceLibraryModel {
    /// Runs `step` on the state and performs its effects; `default` without a backend.
    fn step<T>(
        self: Pin<&mut Self>,
        default: T,
        step: impl FnOnce(&mut Ops, &dyn Backend) -> T,
    ) -> T {
        let Some(mut host) = QtHost::new(self) else {
            return default;
        };
        ops::with(&mut host, step).unwrap_or(default)
    }

    /// Reads the state (and the backend) without effects; `default` when it is busy.
    fn read<T>(&self, default: T, read: impl FnOnce(&mut Ops, &dyn Backend) -> T) -> T {
        let Some(backend) = self.backend.clone() else {
            return default;
        };
        let Ok(mut state) = self.ops.try_borrow_mut() else {
            return default;
        };
        let out = read(&mut state, backend.as_ref());
        // A read never asks for anything; drop what it might have.
        state.take_effects();
        out
    }

    // | Properties

    fn get_rows(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_of(&st.lib.rows))
    }
    fn get_selected(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.selected.as_str())
        })
    }
    fn get_details(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, be| {
            map_value(&st.lib.details(&mut ops::BackendReads(be)))
        })
    }
    fn get_filters(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, _| {
            map_value(&st.lib.filters_map())
        })
    }
    fn get_search_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.search.as_str())
        })
    }
    fn get_status_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.status_text().as_str())
        })
    }
    fn get_folder_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.folder_text().as_str())
        })
    }
    fn get_busy(&self) -> bool {
        self.ops.try_borrow().is_ok_and(|st| st.busy())
    }
    fn get_selected_keys(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| strings(&st.lib.picked))
    }
    fn get_busy_keys(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| strings(st.busy_keys()))
    }
    fn get_undo_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.steps.undo_text().as_str())
        })
    }
    fn get_redo_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.steps.redo_text().as_str())
        })
    }
    fn get_part_list(&self) -> QList<QVariant> {
        list_value(&win::part_list())
    }
    fn get_planning(&self) -> bool {
        self.ops.try_borrow().is_ok_and(|st| st.planning())
    }
    /// The list's share of the window's divider (S3), kept with the other window layout.
    fn get_split_ratio(&self) -> f64 {
        let share = self
            .backend
            .as_ref()
            .and_then(|be| {
                be.call(
                    "split_ratio",
                    vec![json!("deviceLibrary"), json!(win::SPLIT_DEFAULT)],
                )
                .ok()
            })
            .and_then(|v| v.as_f64())
            .unwrap_or(win::SPLIT_DEFAULT);
        win::clamp_split(share)
    }

    // | The list

    fn refresh(self: Pin<&mut Self>) {
        if let Some(mut host) = QtHost::new(self) {
            gremlin_core::trace_response::timed("list.library", || ops::refresh(&mut host));
        }
    }

    /// `_now` with its phases (see `device_library_ops::now`).
    fn now(
        self: Pin<&mut Self>,
        slot: &str,
        begin: impl FnOnce(&mut Ops, &dyn Backend) -> Result<ops::Now, Failure>,
    ) -> bool {
        match QtHost::new(self) {
            Some(mut host) => ops::now(&mut host, slot, begin),
            None => false,
        }
    }

    fn toggle_open(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            st.lib.toggle_open(&key, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    fn set_all_open(self: Pin<&mut Self>, on: bool) {
        self.step((), |st, be| {
            st.lib.set_all_open(on, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    fn select(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            st.lib.select(&key, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    fn pick(self: Pin<&mut Self>, key: &QString, how: &QString) {
        let (key, how) = (key.to_string(), how.to_string());
        self.step((), |st, be| {
            st.lib.pick(&key, &how, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    fn device_target(&self, key: &QString) -> VariantMap {
        let key = key.to_string();
        self.read(VariantMap::default(), |st, _| {
            map_value(&st.lib.device_target(&key))
        })
    }

    fn removal_plan(&self, key: &QString) -> VariantMap {
        let key = key.to_string();
        self.read(VariantMap::default(), |st, be| {
            map_value(&st.removal_plan(be, &key))
        })
    }

    fn find_device(&self, name: &QString, guid: &QString) -> QString {
        let (name, guid) = (name.to_string(), guid.to_string());
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.find_device(&name, &guid).as_str())
        })
    }

    fn newest_setup(&self, device_key: &QString) -> QString {
        let key = device_key.to_string();
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.newest_setup(&key).as_str())
        })
    }

    fn set_filter(self: Pin<&mut Self>, name: &QString, on: bool) {
        let name = name.to_string();
        self.step((), |st, be| {
            if win::FILTERS.contains(&name.as_str()) {
                st.lib.set_filter(&name, on, &mut ops::BackendReads(be));
                st.out_changed();
            }
        });
    }

    fn set_search(self: Pin<&mut Self>, text: &QString) {
        let text = text.to_string();
        self.step((), |st, be| {
            st.lib.set_search(&text, &mut ops::BackendReads(be));
            st.out_changed();
        });
    }

    // | Names and descriptions (S7, S13): quick writes, done at once

    fn rename(self: Pin<&mut Self>, key: &QString, name: &QString) -> bool {
        let (key, name) = (key.to_string(), name.to_string());
        self.now("rename", |st, be| st.rename(be, &key, &name))
    }

    fn reset_name(self: Pin<&mut Self>, key: &QString) -> bool {
        let key = key.to_string();
        self.now("reset_name", |st, be| st.reset_name(be, &key))
    }

    fn describe(self: Pin<&mut Self>, key: &QString, text: &QString) -> bool {
        let (key, text) = (key.to_string(), text.to_string());
        self.now("describe", |st, be| {
            st.now(be, "describe", "describe", vec![json!(key), json!(text)])
        })
    }

    // | Changes, one at a time

    fn start(
        self: Pin<&mut Self>,
        op: &'static str,
        work: impl FnOnce(&Ops, &dyn Backend) -> Work,
        keys: Vec<String>,
        title: impl FnOnce(&Ops) -> String,
    ) -> i32 {
        self.step(0, |st, be| {
            let work = work(st, be);
            let title = title(st);
            started(
                slot_of(op),
                st.start(be, op, work, true, true, &keys, &title),
            )
        })
    }

    /// S75: a device's settings saved as a configuration, or an autosaved one kept under the
    /// name and description typed.
    fn save_configuration(
        self: Pin<&mut Self>,
        key: &QString,
        profile_path: &QString,
        name: &QString,
        description: &QString,
    ) -> i32 {
        let (key, profile) = (key.to_string(), profile_path.to_string());
        let (name, description) = (name.to_string(), description.to_string());
        let profile = if profile.is_empty() {
            Value::Null
        } else {
            json!(win::to_local_path(&profile).0)
        };
        self.start(
            "save",
            move |st, _| {
                let autosaved = st
                    .lib
                    .setup(&key)
                    .is_some_and(|(_, setup)| win::is_autosave(&setup));
                if autosaved {
                    return call("keep", vec![json!(key), json!(name), json!(description)]);
                }
                let (stick, guid) = st.lib.target(&key);
                call(
                    "save_configuration",
                    vec![
                        json!(stick),
                        json!(guid),
                        profile,
                        json!(name),
                        json!(description),
                    ],
                )
            },
            Vec::new(),
            |_| String::new(),
        )
    }

    fn copy(
        self: Pin<&mut Self>,
        source_key: &QString,
        target_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
        modes: &QList<QVariant>,
        choices: &VariantMap,
    ) -> i32 {
        let (source, target) = (source_key.to_string(), target_key.to_string());
        let (parts, modes, chosen) = (json_list(parts), json_list(modes), paths(profiles));
        let choices = json_map(choices);
        let (s2, t2) = (source.clone(), target.clone());
        self.start(
            "copy",
            move |st, _| {
                let (name, guid) = st.lib.target(&target);
                call(
                    "copy",
                    vec![
                        json!(source),
                        json!(name),
                        json!(guid),
                        parts,
                        chosen,
                        modes,
                        choices,
                    ],
                )
            },
            Vec::new(),
            move |st| format!("Copied {} to {}", st.lib.shown(&s2), st.lib.shown(&t2)),
        )
    }

    fn plan_copy(
        self: Pin<&mut Self>,
        source_key: &QString,
        target_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
        modes: &QList<QVariant>,
        choices: &VariantMap,
    ) -> i32 {
        let (source, target) = (source_key.to_string(), target_key.to_string());
        let (parts, modes, chosen) = (json_list(parts), json_list(modes), paths(profiles));
        let choices = json_map(choices);
        self.step(0, |st, _| {
            let (name, guid) = st.lib.target(&target);
            ticket(st.plan(
                "planCopy",
                "plan_copy",
                vec![
                    json!(source),
                    json!(name),
                    json!(guid),
                    parts,
                    chosen,
                    modes,
                    choices,
                ],
            ))
        })
    }

    fn swap(
        self: Pin<&mut Self>,
        first_key: &QString,
        second_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let (first, second) = (first_key.to_string(), second_key.to_string());
        let (parts, chosen) = (json_list(parts), paths(profiles));
        let (f2, s2) = (first.clone(), second.clone());
        self.start(
            "swap",
            move |st, _| {
                let (a, b) = (st.lib.target(&first), st.lib.target(&second));
                call(
                    "swap",
                    vec![json!([a.0, a.1]), json!([b.0, b.1]), parts, chosen],
                )
            },
            Vec::new(),
            move |st| format!("Swapped {} with {}", st.lib.shown(&f2), st.lib.shown(&s2)),
        )
    }

    fn plan_swap(
        self: Pin<&mut Self>,
        first_key: &QString,
        second_key: &QString,
        parts: &QList<QVariant>,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let (first, second) = (first_key.to_string(), second_key.to_string());
        let (parts, chosen) = (json_list(parts), paths(profiles));
        self.step(0, |st, _| {
            let (a, b) = (st.lib.target(&first), st.lib.target(&second));
            ticket(st.plan(
                "planSwap",
                "plan_swap",
                vec![json!([a.0, a.1]), json!([b.0, b.1]), parts, chosen],
            ))
        })
    }

    fn plan_output(
        self: Pin<&mut Self>,
        key: &QString,
        moves: &VariantMap,
        swap_other: bool,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let key = key.to_string();
        let Some(clean) = moves_json("planOutput", moves) else {
            return 0;
        };
        let chosen = paths(profiles);
        self.step(0, |st, _| {
            let (name, guid) = st.lib.target(&key);
            ticket(st.plan(
                "planOutput",
                "plan_output",
                vec![json!(name), json!(guid), clean, json!(swap_other), chosen],
            ))
        })
    }

    fn change_output(
        self: Pin<&mut Self>,
        key: &QString,
        moves: &VariantMap,
        swap_other: bool,
        profiles: &QList<QVariant>,
    ) -> i32 {
        let key = key.to_string();
        let Some(clean) = moves_json("changeOutput", moves) else {
            return 0;
        };
        let chosen = paths(profiles);
        let k2 = key.clone();
        self.start(
            "output",
            move |st, _| {
                let (name, guid) = st.lib.target(&key);
                call(
                    "change_output",
                    vec![json!(name), json!(guid), clean, json!(swap_other), chosen],
                )
            },
            Vec::new(),
            move |st| format!("Changed the vJoy output of {}", st.lib.shown(&k2)),
        )
    }

    fn undo(self: Pin<&mut Self>) -> i32 {
        self.step(0, |st, be| started("undo", st.undo(be, false)))
    }

    fn redo(self: Pin<&mut Self>) -> i32 {
        self.step(0, |st, be| started("redo", st.undo(be, true)))
    }

    fn export_setup(self: Pin<&mut Self>, key: &QString, url: &QString) -> i32 {
        let key = key.to_string();
        let Some(dest) = export_dest("exportSetup", url) else {
            return 0;
        };
        // Main thread: the owner reads the settings and the modules folder (item 7).
        self.start(
            "export",
            move |_, _| call("export_setup", vec![json!(key), json!(dest)]),
            Vec::new(),
            |_| String::new(),
        )
    }

    /// The local path of a ".gmap" device file (nothing else is read); `None` after telling
    /// QML (op `op`) when it is another kind of file.
    fn gmap_path(self: Pin<&mut Self>, op: &'static str, url: &QString) -> Option<String> {
        let (path, name) = win::to_local_path(&url.to_string());
        if win_suffix(&name) == win::SETUP_SUFFIX {
            return Some(path);
        }
        let error = format!("{name} isn't a device file (.gmap).");
        self.step((), |st, _| {
            st.out_result(op, json!({"ok": false, "error": error}))
        });
        None
    }

    /// S35, S39, S76: a ".gmap" device file becomes a configuration of one of the user's
    /// sticks (`stick_key`), or of a separate device (no key); the texts are the ones typed.
    fn import_configuration(
        mut self: Pin<&mut Self>,
        url: &QString,
        stick_key: &QString,
        name: &QString,
        made_by: &QString,
        description: &QString,
    ) -> i32 {
        let (stick_key, name) = (stick_key.to_string(), name.to_string());
        let (made_by, description) = (made_by.to_string(), description.to_string());
        let Some(path) = self.as_mut().gmap_path("import", url) else {
            return 0;
        };
        self.start(
            "import",
            move |st, _| {
                let (stick, guid) = st.lib.target(&stick_key);
                call(
                    "import_configuration",
                    vec![
                        json!(path),
                        json!(stick),
                        json!(guid),
                        json!(name),
                        json!(made_by),
                        json!(description),
                    ],
                )
            },
            Vec::new(),
            |_| String::new(),
        )
    }

    fn look_at_file(mut self: Pin<&mut Self>, url: &QString) -> i32 {
        let Some(path) = self.as_mut().gmap_path("lookAtFile", url) else {
            return 0;
        };
        self.step(0, |st, _| {
            ticket(st.read("lookAtFile", "look_at_file", vec![json!(path)]))
        })
    }

    fn contents(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        self.step(0, |st, _| {
            ticket(st.read("contents", "contents", vec![json!(key)]))
        })
    }

    fn map_doc(self: Pin<&mut Self>, key: &QString, mode: &QString, show: &QString) -> i32 {
        let args = vec![
            json!(key.to_string()),
            json!(mode.to_string()),
            json!(show.to_string()),
        ];
        self.step(0, |st, _| ticket(st.read("mapDoc", "map_doc", args)))
    }

    fn compare(self: Pin<&mut Self>, left: &QString, right: &QString) -> i32 {
        let args = vec![json!(left.to_string()), json!(right.to_string())];
        self.step(0, |st, _| ticket(st.read("compare", "compare", args)))
    }

    fn delete_item(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        let k2 = key.clone();
        self.start(
            "delete",
            move |_, _| call("delete", vec![json!(k2)]),
            vec![key],
            |_| String::new(),
        )
    }

    // | The row menus' changes (S15, S44-S50)

    fn begin_remove(self: Pin<&mut Self>, keys: &QList<QVariant>) {
        let keys = json_items(keys);
        self.step((), |st, be| {
            if let Err(f) = st.begin_remove(be, &keys) {
                raised("beginRemove", &f);
            }
        });
    }

    fn begin_clear_setup(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.step((), |st, be| {
            if let Err(f) = st.begin_clear_setup(be, &key) {
                raised("beginClearSetup", &f);
            }
        });
    }

    fn end_remove(self: Pin<&mut Self>) {
        self.step((), |st, be| {
            if let Err(f) = st.end_remove(be) {
                raised("endRemove", &f);
            }
        });
    }

    fn remove_device(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        self.step(0, |st, be| {
            let work = st.removing(call("remove_device", vec![json!(key)]), vec![key.clone()]);
            let ticket = st.start(
                be,
                "remove",
                work,
                true,
                true,
                std::slice::from_ref(&key),
                "",
            );
            removal_started("removeDevice", st, be, ticket)
        })
    }

    fn delete_saved_setups(self: Pin<&mut Self>, key: &QString) -> i32 {
        let key = key.to_string();
        let k2 = key.clone();
        self.start(
            "deleteSetups",
            move |_, _| call("delete_saved_setups", vec![json!(k2)]),
            vec![key],
            |_| String::new(),
        )
    }

    fn delete_many(self: Pin<&mut Self>, keys: &QList<QVariant>) -> i32 {
        let clean: Vec<String> = json_items(keys)
            .iter()
            .map(py_str)
            .filter(|k| !k.is_empty())
            .collect();
        self.step(0, |st, be| {
            let work = st.removing(call("delete_many", vec![json!(clean)]), clean.clone());
            let ticket = st.start(be, "deleteMany", work, true, true, &clean, "");
            removal_started("deleteMany", st, be, ticket)
        })
    }

    /// S81: what Make Active would do (and what was edited since the active one was saved).
    fn plan_active(self: Pin<&mut Self>, key: &QString, choices: &VariantMap) -> i32 {
        let args = vec![json!(key.to_string()), json_map(choices)];
        self.step(0, |st, _| {
            ticket(st.plan("planActive", "plan_active", args))
        })
    }

    /// S81, S48: a configuration put on its stick, as Copy does (autosave first, Undo), and
    /// then the active one. `edits` is what to do with what was edited since: "new",
    /// "replace" or "drop".
    fn make_active(
        self: Pin<&mut Self>,
        key: &QString,
        choices: &VariantMap,
        edits: &QString,
    ) -> i32 {
        let key = key.to_string();
        let (choices, edits) = (json_map(choices), edits.to_string());
        let (k2, k3) = (key.clone(), key.clone());
        self.start(
            "makeActive",
            move |_, _| call("make_active", vec![json!(k2), choices, json!(edits)]),
            vec![key],
            move |st| {
                let stick = st
                    .lib
                    .setup(&k3)
                    .and_then(|(dev, _)| {
                        win::get(dev, "name")
                            .filter(|n| truthy(Some(n)))
                            .map(py_str)
                    })
                    .unwrap_or_else(|| "its stick".to_owned());
                format!("Made {} active on {stick}", st.lib.shown(&k3))
            },
        )
    }

    /// S44 Export Current Setup...: a device file (.gmap) of the device's current settings.
    fn export_current(self: Pin<&mut Self>, key: &QString, url: &QString) -> i32 {
        let key = key.to_string();
        let Some(dest) = export_dest("exportCurrent", url) else {
            return 0;
        };
        let k2 = key.clone();
        self.start(
            "exportCurrent",
            move |_, _| call("export_current", vec![json!(k2), json!(dest)]),
            vec![key],
            |_| String::new(),
        )
    }

    fn tidy_preview(&self, months: i32) -> QList<QVariant> {
        self.read(QList::default(), |st, be| {
            list_value(&st.tidy_preview(be, i64::from(months)))
        })
    }

    fn tidy(self: Pin<&mut Self>, keys: &QList<QVariant>) -> i32 {
        let keys: Vec<String> = json_items(keys).iter().map(py_str).collect();
        self.start(
            "tidy",
            move |_, _| call("tidy", vec![json!(keys)]),
            Vec::new(),
            |_| String::new(),
        )
    }

    fn settings(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, be| map_value(&st.settings(be)))
    }

    fn set_settings(self: Pin<&mut Self>, values: &VariantMap) -> i32 {
        let clean = match ops::clean_settings(&json_map(values)) {
            Ok(clean) => clean,
            Err(f) => {
                raised("setSettings", &f);
                return 0;
            }
        };
        // Main thread: the folder is a program setting (Configuration().set).
        self.start(
            "settings",
            move |_, _| Work::Settings(clean),
            Vec::new(),
            |_| String::new(),
        )
    }

    fn connected_sticks(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| {
            list_value(&st.lib.connected_sticks())
        })
    }

    fn copy_targets(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_value(&st.lib.copy_targets()))
    }

    fn configurations_of(&self, device_key: &QString) -> QList<QVariant> {
        let key = device_key.to_string();
        self.read(QList::default(), |st, _| {
            list_value(&st.lib.configurations_of(&key))
        })
    }

    fn own_sticks(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_value(&st.lib.own_sticks()))
    }

    fn profiles_using(self: Pin<&mut Self>, guids: &QList<QVariant>, always_open: bool) -> i32 {
        let guids = json_items(guids);
        self.step(0, |st, be| {
            ticket(st.profiles_using(be, &guids, always_open))
        })
    }

    fn profiles_using_saved(self: Pin<&mut Self>, guids: &QList<QVariant>) -> i32 {
        self.profiles_using(guids, false)
    }

    fn also_move_text(&self, others: &QList<QVariant>) -> QString {
        QString::from(win::also_move_text(&json_items(others)).as_str())
    }

    fn vjoy_numbers(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, be| {
            let ids: Vec<Value> = st.vjoy_numbers(be).into_iter().map(|n| json!(n)).collect();
            list_of(&ids)
        })
    }

    fn set_split_ratio(&self, ratio: f64) {
        let Some(be) = self.backend.as_ref() else {
            return;
        };
        let value = win::clamp_split(ratio);
        if let Err(f) = be.call("save_split", vec![json!("deviceLibrary"), json!(value)]) {
            f.log("Device Library: divider not kept");
        }
    }

    fn file_url(&self, path: &QString) -> QString {
        QString::from(win::file_url(&path.to_string()).as_str())
    }
}

/// A ticket for QML (an int).
fn ticket(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// A change's ticket, or 0 after logging how Python's slot raised.
fn started(slot: &str, value: Result<i64, Failure>) -> i32 {
    match value {
        Ok(t) => ticket(t),
        Err(f) => {
            raised(slot, &f);
            0
        }
    }
}

/// `removeDevice` / `deleteMany`: a refused removal ends its History group.
fn removal_started(slot: &str, st: &mut Ops, be: &dyn Backend, value: Result<i64, Failure>) -> i32 {
    match value {
        Ok(0) => {
            if let Err(f) = st.end_remove(be) {
                raised(slot, &f);
            }
            0
        }
        other => started(slot, other),
    }
}

/// The QML slot that starts change `op`.
fn slot_of(op: &str) -> &str {
    match op {
        "save" => "saveConfiguration",
        "output" => "changeOutput",
        "export" => "exportSetup",
        "import" => "importConfiguration",
        "delete" => "deleteItem",
        "deleteSetups" => "deleteSavedSetups",
        "settings" => "setSettings",
        other => other,
    }
}

/// `Path.suffix` of a name, lower case.
fn win_suffix(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => gremlin_core::pytext::lower(&name[i..]),
        _ => String::new(),
    }
}

/// `_export_dest(url)`; `None` after logging how Python's slot raised.
fn export_dest(slot: &str, url: &QString) -> Option<String> {
    ops::export_dest(&url.to_string())
        .map_err(|f| raised(slot, &f))
        .ok()
}

/// `_moves(moves)` as `[[from, to], ...]` for the backend (Python's `{int: int}`); `None`
/// after logging how Python's slot raised.
fn moves_json(slot: &str, moves: &VariantMap) -> Option<Value> {
    match ops::moves(&json_map(moves)) {
        Ok(pairs) => Some(Value::Array(
            pairs.into_iter().map(|(a, b)| json!([a, b])).collect(),
        )),
        Err(f) => {
            raised(slot, &f);
            None
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: std::sync::Mutex<Vec<cxx_qt::CxxQtThread<qobject::DeviceLibraryModel>>> =
    std::sync::Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::DeviceLibraryModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

/// Runs `job` on every live model's thread; models that are gone are forgotten.
fn for_each_live(job: impl Fn(Pin<&mut qobject::DeviceLibraryModel>) + Clone + Send + 'static) {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(job.clone()).is_ok());
}

/// Every model's Undo steps empty and each says so (History's Clear, any thread: Python's
/// `_library_history_cleared` and each relay's `steps_cleared`).
pub fn history_cleared() {
    ops::history_cleared();
    for_each_live(|mut model| model.as_mut().steps_changed());
}

/// Every model reads the Library again (a device's shown name changed, or a device came or
/// went: Python's `_LibraryRelay.refresh`). Any thread.
pub fn refresh_all() {
    for_each_live(|model| model.refresh());
}
