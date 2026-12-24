// SPDX-License-Identifier: GPL-3.0-only

//! The system tray (01 S63, S73, S85, S87, S173-S176, S194): the SystemTray object, which runs the
//! tray's flow step by step, its entry points, and the bridge to the Win32 and Qt parts
//! (`src/system_tray.cpp`). The rules are [`crate::window_plumbing::tray`]. What stays behind the
//! backend (Configuration, the Backend, start-up entry, Screen Saver Mode, the window trace and
//! system log, window placement, tray memory) is reached through the backend object [`TrayBackend`]
//! (the program's `tray_host`). Main (Qt) thread only, except [`system_tray_get`] and
//! [`system_tray_read`]: any thread may read the tray (the control API's `tray.set` polls it from
//! its own thread), so what they answer is never behind the `RefCell` Qt's thread borrows.
//!
//! Errors go to [`TrayBackend::report`] with where they happened: an uncaught one in a Qt callback
//! (a visibility change, a queued step), in the tray window's procedure, or in the native filter (a
//! debug line). A main window deleted under the tray is [`window_gone_text`].

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use crate::window_plumbing::tray::{self as rules, Command, IconEvent, StartAction, SyncStep};
use crate::window_plumbing::tray_backend::{
    window_gone_text, Absent, BackendError, ErrorContext, TrayBackend,
};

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
        #[cxx_name = "gremlin_ui_st_placed_maximized"]
        fn st_placed_maximized(glue: u64) -> i32;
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
        #[cxx_name = "gremlin_ui_st_set_tip"]
        fn st_set_tip(tray: u64, tip: &QString);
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
static PENDING_BACKEND: Mutex<Option<Arc<dyn TrayBackend>>> = Mutex::new(None);
/// What its start-up raised (the constructor raised it to the caller).
static INIT_ERROR: Mutex<Option<BackendError>> = Mutex::new(None);
/// The display power report warning is given once per program start (01 S176).
static DISPLAY_WARNED: AtomicBool = AtomicBool::new(false);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a tray keeps between messages that only Qt's thread reads (SystemTrayIcon's
/// attributes).
struct Tray {
    glue: u64,
    address: u64,
    backend: Arc<dyn TrayBackend>,
    cause: String,
}

impl Default for Tray {
    fn default() -> Self {
        Self {
            glue: 0,
            address: 0,
            backend: Arc::new(Absent),
            cause: String::new(),
        }
    }
}

/// The flags [`system_tray_get`] answers. Qt's thread writes them; any thread reads them (the
/// control API's `tray.set` and `tray.state`, the Not responding dump's tray reader). Behind the
/// `RefCell` a read from the API thread borrowed it while Qt's thread did, and the program
/// aborted ("RefCell already borrowed" in `expose`, the trial build, 2026-12-24).
struct Flags {
    icon_present: AtomicBool,
    trayed: AtomicBool,
    last_mode: AtomicI32,
    hide_asked: AtomicBool,
    adopt_queued: AtomicBool,
}

impl Default for Flags {
    fn default() -> Self {
        Self {
            icon_present: AtomicBool::new(false),
            trayed: AtomicBool::new(false),
            last_mode: AtomicI32::new(rules::WINDOWED),
            hide_asked: AtomicBool::new(false),
            adopt_queued: AtomicBool::new(false),
        }
    }
}

/// Rust state behind `SystemTray`. `tray` is Qt's thread's only and every borrow of it is short:
/// the window's signals and the backend can call back into the tray while a step runs. `flags`
/// are read from any thread.
#[derive(Default)]
pub struct SystemTrayRust {
    tray: RefCell<Tray>,
    flags: Flags,
}

fn on(flag: &AtomicBool) -> bool {
    flag.load(Ordering::SeqCst)
}

fn set(flag: &AtomicBool, value: bool) {
    flag.store(value, Ordering::SeqCst);
}

/// Why a step stopped.
enum Fail {
    /// The main window was deleted (its object is gone).
    Gone,
    /// A backend call failed where nothing caught it.
    Backend(BackendError),
}

impl From<BackendError> for Fail {
    fn from(e: BackendError) -> Self {
        Fail::Backend(e)
    }
}

type Step<T = ()> = Result<T, Fail>;

type Context = ErrorContext;

