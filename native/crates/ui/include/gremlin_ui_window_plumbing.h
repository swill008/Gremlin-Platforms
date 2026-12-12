// SPDX-License-Identifier: GPL-3.0-only
// H26 window plumbing (screen 26): the Qt and native parts of the program's window helpers;
// defined in src/window_plumbing.cpp, reached from Python through
// src/window_plumbing_python.rs. Objects cross as addresses (shiboken6.getCppPointer).
// Main (Qt) thread only.
#pragma once

#include <cstdint>

#include <QtCore/QString>

// ---- Title bars (01 S57; was gremlin/ui/window_titles.py TitleBars) ----------------------

// A new TitleBars owned by the application `app` (a QObject child, as Python's was). With
// `watch_shown` it is the application's event filter: every QWindow shown is watched. With
// `native` the bar's text is written with SetWindowTextW (Windows only); without, it is only
// kept (title_bars_last), which is what tests use. Returns its QObject address.
uint64_t gremlin_ui_title_bars_new(uint64_t app, const QString& program, bool native,
                                   bool watch_shown);
// Watches `window` (a QWindow address) and writes its bar now.
void gremlin_ui_title_bars_watch(uint64_t bars, uint64_t window);
// The last text written ("" before any).
QString gremlin_ui_title_bars_last(uint64_t bars);

// ---- Unused QML memory (01 S199; was gremlin/ui/memory_release.py) ------------------------

class MemoryRelease;

// The engine's MemoryRelease; when it has none, a new one: a child of the QQmlEngine at
// `engine` named "gremlinMemoryRelease", with one single-shot timer of `delay_ms` that calls
// its `_run`. Its address.
uint64_t gremlin_ui_mr_expose(uint64_t engine, int32_t delay_ms);
// The address of its parent (the engine), 0 when none.
uint64_t gremlin_ui_mr_engine(const MemoryRelease& release);
// The timer: (re)start, stop, running.
void gremlin_ui_mr_start(const MemoryRelease& release);
void gremlin_ui_mr_stop(const MemoryRelease& release);
bool gremlin_ui_mr_pending(const MemoryRelease& release);
// The engine's MemoryRelease (its address), 0 before one was attached.
uint64_t gremlin_ui_mr_of(uint64_t engine);
// release_unused(engine): false with no engine or while the program closes; else stops the
// engine's waiting timer, runs the JavaScript garbage collection, then `collect` (Python's),
// then the component cache trim, and is true.
bool gremlin_ui_mr_release(uint64_t engine);
// ---- Memory while hidden to the tray (01 S87, S199; was gremlin/ui/tray_memory.py) -------

// The window was hidden to the tray: calls its `enterTray` (its pages unload), then
// `delay_ms` later gremlin_ui_tray_release. False (nothing queued) when the window could not
// be told. `engine` may be 0. A window or engine gone by then raises Python's RuntimeError
// into sys.excepthook, named by its Python type (`window_type`, `engine_type`).
bool gremlin_ui_tray_enter(uint64_t window, uint64_t engine, int32_t delay_ms,
                           const QString& window_type, const QString& engine_type);
// The window is shown again: calls its `leaveTray`. False when it could not be told.
bool gremlin_ui_tray_leave(uint64_t window);
// Drops what a hidden window does not need (release_unused, the window's graphics, the
// working set); notes "tray: release skipped" instead while the window is visible or the
// program closes.
void gremlin_ui_tray_release(uint64_t window, uint64_t engine);
// Lets Windows take back the process's unused memory pages (nothing off Windows).
void gremlin_ui_trim_working_set();
// A hidden QQuickWindow lets go of its scene graph and graphics.
void gremlin_ui_release_hidden_graphics(uint64_t window);

// ---- Window tracing (01 S175-S178; was gremlin/ui/window_trace.py WindowTrace) ------------

class WindowTrace;

// The one WindowTrace (made on first use, parentless, with its settle and active timers).
uint64_t gremlin_ui_wt_bridge();
// Connects the main window's taps (window and application signals, the page's `trayed`
// notify) to the bridge's slots; the window and engine are kept as guarded pointers.
void gremlin_ui_wt_attach(uint64_t window, uint64_t engine);
// The main window's state now as JSON (WindowRead's fields), "null" when not attached,
// "\"gone\"" when it was destroyed after attaching.
QString gremlin_ui_wt_read();
// `uiState.currentRoom` and `currentTab` as a JSON pair of texts, "null" when unreadable.
QString gremlin_ui_wt_ui_state();
// Timer 0 (settle, 500 ms) or 1 (active gap): start (`ms` < 0: its own interval) / running.
void gremlin_ui_wt_timer_start(int32_t which, int32_t ms);
bool gremlin_ui_wt_timer_active(int32_t which);

// ---- The control API's window calls (13 S18, S25-S29; was gremlin/ui/control_windows.py) -

// The application's QQuickWindows as JSON [{"id", "title", "visible"}] (top-level order);
// ids stay valid until the next call.
QString gremlin_ui_cw_windows();
// Whether window `id` is the QQmlApplicationEngine's first root object (the main window).
bool gremlin_ui_cw_is_main(int32_t id);
// Its title / whether it is shown.
QString gremlin_ui_cw_title(int32_t id);
bool gremlin_ui_cw_visible(int32_t id);
// window.close: QWindow::close(); then whether it is still shown.
bool gremlin_ui_cw_close(int32_t id);
// The window's shown item tree from its root item (content plus overlay), as JSON nodes
// {id, classes, objectName, text, readOnly, checkable, checked, enabled, placeholder,
// children}; item ids stay valid until the next call.
QString gremlin_ui_cw_items(int32_t window);
// Holds item `id` for a queued click (ids from a later read do not change it); its handle.
int32_t gremlin_ui_cw_hold(int32_t id);
// A click as the user's (click() on a Controls button, else a press and release at its
// centre) on a held item, which is then let go. False when the item is gone.
bool gremlin_ui_cw_click(int32_t held);
// window.type's steps on field `id`: its text (null when not a string), select all and type
// `text` as key presses (Delete for ""), put `text` back as the text, editingFinished (when
// it has it), Enter to the spin box around it.
QString gremlin_ui_cw_field_text(int32_t id);
void gremlin_ui_cw_type_keys(int32_t id, const QString& text);
void gremlin_ui_cw_set_text(int32_t id, const QString& text);
void gremlin_ui_cw_finish(int32_t id, bool in_spin_box);
// window.screenshot: the folder `QFileInfo(path).absoluteDir()` as "1<path>" when it exists,
// "0<path>" when not.
QString gremlin_ui_cw_folder(const QString& path);
// grabWindow() and save: "null" (an empty picture), "nosave", or "<width>x<height>".
QString gremlin_ui_cw_grab(int32_t window, const QString& path);

// ---- Leaving a text box (01 S134; was gremlin/ui/leave_text.py LeaveTextFilter) -----------

// Installs the application-wide filter on the application at `app` (owned by it, as
// Python's was); its QObject address. Esc or a press outside the text box being typed in
// leaves it, keeping what was typed; see src/window_plumbing.cpp for the exact rules.
uint64_t gremlin_ui_leave_text_install(uint64_t app);

// Sets the engine's root context property `name` to the QObject at `object`.
void gremlin_ui_set_context_property(uint64_t engine, const QString& name, uint64_t object);
