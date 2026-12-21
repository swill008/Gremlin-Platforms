// SPDX-License-Identifier: GPL-3.0-only

// The table-driven editors of the actions that run something or change what runs (Play
// Sound, Run Command, Text to Speech, Root, Change Mode, Hat Buttons, Chain): each one's
// bridge and its Rust impl (kept by hand; the rules are in `action_editors/simple.rs`).

use super::*;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        // BEGIN EDITOR PlaySoundModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, sound_filename, cxx_name = "soundFilename", READ = sound_filename_get, WRITE = sound_filename_set, NOTIFY = sound_filename_changed)]
        #[qproperty(i32, sound_volume, cxx_name = "soundVolume", READ = sound_volume_get, WRITE = sound_volume_set, NOTIFY = sound_volume_changed)]
        #[qproperty(QString, sound_shown, cxx_name = "soundShown", READ = sound_shown_get, NOTIFY = sound_filename_changed)]
        #[qproperty(QString, sound_note, cxx_name = "soundNote", READ = sound_note_get, NOTIFY = sound_filename_changed)]
        // BEGIN BASE PlaySoundModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type PlaySoundModel = super::PlaySoundModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut PlaySoundModel>);

        fn input_type_get(self: &PlaySoundModel) -> i32;

        fn name_get(self: &PlaySoundModel) -> QString;

        fn qml_path_get(self: &PlaySoundModel) -> QString;

        fn icon_get(self: &PlaySoundModel) -> QString;

        fn user_feedback_get(self: &PlaySoundModel) -> QList_QVariant;

        fn shared_with_get(self: &PlaySoundModel) -> QString;

        fn is_valid_get(self: &PlaySoundModel) -> bool;

        fn id_get(self: &PlaySoundModel) -> QString;

        fn sequence_index_get(self: &PlaySoundModel) -> i32;

        fn root_action_id_get(self: &PlaySoundModel) -> QString;

        fn last_in_container_get(self: &PlaySoundModel) -> bool;

        fn can_change_activation_get(self: &PlaySoundModel) -> bool;

        fn action_behavior_get(self: &PlaySoundModel) -> QString;

        fn compatible_actions_get(self: &PlaySoundModel) -> QStringList;

        fn action_label_get(self: &PlaySoundModel) -> QString;
        fn action_label_set(self: Pin<&mut PlaySoundModel>, value: &QString);

        fn activate_on_press_get(self: &PlaySoundModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut PlaySoundModel>, value: bool);

        fn activate_on_release_get(self: &PlaySoundModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut PlaySoundModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &PlaySoundModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut PlaySoundModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut PlaySoundModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut PlaySoundModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut PlaySoundModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut PlaySoundModel>, handle: u64, address: usize);
        // END BASE PlaySoundModel

        #[qsignal]
        #[cxx_name = "soundFilenameChanged"]
        fn sound_filename_changed(self: Pin<&mut PlaySoundModel>);

        #[qsignal]
        #[cxx_name = "soundVolumeChanged"]
        fn sound_volume_changed(self: Pin<&mut PlaySoundModel>);

        fn sound_filename_get(self: &PlaySoundModel) -> QString;
        fn sound_filename_set(self: Pin<&mut PlaySoundModel>, value: &QString);

        fn sound_volume_get(self: &PlaySoundModel) -> i32;
        fn sound_volume_set(self: Pin<&mut PlaySoundModel>, value: i32);

        /// The file name the box shows (a kept sound by its name alone).
        fn sound_shown_get(self: &PlaySoundModel) -> QString;
        /// The line under the box for a kept sound; "" for any other path.
        fn sound_note_get(self: &PlaySoundModel) -> QString;
        /// Select File: copies the chosen sound into the folder of the input's device and
        /// makes it the action's sound. "" when done, else why nothing was changed.
        #[qinvokable]
        fn keep_sound(self: Pin<&mut PlaySoundModel>, url: &QString) -> QString;
        // END EDITOR PlaySoundModel
        // BEGIN EDITOR RunCommandModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, executable, cxx_name = "executable", READ = executable_get, WRITE = executable_set, NOTIFY = executable_changed)]
        #[qproperty(QString, arguments, cxx_name = "arguments", READ = arguments_get, WRITE = arguments_set, NOTIFY = arguments_changed)]
        // BEGIN BASE RunCommandModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type RunCommandModel = super::RunCommandModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut RunCommandModel>);

        fn input_type_get(self: &RunCommandModel) -> i32;

        fn name_get(self: &RunCommandModel) -> QString;

        fn qml_path_get(self: &RunCommandModel) -> QString;

        fn icon_get(self: &RunCommandModel) -> QString;

        fn user_feedback_get(self: &RunCommandModel) -> QList_QVariant;

        fn shared_with_get(self: &RunCommandModel) -> QString;

        fn is_valid_get(self: &RunCommandModel) -> bool;

        fn id_get(self: &RunCommandModel) -> QString;

        fn sequence_index_get(self: &RunCommandModel) -> i32;

        fn root_action_id_get(self: &RunCommandModel) -> QString;

        fn last_in_container_get(self: &RunCommandModel) -> bool;

        fn can_change_activation_get(self: &RunCommandModel) -> bool;

        fn action_behavior_get(self: &RunCommandModel) -> QString;

        fn compatible_actions_get(self: &RunCommandModel) -> QStringList;

        fn action_label_get(self: &RunCommandModel) -> QString;
        fn action_label_set(self: Pin<&mut RunCommandModel>, value: &QString);

        fn activate_on_press_get(self: &RunCommandModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut RunCommandModel>, value: bool);

        fn activate_on_release_get(self: &RunCommandModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut RunCommandModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &RunCommandModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut RunCommandModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut RunCommandModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut RunCommandModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut RunCommandModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut RunCommandModel>, handle: u64, address: usize);
        // END BASE RunCommandModel

        #[qsignal]
        #[cxx_name = "executableChanged"]
        fn executable_changed(self: Pin<&mut RunCommandModel>);

        #[qsignal]
        #[cxx_name = "argumentsChanged"]
        fn arguments_changed(self: Pin<&mut RunCommandModel>);

        fn executable_get(self: &RunCommandModel) -> QString;
        fn executable_set(self: Pin<&mut RunCommandModel>, value: &QString);

        fn arguments_get(self: &RunCommandModel) -> QString;
        fn arguments_set(self: Pin<&mut RunCommandModel>, value: &QString);
        // END EDITOR RunCommandModel
        // BEGIN EDITOR TextToSpeechModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, text, cxx_name = "text", READ = text_get, WRITE = text_set, NOTIFY = text_changed)]
        #[qproperty(QString, queue_mode, cxx_name = "queueMode", READ = queue_mode_get, WRITE = queue_mode_set, NOTIFY = queue_mode_changed)]
        #[qproperty(f64, playback_rate, cxx_name = "playbackRate", READ = playback_rate_get, WRITE = playback_rate_set, NOTIFY = playback_rate_changed)]
        #[qproperty(f64, playback_volume, cxx_name = "playbackVolume", READ = playback_volume_get, WRITE = playback_volume_set, NOTIFY = playback_volume_changed)]
        #[qproperty(f64, playback_pitch, cxx_name = "playbackPitch", READ = playback_pitch_get, WRITE = playback_pitch_set, NOTIFY = playback_pitch_changed)]
        // BEGIN BASE TextToSpeechModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type TextToSpeechModel = super::TextToSpeechModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut TextToSpeechModel>);

        fn input_type_get(self: &TextToSpeechModel) -> i32;

        fn name_get(self: &TextToSpeechModel) -> QString;

        fn qml_path_get(self: &TextToSpeechModel) -> QString;

        fn icon_get(self: &TextToSpeechModel) -> QString;

        fn user_feedback_get(self: &TextToSpeechModel) -> QList_QVariant;

        fn shared_with_get(self: &TextToSpeechModel) -> QString;

        fn is_valid_get(self: &TextToSpeechModel) -> bool;

        fn id_get(self: &TextToSpeechModel) -> QString;

        fn sequence_index_get(self: &TextToSpeechModel) -> i32;

        fn root_action_id_get(self: &TextToSpeechModel) -> QString;

        fn last_in_container_get(self: &TextToSpeechModel) -> bool;

        fn can_change_activation_get(self: &TextToSpeechModel) -> bool;

        fn action_behavior_get(self: &TextToSpeechModel) -> QString;

        fn compatible_actions_get(self: &TextToSpeechModel) -> QStringList;

        fn action_label_get(self: &TextToSpeechModel) -> QString;
        fn action_label_set(self: Pin<&mut TextToSpeechModel>, value: &QString);

        fn activate_on_press_get(self: &TextToSpeechModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut TextToSpeechModel>, value: bool);

        fn activate_on_release_get(self: &TextToSpeechModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut TextToSpeechModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &TextToSpeechModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut TextToSpeechModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut TextToSpeechModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut TextToSpeechModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut TextToSpeechModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut TextToSpeechModel>, handle: u64, address: usize);
        // END BASE TextToSpeechModel

        #[qsignal]
        #[cxx_name = "textChanged"]
        fn text_changed(self: Pin<&mut TextToSpeechModel>);

        #[qsignal]
        #[cxx_name = "queueModeChanged"]
        fn queue_mode_changed(self: Pin<&mut TextToSpeechModel>);

        #[qsignal]
        #[cxx_name = "playbackRateChanged"]
        fn playback_rate_changed(self: Pin<&mut TextToSpeechModel>);

        #[qsignal]
        #[cxx_name = "playbackVolumeChanged"]
        fn playback_volume_changed(self: Pin<&mut TextToSpeechModel>);

        #[qsignal]
        #[cxx_name = "playbackPitchChanged"]
        fn playback_pitch_changed(self: Pin<&mut TextToSpeechModel>);

        fn text_get(self: &TextToSpeechModel) -> QString;
        fn text_set(self: Pin<&mut TextToSpeechModel>, value: &QString);

        fn queue_mode_get(self: &TextToSpeechModel) -> QString;
        fn queue_mode_set(self: Pin<&mut TextToSpeechModel>, value: &QString);

        fn playback_rate_get(self: &TextToSpeechModel) -> f64;
        fn playback_rate_set(self: Pin<&mut TextToSpeechModel>, value: f64);

        fn playback_volume_get(self: &TextToSpeechModel) -> f64;
        fn playback_volume_set(self: Pin<&mut TextToSpeechModel>, value: f64);

        fn playback_pitch_get(self: &TextToSpeechModel) -> f64;
        fn playback_pitch_set(self: Pin<&mut TextToSpeechModel>, value: f64);
        // END EDITOR TextToSpeechModel
        // BEGIN EDITOR RootModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        // BEGIN BASE RootModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type RootModel = super::RootModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut RootModel>);

        fn input_type_get(self: &RootModel) -> i32;

        fn name_get(self: &RootModel) -> QString;

        fn qml_path_get(self: &RootModel) -> QString;

        fn icon_get(self: &RootModel) -> QString;

        fn user_feedback_get(self: &RootModel) -> QList_QVariant;

        fn shared_with_get(self: &RootModel) -> QString;

        fn is_valid_get(self: &RootModel) -> bool;

        fn id_get(self: &RootModel) -> QString;

        fn sequence_index_get(self: &RootModel) -> i32;

        fn root_action_id_get(self: &RootModel) -> QString;

        fn last_in_container_get(self: &RootModel) -> bool;

        fn can_change_activation_get(self: &RootModel) -> bool;

        fn action_behavior_get(self: &RootModel) -> QString;

        fn compatible_actions_get(self: &RootModel) -> QStringList;

        fn action_label_get(self: &RootModel) -> QString;
        fn action_label_set(self: Pin<&mut RootModel>, value: &QString);

        fn activate_on_press_get(self: &RootModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut RootModel>, value: bool);

        fn activate_on_release_get(self: &RootModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut RootModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &RootModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut RootModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut RootModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut RootModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut RootModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut RootModel>, handle: u64, address: usize);
        // END BASE RootModel
        // END EDITOR RootModel
        // BEGIN EDITOR ChangeModeModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, change_type, cxx_name = "changeType", READ = change_type_get, WRITE = change_type_set, NOTIFY = model_changed)]
        #[qproperty(QList_QVariant, target_modes, cxx_name = "targetModes", READ = target_modes_get, WRITE = target_modes_set, NOTIFY = model_changed)]
        // BEGIN BASE ChangeModeModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type ChangeModeModel = super::ChangeModeModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ChangeModeModel>);

        fn input_type_get(self: &ChangeModeModel) -> i32;

        fn name_get(self: &ChangeModeModel) -> QString;

        fn qml_path_get(self: &ChangeModeModel) -> QString;

        fn icon_get(self: &ChangeModeModel) -> QString;

        fn user_feedback_get(self: &ChangeModeModel) -> QList_QVariant;

        fn shared_with_get(self: &ChangeModeModel) -> QString;

        fn is_valid_get(self: &ChangeModeModel) -> bool;

        fn id_get(self: &ChangeModeModel) -> QString;

        fn sequence_index_get(self: &ChangeModeModel) -> i32;

        fn root_action_id_get(self: &ChangeModeModel) -> QString;

        fn last_in_container_get(self: &ChangeModeModel) -> bool;

        fn can_change_activation_get(self: &ChangeModeModel) -> bool;

        fn action_behavior_get(self: &ChangeModeModel) -> QString;

        fn compatible_actions_get(self: &ChangeModeModel) -> QStringList;

        fn action_label_get(self: &ChangeModeModel) -> QString;
        fn action_label_set(self: Pin<&mut ChangeModeModel>, value: &QString);

        fn activate_on_press_get(self: &ChangeModeModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ChangeModeModel>, value: bool);

        fn activate_on_release_get(self: &ChangeModeModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ChangeModeModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ChangeModeModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut ChangeModeModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut ChangeModeModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ChangeModeModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ChangeModeModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ChangeModeModel>, handle: u64, address: usize);
        // END BASE ChangeModeModel

        #[qsignal]
        #[cxx_name = "modelChanged"]
        fn model_changed(self: Pin<&mut ChangeModeModel>);

        fn change_type_get(self: &ChangeModeModel) -> QString;
        fn change_type_set(self: Pin<&mut ChangeModeModel>, value: &QString);

        fn target_modes_get(self: &ChangeModeModel) -> QList_QVariant;
        fn target_modes_set(self: Pin<&mut ChangeModeModel>, value: &QList_QVariant);

        #[qinvokable]
        #[cxx_name = "addTargetMode"]
        fn add_target_mode(self: Pin<&mut ChangeModeModel>);

        #[qinvokable]
        #[cxx_name = "deleteTargetMode"]
        fn delete_target_mode(self: Pin<&mut ChangeModeModel>, a0: i32);

        #[qinvokable]
        #[cxx_name = "setTargetMode"]
        fn set_target_mode(self: Pin<&mut ChangeModeModel>, a0: &QString, a1: i32);
        // END EDITOR ChangeModeModel
        // BEGIN EDITOR HatButtonsModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, button_count, cxx_name = "buttonCount", READ = button_count_get, WRITE = button_count_set, NOTIFY = changed)]
        // BEGIN BASE HatButtonsModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type HatButtonsModel = super::HatButtonsModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut HatButtonsModel>);

        fn input_type_get(self: &HatButtonsModel) -> i32;

        fn name_get(self: &HatButtonsModel) -> QString;

        fn qml_path_get(self: &HatButtonsModel) -> QString;

        fn icon_get(self: &HatButtonsModel) -> QString;

        fn user_feedback_get(self: &HatButtonsModel) -> QList_QVariant;

        fn shared_with_get(self: &HatButtonsModel) -> QString;

        fn is_valid_get(self: &HatButtonsModel) -> bool;

        fn id_get(self: &HatButtonsModel) -> QString;

        fn sequence_index_get(self: &HatButtonsModel) -> i32;

        fn root_action_id_get(self: &HatButtonsModel) -> QString;

        fn last_in_container_get(self: &HatButtonsModel) -> bool;

        fn can_change_activation_get(self: &HatButtonsModel) -> bool;

        fn action_behavior_get(self: &HatButtonsModel) -> QString;

        fn compatible_actions_get(self: &HatButtonsModel) -> QStringList;

        fn action_label_get(self: &HatButtonsModel) -> QString;
        fn action_label_set(self: Pin<&mut HatButtonsModel>, value: &QString);

        fn activate_on_press_get(self: &HatButtonsModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut HatButtonsModel>, value: bool);

        fn activate_on_release_get(self: &HatButtonsModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut HatButtonsModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &HatButtonsModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut HatButtonsModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut HatButtonsModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut HatButtonsModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut HatButtonsModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut HatButtonsModel>, handle: u64, address: usize);
        // END BASE HatButtonsModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut HatButtonsModel>);

        fn button_count_get(self: &HatButtonsModel) -> i32;
        fn button_count_set(self: Pin<&mut HatButtonsModel>, value: i32);

        #[qinvokable]
        #[cxx_name = "buttonName"]
        fn button_name(self: Pin<&mut HatButtonsModel>, a0: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "actionsDroppedBy"]
        fn actions_dropped_by(self: Pin<&mut HatButtonsModel>, a0: i32) -> i32;
        // END EDITOR HatButtonsModel
        // BEGIN EDITOR ChainModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, chain_count, cxx_name = "chainCount", READ = chain_count_get, NOTIFY = changed)]
        #[qproperty(f64, timeout, cxx_name = "timeout", READ = timeout_get, WRITE = timeout_set, NOTIFY = changed)]
        // BEGIN BASE ChainModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type ChainModel = super::ChainModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ChainModel>);

        fn input_type_get(self: &ChainModel) -> i32;

        fn name_get(self: &ChainModel) -> QString;

        fn qml_path_get(self: &ChainModel) -> QString;

        fn icon_get(self: &ChainModel) -> QString;

        fn user_feedback_get(self: &ChainModel) -> QList_QVariant;

        fn shared_with_get(self: &ChainModel) -> QString;

        fn is_valid_get(self: &ChainModel) -> bool;

        fn id_get(self: &ChainModel) -> QString;

        fn sequence_index_get(self: &ChainModel) -> i32;

        fn root_action_id_get(self: &ChainModel) -> QString;

        fn last_in_container_get(self: &ChainModel) -> bool;

        fn can_change_activation_get(self: &ChainModel) -> bool;

        fn action_behavior_get(self: &ChainModel) -> QString;

        fn compatible_actions_get(self: &ChainModel) -> QStringList;

        fn action_label_get(self: &ChainModel) -> QString;
        fn action_label_set(self: Pin<&mut ChainModel>, value: &QString);

        fn activate_on_press_get(self: &ChainModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ChainModel>, value: bool);

        fn activate_on_release_get(self: &ChainModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ChainModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ChainModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut ChainModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut ChainModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ChainModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ChainModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ChainModel>, handle: u64, address: usize);
        // END BASE ChainModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut ChainModel>);

        fn chain_count_get(self: &ChainModel) -> i32;

        fn timeout_get(self: &ChainModel) -> f64;
        fn timeout_set(self: Pin<&mut ChainModel>, value: f64);

        #[qinvokable]
        #[cxx_name = "addSequence"]
        fn add_sequence(self: Pin<&mut ChainModel>);

        #[qinvokable]
        #[cxx_name = "removeSequence"]
        fn remove_sequence(self: Pin<&mut ChainModel>, a0: i32);
        // END EDITOR ChainModel
    }

}

