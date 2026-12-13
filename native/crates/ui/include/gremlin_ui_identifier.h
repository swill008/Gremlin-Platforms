// SPDX-License-Identifier: GPL-3.0-only
// Factory and direct delivery for InputIdentifier (src/input_identifier_model.rs); defined in
// src/input_identifier.cpp.
#pragma once

#include <QtCore/QString>
#include <QtCore/QStringList>
#include <cstddef>

class InputIdentifier;

// A new InputIdentifier owned by the QObject at `parent` (0: none, the caller owns it).
InputIdentifier* gremlin_ui_new_identifier(std::size_t parent);

// Lists an identifier so `gremlin_ui_identifiers_names_changed` reaches it.
void gremlin_ui_identifier_register(const InputIdentifier& identifier);

// Sends `changed` to every listed identifier now, in the calling thread (a Python
// `signal.deviceNamesChanged` handler ran).
void gremlin_ui_identifiers_names_changed();

// A failed property read: warns as PySide did and throws `message` into the QML binding
// that is reading `property` of `identifier`.
void gremlin_ui_identifier_raise(const InputIdentifier& identifier, const QString& property,
                                 const QString& message);

// Deletes the QObject at `address` later (`deleteLater`): the Python reference to an object Python
// owns went away. The caller knows the object is still there.
void gremlin_ui_delete_later(std::size_t address);

// Writes the `fields` property of the identifier at `address` (all three parts, `changed` once).
void gremlin_ui_identifier_set_fields(std::size_t address, const QStringList& fields);

// Reads the `fields` property of the identifier at `address` (empty when there is none).
QStringList gremlin_ui_identifier_get_fields(std::size_t address);
