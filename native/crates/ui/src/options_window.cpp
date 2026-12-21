// SPDX-License-Identifier: GPL-3.0-only
// Factories for the Options window's models (src/options_window_model.rs).
#include "gremlin_ui_options_window.h"
#include "gremlin_ui/src/options_window_model.cxxqt.h"

QVariant gremlin_ui_group_variant(const ConfigSectionModel& parent)
{
    auto* model = new ConfigGroupModel();
    // Qt frees it with its section model, as a Python model with a parent was freed.
    model->setParent(const_cast<ConfigSectionModel*>(&parent));
    return QVariant::fromValue(static_cast<QObject*>(model));
}

QVariant gremlin_ui_entry_variant(const ConfigGroupModel& parent)
{
    auto* model = new ConfigEntryModel();
    model->setParent(const_cast<ConfigGroupModel*>(&parent));
    return QVariant::fromValue(static_cast<QObject*>(model));
}

void gremlin_ui_layout_about_to_change(ActionSequenceOrdering& model)
{
    emit model.layoutAboutToBeChanged();
}

void gremlin_ui_layout_changed(ActionSequenceOrdering& model) { emit model.layoutChanged(); }
