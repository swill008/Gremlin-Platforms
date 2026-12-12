// SPDX-License-Identifier: GPL-3.0-only
// Factory and identifier maker for LogicalDeviceSelectorModel (src/logical_selector_model.rs).
#include "gremlin_ui_logical_selector.h"
#include "gremlin_ui/src/input_identifier_model.cxxqt.h"
#include "gremlin_ui/src/logical_selector_model.cxxqt.h"
#include "gremlin_ui_registry.h"

void gremlin_ui_registry_add_selector(const LogicalDeviceSelectorModel& object)
{
    gremlin_ui_registry_add(1, object);
}

LogicalDeviceSelectorModel* gremlin_ui_new_logical_selector(std::size_t parent)
{
    auto* model = new LogicalDeviceSelectorModel();
    if (parent != 0) {
        model->setParent(reinterpret_cast<QObject*>(parent));
    }
    return model;
}

QVariant gremlin_ui_new_identifier_for_selector(const LogicalDeviceSelectorModel& parent,
                                                const QStringList& fields)
{
    auto* identifier = new InputIdentifier();
    identifier->setParent(const_cast<LogicalDeviceSelectorModel*>(&parent));
    identifier->setProperty("fields", fields);
    return QVariant::fromValue(static_cast<QObject*>(identifier));
}
