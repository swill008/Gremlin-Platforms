// SPDX-License-Identifier: GPL-3.0-only

// The bridge and Rust impl of the hand-written
// editor models of group B (H24 part b step 6.2): Map to Keyboard, Send OSC
// and the two Axis Pair editors. The bridges are kept by hand (kind
// `custom`); the rules are in `crate::action_editors::{map_to_keyboard, send_osc,
// axis_pair}`. Each call reads the data through the backend's typed calls, runs the rule
// with no borrow across a backend call, writes the changes back before anything is
// replayed, then replays the rule's effects in Python's order (see `action_editor_host`).

use super::*;
use super::qobject as shims;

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

use crate::action_editor_backend::axis_pair::SwitchFacts;
use crate::action_editor_backend::map_to_keyboard::{code_of, KeyCode};
use crate::action_editor_backend::send_osc::OscChanges;
use crate::action_editors::axis_pair::{AxisId, AxisPairEditor};
use crate::action_editors::map_to_keyboard::MapToKeyboardEditor;
use crate::action_editors::send_osc::{SendOscEditor, Target, ValueRow, REPLY};

// ---- Map to Keyboard ----------------------------------------------------------------------

/// Rust state behind `MapToKeyboardModel`.
#[derive(Default)]
pub struct MapToKeyboardModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToKeyboardModelRust {}

action_base!(MapToKeyboardModel);

impl qobject::MapToKeyboardModel {
    fn key_combination_get(&self) -> QString {
        let names = editor_call(self.handle(), "keyCombination", |cx| {
            cx.backend.keyboard()?.keys(cx)
        });
        let editor = MapToKeyboardEditor::new(names.unwrap_or_default());
        QString::from(editor.key_combination().as_str())
    }

    fn update_inputs(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let handle = self.handle();
        let events = match json_list(data) {
            Value::Array(events) => events,
            _ => Vec::new(),
        };
        // Esc held: the listener sends no inputs; the rule keeps the current keys.
        if events.is_empty() {
            let mut editor = MapToKeyboardEditor::new(Vec::new());
            host::finish(
                handle,
                "updateInputs",
                editor.update_inputs(&[]),
                &mut self.sink(),
            );
            return;
        }
        // The recorded codes (`event.identifier`) and the keys the key table makes of them
        // (a raise there happens before any change).
        let found = editor_try(handle, |cx| {
            let codes = events
                .iter()
                .map(|e| code_of(e.get("identifier").unwrap_or(&Value::Null)))
                .collect::<Result<Vec<KeyCode>, EditorError>>()?;
            let (current, resolved) = cx.backend.keyboard()?.resolve(cx, &codes)?;
            Ok((codes, current, resolved))
        });
        // An editor whose binding is gone reads no keys.
        let (codes, current, resolved) = match found {
            Ok(found) => found.unwrap_or_default(),
            Err(e) => {
                log::error!("updateInputs raised: {e}");
                return;
            }
        };
        let mut editor = MapToKeyboardEditor::new(current);
        let outcome = editor.update_inputs(&resolved);
        // `data.keys = ...` goes in before the signals (an assignment counts the edit when
        // the keys differ, as Python's own did).
        let ordered: Vec<KeyCode> = editor
            .keys()
            .iter()
            .filter_map(|name| {
                resolved
                    .iter()
                    .position(|k| &k.name == name)
                    .map(|i| codes[i])
            })
            .collect();
        editor_call(handle, "updateInputs", |cx| {
            cx.backend.keyboard()?.write(cx, &ordered)
        });
        host::finish(handle, "updateInputs", outcome, &mut self.sink());
    }
}

// ---- Send OSC -----------------------------------------------------------------------------

/// Rust state behind `SendOscModel`.
#[derive(Default)]
pub struct SendOscModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for SendOscModelRust {}

action_base!(SendOscModel);

/// When a step reads the targets file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Targets {
    Always,
    Never,
    UnlessReply,
}

