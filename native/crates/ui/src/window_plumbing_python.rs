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

        /// The engine's MemoryRelease, made (a child of it, with its single-shot timer of
        /// `delay_ms`) when it has none; its address.
        #[cxx_name = "gremlin_ui_mr_expose"]
        fn mr_expose(engine: u64, delay_ms: i32) -> u64;
        #[cxx_name = "gremlin_ui_mr_start"]
        fn mr_start(release: &MemoryRelease);
        #[cxx_name = "gremlin_ui_mr_stop"]
        fn mr_stop(release: &MemoryRelease);
        #[cxx_name = "gremlin_ui_mr_pending"]
        fn mr_pending(release: &MemoryRelease) -> bool;
        /// The engine's MemoryRelease address, 0 when none.
        #[cxx_name = "gremlin_ui_mr_of"]
        fn mr_of(engine: u64) -> u64;
        /// `release_unused(engine)`.
        #[cxx_name = "gremlin_ui_mr_release"]
        fn mr_release(engine: u64) -> bool;
        /// The QObject address of a MemoryRelease's parent (its engine), 0 when none.
        #[cxx_name = "gremlin_ui_mr_engine"]
        fn mr_engine(release: &MemoryRelease) -> u64;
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
        /// Window tracing (01 S175-S178): see the header.
        #[cxx_name = "gremlin_ui_wt_bridge"]
        fn wt_bridge() -> u64;
        #[cxx_name = "gremlin_ui_wt_attach"]
        fn wt_attach(window: u64, engine: u64);
        #[cxx_name = "gremlin_ui_wt_read"]
        fn wt_read() -> QString;
        #[cxx_name = "gremlin_ui_wt_ui_state"]
        fn wt_ui_state() -> QString;
        #[cxx_name = "gremlin_ui_wt_timer_start"]
        fn wt_timer_start(which: i32, ms: i32);
        #[cxx_name = "gremlin_ui_wt_timer_active"]
        fn wt_timer_active(which: i32) -> bool;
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

    extern "RustQt" {
        /// The QML context property `memoryRelease` (01 S199): `request()` after a page
        /// unloads or a window closes. One per engine, a child of it, with one single-shot
        /// timer that each request restarts (`gremlin/ui/memory_release.py` MemoryRelease).
        #[qobject]
        type MemoryRelease = super::MemoryReleaseRust;

        /// A page unloaded or a window closed: release DELAY_MS after the last request.
        #[qinvokable]
        fn request(self: &MemoryRelease);
        #[qinvokable]
        fn cancel(self: &MemoryRelease);
        #[qinvokable]
        fn pending(self: &MemoryRelease) -> bool;
        /// The timer ran out.
        #[qinvokable]
        #[cxx_name = "_run"]
        fn run(self: &MemoryRelease);
    }

    extern "RustQt" {
        /// The QML context property `windowTrace` (01 S175-S178): `page()` from
        /// PageLoader.qml, `saveWindowState()` from Debug > Save Window State; the other
        /// slots are the C++ taps' (`gremlin/ui/window_trace.py` WindowTrace).
        #[qobject]
        type WindowTrace = super::WindowTraceRust;

        /// A page Loader's report: loaded, unloaded, failed to load.
        #[qinvokable]
        fn page(self: &WindowTrace, name: &QString, what: &QString);
        #[qinvokable]
        #[cxx_name = "saveWindowState"]
        fn save_window_state(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_attached"]
        fn attached(self: &WindowTrace, screen: &QString, has_screen: bool, state: i32);
        #[qinvokable]
        #[cxx_name = "_rememberAll"]
        fn remember_all_slot(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_visibility"]
        fn visibility(self: &WindowTrace, value: i32);
        #[qinvokable]
        #[cxx_name = "_windowState"]
        fn window_state(self: &WindowTrace, state: i32);
        #[qinvokable]
        #[cxx_name = "_moved"]
        fn moved(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_screenChanged"]
        fn screen_changed(self: &WindowTrace, name: &QString, has: bool);
        #[qinvokable]
        #[cxx_name = "_screenAdded"]
        fn screen_added(self: &WindowTrace, name: &QString, w: i32, h: i32, x: i32, y: i32);
        #[qinvokable]
        #[cxx_name = "_screenRemoved"]
        fn screen_removed(self: &WindowTrace, name: &QString);
        #[qinvokable]
        #[cxx_name = "_primaryChanged"]
        fn primary_changed(self: &WindowTrace, name: &QString, has: bool);
        #[qinvokable]
        #[cxx_name = "_activeChanged"]
        fn active_changed(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_activeLine"]
        fn active_line(self: &WindowTrace);
        #[qinvokable]
        #[cxx_name = "_trayedChanged"]
        fn trayed_changed(self: &WindowTrace);
    }

    extern "Rust" {
        /// [`crate::window_plumbing::titles::format_title`] for the C++ title bars.
        #[cxx_name = "gremlin_ui_wp_format_title"]
        fn format_title_qt(title: &QString, program: &QString) -> QString;
        /// Python's `gc.collect()`, between the JavaScript collection and the cache trim.
        #[cxx_name = "gremlin_ui_mr_py_collect"]
        fn py_collect();
        /// A Window trace step for "Main window" (the backend's `note`).
        #[cxx_name = "gremlin_ui_wp_note"]
        fn wp_note(text: &QString);
        /// PySide's RuntimeError for a wrapper whose C++ object is gone, to sys.excepthook.
        #[cxx_name = "gremlin_ui_wp_raise_deleted"]
        fn raise_deleted(type_name: &QString);
    }
}

use std::sync::Mutex;

use cxx_qt_lib::QString;

use crate::window_plumbing::trace::{self, ActiveGate, ActiveStep, StateInputs, WindowRead};

// ---- Unused QML memory (01 S199) ----------------------------------------------------------

/// After the last unload or close (memory_release.DELAY_MS).
pub const DELAY_MS: i32 = 1500;

/// The Python side: (`gc.collect`, `note(text)`), from `rust_install.install_memory_release`.
static MR_BACKEND: Mutex<Option<(Py<PyAny>, Py<PyAny>)>> = Mutex::new(None);

/// Rust state behind `MemoryRelease` (none: the timer and the engine are Qt's).
#[derive(Default)]
pub struct MemoryReleaseRust;

impl ffi::MemoryRelease {
    fn request(&self) {
        ffi::mr_start(self);
    }

    fn cancel(&self) {
        ffi::mr_stop(self);
    }

    fn pending(&self) -> bool {
        ffi::mr_pending(self)
    }

    fn run(&self) {
        if ffi::mr_release(ffi::mr_engine(self)) {
            mr_call(1, Some("unused QML memory released"));
        }
    }
}

/// Calls the backend's `gc.collect` (0) or `note` (1). Nothing when none is set; what it
/// raises is dropped (Python's `_note` suppressed every exception; `gc.collect` raises none).
fn mr_call(which: usize, text: Option<&str>) {
    // The GIL first, then the lock: the order `set_memory_release_backend` takes them in.
    crate::python::with_gil(|py| {
        let backend = MR_BACKEND
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|(a, b)| (a.clone_ref(py), b.clone_ref(py)));
        let Some((collect, note)) = backend else {
            return;
        };
        let _ = match (which, text) {
            (0, _) => collect.call0(py),
            (_, Some(t)) => note.call1(py, (t,)),
            _ => return,
        };
    });
}

fn py_collect() {
    mr_call(0, None);
}

fn wp_note(text: &QString) {
    mr_call(1, Some(&String::from(text)));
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
    *MR_BACKEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((collect, note));
}

/// `release_unused(engine)`: JavaScript collection, Python's, then the component cache trim.
#[pyfunction]
fn memory_release_unused(engine: u64) -> bool {
    ffi::mr_release(engine)
}

/// The engine's MemoryRelease address, 0 before `memory_release_expose`.
#[pyfunction]
fn memory_release_of(engine: u64) -> u64 {
    ffi::mr_of(engine)
}

/// Sets the context property `memoryRelease` (the engine's, made on first use); its address.
#[pyfunction]
fn memory_release_expose(engine: u64) -> u64 {
    let release = ffi::mr_expose(engine, DELAY_MS);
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
/// the system log and Screen Saver Mode's state.
static WT_BACKEND: Mutex<Option<Py<PyAny>>> = Mutex::new(None);

/// What the one WindowTrace keeps between taps.
struct WtState {
    attached: bool,
    /// The main window's Python type (PySide's "already deleted" text names it).
    window_type: String,
    state: &'static str,
    screen: Option<String>,
    trayed_at: f64,
    gate: ActiveGate,
}

static WT: Mutex<WtState> = Mutex::new(WtState {
    attached: false,
    window_type: String::new(),
    state: "normal",
    screen: None,
    trayed_at: -1e9,
    gate: ActiveGate {
        line_at: -1e9,
        between: 0,
    },
});

fn wt() -> std::sync::MutexGuard<'static, WtState> {
    WT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Rust state behind `WindowTrace` (none: the one trace's state is [`WT`]).
#[derive(Default)]
pub struct WindowTraceRust;

/// Calls a backend method; what it raises is dropped (every Python tap swallowed its
/// exceptions), reading as None.
fn wt_call<'py>(
    py: Python<'py>,
    name: &str,
    args: impl pyo3::call::PyCallArgs<'py>,
) -> Option<Bound<'py, PyAny>> {
    let backend = WT_BACKEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(|b| b.clone_ref(py))?;
    backend.bind(py).call_method1(name, args).ok()
}

fn wt_note(py: Python<'_>, control: &str, text: &str, ring: bool) {
    let _ = wt_call(py, "note", (control, text, ring));
}

fn monotonic(py: Python<'_>) -> f64 {
    wt_call(py, "monotonic", ())
        .and_then(|v| v.extract::<f64>().ok())
        .unwrap_or(0.0)
}

/// The main window now: not attached, destroyed after attaching, or its state.
enum WinNow {
    None,
    Gone,
    Read(WindowRead),
}

impl WinNow {
    fn read(self) -> Option<WindowRead> {
        match self {
            WinNow::Read(w) => Some(w),
            _ => None,
        }
    }
}

fn window_now() -> WinNow {
    let text = String::from(&ffi::wt_read());
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(serde_json::Value::String(g)) if g == "gone" => WinNow::Gone,
        _ => read_window().map_or(WinNow::None, WinNow::Read),
    }
}

/// The text of the RuntimeError Python raised reading the destroyed main window.
fn gone_text() -> String {
    deleted_text(&wt().window_type)
}

/// The main window's state now; None when not attached or gone.
fn read_window() -> Option<WindowRead> {
    let text = String::from(&ffi::wt_read());
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    if !v.is_object() {
        return None;
    }
    let int = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
    Some(WindowRead {
        visible: v["visible"].as_bool().unwrap_or(false),
        visibility: int("visibility"),
        state: int("state"),
        x: int("x"),
        y: int("y"),
        w: int("w"),
        h: int("h"),
        screen: v["screen"].as_array().map(|s| {
            (
                s[0].as_str().unwrap_or("").to_owned(),
                s[1].as_f64().unwrap_or(1.0),
            )
        }),
        active: v["active"].as_bool().unwrap_or(false),
        trayed: v["trayed"].as_bool(),
    })
}

/// `_remember_all`: the window's values with the clock text.
fn remember_all(py: Python<'_>) {
    let Some(win) = read_window() else {
        return;
    };
    let values = pyo3::types::PyDict::new(py);
    for (key, value) in trace::remembered(&win) {
        let _ = match value {
            trace::RememberValue::Bool(b) => values.set_item(key, b),
            trace::RememberValue::Text(t) => values.set_item(key, t),
        };
    }
    let _ = wt_call(py, "remember_all", (values,));
}

fn remember(py: Python<'_>, key: &str, value: Option<bool>) {
    let values = pyo3::types::PyDict::new(py);
    let _ = values.set_item(key, value);
    let _ = wt_call(py, "remember", (values,));
}

fn opt_text(v: Option<Bound<'_, PyAny>>) -> Option<String> {
    let v = v?;
    if v.is_none() {
        return None;
    }
    v.str().ok().map(|s| s.to_string())
}

/// `state_text()`: the Save Window State block.
fn state_text(py: Python<'_>) -> String {
    let now = window_now();
    let gone = matches!(now, WinNow::Gone);
    let win = now.read();
    if win.is_some() {
        remember_all(py);
    }
    let tray_says =
        wt_call(py, "tray_says", ()).and_then(|v| v.extract::<Option<bool>>().ok().flatten());
    let snap = wt_call(py, "snapshot", ());
    let get = |k: &str| snap.as_ref().and_then(|d| d.get_item(k).ok());
    let pages: Vec<(String, String)> = get("pages")
        .and_then(|p| p.extract().ok())
        .unwrap_or_default();
    let (room, tab) = {
        let text = String::from(&ffi::wt_ui_state());
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(serde_json::Value::Array(a)) if a.len() == 2 => (
                a[0].as_str().unwrap_or("?").to_owned(),
                a[1].as_str().unwrap_or("?").to_owned(),
            ),
            _ => ("?".to_owned(), "?".to_owned()),
        }
    };
    let recent: Vec<String> = wt_call(py, "recent_lines", ())
        .and_then(|v| v.extract().ok())
        .unwrap_or_default();
    let recent_max = wt_call(py, "recent_max", ())
        .and_then(|v| v.extract().ok())
        .unwrap_or(0);
    if gone {
        // Python: win.x() raised RuntimeError inside its try; the window, tray, pages,
        // displays and Screen Saver Mode lines were not written.
        let inputs = StateInputs {
            recent,
            recent_max,
            ..StateInputs::default()
        };
        return trace::state_text_unreadable("RuntimeError", &gone_text(), &inputs);
    }
    let inputs = StateInputs {
        tray_says,
        pages,
        room,
        tab,
        displays: opt_text(get("displays")),
        displays_at: opt_text(get("displays_at")).unwrap_or_else(|| "None".to_owned()),
        power: opt_text(get("power")),
        power_at: opt_text(get("power_at")).unwrap_or_else(|| "None".to_owned()),
        screen_saver: opt_text(wt_call(py, "screen_saver_text", ()))
            .unwrap_or_else(|| "unknown".to_owned()),
        recent,
        recent_max,
    };
    trace::state_text(win.as_ref(), &inputs)
}

