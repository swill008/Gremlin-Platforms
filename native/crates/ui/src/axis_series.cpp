// SPDX-License-Identifier: GPL-3.0-only
// Factory and helpers for DeviceAxisSeries (src/axis_series_model.rs).
#include "gremlin_ui_axis_series.h"
#include "gremlin_ui_registry.h"
#include "gremlin_ui/src/axis_series_model.cxxqt.h"

DeviceAxisSeries* gremlin_ui_new_axis_series(std::size_t parent)
{
    auto* model = new DeviceAxisSeries();
    if (parent != 0) {
        model->setParent(reinterpret_cast<QObject*>(parent));
    }
    return model;
}

void gremlin_ui_registry_add_series(const DeviceAxisSeries& object)
{
    gremlin_ui_registry_add(2, object);
}

void gremlin_ui_axis_series_raise(const DeviceAxisSeries& object, const QString& property,
                                  const QString& message)
{
    gremlin_ui_registry_raise(object, QString("DeviceAxisSeries"), property, message);
}

void gremlin_ui_axis_series_replace(const QVariant& series, const QList<double>& flat)
{
    gremlin_ui_registry_series_replace(series, flat);
}