impl ffi::SystemTray {
    /// Qt's thread only.
    fn st(&self) -> std::cell::RefMut<'_, Tray> {
        self.rust().tray.borrow_mut()
    }

    /// Any thread.
    fn flags(&self) -> &Flags {
        &self.rust().flags
    }

    fn glue(&self) -> u64 {
        self.st().glue
    }

    fn be(&self) -> Arc<dyn TrayBackend> {
        Arc::clone(&self.st().backend)
    }

    /// A Window trace step or "Window:" warning; tracing never breaks the tray.
    fn note(&self, text: &str) {
        self.be().note(text);
    }

    fn warn(&self, text: &str) {
        self.be().warn(text);
    }

    /// A system log line (`level` "warning", "info", "debug"), with `error` as its cause.
    fn log(&self, level: &str, text: &str, error: Option<&BackendError>) {
        self.be().log(level, text, error);
    }

    fn report(&self, fail: Fail, context: Context) {
        let error = match fail {
            Fail::Backend(e) => e,
            Fail::Gone => BackendError::new(window_gone_text(&self.be().window_type())),
        };
        if let Context::Filter = context {
            self.log("debug", "Tray show filter failed", Some(&error));
            return;
        }
        self.be().report(&error, context);
    }

    fn run(&self, context: Context, step: impl FnOnce() -> Step) {
        if let Err(fail) = step() {
            self.report(fail, context);
        }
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

    /// Whether the window's own states say maximized (a hidden window placed maximized).
    fn win_placed_maximized(&self) -> Step<bool> {
        match ffi::st_placed_maximized(self.glue()) {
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

    fn gremlin_active(&self) -> Result<bool, BackendError> {
        self.be().gremlin_active()
    }

    fn minimize_to_tray(&self) -> Result<bool, BackendError> {
        if !on(&self.flags().icon_present) {
            return Ok(false);
        }
        self.be().minimize_to_tray()
    }

    // -- Steps (SystemTrayIcon's methods) --

    fn create(&self) -> Step<bool> {
        let (idle, active) = self.be().icon_paths()?;
        let glue = self.glue();
        let failed = String::from(&ffi::st_create(
            glue,
            &QString::from(&idle),
            &QString::from(&active),
        ));
        if let Some((_function, code)) = failed.split_once('\t') {
            let code: u32 = code.parse().unwrap_or(0);
            let text = self.be().strerror(code);
            self.log("warning", &rules::create_failed_warning(&text), None);
            return Ok(false);
        }
        if ffi::st_register_display(glue) == 0 && !DISPLAY_WARNED.swap(true, Ordering::SeqCst) {
            let error = ffi::st_last_error(glue);
            self.warn(&rules::display_notify_warning(error));
        }
        self.add_icon()?;
        Ok(true)
    }

    fn add_icon(&self) -> Step {
        let active = self.gremlin_active()?;
        let failed = String::from(&ffi::st_add_icon(self.glue(), active));
        if let Some((function, code)) = failed.split_once('\t') {
            set(&self.flags().icon_present, false);
            let code: u32 = code.parse().unwrap_or(0);
            let error = self.be().win_error(function, code);
            self.log("warning", rules::ADD_FAILED_WARNING, Some(&error));
        } else {
            set(&self.flags().icon_present, true);
        }
        Ok(())
    }

    fn delete_icon(&self) {
        ffi::st_delete_icon(self.glue());
        set(&self.flags().icon_present, false);
    }

    fn show_balloon(&self, title: &str, text: &str) -> Step {
        let active = self.gremlin_active()?;
        ffi::st_balloon(
            self.glue(),
            active,
            &QString::from(title),
            &QString::from(text),
        );
        Ok(())
    }

    fn tell_once_still_running(&self) -> Step {
        if !self.be().notice_due()? {
            return Ok(());
        }
        self.show_balloon(rules::NOTICE_TITLE, rules::NOTICE_TEXT)?;
        self.be().notice_shown()?;
        Ok(())
    }

    fn window_mode_changed(&self, mode: i32) -> Step {
        if rules::remembered(mode) {
            self.flags().last_mode.store(mode, Ordering::SeqCst);
        }
        // Qt emits this before Windows applies the change: decide once the current show or
        // hide has finished (D-01-TRAY-TRUTH).
        self.later_call(0, rules::REASON_VISIBILITY);
        // Never hide inside this signal (01 S85).
        if mode == rules::MINIMIZED && self.minimize_to_tray()? {
            self.later_call(1, "");
        }
        Ok(())
    }

    fn hide_if_still_minimized(&self) -> Step {
        if self.win_visibility()? == rules::MINIMIZED && self.minimize_to_tray()? {
            self.ask_hide(rules::CAUSE_MINIMIZE)?;
        }
        Ok(())
    }

    fn ask_hide(&self, cause: &str) -> Step {
        self.st().cause = cause.to_owned();
        set(&self.flags().hide_asked, true);
        Self::ok_or_gone(ffi::st_hide(self.glue()))
    }

    fn restore(&self, cause: &str) -> Step {
        self.st().cause = cause.to_owned();
        set(&self.flags().hide_asked, false);
        let mode = self.flags().last_mode.load(Ordering::SeqCst);
        let glue = self.glue();
        Self::ok_or_gone(ffi::st_set_visibility(glue, mode))?;
        Self::ok_or_gone(ffi::st_raise(glue))?;
        Self::ok_or_gone(ffi::st_request_activate(glue))
    }

    fn native_shown(&self) -> Step {
        if on(&self.flags().adopt_queued) || self.qt_shown()? {
            return Ok(());
        }
        set(&self.flags().adopt_queued, true);
        self.later_call(2, "");
        Ok(())
    }

    fn adopt_native_show(&self) -> Step {
        set(&self.flags().adopt_queued, false);
        let (shown, minimized) = self.native_state()?;
        if !shown || self.qt_shown()? {
            return Ok(());
        }
        self.warn(rules::ADOPT_WARNING);
        self.st().cause = rules::ADOPT_CAUSE.to_owned();
        let mode =
            rules::adopt_visibility(minimized, self.flags().last_mode.load(Ordering::SeqCst));
        Self::ok_or_gone(ffi::st_set_visibility(self.glue(), mode))
    }

    fn sync_tray(&self, reason: &str) -> Step {
        let (shown, _minimized) = self.native_state()?;
        let qt_shown = if shown { self.qt_shown()? } else { true };
        let flags = self.flags();
        let state = rules::SyncState {
            shown,
            qt_shown,
            icon_present: on(&flags.icon_present),
            trayed: on(&flags.trayed),
            hide_asked: on(&flags.hide_asked),
            cause: self.st().cause.clone(),
            reason: reason.to_owned(),
        };
        let step = rules::sync(&state);
        if step == SyncStep::NativeShown {
            return self.native_shown();
        }
        self.st().cause.clear();
        set(&flags.hide_asked, false);
        match step {
            SyncStep::Enter(cause) => {
                if self.be().enter_tray()? {
                    set(&flags.trayed, true);
                    self.note(&rules::entered_note(&cause));
                } else {
                    self.warn(&rules::enter_failed_warning(&cause));
                }
            }
            SyncStep::Leave(cause) => {
                if self.be().leave_tray()? {
                    set(&flags.trayed, false);
                    self.note(&rules::left_note(&cause));
                } else {
                    self.warn(&rules::leave_failed_warning(&cause));
                }
            }
            SyncStep::Skipped => self.note(rules::SKIPPED_NOTE),
            SyncStep::NativeShown | SyncStep::Nothing => {}
        }
        Ok(())
    }

    /// The start-up entry's state; "off" (with a warning) when reading it fails.
    fn start_with_windows_state(&self) -> String {
        match self.be().startup_state() {
            Ok(state) => state,
            Err(e) => {
                self.log("warning", rules::START_READ_FAILED, Some(&e));
                "off".to_owned()
            }
        }
    }

    fn toggle_start_with_windows(&self) {
        let be = self.be();
        let result = (|| -> Result<(), BackendError> {
            be.startup_module()?;
            let state = self.start_with_windows_state();
            match rules::start_action(&state) {
                StartAction::OpenSettings => {
                    be.log_raising("info", rules::START_OPENING_SETTINGS)?;
                    if !be.startup_open()? {
                        be.log_raising("warning", rules::START_SETTINGS_FAILED)?;
                    }
                }
                StartAction::Set(on) => {
                    be.log_raising("info", &rules::start_set_line(on))?;
                    if !be.startup_set(on)? {
                        be.log_raising("warning", rules::START_NOT_APPLIED)?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.log("warning", rules::START_TOGGLE_FAILED, Some(&e));
        }
    }

    fn ssm_available(&self) -> Result<bool, BackendError> {
        self.be().ssm_available()
    }

    fn toggle_screen_saver_mode(&self) -> Step {
        if !self.ssm_available()? {
            return Ok(());
        }
        let be = self.be();
        let result = (|| -> Result<(), BackendError> {
            let on = !be.ssm_enabled()?;
            be.ssm_trace(&rules::ssm_trace_line(on));
            be.ssm_set(on)
        })();
        if let Err(e) = result {
            self.log("warning", rules::SSM_TOGGLE_FAILED, Some(&e));
        }
        Ok(())
    }

    fn turn_displays_off_now(&self) -> Step {
        if !self.ssm_available()? {
            return Ok(());
        }
        self.be().ssm_trace(rules::DISPLAYS_OFF_LINE);
        if let Err(e) = self.be().ssm_off_now() {
            self.log("warning", rules::DISPLAYS_OFF_FAILED, Some(&e));
        }
        Ok(())
    }

    fn toggle_run(&self) -> Step {
        match ffi::st_invoke_toggle_run(self.glue()) {
            v if v < 0 => Err(Fail::Gone),
            0 => {
                self.be().toggle_active_state()?;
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

    fn quit_gremlin(&self) -> Step {
        self.restore(rules::CAUSE_QUIT)?;
        self.be().quit_requested()?;
        Ok(())
    }

    fn show_menu(&self, x: i32, y: i32) -> Step {
        let window_visible = self.win_is_visible()?;
        let ssm = if self.ssm_available()? {
            Some(self.be().ssm_enabled().unwrap_or(false))
        } else {
            None
        };
        let gremlin_active = self.gremlin_active()?;
        let start_with_windows_on = self.start_with_windows_state() == "on";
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

    fn command(&self, wparam: u64) -> Step {
        match rules::command(wparam) {
            Some(Command::ShowHide) => self.toggle_visibility(),
            Some(Command::RunStop) => self.toggle_run(),
            Some(Command::ScreenSaverMode) => self.toggle_screen_saver_mode(),
            Some(Command::DisplaysOff) => self.turn_displays_off_now(),
            Some(Command::StartWithWindows) => {
                self.toggle_start_with_windows();
                Ok(())
            }
            Some(Command::Quit) => self.quit_gremlin(),
            None => Ok(()),
        }
    }

    // -- Slots --

    fn init(&self, glue: u64, address: u64) {
        {
            let mut st = self.st();
            st.glue = glue;
            st.address = address;
            let pending = lock(&PENDING_BACKEND).take();
            if let Some(backend) = pending {
                st.backend = backend;
            }
        }
        let result = (|| -> Step {
            if !self.create()? {
                return Ok(());
            }
            if ffi::st_visibility(glue) < 0 {
                return Err(Fail::Gone);
            }
            ffi::st_watch_visibility(glue);
            let be = self.be();
            be.release_graphics()?;
            be.connect_activity(address)?;
            ffi::st_install_filters(glue);
            let _ = be.set_tray_reader(address);
            let mode = self.win_visibility()?;
            if mode == rules::HIDDEN {
                // Made hidden and placed (01 S79): shown again from the tray, it takes the state
                // it was placed in, not Windowed.
                let maximized = self.win_placed_maximized()?;
                self.flags()
                    .last_mode
                    .store(rules::placed_mode(maximized), Ordering::SeqCst);
            }
            self.window_mode_changed(mode)
        })();
        if let Err(fail) = result {
            let err = match fail {
                Fail::Backend(e) => e,
                Fail::Gone => BackendError::new(window_gone_text(&self.be().window_type())),
            };
            *lock(&INIT_ERROR) = Some(err);
        }
    }

    fn visibility(&self, mode: i32) {
        self.run(Context::Qt, || self.window_mode_changed(mode));
    }

    fn close_hides(&self, spontaneous: bool) -> bool {
        if !spontaneous || !on(&self.flags().icon_present) {
            return false;
        }
        match self.be().minimize_to_tray() {
            Ok(on) => on,
            Err(e) => {
                self.report(Fail::Backend(e), Context::Qt);
                false
            }
        }
    }

    fn close_hide(&self) {
        // onClosing (which saves it) does not run: save the place here (01 Q3).
        self.run(Context::Qt, || {
            self.be().save_window()?;
            self.ask_hide(rules::CAUSE_X)?;
            self.tell_once_still_running()
        });
    }

    fn expose(&self) {
        // Backstop for a show Windows made without Qt (01 S174).
        if on(&self.flags().trayed) {
            self.later_call(0, rules::REASON_EXPOSE);
        }
    }

    fn message(&self, message: u32, wparam: u64, lparam: i64, display: i32) -> i64 {
        let glue = self.glue();
        let taskbar_created = ffi::st_taskbar_created(glue);
        let quit_request = ffi::st_quit_request(glue);
        let mut answer = 0;
        {
            let result = match message {
                rules::WM_TRAY => match rules::icon_event(lparam) {
                    IconEvent::Restore => self.restore(rules::CAUSE_TRAY_CLICK),
                    IconEvent::Menu => {
                        let (x, y) = rules::screen_coordinates(wparam);
                        self.show_menu(x, y)
                    }
                    IconEvent::None => Ok(()),
                },
                rules::WM_COMMAND => self.command(wparam),
                rules::WM_DESTROY => {
                    ffi::st_unregister_display(glue);
                    self.delete_icon();
                    Ok(())
                }
                rules::WM_POWERBROADCAST => {
                    // Records only (01 S176): nothing in the tray changes here.
                    let data = u8::try_from(display).ok();
                    if let Some(text) = rules::power_note(wparam, data) {
                        self.note(&text);
                    }
                    answer = 1;
                    Ok(())
                }
                m if m == taskbar_created => {
                    if on(&self.flags().icon_present) {
                        self.delete_icon();
                    }
                    self.add_icon()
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
                self.report(fail, Context::WndProc);
            }
        }
        answer
    }

    fn native_shown_slot(&self) {
        self.run(Context::Filter, || self.native_shown());
    }

    fn later(&self, which: i32, arg: &QString) {
        let arg = String::from(arg);
        self.run(Context::Qt, || match which {
            0 => self.sync_tray(&arg),
            1 => self.hide_if_still_minimized(),
            2 => self.adopt_native_show(),
            _ => self.quit_gremlin(),
        });
    }

    fn activity_changed(&self) {
        self.run(Context::Qt, || {
            let active = self.gremlin_active()?;
            ffi::st_set_icon(self.glue(), active);
            Ok(())
        });
    }

    fn restore_slot(&self, cause: &QString) {
        let cause = String::from(cause);
        self.run(Context::Qt, || self.restore(&cause));
    }

    fn show_balloon_slot(&self, title: &QString, text: &QString) {
        let (title, text) = (String::from(title), String::from(text));
        self.run(Context::Qt, || self.show_balloon(&title, &text));
    }

    /// Any thread: the flags only, never the `RefCell`.
    fn get(&self, key: &QString) -> i64 {
        let flags = self.flags();
        match String::from(key).as_str() {
            "trayed" => i64::from(on(&flags.trayed)),
            "icon_present" => i64::from(on(&flags.icon_present)),
            "last_mode" => i64::from(flags.last_mode.load(Ordering::SeqCst)),
            "adopt_queued" => i64::from(on(&flags.adopt_queued)),
            "hide_asked" => i64::from(on(&flags.hide_asked)),
            _ => -1,
        }
    }

    fn poke(&self, key: &QString, value: i64) {
        let flags = self.flags();
        match String::from(key).as_str() {
            "icon_present" => set(&flags.icon_present, value != 0),
            "trayed" => set(&flags.trayed, value != 0),
            _ => {}
        }
    }
}

// ---- Entry points -----------------------------------------------------------------------------

/// The real Windows tray icon only for the real program: unless real mode is on (a test, test
/// mode, a test exe started without cargo) every tray call is recorded instead (SAFETY-REAL-MODE).
fn tray_may_be_native(requested: bool) -> bool {
    requested && !gremlin_core::real_mode::refused()
}

/// A new tray for the QWindow at `window`; `native` makes the real Windows tray icon, without
/// it every tray call is recorded (tests: no tray icon ever reaches Windows). Returns what its
/// start-up failed with.
pub fn new_system_tray(
    window: u64,
    native: bool,
    backend: Arc<dyn TrayBackend>,
) -> Result<u64, BackendError> {
    let native = tray_may_be_native(native);
    *lock(&PENDING_BACKEND) = Some(backend);
    *lock(&INIT_ERROR) = None;
    let tray = ffi::st_new(window, native);
    *lock(&PENDING_BACKEND) = None;
    let failed = lock(&INIT_ERROR).take();
    match failed {
        Some(e) => Err(e),
        None => Ok(tray),
    }
}

pub fn system_tray_alive(tray: u64) -> bool {
    ffi::st_alive(tray)
}

/// `release_resources()`.
pub fn system_tray_release(tray: u64) {
    ffi::st_release(tray);
}

/// A message to the tray window: its answer, None when not the tray's or the window is gone.
pub fn system_tray_dispatch(tray: u64, message: u32, wparam: u64, lparam: i64) -> Option<i64> {
    let mut handled = false;
    let answer = ffi::st_dispatch(tray, message, wparam, lparam, &mut handled);
    handled.then_some(answer)
}

/// The native filter on a message for `hwnd` (`pos_flags` < 0: no WINDOWPOS); whether it
/// took the message (never).
pub fn system_tray_filter(tray: u64, hwnd: u64, message: u32, wparam: u64, pos_flags: i64) -> bool {
    ffi::st_filter(tray, hwnd, message, wparam, pos_flags)
}

/// Backend.activityChanged.
pub fn system_tray_activity(tray: u64) {
    ffi::st_activity(tray);
}

/// A close of the main window through the tray's event filter: whether it was taken.
pub fn system_tray_close_event(tray: u64, spontaneous: bool) -> bool {
    ffi::st_close_event(tray, spontaneous)
}

pub fn system_tray_restore(tray: u64, cause: &str) {
    ffi::st_restore(tray, &QString::from(cause));
}

pub fn system_tray_show_balloon(tray: u64, title: &str, text: &str) {
    ffi::st_show_balloon(tray, &QString::from(title), &QString::from(text));
}

/// A state value: "trayed", "icon_present", "last_mode", "adopt_queued", "hide_asked",
/// "main_hwnd", "hwnd", "display", "filter_installed"; -1 when unknown or gone. Any thread for
/// the first five (the tray's [`Flags`]).
pub fn system_tray_get(tray: u64, key: &str) -> i64 {
    ffi::st_get(tray, &QString::from(key))
}

/// The recorded tray calls (a tray made without `native`) as JSON.
pub fn system_tray_calls(tray: u64) -> String {
    String::from(&ffi::st_calls(tray))
}

/// `test.read_tray` (13 S46): the tray's state as JSON (`window_plumbing::tray::read_state`).
/// Any thread (`tray.state`'s tool tip): the recorded calls are behind the glue's lock.
pub fn system_tray_read(tray: u64) -> String {
    let calls: serde_json::Value =
        serde_json::from_str(&String::from(&ffi::st_calls(tray))).unwrap_or_default();
    let get = |key: &str| ffi::st_get(tray, &QString::from(key)) == 1;
    crate::window_plumbing::tray::read_state(&calls, get("icon_present"), get("trayed")).to_string()
}

/// Sets the icon's tool tip (NIM_MODIFY with NIF_TIP): "Your files need updating." while the
/// update window waits, the program's name again once it opens (01 S264). The Qt thread's call.
pub fn system_tray_set_tip(tray: u64, tip: &str) {
    ffi::st_set_tip(tray, &QString::from(tip));
}

/// Tests: a fake knob (see gremlin_ui_st_poke).
pub fn system_tray_poke(tray: u64, key: &str, value: i64) {
    ffi::st_poke(tray, &QString::from(key), value);
}

/// Tests: forget that the display power warning was given.
pub fn system_tray_reset_display_warned() {
    DISPLAY_WARNED.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod real_mode_tests {
    #[test]
    fn a_native_tray_icon_is_never_made_without_real_mode() {
        assert!(!super::tray_may_be_native(true));
        assert!(!super::tray_may_be_native(false));
    }
}
