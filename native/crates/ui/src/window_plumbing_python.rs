// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-16): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! H26 (window plumbing): the Python entry points of the window helpers and the bridge to
//! their Qt and native parts (`src/window_plumbing.cpp`). The rules are
//! [`crate::window_plumbing`]. Objects cross as `QObject*` addresses
//! (`shiboken6.getCppPointer` in, `shiboken6.wrapInstance` out). Main (Qt) thread only, as
//! the Python modules were.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use pyo3::prelude::*;

use crate::window_plumbing::titles;

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_window_plumbing.h");

        /// A new TitleBars owned by `app` (see the header).
        #[cxx_name = "gremlin_ui_title_bars_new"]
        fn title_bars_new(app: u64, program: &QString, native: bool, watch_shown: bool) -> u64;
        #[cxx_name = "gremlin_ui_title_bars_watch"]
        fn title_bars_watch(bars: u64, window: u64);
        #[cxx_name = "gremlin_ui_title_bars_last"]
        fn title_bars_last(bars: u64) -> QString;

        /// Tray memory (01 S87, S199): see the header.
        #[cxx_name = "gremlin_ui_tray_enter"]
        fn tray_enter(
            window: u64,
            engine: u64,
            delay_ms: i32,
            window_type: &QString,
            engine_type: &QString,
        ) -> bool;
        #[cxx_name = "gremlin_ui_tray_leave"]
        fn tray_leave(window: u64) -> bool;
        #[cxx_name = "gremlin_ui_tray_release"]
        fn tray_release(window: u64, engine: u64);
        #[cxx_name = "gremlin_ui_trim_working_set"]
        fn trim_working_set();
        #[cxx_name = "gremlin_ui_release_hidden_graphics"]
        fn release_hidden_graphics(window: u64);
        /// The control API's window calls (13 S18, S25-S29): see the header.
        #[cxx_name = "gremlin_ui_cw_windows"]
        fn cw_windows_qt() -> QString;
        #[cxx_name = "gremlin_ui_cw_is_main"]
        fn cw_is_main_qt(id: i32) -> bool;
        #[cxx_name = "gremlin_ui_cw_title"]
        fn cw_title_qt(id: i32) -> QString;
        #[cxx_name = "gremlin_ui_cw_visible"]
        fn cw_visible_qt(id: i32) -> bool;
        #[cxx_name = "gremlin_ui_cw_close"]
        fn cw_close_qt(id: i32) -> bool;
        #[cxx_name = "gremlin_ui_cw_items"]
        fn cw_items_qt(window: i32) -> QString;
        #[cxx_name = "gremlin_ui_cw_hold"]
        fn cw_hold_qt(id: i32) -> i32;
        #[cxx_name = "gremlin_ui_cw_click"]
        fn cw_click_qt(held: i32) -> bool;
        #[cxx_name = "gremlin_ui_cw_field_text"]
        fn cw_field_text_qt(id: i32) -> QString;
        #[cxx_name = "gremlin_ui_cw_type_keys"]
        fn cw_type_keys_qt(id: i32, text: &QString);
        #[cxx_name = "gremlin_ui_cw_set_text"]
        fn cw_set_text_qt(id: i32, text: &QString);
        #[cxx_name = "gremlin_ui_cw_finish"]
        fn cw_finish_qt(id: i32, in_spin_box: bool);
        #[cxx_name = "gremlin_ui_cw_folder"]
        fn cw_folder_qt(path: &QString) -> QString;
        #[cxx_name = "gremlin_ui_cw_grab"]
        fn cw_grab_qt(window: i32, path: &QString) -> QString;
        /// Installs the application-wide text box filter (01 S134); its address.
        #[cxx_name = "gremlin_ui_leave_text_install"]
        fn leave_text_install(app: u64) -> u64;
        /// Sets a root context property of the engine at `engine`.
        #[cxx_name = "gremlin_ui_set_context_property"]
        fn set_context_property(engine: u64, name: &QString, object: u64);
    }

    extern "Rust" {
        /// [`crate::window_plumbing::titles::format_title`] for the C++ title bars.
        #[cxx_name = "gremlin_ui_wp_format_title"]
        fn format_title_qt(title: &QString, program: &QString) -> QString;
        /// PySide's RuntimeError for a wrapper whose C++ object is gone, to sys.excepthook.
        #[cxx_name = "gremlin_ui_wp_raise_deleted"]
        fn raise_deleted(type_name: &QString);
    }
}