#[derive(Default)]
pub struct PlaySoundModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for PlaySoundModelRust {}

action_base!(PlaySoundModel);

impl qobject::PlaySoundModel {
    fn sound_filename_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "play_sound", "soundFilename"))
    }
    fn sound_filename_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "play_sound",
            "soundFilename",
            Val::S(value.to_string()),
        );
    }
    fn sound_shown_get(&self) -> QString {
        QString::from(
            gremlin_core::file_refs::shown(&self.sound_filename_get().to_string()).as_str(),
        )
    }
    fn sound_note_get(&self) -> QString {
        QString::from(
            gremlin_core::device_sounds::kept_note(&self.sound_filename_get().to_string()).as_str(),
        )
    }
    fn keep_sound(mut self: Pin<&mut Self>, url: &QString) -> QString {
        let source = crate::backends::scripts::to_local_path(&url.to_string());
        let outcome = editor_try(self.handle(), |cx| {
            Ok(crate::action_editor_backend::play_sound::keep_sound(
                cx, &source,
            ))
        });
        let why = match outcome {
            Ok(Some(Ok(path))) => {
                self.as_mut()
                    .sound_filename_set(&QString::from(path.as_str()));
                return QString::default();
            }
            Ok(Some(Err(error))) => error,
            Ok(None) => "Nothing was changed.".to_owned(),
            Err(e) => {
                log::error!("keep_sound raised: {e}");
                format!(
                    "The sound couldn't be kept: {}. Nothing was changed.",
                    e.detail()
                )
            }
        };
        log::warn!(target: "user", "{why}");
        QString::from(why.as_str())
    }
    fn sound_volume_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "play_sound", "soundVolume"))
    }
    fn sound_volume_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "play_sound", "soundVolume", Val::I(i64::from(value)));
    }
}
// END IMPL PlaySoundModel
// BEGIN IMPL RunCommandModel
/// Rust state behind `RunCommandModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct RunCommandModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for RunCommandModelRust {}