/// What the editor holds of the action, to tell what a rule changed.
#[derive(Clone, PartialEq)]
struct OscFields {
    target: String,
    target_name: String,
    address: String,
    values: Vec<ValueRow>,
    input_min: f64,
    input_max: f64,
}

impl OscFields {
    fn of(editor: &SendOscEditor) -> Self {
        OscFields {
            target: editor.target().to_owned(),
            target_name: editor.target_name().to_owned(),
            address: editor.address().to_owned(),
            values: editor.values().to_vec(),
            input_min: editor.input_min(),
            input_max: editor.input_max(),
        }
    }
}

/// The editor on the action's data as it is now (`osc_state`). An editor whose binding is
/// gone reads as an empty action (limits 0 to 1).
fn osc_editor(handle: Handle, what: &str) -> Option<SendOscEditor> {
    let state = match editor_try(handle, |cx| cx.backend.osc()?.state(cx)) {
        Ok(state) => state,
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    Some(match state {
        Some(s) => SendOscEditor::new(
            s.target,
            s.target_name,
            s.address,
            s.values,
            s.input_min,
            s.input_max,
        ),
        None => SendOscEditor::new(
            String::new(),
            String::new(),
            String::new(),
            Vec::new(),
            0.0,
            1.0,
        ),
    })
}

/// The targets of the OSC device file (`_targets()`), read now.
fn osc_targets(handle: Handle, what: &str) -> Option<Vec<Target>> {
    let found = match editor_try(handle, |cx| Ok(cx.backend.osc()?.targets())) {
        Ok(found) => found.unwrap_or_default(),
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    Some(
        found
            .into_iter()
            .map(|t| Target {
                id: t.id,
                name: t.name,
                host: t.host,
                port: t.port,
            })
            .collect(),
    )
}

/// What a rule changed, back into the action's data (before the effects are replayed): by
/// assignment, which counts the edit as Python's own did; a target through the data's own
/// setter, which clears and refreshes the saved name.
fn osc_write(handle: Handle, what: &str, before: &OscFields, editor: &SendOscEditor) {
    let after = OscFields::of(editor);
    if &after == before {
        return;
    }
    let mut changed = OscChanges::default();
    if after.target != before.target {
        changed.target = Some(after.target);
    } else if after.target_name != before.target_name {
        changed.target_name = Some(after.target_name);
    }
    if after.address != before.address {
        changed.address = Some(after.address);
    }
    if after.values != before.values {
        changed.values = Some(after.values);
    }
    if after.input_min != before.input_min {
        changed.input_min = Some(after.input_min);
    }
    if after.input_max != before.input_max {
        changed.input_max = Some(after.input_max);
    }
    editor_call(handle, what, |cx| cx.backend.osc()?.write(cx, &changed));
}

impl qobject::SendOscModel {
    /// One rule on the data as it is now: read, run, write back, replay.
    fn osc_step<T>(
        &self,
        slot: &str,
        reads: Targets,
        f: impl FnOnce(&mut SendOscEditor, &[Target]) -> Outcome<T>,
    ) -> Option<T> {
        let handle = self.handle();
        let mut targets = Vec::new();
        if reads == Targets::Always {
            targets = osc_targets(handle, slot)?;
        }
        let mut editor = osc_editor(handle, slot)?;
        // Python's `refresh_target_name` reads the file unless the target is "reply".
        if reads == Targets::UnlessReply && editor.target() != REPLY {
            targets = osc_targets(handle, slot)?;
        }
        let before = OscFields::of(&editor);
        let outcome = f(&mut editor, &targets);
        osc_write(handle, slot, &before, &editor);
        host::finish(handle, slot, outcome, &mut self.sink())
    }

    fn osc_read<T>(&self, slot: &str, f: impl FnOnce(&SendOscEditor) -> T) -> Option<T> {
        osc_editor(self.handle(), slot).map(|e| f(&e))
    }

    fn target_choices_get(&self) -> QList<QVariant> {
        let found = self.osc_step("targetChoices", Targets::Always, |e, targets| {
            e.target_choices(targets)
        });
        let mut list = QList::<QVariant>::default();
        for choice in found.into_iter().flatten() {
            list.append(variant_of(&choice));
        }
        list
    }

    fn cant_send_text_get(&self) -> QString {
        let text = editor_call(self.handle(), "cantSendText", |cx| {
            cx.backend.osc()?.cant_send_text(cx)
        });
        QString::from(text.unwrap_or_default().as_str())
    }

    fn target_get(&self) -> QString {
        self.osc_read("target", |e| QString::from(e.target()))
            .unwrap_or_default()
    }

    fn target_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        // The data's own setter reads the targets file (once, and only when the target
        // changes and is not "reply"), as Python's did.
        self.osc_step("target", Targets::Never, |e, targets| {
            e.set_target(&value, targets)
        });
    }

    fn address_get(&self) -> QString {
        self.osc_read("address", |e| QString::from(e.address()))
            .unwrap_or_default()
    }

    fn address_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.osc_step("address", Targets::Never, |e, _| e.set_address(&value));
    }

    fn address_error_get(&self) -> QString {
        self.osc_read("addressError", |e| {
            QString::from(e.address_error().as_str())
        })
        .unwrap_or_default()
    }

    fn values_get(&self) -> QList<QVariant> {
        let mut list = QList::<QVariant>::default();
        for row in self
            .osc_read("values", |e| e.values().to_vec())
            .unwrap_or_default()
        {
            list.append(variant_of(&row.json()));
        }
        list
    }

    fn input_min_get(&self) -> f64 {
        self.osc_read("inputMin", SendOscEditor::input_min)
            .unwrap_or_default()
    }

    fn input_min_set(self: Pin<&mut Self>, value: f64) {
        self.osc_step("inputMin", Targets::Never, |e, _| e.set_input_min(value));
    }

    fn input_max_get(&self) -> f64 {
        self.osc_read("inputMax", SendOscEditor::input_max)
            .unwrap_or_default()
    }

    fn input_max_set(self: Pin<&mut Self>, value: f64) {
        self.osc_step("inputMax", Targets::Never, |e, _| e.set_input_max(value));
    }

    fn add_value(self: Pin<&mut Self>) {
        self.osc_step("addValue", Targets::Never, |e, _| e.add_value());
    }

    fn remove_value(self: Pin<&mut Self>, a0: i32) {
        self.osc_step("removeValue", Targets::Never, |e, _| {
            e.remove_value(i64::from(a0))
        });
    }

    fn set_value_field(self: Pin<&mut Self>, a0: i32, a1: &QString, a2: &QString) {
        let (field, text) = (a1.to_string(), a2.to_string());
        self.osc_step("setValueField", Targets::Never, |e, _| {
            e.set_value_field(i64::from(a0), &field, &text)
        });
    }

    /// `_targets_changed`: a target was renamed in OSC Setup (the backend connects
    /// `oscServerSettingsChanged` to it).
    fn _targets_changed(self: Pin<&mut Self>) {
        self.osc_step("_targets_changed", Targets::UnlessReply, |e, targets| {
            e.targets_changed(targets)
        });
    }
}