use std::sync::{Arc, Mutex};

use cxx_qt_lib::QString;

use crate::window_plumbing::state::Snapshot;
use crate::window_plumbing::trace::RememberValue;
use crate::window_trace_model::{
    self as model, set_memory_release_host, set_window_trace_host, MemoryReleaseHost,
    WindowTraceHost,
};

// ---- Unused QML memory (01 S199) ----------------------------------------------------------

/// The Python side: (`gc.collect`, `note(text)`), from `rust_install.install_memory_release`.
/// The object, its timer and the release are `window_trace_model` (shared with the Rust program).
struct PyMemoryReleaseHost {
    collect: Py<PyAny>,
    note: Py<PyAny>,
}

impl MemoryReleaseHost for PyMemoryReleaseHost {
    /// What the backend raises is dropped (Python's `_note` suppressed every exception;
    /// `gc.collect` raises none).
    fn collect(&self) {
        crate::python::with_gil(|py| {
            let _ = self.collect.call0(py);
        });
    }

    fn note(&self, text: &str) {
        crate::python::with_gil(|py| {
            let _ = self.note.call1(py, (text,));
        });
    }
}

/// What PySide raised calling a method on a wrapper whose C++ object was deleted.
pub fn deleted_text(type_name: &str) -> String {
    format!("libshiboken: Internal C++ object ({type_name}) already deleted.")
}

/// Python's uncaught RuntimeError in a Qt callback: PySide handed it to `sys.excepthook`
/// (the program logs it as "Unhandled exception"). No traceback: its frames were in the
/// deleted Python module.
fn raise_deleted(type_name: &QString) {
    let text = deleted_text(&String::from(type_name));
    crate::python::with_gil(|py| {
        let error = pyo3::exceptions::PyRuntimeError::new_err(text);
        let value = error.value(py);
        if let Ok(hook) = py.import("sys").and_then(|sys| sys.getattr("excepthook")) {
            let _ = hook.call1((value.get_type(), value, py.None()));
        }
    });
}

/// `set_memory_release_backend(collect, note)`.
#[pyfunction]
fn set_memory_release_backend(collect: Py<PyAny>, note: Py<PyAny>) {
    set_memory_release_host(Arc::new(PyMemoryReleaseHost { collect, note }));
}

/// `release_unused(engine)`: JavaScript collection, Python's, then the component cache trim.
#[pyfunction]
fn memory_release_unused(engine: u64) -> bool {
    model::memory_release_unused(engine)
}

/// The engine's MemoryRelease address, 0 before `memory_release_expose`.
#[pyfunction]
fn memory_release_of(engine: u64) -> u64 {
    model::memory_release_of(engine)
}

/// Sets the context property `memoryRelease` (the engine's, made on first use); its address.
#[pyfunction]
fn memory_release_expose(engine: u64) -> u64 {
    let release = model::memory_release_expose(engine);
    ffi::set_context_property(engine, &QString::from("memoryRelease"), release);
    release
}

fn format_title_qt(title: &QString, program: &QString) -> QString {
    QString::from(&titles::format_title(
        &String::from(title),
        &String::from(program),
    ))
}

// ---- Title bars (01 S57) ------------------------------------------------------------------

/// `format_title(title, program)`: the title bar text for a window titled `title`.
#[pyfunction]
fn window_title(title: &str, program: &str) -> String {
    titles::format_title(title, program)
}

