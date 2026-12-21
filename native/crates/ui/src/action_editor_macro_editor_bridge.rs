// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of Macro's editor: `MacroModel`, its step list and its step object (the
//! Rust sides are in [`super`], `action_editor_models/macro_editor.rs`, which declares this
//! module). cxx-qt-build takes one folder of bridge files per QML module, so it is in `src/`
//! with the others.

use super::{MacroModelRust, MacroStepListRust, MacroStepRust};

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
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        // BEGIN EDITOR MacroModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, actions, cxx_name = "actions", READ = actions_get, CONSTANT)]
        #[qproperty(i32, repeat_count, cxx_name = "repeatCount", READ = repeat_count_get, WRITE = repeat_count_set, NOTIFY = changed)]
        #[qproperty(f64, repeat_delay, cxx_name = "repeatDelay", READ = repeat_delay_get, WRITE = repeat_delay_set, NOTIFY = changed)]
        #[qproperty(QString, repeat_mode, cxx_name = "repeatMode", READ = repeat_mode_get, WRITE = repeat_mode_set, NOTIFY = changed)]
        #[qproperty(bool, is_exclusive, cxx_name = "isExclusive", READ = is_exclusive_get, WRITE = is_exclusive_set, NOTIFY = changed)]
        #[qproperty(bool, is_preemptive, cxx_name = "isPreemptive", READ = is_preemptive_get, WRITE = is_preemptive_set, NOTIFY = changed)]
        #[qproperty(bool, is_recording, cxx_name = "isRecording", READ = is_recording_get, NOTIFY = recording_changed)]
        #[qproperty(bool, record_keyboard, cxx_name = "recordKeyboard", READ = record_keyboard_get, WRITE = record_keyboard_set, NOTIFY = recording_changed)]
        #[qproperty(bool, record_mouse, cxx_name = "recordMouse", READ = record_mouse_get, WRITE = record_mouse_set, NOTIFY = recording_changed)]
        #[qproperty(bool, record_joystick_button, cxx_name = "recordJoystickButton", READ = record_joystick_button_get, WRITE = record_joystick_button_set, NOTIFY = recording_changed)]
        #[qproperty(bool, record_joystick_axis, cxx_name = "recordJoystickAxis", READ = record_joystick_axis_get, WRITE = record_joystick_axis_set, NOTIFY = recording_changed)]
        #[qproperty(bool, record_joystick_hat, cxx_name = "recordJoystickHat", READ = record_joystick_hat_get, WRITE = record_joystick_hat_set, NOTIFY = recording_changed)]
        #[qproperty(bool, record_timings, cxx_name = "recordTimings", READ = record_timings_get, WRITE = record_timings_set, NOTIFY = recording_changed)]
        // BEGIN BASE MacroModel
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
        type MacroModel = super::MacroModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut MacroModel>);

        fn input_type_get(self: &MacroModel) -> i32;

        fn name_get(self: &MacroModel) -> QString;

        fn qml_path_get(self: &MacroModel) -> QString;

        fn icon_get(self: &MacroModel) -> QString;

        fn user_feedback_get(self: &MacroModel) -> QList_QVariant;

        fn shared_with_get(self: &MacroModel) -> QString;

        fn is_valid_get(self: &MacroModel) -> bool;

        fn id_get(self: &MacroModel) -> QString;

        fn sequence_index_get(self: &MacroModel) -> i32;

        fn root_action_id_get(self: &MacroModel) -> QString;

        fn last_in_container_get(self: &MacroModel) -> bool;

        fn can_change_activation_get(self: &MacroModel) -> bool;

        fn action_behavior_get(self: &MacroModel) -> QString;

        fn compatible_actions_get(self: &MacroModel) -> QStringList;

        fn action_label_get(self: &MacroModel) -> QString;
        fn action_label_set(self: Pin<&mut MacroModel>, value: &QString);

        fn activate_on_press_get(self: &MacroModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut MacroModel>, value: bool);

        fn activate_on_release_get(self: &MacroModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut MacroModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &MacroModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut MacroModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut MacroModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut MacroModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut MacroModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut MacroModel>, handle: u64, address: usize);
        // END BASE MacroModel

        #[qsignal]
        #[cxx_name = "changed"]
        fn changed(self: Pin<&mut MacroModel>);

        #[qsignal]
        #[cxx_name = "recordingChanged"]
        fn recording_changed(self: Pin<&mut MacroModel>);

        fn actions_get(self: &MacroModel) -> QVariant;

        fn repeat_count_get(self: &MacroModel) -> i32;
        fn repeat_count_set(self: Pin<&mut MacroModel>, value: i32);

        fn repeat_delay_get(self: &MacroModel) -> f64;
        fn repeat_delay_set(self: Pin<&mut MacroModel>, value: f64);

        fn repeat_mode_get(self: &MacroModel) -> QString;
        fn repeat_mode_set(self: Pin<&mut MacroModel>, value: &QString);

        fn is_exclusive_get(self: &MacroModel) -> bool;
        fn is_exclusive_set(self: Pin<&mut MacroModel>, value: bool);

        fn is_preemptive_get(self: &MacroModel) -> bool;
        fn is_preemptive_set(self: Pin<&mut MacroModel>, value: bool);

        fn is_recording_get(self: &MacroModel) -> bool;

        fn record_keyboard_get(self: &MacroModel) -> bool;
        fn record_keyboard_set(self: Pin<&mut MacroModel>, value: bool);

        fn record_mouse_get(self: &MacroModel) -> bool;
        fn record_mouse_set(self: Pin<&mut MacroModel>, value: bool);

        fn record_joystick_button_get(self: &MacroModel) -> bool;
        fn record_joystick_button_set(self: Pin<&mut MacroModel>, value: bool);

        fn record_joystick_axis_get(self: &MacroModel) -> bool;
        fn record_joystick_axis_set(self: Pin<&mut MacroModel>, value: bool);

        fn record_joystick_hat_get(self: &MacroModel) -> bool;
        fn record_joystick_hat_set(self: Pin<&mut MacroModel>, value: bool);

        fn record_timings_get(self: &MacroModel) -> bool;
        fn record_timings_set(self: Pin<&mut MacroModel>, value: bool);

        #[qinvokable]
        #[cxx_name = "addAction"]
        fn add_action(self: Pin<&mut MacroModel>, a0: &QString);

        #[qinvokable]
        #[cxx_name = "removeStep"]
        fn remove_step(self: Pin<&mut MacroModel>, a0: i32);

        #[qinvokable]
        #[cxx_name = "dropCallback"]
        fn drop_callback(self: Pin<&mut MacroModel>, a0: i32, a1: i32, a2: &QString);

        #[qinvokable]
        #[cxx_name = "startRecording"]
        fn start_recording(self: Pin<&mut MacroModel>);

        #[qinvokable]
        #[cxx_name = "stopRecording"]
        fn stop_recording(self: Pin<&mut MacroModel>);
        // END EDITOR MacroModel
    }

    #[auto_cxx_name]
    extern "RustQt" {
        /// A hardware event the recorder queued (`token`: the event the backend keeps).
        #[qinvokable]
        #[cxx_name = "recordEvent"]
        fn record_event(self: Pin<&mut MacroModel>, token: i64, event: &QVariant);
        /// An OSC input event the recorder queued (`value`: the axis value, or 1.0 / 0.0).
        #[qinvokable]
        #[cxx_name = "recordOsc"]
        fn record_osc(
            self: Pin<&mut MacroModel>,
            token: i64,
            uid: &QString,
            kind: &QString,
            value: f64,
        );

        #[qobject]
        #[base = QAbstractListModel]
        type MacroStepList = super::MacroStepListRust;

        #[cxx_override]
        fn row_count(self: &MacroStepList, parent: &QModelIndex) -> i32;
        #[cxx_override]
        fn data(self: &MacroStepList, index: &QModelIndex, role: i32) -> QVariant;
        #[cxx_override]
        fn role_names(self: &MacroStepList) -> QHash_i32_QByteArray;

        #[qsignal]
        #[cxx_name = "actionAdded"]
        fn action_added(self: Pin<&mut MacroStepList>);

        /// One change of the step list, made between its begin and end rows calls: `op`
        /// "insert" (row `a`), "remove" (row `a`) or "move" (row `a` to `b`).
        #[qinvokable]
        #[cxx_name = "editRows"]
        fn edit_rows(self: Pin<&mut MacroStepList>, op: &QString, a: i32, b: i32);
        /// Its editor and own address; set once by the factory.
        fn set_list(self: Pin<&mut MacroStepList>, handle: u64, address: usize);

        #[qobject]
        #[qproperty(QString, action_type, cxx_name = "actionType", READ = action_type_get, CONSTANT)]
        #[qproperty(QString, input_type, cxx_name = "inputType", READ = input_type_get, WRITE = input_type_set, NOTIFY = changed)]
        #[qproperty(QString, label, READ = label_get, NOTIFY = changed)]
        #[qproperty(bool, is_pressed, cxx_name = "isPressed", READ = is_pressed_get, WRITE = is_pressed_set, NOTIFY = changed)]
        #[qproperty(f64, axis_value, cxx_name = "axisValue", READ = axis_value_get, WRITE = axis_value_set, NOTIFY = changed)]
        #[qproperty(QString, hat_direction, cxx_name = "hatDirection", READ = hat_direction_get, WRITE = hat_direction_set, NOTIFY = changed)]
        #[qproperty(QString, key, READ = key_get, NOTIFY = changed)]
        #[qproperty(QVariant, logical_input_identifier, cxx_name = "logicalInputIdentifier", READ = logical_input_identifier_get, WRITE = logical_input_identifier_set, NOTIFY = changed)]
        #[qproperty(bool, needs_control, cxx_name = "needsControl", READ = needs_control_get, NOTIFY = changed)]
        #[qproperty(QString, axis_mode, cxx_name = "axisMode", READ = axis_mode_get, WRITE = axis_mode_set, NOTIFY = changed)]
        #[qproperty(QList_QVariant, input_choices, cxx_name = "inputChoices", READ = input_choices_get, NOTIFY = changed)]
        #[qproperty(QString, input_uid, cxx_name = "inputUid", READ = input_uid_get, WRITE = input_uid_set, NOTIFY = changed)]
        #[qproperty(bool, needs_input, cxx_name = "needsInput", READ = needs_input_get, NOTIFY = changed)]
        #[qproperty(bool, is_missing, cxx_name = "isMissing", READ = is_missing_get, NOTIFY = changed)]
        #[qproperty(QString, button, READ = button_get, NOTIFY = changed)]
        #[qproperty(i32, dx, READ = dx_get, WRITE = dx_set, NOTIFY = changed)]
        #[qproperty(i32, dy, READ = dy_get, WRITE = dy_set, NOTIFY = changed)]
        #[qproperty(f64, duration, READ = duration_get, WRITE = duration_set, NOTIFY = changed)]
        #[qproperty(i32, input_id, cxx_name = "inputId", READ = input_id_get, WRITE = input_id_set, NOTIFY = changed)]
        #[qproperty(i32, vjoy_id, cxx_name = "vjoyId", READ = vjoy_id_get, WRITE = vjoy_id_set, NOTIFY = changed)]
        #[qproperty(QString, problem, READ = problem_get, CONSTANT)]
        type MacroStep = super::MacroStepRust;

        #[qsignal]
        fn changed(self: Pin<&mut MacroStep>);

        fn action_type_get(self: &MacroStep) -> QString;
        fn input_type_get(self: &MacroStep) -> QString;
        fn input_type_set(self: Pin<&mut MacroStep>, value: &QString);
        fn label_get(self: &MacroStep) -> QString;
        fn is_pressed_get(self: &MacroStep) -> bool;
        fn is_pressed_set(self: Pin<&mut MacroStep>, value: bool);
        fn axis_value_get(self: &MacroStep) -> f64;
        fn axis_value_set(self: Pin<&mut MacroStep>, value: f64);
        fn hat_direction_get(self: &MacroStep) -> QString;
        fn hat_direction_set(self: Pin<&mut MacroStep>, value: &QString);
        fn key_get(self: &MacroStep) -> QString;
        fn logical_input_identifier_get(self: &MacroStep) -> QVariant;
        fn logical_input_identifier_set(self: Pin<&mut MacroStep>, value: &QVariant);
        fn needs_control_get(self: &MacroStep) -> bool;
        fn axis_mode_get(self: &MacroStep) -> QString;
        fn axis_mode_set(self: Pin<&mut MacroStep>, value: &QString);
        fn input_choices_get(self: &MacroStep) -> QList_QVariant;
        fn input_uid_get(self: &MacroStep) -> QString;
        fn input_uid_set(self: Pin<&mut MacroStep>, value: &QString);
        fn needs_input_get(self: &MacroStep) -> bool;
        fn is_missing_get(self: &MacroStep) -> bool;
        fn button_get(self: &MacroStep) -> QString;
        fn dx_get(self: &MacroStep) -> i32;
        fn dx_set(self: Pin<&mut MacroStep>, value: i32);
        fn dy_get(self: &MacroStep) -> i32;
        fn dy_set(self: Pin<&mut MacroStep>, value: i32);
        fn duration_get(self: &MacroStep) -> f64;
        fn duration_set(self: Pin<&mut MacroStep>, value: f64);
        fn input_id_get(self: &MacroStep) -> i32;
        fn input_id_set(self: Pin<&mut MacroStep>, value: i32);
        fn vjoy_id_get(self: &MacroStep) -> i32;
        fn vjoy_id_set(self: Pin<&mut MacroStep>, value: i32);
        fn problem_get(self: &MacroStep) -> QString;

        /// The first recorded joystick input (plain events: `deviceGuid`, `eventType`,
        /// `identifier`).
        #[qinvokable]
        #[cxx_name = "updateJoystick"]
        fn update_joystick(self: Pin<&mut MacroStep>, data: &QList_QVariant);
        /// The first recorded key.
        #[qinvokable]
        #[cxx_name = "updateKey"]
        fn update_key(self: Pin<&mut MacroStep>, data: &QList_QVariant);
        /// The first recorded mouse button.
        #[qinvokable]
        #[cxx_name = "updateButton"]
        fn update_button(self: Pin<&mut MacroStep>, data: &QList_QVariant);
        /// Its editor, its step's key and kind; set once by the factory.
        fn set_step(
            self: Pin<&mut MacroStep>,
            handle: u64,
            address: usize,
            key: u64,
            tag: &QString,
        );
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut MacroStepList>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_insert_rows(self: Pin<&mut MacroStepList>);
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut MacroStepList>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );
        #[inherit]
        fn end_remove_rows(self: Pin<&mut MacroStepList>);
        #[inherit]
        fn begin_move_rows(
            self: Pin<&mut MacroStepList>,
            source_parent: &QModelIndex,
            source_first: i32,
            source_last: i32,
            destination_parent: &QModelIndex,
            destination_child: i32,
        ) -> bool;
        #[inherit]
        fn end_move_rows(self: Pin<&mut MacroStepList>);
    }
}
