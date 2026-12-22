// SPDX-License-Identifier: GPL-3.0-only
// The Qt application of the program (stage J1 group A): the QApplication (Qt6Widgets stays
// in the package, D-RUST-J-TRAY), its names, font and icon, the event loop, the Qt tear-down
// and Qt's message handler. Defined in src/app.cpp; the bridge is src/app_ffi.rs. Every call
// is made on the thread that made the application.
#pragma once
#include <cstddef>
#include "rust/cxx.h"

namespace gremlin_app_shim {

// Makes the QApplication from `args` (the arguments Qt keeps; argv[0] first). Before it,
// inside Qt's own environment: QT_ENABLE_HIGHDPI_SCALING=0 when `windows_scaling_off`, and
// QT_QPA_PLATFORM=`platform` when that is not empty. Its address, or 0 when an application
// exists already.
std::size_t app_create(const rust::Vec<rust::String>& args, bool windows_scaling_off,
                       rust::Str platform);
// `QGuiApplication::platformName()`; "" without an application.
rust::String app_platform_name();
// `QGuiApplication.clipboard().setText(text)` (OSC Server's Copy buttons); false without a
// GUI application. It sets this PC's real clipboard on any platform but off-screen, so a test
// asserts `app_platform_name() == "offscreen"` before calling it.
bool app_clipboard_set_text(rust::Str value);
// Python `initialize_qt`'s Qt part: logging rules, native text, AppUserModelID, window icon,
// names, font, and the icon font file ("" skips it). "" when all took, else the text of what
// failed ("Failed to load BootstrapIcons").
rust::String app_setup(rust::Str app_user_model_id, rust::Str icon_path, rust::Str display_name,
                       rust::Str organization, rust::Str domain, rust::Str name,
                       rust::Str font_family, int font_pixel_size, rust::Str icons_font_path);
// One turn of the event loop without user input (`processEvents(ExcludeUserInputEvents)`):
// repaints, timers and queued calls run, clicks and keys wait. False when the application is
// closing (stop waiting); true and nothing done without an application.
bool app_events_turn();
// `QApplication::exec()`.
int app_exec();
// Asks the event loop to quit once it runs (a queued `quit`).
void app_quit_later();
// A queued `QCoreApplication::exit(0)`: the loop ends without closing the windows first (no
// close question); `aboutToQuit` still comes.
void app_exit_later();
// Every top-level window hides and is destroyed.
void app_hide_and_destroy_windows();
// `sendPostedEvents(nullptr, QEvent::DeferredDelete)`.
void app_send_deferred_deletes();
// `object->deleteLater()` for a QObject at that address; false when it is 0.
bool object_delete_later(std::size_t object);
// Deletes the application made by app_create.
void app_delete();

// Qt's message handler: each message, formatted as Qt writes it to the error stream, goes to
// `sink(text, length)` (UTF-8, no newline). `sink` is called on any thread.
void message_handler_install(std::size_t sink);
// Also sends every warning, critical and fatal message with its QtMsgType to `sink` (an
// `extern "C" fn(int, *const u8, usize)`); 0 stops it. Works while the handler is installed.
void message_recorder_install(std::size_t sink);
void message_handler_remove();
// `qInfo()` with this text, through the installed handler.
void qt_info(rust::Str text);

// The QML engine: a QQmlApplicationEngine with these import paths, `style_qml` as the
// `Gremlin.Style` singleton ("" skips it) and `QDir` search paths given as "prefix=folder". Its
// address, or 0 without an application.
std::size_t engine_create(const rust::Vec<rust::String>& import_paths, rust::Str style_qml,
                          const rust::Vec<rust::String>& search_paths);
// Loads a QML file; the root objects it added (-1: no engine at that address). `errors` gets
// the warnings the load gave, one per line.
int engine_load(std::size_t engine, rust::Str qml_file, rust::String& errors);
// A text context property (Python `setContextProperty(name, str)`).
void engine_set_context_text(std::size_t engine, rust::Str name, rust::Str value);
void engine_set_context_object(std::size_t engine, rust::Str name, std::size_t object);
void open_local_folder(rust::Str folder);
std::size_t engine_root_window(std::size_t engine);

// `QLoggingCategory::setFilterRules(rules)`: newline-separated `category=true|false` rules; it
// replaces the rules set before. The application's own rule is set by `app_setup`; the Trace
// tab's Qt categories call this again with the program's rule first. Window thread.
void qt_logging_rules(rust::Str rules);

// `qputenv`: a variable Qt reads (the C library's environment, which a Rust `set_var` does
// not reach on Windows), set before the application or the engine reads it.
void env_set(rust::Str name, rust::Str value);

// `QStandardPaths::writableLocation(DesktopLocation)`; "" when Qt knows none.
rust::String desktop_location();

// `QStandardPaths::writableLocation(PicturesLocation)`; "" when Qt knows none.
rust::String pictures_location();

// Red debug mode (gremlin/ui/debug_mode.py install): DebugFrame.qml (`qml_file`) is added to
// every QQuickWindow now, when a window gets focus and every 1500 ms. False without a GUI
// application or when it is installed already.
bool debug_frame_install(rust::Str qml_file);

// `QGuiApplication::clipboard().dataChanged` calls `sink` (a `void (*)()`, given as `usize`),
// on the Qt thread; false without a GUI application. Connects each time it is called: call it
// once.
bool clipboard_changed_connect(std::size_t sink);

// Program plugins (15 S8): makes a plugin's window from its QML file with a QQmlComponent, in a
// child context of the engine's root context that sets `plugin` (the bridge QObject at
// `bridge`) and shadows every property the root context holds (read
// from `gremlin_root_context::names()` when the window opens) with null. The window is named `placement_name` (`plugin-<id>`), owns its
// context and the bridge, is shown, and is deleted when it closes; a second call for the same
// name raises the open window (the new bridge is deleted). False when it could not be made:
// `errors` then holds each error with its file and line (also the warnings on success).
bool engine_open_plugin_window(std::size_t engine, rust::Str qml_file, std::size_t bridge,
                               rust::Str placement_name, rust::String& errors);
// `QFile::moveToTrash`: a file or folder to the Recycle Bin; "" when done, else the reason.
rust::String file_move_to_trash(rust::Str path);

}
