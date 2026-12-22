// SPDX-License-Identifier: GPL-3.0-only

//! The bridge to `src/app.cpp`: the program's Qt application (stage J1 group A).
//!
//! [`install_message_handler`] is the safe way to Qt's message handler: the handler formats
//! each message the way Qt writes it to the error stream and calls the closure. Everything
//! else is the bridge's plain functions; all of them are for the thread that made the
//! application.

use std::sync::{Mutex, PoisonError};

#[cxx_qt::bridge(namespace = "gremlin_app_shim")]
pub mod app_shim {
    unsafe extern "C++" {
        include!("gremlin_app_shim.h");

        /// Makes the QApplication; 0 when one exists. `windows_scaling_off` puts
        /// `QT_ENABLE_HIGHDPI_SCALING=0` and a non-empty `platform` puts `QT_QPA_PLATFORM`
        /// into Qt's own environment first (the C library's, which a Rust `set_var` does not
        /// reach on Windows).
        fn app_create(args: &Vec<String>, windows_scaling_off: bool, platform: &str) -> usize;
        /// `QGuiApplication::platformName()`, "" without an application.
        fn app_platform_name() -> String;
        /// `QGuiApplication.clipboard().setText(text)` (OSC Server's Copy buttons); false
        /// without a GUI application. Real clipboard unless the platform is off-screen: tests
        /// assert `app_platform_name() == "offscreen"` first.
        fn app_clipboard_set_text(value: &str) -> bool;
        /// Names, icon, font, native text and the icon font; "" when all took.
        #[allow(clippy::too_many_arguments)]
        fn app_setup(
            app_user_model_id: &str,
            icon_path: &str,
            display_name: &str,
            organization: &str,
            domain: &str,
            name: &str,
            font_family: &str,
            font_pixel_size: i32,
            icons_font_path: &str,
        ) -> String;
        /// One turn of the event loop without user input (`processEvents(
        /// ExcludeUserInputEvents)`), for the Device Library's background steps (10 section 6:
        /// the window repaints, user input waits). False: the application is closing.
        fn app_events_turn() -> bool;
        /// `QApplication::exec()`.
        fn app_exec() -> i32;
        /// A queued `quit`, for a loop that has not started.
        fn app_quit_later();
        /// A queued `QCoreApplication::exit(0)`: the event loop ends without asking the windows
        /// to close (no QML close question); `aboutToQuit` and the ordered quit still run. The
        /// control API's `program.exit` (13), which has checked unsaved changes itself.
        fn app_exit_later();
        /// Every top-level window hides and is destroyed.
        fn app_hide_and_destroy_windows();
        /// The deferred deletes (`deleteLater`) are done now.
        fn app_send_deferred_deletes();
        /// `deleteLater()` on the QObject at that address; false for 0.
        fn object_delete_later(object: usize) -> bool;
        /// Deletes the application.
        fn app_delete();
        /// Installs the message handler; `sink` is an `extern "C" fn(*const u8, usize)`.
        fn message_handler_install(sink: usize);
        /// Also sends each warning, critical and fatal message with its `QtMsgType` to `sink`
        /// (an `extern "C" fn(i32, *const u8, usize)`); 0 stops it.
        fn message_recorder_install(sink: usize);
        /// Takes the handler away again.
        fn message_handler_remove();
        /// `qInfo()` with this text.
        fn qt_info(text: &str);
        /// A QML engine with these import paths, `style_qml` as the `Gremlin.Style`
        /// singleton ("" skips it) and the `QDir` search paths ("prefix=folder"); its address,
        /// 0 without an application.
        fn engine_create(
            import_paths: &Vec<String>,
            style_qml: &str,
            search_paths: &Vec<String>,
        ) -> usize;
        /// Loads a QML file: the root objects it added (-1: no engine), its warnings in
        /// `errors` (one per line).
        fn engine_load(engine: usize, qml_file: &str, errors: &mut String) -> i32;
        /// A text context property on the engine's root context.
        fn engine_set_context_text(engine: usize, name: &str, value: &str);
        /// MAIN-HOSTS: a QObject (by address) as a context property on the engine's root
        /// context (`backend`, `uiState`).
        fn engine_set_context_object(engine: usize, name: &str, object: usize);
        /// MAIN-HOSTS: the engine's first root object that is a window (the main window), 0
        /// for none.
        fn engine_root_window(engine: usize) -> usize;
        /// MAIN-HOSTS: `QDesktopServices::openUrl(QUrl::fromLocalFile(folder))`.
        fn open_local_folder(folder: &str);
        /// `QLoggingCategory::setFilterRules(rules)`: newline-separated `category=true|false`
        /// rules, replacing those set before (the Trace tab's Qt categories; window thread).
        fn qt_logging_rules(rules: &str);
        /// `qputenv`: a variable Qt reads, in the C library's environment.
        fn env_set(name: &str, value: &str);
        /// `QStandardPaths::writableLocation(DesktopLocation)`; "" when Qt knows none.
        fn desktop_location() -> String;
        /// `QStandardPaths::writableLocation(PicturesLocation)`; "" when Qt knows none.
        fn pictures_location() -> String;
        /// Red debug mode: adds `DebugFrame.qml` (`qml_file`) to every QQuickWindow now, when a
        /// window gets focus and every 1500 ms; false without a
        /// GUI application or when already installed. Each window gets one frame, named
        /// `gremlinDebugFrame`, over everything in it.
        fn debug_frame_install(qml_file: &str) -> bool;
        /// `QClipboard::dataChanged` calls `sink` (an `extern "C" fn()`), on the Qt thread;
        /// false without a GUI application.
        fn clipboard_changed_connect(sink: usize) -> bool;
        /// Program plugins (15 S8): a plugin's window from its QML file, in a child context
        /// with `plugin` = the bridge at `bridge` and the program's own context objects
        /// shadowed with null; named `placement_name`; it owns the bridge. False when it could
        /// not be made: `errors` names each error's file and line (warnings also on success).
        fn engine_open_plugin_window(
            engine: usize,
            qml_file: &str,
            bridge: usize,
            placement_name: &str,
            errors: &mut String,
        ) -> bool;
        /// `QFile::moveToTrash`: a file or folder to the Recycle Bin; "" when done.
        fn file_move_to_trash(path: &str) -> String;
    }
}

