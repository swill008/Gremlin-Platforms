// SPDX-License-Identifier: GPL-3.0-only

//! What one system tray asks of the program (01 S63, S73, S85, S87, S173-S176, S194; the
//! calls Python's `rust_install._SystemTrayBackend` made): the settings, the Run, Screen
//! Saver Mode, the start-up entry, the window trace and the system log, window placement and
//! the tray memory. Qt-free; the tray (`system_tray.rs`) calls it on the Qt main thread.
//! The Rust program's is `app/src/tray_host.rs`.

use std::any::Any;
use std::fmt;

/// A failed backend call: its text, and (the hybrid) the Python error behind it.
pub struct BackendError {
    pub text: String,
    /// What the adapter that raised it keeps (the hybrid's `PyErr`); nothing in Rust.
    pub raw: Option<Box<dyn Any + Send>>,
}

impl BackendError {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            raw: None,
        }
    }
}

impl fmt::Debug for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "BackendError({})", self.text)
    }
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

pub type Reply<T = ()> = Result<T, BackendError>;

/// Where an uncaught error of a step happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorContext {
    /// A Qt callback (a visibility change, a queued step, the event filter).
    Qt,
    /// The tray window's procedure.
    WndProc,
    /// The native show filter (the tray logs a debug line itself).
    Filter,
}

/// What a main window deleted under the tray raises (PySide's text, kept for the logs).
pub fn window_gone_text(type_name: &str) -> String {
    format!("libshiboken: Internal C++ object ({type_name}) already deleted.")
}

/// The tray's program side. Every method runs on the Qt main thread.
pub trait TrayBackend: Send + Sync {
    /// The main window's type name (for [`window_gone_text`]).
    fn window_type(&self) -> String;
    /// The idle and active icon files.
    fn icon_paths(&self) -> Reply<(String, String)>;
    /// The text of a Windows error.
    fn strerror(&self, code: u32) -> String;
    /// The error a failed Windows call made.
    fn win_error(&self, function: &str, code: u32) -> BackendError;
    /// A system log line; `error` is its cause.
    fn log(&self, level: &str, text: &str, error: Option<&BackendError>);
    /// A log line that must not fail the step.
    fn log_raising(&self, level: &str, text: &str) -> Reply;
    /// A Window trace step; tracing never breaks the tray.
    fn note(&self, text: &str);
    /// A "Window:" warning (01 S175).
    fn warn(&self, text: &str);
    /// An uncaught error of a step.
    fn report(&self, error: &BackendError, context: ErrorContext);
    /// Options: Minimize to tray.
    fn minimize_to_tray(&self) -> Reply<bool>;
    /// The one-time "still running" notice is due.
    fn notice_due(&self) -> Reply<bool>;
    fn notice_shown(&self) -> Reply;
    /// `Backend.gremlinActive`, `toggleActiveState()`, `quitRequested`.
    fn gremlin_active(&self) -> Reply<bool>;
    fn toggle_active_state(&self) -> Reply;
    fn quit_requested(&self) -> Reply;
    /// The window went to the tray: unload its pages; false when it could not be told.
    fn enter_tray(&self) -> Reply<bool>;
    /// The window is shown again: load its pages; false when it could not be told.
    fn leave_tray(&self) -> Reply<bool>;
    /// Saves the window's place.
    fn save_window(&self) -> Reply;
    /// A hidden window lets go of its graphics.
    fn release_graphics(&self) -> Reply;
    /// After `activityChanged`, call `system_tray_activity(tray)`.
    fn connect_activity(&self, tray: u64) -> Reply;
    /// The window trace reads "trayed" through `system_tray_get(tray, "trayed")`.
    fn set_tray_reader(&self, tray: u64) -> Reply;
    /// Start with Windows.
    fn startup_module(&self) -> Reply;
    fn startup_state(&self) -> Reply<String>;
    fn startup_set(&self, on: bool) -> Reply<bool>;
    fn startup_open(&self) -> Reply<bool>;
    /// Screen Saver Mode.
    fn ssm_available(&self) -> Reply<bool>;
    fn ssm_enabled(&self) -> Reply<bool>;
    fn ssm_set(&self, on: bool) -> Reply;
    fn ssm_off_now(&self) -> Reply;
    fn ssm_trace(&self, text: &str);
}

/// The backend of a tray made with none: every question answers no, nothing is done.
pub struct Absent;

impl TrayBackend for Absent {
    fn window_type(&self) -> String {
        String::new()
    }
    fn icon_paths(&self) -> Reply<(String, String)> {
        Ok((String::new(), String::new()))
    }
    fn strerror(&self, _code: u32) -> String {
        String::new()
    }
    fn win_error(&self, function: &str, code: u32) -> BackendError {
        BackendError::new(format!("({code}, '{function}')"))
    }
    fn log(&self, _level: &str, _text: &str, _error: Option<&BackendError>) {}
    fn log_raising(&self, _level: &str, _text: &str) -> Reply {
        Ok(())
    }
    fn note(&self, _text: &str) {}
    fn warn(&self, _text: &str) {}
    fn report(&self, _error: &BackendError, _context: ErrorContext) {}
    fn minimize_to_tray(&self) -> Reply<bool> {
        Ok(false)
    }
    fn notice_due(&self) -> Reply<bool> {
        Ok(false)
    }
    fn notice_shown(&self) -> Reply {
        Ok(())
    }
    fn gremlin_active(&self) -> Reply<bool> {
        Ok(false)
    }
    fn toggle_active_state(&self) -> Reply {
        Ok(())
    }
    fn quit_requested(&self) -> Reply {
        Ok(())
    }
    fn enter_tray(&self) -> Reply<bool> {
        Ok(false)
    }
    fn leave_tray(&self) -> Reply<bool> {
        Ok(false)
    }
    fn save_window(&self) -> Reply {
        Ok(())
    }
    fn release_graphics(&self) -> Reply {
        Ok(())
    }
    fn connect_activity(&self, _tray: u64) -> Reply {
        Ok(())
    }
    fn set_tray_reader(&self, _tray: u64) -> Reply {
        Ok(())
    }
    fn startup_module(&self) -> Reply {
        Ok(())
    }
    fn startup_state(&self) -> Reply<String> {
        Ok("off".to_owned())
    }
    fn startup_set(&self, _on: bool) -> Reply<bool> {
        Ok(false)
    }
    fn startup_open(&self) -> Reply<bool> {
        Ok(false)
    }
    fn ssm_available(&self) -> Reply<bool> {
        Ok(false)
    }
    fn ssm_enabled(&self) -> Reply<bool> {
        Ok(false)
    }
    fn ssm_set(&self, _on: bool) -> Reply {
        Ok(())
    }
    fn ssm_off_now(&self) -> Reply {
        Ok(())
    }
    fn ssm_trace(&self, _text: &str) {}
}
