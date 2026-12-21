// SPDX-License-Identifier: GPL-3.0-only

// The bridge and Rust impl of the Condition editor on the rules in `action_editors/condition.rs`:
// `ConditionModel` (the list), one editor for each kind of condition, one for each kind
// of comparator and the hat list. Each call reads what it needs from the action's data
// (`cond_list` / `cond_one` / `cond_cmp`: the Python model read them live), runs the rule
// on a one-condition copy (a list call on the whole list), writes what changed back
// before anything is replayed (`ConditionCalls::apply`: the objects' own fields; the
// counted edits the rule listed are noted once there) and then replays the effects in
// order. The calls are the backend's typed ones (`RustEditorBackend::condition`). No
// borrow is held across a backend call or a signal. The editors of a handle are kept in `CND`
// (the condition's number in its record, the editor's address); a removed condition's
// editor keeps its condition (the record keeps it) and stops following device names.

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
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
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

        fn sequence_index_get(self: &ConditionModel) -> i32;

        fn root_action_id_get(self: &ConditionModel) -> QString;

        fn last_in_container_get(self: &ConditionModel) -> bool;

        fn can_change_activation_get(self: &ConditionModel) -> bool;

        fn action_behavior_get(self: &ConditionModel) -> QString;

        fn compatible_actions_get(self: &ConditionModel) -> QStringList;

        fn action_label_get(self: &ConditionModel) -> QString;
        fn action_label_set(self: Pin<&mut ConditionModel>, value: &QString);

        fn activate_on_press_get(self: &ConditionModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ConditionModel>, value: bool);

        fn activate_on_release_get(self: &ConditionModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ConditionModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ConditionModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut ConditionModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut ConditionModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ConditionModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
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

        #[qinvokable]
        #[cxx_name = "addCondition"]
        fn add_condition(self: Pin<&mut ConditionModel>, a0: i32);

        #[qinvokable]
        #[cxx_name = "removeCondition"]
        fn remove_condition(self: Pin<&mut ConditionModel>, a0: i32);
        // END EDITOR ConditionModel
    }

}

use crate::action_editor_backend::condition::ConditionEnv;
use crate::action_editors::condition as cnd;

/// One condition's editor (a child of the list model) and the key of its condition.
struct CondEntry {
    key: i64,
    address: usize,
}

/// One comparator's editor and, for a direction comparator, its hat list.
struct CmpEntry {
    address: usize,
    hat: usize,
}

/// What the editors of one record share (all on the Qt thread).
struct CondShared {
    /// The list model's address (0: a condition with no list).
    model: usize,
    entries: RefCell<Vec<CondEntry>>,
    cmps: RefCell<HashMap<i64, CmpEntry>>,
}

thread_local! {
    static CND: RefCell<HashMap<Handle, Rc<CondShared>>> = RefCell::new(HashMap::new());
}

fn shared_of(handle: Handle) -> Option<Rc<CondShared>> {
    CND.with(|map| map.borrow().get(&handle).cloned())
}

fn shared_for(handle: Handle, model: usize) -> Rc<CondShared> {
    if let Some(found) = shared_of(handle) {
        return found;
    }
    let made = Rc::new(CondShared {
        model,
        entries: RefCell::new(Vec::new()),
        cmps: RefCell::new(HashMap::new()),
    });
    CND.with(|map| map.borrow_mut().insert(handle, Rc::clone(&made)));
    made
}

fn kind_index(kind: cnd::Kind) -> i32 {
    match kind {
        cnd::Kind::Joystick => 0,
        cnd::Kind::Keyboard => 1,
        cnd::Kind::CurrentInput => 2,
        cnd::Kind::VJoy => 3,
        cnd::Kind::LogicalDevice => 4,
    }
}

/// The editor of the condition `key` (made on first use, as Python's `_condition_model`).
fn ensure_editor(
    handle: Handle,
    shared: &CondShared,
    key: i64,
    kind: cnd::Kind,
    parent: usize,
) -> usize {
    let found = shared
        .entries
        .borrow()
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.address);
    if let Some(address) = found {
        return address;
    }
    let address = shims::new_cond_editor(kind_index(kind), parent, handle, key);
    shared.entries.borrow_mut().push(CondEntry { key, address });
    let at = u64::try_from(address).unwrap_or(0);
    editor_call(handle, "condition", |cx| {
        cx.backend
            .condition()?
            .created(cx, key, at, kind == cnd::Kind::Joystick)
    });
    address
}