/// The program name and version: "Gremlin-Platforms R2 <version>".
#[pyfunction]
fn program_title(version: &str) -> String {
    titles::program_title(version)
}

/// A new TitleBars owned by the application at `app`; its address.
#[pyfunction]
fn new_title_bars(app: u64, program: &str, native: bool, watch_shown: bool) -> u64 {
    ffi::title_bars_new(app, &QString::from(program), native, watch_shown)
}

/// Watches the QWindow at `window` and writes its bar now.
#[pyfunction]
fn title_bars_watch(bars: u64, window: u64) {
    ffi::title_bars_watch(bars, window);
}

/// The last title bar text written.
#[pyfunction]
fn title_bars_last(bars: u64) -> String {
    String::from(&ffi::title_bars_last(bars))
}

// ---- Memory while hidden to the tray (01 S87, S199) ---------------------------------------

/// Let the pages finish unloading before the clean-up (tray_memory._SETTLE_MS).
pub const TRAY_SETTLE_MS: i32 = 400;

/// `enter_tray(window, engine)`: tells the window, then releases TRAY_SETTLE_MS later.
#[pyfunction]
fn tray_enter_window(window: u64, engine: u64, window_type: &str, engine_type: &str) -> bool {
    ffi::tray_enter(
        window,
        engine,
        TRAY_SETTLE_MS,
        &QString::from(window_type),
        &QString::from(engine_type),
    )
}

/// `leave_tray(window)`.
#[pyfunction]
fn tray_leave_window(window: u64) -> bool {
    ffi::tray_leave(window)
}

/// `release(window, engine)` now.
#[pyfunction]
fn tray_release_now(window: u64, engine: u64) {
    ffi::tray_release(window, engine);
}

/// Lets Windows take back the memory pages nothing is using now.
#[pyfunction]
fn trim_working_set() {
    ffi::trim_working_set();
}

/// A hidden main window lets go of its scene graph and graphics.
#[pyfunction]
fn release_hidden_graphics(window: u64) {
    ffi::release_hidden_graphics(window);
}

// ---- Leaving a text box (01 S134) ---------------------------------------------------------

/// Installs the text box filter on the application at `app`; its address.
#[pyfunction]
fn install_leave_text(app: u64) -> u64 {
    ffi::leave_text_install(app)
}

// ---- Window tracing (01 S175-S178) ---------------------------------------------------------

/// The Python side (`rust_install._WindowTraceBackend`): `window_state`, `trace`, the clock,
/// the system log and Screen Saver Mode's state. The object, the taps and the rules are
/// `window_trace_model` (shared with the Rust program).
struct PyWindowTraceHost {
    backend: Py<PyAny>,
}

impl PyWindowTraceHost {
    /// Calls a backend method; what it raises is dropped (every Python tap swallowed its
    /// exceptions), reading as None.
    fn call<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: impl pyo3::call::PyCallArgs<'py>,
    ) -> Option<Bound<'py, PyAny>> {
        self.backend.bind(py).call_method1(name, args).ok()
    }
}

fn opt_text(v: Option<Bound<'_, PyAny>>) -> Option<String> {
    let v = v?;
    if v.is_none() {
        return None;
    }
    v.str().ok().map(|s| s.to_string())
}

impl WindowTraceHost for PyWindowTraceHost {
    fn note(&self, control: &str, text: &str, ring: bool) {
        crate::python::with_gil(|py| {
            let _ = self.call(py, "note", (control, text, ring));
        });
    }

    fn remember(&self, key: &str, value: Option<bool>) {
        crate::python::with_gil(|py| {
            let values = pyo3::types::PyDict::new(py);
            let _ = values.set_item(key, value);
            let _ = self.call(py, "remember", (values,));
        });
    }