action_base!(RunCommandModel);

impl qobject::RunCommandModel {
    fn executable_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "run_command", "executable"))
    }
    fn executable_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "run_command", "executable", Val::S(value.to_string()));
    }
    fn arguments_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "run_command", "arguments"))
    }
    fn arguments_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "run_command", "arguments", Val::S(value.to_string()));
    }
}
// END IMPL RunCommandModel
// BEGIN IMPL TextToSpeechModel
/// Rust state behind `TextToSpeechModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct TextToSpeechModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for TextToSpeechModelRust {}

action_base!(TextToSpeechModel);

impl qobject::TextToSpeechModel {
    fn text_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "text_to_speech", "text"))
    }
    fn text_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "text", Val::S(value.to_string()));
    }
    fn queue_mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "text_to_speech", "queueMode"))
    }
    fn queue_mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "text_to_speech",
            "queueMode",
            Val::S(value.to_string()),
        );
    }
    fn playback_rate_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackRate"))
    }
    fn playback_rate_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackRate", Val::F(value));
    }
    fn playback_volume_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackVolume"))
    }
    fn playback_volume_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackVolume", Val::F(value));
    }
    fn playback_pitch_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackPitch"))
    }
    fn playback_pitch_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackPitch", Val::F(value));
    }
}
// END IMPL TextToSpeechModel
// BEGIN IMPL RootModel
/// Rust state behind `RootModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct RootModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for RootModelRust {}

