// SPDX-License-Identifier: GPL-3.0-only

// The table-driven editors of the mapping actions (Map to vJoy, Axis Sensitivity, Map to
// Mouse, Map to Logical Device, Map to Xbox): each one's bridge and its Rust impl (kept by
// hand; the rules are in `action_editors/simple.rs`).

use super::*;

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
        // BEGIN EDITOR MapToVjoyModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, vjoy_device_id, cxx_name = "vjoyDeviceId", READ = vjoy_device_id_get, WRITE = vjoy_device_id_set, NOTIFY = vjoy_device_id_changed)]
        #[qproperty(i32, vjoy_input_id, cxx_name = "vjoyInputId", READ = vjoy_input_id_get, WRITE = vjoy_input_id_set, NOTIFY = vjoy_input_id_changed)]
        #[qproperty(QString, vjoy_input_type, cxx_name = "vjoyInputType", READ = vjoy_input_type_get, WRITE = vjoy_input_type_set, NOTIFY = input_type_changed)]
        #[qproperty(QString, axis_mode, cxx_name = "axisMode", READ = axis_mode_get, WRITE = axis_mode_set, NOTIFY = axis_mode_changed)]
        #[qproperty(f64, axis_scaling, cxx_name = "axisScaling", READ = axis_scaling_get, WRITE = axis_scaling_set, NOTIFY = axis_scaling_changed)]
        #[qproperty(bool, button_inverted, cxx_name = "buttonInverted", READ = button_inverted_get, WRITE = button_inverted_set, NOTIFY = button_inverted_changed)]
        // 05 S185, S186 (hand-written: the frozen Python model has neither).
        #[qproperty(QString, vjoy_hat_direction, cxx_name = "vjoyHatDirection", READ = vjoy_hat_direction_get, WRITE = vjoy_hat_direction_set, NOTIFY = vjoy_hat_direction_changed)]
        #[qproperty(QString, axis_button_end, cxx_name = "axisButtonEnd", READ = axis_button_end_get, WRITE = axis_button_end_set, NOTIFY = axis_button_end_changed)]
        // BEGIN BASE MapToVjoyModel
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
        type MapToVjoyModel = super::MapToVjoyModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MapToVjoyModel>);

        fn input_type_get(self: &MapToVjoyModel) -> i32;

        fn name_get(self: &MapToVjoyModel) -> QString;

        fn qml_path_get(self: &MapToVjoyModel) -> QString;

        fn icon_get(self: &MapToVjoyModel) -> QString;

        fn user_feedback_get(self: &MapToVjoyModel) -> QList_QVariant;

        fn shared_with_get(self: &MapToVjoyModel) -> QString;

        fn is_valid_get(self: &MapToVjoyModel) -> bool;

        fn id_get(self: &MapToVjoyModel) -> QString;

        fn sequence_index_get(self: &MapToVjoyModel) -> i32;

        fn root_action_id_get(self: &MapToVjoyModel) -> QString;

        fn last_in_container_get(self: &MapToVjoyModel) -> bool;

        fn can_change_activation_get(self: &MapToVjoyModel) -> bool;

        fn action_behavior_get(self: &MapToVjoyModel) -> QString;

        fn compatible_actions_get(self: &MapToVjoyModel) -> QStringList;

        fn action_label_get(self: &MapToVjoyModel) -> QString;
        fn action_label_set(self: Pin<&mut MapToVjoyModel>, value: &QString);

        fn activate_on_press_get(self: &MapToVjoyModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MapToVjoyModel>, value: bool);

        fn activate_on_release_get(self: &MapToVjoyModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MapToVjoyModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MapToVjoyModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut MapToVjoyModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut MapToVjoyModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MapToVjoyModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MapToVjoyModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MapToVjoyModel>, handle: u64, address: usize);
        // END BASE MapToVjoyModel

        #[qsignal]
        #[cxx_name = "vjoyDeviceIdChanged"]
        fn vjoy_device_id_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "vjoyInputIdChanged"]
        fn vjoy_input_id_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "inputTypeChanged"]
        fn input_type_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "axisModeChanged"]
        fn axis_mode_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "axisScalingChanged"]
        fn axis_scaling_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "buttonInvertedChanged"]
        fn button_inverted_changed(self: Pin<&mut MapToVjoyModel>);

        fn vjoy_device_id_get(self: &MapToVjoyModel) -> i32;
        fn vjoy_device_id_set(self: Pin<&mut MapToVjoyModel>, value: i32);

        fn vjoy_input_id_get(self: &MapToVjoyModel) -> i32;
        fn vjoy_input_id_set(self: Pin<&mut MapToVjoyModel>, value: i32);

        fn vjoy_input_type_get(self: &MapToVjoyModel) -> QString;
        fn vjoy_input_type_set(self: Pin<&mut MapToVjoyModel>, value: &QString);

        fn axis_mode_get(self: &MapToVjoyModel) -> QString;
        fn axis_mode_set(self: Pin<&mut MapToVjoyModel>, value: &QString);

        fn axis_scaling_get(self: &MapToVjoyModel) -> f64;
        fn axis_scaling_set(self: Pin<&mut MapToVjoyModel>, value: f64);

        fn button_inverted_get(self: &MapToVjoyModel) -> bool;
        fn button_inverted_set(self: Pin<&mut MapToVjoyModel>, value: bool);

        // 05 S185, S186 (hand-written: the frozen Python model has neither).
        #[qsignal]
        #[cxx_name = "vjoyHatDirectionChanged"]
        fn vjoy_hat_direction_changed(self: Pin<&mut MapToVjoyModel>);

        #[qsignal]
        #[cxx_name = "axisButtonEndChanged"]
        fn axis_button_end_changed(self: Pin<&mut MapToVjoyModel>);

        fn vjoy_hat_direction_get(self: &MapToVjoyModel) -> QString;
        fn vjoy_hat_direction_set(self: Pin<&mut MapToVjoyModel>, value: &QString);

        fn axis_button_end_get(self: &MapToVjoyModel) -> QString;
        fn axis_button_end_set(self: Pin<&mut MapToVjoyModel>, value: &QString);
        // END EDITOR MapToVjoyModel
        // BEGIN EDITOR AxisSensitivityModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, shape, cxx_name = "shape", READ = shape_get, WRITE = shape_set, NOTIFY = changed)]
        #[qproperty(QString, gentle_end, cxx_name = "gentleEnd", READ = gentle_end_get, WRITE = gentle_end_set, NOTIFY = changed)]
        #[qproperty(i32, curvature, cxx_name = "curvature", READ = curvature_get, WRITE = curvature_set, NOTIFY = changed)]
        #[qproperty(i32, output_range, cxx_name = "outputRange", READ = output_range_get, WRITE = output_range_set, NOTIFY = changed)]
        #[qproperty(QList_QVariant, graph_values, cxx_name = "graphValues", READ = graph_values_get, NOTIFY = changed)]
        // BEGIN BASE AxisSensitivityModel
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
        type AxisSensitivityModel = super::AxisSensitivityModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut AxisSensitivityModel>);

        fn input_type_get(self: &AxisSensitivityModel) -> i32;

        fn name_get(self: &AxisSensitivityModel) -> QString;

        fn qml_path_get(self: &AxisSensitivityModel) -> QString;

        fn icon_get(self: &AxisSensitivityModel) -> QString;

        fn user_feedback_get(self: &AxisSensitivityModel) -> QList_QVariant;

        fn shared_with_get(self: &AxisSensitivityModel) -> QString;

        fn is_valid_get(self: &AxisSensitivityModel) -> bool;

        fn id_get(self: &AxisSensitivityModel) -> QString;

        fn sequence_index_get(self: &AxisSensitivityModel) -> i32;

        fn root_action_id_get(self: &AxisSensitivityModel) -> QString;

        fn last_in_container_get(self: &AxisSensitivityModel) -> bool;

        fn can_change_activation_get(self: &AxisSensitivityModel) -> bool;

        fn action_behavior_get(self: &AxisSensitivityModel) -> QString;

        fn compatible_actions_get(self: &AxisSensitivityModel) -> QStringList;

        fn action_label_get(self: &AxisSensitivityModel) -> QString;
        fn action_label_set(self: Pin<&mut AxisSensitivityModel>, value: &QString);

        fn activate_on_press_get(self: &AxisSensitivityModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut AxisSensitivityModel>, value: bool);

        fn activate_on_release_get(self: &AxisSensitivityModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut AxisSensitivityModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &AxisSensitivityModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut AxisSensitivityModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut AxisSensitivityModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut AxisSensitivityModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut AxisSensitivityModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut AxisSensitivityModel>, handle: u64, address: usize);
        // END BASE AxisSensitivityModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut AxisSensitivityModel>);

        fn shape_get(self: &AxisSensitivityModel) -> QString;
        fn shape_set(self: Pin<&mut AxisSensitivityModel>, value: &QString);

        fn gentle_end_get(self: &AxisSensitivityModel) -> QString;
        fn gentle_end_set(self: Pin<&mut AxisSensitivityModel>, value: &QString);

        fn curvature_get(self: &AxisSensitivityModel) -> i32;
        fn curvature_set(self: Pin<&mut AxisSensitivityModel>, value: i32);

        fn output_range_get(self: &AxisSensitivityModel) -> i32;
        fn output_range_set(self: Pin<&mut AxisSensitivityModel>, value: i32);

        fn graph_values_get(self: &AxisSensitivityModel) -> QList_QVariant;
        // END EDITOR AxisSensitivityModel
        // BEGIN EDITOR MapToMouseModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, button, cxx_name = "button", READ = button_get, NOTIFY = changed)]
        #[qproperty(QString, mode, cxx_name = "mode", READ = mode_get, WRITE = mode_set, NOTIFY = changed)]
        #[qproperty(i32, direction, cxx_name = "direction", READ = direction_get, WRITE = direction_set, NOTIFY = changed)]
        #[qproperty(i32, min_speed, cxx_name = "minSpeed", READ = min_speed_get, WRITE = min_speed_set, NOTIFY = changed)]
        #[qproperty(i32, max_speed, cxx_name = "maxSpeed", READ = max_speed_get, WRITE = max_speed_set, NOTIFY = changed)]
        #[qproperty(f64, time_to_max_speed, cxx_name = "timeToMaxSpeed", READ = time_to_max_speed_get, WRITE = time_to_max_speed_set, NOTIFY = changed)]
        // BEGIN BASE MapToMouseModel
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
        type MapToMouseModel = super::MapToMouseModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MapToMouseModel>);

        fn input_type_get(self: &MapToMouseModel) -> i32;

        fn name_get(self: &MapToMouseModel) -> QString;

        fn qml_path_get(self: &MapToMouseModel) -> QString;

        fn icon_get(self: &MapToMouseModel) -> QString;

        fn user_feedback_get(self: &MapToMouseModel) -> QList_QVariant;

        fn shared_with_get(self: &MapToMouseModel) -> QString;

        fn is_valid_get(self: &MapToMouseModel) -> bool;

        fn id_get(self: &MapToMouseModel) -> QString;

        fn sequence_index_get(self: &MapToMouseModel) -> i32;

        fn root_action_id_get(self: &MapToMouseModel) -> QString;

        fn last_in_container_get(self: &MapToMouseModel) -> bool;

        fn can_change_activation_get(self: &MapToMouseModel) -> bool;

        fn action_behavior_get(self: &MapToMouseModel) -> QString;

        fn compatible_actions_get(self: &MapToMouseModel) -> QStringList;

        fn action_label_get(self: &MapToMouseModel) -> QString;
        fn action_label_set(self: Pin<&mut MapToMouseModel>, value: &QString);

        fn activate_on_press_get(self: &MapToMouseModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MapToMouseModel>, value: bool);

        fn activate_on_release_get(self: &MapToMouseModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MapToMouseModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MapToMouseModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut MapToMouseModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut MapToMouseModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MapToMouseModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MapToMouseModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MapToMouseModel>, handle: u64, address: usize);
        // END BASE MapToMouseModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut MapToMouseModel>);

        fn button_get(self: &MapToMouseModel) -> QString;

        fn mode_get(self: &MapToMouseModel) -> QString;
        fn mode_set(self: Pin<&mut MapToMouseModel>, value: &QString);

        fn direction_get(self: &MapToMouseModel) -> i32;
        fn direction_set(self: Pin<&mut MapToMouseModel>, value: i32);

        fn min_speed_get(self: &MapToMouseModel) -> i32;
        fn min_speed_set(self: Pin<&mut MapToMouseModel>, value: i32);

        fn max_speed_get(self: &MapToMouseModel) -> i32;
        fn max_speed_set(self: Pin<&mut MapToMouseModel>, value: i32);

        fn time_to_max_speed_get(self: &MapToMouseModel) -> f64;
        fn time_to_max_speed_set(self: Pin<&mut MapToMouseModel>, value: f64);

        #[qinvokable]
        #[cxx_name = "updateInputs"]
        fn update_inputs(self: Pin<&mut MapToMouseModel>, a0: &QList_QVariant);
        // END EDITOR MapToMouseModel
        // BEGIN EDITOR MapToLogicalDeviceModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, logical_input_identifier, cxx_name = "logicalInputIdentifier", READ = logical_input_identifier_get, WRITE = logical_input_identifier_set, NOTIFY = logical_input_identifier_changed)]
        #[qproperty(QString, logical_input_type, cxx_name = "logicalInputType", READ = logical_input_type_get, NOTIFY = logical_input_identifier_changed)]
        #[qproperty(QString, axis_mode, cxx_name = "axisMode", READ = axis_mode_get, WRITE = axis_mode_set, NOTIFY = axis_mode_changed)]
        #[qproperty(f64, axis_scaling, cxx_name = "axisScaling", READ = axis_scaling_get, WRITE = axis_scaling_set, NOTIFY = axis_scaling_changed)]
        #[qproperty(bool, button_inverted, cxx_name = "buttonInverted", READ = button_inverted_get, WRITE = button_inverted_set, NOTIFY = button_inverted_changed)]
        #[qproperty(QVariant, control_picker, cxx_name = "controlPicker", READ = control_picker_get, CONSTANT)]
        // BEGIN BASE MapToLogicalDeviceModel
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
        type MapToLogicalDeviceModel = super::MapToLogicalDeviceModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        fn input_type_get(self: &MapToLogicalDeviceModel) -> i32;

        fn name_get(self: &MapToLogicalDeviceModel) -> QString;

        fn qml_path_get(self: &MapToLogicalDeviceModel) -> QString;

        fn icon_get(self: &MapToLogicalDeviceModel) -> QString;

        fn user_feedback_get(self: &MapToLogicalDeviceModel) -> QList_QVariant;

        fn shared_with_get(self: &MapToLogicalDeviceModel) -> QString;

        fn is_valid_get(self: &MapToLogicalDeviceModel) -> bool;

        fn id_get(self: &MapToLogicalDeviceModel) -> QString;

        fn sequence_index_get(self: &MapToLogicalDeviceModel) -> i32;

        fn root_action_id_get(self: &MapToLogicalDeviceModel) -> QString;

        fn last_in_container_get(self: &MapToLogicalDeviceModel) -> bool;

        fn can_change_activation_get(self: &MapToLogicalDeviceModel) -> bool;

        fn action_behavior_get(self: &MapToLogicalDeviceModel) -> QString;

        fn compatible_actions_get(self: &MapToLogicalDeviceModel) -> QStringList;

        fn action_label_get(self: &MapToLogicalDeviceModel) -> QString;
        fn action_label_set(self: Pin<&mut MapToLogicalDeviceModel>, value: &QString);

        fn activate_on_press_get(self: &MapToLogicalDeviceModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MapToLogicalDeviceModel>, value: bool);

        fn activate_on_release_get(self: &MapToLogicalDeviceModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MapToLogicalDeviceModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MapToLogicalDeviceModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut MapToLogicalDeviceModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut MapToLogicalDeviceModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MapToLogicalDeviceModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MapToLogicalDeviceModel>, handle: u64, address: usize);
        // END BASE MapToLogicalDeviceModel

        #[qsignal]
        #[cxx_name = "logicalInputIdentifierChanged"]
        fn logical_input_identifier_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        #[qsignal]
        #[cxx_name = "axisModeChanged"]
        fn axis_mode_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        #[qsignal]
        #[cxx_name = "axisScalingChanged"]
        fn axis_scaling_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        #[qsignal]
        #[cxx_name = "buttonInvertedChanged"]
        fn button_inverted_changed(self: Pin<&mut MapToLogicalDeviceModel>);

        fn logical_input_identifier_get(self: &MapToLogicalDeviceModel) -> QVariant;
        fn logical_input_identifier_set(self: Pin<&mut MapToLogicalDeviceModel>, value: &QVariant);

        fn logical_input_type_get(self: &MapToLogicalDeviceModel) -> QString;

        fn axis_mode_get(self: &MapToLogicalDeviceModel) -> QString;
        fn axis_mode_set(self: Pin<&mut MapToLogicalDeviceModel>, value: &QString);

        fn axis_scaling_get(self: &MapToLogicalDeviceModel) -> f64;
        fn axis_scaling_set(self: Pin<&mut MapToLogicalDeviceModel>, value: f64);

        fn button_inverted_get(self: &MapToLogicalDeviceModel) -> bool;
        fn button_inverted_set(self: Pin<&mut MapToLogicalDeviceModel>, value: bool);

        fn control_picker_get(self: &MapToLogicalDeviceModel) -> QVariant;
        // END EDITOR MapToLogicalDeviceModel
        // BEGIN EDITOR MapToXboxModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, xbox_device_id, cxx_name = "xboxDeviceId", READ = xbox_device_id_get, WRITE = xbox_device_id_set, NOTIFY = xbox_device_id_changed)]
        #[qproperty(QString, xbox_target, cxx_name = "xboxTarget", READ = xbox_target_get, WRITE = xbox_target_set, NOTIFY = xbox_target_changed)]
        #[qproperty(QString, xbox_target_kind, cxx_name = "xboxTargetKind", READ = xbox_target_kind_get, NOTIFY = xbox_target_changed)]
        #[qproperty(bool, button_inverted, cxx_name = "buttonInverted", READ = button_inverted_get, WRITE = button_inverted_set, NOTIFY = button_inverted_changed)]
        #[qproperty(QString, trigger_range, cxx_name = "triggerRange", READ = trigger_range_get, WRITE = trigger_range_set, NOTIFY = trigger_range_changed)]
        #[qproperty(QVariant, target_choices, cxx_name = "targetChoices", READ = target_choices_get, NOTIFY = target_choices_changed)]
        #[qproperty(QVariant, pad_choices, cxx_name = "padChoices", READ = pad_choices_get, NOTIFY = cant_send_text_changed)]
        #[qproperty(QString, cant_send_text, cxx_name = "cantSendText", READ = cant_send_text_get, NOTIFY = cant_send_text_changed)]
        #[qproperty(QString, pad_label, cxx_name = "padLabel", READ = pad_label_get, NOTIFY = cant_send_text_changed)]
        // BEGIN BASE MapToXboxModel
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
        type MapToXboxModel = super::MapToXboxModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MapToXboxModel>);

        fn input_type_get(self: &MapToXboxModel) -> i32;

        fn name_get(self: &MapToXboxModel) -> QString;

        fn qml_path_get(self: &MapToXboxModel) -> QString;

        fn icon_get(self: &MapToXboxModel) -> QString;

        fn user_feedback_get(self: &MapToXboxModel) -> QList_QVariant;

        fn shared_with_get(self: &MapToXboxModel) -> QString;

        fn is_valid_get(self: &MapToXboxModel) -> bool;

        fn id_get(self: &MapToXboxModel) -> QString;

        fn sequence_index_get(self: &MapToXboxModel) -> i32;

        fn root_action_id_get(self: &MapToXboxModel) -> QString;

        fn last_in_container_get(self: &MapToXboxModel) -> bool;

        fn can_change_activation_get(self: &MapToXboxModel) -> bool;

        fn action_behavior_get(self: &MapToXboxModel) -> QString;

        fn compatible_actions_get(self: &MapToXboxModel) -> QStringList;

        fn action_label_get(self: &MapToXboxModel) -> QString;
        fn action_label_set(self: Pin<&mut MapToXboxModel>, value: &QString);

        fn activate_on_press_get(self: &MapToXboxModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MapToXboxModel>, value: bool);

        fn activate_on_release_get(self: &MapToXboxModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MapToXboxModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MapToXboxModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut MapToXboxModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut MapToXboxModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MapToXboxModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MapToXboxModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MapToXboxModel>, handle: u64, address: usize);
        // END BASE MapToXboxModel

        #[qsignal]
        #[cxx_name = "xboxDeviceIdChanged"]
        fn xbox_device_id_changed(self: Pin<&mut MapToXboxModel>);

        #[qsignal]
        #[cxx_name = "xboxTargetChanged"]
        fn xbox_target_changed(self: Pin<&mut MapToXboxModel>);

        #[qsignal]
        #[cxx_name = "buttonInvertedChanged"]
        fn button_inverted_changed(self: Pin<&mut MapToXboxModel>);

        #[qsignal]
        #[cxx_name = "triggerRangeChanged"]
        fn trigger_range_changed(self: Pin<&mut MapToXboxModel>);

        #[qsignal]
        #[cxx_name = "targetChoicesChanged"]
        fn target_choices_changed(self: Pin<&mut MapToXboxModel>);

        #[qsignal]
        #[cxx_name = "cantSendTextChanged"]
        fn cant_send_text_changed(self: Pin<&mut MapToXboxModel>);

        fn xbox_device_id_get(self: &MapToXboxModel) -> i32;
        fn xbox_device_id_set(self: Pin<&mut MapToXboxModel>, value: i32);

        fn xbox_target_get(self: &MapToXboxModel) -> QString;
        fn xbox_target_set(self: Pin<&mut MapToXboxModel>, value: &QString);

        fn xbox_target_kind_get(self: &MapToXboxModel) -> QString;

        fn button_inverted_get(self: &MapToXboxModel) -> bool;
        fn button_inverted_set(self: Pin<&mut MapToXboxModel>, value: bool);

        fn trigger_range_get(self: &MapToXboxModel) -> QString;
        fn trigger_range_set(self: Pin<&mut MapToXboxModel>, value: &QString);

        fn target_choices_get(self: &MapToXboxModel) -> QVariant;

        fn pad_choices_get(self: &MapToXboxModel) -> QVariant;

        fn cant_send_text_get(self: &MapToXboxModel) -> QString;

        fn pad_label_get(self: &MapToXboxModel) -> QString;
        // END EDITOR MapToXboxModel
    }

}

