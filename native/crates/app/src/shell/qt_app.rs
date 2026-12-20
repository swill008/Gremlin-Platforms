// SPDX-License-Identifier: GPL-3.0-only

//! The shell's Qt side over `ui_shim` (feature `qt`): the application, its names and font,
//! the tear-down steps and `logs/qt.log` (Python `JoystickGremlinApp.initialize_qt`,
//! `release_qt`, `gremlin.qt_log.install`; D-RUST-J-TRAY: Qt6Widgets stays in the package).
//!
//! The QML engine and the windows belong to the screens; the shell holds the engine's
//! address only to queue its deletion at the right step of the tear-down.

use std::path::Path;
use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_ui_shim::app_ffi::{self, app_shim};

use super::qt_log;
use super::quit::QtRelease;
use super::startup::AppIdentity;

/// The program's Qt application. One per process, on the main thread.
pub(crate) struct QtApplication {
    /// The QML engine, queued for deletion at its step of the tear-down (0: none).
    engine: usize,
}

impl QtApplication {
    /// Makes the application from the arguments Qt keeps. The pre-read of the display
    /// scaling option and a platform for tests go into Qt's own environment (a Rust
    /// `set_var` does not reach it). None when an application exists already.
    pub(crate) fn create(
        args: &[String],
        windows_scaling_off: bool,
        platform: Option<&str>,
    ) -> Option<QtApplication> {
        let args = args.to_vec();
        let made = app_shim::app_create(&args, windows_scaling_off, platform.unwrap_or(""));
        (made != 0).then_some(QtApplication { engine: 0 })
    }

    /// `QGuiApplication::platformName()`.
    pub(crate) fn platform_name(&self) -> String {
        app_shim::app_platform_name()
    }

    /// Names, icon, font and native text (Python `initialize_qt`). `Err` names what failed
    /// (the icon font); the rest is set.
    pub(crate) fn setup(
        &self,
        identity: &AppIdentity,
        version: &str,
        icon_path: &Path,
        icons_font_path: &Path,
        font_pixel_size: i32,
    ) -> Result<(), String> {
        let failed = app_shim::app_setup(
            identity.app_user_model_id,
            &icon_path.to_string_lossy(),
            &identity.display_name(version),
            identity.organization,
            identity.domain,
            identity.name,
            identity.font_family,
            font_pixel_size,
            &icons_font_path.to_string_lossy(),
        );
        if failed.is_empty() {
            Ok(())
        } else {
            Err(failed)
        }
    }

    /// The engine to delete at the tear-down (a `QQmlEngine*` as an address).
    pub(crate) fn set_engine(&mut self, engine: usize) {
        self.engine = engine;
    }

    /// Runs the event loop until the program quits (`QApplication::exec`).
    pub(crate) fn exec(&mut self) -> i32 {
        app_shim::app_exec()
    }
}

impl QtRelease for QtApplication {
    fn hide_and_destroy_windows(&mut self) {
        app_shim::app_hide_and_destroy_windows();
    }

    fn delete_engine_later(&mut self) {
        if self.engine != 0 {
            app_shim::object_delete_later(std::mem::take(&mut self.engine));
        }
    }

    fn send_deferred_deletes(&mut self) {
        app_shim::app_send_deferred_deletes();
    }

    fn shutdown_application(&mut self) {
        app_shim::app_delete();
    }
}

/// Starts `folder/qt.log`: the error stream goes into the capture, Qt's messages are written
/// to it, and the marker line goes through Qt's own message path, so a log with no marker
/// after a start means the capture is broken (01 S101). Err when the stream can't be moved;
/// nothing changes then and Qt keeps writing where it did.
pub(crate) fn install_qt_log(folder: &Path, clock: Arc<dyn Clock>) -> Result<(), String> {
    qt_log::install(folder, clock)?;
    app_ffi::install_message_handler(Box::new(qt_log::write_to_error_stream));
    // `window.errors`: the warnings and criticals, kept in memory (a bounded ring).
    app_ffi::install_message_recorder(Box::new(gremlin_ui::window_plumbing::tools::record_message));
    app_shim::qt_info(qt_log::MARKER);
    Ok(())
}

/// Stops the capture: the handler goes, the error stream is given back and the file closes.
pub(crate) fn uninstall_qt_log() {
    app_ffi::remove_message_handler();
    qt_log::uninstall();
}

#[cfg(test)]
mod tests;