impl ffi::WindowTrace {
    fn page(&self, name: &QString, what: &QString) {
        let (name, what) = (String::from(name), String::from(what));
        crate::python::with_gil(|py| {
            let _ = wt_call(py, "set_page", (&name, &what));
            let win = match window_now() {
                // Python: win.isVisible() raised; its except dropped the line.
                WinNow::Gone => return,
                now => now.read(),
            };
            let noted = wt_call(py, "recall_page_trayed", ())
                .and_then(|v| v.extract::<Option<bool>>().ok().flatten());
            let since = monotonic(py) - wt().trayed_at;
            let ring = trace::page_is_tray_event(&what, since, win.as_ref(), noted);
            wt_note(py, &name, &format!("{name} {what}"), ring);
        });
    }

    fn save_window_state(&self) {
        save_state();
    }

    fn attached(&self, screen: &QString, has_screen: bool, state: i32) {
        crate::python::with_gil(|py| {
            if let Some(kind) = wt_call(py, "window_type", ()).and_then(|v| v.extract().ok()) {
                wt().window_type = kind;
            }
        });
        let mut st = wt();
        st.attached = true;
        st.screen = has_screen.then(|| String::from(screen));
        st.state = trace::state_name(state);
    }

    fn remember_all_slot(&self) {
        crate::python::with_gil(remember_all);
    }