#[derive(Default)]
pub struct MapToVjoyModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToVjoyModelRust {}

action_base!(MapToVjoyModel);

impl qobject::MapToVjoyModel {
    fn vjoy_device_id_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_vjoy", "vjoyDeviceId"))
    }
    fn vjoy_device_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_vjoy",
            "vjoyDeviceId",
            Val::I(i64::from(value)),
        );
    }
    fn vjoy_input_id_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_vjoy", "vjoyInputId"))
    }
    fn vjoy_input_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_vjoy", "vjoyInputId", Val::I(i64::from(value)));
    }
    fn vjoy_input_type_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_vjoy", "vjoyInputType"))
    }
    fn vjoy_input_type_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_vjoy",
            "vjoyInputType",
            Val::S(value.to_string()),
        );
    }
    fn axis_mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_vjoy", "axisMode"))
    }
    fn axis_mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_vjoy", "axisMode", Val::S(value.to_string()));
    }
    fn axis_scaling_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "map_to_vjoy", "axisScaling"))
    }
    fn axis_scaling_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_vjoy", "axisScaling", Val::F(value));
    }
    fn button_inverted_get(&self) -> bool {
        let (h, _a) = (self.handle(), self.rust().address);
        val_bool(simple_get(h, "map_to_vjoy", "buttonInverted"))
    }
    fn button_inverted_set(self: Pin<&mut Self>, value: bool) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_vjoy", "buttonInverted", Val::B(value));
    }
    // 05 S185, S186 (hand-written: the frozen Python model has neither).
    fn vjoy_hat_direction_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_vjoy", "vjoyHatDirection"))
    }
    fn vjoy_hat_direction_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_vjoy",
            "vjoyHatDirection",
            Val::S(value.to_string()),
        );
    }
    fn axis_button_end_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_vjoy", "axisButtonEnd"))
    }
    fn axis_button_end_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_vjoy",
            "axisButtonEnd",
            Val::S(value.to_string()),
        );
    }
}
// END IMPL MapToVjoyModel
// BEGIN IMPL AxisSensitivityModel
/// Rust state behind `AxisSensitivityModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct AxisSensitivityModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for AxisSensitivityModelRust {}