fn editor_address(shared: &CondShared, key: i64) -> Option<usize> {
    shared
        .entries
        .borrow()
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.address)
}

/// The editor of the comparator `ckey` (a direction comparator's with its hat list).
fn ensure_cmp(handle: Handle, shared: &CondShared, ckey: i64, kind: &str, parent: usize) -> usize {
    if let Some(found) = shared.cmps.borrow().get(&ckey) {
        return found.address;
    }
    let index = match kind {
        "range" => 0,
        "pressed" => 1,
        _ => 2,
    };
    let address = shims::new_cmp_editor(index, parent, handle, ckey);
    let hat = if index == 2 {
        shims::new_cond_hat(address, handle, ckey)
    } else {
        0
    };
    shared
        .cmps
        .borrow_mut()
        .insert(ckey, CmpEntry { address, hat });
    address
}

/// What the rules ask of the PC: the backend's [`ConditionEnv`] for the editor `handle`.
/// A failed question is logged as `condition raised: <error>` and reads as nothing.
struct CondEnv(Handle);

impl CondEnv {
    fn ask<T: Default>(&self, f: impl FnOnce(&dyn ConditionEnv) -> Result<T, PyError>) -> T {
        editor_call(self.0, "condition", |cx| f(cx.backend.condition()?.env())).unwrap_or_default()
    }
}

impl cnd::Env for CondEnv {
    fn logical_controls(&self) -> Vec<(cnd::It, i64)> {
        self.ask(|env| env.logical_controls())
    }
    fn logical_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        self.ask(|env| env.logical_resolve(uid, it, id))
    }
    fn logical_label(&self, it: cnd::It, id: i64) -> Option<String> {
        self.ask(|env| env.logical_label(it, id))
    }
    fn logical_guid(&self) -> String {
        self.ask(|env| env.logical_guid())
    }
    fn first_claimed_output(&self) -> Option<(i64, cnd::It, i64)> {
        self.ask(|env| env.first_claimed_output())
    }
    fn vjoy_module_name(&self, id: i64) -> Option<String> {
        self.ask(|env| env.vjoy_module_name(id))
    }
    fn key_name(&self, scan: i64, ext: bool) -> String {
        self.ask(|env| env.key_name(scan, ext))
    }
    fn joystick_present(&self, guid: &str) -> bool {
        self.ask(|env| env.joystick_present(guid))
    }
    fn has_mapping(&self, guid: &str) -> bool {
        self.ask(|env| env.has_mapping(guid))
    }
    fn input_name(&self, guid: &str, it: cnd::It, id: i64) -> String {
        self.ask(|env| env.input_name(guid, it, id))
            .unwrap_or_default()
    }
    fn ui_string(&self, it: cnd::It, id: i64) -> String {
        self.ask(|env| env.ui_string(it, id)).unwrap_or_default()
    }
    fn shown_name(&self, guid: &str) -> String {
        self.ask(|env| env.shown_name(guid))
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        self.ask(|env| env.osc_resolve(uid, it, id))
    }
    fn osc_identifier(&self, uid: &str) -> Option<(cnd::It, i64)> {
        self.ask(|env| env.osc_identifier(uid))
    }
    fn osc_label(&self, uid: &str) -> Option<String> {
        self.ask(|env| env.osc_label(uid))
    }
    fn osc_rows(&self) -> Vec<cnd::OscRow> {
        self.ask(|env| env.osc_rows())
    }
}

/// The whole list as the rules read it.
fn list_editor(handle: Handle) -> Option<cnd::ConditionEditor> {
    let list = editor_call(handle, "conditions", |cx| cx.backend.condition()?.list(cx))?;
    Some(cnd::ConditionEditor::new(
        list.op,
        list.behavior,
        list.conds.into_iter().map(|view| view.cond).collect(),
    ))
}

/// One condition as the rules read it (alone in its list, so its index is 0).
/// The operator is `all` (2), as Python's one-condition model read it.
fn one_editor(handle: Handle, key: i64) -> Option<cnd::ConditionEditor> {
    let (behavior, view) = editor_call(handle, "condition", |cx| {
        cx.backend.condition()?.one(cx, key)
    })??;
    Some(cnd::ConditionEditor::new(2, behavior, vec![view.cond]))
}