// ---- Axis Pair (Merge Axis and Dual Axis Deadzone) ------------------------------------------

/// An axis index (1 or 2) as the backend takes it.
fn ap_index(idx: usize) -> i64 {
    i64::try_from(idx).unwrap_or_default()
}

/// Replays an axis flow. A raise in one of its backend lines (`library.get_action` ...)
/// stops the rest, as Python's exception did; it is logged as `<slot> raised: ...`.
struct AxisSink {
    address: usize,
    slot: String,
    failed: bool,
}

impl Sink for AxisSink {
    fn signal(&mut self, name: &'static str) {
        // The view's own `changed` went out when its fields were set (see `ap_view_write`).
        if self.failed || name == "axis1View.changed" || name == "axis2View.changed" {
            return;
        }
        emit(self.address, name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        log::error!("no signal {name}[{index}]");
    }

    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        if self.failed {
            return;
        }
        let done = if name == "binding.rootActionChanged" {
            host::typed_try(|be| {
                be.root_action_changed(handle);
                Ok(Some(()))
            })
        } else {
            editor_try(handle, |cx| {
                cx.backend.axis_pair()?.of(cx)?.rule_line(cx, name, arg)
            })
        };
        if let Err(e) = done {
            log::error!("{} raised: {e}", self.slot);
            self.failed = true;
        }
    }
}