action_base!(AxisSensitivityModel);

impl qobject::AxisSensitivityModel {
    fn shape_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "axis_sensitivity", "shape"))
    }
    fn shape_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "axis_sensitivity", "shape", Val::S(value.to_string()));
    }
    fn gentle_end_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "axis_sensitivity", "gentleEnd"))
    }
    fn gentle_end_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "axis_sensitivity",
            "gentleEnd",
            Val::S(value.to_string()),
        );
    }
    fn curvature_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "axis_sensitivity", "curvature"))
    }
    fn curvature_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "axis_sensitivity",
            "curvature",
            Val::I(i64::from(value)),
        );
    }
    fn output_range_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "axis_sensitivity", "outputRange"))
    }
    fn output_range_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "axis_sensitivity",
            "outputRange",
            Val::I(i64::from(value)),
        );
    }
    fn graph_values_get(&self) -> QList<QVariant> {
        let (h, _a) = (self.handle(), self.rust().address);
        simple_graph(h, "axis_sensitivity")
    }
}
// END IMPL AxisSensitivityModel
// BEGIN IMPL MapToMouseModel
/// Rust state behind `MapToMouseModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct MapToMouseModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToMouseModelRust {}

action_base!(MapToMouseModel);

impl qobject::MapToMouseModel {
    fn button_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_mouse", "button"))
    }
    fn mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_mouse", "mode"))
    }
    fn mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_mouse", "mode", Val::S(value.to_string()));
    }
    fn direction_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_mouse", "direction"))
    }
    fn direction_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_mouse", "direction", Val::I(i64::from(value)));
    }
    fn min_speed_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_mouse", "minSpeed"))
    }
    fn min_speed_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_mouse", "minSpeed", Val::I(i64::from(value)));
    }
    fn max_speed_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_mouse", "maxSpeed"))
    }
    fn max_speed_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_mouse", "maxSpeed", Val::I(i64::from(value)));
    }
    fn time_to_max_speed_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "map_to_mouse", "timeToMaxSpeed"))
    }
    fn time_to_max_speed_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_mouse", "timeToMaxSpeed", Val::F(value));
    }
    fn update_inputs(self: Pin<&mut Self>, a0: &QList<QVariant>) {
        let (h, a) = (self.handle(), self.rust().address);
        let events = match json_of(&QVariant::from(a0)) {
            Value::Array(events) => events,
            _ => Vec::new(),
        };
        let names = editor_call(h, "buttonNames", |_| {
            crate::action_editor_backend::mouse_button_names(&events)
        })
        .unwrap_or_default();
        simple_call(h, a, "map_to_mouse", "updateInputs", &[Val::L(names)]);
    }
}
// END IMPL MapToMouseModel
// BEGIN IMPL MapToLogicalDeviceModel
/// Rust state behind `MapToLogicalDeviceModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct MapToLogicalDeviceModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToLogicalDeviceModelRust {}

