// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the binding pages' objects (src/binding_catalog.rs,
// src/control_layout_model.rs); defined in src/binding_pages.cpp.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>
#include <cstddef>

class EditLock;
class ControlLayoutModel;

bool gremlin_ui_edit_lock_follow(EditLock& lock, std::size_t owner);

// A new parentless ControlLayoutModel; the caller owns it.
ControlLayoutModel* gremlin_ui_new_control_layout_model();

// Emits the argument-less signal `name` of the model (or its subclass) directly; false when
// it has none.
bool gremlin_ui_layout_emit(ControlLayoutModel& model, const QString& name);

// Lists a page model (any subclass of the base) so the program's notices reach it.
void gremlin_ui_layout_register(const ControlLayoutModel& model);
/// The same list, for the OSC page (one declaration per bridge).
void gremlin_ui_osc_layout_register(const ControlLayoutModel& model);

// Calls `_onNotice(what, first, second)` on every listed model: at once when the caller is
// the model's thread, queued from any other. A model without that method is skipped.
void gremlin_ui_layout_deliver(const QString& what, const QString& first, const QString& second);

// The QObject* at `address` (0: none).
QObject* gremlin_ui_layout_pane(std::size_t address);
