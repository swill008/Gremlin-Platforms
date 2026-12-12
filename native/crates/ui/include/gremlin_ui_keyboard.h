// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of the program's key events and unsaved-layout notices to the Keyboard page
// models (src/keyboard_layout_model.rs); defined in src/keyboard_layout_model.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class KeyboardLayoutModel;

// Lists a model so events can reach it at once.
void gremlin_ui_keyboard_register(const KeyboardLayoutModel& model);

// Calls the model slot for `kind` (0 key press or release, 1 unsaved layout dropped or
// replaced) on every listed model, now, as a Python signal handler ran. False (nothing
// called) when the calling thread is not the models' thread.
bool gremlin_ui_keyboard_deliver(int32_t kind, int64_t ident, bool pressed, bool synthetic);

// Calls the model slot `onNotice(name, a, b)` (the program's change notices: `_on_profile`,
// `_on_mode_renamed`, `_on_mode_deleted`, `_on_cant_send`) on every listed model, now. False
// when the calling thread is not the models' thread.
bool gremlin_ui_keyboard_notice(const QString& name, const QString& a, const QString& b);
