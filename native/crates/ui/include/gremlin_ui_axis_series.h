// SPDX-License-Identifier: GPL-3.0-only
// Helpers for DeviceAxisSeries (src/axis_series_model.rs); defined in
// src/axis_series.cpp.
#pragma once

#include <QtCore/QList>
#include <QtCore/QString>
#include <QtCore/QVariant>

class DeviceAxisSeries;

// Lists a series for the program's signals.
void gremlin_ui_registry_add_series(const DeviceAxisSeries& object);

// A failed property read (see gremlin_ui_registry_raise).
void gremlin_ui_axis_series_raise(const DeviceAxisSeries& object, const QString& property,
                                  const QString& message);

// `series.replace(points)`; `flat` is x0, y0, x1, y1, ...
void gremlin_ui_axis_series_replace(const QVariant& series, const QList<double>& flat);
