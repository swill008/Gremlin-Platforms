// SPDX-License-Identifier: GPL-3.0-only
// Live objects by class number, and direct delivery of the program's signals to them
// (src/registry.cpp); used by the Logical Device selector and the axis series.
#pragma once

#include <QtCore/QList>
#include <QtCore/QObject>
#include <QtCore/QVariant>
#include <QtCore/QString>
#include <cstddef>
#include <cstdint>

// Lists an object under class number `cls` (1 LogicalDeviceSelectorModel, 2 DeviceAxisSeries).
void gremlin_ui_registry_add(int cls, const QObject& object);

// Calls the argument-less slot number `slot` (0 refreshModel, 1 refreshSeries) on every listed object of the class, as the Python connection
// did (queued from another thread, direct in the object's own).
void gremlin_ui_registry_deliver(int cls, int slot);

// Calls `onJoystickEvent(guid, type, identifier, value, synthetic)` on every listed object of
// the class (`type` 1 axis, 0 anything else).
void gremlin_ui_registry_axis_event(int cls, const QString& guid, int type, int identifier,
                                    double value, bool synthetic);

// A failed property read: warns as PySide did ("libpyside: An error occurred executing the
// property metacall ReadProperty on property ...") and throws `message` into the QML binding that
// is reading `property` of `object` (`class_name` is its class name).
void gremlin_ui_registry_raise(const QObject& object, const QString& class_name,
                               const QString& property, const QString& message);

// `series.replace(points)` for a QXYSeries held in `series` (a QVariant of a QObject*); `flat` is
// x0, y0, x1, y1, ... Does nothing when `series` holds no object.
void gremlin_ui_registry_series_replace(const QVariant& series, const QList<double>& flat);
