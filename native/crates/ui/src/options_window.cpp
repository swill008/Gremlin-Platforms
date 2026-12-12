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

ConfigSectionModel* gremlin_ui_new_config_section_model() { return new ConfigSectionModel(); }
ConfigGroupModel* gremlin_ui_new_config_group_model() { return new ConfigGroupModel(); }
ConfigEntryModel* gremlin_ui_new_config_entry_model() { return new ConfigEntryModel(); }
ActionSequenceOrdering* gremlin_ui_new_action_sequence_ordering()
{
    return new ActionSequenceOrdering();
}
ProfileAutoLoadingModel* gremlin_ui_new_profile_auto_loading_model()
{
    return new ProfileAutoLoadingModel();
}
TTSVoiceSelectionModel* gremlin_ui_new_tts_voice_selection_model()
{
    return new TTSVoiceSelectionModel();
}
ProcessListModel* gremlin_ui_new_process_list_model() { return new ProcessListModel(); }

void gremlin_ui_layout_about_to_change(ActionSequenceOrdering& model)
{
    emit model.layoutAboutToBeChanged();
}

void gremlin_ui_layout_changed(ActionSequenceOrdering& model) { emit model.layoutChanged(); }