    fn remember_all(&self, values: Vec<(&'static str, RememberValue)>) {
        crate::python::with_gil(|py| {
            let dict = pyo3::types::PyDict::new(py);
            for (key, value) in values {
                let _ = match value {
                    RememberValue::Bool(b) => dict.set_item(key, b),
                    RememberValue::Text(t) => dict.set_item(key, t),
                };
            }
            let _ = self.call(py, "remember_all", (dict,));
        });
    }

    fn set_page(&self, name: &str, what: &str) {
        crate::python::with_gil(|py| {
            let _ = self.call(py, "set_page", (name, what));
        });
    }

    fn recall_page_trayed(&self) -> Option<bool> {
        crate::python::with_gil(|py| {
            self.call(py, "recall_page_trayed", ())
                .and_then(|v| v.extract::<Option<bool>>().ok().flatten())
        })
    }

    fn monotonic(&self) -> f64 {
        crate::python::with_gil(|py| {
            self.call(py, "monotonic", ())
                .and_then(|v| v.extract::<f64>().ok())
                .unwrap_or(0.0)
        })
    }

    fn tray_says(&self) -> Option<bool> {
        crate::python::with_gil(|py| {
            self.call(py, "tray_says", ())
                .and_then(|v| v.extract::<Option<bool>>().ok().flatten())
        })
    }

    fn snapshot(&self) -> Snapshot {
        crate::python::with_gil(|py| {
            let snap = self.call(py, "snapshot", ());
            let get = |k: &str| snap.as_ref().and_then(|d| d.get_item(k).ok());
            Snapshot {
                pages: get("pages")
                    .and_then(|p| p.extract().ok())
                    .unwrap_or_default(),
                displays: opt_text(get("displays")),
                displays_at: opt_text(get("displays_at")),
                power: opt_text(get("power")),
                power_at: opt_text(get("power_at")),
            }
        })
    }

    fn recent_lines(&self) -> Vec<String> {
        crate::python::with_gil(|py| {
            self.call(py, "recent_lines", ())
                .and_then(|v| v.extract().ok())
                .unwrap_or_default()
        })
    }

    fn recent_max(&self) -> i64 {
        crate::python::with_gil(|py| {
            self.call(py, "recent_max", ())
                .and_then(|v| v.extract().ok())
                .unwrap_or(0)
        })
    }

    fn screen_saver_text(&self) -> String {
        crate::python::with_gil(|py| {
            opt_text(self.call(py, "screen_saver_text", ())).unwrap_or_else(|| "unknown".to_owned())
        })
    }

    fn log_warning(&self, text: &str) {
        crate::python::with_gil(|py| {
            let _ = self.call(py, "log_warning", (text,));
        });
    }

    fn trace_window(&self, control: &str, text: &str) {
        crate::python::with_gil(|py| {
            let _ = self.call(py, "trace_window", (control, text));
        });
    }

    fn window_gone_text(&self) -> String {
        // The text of the RuntimeError Python raised reading the destroyed main window.
        crate::python::with_gil(|py| {
            let kind: String = self
                .call(py, "window_type", ())
                .and_then(|v| v.extract().ok())
                .unwrap_or_default();
            deleted_text(&kind)
        })
    }
}

/// `set_window_trace_backend(backend)`.
#[pyfunction]
fn set_window_trace_backend(backend: Py<PyAny>) {
    set_window_trace_host(Arc::new(PyWindowTraceHost { backend }));
}

/// The one WindowTrace's address (made on first use).
#[pyfunction]
fn window_trace_bridge() -> u64 {
    model::window_trace_bridge()
}

/// Connects the main window's taps.
#[pyfunction]
fn window_trace_attach(window: u64, engine: u64) {
    model::window_trace_attach(window, engine);
}

/// The Save Window State block.
#[pyfunction]
fn window_trace_state_text() -> String {
    model::window_trace_state_text()
}

/// Debug > Save Window State.
#[pyfunction]
fn window_trace_save_state() {
    model::window_trace_save_state();
}

/// Tests: set `trayed_at` or `active_line_at` (seconds of the program's clock), or run an
/// active change now.
#[pyfunction]
fn window_trace_poke(what: &str, value: f64) {
    model::window_trace_poke(what, value);
}

/// Tests: forget the attached window's state.
#[pyfunction]
fn window_trace_reset() {
    model::window_trace_reset();
}

// ---- The control API's window calls (13 S18, S25-S29) --------------------------------------

use crate::window_plumbing::windows::{self as cw, Item, Kind};

/// The last item tree read (its ids are the C++ side's until the next read).
static CW_TREE: Mutex<Option<Item>> = Mutex::new(None);

fn item_of(v: &serde_json::Value) -> Item {
    let text = |k: &str| v[k].as_str().map(str::to_owned);
    Item {
        id: v["id"].as_u64().unwrap_or(0) as usize,
        classes: v["classes"].as_u64().unwrap_or(0) as u32,
        object_name: v["objectName"].as_str().unwrap_or("").to_owned(),
        text: text("text"),
        read_only: v["readOnly"].as_bool().unwrap_or(false),
        checkable: v["checkable"].as_bool().unwrap_or(false),
        checked: v["checked"].as_bool().unwrap_or(false),
        enabled: v["enabled"].as_bool().unwrap_or(false),
        placeholder: text("placeholder"),
        children: v["children"]
            .as_array()
            .map(|c| c.iter().map(item_of).collect())
            .unwrap_or_default(),
    }
}

/// Reads window `id`'s shown item tree (and keeps it for the item calls).
fn read_tree(window: i32) -> Option<Item> {
    let text = String::from(&ffi::cw_items_qt(window));
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let tree = v.is_object().then(|| item_of(&v));
    *CW_TREE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = tree.clone();
    tree
}

fn kind_of(name: &str) -> Option<Kind> {
    Some(match name {
        "button" => Kind::Button,
        "check" => Kind::Check,
        "field" => Kind::Field,
        "text" => Kind::Text,
        _ => return None,
    })
}

type CallResult = (i64, String, String);

fn result(r: Result<usize, cw::CallError>) -> CallResult {
    match r {
        Ok(id) => (id as i64, String::new(), String::new()),
        Err(e) => (-1, e.text, e.code.to_owned()),
    }
}

/// The titled QML windows: (id, title, shown).
#[pyfunction]
fn cw_windows() -> Vec<(i64, String, bool)> {
    let text = String::from(&ffi::cw_windows_qt());
    let all: Vec<cw::Win> = serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|w| cw::Win {
            id: w["id"].as_u64().unwrap_or(0) as usize,
            title: w["title"].as_str().unwrap_or("").to_owned(),
            visible: w["visible"].as_bool().unwrap_or(false),
        })
        .collect();
    cw::titled(all)
        .into_iter()
        .map(|w| (w.id as i64, w.title, w.visible))
        .collect()
}

