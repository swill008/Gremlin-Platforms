// SPDX-License-Identifier: GPL-3.0-only
// Factories for the Options window's models (src/options_window_model.rs); defined in
// src/options_window.cpp.
#pragma once

#include <QtCore/QVariant>

class ConfigSectionModel;
class ConfigGroupModel;
class ActionSequenceOrdering;

QVariant gremlin_ui_group_variant(const ConfigSectionModel& parent);
QVariant gremlin_ui_entry_variant(const ConfigGroupModel& parent);

void gremlin_ui_layout_about_to_change(ActionSequenceOrdering& model);
void gremlin_ui_layout_changed(ActionSequenceOrdering& model);