action_base!(MapToLogicalDeviceModel);

impl qobject::MapToLogicalDeviceModel {
    fn logical_input_identifier_get(&self) -> QVariant {
        object_variant(editor_call(self.handle(), "logicalInputIdentifier", |cx| {
            cx.backend.logical_device()?.identifier(cx)
        }))
    }
    fn logical_input_identifier_set(self: Pin<&mut Self>, value: &QVariant) {
        let (h, a) = (self.handle(), self.rust().address);
        set_logical_identifier(h, a, value);
    }
    fn logical_input_type_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_logical_device", "logicalInputType"))
    }
    fn axis_mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_logical_device", "axisMode"))
    }
    fn axis_mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_logical_device",
            "axisMode",
            Val::S(value.to_string()),
        );
    }
    fn axis_scaling_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "map_to_logical_device", "axisScaling"))
    }
    fn axis_scaling_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_logical_device", "axisScaling", Val::F(value));
    }
    fn button_inverted_get(&self) -> bool {
        let (h, _a) = (self.handle(), self.rust().address);
        val_bool(simple_get(h, "map_to_logical_device", "buttonInverted"))
    }
    fn button_inverted_set(self: Pin<&mut Self>, value: bool) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_logical_device",
            "buttonInverted",
            Val::B(value),
        );
    }
    fn control_picker_get(&self) -> QVariant {
        object_variant(editor_call(self.handle(), "controlPicker", |cx| {
            Ok(cx.backend.logical_device()?.control_picker(cx))
        }))
    }
}
// END IMPL MapToLogicalDeviceModel
// BEGIN IMPL MapToXboxModel
/// Rust state behind `MapToXboxModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct MapToXboxModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToXboxModelRust {}