    fn visibility(&self, value: i32) {
        let text = trace::visibility_text(value)
            .map_or_else(|| format!("visibility {value}"), str::to_owned);
        crate::python::with_gil(|py| {
            wt_note(py, trace::MAIN, &text, true);
            remember_all(py);
        });
    }

    fn window_state(&self, state: i32) {
        let name = trace::state_name(state);
        let before = std::mem::replace(&mut wt().state, name);
        crate::python::with_gil(|py| {
            if name == "normal" && before != "normal" {
                wt_note(py, trace::MAIN, "restored", true);
            }
            remember_all(py);
        });
    }

    fn moved(&self) {
        let Some(win) = read_window() else {
            return;
        };
        crate::python::with_gil(|py| {
            wt_note(py, trace::MAIN, &win.moved_line(), true);
            remember_all(py);
        });
    }

    fn screen_changed(&self, name: &QString, has: bool) {
        let after = has.then(|| String::from(name));
        let before = std::mem::replace(&mut wt().screen, after.clone());
        let text = format!(
            "screen changed: {} \u{2192} {}",
            before.as_deref().unwrap_or("none"),
            after.as_deref().unwrap_or("none")
        );
        crate::python::with_gil(|py| {
            wt_note(py, trace::MAIN, &text, true);
            remember_all(py);
        });
    }

