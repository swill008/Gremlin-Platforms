// SPDX-License-Identifier: GPL-3.0-only
// Factory and identifier maker for LogicalDeviceSelectorModel (src/logical_selector_model.rs);
// defined in src/logical_selector.cpp.
#pragma once

#include <QtCore/QStringList>
#include <QtCore/QVariant>
#include <cstddef>

class LogicalDeviceSelectorModel;

// Lists a selector for the program's signals (the registry takes any QObject).
void gremlin_ui_registry_add_selector(const LogicalDeviceSelectorModel& object);

LogicalDeviceSelectorModel* gremlin_ui_new_logical_selector(std::size_t parent);

// A new InputIdentifier owned by `parent`, its `fields` set.
QVariant gremlin_ui_new_identifier_for_selector(const LogicalDeviceSelectorModel& parent,
                                                const QStringList& fields);
