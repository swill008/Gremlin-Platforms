// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of the table-driven editors that only hold settings (the Rust sides are in
//! `action_editor_models/simple_editors.rs`, which declares this module). cxx-qt-build takes
//! one folder of bridge files per QML module, so it is in `src/` with the others.

use super::{
    AxisDeltaModelRust, DescriptionModelRust, DoubleTapModelRust, LoadProfileModelRust,
    PauseResumeModelRust, SmartToggleModelRust, SplitAxisModelRust, TempoModelRust,
};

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
        // BEGIN EDITOR AxisDeltaModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, change_threshold, cxx_name = "changeThreshold", READ = change_threshold_get, WRITE = change_threshold_set, NOTIFY = changed)]
        // BEGIN BASE AxisDeltaModel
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
        type AxisDeltaModel = super::AxisDeltaModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut AxisDeltaModel>);

        fn input_type_get(self: &AxisDeltaModel) -> i32;

        fn name_get(self: &AxisDeltaModel) -> QString;

        fn qml_path_get(self: &AxisDeltaModel) -> QString;

        fn icon_get(self: &AxisDeltaModel) -> QString;

        fn user_feedback_get(self: &AxisDeltaModel) -> QList_QVariant;

        fn shared_with_get(self: &AxisDeltaModel) -> QString;

        fn is_valid_get(self: &AxisDeltaModel) -> bool;

        fn id_get(self: &AxisDeltaModel) -> QString;

        fn sequence_index_get(self: &AxisDeltaModel) -> i32;

        fn root_action_id_get(self: &AxisDeltaModel) -> QString;

        fn last_in_container_get(self: &AxisDeltaModel) -> bool;

        fn can_change_activation_get(self: &AxisDeltaModel) -> bool;

        fn action_behavior_get(self: &AxisDeltaModel) -> QString;

        fn compatible_actions_get(self: &AxisDeltaModel) -> QStringList;

        fn action_label_get(self: &AxisDeltaModel) -> QString;
        fn action_label_set(self: Pin<&mut AxisDeltaModel>, value: &QString);

        fn activate_on_press_get(self: &AxisDeltaModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut AxisDeltaModel>, value: bool);

        fn activate_on_release_get(self: &AxisDeltaModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut AxisDeltaModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &AxisDeltaModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut AxisDeltaModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut AxisDeltaModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut AxisDeltaModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut AxisDeltaModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut AxisDeltaModel>, handle: u64, address: usize);
        // END BASE AxisDeltaModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut AxisDeltaModel>);

        fn change_threshold_get(self: &AxisDeltaModel) -> f64;
        fn change_threshold_set(self: Pin<&mut AxisDeltaModel>, value: f64);
        // END EDITOR AxisDeltaModel
        // BEGIN EDITOR SmartToggleModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, delay, cxx_name = "delay", READ = delay_get, WRITE = delay_set, NOTIFY = changed)]
        // BEGIN BASE SmartToggleModel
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
        type SmartToggleModel = super::SmartToggleModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut SmartToggleModel>);

        fn input_type_get(self: &SmartToggleModel) -> i32;

        fn name_get(self: &SmartToggleModel) -> QString;

        fn qml_path_get(self: &SmartToggleModel) -> QString;

        fn icon_get(self: &SmartToggleModel) -> QString;

        fn user_feedback_get(self: &SmartToggleModel) -> QList_QVariant;

        fn shared_with_get(self: &SmartToggleModel) -> QString;

        fn is_valid_get(self: &SmartToggleModel) -> bool;

        fn id_get(self: &SmartToggleModel) -> QString;

        fn sequence_index_get(self: &SmartToggleModel) -> i32;

        fn root_action_id_get(self: &SmartToggleModel) -> QString;

        fn last_in_container_get(self: &SmartToggleModel) -> bool;

        fn can_change_activation_get(self: &SmartToggleModel) -> bool;

        fn action_behavior_get(self: &SmartToggleModel) -> QString;

        fn compatible_actions_get(self: &SmartToggleModel) -> QStringList;

        fn action_label_get(self: &SmartToggleModel) -> QString;
        fn action_label_set(self: Pin<&mut SmartToggleModel>, value: &QString);

        fn activate_on_press_get(self: &SmartToggleModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut SmartToggleModel>, value: bool);

        fn activate_on_release_get(self: &SmartToggleModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut SmartToggleModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &SmartToggleModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut SmartToggleModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut SmartToggleModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut SmartToggleModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut SmartToggleModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut SmartToggleModel>, handle: u64, address: usize);
        // END BASE SmartToggleModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut SmartToggleModel>);

        fn delay_get(self: &SmartToggleModel) -> f64;
        fn delay_set(self: Pin<&mut SmartToggleModel>, value: f64);
        // END EDITOR SmartToggleModel
        // BEGIN EDITOR LoadProfileModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, profile_filename, cxx_name = "profile_filename", READ = profile_filename_get, WRITE = profile_filename_set, NOTIFY = file_changed)]
        // BEGIN BASE LoadProfileModel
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
        type LoadProfileModel = super::LoadProfileModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut LoadProfileModel>);

        fn input_type_get(self: &LoadProfileModel) -> i32;

        fn name_get(self: &LoadProfileModel) -> QString;

        fn qml_path_get(self: &LoadProfileModel) -> QString;

        fn icon_get(self: &LoadProfileModel) -> QString;

        fn user_feedback_get(self: &LoadProfileModel) -> QList_QVariant;

        fn shared_with_get(self: &LoadProfileModel) -> QString;

        fn is_valid_get(self: &LoadProfileModel) -> bool;

        fn id_get(self: &LoadProfileModel) -> QString;

        fn sequence_index_get(self: &LoadProfileModel) -> i32;

        fn root_action_id_get(self: &LoadProfileModel) -> QString;

        fn last_in_container_get(self: &LoadProfileModel) -> bool;

        fn can_change_activation_get(self: &LoadProfileModel) -> bool;

        fn action_behavior_get(self: &LoadProfileModel) -> QString;

        fn compatible_actions_get(self: &LoadProfileModel) -> QStringList;

        fn action_label_get(self: &LoadProfileModel) -> QString;
        fn action_label_set(self: Pin<&mut LoadProfileModel>, value: &QString);

        fn activate_on_press_get(self: &LoadProfileModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut LoadProfileModel>, value: bool);

        fn activate_on_release_get(self: &LoadProfileModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut LoadProfileModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &LoadProfileModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut LoadProfileModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut LoadProfileModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut LoadProfileModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut LoadProfileModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut LoadProfileModel>, handle: u64, address: usize);
        // END BASE LoadProfileModel

        #[qsignal]
        #[cxx_name = "fileChanged"]
        fn file_changed(self: Pin<&mut LoadProfileModel>);

        fn profile_filename_get(self: &LoadProfileModel) -> QString;
        fn profile_filename_set(self: Pin<&mut LoadProfileModel>, value: &QString);
        // END EDITOR LoadProfileModel
        // BEGIN EDITOR DescriptionModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, description, cxx_name = "description", READ = description_get, WRITE = description_set, NOTIFY = description_changed)]
        // BEGIN BASE DescriptionModel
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
        type DescriptionModel = super::DescriptionModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut DescriptionModel>);

        fn input_type_get(self: &DescriptionModel) -> i32;

        fn name_get(self: &DescriptionModel) -> QString;

        fn qml_path_get(self: &DescriptionModel) -> QString;

        fn icon_get(self: &DescriptionModel) -> QString;

        fn user_feedback_get(self: &DescriptionModel) -> QList_QVariant;

        fn shared_with_get(self: &DescriptionModel) -> QString;

        fn is_valid_get(self: &DescriptionModel) -> bool;

        fn id_get(self: &DescriptionModel) -> QString;

        fn sequence_index_get(self: &DescriptionModel) -> i32;

        fn root_action_id_get(self: &DescriptionModel) -> QString;

        fn last_in_container_get(self: &DescriptionModel) -> bool;

        fn can_change_activation_get(self: &DescriptionModel) -> bool;

        fn action_behavior_get(self: &DescriptionModel) -> QString;

        fn compatible_actions_get(self: &DescriptionModel) -> QStringList;

        fn action_label_get(self: &DescriptionModel) -> QString;
        fn action_label_set(self: Pin<&mut DescriptionModel>, value: &QString);

        fn activate_on_press_get(self: &DescriptionModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut DescriptionModel>, value: bool);

        fn activate_on_release_get(self: &DescriptionModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut DescriptionModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &DescriptionModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut DescriptionModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut DescriptionModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut DescriptionModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut DescriptionModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut DescriptionModel>, handle: u64, address: usize);
        // END BASE DescriptionModel

        #[qsignal]
        #[cxx_name = "descriptionChanged"]
        fn description_changed(self: Pin<&mut DescriptionModel>);

        fn description_get(self: &DescriptionModel) -> QString;
        fn description_set(self: Pin<&mut DescriptionModel>, value: &QString);
        // END EDITOR DescriptionModel
        // BEGIN EDITOR PauseResumeModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, operation, cxx_name = "operation", READ = operation_get, WRITE = operation_set, NOTIFY = changed)]
        // BEGIN BASE PauseResumeModel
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
        type PauseResumeModel = super::PauseResumeModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut PauseResumeModel>);

        fn input_type_get(self: &PauseResumeModel) -> i32;

        fn name_get(self: &PauseResumeModel) -> QString;

        fn qml_path_get(self: &PauseResumeModel) -> QString;

        fn icon_get(self: &PauseResumeModel) -> QString;

        fn user_feedback_get(self: &PauseResumeModel) -> QList_QVariant;

        fn shared_with_get(self: &PauseResumeModel) -> QString;

        fn is_valid_get(self: &PauseResumeModel) -> bool;

        fn id_get(self: &PauseResumeModel) -> QString;

        fn sequence_index_get(self: &PauseResumeModel) -> i32;

        fn root_action_id_get(self: &PauseResumeModel) -> QString;

        fn last_in_container_get(self: &PauseResumeModel) -> bool;

        fn can_change_activation_get(self: &PauseResumeModel) -> bool;

        fn action_behavior_get(self: &PauseResumeModel) -> QString;

        fn compatible_actions_get(self: &PauseResumeModel) -> QStringList;

        fn action_label_get(self: &PauseResumeModel) -> QString;
        fn action_label_set(self: Pin<&mut PauseResumeModel>, value: &QString);

        fn activate_on_press_get(self: &PauseResumeModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut PauseResumeModel>, value: bool);

        fn activate_on_release_get(self: &PauseResumeModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut PauseResumeModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &PauseResumeModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut PauseResumeModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut PauseResumeModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut PauseResumeModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut PauseResumeModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut PauseResumeModel>, handle: u64, address: usize);
        // END BASE PauseResumeModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut PauseResumeModel>);

        fn operation_get(self: &PauseResumeModel) -> QString;
        fn operation_set(self: Pin<&mut PauseResumeModel>, value: &QString);
        // END EDITOR PauseResumeModel
        // BEGIN EDITOR SplitAxisModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, split_value, cxx_name = "splitValue", READ = split_value_get, WRITE = split_value_set, NOTIFY = split_value_changed)]
        // BEGIN BASE SplitAxisModel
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
        type SplitAxisModel = super::SplitAxisModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut SplitAxisModel>);

        fn input_type_get(self: &SplitAxisModel) -> i32;

        fn name_get(self: &SplitAxisModel) -> QString;

        fn qml_path_get(self: &SplitAxisModel) -> QString;

        fn icon_get(self: &SplitAxisModel) -> QString;

        fn user_feedback_get(self: &SplitAxisModel) -> QList_QVariant;

        fn shared_with_get(self: &SplitAxisModel) -> QString;

        fn is_valid_get(self: &SplitAxisModel) -> bool;

        fn id_get(self: &SplitAxisModel) -> QString;

        fn sequence_index_get(self: &SplitAxisModel) -> i32;

        fn root_action_id_get(self: &SplitAxisModel) -> QString;

        fn last_in_container_get(self: &SplitAxisModel) -> bool;

        fn can_change_activation_get(self: &SplitAxisModel) -> bool;

        fn action_behavior_get(self: &SplitAxisModel) -> QString;

        fn compatible_actions_get(self: &SplitAxisModel) -> QStringList;

        fn action_label_get(self: &SplitAxisModel) -> QString;
        fn action_label_set(self: Pin<&mut SplitAxisModel>, value: &QString);

        fn activate_on_press_get(self: &SplitAxisModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut SplitAxisModel>, value: bool);

        fn activate_on_release_get(self: &SplitAxisModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut SplitAxisModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &SplitAxisModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut SplitAxisModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut SplitAxisModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut SplitAxisModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut SplitAxisModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut SplitAxisModel>, handle: u64, address: usize);
        // END BASE SplitAxisModel

        #[qsignal]
        #[cxx_name = "splitValueChanged"]
        fn split_value_changed(self: Pin<&mut SplitAxisModel>);

        fn split_value_get(self: &SplitAxisModel) -> f64;
        fn split_value_set(self: Pin<&mut SplitAxisModel>, value: f64);
        // END EDITOR SplitAxisModel
        // BEGIN EDITOR DoubleTapModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, threshold, cxx_name = "threshold", READ = threshold_get, WRITE = threshold_set, NOTIFY = threshold_changed)]
        #[qproperty(QString, activate_on, cxx_name = "activateOn", READ = activate_on_get, WRITE = activate_on_set, NOTIFY = activate_on_changed)]
        // BEGIN BASE DoubleTapModel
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
        type DoubleTapModel = super::DoubleTapModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut DoubleTapModel>);

        fn input_type_get(self: &DoubleTapModel) -> i32;

        fn name_get(self: &DoubleTapModel) -> QString;

        fn qml_path_get(self: &DoubleTapModel) -> QString;

        fn icon_get(self: &DoubleTapModel) -> QString;

        fn user_feedback_get(self: &DoubleTapModel) -> QList_QVariant;

        fn shared_with_get(self: &DoubleTapModel) -> QString;

        fn is_valid_get(self: &DoubleTapModel) -> bool;

        fn id_get(self: &DoubleTapModel) -> QString;

        fn sequence_index_get(self: &DoubleTapModel) -> i32;

        fn root_action_id_get(self: &DoubleTapModel) -> QString;

        fn last_in_container_get(self: &DoubleTapModel) -> bool;

        fn can_change_activation_get(self: &DoubleTapModel) -> bool;

        fn action_behavior_get(self: &DoubleTapModel) -> QString;

        fn compatible_actions_get(self: &DoubleTapModel) -> QStringList;

        fn action_label_get(self: &DoubleTapModel) -> QString;
        fn action_label_set(self: Pin<&mut DoubleTapModel>, value: &QString);

        fn activate_on_press_get(self: &DoubleTapModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut DoubleTapModel>, value: bool);

        fn activate_on_release_get(self: &DoubleTapModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut DoubleTapModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &DoubleTapModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut DoubleTapModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut DoubleTapModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut DoubleTapModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut DoubleTapModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut DoubleTapModel>, handle: u64, address: usize);
        // END BASE DoubleTapModel

        #[qsignal]
        #[cxx_name = "actionsChanged"]
        fn actions_changed(self: Pin<&mut DoubleTapModel>);

        #[qsignal]
        #[cxx_name = "activateOnChanged"]
        fn activate_on_changed(self: Pin<&mut DoubleTapModel>);

        #[qsignal]
        #[cxx_name = "thresholdChanged"]
        fn threshold_changed(self: Pin<&mut DoubleTapModel>);

        fn threshold_get(self: &DoubleTapModel) -> f64;
        fn threshold_set(self: Pin<&mut DoubleTapModel>, value: f64);

        fn activate_on_get(self: &DoubleTapModel) -> QString;
        fn activate_on_set(self: Pin<&mut DoubleTapModel>, value: &QString);
        // END EDITOR DoubleTapModel
        // BEGIN EDITOR TempoModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, threshold, cxx_name = "threshold", READ = threshold_get, WRITE = threshold_set, NOTIFY = threshold_changed)]
        #[qproperty(QString, activate_on, cxx_name = "activateOn", READ = activate_on_get, WRITE = activate_on_set, NOTIFY = activate_on_changed)]
        // BEGIN BASE TempoModel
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
        type TempoModel = super::TempoModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut TempoModel>);

        fn input_type_get(self: &TempoModel) -> i32;

        fn name_get(self: &TempoModel) -> QString;

        fn qml_path_get(self: &TempoModel) -> QString;

        fn icon_get(self: &TempoModel) -> QString;

        fn user_feedback_get(self: &TempoModel) -> QList_QVariant;

        fn shared_with_get(self: &TempoModel) -> QString;

        fn is_valid_get(self: &TempoModel) -> bool;

        fn id_get(self: &TempoModel) -> QString;

        fn sequence_index_get(self: &TempoModel) -> i32;

        fn root_action_id_get(self: &TempoModel) -> QString;

        fn last_in_container_get(self: &TempoModel) -> bool;

        fn can_change_activation_get(self: &TempoModel) -> bool;

        fn action_behavior_get(self: &TempoModel) -> QString;

        fn compatible_actions_get(self: &TempoModel) -> QStringList;

        fn action_label_get(self: &TempoModel) -> QString;
        fn action_label_set(self: Pin<&mut TempoModel>, value: &QString);

        fn activate_on_press_get(self: &TempoModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut TempoModel>, value: bool);

        fn activate_on_release_get(self: &TempoModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut TempoModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &TempoModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut TempoModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut TempoModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut TempoModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut TempoModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut TempoModel>, handle: u64, address: usize);
        // END BASE TempoModel

        #[qsignal]
        #[cxx_name = "actionsChanged"]
        fn actions_changed(self: Pin<&mut TempoModel>);

        #[qsignal]
        #[cxx_name = "activateOnChanged"]
        fn activate_on_changed(self: Pin<&mut TempoModel>);

        #[qsignal]
        #[cxx_name = "thresholdChanged"]
        fn threshold_changed(self: Pin<&mut TempoModel>);

        fn threshold_get(self: &TempoModel) -> f64;
        fn threshold_set(self: Pin<&mut TempoModel>, value: f64);

        fn activate_on_get(self: &TempoModel) -> QString;
        fn activate_on_set(self: Pin<&mut TempoModel>, value: &QString);
        // END EDITOR TempoModel
    }
}
