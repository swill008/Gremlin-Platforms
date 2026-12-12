// SPDX-License-Identifier: GPL-3.0-only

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
        fn tray_enter(window: u64, engine: u64, delay_ms: i32) -> bool;
        #[cxx_name = "gremlin_ui_tray_leave"]
        fn tray_leave(window: u64) -> bool;
        #[cxx_name = "gremlin_ui_tray_release"]
        fn tray_release(window: u64, engine: u64);
        #[cxx_name = "gremlin_ui_trim_working_set"]
        fn trim_working_set();
        #[cxx_name = "gremlin_ui_release_hidden_graphics"]
        fn release_hidden_graphics(window: u64);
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
    }
}

use std::sync::Mutex;

use cxx_qt_lib::QString;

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
fn tray_enter_window(window: u64, engine: u64) -> bool {
    ffi::tray_enter(window, engine, TRAY_SETTLE_MS)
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
    m.add_function(wrap_pyfunction!(tray_enter_window, m)?)?;
    m.add_function(wrap_pyfunction!(tray_leave_window, m)?)?;
    m.add_function(wrap_pyfunction!(tray_release_now, m)?)?;
    m.add_function(wrap_pyfunction!(trim_working_set, m)?)?;
    m.add_function(wrap_pyfunction!(release_hidden_graphics, m)?)?;
    Ok(())
}
