// SPDX-License-Identifier: GPL-3.0-only
// Live objects by class number, and direct delivery of Python's signals to them
// (src/registry.cpp); used by the Logical Device selector and the axis series.
#pragma once

#include <QtCore/QObject>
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
