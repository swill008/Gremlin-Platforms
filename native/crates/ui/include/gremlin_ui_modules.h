// SPDX-License-Identifier: GPL-3.0-only
// Direct delivery of the program's notices to the module models (src/module_model.rs);
// defined in src/module_model_live.cpp.
#pragma once

#include <QtCore/QString>
#include <cstdint>

class ModuleListModel;
class DriverInputModel;
class ModuleFileWatch;

// Lists a model so notices can reach it at once.
void gremlin_ui_modules_register_home(const ModuleListModel& model, uint64_t id);
void gremlin_ui_modules_register_input(const DriverInputModel& model, uint64_t id);
void gremlin_ui_modules_register_watch(const ModuleFileWatch& model, uint64_t id);

// The Home model's window can be seen (01 S207); `_gone` forgets a model that ended.
bool gremlin_ui_modules_home_seen(uint64_t id);
void gremlin_ui_modules_home_gone(uint64_t id);

// Throws a JavaScript error into the QML call running the model's slot.
void gremlin_ui_modules_throw(const ModuleListModel& model);

// Forgets every listed model (they get no more notices).
void gremlin_ui_modules_clear();

// A text box of this program has the keyboard focus (`module_model._typing_in_a_text_box`):
// the focus object is a QQuickTextInput or QQuickTextEdit. False off the GUI application.
bool gremlin_ui_modules_typing();

// Calls `_gremlinNotice(kind, a, b, n)` on every listed model of class `cls` (0 Home cards,
// 1 Configure Module list, 2 module file watch), now, as a Python signal handler ran. False
// (nothing called) when the calling thread is not the models' thread.
bool gremlin_ui_modules_deliver(int32_t cls, const QString& kind, const QString& a,
                                const QString& b, double n);