/// The axes and their views as they are now (an editor whose binding is gone has none).
fn ap_editor(handle: Handle, slot: &str) -> Option<AxisPairEditor> {
    let state = editor_try(handle, |cx| cx.backend.axis_pair()?.of(cx)?.state(cx));
    match state {
        Ok(state) => {
            let state = state.unwrap_or_default();
            Some(AxisPairEditor::with_views(state.axes, state.views))
        }
        Err(e) => {
            log::error!("{slot} raised: {e}");
            None
        }
    }
}

/// `firstAxis` / `secondAxis` read: the one view object, brought up to the axis.
fn ap_show(handle: Handle, address: usize, idx: usize, slot: &str) -> QVariant {
    let Some(mut editor) = ap_editor(handle, slot) else {
        return QVariant::default();
    };
    let outcome = editor.show(idx);
    if !outcome.effects.is_empty() {
        editor_call(handle, slot, |cx| {
            cx.backend
                .axis_pair()?
                .of(cx)?
                .view_write(cx, ap_index(idx), editor.view(idx))
        });
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
    let found = editor_call(handle, slot, |cx| {
        Ok(cx
            .backend
            .axis_pair()?
            .of(cx)?
            .view_address(cx, ap_index(idx)))
    });
    shims::editor_object_variant(usize::try_from(found.unwrap_or(0)).unwrap_or(0))
}

/// `firstAxis = value` / `secondAxis = value`: a copy of the page's input.
fn ap_set(handle: Handle, address: usize, idx: usize, value: &QVariant, slot: &str) {
    let object = shims::editor_variant_object(value);
    let object = u64::try_from(object).unwrap_or(0);
    let axis = match editor_try(handle, |cx| {
        Ok(cx.backend.axis_pair()?.of(cx)?.axis_of(object))
    }) {
        Ok(axis) => axis.unwrap_or_default(),
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return;
        }
    };
    let Some(mut editor) = ap_editor(handle, slot) else {
        return;
    };
    let outcome = editor.set_axis(idx, axis.clone());
    if !outcome.effects.is_empty() {
        editor_call(handle, slot, |cx| {
            cx.backend
                .axis_pair()?
                .of(cx)?
                .axis_write(cx, ap_index(idx), &axis)
        });
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
}

/// Shows the instance `uuid` in this editor's place (`switch_instance`).
fn ap_switch(handle: Handle, address: usize, uuid: &str, slot: &str) {
    let facts = editor_try(handle, |cx| {
        cx.backend.axis_pair()?.of(cx)?.switch_facts(cx, uuid)
    });
    // An editor whose binding is gone knows nothing of the instance.
    let (same, used, here, seq) = match facts {
        Ok(Some(SwitchFacts::Same)) => (true, false, AxisId::default(), 0),
        Ok(Some(SwitchFacts::Other { used, here, seq })) => {
            (false, used, here, i64::try_from(seq).unwrap_or_default())
        }
        Ok(None) => (false, false, AxisId::default(), 0),
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return;
        }
    };
    let Some(mut editor) = ap_editor(handle, slot) else {
        return;
    };
    let before = [editor.axis(1).clone(), editor.axis(2).clone()];
    let outcome = editor.switch_instance(uuid, same, used, &here, seq);
    // This input comes off the instance left behind before the picked one is looked up.
    for idx in 1..=2 {
        if editor.axis(idx) != &before[idx - 1] {
            editor_call(handle, slot, |cx| {
                cx.backend
                    .axis_pair()?
                    .of(cx)?
                    .axis_write(cx, ap_index(idx), editor.axis(idx))
            });
        }
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
}

/// "+": always a new instance, then shown as when picked from the list.
fn ap_new(handle: Handle, address: usize, slot: &str) {
    match editor_try(handle, |cx| {
        cx.backend.axis_pair()?.of(cx)?.new_instance(cx)
    }) {
        Ok(Some(Some(id))) => ap_switch(handle, address, &id, slot),
        Ok(_) => {}
        Err(e) => log::error!("{slot} raised: {e}"),
    }
}

/// A list the editor hands QML (a selection model owned by the editor): `list` gives its
/// address.
fn ap_list(
    handle: Handle,
    slot: &str,
    list: impl FnOnce(&CallCx<'_>) -> Result<u64, EditorError>,
) -> QVariant {
    let found = editor_call(handle, slot, list).unwrap_or(0);
    shims::editor_object_variant(usize::try_from(found).unwrap_or(0))
}

/// Rust state behind `MergeAxisModel`.
#[derive(Default)]
pub struct MergeAxisModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MergeAxisModelRust {}

action_base!(MergeAxisModel);

impl qobject::MergeAxisModel {
    fn operation_list_get(&self) -> QVariant {
        ap_list(self.handle(), "operationList", |cx| {
            Ok(cx.backend.axis_pair()?.operation_list(cx))
        })
    }

    fn merge_action_list_get(&self) -> QVariant {
        ap_list(self.handle(), "mergeActionList", |cx| {
            cx.backend.axis_pair()?.of(cx)?.pick_list(cx)
        })
    }

    fn label_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "merge_axis", "label"))
    }

    fn label_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "merge_axis",
            "label",
            Val::S(value.to_string()),
        );
    }

    fn merge_action_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), BaseProp::Id))
    }

    fn merge_action_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        ap_switch(self.handle(), address, &value.to_string(), "mergeAction");
    }

    fn first_axis_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 1, "firstAxis")
    }

    fn first_axis_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 1, value, "firstAxis");
    }

    fn second_axis_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 2, "secondAxis")
    }

    fn second_axis_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 2, value, "secondAxis");
    }

    fn operation_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "merge_axis", "operation"))
    }

    fn operation_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "merge_axis",
            "operation",
            Val::S(value.to_string()),
        );
    }

    fn new_merge_axis(self: Pin<&mut Self>) {
        let address = self.rust().address;
        ap_new(self.handle(), address, "newMergeAxis");
    }
}

