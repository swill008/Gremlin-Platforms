// SPDX-License-Identifier: GPL-3.0-only
// The QML module Gremlin.Profile (src/profile_qml_model.rs); defined in src/profile_qml.cpp.
#pragma once

#include <QtCore/QObject>
#include <QtCore/QList>
#include <QtCore/QString>
#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

// Registers the 12 types in `Gremlin.Profile` 1.0, once (every later call does nothing). They
// are made by the program or by ModelFactory, never by `TypeName {}` in QML (registered
// uncreatable, as Python's ModelFactory did for its FACTORY_ONLY types).
void gremlin_ui_profile_register_types();

// Makes a `Gremlin.Profile` type that needs no more than its parent (ModeListModel,
// ModeHierarchyModel, StartupModeModel, ProfileSettingsModel, VJoyInputOrOutputModel,
// OutputVJoyListModel) with `parent` as its Qt parent; nullptr for any other name. For the
// ModelFactory of Gremlin.UI.
QObject* gremlin_ui_profile_make(const QString& name, const QObject& parent);

// The same by address (0: none): any of the 12 types; the Rust side has set what it starts
// from first (src/profile_qml_model.rs, `Init`).
std::size_t gremlin_ui_profile_make_at(const QString& name, std::size_t parent);

// A QVariant holding the QObject at `address` (null for 0).
QVariant gremlin_ui_profile_object(std::size_t address);

// The address of the QObject `value` holds (0: none).
std::size_t gremlin_ui_profile_address(const QVariant& value);

// Lists a model so the program's notices reach it (`_onProfileNotice`), in creation order.
void gremlin_ui_profile_follow_object(const QObject* model);
template <typename T> void gremlin_ui_profile_follow(const T& model)
{
    gremlin_ui_profile_follow_object(static_cast<const QObject*>(&model));
}

// A model's address as a QObject (the parent of the models it makes).
template <typename T> std::size_t gremlin_ui_profile_address_of(const T& model)
{
    return reinterpret_cast<std::size_t>(static_cast<const QObject*>(&model));
}

// Calls `_onProfileNotice(name, index)` on every listed model, in listing order, now (queued to
// the main thread when called from another thread). False without an application.
bool gremlin_ui_profile_notice(const QString& name, std::int32_t index);

// Tests: loads `qml` in a new engine, with `objects[i]` as the context property `names[i]`, and
// answers the root object's `result` property, or "error: ..." with the QML errors. Refuses ("refused: <platform>") unless the application is
// the off-screen one: nothing may touch this PC's screen.
QString gremlin_ui_profile_qml_check(const QString& qml, const QStringList& names,
                                    const QList<QVariant>& objects);
