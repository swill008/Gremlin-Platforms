// SPDX-License-Identifier: GPL-3.0-only
// Helpers for the Logical Device page's object (src/logical_layout_model.rs); defined in
// src/logical_layout_model.cpp.
#pragma once

#include <QtCore/QString>
#include <cstddef>

// Emits the signal `name` (one QString argument) of the QObject at `address`, directly; false
// when it has none.
bool gremlin_ui_logical_emit_text(std::size_t address, const QString& name, const QString& text);

// Calls the slot `name` (0, 1 or 2 QString arguments) of the QObject at `address`, directly; false
// when there is no such object or slot.
bool gremlin_ui_logical_invoke(std::size_t address, const QString& name, const QString& a,
                               const QString& b, int count);

// Starts the page's 33 ms single-shot axis timer (made on first use, a child of the object); its
// timeout calls the object's `axisTimerFired()` directly.
void gremlin_ui_logical_start_axis_timer(std::size_t address);