action_base!(MapToXboxModel);

impl qobject::MapToXboxModel {
    fn xbox_device_id_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "map_to_xbox", "xboxDeviceId"))
    }
    fn xbox_device_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_xbox",
            "xboxDeviceId",
            Val::I(i64::from(value)),
        );
    }
    fn xbox_target_get(&self) -> QString {
        let target = editor_call(self.handle(), "xboxTarget", |cx| {
            cx.backend.xbox()?.target(cx)
        });
        QString::from(target.unwrap_or_default())
    }
    fn xbox_target_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        let text = value.to_string();
        let changed = editor_call(h, "setXboxTarget", |cx| {
            cx.backend.xbox()?.set_target(cx, &text)
        });
        if let Some(Some(row)) = changed {
            setter_changed(
                h,
                a,
                "setXboxTarget",
                &["xboxTargetChanged", "targetChoicesChanged"],
                Some(row),
            );
        }
    }
    fn xbox_target_kind_get(&self) -> QString {
        let kind = editor_call(self.handle(), "xboxTargetKind", |cx| {
            cx.backend.xbox()?.target_kind(cx)
        });
        QString::from(kind.unwrap_or_default())
    }
    fn button_inverted_get(&self) -> bool {
        let (h, _a) = (self.handle(), self.rust().address);
        val_bool(simple_get(h, "map_to_xbox", "buttonInverted"))
    }
    fn button_inverted_set(self: Pin<&mut Self>, value: bool) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "map_to_xbox", "buttonInverted", Val::B(value));
    }
    fn trigger_range_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "map_to_xbox", "triggerRange"))
    }
    fn trigger_range_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "map_to_xbox",
            "triggerRange",
            Val::S(value.to_string()),
        );
    }
    fn target_choices_get(&self) -> QVariant {
        let choices = editor_call(self.handle(), "targetChoices", |cx| {
            cx.backend.xbox()?.target_choices(cx)
        });
        choices.map_or_else(QVariant::default, |items| {
            variant_of(&Value::Array(
                items
                    .into_iter()
                    .map(|(value, label)| json!({"value": value, "label": label}))
                    .collect(),
            ))
        })
    }
    fn pad_choices_get(&self) -> QVariant {
        let pads = editor_call(self.handle(), "padChoices", |cx| {
            cx.backend.xbox()?.pad_choices(cx)
        });
        pads.map_or_else(QVariant::default, |items| {
            variant_of(&Value::Array(
                items
                    .into_iter()
                    .map(|(value, label)| json!({"value": value, "label": label}))
                    .collect(),
            ))
        })
    }
    fn cant_send_text_get(&self) -> QString {
        let text = editor_call(self.handle(), "cantSendText", |cx| {
            cx.backend.xbox()?.cant_send_text(cx)
        });
        QString::from(text.unwrap_or_default().as_str())
    }
    fn pad_label_get(&self) -> QString {
        let label = editor_call(self.handle(), "padLabel", |cx| {
            cx.backend.xbox()?.pad_label(cx)
        });
        QString::from(label.unwrap_or_default().as_str())
    }
}
// END IMPL MapToXboxModel
