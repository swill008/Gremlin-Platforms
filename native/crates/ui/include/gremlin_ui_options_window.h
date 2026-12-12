// SPDX-License-Identifier: GPL-3.0-only
// Factories for the Options window's models (src/options_window_model.rs); defined in
// src/options_window.cpp.
#pragma once

#include <QtCore/QVariant>

class ConfigSectionModel;
class ConfigGroupModel;
class ConfigEntryModel;
class ActionSequenceOrdering;
class ProfileAutoLoadingModel;
class TTSVoiceSelectionModel;
class ProcessListModel;

QVariant gremlin_ui_group_variant(const ConfigSectionModel& parent);
QVariant gremlin_ui_entry_variant(const ConfigGroupModel& parent);

ConfigSectionModel* gremlin_ui_new_config_section_model();
ConfigGroupModel* gremlin_ui_new_config_group_model();
ConfigEntryModel* gremlin_ui_new_config_entry_model();
ActionSequenceOrdering* gremlin_ui_new_action_sequence_ordering();
ProfileAutoLoadingModel* gremlin_ui_new_profile_auto_loading_model();
TTSVoiceSelectionModel* gremlin_ui_new_tts_voice_selection_model();
ProcessListModel* gremlin_ui_new_process_list_model();

void gremlin_ui_layout_about_to_change(ActionSequenceOrdering& model);
void gremlin_ui_layout_changed(ActionSequenceOrdering& model);