type Callback = Box<dyn Fn(&str) + Send + Sync>;

/// What the handler calls; one at a time.
static CALLBACK: Mutex<Option<Callback>> = Mutex::new(None);

/// What the C++ handler calls with each message: UTF-8 bytes, no newline.
unsafe extern "C" fn trampoline(text: *const u8, len: usize) {
    if text.is_null() {
        return;
    }
    // SAFETY: the handler passes `len` readable bytes that live through this call.
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    let message = String::from_utf8_lossy(bytes);
    if let Some(callback) = CALLBACK
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        callback(&message);
    }
}

/// Sends every Qt message (formatted as Qt writes it to the error stream, no newline) to
/// `callback`, on whichever thread Qt wrote it. Replaces an earlier callback.
pub fn install_message_handler(callback: Callback) {
    *CALLBACK.lock().unwrap_or_else(PoisonError::into_inner) = Some(callback);
    app_shim::message_handler_install(trampoline as *const () as usize);
}

/// Takes the message handler and its callback away.
pub fn remove_message_handler() {
    app_shim::message_handler_remove();
    *CALLBACK.lock().unwrap_or_else(PoisonError::into_inner) = None;
    *RECORDER.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

type Recorder = Box<dyn Fn(i32, &str) + Send + Sync>;

/// What the handler calls with each warning, critical and fatal message and its Qt level.
static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// What the C++ handler calls with a message and its `QtMsgType`: UTF-8 bytes, no newline.
unsafe extern "C" fn recorder_trampoline(level: i32, text: *const u8, len: usize) {
    if text.is_null() {
        return;
    }
    // SAFETY: the handler passes `len` readable bytes that live through this call.
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    let message = String::from_utf8_lossy(bytes);
    if let Some(callback) = RECORDER
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
    {
        callback(level, &message);
    }
}

/// Sends every Qt warning, critical and fatal message with its level (`QtMsgType`: 1, 2, 3) to
/// `callback`, on whichever thread Qt wrote it; the handler must be installed too.
pub fn install_message_recorder(callback: Recorder) {
    *RECORDER.lock().unwrap_or_else(PoisonError::into_inner) = Some(callback);
    app_shim::message_recorder_install(recorder_trampoline as *const () as usize);
}

/// What the clipboard's change calls.
static CLIPBOARD_CALLBACK: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> =
    std::sync::OnceLock::new();

/// What the C++ connection calls (the Qt thread).
unsafe extern "C" fn clipboard_trampoline() {
    if let Some(callback) = CLIPBOARD_CALLBACK.get() {
        callback();
    }
}

/// Calls `callback` on the Qt thread each time the clipboard's data changes
/// (`QClipboard::dataChanged`). Once per program: false when it was set before or when there
/// is no GUI application.
pub fn clipboard_on_change(callback: Box<dyn Fn() + Send + Sync>) -> bool {
    if CLIPBOARD_CALLBACK.set(callback).is_err() {
        return false;
    }
    app_shim::clipboard_changed_connect(clipboard_trampoline as *const () as usize)
}

#[cfg(test)]
mod debug_frame_tests;
#[cfg(test)]
pub(crate) mod test_app;
#[cfg(test)]
mod tests;