/// `find_window(name)`: (window id, "", "") or (-1, error text, code).
#[pyfunction]
fn cw_find(name: &str, program: &str) -> CallResult {
    let windows: Vec<cw::Win> = cw_windows()
        .into_iter()
        .map(|(id, title, visible)| cw::Win {
            id: id as usize,
            title,
            visible,
        })
        .collect();
    result(cw::find_window(&windows, name, program))
}

/// A window's title, whether it is shown, whether it is the main window.
#[pyfunction]
fn cw_window_info(id: i32) -> (String, bool, bool) {
    (
        String::from(&ffi::cw_title_qt(id)),
        ffi::cw_visible_qt(id),
        ffi::cw_is_main_qt(id),
    )
}

/// window.close: whether the window is still shown after close().
#[pyfunction]
fn cw_close(id: i32) -> bool {
    ffi::cw_close_qt(id)
}

type RowTuple = (String, String, String, bool, Option<bool>, Option<String>);

/// `read_items(window)`: (kind, name, text, enabled, checked, placeholder) rows.
#[pyfunction]
fn cw_read(window: i32) -> Vec<RowTuple> {
    let Some(tree) = read_tree(window) else {
        return Vec::new();
    };
    cw::read_items(&tree)
        .into_iter()
        .map(|r| {
            (
                r.kind.as_str().to_owned(),
                r.name,
                r.text,
                r.enabled,
                r.checked,
                r.placeholder,
            )
        })
        .collect()
}