action_base!(RootModel);

impl qobject::RootModel {}
// END IMPL RootModel
// BEGIN IMPL ChangeModeModel
/// Rust state behind `ChangeModeModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct ChangeModeModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for ChangeModeModelRust {}

action_base!(ChangeModeModel);

impl qobject::ChangeModeModel {
    fn change_type_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "change_mode", "changeType"))
    }
    fn change_type_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "change_mode", "changeType", Val::S(value.to_string()));
    }
    fn target_modes_get(&self) -> QList<QVariant> {
        let (h, _a) = (self.handle(), self.rust().address);
        val_list(simple_get(h, "change_mode", "targetModes"))
    }
    fn target_modes_set(self: Pin<&mut Self>, value: &QList<QVariant>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "change_mode",
            "targetModes",
            val_from_variant(&QVariant::from(value)),
        );
    }
    fn add_target_mode(self: Pin<&mut Self>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "change_mode", "addTargetMode", &[]);
    }
    fn delete_target_mode(self: Pin<&mut Self>, a0: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(
            h,
            a,
            "change_mode",
            "deleteTargetMode",
            &[Val::I(i64::from(a0))],
        );
    }
    fn set_target_mode(self: Pin<&mut Self>, a0: &QString, a1: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(
            h,
            a,
            "change_mode",
            "setTargetMode",
            &[Val::S(a0.to_string()), Val::I(i64::from(a1))],
        );
    }
}
// END IMPL ChangeModeModel
// BEGIN IMPL HatButtonsModel
/// Rust state behind `HatButtonsModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct HatButtonsModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for HatButtonsModelRust {}