/// A comparator alone, as a comparator's editor reads it.
fn cmp_editor(handle: Handle, ckey: i64) -> Option<cnd::ConditionEditor> {
    let comparator = editor_call(handle, "comparator", |cx| {
        cx.backend.condition()?.comparator(cx, ckey)
    })??;
    Some(cnd::ConditionEditor::new(
        2,
        cnd::It::Button,
        vec![cnd::Cond {
            kind: cnd::Kind::Joystick,
            comparator: Some(comparator),
            states: Vec::new(),
        }],
    ))
}

/// The counted edits (`EditNoted`) an outcome lists.
fn counted<T>(outcome: &Outcome<T>) -> u64 {
    let count = outcome
        .effects
        .iter()
        .filter(|e| matches!(e, Effect::EditNoted))
        .count();
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// Replays a condition's, comparator's or the list's effects on the editors' objects.
struct CondSink {
    handle: Handle,
    key: i64,
    /// The comparator whose editor ran (`comparator.*` effects).
    ckey: Option<i64>,
}

impl CondSink {
    /// `statesChanged(names)`: the names as they read now (their log lines were the
    /// rule's own; none are made twice).
    fn names(&self) -> QList<QVariant> {
        if let Some(mut ed) = one_editor(self.handle, self.key) {
            if let Ok(names) = ed.states(0, &CondEnv(self.handle)).result {
                return names_list(names);
            }
        }
        QList::<QVariant>::default()
    }
}

impl Sink for CondSink {
    /// The Condition's program lines (a refused add's `showNotification:Condition:<text>`, a
    /// notice by its signal name) are its own (`ConditionCalls::program`).
    fn program(&mut self, handle: Handle, name: &'static str) {
        editor_call(handle, name, |cx| cx.backend.condition()?.program(cx, name));
    }

    fn signal(&mut self, name: &'static str) {
        let model = shared_of(self.handle).map_or(0, |s| s.model);
        if model != 0 {
            emit(model, name);
        }
    }

    fn item_signal(&mut self, name: &'static str, _index: usize) {
        let Some(shared) = shared_of(self.handle) else {
            return;
        };
        if let Some(rest) = name.strip_prefix("comparator.") {
            let target = self
                .ckey
                .and_then(|k| shared.cmps.borrow().get(&k).map(|e| (e.address, e.hat)));
            match (target, rest) {
                (Some((_, hat)), "hat.directionsChanged") => {
                    if hat != 0 {
                        emit(hat, "directionsChanged");
                    }
                }
                (Some((address, _)), other) if !other.starts_with("hat.") => {
                    emit(address, other);
                }
                _ => {}
            }
            return;
        }
        let Some(address) = editor_address(&shared, self.key) else {
            return;
        };
        if name == "statesChanged" {
            let names = self.names();
            shims::editor_emit_variant(address, &QString::from(name), &QVariant::from(&names));
        } else {
            emit(address, name);
        }
    }
}

/// One condition's rule: read, run on the one-item list, write back, replay.
fn run_cond<T>(
    handle: Handle,
    key: i64,
    slot: &str,
    f: impl FnOnce(&mut cnd::ConditionEditor, &CondEnv) -> Outcome<T>,
) -> Option<T> {
    let mut ed = one_editor(handle, key)?;
    let before = ed.conditions()[0].clone();
    let outcome = f(&mut ed, &CondEnv(handle));
    let edits = counted(&outcome);
    let after = ed.conditions()[0].clone();
    if after != before || edits > 0 {
        editor_call(handle, slot, |cx| {
            cx.backend
                .condition()?
                .apply(cx, key, after.comparator.as_ref(), &after.states, edits)
        });
    }
    let mut sink = CondSink {
        handle,
        key,
        ckey: None,
    };
    let changed = after != before || edits > 0;
    host::finish_changed(handle, slot, outcome, &mut sink, changed)
}

/// One comparator's rule.
fn run_cmp<T>(
    handle: Handle,
    ckey: i64,
    slot: &str,
    f: impl FnOnce(&mut cnd::ConditionEditor) -> Outcome<T>,
) -> Option<T> {
    let mut ed = cmp_editor(handle, ckey)?;
    let before = ed.conditions()[0].comparator.clone();
    let outcome = f(&mut ed);
    let edits = counted(&outcome);
    let after = ed.conditions()[0].comparator.clone();
    if let Some(after) = &after {
        if Some(after) != before.as_ref() || edits > 0 {
            editor_call(handle, slot, |cx| {
                cx.backend
                    .condition()?
                    .apply_comparator(cx, ckey, after, edits)
            });
        }
    }
    let mut sink = CondSink {
        handle,
        key: 0,
        ckey: Some(ckey),
    };
    let changed = match (&after, &before) {
        (Some(a), b) => Some(a) != b.as_ref() || edits > 0,
        _ => false,
    };
    host::finish_changed(handle, slot, outcome, &mut sink, changed)
}

/// A condition's comparator editor (made on first use; null: no comparator).
fn comparator_variant(handle: Handle, key: i64) -> QVariant {
    let one = editor_call(handle, "comparator", |cx| {
        cx.backend.condition()?.one(cx, key)
    });
    let Some(Some((_, view))) = one else {
        return no_object();
    };
    let Some(kind) = view
        .cond
        .comparator
        .as_ref()
        .map(cnd::Comparator::type_name)
    else {
        return no_object();
    };
    let ckey = view.comparator_key;
    let Some(shared) = shared_of(handle) else {
        return no_object();
    };
    let Some(parent) = editor_address(&shared, key) else {
        return no_object();
    };
    shims::editor_object_variant(ensure_cmp(handle, &shared, ckey, kind, parent))
}

/// A property that is `None` in Python: QML reads null.
pub(super) fn no_object() -> QVariant {
    shims::editor_object_variant(0)
}

fn names_list(names: Vec<String>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for name in names {
        list.append(QVariant::from(&QString::from(name.as_str())));
    }
    list
}

/// The events the picker sent (plain maps: `deviceGuid`, `eventType`, `identifier`).
fn events_of(list: &QList<QVariant>) -> Vec<cnd::Ev> {
    list.iter()
        .filter_map(|v| {
            let v = json_of(v);
            let ident = v.get("identifier")?.as_array()?;
            let first = ident.first().and_then(Value::as_i64).unwrap_or(0);
            let ext = ident.get(1).and_then(Value::as_i64).unwrap_or(0) != 0;
            let it = v.get("eventType")?.as_str().unwrap_or_default();
            Some(cnd::Ev {
                it: cnd::It::from_name(it).unwrap_or(cnd::It::Invalid),
                guid: v.get("deviceGuid")?.as_str()?.to_owned(),
                id: first,
                scan: (first, ext),
            })
        })
        .collect()
}

macro_rules! cond_editor {
    ($ty:ident, $rust:ident) => {
        /// Rust state behind one condition's editor: its record and condition.
        #[derive(Default)]
        pub struct $rust {
            handle: Handle,
            key: i64,
        }

        impl qobject::$ty {
            fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
                self.as_mut().rust_mut().handle = handle;
                self.as_mut().rust_mut().key = key;
            }

            fn at(&self) -> (Handle, i64) {
                (self.rust().handle, self.rust().key)
            }

            fn can_switch_get(&self) -> bool {
                let (h, k) = self.at();
                one_editor(h, k).is_some_and(|e| e.can_switch(0))
            }

            fn is_valid_get(&self) -> bool {
                let (h, k) = self.at();
                one_editor(h, k).is_some_and(|e| e.is_valid(0))
            }

            fn comparator_get(&self) -> QVariant {
                let (h, k) = self.at();
                comparator_variant(h, k)
            }

            fn condition_type_get(&self) -> QString {
                let (h, k) = self.at();
                one_editor(h, k)
                    .map(|e| QString::from(e.condition_type(0)))
                    .unwrap_or_default()
            }

            fn states_get(&self) -> QList<QVariant> {
                let (h, k) = self.at();
                run_cond(h, k, "states", |e, env| e.states(0, env))
                    .map(names_list)
                    .unwrap_or_default()
            }

            fn follow_names(self: Pin<&mut Self>) {
                let (h, k) = self.at();
                run_cond(h, k, "followNames", |e, env| e.follow_names(0, env));
            }
        }
    };
}