/// `_pick`: (item id, "", "") or (-1, error text, code).
#[pyfunction]
fn cw_pick(window: i32, name: &str, kinds: Vec<String>, what: &str, title: &str) -> CallResult {
    let kinds: Vec<Kind> = kinds.iter().filter_map(|k| kind_of(k)).collect();
    let Some(tree) = read_tree(window) else {
        return result(cw::pick(&Item::default(), name, &kinds, what, title));
    };
    result(cw::pick(&tree, name, &kinds, what, title))
}

/// About a picked item: (text inside it, objectName, _name, plain placeholder, enabled, in a
/// spin box).
#[pyfunction]
fn cw_item(id: i64) -> (String, String, String, String, bool, bool) {
    let guard = CW_TREE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(tree) = guard.as_ref() else {
        return Default::default();
    };
    for (it, up) in cw::walk(tree) {
        if it.id as i64 == id {
            let in_spin = up
                .last()
                .is_some_and(|p| p.classes & cw::class::SPIN_BOX != 0);
            return (
                cw::text_inside(it),
                it.object_name.clone(),
                cw::name(it, &up),
                cw::plain(it.placeholder.as_deref()),
                it.enabled,
                in_spin,
            );
        }
    }
    Default::default()
}

/// Holds a picked item for a queued click; its handle.
#[pyfunction]
fn cw_hold(id: i32) -> i32 {
    ffi::cw_hold_qt(id)
}

/// A click as the user's on a held item; false when the item is gone.
#[pyfunction]
fn cw_click(held: i32) -> bool {
    ffi::cw_click_qt(held)
}

fn field_text(id: i32) -> Option<String> {
    let text = String::from(&ffi::cw_field_text_qt(id));
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()?
        .get(0)?
        .as_str()
        .map(str::to_owned)
}

/// The field's text as shown (`_plain`).
#[pyfunction]
fn cw_field_text(id: i32) -> String {
    cw::plain(field_text(id).as_deref())
}

/// `_type_into`: types `text` as keys, puts the old text back when the field turned it away
/// (false), else finishes the edit; whether the field kept it.
#[pyfunction]
fn cw_type(id: i32, text: &str, in_spin_box: bool) -> bool {
    let old = field_text(id);
    ffi::cw_type_keys_qt(id, &QString::from(text));
    if !cw::kept(field_text(id).as_deref(), text, in_spin_box) {
        ffi::cw_set_text_qt(id, &QString::from(old.as_deref().unwrap_or("")));
        return false;
    }
    ffi::cw_finish_qt(id, in_spin_box);
    cw::kept(field_text(id).as_deref(), text, in_spin_box)
}

/// The window tools (13 S38-S45) and `window.read` with details: `window_tool_call(name, args JSON,
/// program title)` -> (ok, answer JSON or error text, error code, log line or ""). The rules
/// and the Qt work are shared with the Rust program (`window_plumbing::tools`).
#[pyfunction]
fn window_tool_call(name: &str, args: &str, program: &str) -> (bool, String, String, String) {
    use crate::window_plumbing::tools;
    let args: serde_json::Value =
        serde_json::from_str(args).unwrap_or(serde_json::Value::Object(Default::default()));
    match tools::call(&tools::qt::QtSeam, name, &args, program) {
        Ok(done) => (
            true,
            done.result.to_string(),
            String::new(),
            done.log.unwrap_or_default(),
        ),
        Err(e) => (false, e.text, e.code.to_owned(), String::new()),
    }
}

