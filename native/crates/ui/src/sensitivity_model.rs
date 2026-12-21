// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the Sensitivity window's model (05 S155-S160, S126, S127), made by
//! QML (`SensitivityWindowModel {}` in `SensitivityWindow.qml`, `import Gremlin.Backend`).
//! Moved from `gremlin/ui/sensitivity_window.py`; the rules are in
//! [`crate::sensitivity_window`]. Every QML-facing name is kept.
//!
//! What the model does not own is behind one backend object ([`crate::sensitivity_backend`]; the
//! program installs it): reading the axis back from the
//! profile, Save and Remove (the page's `applyEdit` step), the page model's slots (the row,
//! the panes), the precision button's objects, the live input feed, the two timers and the
//! Advanced curves' data. The program's side calls back into this object through its invokables
//! (`onPaneChanged`, `onCurveEdited`, `flushLive`, `pollPrecision`, `heardAxis`,
//! `heardButton`, `heardKey`, `refresh`), at once on the Qt thread.
//!
//! Every slot runs its rule, takes what the rule recorded in order (trace lines, signals,
//! editor changes: [`crate::sensitivity_window::Ev`]) out of the state, and only then plays
//! it: no borrow of the state is held across a Python call or a signal, so a listener (QML,
//! the page, an editor) may call back into the model while it plays. The one exception is the
//! precision button's test, which the rules call while it reads the button; the backend call
//! behind it reads the input state only and cannot reach the model. A rule that Python
//! raised in (a Cubic Bezier Spline segment with the same x twice, `int(nan)`) is logged as
//! `<name> raised: <class>: <text>` (RUST-H8-SLOT-RAISE) and gives no value.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// the hand-written FFI call is one C++ helper (an address as a `QObject*`).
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
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;

        include!("gremlin_ui_sensitivity.h");
        /// The `QObject*` at `address` (0: none).
        #[cxx_name = "gremlin_ui_sensitivity_object"]
        fn sensitivity_object(address: usize) -> *mut QObject;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, title, READ = get_title, NOTIFY = changed)]
        #[qproperty(QString, input_key, READ = get_input_key, NOTIFY = changed)]
        #[qproperty(bool, running, READ = get_running, NOTIFY = running_changed)]
        #[qproperty(QString, shape, READ = get_shape, WRITE = set_shape_to, NOTIFY = changed)]
        #[qproperty(QString, gentle, READ = get_gentle, WRITE = set_gentle_to, NOTIFY = changed)]
        #[qproperty(QString, gentle_end, READ = get_gentle_end, WRITE = set_gentle_end_to, NOTIFY = changed)]
        #[qproperty(i32, normal_curvature, READ = get_normal_curvature, WRITE = set_normal_curvature_to, NOTIFY = changed)]
        #[qproperty(i32, normal_output, READ = get_normal_output, WRITE = set_normal_output_to, NOTIFY = changed)]
        #[qproperty(bool, precision_on, READ = get_precision_on, WRITE = set_precision_on_to, NOTIFY = changed)]
        #[qproperty(i32, precision_curvature, READ = get_precision_curvature, WRITE = set_precision_curvature_to, NOTIFY = changed)]
        #[qproperty(i32, precision_output, READ = get_precision_output, WRITE = set_precision_output_to, NOTIFY = changed)]
        #[qproperty(QString, works, READ = get_works, WRITE = set_works_to, NOTIFY = changed)]
        #[qproperty(QString, button_text, READ = get_button_text, NOTIFY = changed)]
        #[qproperty(bool, has_sensitivity, READ = get_has_sensitivity, NOTIFY = changed)]
        #[qproperty(bool, dirty, READ = get_dirty, NOTIFY = changed)]
        #[qproperty(bool, unsaved, READ = get_unsaved, NOTIFY = changed)]
        #[qproperty(QList_QVariant, axes, READ = get_axes, NOTIFY = changed)]
        #[qproperty(QString, precision_tip, READ = get_precision_tip, NOTIFY = changed)]
        #[qproperty(QVariant, graph_normal, READ = get_graph_normal, NOTIFY = changed)]
        #[qproperty(QVariant, graph_precision, READ = get_graph_precision, NOTIFY = changed)]
        #[qproperty(QVariant, stick_table, READ = get_stick_table, NOTIFY = changed)]
        #[qproperty(QString, normal_pick, READ = get_normal_pick, NOTIFY = changed)]
        #[qproperty(QString, precision_pick, READ = get_precision_pick, NOTIFY = changed)]
        #[qproperty(QList_QVariant, left_out, READ = get_left_out, NOTIFY = changed)]
        #[qproperty(f64, live_value, READ = get_live_value, NOTIFY = live_changed)]
        #[qproperty(QString, precision_live, READ = get_precision_live, NOTIFY = live_changed)]
        #[qproperty(bool, previewing, READ = get_previewing, NOTIFY = live_changed)]
        #[qproperty(QVariant, output_now, READ = get_output_now, NOTIFY = live_changed)]
        #[qproperty(QVariant, output_tip, READ = get_output_tip, NOTIFY = live_changed)]
        #[qproperty(QString, normal_kind, READ = get_normal_kind, NOTIFY = changed)]
        #[qproperty(QString, precision_kind, READ = get_precision_kind, NOTIFY = changed)]
        #[qproperty(*mut QObject, normal_curve_editor, READ = get_normal_curve_editor, NOTIFY = changed)]
        #[qproperty(*mut QObject, precision_curve_editor, READ = get_precision_curve_editor, NOTIFY = changed)]
        #[qproperty(bool, can_save, READ = get_can_save, NOTIFY = changed)]
        #[qproperty(QString, save_problem, READ = get_save_problem, NOTIFY = changed)]
        #[qproperty(bool, capturing, READ = get_capturing, NOTIFY = capture_changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = history_changed)]
        #[qproperty(bool, can_redo, READ = get_can_redo, NOTIFY = history_changed)]
        #[qproperty(*mut QObject, layout, READ = get_layout, WRITE = set_layout_to, NOTIFY = layout_changed)]
        type SensitivityWindowModel = super::SensitivityWindowModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut SensitivityWindowModel>);
        #[qsignal]
        fn running_changed(self: Pin<&mut SensitivityWindowModel>);
        #[qsignal]
        fn live_changed(self: Pin<&mut SensitivityWindowModel>);
        #[qsignal]
        fn layout_changed(self: Pin<&mut SensitivityWindowModel>);
        #[qsignal]
        fn capture_changed(self: Pin<&mut SensitivityWindowModel>);
        /// Press... ended: true when a button or key was taken, false cancelled.
        #[qsignal]
        fn capture_done(self: Pin<&mut SensitivityWindowModel>, taken: bool);
        /// After a Save or Remove (true) or a refused one (false).
        #[qsignal]
        fn saved(self: Pin<&mut SensitivityWindowModel>, done: bool);
        #[qsignal]
        fn history_changed(self: Pin<&mut SensitivityWindowModel>);

        fn get_title(self: &SensitivityWindowModel) -> QString;
        fn get_input_key(self: &SensitivityWindowModel) -> QString;
        fn get_running(self: &SensitivityWindowModel) -> bool;
        fn get_shape(self: &SensitivityWindowModel) -> QString;
        fn get_gentle(self: &SensitivityWindowModel) -> QString;
        fn get_gentle_end(self: &SensitivityWindowModel) -> QString;
        fn get_normal_curvature(self: &SensitivityWindowModel) -> i32;
        fn get_normal_output(self: &SensitivityWindowModel) -> i32;
        fn get_precision_on(self: &SensitivityWindowModel) -> bool;
        fn get_precision_curvature(self: &SensitivityWindowModel) -> i32;
        fn get_precision_output(self: &SensitivityWindowModel) -> i32;
        fn get_works(self: &SensitivityWindowModel) -> QString;
        fn get_button_text(self: &SensitivityWindowModel) -> QString;
        fn get_has_sensitivity(self: &SensitivityWindowModel) -> bool;
        fn get_dirty(self: &SensitivityWindowModel) -> bool;
        fn get_unsaved(self: &SensitivityWindowModel) -> bool;
        fn get_axes(self: &SensitivityWindowModel) -> QList_QVariant;
        fn get_precision_tip(self: &SensitivityWindowModel) -> QString;
        fn get_graph_normal(self: &SensitivityWindowModel) -> QVariant;
        fn get_graph_precision(self: &SensitivityWindowModel) -> QVariant;
        fn get_stick_table(self: &SensitivityWindowModel) -> QVariant;
        fn get_normal_pick(self: &SensitivityWindowModel) -> QString;
        fn get_precision_pick(self: &SensitivityWindowModel) -> QString;
        fn get_left_out(self: &SensitivityWindowModel) -> QList_QVariant;
        fn get_live_value(self: &SensitivityWindowModel) -> f64;
        fn get_precision_live(self: &SensitivityWindowModel) -> QString;
        fn get_previewing(self: &SensitivityWindowModel) -> bool;
        fn get_output_now(self: &SensitivityWindowModel) -> QVariant;
        fn get_output_tip(self: &SensitivityWindowModel) -> QVariant;
        fn get_normal_kind(self: &SensitivityWindowModel) -> QString;
        fn get_precision_kind(self: &SensitivityWindowModel) -> QString;
        fn get_normal_curve_editor(self: &SensitivityWindowModel) -> *mut QObject;
        fn get_precision_curve_editor(self: &SensitivityWindowModel) -> *mut QObject;
        fn get_can_save(self: &SensitivityWindowModel) -> bool;
        fn get_save_problem(self: &SensitivityWindowModel) -> QString;
        fn get_capturing(self: &SensitivityWindowModel) -> bool;
        fn get_can_undo(self: &SensitivityWindowModel) -> bool;
        fn get_can_redo(self: &SensitivityWindowModel) -> bool;
        fn get_layout(self: &SensitivityWindowModel) -> *mut QObject;

        fn set_shape_to(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        fn set_gentle_to(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        fn set_gentle_end_to(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        fn set_normal_curvature_to(self: Pin<&mut SensitivityWindowModel>, value: i32);
        fn set_normal_output_to(self: Pin<&mut SensitivityWindowModel>, value: i32);
        fn set_precision_on_to(self: Pin<&mut SensitivityWindowModel>, value: bool);
        fn set_precision_curvature_to(self: Pin<&mut SensitivityWindowModel>, value: i32);
        fn set_precision_output_to(self: Pin<&mut SensitivityWindowModel>, value: i32);
        fn set_works_to(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        unsafe fn set_layout_to(self: Pin<&mut SensitivityWindowModel>, value: *mut QObject);

        /// The QML's Cancel button calls this before it closes the window.
        #[qinvokable]
        fn trace_cancel(self: Pin<&mut SensitivityWindowModel>);
        /// The QML calls this when the Normal / Precision tab being edited changes.
        #[qinvokable]
        fn trace_tab(self: Pin<&mut SensitivityWindowModel>, curve: &QString);
        /// Reads the axis; the window's Undo/Redo starts empty.
        #[qinvokable]
        fn open(self: Pin<&mut SensitivityWindowModel>, input_key: &QString);
        /// Opened for the whole device (the input module card's Sensitivity…): the axis list
        /// is filled and `input_key` is shown ("" for the first axis).
        #[qinvokable]
        fn open_device(self: Pin<&mut SensitivityWindowModel>, input_key: &QString);
        /// An axis clicked in the axis list: the shown axis's edits are kept, the axis is
        /// shown with its own kept edits, if any.
        #[qinvokable]
        fn select_axis(self: Pin<&mut SensitivityWindowModel>, input_key: &QString);

        #[qinvokable]
        fn set_shape(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        #[qinvokable]
        fn set_gentle(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        #[qinvokable]
        fn set_gentle_end(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        #[qinvokable]
        fn set_normal_curvature(self: Pin<&mut SensitivityWindowModel>, value: i32);
        #[qinvokable]
        fn set_normal_output(self: Pin<&mut SensitivityWindowModel>, value: i32);
        #[qinvokable]
        fn set_precision_on(self: Pin<&mut SensitivityWindowModel>, value: bool);
        #[qinvokable]
        fn set_precision_curvature(self: Pin<&mut SensitivityWindowModel>, value: i32);
        #[qinvokable]
        fn set_precision_output(self: Pin<&mut SensitivityWindowModel>, value: i32);
        #[qinvokable]
        fn set_works(self: Pin<&mut SensitivityWindowModel>, value: &QString);
        #[qinvokable]
        fn set_kind(
            self: Pin<&mut SensitivityWindowModel>,
            curve: &QString,
            kind: &QString,
        ) -> bool;
        #[qinvokable]
        fn quick_pick(self: Pin<&mut SensitivityWindowModel>, curve: &QString, name: &QString);
        /// Copy to other axes (D-SENS-FLOW): these axes get the shown axis's settings as
        /// their kept edits; nothing is written until Save.
        #[qinvokable]
        fn copy_to_axes(self: Pin<&mut SensitivityWindowModel>, keys: &QStringList);
        #[qinvokable]
        fn start_capture(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn cancel_capture(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn refresh(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn commit_step(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn undo(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn copy_curve(self: Pin<&mut SensitivityWindowModel>, from: &QString, to: &QString);
        #[qinvokable]
        fn reset_to_linear(self: Pin<&mut SensitivityWindowModel>, curve: &QString);
        #[qinvokable]
        fn reset_basic_to_default(self: Pin<&mut SensitivityWindowModel>, curve: &QString);
        #[qinvokable]
        fn revert_to_saved(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn save(self: Pin<&mut SensitivityWindowModel>) -> bool;
        #[qinvokable]
        fn remove(self: Pin<&mut SensitivityWindowModel>) -> bool;

        // What the program's side and the tests call (they were private slots of the Python model).
        #[qinvokable]
        fn on_pane_changed(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn on_curve_edited(self: Pin<&mut SensitivityWindowModel>, curve: &QString);
        #[qinvokable]
        fn flush_live(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn poll_precision(self: Pin<&mut SensitivityWindowModel>);
        #[qinvokable]
        fn heard_axis(self: Pin<&mut SensitivityWindowModel>, value: f64);
        #[qinvokable]
        fn heard_button(self: Pin<&mut SensitivityWindowModel>, spec: &QString, pressed: bool);
        #[qinvokable]
        fn heard_key(
            self: Pin<&mut SensitivityWindowModel>,
            spec: &QString,
            pressed: bool,
            esc: bool,
        );
        #[qinvokable]
        #[cxx_name = "_undoDepth"]
        fn undo_depth(self: &SensitivityWindowModel) -> i32;
        #[qinvokable]
        #[cxx_name = "_redoDepth"]
        fn redo_depth(self: &SensitivityWindowModel) -> i32;
        #[qinvokable]
        #[cxx_name = "_clearHistory"]
        fn clear_history(self: Pin<&mut SensitivityWindowModel>);
    }

    impl cxx_qt::Initialize for SensitivityWindowModel {}
}

use std::cell::Cell;
use std::collections::BTreeMap;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant};
use gremlin_actions::math::{py_max, py_min};
use serde_json::{json, Value};

use crate::action_editor_models as editors_rs;
use crate::sensitivity_backend as backend_port;
use crate::sensitivity_window::{
    self as win, Advanced, EditorEvent, Ev, Kind, Parked, PyError, Rules, Slot, Works,
};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// The next model's number for the backend.
static NEXT: AtomicU64 = AtomicU64::new(1);

/// One Advanced slot's editor: its `QObject` address and the backend's handle for it.
#[derive(Clone, Copy)]
struct EditorRef {
    address: usize,
    handle: u64,
}

/// Rust state behind `SensitivityWindowModel`.
pub struct SensitivityWindowModelRust {
    rules: Rules,
    handle: u64,
    key: String,
    title: String,
    /// The page model's `QObject` address (0: none).
    layout: usize,
    capturing: bool,
    live_pending: Option<f64>,
    editors: [Option<EditorRef>; 2],
    /// The editors' backend handles, for the rules' kept-curve reads (0: no editor).
    kept_handles: Rc<Cell<[u64; 2]>>,
    /// Opened for the whole device: the axis list is shown and kept current.
    device_wide: bool,
    /// The device's axes (`{key, name, has}`), in the page's order (the list, and Copy to
    /// other axes).
    axes: Vec<Value>,
    /// The other axes' unsaved edits, by key, until Save or Cancel (D-05-KEPT-EDITS, 3a).
    parked: BTreeMap<String, Parked>,
    /// Why the last Save wrote nothing (a kept axis's open editor or missing row), shown as
    /// `saveProblem` until the next edit, axis switch, refresh or successful Save.
    save_refused: String,
}

impl Default for SensitivityWindowModelRust {
    fn default() -> Self {
        Self {
            rules: Rules::new(),
            handle: 0,
            key: String::new(),
            title: "Sensitivity".to_owned(),
            layout: 0,
            capturing: false,
            live_pending: None,
            editors: [None, None],
            kept_handles: Rc::new(Cell::new([0, 0])),
            device_wide: false,
            axes: Vec::new(),
            parked: BTreeMap::new(),
            save_refused: String::new(),
        }
    }
}

fn index(slot: Slot) -> usize {
    match slot {
        Slot::Normal => 0,
        Slot::Precision => 1,
    }
}

fn text(value: &str) -> QString {
    QString::from(value)
}

// ---- the backend --------------------------------------------------------------------------

/// A backend call; a Python raise (or no backend) is logged as `<what> raised: ...` and reads
/// as `None`.
fn be(handle: u64, what: &str, name: &str, args: Vec<Value>) -> Option<Value> {
    let backend = backend_port::backend()?;
    match backend.call(handle, name, args) {
        Ok(v) => Some(v),
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

fn be_bool(handle: u64, what: &str, name: &str, args: Vec<Value>) -> bool {
    be(handle, what, name, args)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn trace_lines(handle: u64, lines: Vec<String>) {
    if !lines.is_empty() {
        be(handle, "trace", "trace", vec![json!(lines)]);
    }
}

/// A float as the backend takes it: NaN and infinities as text.
fn num(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else if value.is_nan() {
        json!("nan")
    } else if value > 0.0 {
        json!("inf")
    } else {
        json!("-inf")
    }
}

fn as_num(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => match t.as_str() {
            "nan" => Some(f64::NAN),
            "inf" | "Infinity" => Some(f64::INFINITY),
            "-inf" | "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        },
        Value::Null => Some(f64::NAN),
        _ => None,
    }
}

fn adv_json(adv: &Advanced) -> Value {
    json!({
        "id": adv.id,
        "deadzone": adv.deadzone.iter().map(|v| num(*v)).collect::<Vec<_>>(),
        "kind": adv.curve_kind,
        "points": adv.points.iter().map(|(x, y)| json!([num(*x), num(*y)])).collect::<Vec<_>>(),
        "symmetric": adv.symmetric,
    })
}

fn adv_of(value: &Value, id: u64) -> Option<Advanced> {
    let dz = value.get("deadzone")?.as_array()?;
    let mut deadzone = [0.0; 4];
    for (slot, item) in deadzone.iter_mut().zip(dz) {
        *slot = as_num(item)?;
    }
    let mut points = Vec::new();
    for p in value.get("points")?.as_array()? {
        points.push((as_num(p.get(0)?)?, as_num(p.get(1)?)?));
    }
    Advanced::with_symmetric(
        id,
        deadzone,
        value.get("kind")?.as_str()?,
        points,
        value
            .get("symmetric")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )
}

fn str_of(value: &Value, name: &str) -> String {
    value
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn int_of(value: &Value, name: &str) -> i64 {
    value.get(name).and_then(Value::as_i64).unwrap_or(0)
}

// ---- Qt values ----------------------------------------------------------------------------

fn variant_of(value: &Value) -> QVariant {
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
        Value::String(t) => QVariant::from(&QString::from(t.as_str())),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, item) in map {
                out.insert(QString::from(key.as_str()), variant_of(item));
            }
            QVariant::from(&out)
        }
    }
}

fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn strings_of(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(&QString::from(item.as_str())));
    }
    list
}

fn floats_of(items: &[f64]) -> QVariant {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(item));
    }
    QVariant::from(&list)
}

fn log_raise(name: &str, e: PyError) {
    log::error!("{name} raised: {}: {}", e.class(), e.message());
}

/// A value of a property getter that Python raised in: no value.
fn no_value(name: &str, e: PyError) -> QVariant {
    log_raise(name, e);
    QVariant::default()
}

fn invoke_editor(address: usize, name: &str, args: Vec<QVariant>) {
    let mut list = QList::<QVariant>::default();
    for arg in args {
        list.append(arg);
    }
    editors_rs::invoke(address, name, &list);
}

/// The slot name Python used for a Qt-facing log line.
fn is_curve(name: &str) -> bool {
    Slot::parse(name).is_some()
}

// ---- the model ----------------------------------------------------------------------------

impl cxx_qt::Initialize for qobject::SensitivityWindowModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let handle = NEXT.fetch_add(1, Ordering::Relaxed);
        let address = &*self as *const qobject::SensitivityWindowModel as usize;
        self.as_mut().rust_mut().handle = handle;
        // `__init__`: Run state, the feed relays.
        let Some(made) = be(
            handle,
            "SensitivityWindowModel",
            "created",
            vec![json!(address)],
        ) else {
            return;
        };
        let running = made
            .get("running")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut state = self.as_mut().rust_mut();
        state.rules.set_running(running);
        let kept = Rc::clone(&state.kept_handles);
        state.rules.set_kept_source(Box::new(move |slot| {
            let wanted = kept.get()[index(slot)];
            if wanted == 0 {
                return None;
            }
            editors_rs::rc_kept_curves(wanted)
                .map(|items| Value::Array(items.into_iter().map(|(n, c)| json!([n, c])).collect()))
        }));
        // The rules call this while the state is borrowed. That is accepted: the backend call
        // only reads the input state (`inputs.button_pressed` and the like) and cannot reach
        // this model, so nothing can re-enter it while the borrow is held.
        state.rules.set_button_test(Box::new(move |ident, works| {
            be_bool(
                handle,
                "_poll_precision",
                "button_test",
                vec![json!(ident), json!(works.name())],
            )
        }));
        // The base snapshot `__init__` takes (kept curves read where the editors are).
        state.rules.clear_history();
        state.rules.events.clear();
    }
}

impl qobject::SensitivityWindowModel {
    fn handle(&self) -> u64 {
        self.rust().handle
    }

    // ---- replay ------------------------------------------------------------------------

    /// Plays what the rules recorded, in order, with no borrow of the state held.
    fn drain(mut self: Pin<&mut Self>) {
        loop {
            let events = {
                let mut state = self.as_mut().rust_mut();
                state.rules.trace.clear();
                state.rules.editors.clear();
                state.rules.signals = win::Signals::default();
                std::mem::take(&mut state.rules.events)
            };
            if events.is_empty() {
                break;
            }
            let handle = self.handle();
            let mut lines: Vec<String> = Vec::new();
            for event in events {
                if let Ev::Trace(line) = event {
                    lines.push(line);
                    continue;
                }
                trace_lines(handle, std::mem::take(&mut lines));
                match event {
                    Ev::Trace(_) => {}
                    Ev::Changed => self.as_mut().emit_changed(),
                    Ev::Live => self.as_mut().emit_live(),
                    Ev::History => self.as_mut().history_changed(),
                    Ev::Running => self.as_mut().running_changed(),
                    Ev::Poll(on) => self.as_mut().poll_timer(on),
                    Ev::Editor(change) => self.as_mut().editor_change(change),
                }
            }
            trace_lines(handle, lines);
        }
    }

    /// `changed.emit()`: the editors' feed (connected first) and then the listeners.
    fn emit_changed(mut self: Pin<&mut Self>) {
        self.as_mut().feed_editors();
        self.as_mut().changed();
    }

    /// `liveChanged.emit()`.
    fn emit_live(mut self: Pin<&mut Self>) {
        self.as_mut().feed_live();
        self.as_mut().live_changed();
    }

    fn emit_all(mut self: Pin<&mut Self>) {
        self.as_mut().emit_changed();
        self.as_mut().running_changed();
        self.as_mut().emit_live();
    }

    /// `_sync_poll`'s timer: started or stopped only when it is not already so.
    fn poll_timer(self: Pin<&mut Self>, on: bool) {
        let handle = self.handle();
        let active = be_bool(
            handle,
            "_sync_poll",
            "timer",
            vec![json!("poll"), json!("active")],
        );
        if on && !active {
            be(
                handle,
                "_sync_poll",
                "timer",
                vec![json!("poll"), json!("start")],
            );
        } else if !on && active {
            be(
                handle,
                "_sync_poll",
                "timer",
                vec![json!("poll"), json!("stop")],
            );
        }
    }

    /// `_feed_editors`: each Advanced editor shows the other curve faint when Precision mode is
    /// on, then the live dot.
    fn feed_editors(mut self: Pin<&mut Self>) {
        for slot in Slot::ALL {
            let Some(editor) = self.rust().editors[index(slot)] else {
                continue;
            };
            let extra = match self.rust().rules.extra_curve(slot) {
                Ok(extra) => extra,
                Err(e) => {
                    // The connected slot stops here; the emitter goes on.
                    log_raise("_feed_editors", e);
                    return;
                }
            };
            let mut list = QList::<QVariant>::default();
            if let Some((points, color)) = extra {
                let rows: Vec<Value> = points.iter().map(|(x, y)| json!([x, y])).collect();
                list.append(variant_of(&json!({"points": rows, "color": color})));
            }
            invoke_editor(
                editor.address,
                "setExtraCurves",
                vec![QVariant::from(&list)],
            );
        }
        self.as_mut().feed_live();
    }

    /// `_feed_live`: the filled dot on the curve in use, hollow on the other.
    fn feed_live(self: Pin<&mut Self>) {
        let in_use = self.rust().rules.in_use();
        let live = self.rust().rules.live_value();
        for slot in Slot::ALL {
            let Some(editor) = self.rust().editors[index(slot)] else {
                continue;
            };
            invoke_editor(
                editor.address,
                "setLiveInUse",
                vec![QVariant::from(&(slot == in_use))],
            );
            invoke_editor(editor.address, "setLive", vec![QVariant::from(&live)]);
        }
    }

    fn editor_change(mut self: Pin<&mut Self>, change: EditorEvent) {
        let handle = self.handle();
        match change {
            EditorEvent::New(slot) => {
                let Some(adv) = self.rust().rules.advanced(slot).cloned() else {
                    return;
                };
                let Some(made) = be(
                    handle,
                    "_set_advanced",
                    "editor_new",
                    vec![json!(slot.name()), adv_json(&adv)],
                ) else {
                    return;
                };
                let editor = EditorRef {
                    address: int_of(&made, "address") as usize,
                    handle: int_of(&made, "handle") as u64,
                };
                let mut state = self.as_mut().rust_mut();
                state.editors[index(slot)] = Some(editor);
                let mut handles = state.kept_handles.get();
                handles[index(slot)] = editor.handle;
                state.kept_handles.set(handles);
            }
            EditorEvent::Drop(slot) => {
                let mut state = self.as_mut().rust_mut();
                state.editors[index(slot)] = None;
                let mut handles = state.kept_handles.get();
                handles[index(slot)] = 0;
                state.kept_handles.set(handles);
                be(
                    handle,
                    "_drop_editor",
                    "editor_drop",
                    vec![json!(slot.name())],
                );
            }
            EditorEvent::RestoreKept(slot, kept) => {
                let Some(editor) = self.rust().editors[index(slot)] else {
                    return;
                };
                let Some(Value::Array(items)) = kept else {
                    return;
                };
                let items: Vec<(String, Value)> = items
                    .into_iter()
                    .filter_map(|pair| {
                        Some((pair.get(0)?.as_str()?.to_owned(), pair.get(1)?.clone()))
                    })
                    .collect();
                if let Err(e) = editors_rs::rc_restore_kept(editor.handle, items) {
                    log::error!("restoreKept raised: {}", e.text);
                }
            }
        }
    }

    // ---- helpers ------------------------------------------------------------------------

    /// What the rules read of the page before a call that checks the axis row.
    fn sync_item(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let key = self.rust().key.clone();
        let present = be_bool(handle, "item", "item_present", vec![json!(key)]);
        self.as_mut().rust_mut().rules.set_item_present(present);
    }

    /// `_problem()` as it is now (the page is asked where Python asked it).
    fn problem(&self) -> &'static str {
        let handle = self.handle();
        let key = self.rust().key.clone();
        self.rust().rules.problem_live(
            &mut || be_bool(handle, "_problem", "item_present", vec![json!(key)]),
            &mut |keys| be_bool(handle, "_pane_holds", "pane_holds", vec![json!(keys)]),
        )
    }

    /// Why Save is off, as the whole sentence ("" when it can run): covers every edited axis
    /// (D-SENS-CLEANUP 2a; `win::save_problem_text`).
    fn problem_text(&self) -> String {
        let state = self.rust();
        win::save_problem_text(&state.axes, &state.key, self.problem(), &state.parked)
    }

    /// `saveProblem`: the live reason, else why the last Save wrote nothing.
    fn shown_problem(&self) -> String {
        win::shown_save_problem(self.problem_text(), &self.rust().save_refused)
    }

    /// The pre-check of Save stopped: nothing was written; the bar says why.
    fn refuse_save(mut self: Pin<&mut Self>, problem: String) {
        log::info!("Sensitivity: not saved: {problem}");
        self.as_mut().rust_mut().save_refused = problem;
        self.as_mut().emit_changed();
        self.saved(false);
    }

    fn end_capture(mut self: Pin<&mut Self>, taken: bool) {
        if !self.rust().capturing {
            return;
        }
        self.as_mut().rust_mut().capturing = false;
        self.as_mut().capture_changed();
        self.as_mut().capture_done(taken);
    }

    fn quiet<R>(self: Pin<&mut Self>, run: impl FnOnce(&mut Rules) -> R) -> R {
        let mut me = self;
        if !me.rust().save_refused.is_empty() {
            me.as_mut().rust_mut().save_refused.clear();
            me.as_mut().changed();
        }
        let out = run(&mut me.as_mut().rust_mut().rules);
        me.drain();
        out
    }

    // ---- open: read the axis back (S157) ------------------------------------------------

    fn read(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        self.as_mut().end_capture(false);
        {
            let mut state = self.as_mut().rust_mut();
            state.save_refused.clear();
            state.key = key.to_owned();
            state.rules.reset_values();
            state.rules.set_pane_held(Vec::new());
            state.rules.set_has_sensitivity(false);
            state.rules.set_left_out(Vec::new());
        }
        self.as_mut().drain();
        // The device's axes: the list (opened for the device) and Copy to other axes.
        let axes = be(handle, "axes", "axes", Vec::new())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        self.as_mut().rust_mut().axes = axes;
        let read = be(handle, "_read", "read", vec![json!(key)]).unwrap_or(Value::Null);
        let found = read.get("parsed").and_then(Value::as_bool) == Some(true)
            && read.get("item").and_then(Value::as_bool) == Some(true);
        if !found {
            self.as_mut().rust_mut().title = "Sensitivity".to_owned();
            self.as_mut().rust_mut().rules.finish_read();
            self.as_mut().sync_item();
            self.as_mut().quiet(|rules| rules.sync_poll());
            self.emit_all();
            return;
        }
        {
            let mut state = self.as_mut().rust_mut();
            state.title = str_of(&read, "title");
            let rules = &mut state.rules;
            rules.set_has_sensitivity(read.get("has").and_then(Value::as_bool) == Some(true));
            for slot in Slot::ALL {
                let Some(curve) = read.get(slot.name()).filter(|v| !v.is_null()) else {
                    continue;
                };
                if str_of(curve, "kind") == "advanced" {
                    let id = rules.new_id();
                    if let Some(adv) = curve.get("adv").and_then(|a| adv_of(a, id)) {
                        rules.read_advanced(slot, adv);
                    }
                } else {
                    let shape = win::parse_shape(&str_of(curve, "shape"));
                    let end = win::parse_gentle_end(&str_of(curve, "gentle_end"));
                    if let (Some(shape), Some(end)) = (shape, end) {
                        rules.read_basic(
                            slot,
                            shape,
                            end,
                            int_of(curve, "curvature"),
                            int_of(curve, "output_range"),
                        );
                    }
                }
            }
            if let Some(button) = read.get("button").filter(|v| !v.is_null()) {
                let made = rules.make_button(&str_of(button, "ident"), &str_of(button, "name"));
                let works = Works::parse(&str_of(&read, "works")).unwrap_or(Works::Held);
                rules.read_precision(made, works);
            }
            rules.finish_read();
            let left_out: Vec<String> = read
                .get("left_out")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            rules.set_left_out(left_out);
        }
        self.as_mut().drain();
        be(handle, "_connect_feed", "connect_feed", Vec::new());
        let live = be(handle, "_cached_live", "cached_live", Vec::new())
            .and_then(|v| as_num(&v))
            .unwrap_or(f64::NAN);
        {
            let mut state = self.as_mut().rust_mut();
            state.live_pending = None;
            state.rules.set_live(live);
        }
        self.as_mut().do_refresh();
        self.emit_all();
    }

    /// `refresh()`: reads the Run state again (Save off while it runs).
    fn do_refresh(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let running = be_bool(handle, "refresh", "running", Vec::new());
        let changed = running != self.rust().rules.running();
        let mut seeded = None;
        if changed && self.rust().live_pending.is_none() {
            let key = self.rust().key.clone();
            if be_bool(handle, "refresh", "item_present", vec![json!(key)]) {
                seeded = be(handle, "refresh", "cached_live", Vec::new()).and_then(|v| as_num(&v));
            }
        }
        self.as_mut().sync_item();
        self.quiet(|rules| {
            rules.refresh(running, seeded);
        });
    }

    fn after(mut self: Pin<&mut Self>, done: bool) {
        if done {
            // Read back what was written (ids, ticks, names).
            let key = self.rust().key.clone();
            self.as_mut().open_key(&key);
        }
        self.saved(done);
    }

    fn open_key(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        self.as_mut().read(key);
        self.as_mut().quiet(|rules| rules.clear_history());
        let title = self.rust().title.clone();
        be(handle, "open", "trace_opened", vec![json!(title)]);
    }

    /// The shown axis's unsaved edits kept under its key (nothing kept without edits).
    fn park_shown(mut self: Pin<&mut Self>) {
        let key = self.rust().key.clone();
        if key.is_empty() {
            return;
        }
        if let Some(parked) = self.as_mut().quiet(Rules::park) {
            self.as_mut().rust_mut().parked.insert(key, parked);
        }
    }

    /// Shows `key`: read from the profile, then its kept edits (and their Undo) on top.
    fn show_axis(mut self: Pin<&mut Self>, key: &str) {
        let handle = self.handle();
        let parked = self.as_mut().rust_mut().parked.remove(key);
        self.as_mut().read(key);
        match parked {
            Some(parked) => self.as_mut().quiet(|rules| rules.unpark(parked)),
            None => self.as_mut().quiet(|rules| rules.clear_history()),
        }
        let title = self.rust().title.clone();
        be(handle, "open", "trace_opened", vec![json!(title)]);
    }

    /// The kept axes' keys in write order: the list's order, then any kept key the list no
    /// longer holds (it still gets written).
    fn kept_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .axis_keys()
            .into_iter()
            .filter(|key| self.rust().parked.contains_key(key))
            .collect();
        let extra: Vec<String> = self
            .rust()
            .parked
            .keys()
            .filter(|key| !keys.contains(*key))
            .cloned()
            .collect();
        keys.extend(extra);
        keys
    }

    /// The device's axis keys in the list's order.
    fn axis_keys(&self) -> Vec<String> {
        self.rust()
            .axes
            .iter()
            .map(|row| str_of(row, "key"))
            .collect()
    }

    fn pane_block(mut self: Pin<&mut Self>, keys: &[String]) -> bool {
        let handle = self.handle();
        let Some(answer) = be(handle, "_pane_blocks", "pane_block", vec![json!(keys)]) else {
            return false;
        };
        if answer.get("blocked").and_then(Value::as_bool) != Some(true) {
            return false;
        }
        let held: Vec<String> = answer
            .get("held")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        self.as_mut().rust_mut().rules.set_pane_held(held);
        self.emit_changed();
        true
    }

    fn take_button(mut self: Pin<&mut Self>, spec: Value) {
        let handle = self.handle();
        let Some(made) = be(handle, "_take", "make_button", vec![spec]) else {
            return;
        };
        let button = self
            .as_mut()
            .rust_mut()
            .rules
            .make_button(&str_of(&made, "ident"), &str_of(&made, "name"));
        self.as_mut().sync_item();
        self.as_mut().quiet(|rules| rules.take_button(button));
        self.end_capture(true);
    }
}

// ---- properties ---------------------------------------------------------------------------

impl qobject::SensitivityWindowModel {
    fn get_title(&self) -> QString {
        text(&self.rust().title)
    }

    fn get_input_key(&self) -> QString {
        text(&self.rust().key)
    }

    fn get_running(&self) -> bool {
        self.rust().rules.running()
    }

    fn get_shape(&self) -> QString {
        text(self.rust().rules.shape())
    }

    fn get_gentle(&self) -> QString {
        text(self.rust().rules.gentle())
    }

    fn get_gentle_end(&self) -> QString {
        text(self.rust().rules.gentle_end())
    }

    fn get_normal_curvature(&self) -> i32 {
        self.rust().rules.normal_curvature() as i32
    }

    fn get_normal_output(&self) -> i32 {
        self.rust().rules.normal_output() as i32
    }

    fn get_precision_on(&self) -> bool {
        self.rust().rules.precision_on()
    }

    fn get_precision_curvature(&self) -> i32 {
        self.rust().rules.precision_curvature() as i32
    }

    fn get_precision_output(&self) -> i32 {
        self.rust().rules.precision_output() as i32
    }

    fn get_works(&self) -> QString {
        text(self.rust().rules.works())
    }

    /// The button's name as it reads now (`_Button.name()`).
    fn button_name(&self) -> String {
        match self.rust().rules.button() {
            Some(button) => be(
                self.handle(),
                "buttonText",
                "button_name",
                vec![json!(button.ident)],
            )
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default(),
            None => String::new(),
        }
    }

    fn get_button_text(&self) -> QString {
        text(&self.button_name())
    }

    fn get_has_sensitivity(&self) -> bool {
        self.rust().rules.has_sensitivity()
    }

    fn get_dirty(&self) -> bool {
        self.rust().rules.dirty()
    }

    /// The shown axis or another axis of the device has edits that aren't saved.
    fn get_unsaved(&self) -> bool {
        self.rust().rules.dirty() || !self.rust().parked.is_empty()
    }

    /// The axis list, each row with `edited` (D-NF2-UNSAVED-MARK).
    fn get_axes(&self) -> QList<QVariant> {
        let state = self.rust();
        let rows = win::axis_rows(&state.axes, &state.key, state.rules.dirty(), &|key| {
            state.parked.contains_key(key)
        });
        list_of(&rows)
    }

    fn get_precision_tip(&self) -> QString {
        let rules = &self.rust().rules;
        if !rules.precision_on() || rules.button().is_none() {
            return text("");
        }
        let how = if rules.works() == "switched" {
            "toggle"
        } else {
            "hold"
        };
        text(&format!("Precision button: {} ({how})", self.button_name()))
    }

    fn graph(&self, name: &str, slot: Slot) -> QVariant {
        match self.rust().rules.graph(slot) {
            Ok(values) => floats_of(&values),
            Err(e) => no_value(name, e),
        }
    }

    fn get_graph_normal(&self) -> QVariant {
        self.graph("graphNormal", Slot::Normal)
    }

    fn get_graph_precision(&self) -> QVariant {
        self.graph("graphPrecision", Slot::Precision)
    }

    fn get_stick_table(&self) -> QVariant {
        let mut rows = Vec::new();
        for (slot, name) in [
            (Slot::Normal, win::NORMAL_LABEL),
            (Slot::Precision, win::PRECISION_LABEL),
        ] {
            match self.rust().rules.stick_table_values(slot) {
                Ok(values) => {
                    rows.push(json!({"name": name, "curve": slot.name(), "values": values}))
                }
                Err(e) => return no_value("stickTable", e),
            }
        }
        QVariant::from(&list_of(&rows))
    }

    fn get_normal_pick(&self) -> QString {
        text(&self.rust().rules.normal_pick())
    }

    fn get_precision_pick(&self) -> QString {
        text(&self.rust().rules.precision_pick())
    }

    fn get_left_out(&self) -> QList<QVariant> {
        strings_of(self.rust().rules.left_out())
    }

    fn get_live_value(&self) -> f64 {
        self.rust().rules.live_value()
    }

    fn get_precision_live(&self) -> QString {
        text(self.rust().rules.precision_live())
    }

    fn get_previewing(&self) -> bool {
        self.rust().rules.previewing()
    }

    fn get_output_now(&self) -> QVariant {
        match self.rust().rules.output_now() {
            Ok(value) => QVariant::from(&value),
            Err(e) => no_value("outputNow", e),
        }
    }

    fn get_output_tip(&self) -> QVariant {
        match self.rust().rules.output_tip() {
            Ok(tip) => QVariant::from(&text(&tip)),
            Err(e) => no_value("outputTip", e),
        }
    }

    fn get_normal_kind(&self) -> QString {
        text(self.rust().rules.kind(Slot::Normal).name())
    }

    fn get_precision_kind(&self) -> QString {
        text(self.rust().rules.kind(Slot::Precision).name())
    }

    fn curve_editor(&self, slot: Slot) -> *mut qobject::QObject {
        let state = self.rust();
        if state.rules.kind(slot) != Kind::Advanced {
            return qobject::sensitivity_object(0);
        }
        match state.editors[index(slot)] {
            Some(editor) => qobject::sensitivity_object(editor.address),
            None => qobject::sensitivity_object(0),
        }
    }

    fn get_normal_curve_editor(&self) -> *mut qobject::QObject {
        self.curve_editor(Slot::Normal)
    }

    fn get_precision_curve_editor(&self) -> *mut qobject::QObject {
        self.curve_editor(Slot::Precision)
    }

    fn get_can_save(&self) -> bool {
        self.shown_problem().is_empty()
    }

    fn get_save_problem(&self) -> QString {
        text(&self.shown_problem())
    }

    fn get_capturing(&self) -> bool {
        self.rust().capturing
    }

    fn get_can_undo(&self) -> bool {
        self.rust().rules.can_undo()
    }

    fn get_can_redo(&self) -> bool {
        self.rust().rules.can_redo()
    }

    fn get_layout(&self) -> *mut qobject::QObject {
        qobject::sensitivity_object(self.rust().layout)
    }

    /// `_set_layout`: the page model; the backend follows its pane notices.
    unsafe fn set_layout_to(mut self: Pin<&mut Self>, value: *mut qobject::QObject) {
        let address = value as usize;
        if address == self.rust().layout {
            return;
        }
        let handle = self.handle();
        self.as_mut().rust_mut().layout = address;
        be(handle, "_set_layout", "set_layout", vec![json!(address)]);
        self.layout_changed();
    }

    fn set_shape_to(self: Pin<&mut Self>, value: &QString) {
        self.set_shape(value);
    }

    fn set_gentle_to(self: Pin<&mut Self>, value: &QString) {
        self.set_gentle(value);
    }

    fn set_gentle_end_to(self: Pin<&mut Self>, value: &QString) {
        self.set_gentle_end(value);
    }

    fn set_normal_curvature_to(self: Pin<&mut Self>, value: i32) {
        self.set_normal_curvature(value);
    }

    fn set_normal_output_to(self: Pin<&mut Self>, value: i32) {
        self.set_normal_output(value);
    }

    fn set_precision_on_to(self: Pin<&mut Self>, value: bool) {
        self.set_precision_on(value);
    }

    fn set_precision_curvature_to(self: Pin<&mut Self>, value: i32) {
        self.set_precision_curvature(value);
    }

    fn set_precision_output_to(self: Pin<&mut Self>, value: i32) {
        self.set_precision_output(value);
    }

    fn set_works_to(self: Pin<&mut Self>, value: &QString) {
        self.set_works(value);
    }
}

// ---- slots --------------------------------------------------------------------------------

impl qobject::SensitivityWindowModel {
    fn trace_cancel(self: Pin<&mut Self>) {
        trace_lines(self.handle(), vec!["Cancel".to_owned()]);
    }

    fn trace_tab(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        if is_curve(&curve) {
            trace_lines(self.handle(), vec![format!("Editing: {curve}")]);
        }
    }

    fn open(mut self: Pin<&mut Self>, input_key: &QString) {
        {
            let mut state = self.as_mut().rust_mut();
            state.device_wide = false;
            state.parked.clear();
        }
        self.as_mut().open_key(&input_key.to_string());
    }

    fn open_device(mut self: Pin<&mut Self>, input_key: &QString) {
        {
            let mut state = self.as_mut().rust_mut();
            state.device_wide = true;
            state.parked.clear();
        }
        let mut key = input_key.to_string();
        if key.is_empty() {
            let handle = self.handle();
            key = be(handle, "axes", "axes", Vec::new())
                .and_then(|v| v.as_array().and_then(|rows| rows.first().cloned()))
                .map(|row| str_of(&row, "key"))
                .unwrap_or_default();
        }
        self.as_mut().open_key(&key);
    }

    fn select_axis(mut self: Pin<&mut Self>, input_key: &QString) {
        let key = input_key.to_string();
        if key == self.rust().key || !self.rust().device_wide {
            return;
        }
        self.as_mut().park_shown();
        self.as_mut().show_axis(&key);
    }

    fn set_shape(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_shape(&value));
    }

    fn set_gentle(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_gentle(&value));
    }

    fn set_gentle_end(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.quiet(|rules| rules.set_gentle_end(&value));
    }

    fn set_normal_curvature(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_normal_curvature(i64::from(value)));
    }

    fn set_normal_output(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_normal_output(i64::from(value)));
    }

    fn set_precision_on(mut self: Pin<&mut Self>, value: bool) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.set_precision_on(value));
    }

    fn set_precision_curvature(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_precision_curvature(i64::from(value)));
    }

    fn set_precision_output(self: Pin<&mut Self>, value: i32) {
        self.quiet(|rules| rules.set_precision_output(i64::from(value)));
    }

    fn set_works(mut self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.as_mut().sync_item();
        self.quiet(|rules| rules.set_works(&value));
    }

    fn set_kind(self: Pin<&mut Self>, curve: &QString, kind: &QString) -> bool {
        let (curve, kind) = (curve.to_string(), kind.to_string());
        self.quiet(|rules| rules.set_kind(&curve, &kind))
    }

    fn quick_pick(self: Pin<&mut Self>, curve: &QString, name: &QString) {
        let (curve, name) = (curve.to_string(), name.to_string());
        self.quiet(|rules| rules.quick_pick(&curve, &name));
    }

    fn copy_to_axes(mut self: Pin<&mut Self>, keys: &QStringList) {
        // Editing waits while the profile runs (06 S13).
        if self.rust().rules.running() {
            return;
        }
        let keys: &QList<QString> = keys;
        let shown = self.rust().key.clone();
        let known = self.axis_keys();
        let mut done = 0;
        for key in keys.iter().map(ToString::to_string) {
            if key == shown || !known.contains(&key) {
                continue;
            }
            let kept = self.as_mut().rust_mut().parked.remove(&key);
            let copied = self.as_mut().quiet(|rules| rules.copy_to(kept));
            self.as_mut().rust_mut().parked.insert(key, copied);
            done += 1;
        }
        if done > 0 {
            trace_lines(
                self.handle(),
                vec![format!("Copy to other axes: {done} axes")],
            );
            self.emit_changed();
        }
    }

    fn start_capture(mut self: Pin<&mut Self>) {
        if self.rust().capturing {
            return;
        }
        let handle = self.handle();
        be(handle, "_connect_feed", "connect_feed", Vec::new());
        self.as_mut().rust_mut().capturing = true;
        self.capture_changed();
    }

    fn cancel_capture(self: Pin<&mut Self>) {
        self.end_capture(false);
    }

    fn refresh(self: Pin<&mut Self>) {
        self.do_refresh();
    }

    fn commit_step(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.commit_step());
    }

    fn undo(mut self: Pin<&mut Self>) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.undo());
    }

    fn redo(mut self: Pin<&mut Self>) {
        self.as_mut().sync_item();
        self.quiet(|rules| rules.redo());
    }

    fn copy_curve(self: Pin<&mut Self>, from: &QString, to: &QString) {
        let (from, to) = (from.to_string(), to.to_string());
        self.quiet(|rules| rules.copy_curve(&from, &to));
    }

    fn reset_to_linear(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        self.quiet(|rules| rules.reset_to_linear(&curve));
    }

    fn reset_basic_to_default(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        self.quiet(|rules| rules.reset_basic_to_default(&curve));
    }

    fn revert_to_saved(mut self: Pin<&mut Self>) {
        let key = self.rust().key.clone();
        if key.is_empty() {
            return;
        }
        self.as_mut().quiet(|rules| {
            rules.commit_step();
            rules.trace_line("Revert to Saved");
        });
        self.as_mut().read(&key);
        self.quiet(|rules| rules.commit_step());
    }

    /// Writes every axis with unsaved edits, one Undo step each (S156; D-05-KEPT-EDITS, 3a):
    /// the kept axes in the list's order, each shown and written as it was left, then the
    /// shown one. Every edited axis is checked first (`problem_text`): with a problem on any,
    /// nothing is written. An axis whose write then fails stays shown with its edits, and the
    /// axes not reached yet keep theirs.
    fn save(mut self: Pin<&mut Self>) -> bool {
        if self.rust().parked.is_empty() {
            return self.save_shown(true);
        }
        // Every edited axis is checked before any is written: one with a problem, nothing is.
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let problem = self.problem_text();
        if !problem.is_empty() {
            log::info!("Sensitivity: not saved: {problem}");
            self.saved(false);
            return false;
        }
        // The kept axes' axis rows and open action editors too (asked here only, not live).
        let handle = self.handle();
        let mut written = Vec::new();
        if self.rust().rules.dirty() {
            written.push(self.rust().key.clone());
        }
        written.extend(self.kept_keys());
        let problem = win::kept_write_problem(
            &self.rust().axes,
            &written,
            &mut |key| be_bool(handle, "save", "item_present", vec![json!(key)]),
            &mut |key| be_bool(handle, "save", "pane_holds", vec![json!([key])]),
        );
        if !problem.is_empty() {
            self.refuse_save(problem);
            return false;
        }
        let shown = self.rust().key.clone();
        self.as_mut().park_shown();
        let keys = self.kept_keys();
        for key in keys {
            self.as_mut().show_axis(&key);
            if !self.as_mut().save_shown(false) {
                return false;
            }
        }
        self.as_mut().show_axis(&shown);
        self.saved(true);
        true
    }

    /// Writes the shown axis, one Undo step (S156); `reopen`: read it back and tell the window
    /// (`after`).
    fn save_shown(mut self: Pin<&mut Self>, reopen: bool) -> bool {
        let handle = self.handle();
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let problem = self.problem_text();
        if !problem.is_empty() {
            log::info!("Sensitivity: not saved: {problem}");
            self.saved(false);
            return false;
        }
        let mut keys = vec![self.rust().key.clone()];
        keys.retain(|key| be_bool(handle, "save", "item_present", vec![json!(key)]));
        if self.as_mut().pane_block(&keys) {
            self.saved(false);
            return false;
        }
        let state = {
            let rules = &self.rust().rules;
            let button = rules.button().map(|b| b.ident.clone());
            json!({
                "precision_on": rules.precision_on(),
                "button": button,
                "works": rules.works(),
                "shape": rules.shape(),
                "gentle_end": rules.gentle_end(),
                "normal": [rules.normal_curvature(), rules.normal_output()],
                "precision": [rules.precision_curvature(), rules.precision_output()],
                "kind": {
                    "normal": rules.kind(Slot::Normal).name(),
                    "precision": rules.kind(Slot::Precision).name(),
                },
            })
        };
        let done = be_bool(handle, "save", "save_write", vec![json!(keys), state]);
        trace_lines(
            handle,
            vec![format!(
                "Save: {} ({} axes)",
                if done { "written" } else { "failed" },
                keys.len()
            )],
        );
        if reopen || !done {
            self.after(done);
        }
        done
    }

    /// Takes the window's pieces off the axis, keeps the rest (S159).
    fn remove(mut self: Pin<&mut Self>) -> bool {
        let handle = self.handle();
        self.as_mut().do_refresh();
        if self.rust().layout == 0 {
            return false;
        }
        let key = self.rust().key.clone();
        if self.rust().rules.running()
            || !be_bool(handle, "remove", "item_present", vec![json!(key)])
        {
            self.saved(false);
            return false;
        }
        if !self.rust().rules.has_sensitivity() {
            return false;
        }
        if self.as_mut().pane_block(std::slice::from_ref(&key)) {
            self.saved(false);
            return false;
        }
        let done = be_bool(
            handle,
            "remove",
            "remove_write",
            vec![json!(key), Value::Null],
        );
        trace_lines(
            handle,
            vec![format!("Remove: {}", if done { "done" } else { "failed" })],
        );
        self.after(done);
        done
    }

    // ---- what the program's relay and the tests call -------------------------------------------

    /// `_on_pane_changed`: a pane the write waited on closed.
    fn on_pane_changed(mut self: Pin<&mut Self>) {
        let handle = self.handle();
        let held: Vec<String> = self.rust().rules.pane_held().to_vec();
        if held.is_empty() {
            return;
        }
        if be_bool(handle, "_on_pane_changed", "pane_holds", vec![json!(held)]) {
            return;
        }
        self.as_mut().rust_mut().rules.set_pane_held(Vec::new());
        self.emit_changed();
    }

    /// `_on_curve_edited`: an Advanced editor changed its curve.
    fn on_curve_edited(self: Pin<&mut Self>, curve: &QString) {
        let curve = curve.to_string();
        let Some(slot) = Slot::parse(&curve) else {
            return;
        };
        let handle = self.handle();
        let Some(id) = self.rust().rules.advanced(slot).map(|a| a.id) else {
            return;
        };
        let Some(state) = be(
            handle,
            "_on_curve_edited",
            "data_state",
            vec![json!(slot.name())],
        ) else {
            return;
        };
        let Some(data) = adv_of(&state, id) else {
            return;
        };
        self.quiet(|rules| rules.curve_edited(&curve, data));
    }

    /// `_flush_live`: the pending stick value is shown.
    fn flush_live(mut self: Pin<&mut Self>) {
        let Some(value) = self.as_mut().rust_mut().live_pending.take() else {
            return;
        };
        self.quiet(|rules| rules.flush_live(value));
    }

    /// `_poll_precision`.
    fn poll_precision(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.poll_precision());
    }

    /// An axis event for this window's axis (the relay checked the event).
    fn heard_axis(mut self: Pin<&mut Self>, value: f64) {
        let handle = self.handle();
        self.as_mut().rust_mut().live_pending = Some(py_max(-1.0, py_min(1.0, value)));
        if !be_bool(
            handle,
            "_on_event",
            "timer",
            vec![json!("live"), json!("active")],
        ) {
            be(
                handle,
                "_on_event",
                "timer",
                vec![json!("live"), json!("start")],
            );
        }
    }

    /// A joystick button event (not synthetic): Press... takes it, else it may be the
    /// precision button's.
    fn heard_button(mut self: Pin<&mut Self>, spec: &QString, pressed: bool) {
        let Ok(spec) = serde_json::from_str::<Value>(&spec.to_string()) else {
            return;
        };
        if self.rust().capturing && pressed {
            self.take_button(spec);
            return;
        }
        self.as_mut().sync_item();
        let is_button = self
            .rust()
            .rules
            .button()
            .is_some_and(|b| b.ident == str_of(&spec, "ident"));
        self.quiet(|rules| rules.on_button(is_button, pressed));
    }

    /// A claimed key event (not synthetic).
    fn heard_key(mut self: Pin<&mut Self>, spec: &QString, pressed: bool, esc: bool) {
        let Ok(spec) = serde_json::from_str::<Value>(&spec.to_string()) else {
            return;
        };
        if !self.rust().capturing {
            self.as_mut().sync_item();
            let is_button = self
                .rust()
                .rules
                .button()
                .is_some_and(|b| b.ident == str_of(&spec, "ident"));
            self.quiet(|rules| rules.on_button(is_button, pressed));
            return;
        }
        // Esc is the window's cancel key, never the button.
        if !pressed || esc {
            return;
        }
        self.take_button(spec);
    }

    fn undo_depth(&self) -> i32 {
        self.rust().rules.undo_depth() as i32
    }

    fn redo_depth(&self) -> i32 {
        self.rust().rules.redo_depth() as i32
    }

    fn clear_history(self: Pin<&mut Self>) {
        self.quiet(|rules| rules.clear_history());
    }
}