cond_editor!(JoystickConditionModel, JoystickConditionModelRust);
cond_editor!(KeyboardConditionModel, KeyboardConditionModelRust);
cond_editor!(CurrentInputConditionModel, CurrentInputConditionModelRust);
cond_editor!(VJoyConditionModel, VJoyConditionModelRust);
cond_editor!(LogicalDeviceConditionModel, LogicalDeviceConditionModelRust);

impl qobject::JoystickConditionModel {
    fn osc_inputs_get(&self) -> QList<QVariant> {
        let rows = cnd::ConditionEditor::osc_inputs(&CondEnv(self.rust().handle));
        let mut list = QList::<QVariant>::default();
        for (uid, text) in rows {
            list.append(variant_of(&json!({"uid": uid, "text": text})));
        }
        list
    }

    fn update_from_user_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let (h, k) = self.at();
        let events = events_of(data);
        run_cond(h, k, "updateFromUserInput", |e, env| {
            e.joystick_update(0, &events, env)
        });
    }

    fn set_osc_input(self: Pin<&mut Self>, uid: &QString) {
        let (h, k) = self.at();
        let uid = uid.to_string();
        run_cond(h, k, "setOscInput", |e, env| e.set_osc_input(0, &uid, env));
    }
}

impl qobject::KeyboardConditionModel {
    fn update_from_user_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let (h, k) = self.at();
        let events = events_of(data);
        run_cond(h, k, "updateFromUserInput", |e, env| {
            e.keyboard_update(0, &events, env)
        });
    }
}

