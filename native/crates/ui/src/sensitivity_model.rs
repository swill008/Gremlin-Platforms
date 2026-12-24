// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the Sensitivity window's model (05 S155-S160, S126, S127), made by
//! QML (`SensitivityWindowModel {}` in `SensitivityWindow.qml`, `import Gremlin.Backend`).
//! Moved from the old sensitivity_window code; the rules are in
//! [`crate::sensitivity_window`]. Every QML-facing name is kept.
//!
//! What the model does not own is behind one backend object ([`crate::sensitivity_backend`]; the
//! program installs it): reading the axis back from the
//! profile, Save and Remove (the page's `applyEdit` step), the page model's slots (the row,
//! the panes), the precision button's objects, the live input feed, the two timers and the
//! Advanced curves' data. The program's side calls back into this object through its invokables
//! (`onSettingsHaveEditsChanged`, `onCurveEdited`, `flushLive`, `pollPrecision`, `heardAxis`,
//! `heardButton`, `heardKey`, `refresh`), at once on the Qt thread.
//!
//! Every slot runs its rule, takes what the rule recorded in order (trace lines, signals,
//! editor changes: [`crate::sensitivity_window::Ev`]) out of the state, and only then plays
//! it: no borrow of the state is held across a call into the host or a signal, so a listener (QML,
//! the page, an editor) may call back into the model while it plays. The one exception is the
//! precision button's test, which the rules call while it reads the button; the backend call
//! behind it reads the input state only and cannot reach the model. A rule that raised in the
//! old code (a Cubic Bezier Spline segment with the same x twice, `int(nan)`) is logged as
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

        // What the program's side and the tests call (they were private slots of the old model).
        /// The page's `settingsHaveEditsChanged()`: a Save that waited on a settings dialog's
        /// edits is asked again (13 S58 (4), 05 S156).
        #[qinvokable]
        fn on_settings_have_edits_changed(self: Pin<&mut SensitivityWindowModel>);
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
    self as win, Advanced, EditorEvent, Ev, Kind, MathsError, Parked, Rules, Slot, Works,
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

mod backend_calls;
mod init;
mod properties;
mod qt_values;
mod read_axis;
mod relay;
mod replay;
mod save;
mod slots;

use backend_calls::*;
use qt_values::*;