/// `test.answer_dialog` (13 S48): queues the answer (a path, or None to cancel) for the next
/// file, folder or print dialog the program opens.
#[pyfunction]
#[pyo3(signature = (path=None))]
fn dialog_answer_push(path: Option<String>) {
    gremlin_ui_shim::window_tools_ffi::push_dialog_answer(path);
}

/// The next queued dialog answer for a dialog of `kind` (the print dialog's test-mode hook):
/// a path, or None to cancel (logged when none was queued).
#[pyfunction]
fn dialog_answer_next(kind: &str) -> Option<String> {
    gremlin_ui_shim::window_tools_ffi::next_dialog_answer(kind)
}

/// Test mode: from now on each shown QML file or folder dialog takes the queued answer.
#[pyfunction]
fn dialog_watch_install() {
    gremlin_ui_shim::window_tools_ffi::dialog_watch_install();
}

/// `QFileInfo(path).absoluteDir()`: (exists, absolutePath).
#[pyfunction]
fn cw_folder(path: &str) -> (bool, String) {
    let text = String::from(&ffi::cw_folder_qt(&QString::from(path)));
    let (flag, rest) = text.split_at(1);
    (flag == "1", rest.to_owned())
}

/// grabWindow() and save: "null", "nosave" or "<width>x<height>".
#[pyfunction]
fn cw_grab(window: i32, path: &str) -> String {
    String::from(&ffi::cw_grab_qt(window, &QString::from(path)))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(window_title, m)?)?;
    m.add_function(wrap_pyfunction!(program_title, m)?)?;
    m.add_function(wrap_pyfunction!(new_title_bars, m)?)?;
    m.add_function(wrap_pyfunction!(title_bars_watch, m)?)?;
    m.add_function(wrap_pyfunction!(title_bars_last, m)?)?;
    m.add_function(wrap_pyfunction!(set_memory_release_backend, m)?)?;
    m.add_function(wrap_pyfunction!(memory_release_unused, m)?)?;
    m.add_function(wrap_pyfunction!(memory_release_of, m)?)?;
    m.add_function(wrap_pyfunction!(memory_release_expose, m)?)?;
    m.add_function(wrap_pyfunction!(install_leave_text, m)?)?;
    for f in [
        wrap_pyfunction!(cw_windows, m)?,
        wrap_pyfunction!(cw_find, m)?,
        wrap_pyfunction!(cw_window_info, m)?,
        wrap_pyfunction!(cw_close, m)?,
        wrap_pyfunction!(cw_read, m)?,
        wrap_pyfunction!(cw_pick, m)?,
        wrap_pyfunction!(cw_item, m)?,
        wrap_pyfunction!(cw_hold, m)?,
        wrap_pyfunction!(cw_click, m)?,
        wrap_pyfunction!(cw_field_text, m)?,
        wrap_pyfunction!(cw_type, m)?,
        wrap_pyfunction!(cw_folder, m)?,
        wrap_pyfunction!(cw_grab, m)?,
        wrap_pyfunction!(window_tool_call, m)?,
        wrap_pyfunction!(dialog_answer_push, m)?,
        wrap_pyfunction!(dialog_answer_next, m)?,
        wrap_pyfunction!(dialog_watch_install, m)?,
    ] {
        m.add_function(f)?;
    }
    m.add_function(wrap_pyfunction!(set_window_trace_backend, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_bridge, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_attach, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_state_text, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_save_state, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_poke, m)?)?;
    m.add_function(wrap_pyfunction!(window_trace_reset, m)?)?;
    m.add_function(wrap_pyfunction!(tray_enter_window, m)?)?;
    m.add_function(wrap_pyfunction!(tray_leave_window, m)?)?;
    m.add_function(wrap_pyfunction!(tray_release_now, m)?)?;
    m.add_function(wrap_pyfunction!(trim_working_set, m)?)?;
    m.add_function(wrap_pyfunction!(release_hidden_graphics, m)?)?;
    Ok(())
}
