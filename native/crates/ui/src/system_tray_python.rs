// SPDX-License-Identifier: GPL-3.0-only
// TEMP (TMP-16): removed at J3 (the switch); the hybrid's Python adapter, whole file

//! The system tray (01 S63, S73, S85, S87, S173-S176, S194; was gremlin/ui/system_tray.py
//! SystemTrayIcon): the SystemTray object, which runs the tray's flow step by step as the
//! Python class did, its Python entry points, and the bridge to the Win32 and Qt parts
//! (`src/system_tray.cpp`). The rules are [`crate::window_plumbing::tray`]. What stays
//! Python (Configuration, the Backend, start-up entry, Screen Saver Mode, the window trace
//! and system log, window placement, tray memory) is reached through the backend object
//! `rust_install._SystemTrayBackend`. Main (Qt) thread only.
//!
//! Errors go where Python's went: an uncaught one in a Qt callback (a visibility change, a
//! queued step, the event filter) to `sys.excepthook`; one in the tray window's procedure
//! to pywin32's "Python WNDPROC handler failed" line and `sys.excepthook`; one in the native
//! filter to a debug line. A main window deleted under the tray raises PySide's RuntimeError
//! text for it.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::window_plumbing::tray::{self as rules, Command, IconEvent, StartAction, SyncStep};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_system_tray.h");

        #[cxx_name = "gremlin_ui_st_new"]
        fn st_new(window: u64, native: bool) -> u64;
        #[cxx_name = "gremlin_ui_st_alive"]
        fn st_alive(tray: u64) -> bool;
        #[cxx_name = "gremlin_ui_st_create"]
        fn st_create(glue: u64, idle_icon: &QString, active_icon: &QString) -> QString;
        #[cxx_name = "gremlin_ui_st_register_display"]
        fn st_register_display(glue: u64) -> u64;
        #[cxx_name = "gremlin_ui_st_last_error"]
        fn st_last_error(glue: u64) -> u32;
        #[cxx_name = "gremlin_ui_st_unregister_display"]
        fn st_unregister_display(glue: u64);
        #[cxx_name = "gremlin_ui_st_add_icon"]
        fn st_add_icon(glue: u64, active: bool) -> QString;
        #[cxx_name = "gremlin_ui_st_set_icon"]
        fn st_set_icon(glue: u64, active: bool);
        #[cxx_name = "gremlin_ui_st_balloon"]
        fn st_balloon(glue: u64, active: bool, title: &QString, text: &QString);
        #[cxx_name = "gremlin_ui_st_delete_icon"]
        fn st_delete_icon(glue: u64);
        #[cxx_name = "gremlin_ui_st_show_menu"]
        fn st_show_menu(glue: u64, items: &QString, x: i32, y: i32);
        #[cxx_name = "gremlin_ui_st_taskbar_created"]
        fn st_taskbar_created(glue: u64) -> u32;
        #[cxx_name = "gremlin_ui_st_quit_request"]
        fn st_quit_request(glue: u64) -> u32;
        #[cxx_name = "gremlin_ui_st_watch_visibility"]
        fn st_watch_visibility(glue: u64);
        #[cxx_name = "gremlin_ui_st_install_filters"]
        fn st_install_filters(glue: u64);
        #[cxx_name = "gremlin_ui_st_visibility"]
        fn st_visibility(glue: u64) -> i32;
        #[cxx_name = "gremlin_ui_st_is_visible"]
        fn st_is_visible(glue: u64) -> i32;
        #[cxx_name = "gremlin_ui_st_set_visibility"]
        fn st_set_visibility(glue: u64, mode: i32) -> bool;
        #[cxx_name = "gremlin_ui_st_hide"]
        fn st_hide(glue: u64) -> bool;
        #[cxx_name = "gremlin_ui_st_raise"]
        fn st_raise(glue: u64) -> bool;
        #[cxx_name = "gremlin_ui_st_request_activate"]
        fn st_request_activate(glue: u64) -> bool;
        #[cxx_name = "gremlin_ui_st_refresh_main_hwnd"]
        fn st_refresh_main_hwnd(glue: u64) -> u64;
        #[cxx_name = "gremlin_ui_st_native_state"]
        fn st_native_state(glue: u64, hwnd: u64) -> i32;
        #[cxx_name = "gremlin_ui_st_invoke_toggle_run"]
        fn st_invoke_toggle_run(glue: u64) -> i32;
        #[cxx_name = "gremlin_ui_st_later"]
        fn st_later(glue: u64, which: i32, arg: &QString);

        #[cxx_name = "gremlin_ui_st_release"]
        fn st_release(tray: u64);
        #[cxx_name = "gremlin_ui_st_dispatch"]
        fn st_dispatch(
            tray: u64,
            message: u32,
            wparam: u64,
            lparam: i64,
            handled: &mut bool,
        ) -> i64;
        #[cxx_name = "gremlin_ui_st_filter"]
        fn st_filter(tray: u64, hwnd: u64, message: u32, wparam: u64, pos_flags: i64) -> bool;
        #[cxx_name = "gremlin_ui_st_activity"]
        fn st_activity(tray: u64);
        #[cxx_name = "gremlin_ui_st_close_event"]
        fn st_close_event(tray: u64, spontaneous: bool) -> bool;
        #[cxx_name = "gremlin_ui_st_restore"]
        fn st_restore(tray: u64, cause: &QString);
        #[cxx_name = "gremlin_ui_st_show_balloon"]
        fn st_show_balloon(tray: u64, title: &QString, text: &QString);
        #[cxx_name = "gremlin_ui_st_get"]
        fn st_get(tray: u64, key: &QString) -> i64;
        #[cxx_name = "gremlin_ui_st_calls"]
        fn st_calls(tray: u64) -> QString;
        #[cxx_name = "gremlin_ui_st_poke"]
        fn st_poke(tray: u64, key: &QString, value: i64);
    }

    extern "RustQt" {
        /// One tray icon for the main window (was SystemTrayIcon). Its slots are the C++
        /// glue's: the window's signals and events, the tray window's messages, the queued
        /// steps.
        #[qobject]
        type SystemTray = super::SystemTrayRust;

        #[qinvokable]
        #[cxx_name = "_init"]
        fn init(self: &SystemTray, glue: u64, address: u64);
        #[qinvokable]
        #[cxx_name = "_visibility"]
        fn visibility(self: &SystemTray, mode: i32);
        #[qinvokable]
        #[cxx_name = "_closeHides"]
        fn close_hides(self: &SystemTray, spontaneous: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "_closeHide"]
        fn close_hide(self: &SystemTray);
        #[qinvokable]
        #[cxx_name = "_expose"]
        fn expose(self: &SystemTray);
        #[qinvokable]
        #[cxx_name = "_message"]
        fn message(self: &SystemTray, message: u32, wparam: u64, lparam: i64, display: i32) -> i64;
        #[qinvokable]
        #[cxx_name = "_nativeShown"]
        fn native_shown_slot(self: &SystemTray);
        #[qinvokable]
        #[cxx_name = "_later"]
        fn later(self: &SystemTray, which: i32, arg: &QString);
        #[qinvokable]
        #[cxx_name = "_activityChanged"]
        fn activity_changed(self: &SystemTray);
        #[qinvokable]
        #[cxx_name = "_restore"]
        fn restore_slot(self: &SystemTray, cause: &QString);
        #[qinvokable]
        #[cxx_name = "_showBalloon"]
        fn show_balloon_slot(self: &SystemTray, title: &QString, text: &QString);
        #[qinvokable]
        #[cxx_name = "_get"]
        fn get(self: &SystemTray, key: &QString) -> i64;
        #[qinvokable]
        #[cxx_name = "_poke"]
        fn poke(self: &SystemTray, key: &QString, value: i64);
    }

    extern "Rust" {
        /// [`crate::window_plumbing::tray::handles`].
        #[cxx_name = "gremlin_ui_st_handles"]
        fn handles(message: u32, taskbar_created: u32, quit_request: u32) -> bool;
        /// [`crate::window_plumbing::tray::reads_window_pos`].
        #[cxx_name = "gremlin_ui_st_reads_pos"]
        fn reads_pos(message: u32, lparam: i64) -> bool;
        /// [`crate::window_plumbing::tray::filter`]: 0 ignored, 1 not shown, 2 shown.
        #[cxx_name = "gremlin_ui_st_filter_rule"]
        fn filter_rule(
            main_hwnd: u64,
            address: u64,
            hwnd: u64,
            message: u32,
            wparam: u64,
            lparam: i64,
            pos_flags: u32,
        ) -> i32;
        /// The tray icon's message (WM_USER + 20) and NOTIFYICON_VERSION_4.
        #[cxx_name = "gremlin_ui_st_wm_tray"]
        fn wm_tray() -> u32;
        #[cxx_name = "gremlin_ui_st_icon_version"]
        fn icon_version() -> u32;
    }
}

