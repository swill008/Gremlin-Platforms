// SPDX-License-Identifier: GPL-3.0-only
// Factory and QML/JavaScript helpers for Backend (src/backend_model.rs); defined in
// src/backend.cpp.
#pragma once

#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

class Backend;

Backend* gremlin_ui_new_backend(std::size_t parent);

// A failed property read: warns as PySide did and throws `message` into the QML binding that
// is reading `property` of `object`.
void gremlin_ui_backend_raise(const Backend& object, const QString& property,
                              const QString& message);

// Calls the JavaScript function held in `function` (a QVariant of a QJSValue) with `argument`
// when `with_argument`, then `second` when `with_second`; the answer as JSON
// {"error", "text", "bool", "variant"}.
QString gremlin_ui_js_call(const QVariant& function, const QString& argument,
                           bool with_argument, const QString& second, bool with_second);

bool gremlin_ui_js_callable(const QVariant& function);

// A JSON text as a QVariant (a map, a list, ...), as QML reads it.
QVariant gremlin_ui_json_variant(const QString& json);

// Sends the signal `name` of the QObject at `address` now (a direct call of its handlers):
// `args` as Python wrote them, read as the signal's parameter types (bool: "True"/"False",
// int, QString). False when the object has no such signal with that many parameters.
bool gremlin_ui_object_emit(std::size_t address, const QString& name, const QStringList& args);