/// Rust state behind `DualAxisDeadzoneModel`.
#[derive(Default)]
pub struct DualAxisDeadzoneModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for DualAxisDeadzoneModelRust {}

action_base!(DualAxisDeadzoneModel);

impl qobject::DualAxisDeadzoneModel {
    fn new_deadzone(self: Pin<&mut Self>) {
        let address = self.rust().address;
        ap_new(self.handle(), address, "newDeadzone");
    }

    fn deadzone_action_list_get(&self) -> QVariant {
        ap_list(self.handle(), "deadzoneActionList", |cx| {
            cx.backend.axis_pair()?.of(cx)?.pick_list(cx)
        })
    }

    fn inner_deadzone_get(&self) -> f64 {
        val_f64(simple_get(
            self.handle(),
            "dual_axis_deadzone",
            "innerDeadzone",
        ))
    }

    fn inner_deadzone_set(self: Pin<&mut Self>, value: f64) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "innerDeadzone",
            Val::F(value),
        );
    }

    fn label_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "dual_axis_deadzone", "label"))
    }

    fn label_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "label",
            Val::S(value.to_string()),
        );
    }

    fn outer_deadzone_get(&self) -> f64 {
        val_f64(simple_get(
            self.handle(),
            "dual_axis_deadzone",
            "outerDeadzone",
        ))
    }

    fn outer_deadzone_set(self: Pin<&mut Self>, value: f64) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "outerDeadzone",
            Val::F(value),
        );
    }

    fn axis1_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 1, "axis1")
    }

    fn axis1_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 1, value, "axis1");
    }

    fn axis2_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 2, "axis2")
    }

    fn axis2_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 2, value, "axis2");
    }

    fn deadzone_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), BaseProp::Id))
    }

    fn deadzone_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        ap_switch(self.handle(), address, &value.to_string(), "deadzone");
    }
}
