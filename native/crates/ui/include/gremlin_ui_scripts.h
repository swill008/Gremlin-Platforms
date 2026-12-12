// SPDX-License-Identifier: GPL-3.0-only
// Factories and pointer helpers for the Scripts models (src/scripts_model.rs); defined in
// src/scripts.cpp.
#pragma once

#include <QtCore/QVariant>
#include <cstddef>
#include <cstdint>

class ScriptListModel;
class LogicalDeviceModel;

QVariant gremlin_ui_variable_variant(const ScriptListModel& parent, std::int32_t kind,
                                     std::uint64_t handle);
void gremlin_ui_scripts_layout_about_to_change(ScriptListModel& model);
void gremlin_ui_scripts_layout_changed(ScriptListModel& model);
std::size_t gremlin_ui_logical_address(const LogicalDeviceModel& model);
QVariant gremlin_ui_object_variant(std::size_t address);
std::size_t gremlin_ui_variant_object(const QVariant& value);
