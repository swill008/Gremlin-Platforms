// SPDX-License-Identifier: GPL-3.0-only
// Factory and helpers for DeviceAxisSeries (src/axis_series_model.rs); defined in
// src/axis_series.cpp.
#pragma once

#include <QtCore/QList>
#include <QtCore/QString>
#include <QtCore/QVariant>
#include <cstddef>

class DeviceAxisSeries;

DeviceAxisSeries* gremlin_ui_new_axis_series(std::size_t parent);

// Lists a series for the program's signals.
void gremlin_ui_registry_add_series(const DeviceAxisSeries& object);

// A failed property read (see gremlin_ui_registry_raise).
void gremlin_ui_axis_series_raise(const DeviceAxisSeries& object, const QString& property,
                                  const QString& message);

// `series.replace(points)`; `flat` is x0, y0, x1, y1, ...
void gremlin_ui_axis_series_replace(const QVariant& series, const QList<double>& flat);
