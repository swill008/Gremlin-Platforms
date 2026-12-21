// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of the Reference editor model (the Rust sides are in
//! `action_editor_models/reference_model.rs`, which declares this module). cxx-qt-build takes
//! one folder of bridge files per QML module, so it is in `src/` with the others.

use super::ReferenceModelRust;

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
        // BEGIN EDITOR ReferenceModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, actions, cxx_name = "actions", READ = actions_get, NOTIFY = model_changed)]
        // BEGIN BASE ReferenceModel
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
        type ReferenceModel = super::ReferenceModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ReferenceModel>);

        fn input_type_get(self: &ReferenceModel) -> i32;

        fn name_get(self: &ReferenceModel) -> QString;

        fn qml_path_get(self: &ReferenceModel) -> QString;

        fn icon_get(self: &ReferenceModel) -> QString;

        fn user_feedback_get(self: &ReferenceModel) -> QList_QVariant;

        fn shared_with_get(self: &ReferenceModel) -> QString;

        fn is_valid_get(self: &ReferenceModel) -> bool;

        fn id_get(self: &ReferenceModel) -> QString;

        fn sequence_index_get(self: &ReferenceModel) -> i32;

        fn root_action_id_get(self: &ReferenceModel) -> QString;

        fn last_in_container_get(self: &ReferenceModel) -> bool;

        fn can_change_activation_get(self: &ReferenceModel) -> bool;

        fn action_behavior_get(self: &ReferenceModel) -> QString;

        fn compatible_actions_get(self: &ReferenceModel) -> QStringList;

        fn action_label_get(self: &ReferenceModel) -> QString;
        fn action_label_set(self: Pin<&mut ReferenceModel>, value: &QString);

        fn activate_on_press_get(self: &ReferenceModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ReferenceModel>, value: bool);

        fn activate_on_release_get(self: &ReferenceModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ReferenceModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ReferenceModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut ReferenceModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut ReferenceModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ReferenceModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ReferenceModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ReferenceModel>, handle: u64, address: usize);
        // END BASE ReferenceModel

        #[qsignal]
        #[cxx_name = "modelChanged"]
        fn model_changed(self: Pin<&mut ReferenceModel>);

        fn actions_get(self: &ReferenceModel) -> QVariant;

        #[qinvokable]
        #[cxx_name = "referenceAction"]
        fn reference_action(self: Pin<&mut ReferenceModel>, a0: &QString);

        #[qinvokable]
        #[cxx_name = "duplicateAction"]
        fn duplicate_action(self: Pin<&mut ReferenceModel>, a0: &QString);
        // END EDITOR ReferenceModel
    }
}
