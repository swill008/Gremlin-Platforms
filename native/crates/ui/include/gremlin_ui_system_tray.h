// SPDX-License-Identifier: GPL-3.0-only
// The system tray (01 S63, S73, S85, S87, S173-S176, S194; was gremlin/ui/system_tray.py):
// the Win32 tray window, icon and menu, the main window's event filter and the native show
// filter. Defined in src/system_tray.cpp; the flow is the SystemTray object
// (src/system_tray.rs), the rules src/window_plumbing/tray.rs. Main (Qt) thread only.
//
// A "glue" is the C++ half of one SystemTray (a QObject child of it). With `native` it
// makes the real tray window and icon; without, every tray call is recorded instead
// (gremlin_ui_st_calls) and nothing reaches Windows: what tests use. The main window's own
// state is read for real either way.
#pragma once

#include <cstdint>

#include <QtCore/QString>

class SystemTray;

// A new SystemTray for the QWindow at `window`, with its glue; runs its start-up (the
// pending backend set by Rust). Its address.
uint64_t gremlin_ui_st_new(uint64_t window, bool native);
// Whether `tray` is a live SystemTray made by gremlin_ui_st_new.
bool gremlin_ui_st_alive(uint64_t tray);

// ---- Called by the flow (glue address) ---------------------------------------------------

// Icons, the two registered messages, the window class and the tray window. "" when made,
// else "<function>\t<Windows error>" of the first call that failed (what was made stays,
// for gremlin_ui_st_release).
QString gremlin_ui_st_create(uint64_t glue, const QString& idle_icon, const QString& active_icon);
// Registers for the display power reports; the handle (0: refused), and the Windows error.
uint64_t gremlin_ui_st_register_display(uint64_t glue);
uint32_t gremlin_ui_st_last_error(uint64_t glue);
// Unregisters them when registered.
void gremlin_ui_st_unregister_display(uint64_t glue);
// NIM_ADD then NIM_SETVERSION: "" when both took, else "Shell_NotifyIcon\t<error>".
QString gremlin_ui_st_add_icon(uint64_t glue, bool active);
// NIM_MODIFY of the icon / a balloon (NIF_INFO); failures are dropped.
void gremlin_ui_st_set_icon(uint64_t glue, bool active);
void gremlin_ui_st_balloon(uint64_t glue, bool active, const QString& title, const QString& text);
// NIM_DELETE; failures are dropped.
void gremlin_ui_st_delete_icon(uint64_t glue);
// The popup menu at (x, y): `items` is JSON [[flags, id, text], ...]; TrackPopupMenu runs
// its own loop and the pick comes back as WM_COMMAND.
void gremlin_ui_st_show_menu(uint64_t glue, const QString& items, int32_t x, int32_t y);
// The registered message numbers (0 before created).
uint32_t gremlin_ui_st_taskbar_created(uint64_t glue);
uint32_t gremlin_ui_st_quit_request(uint64_t glue);

// The main window: connects its visibilityChanged to the tray / installs the event filter
// (Close, Expose) and the application's native filter, and turns Qt's automatic quit off
// (a window in the tray leaves no visible window; 01 S85) until the tray is released.
void gremlin_ui_st_watch_visibility(uint64_t glue);
void gremlin_ui_st_install_filters(uint64_t glue);
// Its state; -1 when the window is gone.
int32_t gremlin_ui_st_visibility(uint64_t glue);
int32_t gremlin_ui_st_is_visible(uint64_t glue);
// 1 when the window's own states hold Maximized (also while hidden), 0 when not; -1 when gone.
int32_t gremlin_ui_st_placed_maximized(uint64_t glue);
// setVisibility / hide / raise / requestActivate; false when the window is gone.
bool gremlin_ui_st_set_visibility(uint64_t glue, int32_t mode);
bool gremlin_ui_st_hide(uint64_t glue);
bool gremlin_ui_st_raise(uint64_t glue);
bool gremlin_ui_st_request_activate(uint64_t glue);
// Its Windows handle now (0 off the windows platform), also kept for the native filter.
uint64_t gremlin_ui_st_refresh_main_hwnd(uint64_t glue);
// (shown, minimized) as Windows has it: bit 0 shown, bit 1 minimized; -1 when no handle
// (or Windows could not say), for Qt's own state.
int32_t gremlin_ui_st_native_state(uint64_t glue, uint64_t hwnd);
// QMetaObject::invokeMethod(window, "toggleRun"): 1 called, 0 not, -1 window gone.
int32_t gremlin_ui_st_invoke_toggle_run(uint64_t glue);
// Calls the tray's `_later(which, arg)` from the event loop (a zero timer on the tray).
void gremlin_ui_st_later(uint64_t glue, int32_t which, const QString& arg);

// ---- Entry points (tray address; nothing when it is not alive) ---------------------

// Takes the native filter away, unregisters the display reports, destroys the tray window
// (its WM_DESTROY takes the icon away), the class and the icons.
void gremlin_ui_st_release(uint64_t tray);
// A message to the tray window as Windows would send it: `handled` false when the window
// is gone or the message is not the tray's (DefWindowProc).
int64_t gremlin_ui_st_dispatch(uint64_t tray, uint32_t message, uint64_t wparam, int64_t lparam,
                               bool& handled);
// The native filter on a MSG made of these (and a WINDOWPOS with `pos_flags` when the
// message is WM_WINDOWPOSCHANGED and `pos_flags` >= 0): whether it took the message.
bool gremlin_ui_st_filter(uint64_t tray, uint64_t hwnd, uint32_t message, uint64_t wparam,
                          int64_t pos_flags);
// Backend.activityChanged.
void gremlin_ui_st_activity(uint64_t tray);
// An X close (spontaneous or not) through the window's event filter: whether it was taken.
bool gremlin_ui_st_close_event(uint64_t tray, bool spontaneous);
// restore_window(cause) / show_balloon(title, text).
void gremlin_ui_st_restore(uint64_t tray, const QString& cause);
void gremlin_ui_st_show_balloon(uint64_t tray, const QString& title, const QString& text);
// NIM_MODIFY of the icon's tool tip only (01 S264: "Your files need updating." while the update
// window waits); the icon, the menu and the state stay as they are.
void gremlin_ui_st_set_tip(uint64_t tray, const QString& tip);
// A state value of the tray (see SystemTray::_get) or of its glue: "calls" (JSON list of the
// recorded tray calls), "main_hwnd", "auto_quit" (1 while Qt would still quit by itself).
int64_t gremlin_ui_st_get(uint64_t tray, const QString& key);
QString gremlin_ui_st_calls(uint64_t tray);
// Tests: a fake knob of the glue ("main_hwnd", "native_state" (bits, -1 none),
// "display_handle", "last_error", "fail_create", "fail_add" (the next add only), "clear_calls") or of the tray
// ("icon_present", "trayed"). With `tray` 0: "display_handle", "last_error", "fail_create"
// and "fail_add" for the next tray made (once).
void gremlin_ui_st_poke(uint64_t tray, const QString& key, int64_t value);