action_base!(HatButtonsModel);

impl qobject::HatButtonsModel {
    fn button_count_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "hat_buttons", "buttonCount"))
    }
    fn button_count_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        let count = i64::from(value);
        let changed = editor_call(h, "setButtonCount", |cx| {
            crate::action_editor_backend::hat_set_button_count(cx, count)
        });
        if changed == Some(true) {
            setter_changed(h, a, "setButtonCount", &["changed"], None);
        }
    }
    fn button_name(self: Pin<&mut Self>, a0: i32) -> QString {
        let (h, a) = (self.handle(), self.rust().address);
        val_qstring(simple_call(
            h,
            a,
            "hat_buttons",
            "buttonName",
            &[Val::I(i64::from(a0))],
        ))
    }
    fn actions_dropped_by(self: Pin<&mut Self>, a0: i32) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        editor_call(h, "actionsDroppedBy", |cx| {
            crate::action_editor_backend::hat_actions_dropped_by(cx, i64::from(a0))
        })
        .map_or(0, |n| i32::try_from(n).unwrap_or(0))
    }
}
// END IMPL HatButtonsModel
// BEGIN IMPL ChainModel
/// Rust state behind `ChainModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct ChainModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for ChainModelRust {}

action_base!(ChainModel);

impl qobject::ChainModel {
    fn chain_count_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "chain", "chainCount"))
    }
    fn timeout_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "chain", "timeout"))
    }
    fn timeout_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "chain", "timeout", Val::F(value));
    }
    fn add_sequence(self: Pin<&mut Self>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "chain", "addSequence", &[]);
    }
    fn remove_sequence(self: Pin<&mut Self>, a0: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "chain", "removeSequence", &[Val::I(i64::from(a0))]);
    }
}
// END IMPL ChainModel
