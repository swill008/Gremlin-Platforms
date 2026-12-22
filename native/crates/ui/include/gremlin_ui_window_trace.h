// SPDX-License-Identifier: GPL-3.0-only
// MH-WIN: the unused-QML-memory release and the window trace, their Qt parts; defined in
// src/window_trace.cpp, called from src/window_trace_model.rs. Objects cross as addresses.
// Main (Qt) thread only.
#pragma once

#include <cstdint>

#include <QtCore/QString>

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
// then the component cache trim, raises the Memory row's "release" event
// (`gremlin_ui_mem_event`, Rust), and is true.
bool gremlin_ui_mr_release(uint64_t engine);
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

// ---- Memory while hidden to the tray (01 S87, S199; was gremlin/ui/tray_memory.py) -------

// The window was hidden to the tray: calls its `enterTray` (its pages unload), then
// `delay_ms` later gremlin_ui_tray_release. False (nothing queued) when the window could not
// be told. `engine` may be 0. A window or engine gone by then is reported to the host
// (`gremlin_ui_wp_deleted`), named by `window_type` or `engine_type`.
bool gremlin_ui_tray_enter(uint64_t window, uint64_t engine, int32_t delay_ms,
                           const QString& window_type, const QString& engine_type);
// The window is shown again: calls its `leaveTray`. False when it could not be told.
bool gremlin_ui_tray_leave(uint64_t window);
// Drops what a hidden window does not need (release_unused, the window's graphics, the
// working set) and raises the Memory row's "tray-in" event; notes "tray: release skipped"
// instead while the window is visible or the program closes.
void gremlin_ui_tray_release(uint64_t window, uint64_t engine);
// Lets Windows take back the process's unused memory pages (nothing off Windows).
void gremlin_ui_trim_working_set();
// A hidden QQuickWindow lets go of its scene graph and graphics.
void gremlin_ui_release_hidden_graphics(uint64_t window);