impl qobject::VJoyConditionModel {
    fn vjoy_device_id_get(&self) -> i32 {
        let (h, k) = self.at();
        one_editor(h, k).map_or(0, |e| i32::try_from(e.vjoy(0).0).unwrap_or(0))
    }
    fn vjoy_device_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, k) = self.at();
        run_cond(h, k, "vjoyDeviceId", |e, env| {
            e.set_vjoy_device_id(0, i64::from(value), env)
        });
    }
    fn vjoy_input_id_get(&self) -> i32 {
        let (h, k) = self.at();
        one_editor(h, k).map_or(0, |e| i32::try_from(e.vjoy(0).1).unwrap_or(0))
    }
    fn vjoy_input_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, k) = self.at();
        run_cond(h, k, "vjoyInputId", |e, env| {
            e.set_vjoy_input_id(0, i64::from(value), env)
        });
    }
    fn vjoy_input_type_get(&self) -> QString {
        let (h, k) = self.at();
        one_editor(h, k)
            .map(|e| QString::from(e.vjoy(0).2))
            .unwrap_or_default()
    }
    fn vjoy_input_type_set(self: Pin<&mut Self>, value: &QString) {
        let (h, k) = self.at();
        let text = value.to_string();
        run_cond(h, k, "vjoyInputType", |e, env| {
            e.set_vjoy_input_type(0, &text, env)
        });
    }
}

impl qobject::LogicalDeviceConditionModel {
    fn logical_input_identifier_get(&self) -> QVariant {
        let (h, k) = self.at();
        let Some(ed) = one_editor(h, k) else {
            return no_object();
        };
        let (_guid, it, id) = match ed.logical_input(0, &CondEnv(h)) {
            Ok(found) => found,
            Err(e) => {
                host::log_raise("logicalInputIdentifier", &e);
                return no_object();
            }
        };
        let Some(address) = shared_of(h).and_then(|s| editor_address(&s, k)) else {
            return no_object();
        };
        let parent = u64::try_from(address).unwrap_or(0);
        let made = editor_call(h, "logicalInputIdentifier", |cx| {
            Ok(cx.backend.condition()?.identifier(parent, it, id))
        });
        match made.and_then(|n| usize::try_from(n).ok()) {
            Some(address) => shims::editor_object_variant(address),
            None => no_object(),
        }
    }

    fn logical_input_identifier_set(self: Pin<&mut Self>, value: &QVariant) {
        let (h, k) = self.at();
        let address = shims::editor_variant_object(value);
        if address == 0 {
            log::error!(
                "logicalInputIdentifier raised: AttributeError: 'NoneType' object has no \
                 attribute 'input_type'"
            );
            return;
        }
        let object = u64::try_from(address).unwrap_or(0);
        let Some((it, id)) = editor_call(h, "logicalInputIdentifier", |cx| {
            Ok(cx.backend.condition()?.identifier_read(object))
        }) else {
            return;
        };
        run_cond(h, k, "logicalInputIdentifier", |e, env| {
            e.set_logical_input(0, it, id, env)
        });
    }
}