    fn screen_added(&self, name: &QString, w: i32, h: i32, x: i32, y: i32) {
        let text = format!(
            "screen added {}",
            trace::screen_place(&String::from(name), w, h, x, y)
        );
        crate::python::with_gil(|py| wt_note(py, trace::MAIN, &text, true));
    }

    fn screen_removed(&self, name: &QString) {
        let text = format!("screen removed {}", String::from(name));
        crate::python::with_gil(|py| wt_note(py, trace::MAIN, &text, true));
    }

    fn primary_changed(&self, name: &QString, has: bool) {
        let shown = if has {
            String::from(name)
        } else {
            "none".to_owned()
        };
        let text = format!("primary screen now {shown}");
        crate::python::with_gil(|py| wt_note(py, trace::MAIN, &text, true));
    }

    fn active_changed(&self) {
        active_changed_now();
    }

    fn active_line(&self) {
        active_line_now();
    }

    fn trayed_changed(&self) {
        crate::python::with_gil(|py| {
            let now = monotonic(py);
            wt().trayed_at = now;
            let value = read_window().and_then(|w| w.trayed);
            remember(py, "page_trayed", value);
            let text = format!(
                "page trayed: {}",
                if value == Some(true) { "yes" } else { "no" }
            );
            wt_note(py, trace::MAIN, &text, true);
        });
    }
}

