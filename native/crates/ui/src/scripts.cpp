// SPDX-License-Identifier: GPL-3.0-only
// Factories and pointer helpers for the Scripts models (src/scripts_model.rs).
#include "gremlin_ui_scripts.h"
#include "gremlin_ui/src/scripts_model.cxxqt.h"

namespace {

template <typename Model>
QVariant made(const ScriptListModel& parent, std::uint64_t handle)
{
    auto* model = new Model();
    // Qt frees it with the list model, as a Python model with a parent was freed.
    model->setParent(const_cast<ScriptListModel*>(&parent));
    model->setHandle(handle);
    return QVariant::fromValue(static_cast<QObject*>(model));
}

} // namespace

// The order of `scripts_window::Kind`.
QVariant gremlin_ui_variable_variant(const ScriptListModel& parent, std::int32_t kind,
                                     std::uint64_t handle)
{
    switch (kind) {
    case 0: return made<BoolVariableModel>(parent, handle);
    case 1: return made<FloatVariableModel>(parent, handle);
    case 2: return made<IntegerVariableModel>(parent, handle);
    case 3: return made<KeyboardVariableModel>(parent, handle);
    case 4: return made<LogicalDeviceModel>(parent, handle);
    case 5: return made<OscInputVariableModel>(parent, handle);
    case 6: return made<ModeVariableModel>(parent, handle);
    case 7: return made<SelectionVariableModel>(parent, handle);
    case 8: return made<StringVariableModel>(parent, handle);
    case 9: return made<PhysicalInputVariableModel>(parent, handle);
    case 10: return made<VirtualInputVariableModel>(parent, handle);
    default: return QVariant();
    }
}

void gremlin_ui_scripts_layout_about_to_change(ScriptListModel& model)
{
    emit model.layoutAboutToBeChanged();
}

void gremlin_ui_scripts_layout_changed(ScriptListModel& model) { emit model.layoutChanged(); }

std::size_t gremlin_ui_logical_address(const LogicalDeviceModel& model)
{
    return reinterpret_cast<std::size_t>(static_cast<const QObject*>(&model));
}

QVariant gremlin_ui_object_variant(std::size_t address)
{
    return QVariant::fromValue(reinterpret_cast<QObject*>(address));
}

std::size_t gremlin_ui_variant_object(const QVariant& value)
{
    return reinterpret_cast<std::size_t>(value.value<QObject*>());
}