// ---- comparators ------------------------------------------------------------------------

macro_rules! cmp_editor {
    ($ty:ident, $rust:ident) => {
        /// Rust state behind one comparator's editor: its record and comparator.
        #[derive(Default)]
        pub struct $rust {
            handle: Handle,
            key: i64,
        }

        impl qobject::$ty {
            fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
                self.as_mut().rust_mut().handle = handle;
                self.as_mut().rust_mut().key = key;
            }

            fn read(&self) -> Option<cnd::Comparator> {
                cmp_editor(self.rust().handle, self.rust().key)
                    .and_then(|e| e.conditions()[0].comparator.clone())
            }

            fn type_name_get(&self) -> QString {
                self.read()
                    .map(|c| QString::from(c.type_name()))
                    .unwrap_or_default()
            }
        }
    };
}

cmp_editor!(RangeComparatorModel, RangeComparatorModelRust);
cmp_editor!(PressedComparatorModel, PressedComparatorModelRust);
cmp_editor!(DirectionComparatorModel, DirectionComparatorModelRust);

impl qobject::RangeComparatorModel {
    fn limits(&self) -> (f64, f64) {
        match self.read() {
            Some(cnd::Comparator::Range { lower, upper }) => (lower, upper),
            _ => (0.0, 0.0),
        }
    }
    fn lower_limit_get(&self) -> f64 {
        self.limits().0
    }
    fn lower_limit_set(self: Pin<&mut Self>, value: f64) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "lowerLimit", |e| e.set_lower(0, value));
    }
    fn upper_limit_get(&self) -> f64 {
        self.limits().1
    }
    fn upper_limit_set(self: Pin<&mut Self>, value: f64) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "upperLimit", |e| e.set_upper(0, value));
    }
}

impl qobject::PressedComparatorModel {
    fn is_pressed_get(&self) -> bool {
        matches!(
            self.read(),
            Some(cnd::Comparator::Pressed {
                is_pressed: true,
                ..
            })
        )
    }
    fn is_pressed_set(self: Pin<&mut Self>, value: bool) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "isPressed", |e| e.set_is_pressed(0, value));
    }
    fn test_get(&self) -> QString {
        match self.read() {
            Some(cnd::Comparator::Pressed { test, .. }) => QString::from(test.as_str()),
            _ => QString::default(),
        }
    }
    fn test_set(self: Pin<&mut Self>, value: &QString) {
        let (h, k) = (self.rust().handle, self.rust().key);
        let value = value.to_string();
        run_cmp(h, k, "test", |e| e.set_test(0, &value));
    }
}

impl qobject::DirectionComparatorModel {
    fn model_get(&self) -> QVariant {
        let hat = shared_of(self.rust().handle)
            .and_then(|s| s.cmps.borrow().get(&self.rust().key).map(|e| e.hat))
            .unwrap_or(0);
        if hat == 0 {
            no_object()
        } else {
            shims::editor_object_variant(hat)
        }
    }
}

/// Rust state behind a direction comparator's hat list.
#[derive(Default)]
pub struct HatDirectionsRust {
    handle: Handle,
    key: i64,
}

impl qobject::HatDirections {
    fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().key = key;
    }

    fn hat(&self, direction: &str) -> bool {
        cmp_editor(self.rust().handle, self.rust().key).is_some_and(|e| e.hat(0, direction))
    }

    fn put_hat(self: Pin<&mut Self>, direction: &str, on: bool) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "hat", |e| e.set_hat(0, direction, on));
    }

    fn hat_north_get(&self) -> bool {
        self.hat("North")
    }
    fn hat_north_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("North", value);
    }
    fn hat_north_east_get(&self) -> bool {
        self.hat("NorthEast")
    }
    fn hat_north_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("NorthEast", value);
    }
    fn hat_east_get(&self) -> bool {
        self.hat("East")
    }
    fn hat_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("East", value);
    }
    fn hat_south_east_get(&self) -> bool {
        self.hat("SouthEast")
    }
    fn hat_south_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("SouthEast", value);
    }
    fn hat_south_get(&self) -> bool {
        self.hat("South")
    }
    fn hat_south_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("South", value);
    }
    fn hat_south_west_get(&self) -> bool {
        self.hat("SouthWest")
    }
    fn hat_south_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("SouthWest", value);
    }
    fn hat_west_get(&self) -> bool {
        self.hat("West")
    }
    fn hat_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("West", value);
    }
    fn hat_north_west_get(&self) -> bool {
        self.hat("NorthWest")
    }
    fn hat_north_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("NorthWest", value);
    }
}