/// `_active_changed`: at most one line a second.
fn active_changed_now() {
    crate::python::with_gil(|py| {
        let win = match window_now() {
            // Python: win.isActive() raised first; nothing else ran.
            WinNow::Gone => return,
            now => now.read(),
        };
        if let Some(w) = &win {
            remember(py, "active", Some(w.active));
        }
        let now = monotonic(py);
        let timer = ffi::wt_timer_active(1);
        let step = wt().gate.changed(now, timer);
        match step {
            ActiveStep::LineNow => active_line_now(),
            ActiveStep::StartTimer(ms) => {
                ffi::wt_timer_start(1, i32::try_from(ms).unwrap_or(i32::MAX));
            }
            ActiveStep::Wait => {}
        }
    });
}

/// `_active_line`: the last state, with how many changes came between.
fn active_line_now() {
    let win = match window_now() {
        WinNow::None => return,
        WinNow::Gone => None,
        WinNow::Read(w) => Some(w),
    };
    crate::python::with_gil(|py| {
        let now = monotonic(py);
        // Python reset the count and the time, then raised on the gone window.
        let text = wt().gate.line(now, win.as_ref().is_some_and(|w| w.active));
        if win.is_some() {
            wt_note(py, trace::MAIN, &text, false);
        }
    });
}

/// `save_state()`: the block to system.log at Warning and, while the Window row is on, a
/// WINDOW line. Changes nothing.
fn save_state() {
    crate::python::with_gil(|py| {
        let text = state_text(py);
        let _ = wt_call(py, "log_warning", (&text,));
        let _ = wt_call(py, "trace_window", (trace::MAIN, &text));
    });
}

/// `set_window_trace_backend(backend)`.
#[pyfunction]
fn set_window_trace_backend(backend: Py<PyAny>) {
    *WT_BACKEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(backend);
}

/// The one WindowTrace's address (made on first use).
#[pyfunction]
fn window_trace_bridge() -> u64 {
    ffi::wt_bridge()
}

/// Connects the main window's taps.
#[pyfunction]
fn window_trace_attach(window: u64, engine: u64) {
    ffi::wt_attach(window, engine);
}

/// The Save Window State block.
#[pyfunction]
fn window_trace_state_text() -> String {
    crate::python::with_gil(state_text)
}

/// Debug > Save Window State.
#[pyfunction]
fn window_trace_save_state() {
    save_state();
}

/// Tests: set `trayed_at` or `active_line_at` (seconds of the program's clock), or run an
/// active change now.
#[pyfunction]
fn window_trace_poke(what: &str, value: f64) {
    match what {
        "trayed_at" => wt().trayed_at = value,
        "active_line_at" => wt().gate.line_at = value,
        "active_changed" => active_changed_now(),
        _ => {}
    }
}

/// Tests: forget the attached window's state.
#[pyfunction]
fn window_trace_reset() {
    let mut st = wt();
    st.attached = false;
    st.state = "normal";
    st.screen = None;
    st.trayed_at = -1e9;
    st.gate = ActiveGate::default();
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
