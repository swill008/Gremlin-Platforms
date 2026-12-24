// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of the Condition editor: its list, one editor per kind of condition and comparator, and the hat list (the Rust sides are in
//! `action_editor_models/condition_model.rs`, which declares this module). cxx-qt-build takes
//! one folder of bridge files per QML module, so it is in `src/` with the others.

use super::{
    ConditionModelRust, CurrentInputConditionModelRust, DirectionComparatorModelRust,
    HatDirectionsRust, JoystickConditionModelRust, KeyboardConditionModelRust,
    LogicalDeviceConditionModelRust, ModeConditionModelRust, PressedComparatorModelRust,
    RangeComparatorModelRust, VJoyConditionModelRust,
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
        // BEGIN CONDITION OBJECTS (hand-written)
        #[qobject]
        #[qproperty(bool, can_switch, cxx_name = "canSwitch", READ = can_switch_get, NOTIFY = states_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = comparator_changed)]
        #[qproperty(QVariant, comparator, READ = comparator_get, NOTIFY = comparator_changed)]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, NOTIFY = condition_type_changed)]
        #[qproperty(QList_QVariant, states, READ = states_get, NOTIFY = states_changed)]
        #[qproperty(QList_QVariant, osc_inputs, cxx_name = "oscInputs", READ = osc_inputs_get, CONSTANT)]
        type JoystickConditionModel = super::JoystickConditionModelRust;

        #[qsignal]
        fn condition_type_changed(self: Pin<&mut JoystickConditionModel>);
        #[qsignal]
        fn comparator_changed(self: Pin<&mut JoystickConditionModel>);
        #[qsignal]
        fn states_changed(self: Pin<&mut JoystickConditionModel>, names: QVariant);

        fn can_switch_get(self: &JoystickConditionModel) -> bool;
        fn is_valid_get(self: &JoystickConditionModel) -> bool;
        fn comparator_get(self: &JoystickConditionModel) -> QVariant;
        fn condition_type_get(self: &JoystickConditionModel) -> QString;
        fn states_get(self: &JoystickConditionModel) -> QList_QVariant;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut JoystickConditionModel>, handle: u64, key: i64);
        /// Device names changed (a Joystick condition's editor follows them).
        #[qinvokable]
        fn follow_names(self: Pin<&mut JoystickConditionModel>);
        fn osc_inputs_get(self: &JoystickConditionModel) -> QList_QVariant;
        #[qinvokable]
        fn update_from_user_input(self: Pin<&mut JoystickConditionModel>, data: &QList_QVariant);
        #[qinvokable]
        fn set_osc_input(self: Pin<&mut JoystickConditionModel>, uid: &QString);

        #[qobject]
        #[qproperty(bool, can_switch, cxx_name = "canSwitch", READ = can_switch_get, NOTIFY = states_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = comparator_changed)]
        #[qproperty(QVariant, comparator, READ = comparator_get, NOTIFY = comparator_changed)]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, NOTIFY = condition_type_changed)]
        #[qproperty(QList_QVariant, states, READ = states_get, NOTIFY = states_changed)]
        type KeyboardConditionModel = super::KeyboardConditionModelRust;

        #[qsignal]
        fn condition_type_changed(self: Pin<&mut KeyboardConditionModel>);
        #[qsignal]
        fn comparator_changed(self: Pin<&mut KeyboardConditionModel>);
        #[qsignal]
        fn states_changed(self: Pin<&mut KeyboardConditionModel>, names: QVariant);

        fn can_switch_get(self: &KeyboardConditionModel) -> bool;
        fn is_valid_get(self: &KeyboardConditionModel) -> bool;
        fn comparator_get(self: &KeyboardConditionModel) -> QVariant;
        fn condition_type_get(self: &KeyboardConditionModel) -> QString;
        fn states_get(self: &KeyboardConditionModel) -> QList_QVariant;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut KeyboardConditionModel>, handle: u64, key: i64);
        /// Device names changed (a Joystick condition's editor follows them).
        #[qinvokable]
        fn follow_names(self: Pin<&mut KeyboardConditionModel>);
        #[qinvokable]
        fn update_from_user_input(self: Pin<&mut KeyboardConditionModel>, data: &QList_QVariant);

        #[qobject]
        #[qproperty(bool, can_switch, cxx_name = "canSwitch", READ = can_switch_get, NOTIFY = states_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = comparator_changed)]
        #[qproperty(QVariant, comparator, READ = comparator_get, NOTIFY = comparator_changed)]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, NOTIFY = condition_type_changed)]
        #[qproperty(QList_QVariant, states, READ = states_get, NOTIFY = states_changed)]
        #[qproperty(QStringList, comparator_kinds, cxx_name = "comparatorKinds", READ = comparator_kinds_get, NOTIFY = comparator_changed)]
        type CurrentInputConditionModel = super::CurrentInputConditionModelRust;

        #[qsignal]
        fn condition_type_changed(self: Pin<&mut CurrentInputConditionModel>);
        #[qsignal]
        fn comparator_changed(self: Pin<&mut CurrentInputConditionModel>);
        #[qsignal]
        fn states_changed(self: Pin<&mut CurrentInputConditionModel>, names: QVariant);

        fn can_switch_get(self: &CurrentInputConditionModel) -> bool;
        fn is_valid_get(self: &CurrentInputConditionModel) -> bool;
        fn comparator_get(self: &CurrentInputConditionModel) -> QVariant;
        fn condition_type_get(self: &CurrentInputConditionModel) -> QString;
        fn states_get(self: &CurrentInputConditionModel) -> QList_QVariant;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut CurrentInputConditionModel>, handle: u64, key: i64);
        /// The test kinds it offers: its box's input type's, or all three for a box nothing
        /// reaches (`range`, `pressed`, `direction`).
        fn comparator_kinds_get(self: &CurrentInputConditionModel) -> QStringList;
        /// Its test becomes one of `comparatorKinds`.
        #[qinvokable]
        #[cxx_name = "setComparatorKind"]
        fn set_comparator_kind(self: Pin<&mut CurrentInputConditionModel>, name: &QString);
        /// Device names changed (a Joystick condition's editor follows them).
        #[qinvokable]
        fn follow_names(self: Pin<&mut CurrentInputConditionModel>);

        #[qobject]
        #[qproperty(bool, can_switch, cxx_name = "canSwitch", READ = can_switch_get, NOTIFY = states_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = comparator_changed)]
        #[qproperty(QVariant, comparator, READ = comparator_get, NOTIFY = comparator_changed)]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, NOTIFY = condition_type_changed)]
        #[qproperty(QList_QVariant, states, READ = states_get, NOTIFY = states_changed)]
        #[qproperty(i32, vjoy_device_id, cxx_name = "vjoyDeviceId", READ = vjoy_device_id_get, WRITE = vjoy_device_id_set, NOTIFY = vjoy_condition_changed)]
        #[qproperty(i32, vjoy_input_id, cxx_name = "vjoyInputId", READ = vjoy_input_id_get, WRITE = vjoy_input_id_set, NOTIFY = vjoy_condition_changed)]
        #[qproperty(QString, vjoy_input_type, cxx_name = "vjoyInputType", READ = vjoy_input_type_get, WRITE = vjoy_input_type_set, NOTIFY = vjoy_condition_changed)]
        type VJoyConditionModel = super::VJoyConditionModelRust;

        #[qsignal]
        fn condition_type_changed(self: Pin<&mut VJoyConditionModel>);
        #[qsignal]
        fn comparator_changed(self: Pin<&mut VJoyConditionModel>);
        #[qsignal]
        fn states_changed(self: Pin<&mut VJoyConditionModel>, names: QVariant);

        fn can_switch_get(self: &VJoyConditionModel) -> bool;
        fn is_valid_get(self: &VJoyConditionModel) -> bool;
        fn comparator_get(self: &VJoyConditionModel) -> QVariant;
        fn condition_type_get(self: &VJoyConditionModel) -> QString;
        fn states_get(self: &VJoyConditionModel) -> QList_QVariant;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut VJoyConditionModel>, handle: u64, key: i64);
        /// Device names changed (a Joystick condition's editor follows them).
        #[qinvokable]
        fn follow_names(self: Pin<&mut VJoyConditionModel>);
        #[qsignal]
        fn vjoy_condition_changed(self: Pin<&mut VJoyConditionModel>);
        fn vjoy_device_id_get(self: &VJoyConditionModel) -> i32;
        fn vjoy_device_id_set(self: Pin<&mut VJoyConditionModel>, value: i32);
        fn vjoy_input_id_get(self: &VJoyConditionModel) -> i32;
        fn vjoy_input_id_set(self: Pin<&mut VJoyConditionModel>, value: i32);
        fn vjoy_input_type_get(self: &VJoyConditionModel) -> QString;
        fn vjoy_input_type_set(self: Pin<&mut VJoyConditionModel>, value: &QString);

        #[qobject]
        #[qproperty(bool, can_switch, cxx_name = "canSwitch", READ = can_switch_get, NOTIFY = states_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = comparator_changed)]
        #[qproperty(QVariant, comparator, READ = comparator_get, NOTIFY = comparator_changed)]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, NOTIFY = condition_type_changed)]
        #[qproperty(QList_QVariant, states, READ = states_get, NOTIFY = states_changed)]
        #[qproperty(QVariant, logical_input_identifier, cxx_name = "logicalInputIdentifier", READ = logical_input_identifier_get, WRITE = logical_input_identifier_set, NOTIFY = logical_input_identifier_changed)]
        type LogicalDeviceConditionModel = super::LogicalDeviceConditionModelRust;

        #[qsignal]
        fn condition_type_changed(self: Pin<&mut LogicalDeviceConditionModel>);
        #[qsignal]
        fn comparator_changed(self: Pin<&mut LogicalDeviceConditionModel>);
        #[qsignal]
        fn states_changed(self: Pin<&mut LogicalDeviceConditionModel>, names: QVariant);

        fn can_switch_get(self: &LogicalDeviceConditionModel) -> bool;
        fn is_valid_get(self: &LogicalDeviceConditionModel) -> bool;
        fn comparator_get(self: &LogicalDeviceConditionModel) -> QVariant;
        fn condition_type_get(self: &LogicalDeviceConditionModel) -> QString;
        fn states_get(self: &LogicalDeviceConditionModel) -> QList_QVariant;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut LogicalDeviceConditionModel>, handle: u64, key: i64);
        /// Device names changed (a Joystick condition's editor follows them).
        #[qinvokable]
        fn follow_names(self: Pin<&mut LogicalDeviceConditionModel>);
        #[qsignal]
        fn logical_input_identifier_changed(self: Pin<&mut LogicalDeviceConditionModel>);
        fn logical_input_identifier_get(self: &LogicalDeviceConditionModel) -> QVariant;
        fn logical_input_identifier_set(
            self: Pin<&mut LogicalDeviceConditionModel>,
            value: &QVariant,
        );

        #[qobject]
        #[qproperty(QString, type_name, cxx_name = "typeName", READ = type_name_get, NOTIFY = type_changed)]
        #[qproperty(f64, lower_limit, cxx_name = "lowerLimit", READ = lower_limit_get, WRITE = lower_limit_set, NOTIFY = lower_limit_changed)]
        #[qproperty(f64, upper_limit, cxx_name = "upperLimit", READ = upper_limit_get, WRITE = upper_limit_set, NOTIFY = upper_limit_changed)]
        type RangeComparatorModel = super::RangeComparatorModelRust;

        #[qsignal]
        fn type_changed(self: Pin<&mut RangeComparatorModel>, name: QString);
        fn type_name_get(self: &RangeComparatorModel) -> QString;
        /// Its condition's record and the comparator's number; set once by the factory.
        fn set_ref(self: Pin<&mut RangeComparatorModel>, handle: u64, key: i64);
        #[qsignal]
        fn lower_limit_changed(self: Pin<&mut RangeComparatorModel>);
        #[qsignal]
        fn upper_limit_changed(self: Pin<&mut RangeComparatorModel>);
        fn lower_limit_get(self: &RangeComparatorModel) -> f64;
        fn lower_limit_set(self: Pin<&mut RangeComparatorModel>, value: f64);
        fn upper_limit_get(self: &RangeComparatorModel) -> f64;
        fn upper_limit_set(self: Pin<&mut RangeComparatorModel>, value: f64);

        #[qobject]
        #[qproperty(QString, type_name, cxx_name = "typeName", READ = type_name_get, NOTIFY = type_changed)]
        #[qproperty(bool, is_pressed, cxx_name = "isPressed", READ = is_pressed_get, WRITE = is_pressed_set, NOTIFY = is_pressed_changed)]
        #[qproperty(QString, test, READ = test_get, WRITE = test_set, NOTIFY = test_changed)]
        type PressedComparatorModel = super::PressedComparatorModelRust;

        #[qsignal]
        fn type_changed(self: Pin<&mut PressedComparatorModel>, name: QString);
        fn type_name_get(self: &PressedComparatorModel) -> QString;
        /// Its condition's record and the comparator's number; set once by the factory.
        fn set_ref(self: Pin<&mut PressedComparatorModel>, handle: u64, key: i64);
        #[qsignal]
        fn is_pressed_changed(self: Pin<&mut PressedComparatorModel>);
        #[qsignal]
        fn test_changed(self: Pin<&mut PressedComparatorModel>);
        fn is_pressed_get(self: &PressedComparatorModel) -> bool;
        fn is_pressed_set(self: Pin<&mut PressedComparatorModel>, value: bool);
        fn test_get(self: &PressedComparatorModel) -> QString;
        fn test_set(self: Pin<&mut PressedComparatorModel>, value: &QString);

        #[qobject]
        #[qproperty(QString, type_name, cxx_name = "typeName", READ = type_name_get, NOTIFY = type_changed)]
        #[qproperty(QVariant, model, READ = model_get, NOTIFY = directions_changed)]
        type DirectionComparatorModel = super::DirectionComparatorModelRust;

        #[qsignal]
        fn type_changed(self: Pin<&mut DirectionComparatorModel>, name: QString);
        fn type_name_get(self: &DirectionComparatorModel) -> QString;
        /// Its condition's record and the comparator's number; set once by the factory.
        fn set_ref(self: Pin<&mut DirectionComparatorModel>, handle: u64, key: i64);
        #[qsignal]
        fn directions_changed(self: Pin<&mut DirectionComparatorModel>);
        fn model_get(self: &DirectionComparatorModel) -> QVariant;

        #[qobject]
        #[qproperty(bool, hat_north, cxx_name = "hatNorth", READ = hat_north_get, WRITE = hat_north_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_north_east, cxx_name = "hatNorthEast", READ = hat_north_east_get, WRITE = hat_north_east_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_east, cxx_name = "hatEast", READ = hat_east_get, WRITE = hat_east_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south_east, cxx_name = "hatSouthEast", READ = hat_south_east_get, WRITE = hat_south_east_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south, cxx_name = "hatSouth", READ = hat_south_get, WRITE = hat_south_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_south_west, cxx_name = "hatSouthWest", READ = hat_south_west_get, WRITE = hat_south_west_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_west, cxx_name = "hatWest", READ = hat_west_get, WRITE = hat_west_set, NOTIFY = directions_changed)]
        #[qproperty(bool, hat_north_west, cxx_name = "hatNorthWest", READ = hat_north_west_get, WRITE = hat_north_west_set, NOTIFY = directions_changed)]
        type HatDirections = super::HatDirectionsRust;

        #[qsignal]
        fn directions_changed(self: Pin<&mut HatDirections>);
        fn hat_north_get(self: &HatDirections) -> bool;
        fn hat_north_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_north_east_get(self: &HatDirections) -> bool;
        fn hat_north_east_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_east_get(self: &HatDirections) -> bool;
        fn hat_east_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_south_east_get(self: &HatDirections) -> bool;
        fn hat_south_east_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_south_get(self: &HatDirections) -> bool;
        fn hat_south_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_south_west_get(self: &HatDirections) -> bool;
        fn hat_south_west_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_west_get(self: &HatDirections) -> bool;
        fn hat_west_set(self: Pin<&mut HatDirections>, value: bool);
        fn hat_north_west_get(self: &HatDirections) -> bool;
        fn hat_north_west_set(self: Pin<&mut HatDirections>, value: bool);
        /// Its condition's record and the comparator's number; set once by the factory.
        fn set_ref(self: Pin<&mut HatDirections>, handle: u64, key: i64);

        /// A mode test (16 S41, S45): "current mode is" any of the listed modes.
        #[qobject]
        #[qproperty(QString, condition_type, cxx_name = "conditionType", READ = condition_type_get, CONSTANT)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = modes_changed)]
        #[qproperty(QStringList, modes, cxx_name = "modes", READ = modes_get, NOTIFY = modes_changed)]
        #[qproperty(QStringList, all_modes, cxx_name = "allModes", READ = all_modes_get, NOTIFY = modes_changed)]
        type ModeConditionModel = super::ModeConditionModelRust;

        #[qsignal]
        #[cxx_name = "modesChanged"]
        fn modes_changed(self: Pin<&mut ModeConditionModel>);

        fn condition_type_get(self: &ModeConditionModel) -> QString;
        fn is_valid_get(self: &ModeConditionModel) -> bool;
        fn modes_get(self: &ModeConditionModel) -> QStringList;
        fn all_modes_get(self: &ModeConditionModel) -> QStringList;
        /// Its editor's record and its condition; set once by the factory.
        fn set_ref(self: Pin<&mut ModeConditionModel>, handle: u64, key: i64);
        /// Adds the mode to the test or takes it out.
        #[qinvokable]
        #[cxx_name = "setMode"]
        fn set_mode(self: Pin<&mut ModeConditionModel>, name: &QString, on: bool);
        // END CONDITION OBJECTS
        // BEGIN EDITOR ConditionModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QList_QVariant, logical_operators, cxx_name = "logicalOperators", READ = logical_operators_get, CONSTANT)]
        #[qproperty(QList_QVariant, condition_operators, cxx_name = "conditionOperators", READ = condition_operators_get, CONSTANT)]
        #[qproperty(QList_QVariant, conditions, cxx_name = "conditions", READ = conditions_get, NOTIFY = conditions_changed)]
        #[qproperty(QString, logical_operator, cxx_name = "logicalOperator", READ = logical_operator_get, WRITE = logical_operator_set, NOTIFY = logical_operator_changed)]
        // BEGIN BASE ConditionModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type ConditionModel = super::ConditionModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ConditionModel>);

        fn input_type_get(self: &ConditionModel) -> i32;

        fn name_get(self: &ConditionModel) -> QString;

        fn qml_path_get(self: &ConditionModel) -> QString;

        fn icon_get(self: &ConditionModel) -> QString;

        fn user_feedback_get(self: &ConditionModel) -> QList_QVariant;

        fn shared_with_get(self: &ConditionModel) -> QString;

        fn is_valid_get(self: &ConditionModel) -> bool;

        fn id_get(self: &ConditionModel) -> QString;

        fn can_change_activation_get(self: &ConditionModel) -> bool;

        fn action_behavior_get(self: &ConditionModel) -> QString;

        fn action_label_get(self: &ConditionModel) -> QString;
        fn action_label_set(self: Pin<&mut ConditionModel>, value: &QString);

        fn activate_on_press_get(self: &ConditionModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ConditionModel>, value: bool);

        fn activate_on_release_get(self: &ConditionModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ConditionModel>, value: bool);

        /// The binding's `behaviorChanged`.
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ConditionModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ConditionModel>, handle: u64, address: usize);
        // END BASE ConditionModel

        #[qsignal]
        #[cxx_name = "logicalOperatorChanged"]
        fn logical_operator_changed(self: Pin<&mut ConditionModel>);

        #[qsignal]
        #[cxx_name = "conditionsChanged"]
        fn conditions_changed(self: Pin<&mut ConditionModel>);

        #[qsignal]
        #[cxx_name = "actionsChanged"]
        fn actions_changed(self: Pin<&mut ConditionModel>);

        fn logical_operators_get(self: &ConditionModel) -> QList_QVariant;

        fn condition_operators_get(self: &ConditionModel) -> QList_QVariant;

        fn conditions_get(self: &ConditionModel) -> QList_QVariant;

        fn logical_operator_get(self: &ConditionModel) -> QString;
        fn logical_operator_set(self: Pin<&mut ConditionModel>, value: &QString);

        /// Adds a test of kind `a0`; `mode` is the mode a new mode test starts on ("" = the
        /// box's own, 16 S45).
        #[qinvokable]
        #[cxx_name = "addCondition"]
        fn add_condition(self: Pin<&mut ConditionModel>, a0: i32, mode: &QString);

        #[qinvokable]
        #[cxx_name = "removeCondition"]
        fn remove_condition(self: Pin<&mut ConditionModel>, a0: i32);
        // END EDITOR ConditionModel
    }
}
