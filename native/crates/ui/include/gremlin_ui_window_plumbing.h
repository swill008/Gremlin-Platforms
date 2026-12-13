// SPDX-License-Identifier: GPL-3.0-only
// H26 window plumbing (screen 26): the Qt and native parts of the program's window helpers;
// defined in src/window_plumbing.cpp, reached from Python through
// src/window_plumbing_python.rs. Objects cross as addresses (shiboken6.getCppPointer).
// Main (Qt) thread only.
#pragma once

#include <cstdint>

#include <QtCore/QString>

#include "gremlin_ui_window_trace.h"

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

// ---- Leaving a text box: see gremlin_ui_leave_text.h ------------------------------------

#include "gremlin_ui_leave_text.h"

// Sets the engine's root context property `name` to the QObject at `object`.
void gremlin_ui_set_context_property(uint64_t engine, const QString& name, uint64_t object);
