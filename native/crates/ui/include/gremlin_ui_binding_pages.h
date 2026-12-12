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

// Emits the signal `name` of the model (or its subclass) with one text argument directly;
// false when it has none.
bool gremlin_ui_layout_emit_text(ControlLayoutModel& model, const QString& name,
                                 const QString& text);

// The QObject* at `address` (0: none).
QObject* gremlin_ui_layout_pane(std::size_t address);