fn handles(message: u32, taskbar_created: u32, quit_request: u32) -> bool {
    rules::handles(message, taskbar_created, quit_request)
}

fn reads_pos(message: u32, lparam: i64) -> bool {
    rules::reads_window_pos(message, lparam)
}

fn filter_rule(
    main_hwnd: u64,
    address: u64,
    hwnd: u64,
    message: u32,
    wparam: u64,
    lparam: i64,
    pos_flags: u32,
) -> i32 {
    match rules::filter(main_hwnd, address, hwnd, message, wparam, lparam, pos_flags) {
        rules::FilterSeen::Ignored => 0,
        rules::FilterSeen::NotShown => 1,
        rules::FilterSeen::Shown => 2,
    }
}

fn wm_tray() -> u32 {
    rules::WM_TRAY
}

fn icon_version() -> u32 {
    rules::NOTIFYICON_VERSION_4
}

// ---- The flow ----------------------------------------------------------------------------

/// The backend for the tray `gremlin_ui_st_new` is making now.
static PENDING_BACKEND: Mutex<Option<Py<PyAny>>> = Mutex::new(None);
/// What its start-up raised (Python's constructor raised it to the caller).
static INIT_ERROR: Mutex<Option<PyErr>> = Mutex::new(None);
/// The display power report warning is given once per program start (01 S176).
static DISPLAY_WARNED: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a tray keeps between messages (SystemTrayIcon's attributes).
struct Tray {
    glue: u64,
    address: u64,
    backend: Option<Py<PyAny>>,
    icon_present: bool,
    last_mode: i32,
    trayed: bool,
    cause: String,
    hide_asked: bool,
    adopt_queued: bool,
}

impl Default for Tray {
    fn default() -> Self {
        Self {
            glue: 0,
            address: 0,
            backend: None,
            icon_present: false,
            last_mode: rules::WINDOWED,
            trayed: false,
            cause: String::new(),
            hide_asked: false,
            adopt_queued: false,
        }
    }
}

/// Rust state behind `SystemTray`. Every borrow is short: the window's signals and the
/// backend can call back into the tray while a step runs.
#[derive(Default)]
pub struct SystemTrayRust {
    tray: RefCell<Tray>,
}

/// Why a step stopped.
enum Fail {
    /// The main window was deleted (PySide raised RuntimeError).
    Gone,
    /// A backend call raised what Python did not catch there.
    Py(PyErr),
}

impl From<PyErr> for Fail {
    fn from(e: PyErr) -> Self {
        Fail::Py(e)
    }
}

type Step<T = ()> = Result<T, Fail>;

/// Where an uncaught error of a step went in Python.
#[derive(Clone, Copy)]
enum Context {
    /// A Qt callback: `sys.excepthook`.
    Qt,
    /// The tray window's procedure (pywin32): its line on stderr, then `sys.excepthook`.
    WndProc,
    /// The native filter: a debug line with the error.
    Filter,
}

fn as_bool(v: &Bound<'_, PyAny>) -> PyResult<bool> {
    v.is_truthy()
}

impl ffi::SystemTray {
    fn st(&self) -> std::cell::RefMut<'_, Tray> {
        self.rust().tray.borrow_mut()
    }

    fn glue(&self) -> u64 {
        self.st().glue
    }

    fn backend<'py>(&self, py: Python<'py>) -> Option<Bound<'py, PyAny>> {
        self.st().backend.as_ref().map(|b| b.bind(py).clone())
    }

    /// Calls a backend method; what it raises comes back.
    fn call<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: impl pyo3::call::PyCallArgs<'py>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match self.backend(py) {
            Some(b) => b.call_method1(name, args),
            None => Ok(py.None().into_bound(py)),
        }
    }

    /// A Window trace step or "Window:" warning; tracing never breaks the tray.
    fn note(&self, py: Python<'_>, text: &str) {
        let _ = self.call(py, "note", (text,));
    }

    fn warn(&self, py: Python<'_>, text: &str) {
        let _ = self.call(py, "warn", (text,));
    }

    /// A system log line (`level` "warning", "info", "debug"), with `exc` as its exc_info.
    fn log(&self, py: Python<'_>, level: &str, text: &str, exc: Option<Bound<'_, PyAny>>) {
        let exc = exc.unwrap_or_else(|| py.None().into_bound(py));
        let _ = self.call(py, "log", (level, text, exc));
    }

    fn report(&self, py: Python<'_>, fail: Fail, context: Context) {
        let err = match fail {
            Fail::Py(e) => e,
            Fail::Gone => {
                let kind = self
                    .call(py, "window_type", ())
                    .and_then(|v| v.extract::<String>())
                    .unwrap_or_else(|_| "PySide6.QtGui.QWindow".to_owned());
                pyo3::exceptions::PyRuntimeError::new_err(
                    crate::window_plumbing_python::deleted_text(&kind),
                )
            }
        };
        if let Context::Filter = context {
            self.log(
                py,
                "debug",
                "Tray show filter failed",
                Some(err.value(py).clone().into_any()),
            );
            return;
        }
        if let Context::WndProc = context {
            if let Ok(stderr) = py.import("sys").and_then(|s| s.getattr("stderr")) {
                let _ = stderr.call_method1("write", ("Python WNDPROC handler failed\n",));
            }
        }
        if let Ok(hook) = py.import("sys").and_then(|s| s.getattr("excepthook")) {
            let tb = err
                .traceback(py)
                .map_or_else(|| py.None().into_bound(py), Bound::into_any);
            let _ = hook.call1((err.get_type(py), err.value(py), tb));
        }
    }

    fn run(&self, context: Context, step: impl FnOnce(Python<'_>) -> Step) {
        crate::python::with_gil(|py| {
            if let Err(fail) = step(py) {
                self.report(py, fail, context);
            }
        });
    }

    // -- The main window --

    fn win_visibility(&self) -> Step<i32> {
        match ffi::st_visibility(self.glue()) {
            v if v < 0 => Err(Fail::Gone),
            v => Ok(v),
        }
    }

    fn win_is_visible(&self) -> Step<bool> {
        match ffi::st_is_visible(self.glue()) {
            v if v < 0 => Err(Fail::Gone),
            v => Ok(v == 1),
        }
    }

    fn ok_or_gone(done: bool) -> Step {
        if done {
            Ok(())
        } else {
            Err(Fail::Gone)
        }
    }

    fn qt_shown(&self) -> Step<bool> {
        Ok(self.win_visibility()? != rules::HIDDEN)
    }

    /// (shown, minimized) as Windows has it; Qt's own state when there is no handle.
    fn native_state(&self) -> Step<(bool, bool)> {
        let glue = self.glue();
        let hwnd = ffi::st_refresh_main_hwnd(glue);
        let bits = ffi::st_native_state(glue, hwnd);
        if bits >= 0 {
            return Ok((bits & 1 != 0, bits & 2 != 0));
        }
        let mode = self.win_visibility()?;
        Ok((mode != rules::HIDDEN, mode == rules::MINIMIZED))
    }

    fn later_call(&self, which: i32, arg: &str) {
        ffi::st_later(self.glue(), which, &QString::from(arg));
    }

    fn gremlin_active(&self, py: Python<'_>) -> PyResult<bool> {
        as_bool(&self.call(py, "gremlin_active", ())?)
    }

    fn minimize_to_tray(&self, py: Python<'_>) -> PyResult<bool> {
        if !self.st().icon_present {
            return Ok(false);
        }
        as_bool(&self.call(py, "minimize_to_tray", ())?)
    }

    // -- Steps (SystemTrayIcon's methods) --

    fn create(&self, py: Python<'_>) -> Step<bool> {
        let paths = self.call(py, "icon_paths", ())?;
        let (idle, active): (String, String) = paths.extract()?;
        let glue = self.glue();
        let failed = String::from(&ffi::st_create(
            glue,
            &QString::from(&idle),
            &QString::from(&active),
        ));
        if let Some((_function, code)) = failed.split_once('\t') {
            let code: u32 = code.parse().unwrap_or(0);
            let text = self
                .call(py, "strerror", (code,))
                .and_then(|v| v.extract::<String>())
                .unwrap_or_default();
            self.log(py, "warning", &rules::create_failed_warning(&text), None);
            return Ok(false);
        }
        if ffi::st_register_display(glue) == 0 && !DISPLAY_WARNED.swap(true, Ordering::SeqCst) {
            let error = ffi::st_last_error(glue);
            self.warn(py, &rules::display_notify_warning(error));
        }
        self.add_icon(py)?;
        Ok(true)
    }

    fn add_icon(&self, py: Python<'_>) -> Step {
        let active = self.gremlin_active(py)?;
        let failed = String::from(&ffi::st_add_icon(self.glue(), active));
        if let Some((function, code)) = failed.split_once('\t') {
            self.st().icon_present = false;
            let code: u32 = code.parse().unwrap_or(0);
            let exc = self.call(py, "win_error", (function, code)).ok();
            self.log(py, "warning", rules::ADD_FAILED_WARNING, exc);
        } else {
            self.st().icon_present = true;
        }
        Ok(())
    }

    fn delete_icon(&self) {
        ffi::st_delete_icon(self.glue());
        self.st().icon_present = false;
    }

    fn show_balloon(&self, py: Python<'_>, title: &str, text: &str) -> Step {
        let active = self.gremlin_active(py)?;
        ffi::st_balloon(
            self.glue(),
            active,
            &QString::from(title),
            &QString::from(text),
        );
        Ok(())
    }

    fn tell_once_still_running(&self, py: Python<'_>) -> Step {
        if !as_bool(&self.call(py, "notice_due", ())?)? {
            return Ok(());
        }
        self.show_balloon(py, rules::NOTICE_TITLE, rules::NOTICE_TEXT)?;
        self.call(py, "notice_shown", ())?;
        Ok(())
    }

    fn window_mode_changed(&self, py: Python<'_>, mode: i32) -> Step {
        if rules::remembered(mode) {
            self.st().last_mode = mode;
        }
        // Qt emits this before Windows applies the change: decide once the current show or
        // hide has finished (D-01-TRAY-TRUTH).
        self.later_call(0, rules::REASON_VISIBILITY);
        // Never hide inside this signal (01 S85).
        if mode == rules::MINIMIZED && self.minimize_to_tray(py)? {
            self.later_call(1, "");
        }
        Ok(())
    }

    fn hide_if_still_minimized(&self, py: Python<'_>) -> Step {
        if self.win_visibility()? == rules::MINIMIZED && self.minimize_to_tray(py)? {
            self.ask_hide(rules::CAUSE_MINIMIZE)?;
        }
        Ok(())
    }

    fn ask_hide(&self, cause: &str) -> Step {
        {
            let mut st = self.st();
            st.cause = cause.to_owned();
            st.hide_asked = true;
        }
        Self::ok_or_gone(ffi::st_hide(self.glue()))
    }

    fn restore(&self, cause: &str) -> Step {
        let mode = {
            let mut st = self.st();
            st.cause = cause.to_owned();
            st.hide_asked = false;
            st.last_mode
        };
        let glue = self.glue();
        Self::ok_or_gone(ffi::st_set_visibility(glue, mode))?;
        Self::ok_or_gone(ffi::st_raise(glue))?;
        Self::ok_or_gone(ffi::st_request_activate(glue))
    }

    fn native_shown(&self) -> Step {
        let queued = self.st().adopt_queued;
        if queued || self.qt_shown()? {
            return Ok(());
        }
        self.st().adopt_queued = true;
        self.later_call(2, "");
        Ok(())
    }

    fn adopt_native_show(&self, py: Python<'_>) -> Step {
        self.st().adopt_queued = false;
        let (shown, minimized) = self.native_state()?;
        if !shown || self.qt_shown()? {
            return Ok(());
        }
        self.warn(py, rules::ADOPT_WARNING);
        let mode = {
            let mut st = self.st();
            st.cause = rules::ADOPT_CAUSE.to_owned();
            rules::adopt_visibility(minimized, st.last_mode)
        };
        Self::ok_or_gone(ffi::st_set_visibility(self.glue(), mode))
    }

    fn sync_tray(&self, py: Python<'_>, reason: &str) -> Step {
        let (shown, _minimized) = self.native_state()?;
        let qt_shown = if shown { self.qt_shown()? } else { true };
        let state = {
            let st = self.st();
            rules::SyncState {
                shown,
                qt_shown,
                icon_present: st.icon_present,
                trayed: st.trayed,
                hide_asked: st.hide_asked,
                cause: st.cause.clone(),
                reason: reason.to_owned(),
            }
        };
        let step = rules::sync(&state);
        if step == SyncStep::NativeShown {
            return self.native_shown();
        }
        {
            let mut st = self.st();
            st.cause.clear();
            st.hide_asked = false;
        }
        match step {
            SyncStep::Enter(cause) => {
                if as_bool(&self.call(py, "enter_tray", ())?)? {
                    self.st().trayed = true;
                    self.note(py, &rules::entered_note(&cause));
                } else {
                    self.warn(py, &rules::enter_failed_warning(&cause));
                }
            }
            SyncStep::Leave(cause) => {
                if as_bool(&self.call(py, "leave_tray", ())?)? {
                    self.st().trayed = false;
                    self.note(py, &rules::left_note(&cause));
                } else {
                    self.warn(py, &rules::leave_failed_warning(&cause));
                }
            }
            SyncStep::Skipped => self.note(py, rules::SKIPPED_NOTE),
            SyncStep::NativeShown | SyncStep::Nothing => {}
        }
        Ok(())
    }

    /// The start-up entry's state; "off" (with a warning) when reading it fails.
    fn start_with_windows_state(&self, py: Python<'_>) -> String {
        match self
            .call(py, "startup_state", ())
            .and_then(|v| v.extract::<String>())
        {
            Ok(state) => state,
            Err(e) => {
                let exc = e.value(py).clone().into_any();
                self.log(py, "warning", rules::START_READ_FAILED, Some(exc));
                "off".to_owned()
            }
        }
    }

    fn toggle_start_with_windows(&self, py: Python<'_>) {
        let result = (|| -> PyResult<()> {
            self.call(py, "startup_module", ())?;
            let state = self.start_with_windows_state(py);
            match rules::start_action(&state) {
                StartAction::OpenSettings => {
                    self.call(py, "log_raising", ("info", rules::START_OPENING_SETTINGS))?;
                    if !as_bool(&self.call(py, "startup_open", ())?)? {
                        self.call(py, "log_raising", ("warning", rules::START_SETTINGS_FAILED))?;
                    }
                }
                StartAction::Set(on) => {
                    self.call(py, "log_raising", ("info", rules::start_set_line(on)))?;
                    if !as_bool(&self.call(py, "startup_set", (on,))?)? {
                        self.call(py, "log_raising", ("warning", rules::START_NOT_APPLIED))?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            let exc = e.value(py).clone().into_any();
            self.log(py, "warning", rules::START_TOGGLE_FAILED, Some(exc));
        }
    }

    fn ssm_available(&self, py: Python<'_>) -> PyResult<bool> {
        as_bool(&self.call(py, "ssm_available", ())?)
    }

    fn toggle_screen_saver_mode(&self, py: Python<'_>) -> Step {
        if !self.ssm_available(py)? {
            return Ok(());
        }
        let result = (|| -> PyResult<()> {
            let on = !as_bool(&self.call(py, "ssm_enabled", ())?)?;
            let _ = self.call(py, "ssm_trace", (rules::ssm_trace_line(on),));
            self.call(py, "ssm_set", (on,))?;
            Ok(())
        })();
        if let Err(e) = result {
            let exc = e.value(py).clone().into_any();
            self.log(py, "warning", rules::SSM_TOGGLE_FAILED, Some(exc));
        }
        Ok(())
    }

    fn turn_displays_off_now(&self, py: Python<'_>) -> Step {
        if !self.ssm_available(py)? {
            return Ok(());
        }
        let _ = self.call(py, "ssm_trace", (rules::DISPLAYS_OFF_LINE,));
        if let Err(e) = self.call(py, "ssm_off_now", ()) {
            let exc = e.value(py).clone().into_any();
            self.log(py, "warning", rules::DISPLAYS_OFF_FAILED, Some(exc));
        }
        Ok(())
    }

    fn toggle_run(&self, py: Python<'_>) -> Step {
        match ffi::st_invoke_toggle_run(self.glue()) {
            v if v < 0 => Err(Fail::Gone),
            0 => {
                self.call(py, "toggle_active_state", ())?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn toggle_visibility(&self) -> Step {
        if self.win_is_visible()? {
            self.ask_hide(rules::CAUSE_TRAY_MENU)
        } else {
            self.restore(rules::CAUSE_TRAY_MENU)
        }
    }

    fn quit_gremlin(&self, py: Python<'_>) -> Step {
        self.restore(rules::CAUSE_QUIT)?;
        self.call(py, "quit_requested", ())?;
        Ok(())
    }

    fn show_menu(&self, py: Python<'_>, x: i32, y: i32) -> Step {
        let window_visible = self.win_is_visible()?;
        let ssm = if self.ssm_available(py)? {
            Some(
                self.call(py, "ssm_enabled", ())
                    .and_then(|v| as_bool(&v))
                    .unwrap_or(false),
            )
        } else {
            None
        };
        let gremlin_active = self.gremlin_active(py)?;
        let start_with_windows_on = self.start_with_windows_state(py) == "on";
        let items = rules::menu(&rules::MenuState {
            window_visible,
            ssm,
            gremlin_active,
            start_with_windows_on,
        });
        let json = serde_json::Value::Array(
            items
                .iter()
                .map(|i| serde_json::json!([i.flags, i.id, i.text]))
                .collect(),
        );
        ffi::st_show_menu(self.glue(), &QString::from(&json.to_string()), x, y);
        Ok(())
    }

    fn command(&self, py: Python<'_>, wparam: u64) -> Step {
        match rules::command(wparam) {
            Some(Command::ShowHide) => self.toggle_visibility(),
            Some(Command::RunStop) => self.toggle_run(py),
            Some(Command::ScreenSaverMode) => self.toggle_screen_saver_mode(py),
            Some(Command::DisplaysOff) => self.turn_displays_off_now(py),
            Some(Command::StartWithWindows) => {
                self.toggle_start_with_windows(py);
                Ok(())
            }
            Some(Command::Quit) => self.quit_gremlin(py),
            None => Ok(()),
        }
    }

    // -- Slots --

    fn init(&self, glue: u64, address: u64) {
        {
            let mut st = self.st();
            st.glue = glue;
            st.address = address;
            st.backend = lock(&PENDING_BACKEND).take();
        }
        crate::python::with_gil(|py| {
            let result = (|| -> Step {
                if !self.create(py)? {
                    return Ok(());
                }
                if ffi::st_visibility(glue) < 0 {
                    return Err(Fail::Gone);
                }
                ffi::st_watch_visibility(glue);
                self.call(py, "release_graphics", ())?;
                self.call(py, "connect_activity", (address,))?;
                ffi::st_install_filters(glue);
                let _ = self.call(py, "set_tray_reader", (address,));
                let mode = self.win_visibility()?;
                self.window_mode_changed(py, mode)
            })();
            if let Err(fail) = result {
                let err = match fail {
                    Fail::Py(e) => e,
                    Fail::Gone => {
                        let kind = self
                            .call(py, "window_type", ())
                            .and_then(|v| v.extract::<String>())
                            .unwrap_or_default();
                        pyo3::exceptions::PyRuntimeError::new_err(
                            crate::window_plumbing_python::deleted_text(&kind),
                        )
                    }
                };
                *lock(&INIT_ERROR) = Some(err);
            }
        });
    }

    fn visibility(&self, mode: i32) {
        self.run(Context::Qt, |py| self.window_mode_changed(py, mode));
    }

    fn close_hides(&self, spontaneous: bool) -> bool {
        crate::python::with_gil(|py| {
            if !spontaneous || !self.st().icon_present {
                return false;
            }
            match self
                .call(py, "minimize_to_tray", ())
                .and_then(|v| as_bool(&v))
            {
                Ok(on) => on,
                Err(e) => {
                    self.report(py, Fail::Py(e), Context::Qt);
                    false
                }
            }
        })
    }

    fn close_hide(&self) {
        // onClosing (which saves it) does not run: save the place here (01 Q3).
        self.run(Context::Qt, |py| {
            self.call(py, "save_window", ())?;
            self.ask_hide(rules::CAUSE_X)?;
            self.tell_once_still_running(py)
        });
    }

    fn expose(&self) {
        // Backstop for a show Windows made without Qt (01 S174).
        if self.st().trayed {
            self.later_call(0, rules::REASON_EXPOSE);
        }
    }

    fn message(&self, message: u32, wparam: u64, lparam: i64, display: i32) -> i64 {
        let glue = self.glue();
        let taskbar_created = ffi::st_taskbar_created(glue);
        let quit_request = ffi::st_quit_request(glue);
        let mut answer = 0;
        crate::python::with_gil(|py| {
            let result = match message {
                rules::WM_TRAY => match rules::icon_event(lparam) {
                    IconEvent::Restore => self.restore(rules::CAUSE_TRAY_CLICK),
                    IconEvent::Menu => {
                        let (x, y) = rules::screen_coordinates(wparam);
                        self.show_menu(py, x, y)
                    }
                    IconEvent::None => Ok(()),
                },
                rules::WM_COMMAND => self.command(py, wparam),
                rules::WM_DESTROY => {
                    ffi::st_unregister_display(glue);
                    self.delete_icon();
                    Ok(())
                }
                rules::WM_POWERBROADCAST => {
                    // Records only (01 S176): nothing in the tray changes here.
                    let data = u8::try_from(display).ok();
                    if let Some(text) = rules::power_note(wparam, data) {
                        self.note(py, &text);
                    }
                    answer = 1;
                    Ok(())
                }
                m if m == taskbar_created => {
                    if self.st().icon_present {
                        self.delete_icon();
                    }
                    self.add_icon(py)
                }
                m if m == quit_request => {
                    // The installer waits on this answer: quit from the event loop.
                    self.later_call(3, "");
                    answer = rules::QUIT_REQUEST_HANDLED;
                    Ok(())
                }
                _ => Ok(()),
            };
            if let Err(fail) = result {
                answer = 0;
                self.report(py, fail, Context::WndProc);
            }
        });
        answer
    }

    fn native_shown_slot(&self) {
        self.run(Context::Filter, |_py| self.native_shown());
    }

    fn later(&self, which: i32, arg: &QString) {
        let arg = String::from(arg);
        self.run(Context::Qt, |py| match which {
            0 => self.sync_tray(py, &arg),
            1 => self.hide_if_still_minimized(py),
            2 => self.adopt_native_show(py),
            _ => self.quit_gremlin(py),
        });
    }

    fn activity_changed(&self) {
        self.run(Context::Qt, |py| {
            let active = self.gremlin_active(py)?;
            ffi::st_set_icon(self.glue(), active);
            Ok(())
        });
    }

    fn restore_slot(&self, cause: &QString) {
        let cause = String::from(cause);
        self.run(Context::Qt, |_py| self.restore(&cause));
    }

    fn show_balloon_slot(&self, title: &QString, text: &QString) {
        let (title, text) = (String::from(title), String::from(text));
        self.run(Context::Qt, |py| self.show_balloon(py, &title, &text));
    }

    fn get(&self, key: &QString) -> i64 {
        let st = self.st();
        match String::from(key).as_str() {
            "trayed" => i64::from(st.trayed),
            "icon_present" => i64::from(st.icon_present),
            "last_mode" => i64::from(st.last_mode),
            "adopt_queued" => i64::from(st.adopt_queued),
            "hide_asked" => i64::from(st.hide_asked),
            _ => -1,
        }
    }

    fn poke(&self, key: &QString, value: i64) {
        let mut st = self.st();
        match String::from(key).as_str() {
            "icon_present" => st.icon_present = value != 0,
            "trayed" => st.trayed = value != 0,
            _ => {}
        }
    }
}

// ---- Python entry points ------------------------------------------------------------------

/// The real Windows tray icon only for the real program: unless real mode is on (a test, test
/// mode, a test exe started without cargo) every tray call is recorded instead (SAFETY-REAL-MODE).
fn tray_may_be_native(requested: bool) -> bool {
    requested && !gremlin_core::real_mode::refused()
}

/// A new tray for the QWindow at `window`; `native` makes the real Windows tray icon,
/// without it every tray call is recorded (tests). Raises what its start-up raised.
#[pyfunction]
fn new_system_tray(window: u64, native: bool, backend: Py<PyAny>) -> PyResult<u64> {
    *lock(&PENDING_BACKEND) = Some(backend);
    *lock(&INIT_ERROR) = None;
    let tray = ffi::st_new(window, tray_may_be_native(native));
    *lock(&PENDING_BACKEND) = None;
    match lock(&INIT_ERROR).take() {
        Some(e) => Err(e),
        None => Ok(tray),
    }
}

#[pyfunction]
fn system_tray_alive(tray: u64) -> bool {
    ffi::st_alive(tray)
}

/// `release_resources()`.
#[pyfunction]
fn system_tray_release(tray: u64) {
    ffi::st_release(tray);
}

/// A message to the tray window: its answer, None when not the tray's or the window is gone.
#[pyfunction]
fn system_tray_dispatch(tray: u64, message: u32, wparam: u64, lparam: i64) -> Option<i64> {
    let mut handled = false;
    let answer = ffi::st_dispatch(tray, message, wparam, lparam, &mut handled);
    handled.then_some(answer)
}

/// The native filter on a message for `hwnd` (`pos_flags` < 0: no WINDOWPOS); whether it
/// took the message (never).
#[pyfunction]
fn system_tray_filter(tray: u64, hwnd: u64, message: u32, wparam: u64, pos_flags: i64) -> bool {
    ffi::st_filter(tray, hwnd, message, wparam, pos_flags)
}

/// Backend.activityChanged.
#[pyfunction]
fn system_tray_activity(tray: u64) {
    ffi::st_activity(tray);
}

/// A close of the main window through the tray's event filter: whether it was taken.
#[pyfunction]
fn system_tray_close_event(tray: u64, spontaneous: bool) -> bool {
    ffi::st_close_event(tray, spontaneous)
}

#[pyfunction]
fn system_tray_restore(tray: u64, cause: &str) {
    ffi::st_restore(tray, &QString::from(cause));
}

#[pyfunction]
fn system_tray_show_balloon(tray: u64, title: &str, text: &str) {
    ffi::st_show_balloon(tray, &QString::from(title), &QString::from(text));
}

/// A state value: "trayed", "icon_present", "last_mode", "adopt_queued", "hide_asked",
/// "main_hwnd", "hwnd", "display", "filter_installed"; -1 when unknown or gone.
#[pyfunction]
fn system_tray_get(tray: u64, key: &str) -> i64 {
    ffi::st_get(tray, &QString::from(key))
}

/// The recorded tray calls (a tray made without `native`) as JSON.
#[pyfunction]
fn system_tray_calls(tray: u64) -> String {
    String::from(&ffi::st_calls(tray))
}

/// `test.read_tray` (13 S46): the tray's state as JSON (`window_plumbing::tray::read_state`).
#[pyfunction]
fn system_tray_read(tray: u64) -> String {
    let calls: serde_json::Value =
        serde_json::from_str(&String::from(&ffi::st_calls(tray))).unwrap_or_default();
    let get = |key: &str| ffi::st_get(tray, &QString::from(key)) == 1;
    crate::window_plumbing::tray::read_state(&calls, get("icon_present"), get("trayed")).to_string()
}

/// Tests: a fake knob (see gremlin_ui_st_poke).
#[pyfunction]
fn system_tray_poke(tray: u64, key: &str, value: i64) {
    ffi::st_poke(tray, &QString::from(key), value);
}

/// Tests: forget that the display power warning was given.
#[pyfunction]
fn system_tray_reset_display_warned() {
    DISPLAY_WARNED.store(false, Ordering::SeqCst);
}

/// The tray's numbers and names, for tests and the installer check.
#[pyfunction]
fn system_tray_constants(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("WM_TRAY", rules::WM_TRAY)?;
    d.set_item("QUIT_REQUEST_NAME", rules::QUIT_REQUEST_NAME)?;
    d.set_item("QUIT_REQUEST_HANDLED", rules::QUIT_REQUEST_HANDLED)?;
    d.set_item("ID_SHOW", rules::ID_SHOW)?;
    d.set_item("ID_TOGGLE", rules::ID_TOGGLE)?;
    d.set_item("ID_QUIT", rules::ID_QUIT)?;
    d.set_item("ID_SSM", rules::ID_SSM)?;
    d.set_item("ID_DISPLAYS_OFF", rules::ID_DISPLAYS_OFF)?;
    d.set_item("ID_START_WITH_WINDOWS", rules::ID_START_WITH_WINDOWS)?;
    d.set_item("WM_SHOWWINDOW", rules::WM_SHOWWINDOW)?;
    d.set_item("WM_WINDOWPOSCHANGED", rules::WM_WINDOWPOSCHANGED)?;
    d.set_item("SWP_SHOWWINDOW", rules::SWP_SHOWWINDOW)?;
    d.set_item("WM_POWERBROADCAST", rules::WM_POWERBROADCAST)?;
    d.set_item("PBT_APMSUSPEND", rules::PBT_APMSUSPEND)?;
    d.set_item("PBT_APMRESUMEAUTOMATIC", rules::PBT_APMRESUMEAUTOMATIC)?;
    d.set_item("PBT_POWERSETTINGCHANGE", rules::PBT_POWERSETTINGCHANGE)?;
    d.set_item("ICON_PATHS", (rules::IDLE_ICON, rules::ACTIVE_ICON))?;
    Ok(d)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(new_system_tray, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_alive, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_release, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_dispatch, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_filter, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_activity, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_close_event, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_restore, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_show_balloon, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_get, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_calls, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_read, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_poke, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_reset_display_warned, m)?)?;
    m.add_function(wrap_pyfunction!(system_tray_constants, m)?)?;
    Ok(())
}

#[cfg(test)]
mod real_mode_tests {
    #[test]
    fn a_native_tray_icon_is_never_made_without_real_mode() {
        assert!(!super::tray_may_be_native(true));
        assert!(!super::tray_may_be_native(false));
    }
}
