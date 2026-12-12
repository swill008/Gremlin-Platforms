// SPDX-License-Identifier: GPL-3.0-only
// Factory, object handles and direct delivery for UIState (src/ui_state_model.rs); defined in
// src/ui_state.cpp.
#pragma once

#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

class UIState;

// A new UIState owned by the QObject at `parent` (0: none).
UIState* gremlin_ui_new_ui_state(std::size_t parent);

// Lists a UIState so Python's signals reach it now.
void gremlin_ui_ui_state_register(const UIState& state);

// Calls the slot for `kind` (0 device change event, 1 profile changed) on every listed UIState,
// as the Python connections did (queued from another thread, direct in the model's own).
void gremlin_ui_ui_state_deliver(int kind);

// Calls a UIState slot by number (0 setCurrentDevice, 1 setCurrentInput, 2 clearKeyboardInput,
// 3 setCurrentMode, 4 setCurrentTab, 5 setCurrentRoom) on the UIState at `address`, now.
void gremlin_ui_ui_state_call(std::size_t address, int slot, const QString& text, int index,
                              std::size_t object);

// A QObject by address, kept as a guarded pointer: a handle, 0 for none.
std::uint64_t gremlin_ui_keep_object(std::size_t address);
// The kept object as a QVariant holding a QObject* (null when it was deleted).
QVariant gremlin_ui_kept_variant(std::uint64_t handle);
// The address of the QObject a QVariant holds (0 when none).
std::size_t gremlin_ui_variant_object(const QVariant& value);
// The `fields` property of the InputIdentifier at `address` (empty when it has none).
QStringList gremlin_ui_object_fields(std::size_t address);
// A new parentless InputIdentifier the QML engine frees when nothing uses it, as a QVariant.
QVariant gremlin_ui_fresh_identifier();
