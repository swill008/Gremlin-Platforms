// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of the group B editors: Map to Keyboard, Send OSC and the two Axis Pair editors (the Rust sides are in
//! `action_editor_models/group_b.rs`, which declares this module). cxx-qt-build takes
//! one folder of bridge files per QML module, so it is in `src/` with the others.

use super::{
    DualAxisDeadzoneModelRust, MapToKeyboardModelRust, MergeAxisModelRust, SendOscModelRust,
};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        // BEGIN EDITOR MapToKeyboardModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, key_combination, cxx_name = "keyCombination", READ = key_combination_get, NOTIFY = changed)]
        // BEGIN BASE MapToKeyboardModel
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
        type MapToKeyboardModel = super::MapToKeyboardModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MapToKeyboardModel>);

        fn input_type_get(self: &MapToKeyboardModel) -> i32;

        fn name_get(self: &MapToKeyboardModel) -> QString;

        fn qml_path_get(self: &MapToKeyboardModel) -> QString;

        fn icon_get(self: &MapToKeyboardModel) -> QString;

        fn user_feedback_get(self: &MapToKeyboardModel) -> QList_QVariant;

        fn shared_with_get(self: &MapToKeyboardModel) -> QString;

        fn is_valid_get(self: &MapToKeyboardModel) -> bool;

        fn id_get(self: &MapToKeyboardModel) -> QString;

        fn sequence_index_get(self: &MapToKeyboardModel) -> i32;

        fn root_action_id_get(self: &MapToKeyboardModel) -> QString;

        fn last_in_container_get(self: &MapToKeyboardModel) -> bool;

        fn can_change_activation_get(self: &MapToKeyboardModel) -> bool;

        fn action_behavior_get(self: &MapToKeyboardModel) -> QString;

        fn compatible_actions_get(self: &MapToKeyboardModel) -> QStringList;

        fn action_label_get(self: &MapToKeyboardModel) -> QString;
        fn action_label_set(self: Pin<&mut MapToKeyboardModel>, value: &QString);

        fn activate_on_press_get(self: &MapToKeyboardModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MapToKeyboardModel>, value: bool);

        fn activate_on_release_get(self: &MapToKeyboardModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MapToKeyboardModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MapToKeyboardModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut MapToKeyboardModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut MapToKeyboardModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MapToKeyboardModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MapToKeyboardModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MapToKeyboardModel>, handle: u64, address: usize);
        // END BASE MapToKeyboardModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut MapToKeyboardModel>);

        fn key_combination_get(self: &MapToKeyboardModel) -> QString;

        #[qinvokable]
        #[cxx_name = "updateInputs"]
        fn update_inputs(self: Pin<&mut MapToKeyboardModel>, a0: &QList_QVariant);
        // END EDITOR MapToKeyboardModel
        // BEGIN EDITOR SendOscModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QList_QVariant, target_choices, cxx_name = "targetChoices", READ = target_choices_get, NOTIFY = target_changed)]
        #[qproperty(QString, cant_send_text, cxx_name = "cantSendText", READ = cant_send_text_get, NOTIFY = cant_send_text_changed)]
        #[qproperty(QString, target, cxx_name = "target", READ = target_get, WRITE = target_set, NOTIFY = target_changed)]
        #[qproperty(QString, address, cxx_name = "address", READ = address_get, WRITE = address_set, NOTIFY = address_changed)]
        #[qproperty(QString, address_error, cxx_name = "addressError", READ = address_error_get, NOTIFY = address_changed)]
        #[qproperty(QList_QVariant, values, cxx_name = "values", READ = values_get, NOTIFY = values_changed)]
        #[qproperty(f64, input_min, cxx_name = "inputMin", READ = input_min_get, WRITE = input_min_set, NOTIFY = input_min_changed)]
        #[qproperty(f64, input_max, cxx_name = "inputMax", READ = input_max_get, WRITE = input_max_set, NOTIFY = input_max_changed)]
        // BEGIN BASE SendOscModel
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
        type SendOscModel = super::SendOscModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut SendOscModel>);

        fn input_type_get(self: &SendOscModel) -> i32;

        fn name_get(self: &SendOscModel) -> QString;

        fn qml_path_get(self: &SendOscModel) -> QString;

        fn icon_get(self: &SendOscModel) -> QString;

        fn user_feedback_get(self: &SendOscModel) -> QList_QVariant;

        fn shared_with_get(self: &SendOscModel) -> QString;

        fn is_valid_get(self: &SendOscModel) -> bool;

        fn id_get(self: &SendOscModel) -> QString;

        fn sequence_index_get(self: &SendOscModel) -> i32;

        fn root_action_id_get(self: &SendOscModel) -> QString;

        fn last_in_container_get(self: &SendOscModel) -> bool;

        fn can_change_activation_get(self: &SendOscModel) -> bool;

        fn action_behavior_get(self: &SendOscModel) -> QString;

        fn compatible_actions_get(self: &SendOscModel) -> QStringList;

        fn action_label_get(self: &SendOscModel) -> QString;
        fn action_label_set(self: Pin<&mut SendOscModel>, value: &QString);

        fn activate_on_press_get(self: &SendOscModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut SendOscModel>, value: bool);

        fn activate_on_release_get(self: &SendOscModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut SendOscModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &SendOscModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut SendOscModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut SendOscModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut SendOscModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut SendOscModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut SendOscModel>, handle: u64, address: usize);
        // END BASE SendOscModel

        #[qsignal]
        #[cxx_name = "targetChanged"]
        fn target_changed(self: Pin<&mut SendOscModel>);

        #[qsignal]
        #[cxx_name = "addressChanged"]
        fn address_changed(self: Pin<&mut SendOscModel>);

        #[qsignal]
        #[cxx_name = "valuesChanged"]
        fn values_changed(self: Pin<&mut SendOscModel>);

        #[qsignal]
        #[cxx_name = "inputMinChanged"]
        fn input_min_changed(self: Pin<&mut SendOscModel>);

        #[qsignal]
        #[cxx_name = "inputMaxChanged"]
        fn input_max_changed(self: Pin<&mut SendOscModel>);

        #[qsignal]
        #[cxx_name = "cantSendTextChanged"]
        fn cant_send_text_changed(self: Pin<&mut SendOscModel>);

        fn target_choices_get(self: &SendOscModel) -> QList_QVariant;

        fn cant_send_text_get(self: &SendOscModel) -> QString;

        fn target_get(self: &SendOscModel) -> QString;
        fn target_set(self: Pin<&mut SendOscModel>, value: &QString);

        fn address_get(self: &SendOscModel) -> QString;
        fn address_set(self: Pin<&mut SendOscModel>, value: &QString);

        fn address_error_get(self: &SendOscModel) -> QString;

        fn values_get(self: &SendOscModel) -> QList_QVariant;

        fn input_min_get(self: &SendOscModel) -> f64;
        fn input_min_set(self: Pin<&mut SendOscModel>, value: f64);

        fn input_max_get(self: &SendOscModel) -> f64;
        fn input_max_set(self: Pin<&mut SendOscModel>, value: f64);

        #[qinvokable]
        #[cxx_name = "addValue"]
        fn add_value(self: Pin<&mut SendOscModel>);

        #[qinvokable]
        #[cxx_name = "removeValue"]
        fn remove_value(self: Pin<&mut SendOscModel>, a0: i32);

        #[qinvokable]
        #[cxx_name = "setValueField"]
        fn set_value_field(self: Pin<&mut SendOscModel>, a0: i32, a1: &QString, a2: &QString);

        #[qinvokable]
        #[cxx_name = "_targets_changed"]
        fn _targets_changed(self: Pin<&mut SendOscModel>);
        // END EDITOR SendOscModel
        // BEGIN EDITOR MergeAxisModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, operation_list, cxx_name = "operationList", READ = operation_list_get, NOTIFY = model_changed)]
        #[qproperty(QVariant, merge_action_list, cxx_name = "mergeActionList", READ = merge_action_list_get, NOTIFY = model_changed)]
        #[qproperty(QString, label, cxx_name = "label", READ = label_get, WRITE = label_set, NOTIFY = model_changed)]
        #[qproperty(QString, merge_action, cxx_name = "mergeAction", READ = merge_action_get, WRITE = merge_action_set, NOTIFY = model_changed)]
        #[qproperty(QVariant, first_axis, cxx_name = "firstAxis", READ = first_axis_get, WRITE = first_axis_set, NOTIFY = model_changed)]
        #[qproperty(QVariant, second_axis, cxx_name = "secondAxis", READ = second_axis_get, WRITE = second_axis_set, NOTIFY = model_changed)]
        #[qproperty(QString, operation, cxx_name = "operation", READ = operation_get, WRITE = operation_set, NOTIFY = model_changed)]
        // BEGIN BASE MergeAxisModel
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
        type MergeAxisModel = super::MergeAxisModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MergeAxisModel>);

        fn input_type_get(self: &MergeAxisModel) -> i32;

        fn name_get(self: &MergeAxisModel) -> QString;

        fn qml_path_get(self: &MergeAxisModel) -> QString;

        fn icon_get(self: &MergeAxisModel) -> QString;

        fn user_feedback_get(self: &MergeAxisModel) -> QList_QVariant;

        fn shared_with_get(self: &MergeAxisModel) -> QString;

        fn is_valid_get(self: &MergeAxisModel) -> bool;

        fn id_get(self: &MergeAxisModel) -> QString;

        fn sequence_index_get(self: &MergeAxisModel) -> i32;

        fn root_action_id_get(self: &MergeAxisModel) -> QString;

        fn last_in_container_get(self: &MergeAxisModel) -> bool;

        fn can_change_activation_get(self: &MergeAxisModel) -> bool;

        fn action_behavior_get(self: &MergeAxisModel) -> QString;

        fn compatible_actions_get(self: &MergeAxisModel) -> QStringList;

        fn action_label_get(self: &MergeAxisModel) -> QString;
        fn action_label_set(self: Pin<&mut MergeAxisModel>, value: &QString);

        fn activate_on_press_get(self: &MergeAxisModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MergeAxisModel>, value: bool);

        fn activate_on_release_get(self: &MergeAxisModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MergeAxisModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MergeAxisModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut MergeAxisModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut MergeAxisModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MergeAxisModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MergeAxisModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MergeAxisModel>, handle: u64, address: usize);
        // END BASE MergeAxisModel

        #[qsignal]
        #[cxx_name = "modelChanged"]
        fn model_changed(self: Pin<&mut MergeAxisModel>);

        fn operation_list_get(self: &MergeAxisModel) -> QVariant;

        fn merge_action_list_get(self: &MergeAxisModel) -> QVariant;

        fn label_get(self: &MergeAxisModel) -> QString;
        fn label_set(self: Pin<&mut MergeAxisModel>, value: &QString);

        fn merge_action_get(self: &MergeAxisModel) -> QString;
        fn merge_action_set(self: Pin<&mut MergeAxisModel>, value: &QString);

        fn first_axis_get(self: &MergeAxisModel) -> QVariant;
        fn first_axis_set(self: Pin<&mut MergeAxisModel>, value: &QVariant);

        fn second_axis_get(self: &MergeAxisModel) -> QVariant;
        fn second_axis_set(self: Pin<&mut MergeAxisModel>, value: &QVariant);

        fn operation_get(self: &MergeAxisModel) -> QString;
        fn operation_set(self: Pin<&mut MergeAxisModel>, value: &QString);

        #[qinvokable]
        #[cxx_name = "newMergeAxis"]
        fn new_merge_axis(self: Pin<&mut MergeAxisModel>);
        // END EDITOR MergeAxisModel
        // BEGIN EDITOR DualAxisDeadzoneModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, deadzone_action_list, cxx_name = "deadzoneActionList", READ = deadzone_action_list_get, NOTIFY = model_changed)]
        #[qproperty(f64, inner_deadzone, cxx_name = "innerDeadzone", READ = inner_deadzone_get, WRITE = inner_deadzone_set, NOTIFY = model_changed)]
        #[qproperty(QString, label, cxx_name = "label", READ = label_get, WRITE = label_set, NOTIFY = model_changed)]
        #[qproperty(f64, outer_deadzone, cxx_name = "outerDeadzone", READ = outer_deadzone_get, WRITE = outer_deadzone_set, NOTIFY = model_changed)]
        #[qproperty(QVariant, axis1, cxx_name = "axis1", READ = axis1_get, WRITE = axis1_set, NOTIFY = model_changed)]
        #[qproperty(QVariant, axis2, cxx_name = "axis2", READ = axis2_get, WRITE = axis2_set, NOTIFY = model_changed)]
        #[qproperty(QString, deadzone, cxx_name = "deadzone", READ = deadzone_get, WRITE = deadzone_set, NOTIFY = model_changed)]
        // BEGIN BASE DualAxisDeadzoneModel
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
        type DualAxisDeadzoneModel = super::DualAxisDeadzoneModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut DualAxisDeadzoneModel>);

        fn input_type_get(self: &DualAxisDeadzoneModel) -> i32;

        fn name_get(self: &DualAxisDeadzoneModel) -> QString;

        fn qml_path_get(self: &DualAxisDeadzoneModel) -> QString;

        fn icon_get(self: &DualAxisDeadzoneModel) -> QString;

        fn user_feedback_get(self: &DualAxisDeadzoneModel) -> QList_QVariant;

        fn shared_with_get(self: &DualAxisDeadzoneModel) -> QString;

        fn is_valid_get(self: &DualAxisDeadzoneModel) -> bool;

        fn id_get(self: &DualAxisDeadzoneModel) -> QString;

        fn sequence_index_get(self: &DualAxisDeadzoneModel) -> i32;

        fn root_action_id_get(self: &DualAxisDeadzoneModel) -> QString;

        fn last_in_container_get(self: &DualAxisDeadzoneModel) -> bool;

        fn can_change_activation_get(self: &DualAxisDeadzoneModel) -> bool;

        fn action_behavior_get(self: &DualAxisDeadzoneModel) -> QString;

        fn compatible_actions_get(self: &DualAxisDeadzoneModel) -> QStringList;

        fn action_label_get(self: &DualAxisDeadzoneModel) -> QString;
        fn action_label_set(self: Pin<&mut DualAxisDeadzoneModel>, value: &QString);

        fn activate_on_press_get(self: &DualAxisDeadzoneModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut DualAxisDeadzoneModel>, value: bool);

        fn activate_on_release_get(self: &DualAxisDeadzoneModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut DualAxisDeadzoneModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &DualAxisDeadzoneModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut DualAxisDeadzoneModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut DualAxisDeadzoneModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut DualAxisDeadzoneModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut DualAxisDeadzoneModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut DualAxisDeadzoneModel>, handle: u64, address: usize);
        // END BASE DualAxisDeadzoneModel

        #[qsignal]
        #[cxx_name = "modelChanged"]
        fn model_changed(self: Pin<&mut DualAxisDeadzoneModel>);

        fn deadzone_action_list_get(self: &DualAxisDeadzoneModel) -> QVariant;

        fn inner_deadzone_get(self: &DualAxisDeadzoneModel) -> f64;
        fn inner_deadzone_set(self: Pin<&mut DualAxisDeadzoneModel>, value: f64);

        fn label_get(self: &DualAxisDeadzoneModel) -> QString;
        fn label_set(self: Pin<&mut DualAxisDeadzoneModel>, value: &QString);

        fn outer_deadzone_get(self: &DualAxisDeadzoneModel) -> f64;
        fn outer_deadzone_set(self: Pin<&mut DualAxisDeadzoneModel>, value: f64);

        fn axis1_get(self: &DualAxisDeadzoneModel) -> QVariant;
        fn axis1_set(self: Pin<&mut DualAxisDeadzoneModel>, value: &QVariant);

        fn axis2_get(self: &DualAxisDeadzoneModel) -> QVariant;
        fn axis2_set(self: Pin<&mut DualAxisDeadzoneModel>, value: &QVariant);

        fn deadzone_get(self: &DualAxisDeadzoneModel) -> QString;
        fn deadzone_set(self: Pin<&mut DualAxisDeadzoneModel>, value: &QString);

        #[qinvokable]
        #[cxx_name = "newDeadzone"]
        fn new_deadzone(self: Pin<&mut DualAxisDeadzoneModel>);
        // END EDITOR DualAxisDeadzoneModel
    }
}