// ---- the list ---------------------------------------------------------------------------

/// Rust state behind `ConditionModel`.
#[derive(Default)]
pub struct ConditionModelRust {
    handle: Handle,
    address: usize,
}

impl Drop for ConditionModelRust {
    fn drop(&mut self) {
        let handle = self.handle;
        // The thread's map may be gone already at exit.
        let _ = CND.try_with(|map| map.borrow_mut().remove(&handle));
    }
}

impl Behavior for ConditionModelRust {}

action_base!(ConditionModel);

impl qobject::ConditionModel {
    fn list_sink(&self) -> CondSink {
        CondSink {
            handle: self.rust().handle,
            key: 0,
            ckey: None,
        }
    }

    fn logical_operators_get(&self) -> QList<QVariant> {
        match cnd::ConditionEditor::logical_operators() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn condition_operators_get(&self) -> QList<QVariant> {
        match cnd::ConditionEditor::condition_operators() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn conditions_get(&self) -> QList<QVariant> {
        let (h, address) = (self.rust().handle, self.rust().address);
        let conds = editor_call(h, "conditions", |cx| cx.backend.condition()?.list(cx))
            .map(|list| list.conds)
            .unwrap_or_default();
        let shared = shared_for(h, address);
        let mut list = QList::<QVariant>::default();
        for view in conds {
            let editor = ensure_editor(h, &shared, view.key, view.cond.kind, address);
            list.append(shims::editor_object_variant(editor));
        }
        list
    }

    fn logical_operator_get(&self) -> QString {
        list_editor(self.rust().handle)
            .map(|e| QString::from(e.logical_operator().as_str()))
            .unwrap_or_default()
    }

    fn logical_operator_set(self: Pin<&mut Self>, value: &QString) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let outcome = ed.set_logical_operator(&value.to_string());
        let edits = counted(&outcome);
        if edits > 0 {
            let op = ed.logical_operator().parse::<i64>().unwrap_or(0);
            editor_call(h, "logicalOperator", |cx| {
                cx.backend.condition()?.set_operator(cx, op, edits)
            });
        }
        host::finish(h, "logicalOperator", outcome, &mut self.list_sink());
    }

    fn add_condition(self: Pin<&mut Self>, a0: i32) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let before = ed.conditions().len();
        let outcome = ed.add_condition(i64::from(a0), &CondEnv(h));
        let edits = counted(&outcome);
        if ed.conditions().len() == before + 1 {
            if let Some(made) = ed.conditions().last() {
                editor_call(h, "addCondition", |cx| {
                    cx.backend.condition()?.append(cx, made, edits)
                });
            }
        } else if edits > 0 {
            // The condition was begun (its edits counted) and the add then raised.
            editor_call(h, "addCondition", |cx| {
                cx.backend.condition()?.note(cx, edits)
            });
        }
        host::finish(h, "addCondition", outcome, &mut self.list_sink());
    }

    fn remove_condition(self: Pin<&mut Self>, a0: i32) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let before = ed.conditions().len();
        let outcome = ed.remove_condition(i64::from(a0));
        let edits = counted(&outcome);
        if ed.conditions().len() + 1 == before {
            let len = i64::try_from(before).unwrap_or(0);
            let at = if a0 < 0 {
                i64::from(a0) + len
            } else {
                i64::from(a0)
            };
            let gone = editor_call(h, "removeCondition", |cx| {
                cx.backend.condition()?.remove(cx, at, edits)
            });
            if let Some(key) = gone {
                // Its editor no longer follows device names.
                // (The editor itself lives on, as the Python one did: it still reads its
                // condition and its comparator.)
                editor_call(h, "removeCondition", |cx| {
                    cx.backend.condition()?.dispose(cx, key);
                    Ok(())
                });
            }
        }
        host::finish(h, "removeCondition", outcome, &mut self.list_sink());
    }
}
