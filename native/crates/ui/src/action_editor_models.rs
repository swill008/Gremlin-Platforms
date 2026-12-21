// SPDX-License-Identifier: GPL-3.0-only

//! H24 part b: the action editor models on Rust (05). Python's binding model makes them
//! through `gremlin_ui.new_action_editor(tag, handle, parent)` (`src/action_editors.cpp`,
//! the binding model is their Qt parent, as it was the Python models' parent) and keeps the
//! editor's record (data, binding, indices) in `gremlin/ui/rust_action_editors.py` under
//! the handle. Each model carries the base `ActionModel`'s members (the `BEGIN BASE` blocks,
//! written by `action_editor_models/gen_bridge.py`; their Rust side is [`action_base!`]) and
//! its own, on the rules in [`crate::action_editors`]; [`crate::action_editor_host`] reads
//! the Python data, writes it back and replays each rule's effects.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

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
        include!("cxx-qt-lib/qpointf.h");
        type QPointF = cxx_qt_lib::QPointF;

        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;

        include!("gremlin_ui_action_editors.h");

        /// A `QVariant` holding the `QObject*` at the address.
        #[cxx_name = "gremlin_ui_editor_object_variant"]
        fn editor_object_variant(address: usize) -> QVariant;
        /// The address of the `QObject*` a `QVariant` holds (0: none).
        #[cxx_name = "gremlin_ui_editor_variant_object"]
        fn editor_variant_object(value: &QVariant) -> usize;

        /// A new editor model for the action tag (0: none), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_action_editor"]
        fn new_action_editor(tag: &QString, handle: u64, parent: usize) -> usize;

        /// Emits the signal `name` of the QObject at `address` at once.
        #[cxx_name = "gremlin_ui_editor_emit"]
        fn editor_emit(address: usize, name: &QString);
        /// Deletes the QObject at `address` once control is back in the event loop.
        #[cxx_name = "gremlin_ui_editor_delete_later"]
        fn editor_delete_later(address: usize);
        /// The same with one `double` argument.
        #[cxx_name = "gremlin_ui_editor_emit_double"]
        fn editor_emit_double(address: usize, name: &QString, value: f64);

        /// Response Curve's `Deadzone` (`handle`: its editor's), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_rc_deadzone"]
        fn new_rc_deadzone(parent: usize, handle: u64) -> usize;
        /// One of Response Curve's dot objects (`id`: its number in the editor), a child of
        /// `parent`.
        #[cxx_name = "gremlin_ui_new_rc_point"]
        fn new_rc_point(parent: usize, handle: u64, id: u64) -> usize;
        /// A Condition editor (kind 0 Joystick, 1 Keyboard, 2 Current Input, 3 vJoy, 4
        /// Logical Device) of the condition `key` of the editor `handle`, a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cond_editor"]
        fn new_cond_editor(kind: i32, parent: usize, handle: u64, key: i64) -> usize;
        /// A comparator's editor (kind 0 range, 1 pressed, 2 direction), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cmp_editor"]
        fn new_cmp_editor(kind: i32, parent: usize, handle: u64, key: i64) -> usize;
        /// A direction comparator's hat list, a child of `parent`.
        #[cxx_name = "gremlin_ui_new_cond_hat"]
        fn new_cond_hat(parent: usize, handle: u64, key: i64) -> usize;
        /// Emits the signal `name` of the QObject at `address` with a QVariant argument.
        #[cxx_name = "gremlin_ui_editor_emit_variant"]
        fn editor_emit_variant(address: usize, name: &QString, value: &QVariant);
        /// Calls the invokable `name` of the QObject at `address` after `ms` ms on the Qt
        /// thread (a `QTimer` single shot; nothing when the object is gone by then).
        #[cxx_name = "gremlin_ui_editor_later"]
        fn editor_later(address: usize, ms: i32, name: &QString);
        /// Macro's step list model (`handle`: its editor's), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_macro_list"]
        fn new_macro_list(parent: usize, handle: u64) -> usize;
        /// One of Macro's step models (`key`: the step's number in the editor's record,
        /// `tag` its kind), a child of `parent`.
        #[cxx_name = "gremlin_ui_new_macro_step"]
        fn new_macro_step(parent: usize, handle: u64, key: u64, tag: &QString) -> usize;
        /// The int property `name` of the QObject at `address` (-1: none such).
        #[cxx_name = "gremlin_ui_editor_int_property"]
        fn editor_int_property(address: usize, name: &QString) -> i32;
        /// Calls the slot or invokable `name` of the QObject at `address` with `args`.
        #[cxx_name = "gremlin_ui_editor_invoke"]
        fn editor_invoke(
            address: usize,
            name: &QString,
            args: &QList_QVariant,
            found: &mut bool,
        ) -> QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, live_value, cxx_name = "liveValue", READ = live_value_get, WRITE = live_value_set, NOTIFY = live_changed)]
        #[qproperty(f64, live_output, cxx_name = "liveOutput", READ = live_output_get, NOTIFY = live_changed)]
        #[qproperty(bool, live_in_use, cxx_name = "liveInUse", READ = live_in_use_get, WRITE = live_in_use_set, NOTIFY = live_in_use_changed)]
        #[qproperty(QString, curve_color, cxx_name = "curveColor", READ = curve_color_get, WRITE = curve_color_set, NOTIFY = curve_color_changed)]
        #[qproperty(QList_QVariant, extra_curves, cxx_name = "extraCurves", READ = extra_curves_get, WRITE = extra_curves_set, NOTIFY = extra_curves_changed)]
        #[qproperty(bool, show_unchanged, cxx_name = "showUnchanged", READ = show_unchanged_get, WRITE = show_unchanged_set, NOTIFY = show_unchanged_changed)]
        #[qproperty(QVariant, deadzone, READ = deadzone_get, NOTIFY = deadzone_changed)]
        #[qproperty(QPointF, selected_point_coord, cxx_name = "selectedPointCoord", READ = selected_point_coord_get, NOTIFY = selected_point_changed)]
        #[qproperty(QList_QVariant, line_points, cxx_name = "linePoints", READ = line_points_get, NOTIFY = curve_changed)]
        #[qproperty(QList_QVariant, control_points, cxx_name = "controlPoints", READ = control_points_get, NOTIFY = control_point_changed)]
        #[qproperty(bool, is_symmetric, cxx_name = "isSymmetric", READ = is_symmetric_get, WRITE = is_symmetric_set, NOTIFY = changed)]
        #[qproperty(QString, curve_type, cxx_name = "curveType", READ = curve_type_get, WRITE = curve_type_set, NOTIFY = curve_changed)]
        #[qproperty(i32, selected_point, cxx_name = "selectedPoint", READ = selected_point_get, WRITE = selected_point_set, NOTIFY = selected_point_changed)]
        // BEGIN BASE ResponseCurveModel (gen_bridge.py)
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
        type ResponseCurveModel = super::ResponseCurveModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ResponseCurveModel>);

        fn input_type_get(self: &ResponseCurveModel) -> i32;

        fn name_get(self: &ResponseCurveModel) -> QString;

        fn qml_path_get(self: &ResponseCurveModel) -> QString;

        fn icon_get(self: &ResponseCurveModel) -> QString;

        fn user_feedback_get(self: &ResponseCurveModel) -> QList_QVariant;

        fn shared_with_get(self: &ResponseCurveModel) -> QString;

        fn is_valid_get(self: &ResponseCurveModel) -> bool;

        fn id_get(self: &ResponseCurveModel) -> QString;

        fn sequence_index_get(self: &ResponseCurveModel) -> i32;

        fn root_action_id_get(self: &ResponseCurveModel) -> QString;

        fn last_in_container_get(self: &ResponseCurveModel) -> bool;

        fn can_change_activation_get(self: &ResponseCurveModel) -> bool;

        fn action_behavior_get(self: &ResponseCurveModel) -> QString;

        fn compatible_actions_get(self: &ResponseCurveModel) -> QStringList;

        fn action_label_get(self: &ResponseCurveModel) -> QString;
        fn action_label_set(self: Pin<&mut ResponseCurveModel>, value: &QString);

        fn activate_on_press_get(self: &ResponseCurveModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ResponseCurveModel>, value: bool);

        fn activate_on_release_get(self: &ResponseCurveModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ResponseCurveModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ResponseCurveModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut ResponseCurveModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut ResponseCurveModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ResponseCurveModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ResponseCurveModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ResponseCurveModel>, handle: u64, address: usize);
        // END BASE ResponseCurveModel

        #[qsignal]
        fn changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn deadzone_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn curve_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn control_point_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn selected_point_changed(self: Pin<&mut ResponseCurveModel>);
        /// A detached editor's data changed (or may have): its owner reads it.
        #[qsignal]
        fn edited(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn live_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn live_in_use_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn curve_color_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn extra_curves_changed(self: Pin<&mut ResponseCurveModel>);
        #[qsignal]
        fn show_unchanged_changed(self: Pin<&mut ResponseCurveModel>);

        fn live_value_get(self: &ResponseCurveModel) -> f64;
        fn live_value_set(self: Pin<&mut ResponseCurveModel>, value: f64);
        fn live_output_get(self: &ResponseCurveModel) -> f64;
        fn live_in_use_get(self: &ResponseCurveModel) -> bool;
        fn live_in_use_set(self: Pin<&mut ResponseCurveModel>, value: bool);
        fn curve_color_get(self: &ResponseCurveModel) -> QString;
        fn curve_color_set(self: Pin<&mut ResponseCurveModel>, value: &QString);
        fn extra_curves_get(self: &ResponseCurveModel) -> QList_QVariant;
        fn extra_curves_set(self: Pin<&mut ResponseCurveModel>, value: &QList_QVariant);
        fn show_unchanged_get(self: &ResponseCurveModel) -> bool;
        fn show_unchanged_set(self: Pin<&mut ResponseCurveModel>, value: bool);
        fn deadzone_get(self: &ResponseCurveModel) -> QVariant;
        fn selected_point_coord_get(self: &ResponseCurveModel) -> QPointF;
        fn line_points_get(self: &ResponseCurveModel) -> QList_QVariant;
        fn control_points_get(self: &ResponseCurveModel) -> QList_QVariant;
        fn is_symmetric_get(self: &ResponseCurveModel) -> bool;
        fn is_symmetric_set(self: Pin<&mut ResponseCurveModel>, value: bool);
        fn curve_type_get(self: &ResponseCurveModel) -> QString;
        fn curve_type_set(self: Pin<&mut ResponseCurveModel>, value: &QString);
        fn selected_point_get(self: &ResponseCurveModel) -> i32;
        fn selected_point_set(self: Pin<&mut ResponseCurveModel>, value: i32);

        /// The stick value (-1..1); NaN for none.
        #[qinvokable]
        fn set_live(self: Pin<&mut ResponseCurveModel>, value: f64);
        /// False: the dot is hollow (its curve is not the one in use).
        #[qinvokable]
        fn set_live_in_use(self: Pin<&mut ResponseCurveModel>, value: bool);
        /// The curve line's colour; "" for the editor's own grey.
        #[qinvokable]
        fn set_curve_color(self: Pin<&mut ResponseCurveModel>, value: &QString);
        /// Curves drawn faint, not editable: [{"points": [[x, y], ...], "color": str}, ...].
        #[qinvokable]
        fn set_extra_curves(self: Pin<&mut ResponseCurveModel>, value: &QList_QVariant);
        /// Draw the dashed Unchanged (output = stick) line.
        #[qinvokable]
        fn set_show_unchanged(self: Pin<&mut ResponseCurveModel>, value: bool);
        #[qinvokable]
        fn add_control_point(self: Pin<&mut ResponseCurveModel>, x: f64, y: f64);
        #[qinvokable]
        fn remove_control_point(self: Pin<&mut ResponseCurveModel>, idx: i32);
        #[qinvokable]
        fn set_control_point(
            self: Pin<&mut ResponseCurveModel>,
            x: f64,
            y: f64,
            idx: i32,
            is_drag_event: bool,
        );
        #[qinvokable]
        fn set_control_handle(
            self: Pin<&mut ResponseCurveModel>,
            x: f64,
            y: f64,
            idx: i32,
            handle: &QString,
            is_drag_event: bool,
        );
        #[qinvokable]
        fn update_selected_point(self: Pin<&mut ResponseCurveModel>, x: f64, y: f64);
        #[qinvokable]
        fn set_widget_size(self: Pin<&mut ResponseCurveModel>, size: i32);
        #[qinvokable]
        fn invert_curve(self: Pin<&mut ResponseCurveModel>);
        /// The curve type's default shape; Symmetric kept, the deadzone untouched.
        #[qinvokable]
        fn reset_to_default(self: Pin<&mut ResponseCurveModel>);
        /// A press on the grid that hit no point or handle (WINDOW trace only).
        #[qinvokable]
        fn trace_missed_press(self: Pin<&mut ResponseCurveModel>, x: f64, y: f64);
        /// Shift + drag on point idx ("center") or its "left" / "right" handle; false (a
        /// plain drag then) when that item's y is about 0.
        #[qinvokable]
        fn begin_scale(self: Pin<&mut ResponseCurveModel>, idx: i32, kind: &QString) -> bool;
        #[qinvokable]
        fn scale_to(self: Pin<&mut ResponseCurveModel>, y: f64);
        /// Called on a point's or handle's release: a drag has ended.
        #[qinvokable]
        fn redraw_elements(self: Pin<&mut ResponseCurveModel>);
        /// The live dot's 33 ms timer fired (`_flush_live`).
        #[qinvokable]
        fn flush_live(self: Pin<&mut ResponseCurveModel>);

        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, low, READ = low_get, WRITE = low_set, NOTIFY = low_modified)]
        #[qproperty(f64, center_low, cxx_name = "centerLow", READ = center_low_get, WRITE = center_low_set, NOTIFY = center_low_modified)]
        #[qproperty(f64, center_high, cxx_name = "centerHigh", READ = center_high_get, WRITE = center_high_set, NOTIFY = center_high_modified)]
        #[qproperty(f64, high, READ = high_get, WRITE = high_set, NOTIFY = high_modified)]
        type Deadzone = super::DeadzoneRust;

        #[qsignal]
        fn changed(self: Pin<&mut Deadzone>);
        #[qsignal]
        fn low_modified(self: Pin<&mut Deadzone>, value: f64);
        #[qsignal]
        fn center_low_modified(self: Pin<&mut Deadzone>, value: f64);
        #[qsignal]
        fn center_high_modified(self: Pin<&mut Deadzone>, value: f64);
        #[qsignal]
        fn high_modified(self: Pin<&mut Deadzone>, value: f64);

        fn low_get(self: &Deadzone) -> f64;
        fn low_set(self: Pin<&mut Deadzone>, value: f64);
        fn center_low_get(self: &Deadzone) -> f64;
        fn center_low_set(self: Pin<&mut Deadzone>, value: f64);
        fn center_high_get(self: &Deadzone) -> f64;
        fn center_high_set(self: Pin<&mut Deadzone>, value: f64);
        fn high_get(self: &Deadzone) -> f64;
        fn high_set(self: Pin<&mut Deadzone>, value: f64);
        /// Its editor; set once by the factory.
        fn set_handle(self: Pin<&mut Deadzone>, handle: u64);

        #[qobject]
        #[qproperty(QPointF, center, READ = center_get, NOTIFY = changed)]
        #[qproperty(QPointF, handle_left, cxx_name = "handleLeft", READ = handle_left_get, NOTIFY = changed)]
        #[qproperty(QPointF, handle_right, cxx_name = "handleRight", READ = handle_right_get, NOTIFY = changed)]
        #[qproperty(bool, has_handles, cxx_name = "hasHandles", READ = has_handles_get, NOTIFY = changed)]
        #[qproperty(bool, has_left, cxx_name = "hasLeft", READ = has_left_get, NOTIFY = changed)]
        #[qproperty(bool, has_right, cxx_name = "hasRight", READ = has_right_get, NOTIFY = changed)]
        type ControlPoint = super::ControlPointRust;

        #[qsignal]
        fn changed(self: Pin<&mut ControlPoint>);

        fn center_get(self: &ControlPoint) -> QPointF;
        fn handle_left_get(self: &ControlPoint) -> QPointF;
        fn handle_right_get(self: &ControlPoint) -> QPointF;
        fn has_handles_get(self: &ControlPoint) -> bool;
        fn has_left_get(self: &ControlPoint) -> bool;
        fn has_right_get(self: &ControlPoint) -> bool;
        /// Its editor and number; set once by the factory.
        fn set_point(self: Pin<&mut ControlPoint>, handle: u64, id: u64);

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
        // BEGIN EDITOR AxisDeltaModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, change_threshold, cxx_name = "changeThreshold", READ = change_threshold_get, WRITE = change_threshold_set, NOTIFY = changed)]
        // BEGIN BASE AxisDeltaModel (gen_bridge.py)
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
        // BEGIN EDITOR MapToKeyboardModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, key_combination, cxx_name = "keyCombination", READ = key_combination_get, NOTIFY = changed)]
        // BEGIN BASE MapToKeyboardModel (gen_bridge.py)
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
        // BEGIN EDITOR SendOscModel (gen_bridge.py)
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
        // BEGIN BASE SendOscModel (gen_bridge.py)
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
        // BEGIN EDITOR MergeAxisModel (gen_bridge.py)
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
        // BEGIN BASE MergeAxisModel (gen_bridge.py)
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
        // BEGIN EDITOR DualAxisDeadzoneModel (gen_bridge.py)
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
        // BEGIN BASE DualAxisDeadzoneModel (gen_bridge.py)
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
        // BEGIN EDITOR MacroModel (gen_bridge.py)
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
        // BEGIN BASE MacroModel (gen_bridge.py)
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
        // BEGIN EDITOR SmartToggleModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, delay, cxx_name = "delay", READ = delay_get, WRITE = delay_set, NOTIFY = changed)]
        // BEGIN BASE SmartToggleModel (gen_bridge.py)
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
        // BEGIN EDITOR LoadProfileModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, profile_filename, cxx_name = "profile_filename", READ = profile_filename_get, WRITE = profile_filename_set, NOTIFY = file_changed)]
        // BEGIN BASE LoadProfileModel (gen_bridge.py)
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
        // BEGIN EDITOR DescriptionModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, description, cxx_name = "description", READ = description_get, WRITE = description_set, NOTIFY = description_changed)]
        // BEGIN BASE DescriptionModel (gen_bridge.py)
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
        // BEGIN EDITOR PauseResumeModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, operation, cxx_name = "operation", READ = operation_get, WRITE = operation_set, NOTIFY = changed)]
        // BEGIN BASE PauseResumeModel (gen_bridge.py)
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
        // BEGIN EDITOR SplitAxisModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, split_value, cxx_name = "splitValue", READ = split_value_get, WRITE = split_value_set, NOTIFY = split_value_changed)]
        // BEGIN BASE SplitAxisModel (gen_bridge.py)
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
        // BEGIN EDITOR DoubleTapModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, threshold, cxx_name = "threshold", READ = threshold_get, WRITE = threshold_set, NOTIFY = threshold_changed)]
        #[qproperty(QString, activate_on, cxx_name = "activateOn", READ = activate_on_get, WRITE = activate_on_set, NOTIFY = activate_on_changed)]
        // BEGIN BASE DoubleTapModel (gen_bridge.py)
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
        // BEGIN EDITOR TempoModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(f64, threshold, cxx_name = "threshold", READ = threshold_get, WRITE = threshold_set, NOTIFY = threshold_changed)]
        #[qproperty(QString, activate_on, cxx_name = "activateOn", READ = activate_on_get, WRITE = activate_on_set, NOTIFY = activate_on_changed)]
        // BEGIN BASE TempoModel (gen_bridge.py)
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
        // BEGIN EDITOR PlaySoundModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, sound_filename, cxx_name = "soundFilename", READ = sound_filename_get, WRITE = sound_filename_set, NOTIFY = sound_filename_changed)]
        #[qproperty(i32, sound_volume, cxx_name = "soundVolume", READ = sound_volume_get, WRITE = sound_volume_set, NOTIFY = sound_volume_changed)]
        #[qproperty(QString, sound_shown, cxx_name = "soundShown", READ = sound_shown_get, NOTIFY = sound_filename_changed)]
        #[qproperty(QString, sound_note, cxx_name = "soundNote", READ = sound_note_get, NOTIFY = sound_filename_changed)]
        // BEGIN BASE PlaySoundModel (gen_bridge.py)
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
        // BEGIN EDITOR RunCommandModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, executable, cxx_name = "executable", READ = executable_get, WRITE = executable_set, NOTIFY = executable_changed)]
        #[qproperty(QString, arguments, cxx_name = "arguments", READ = arguments_get, WRITE = arguments_set, NOTIFY = arguments_changed)]
        // BEGIN BASE RunCommandModel (gen_bridge.py)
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
        // BEGIN EDITOR TextToSpeechModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, text, cxx_name = "text", READ = text_get, WRITE = text_set, NOTIFY = text_changed)]
        #[qproperty(QString, queue_mode, cxx_name = "queueMode", READ = queue_mode_get, WRITE = queue_mode_set, NOTIFY = queue_mode_changed)]
        #[qproperty(f64, playback_rate, cxx_name = "playbackRate", READ = playback_rate_get, WRITE = playback_rate_set, NOTIFY = playback_rate_changed)]
        #[qproperty(f64, playback_volume, cxx_name = "playbackVolume", READ = playback_volume_get, WRITE = playback_volume_set, NOTIFY = playback_volume_changed)]
        #[qproperty(f64, playback_pitch, cxx_name = "playbackPitch", READ = playback_pitch_get, WRITE = playback_pitch_set, NOTIFY = playback_pitch_changed)]
        // BEGIN BASE TextToSpeechModel (gen_bridge.py)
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
        // BEGIN EDITOR RootModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        // BEGIN BASE RootModel (gen_bridge.py)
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
        // BEGIN EDITOR MapToVjoyModel (gen_bridge.py)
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
        // BEGIN BASE MapToVjoyModel (gen_bridge.py)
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
        // BEGIN EDITOR AxisSensitivityModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, shape, cxx_name = "shape", READ = shape_get, WRITE = shape_set, NOTIFY = changed)]
        #[qproperty(QString, gentle_end, cxx_name = "gentleEnd", READ = gentle_end_get, WRITE = gentle_end_set, NOTIFY = changed)]
        #[qproperty(i32, curvature, cxx_name = "curvature", READ = curvature_get, WRITE = curvature_set, NOTIFY = changed)]
        #[qproperty(i32, output_range, cxx_name = "outputRange", READ = output_range_get, WRITE = output_range_set, NOTIFY = changed)]
        #[qproperty(QList_QVariant, graph_values, cxx_name = "graphValues", READ = graph_values_get, NOTIFY = changed)]
        // BEGIN BASE AxisSensitivityModel (gen_bridge.py)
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
        // BEGIN EDITOR ChangeModeModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, change_type, cxx_name = "changeType", READ = change_type_get, WRITE = change_type_set, NOTIFY = model_changed)]
        #[qproperty(QList_QVariant, target_modes, cxx_name = "targetModes", READ = target_modes_get, WRITE = target_modes_set, NOTIFY = model_changed)]
        // BEGIN BASE ChangeModeModel (gen_bridge.py)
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
        // BEGIN EDITOR HatButtonsModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, button_count, cxx_name = "buttonCount", READ = button_count_get, WRITE = button_count_set, NOTIFY = changed)]
        // BEGIN BASE HatButtonsModel (gen_bridge.py)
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
        // BEGIN EDITOR ChainModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(i32, chain_count, cxx_name = "chainCount", READ = chain_count_get, NOTIFY = changed)]
        #[qproperty(f64, timeout, cxx_name = "timeout", READ = timeout_get, WRITE = timeout_set, NOTIFY = changed)]
        // BEGIN BASE ChainModel (gen_bridge.py)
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
        // BEGIN EDITOR MapToMouseModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, button, cxx_name = "button", READ = button_get, NOTIFY = changed)]
        #[qproperty(QString, mode, cxx_name = "mode", READ = mode_get, WRITE = mode_set, NOTIFY = changed)]
        #[qproperty(i32, direction, cxx_name = "direction", READ = direction_get, WRITE = direction_set, NOTIFY = changed)]
        #[qproperty(i32, min_speed, cxx_name = "minSpeed", READ = min_speed_get, WRITE = min_speed_set, NOTIFY = changed)]
        #[qproperty(i32, max_speed, cxx_name = "maxSpeed", READ = max_speed_get, WRITE = max_speed_set, NOTIFY = changed)]
        #[qproperty(f64, time_to_max_speed, cxx_name = "timeToMaxSpeed", READ = time_to_max_speed_get, WRITE = time_to_max_speed_set, NOTIFY = changed)]
        // BEGIN BASE MapToMouseModel (gen_bridge.py)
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
        // BEGIN EDITOR MapToLogicalDeviceModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, logical_input_identifier, cxx_name = "logicalInputIdentifier", READ = logical_input_identifier_get, WRITE = logical_input_identifier_set, NOTIFY = logical_input_identifier_changed)]
        #[qproperty(QString, logical_input_type, cxx_name = "logicalInputType", READ = logical_input_type_get, NOTIFY = logical_input_identifier_changed)]
        #[qproperty(QString, axis_mode, cxx_name = "axisMode", READ = axis_mode_get, WRITE = axis_mode_set, NOTIFY = axis_mode_changed)]
        #[qproperty(f64, axis_scaling, cxx_name = "axisScaling", READ = axis_scaling_get, WRITE = axis_scaling_set, NOTIFY = axis_scaling_changed)]
        #[qproperty(bool, button_inverted, cxx_name = "buttonInverted", READ = button_inverted_get, WRITE = button_inverted_set, NOTIFY = button_inverted_changed)]
        #[qproperty(QVariant, control_picker, cxx_name = "controlPicker", READ = control_picker_get, CONSTANT)]
        // BEGIN BASE MapToLogicalDeviceModel (gen_bridge.py)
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
        // BEGIN EDITOR ReferenceModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, actions, cxx_name = "actions", READ = actions_get, NOTIFY = model_changed)]
        // BEGIN BASE ReferenceModel (gen_bridge.py)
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
        // BEGIN EDITOR ConditionModel (gen_bridge.py)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QList_QVariant, logical_operators, cxx_name = "logicalOperators", READ = logical_operators_get, CONSTANT)]
        #[qproperty(QList_QVariant, condition_operators, cxx_name = "conditionOperators", READ = condition_operators_get, CONSTANT)]
        #[qproperty(QList_QVariant, conditions, cxx_name = "conditions", READ = conditions_get, NOTIFY = conditions_changed)]
        #[qproperty(QString, logical_operator, cxx_name = "logicalOperator", READ = logical_operator_get, WRITE = logical_operator_set, NOTIFY = logical_operator_changed)]
        // BEGIN BASE ConditionModel (gen_bridge.py)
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
        // BEGIN EDITOR MapToXboxModel (gen_bridge.py)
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
        // BEGIN BASE MapToXboxModel (gen_bridge.py)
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
        // BEGIN EDITOR UnknownActionModel (hand-written)
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, note, cxx_name = "note", READ = note_get, CONSTANT)]
        // BEGIN BASE UnknownActionModel (gen_bridge.py)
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
        type UnknownActionModel = super::UnknownActionModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut UnknownActionModel>);

        fn input_type_get(self: &UnknownActionModel) -> i32;

        fn name_get(self: &UnknownActionModel) -> QString;

        fn qml_path_get(self: &UnknownActionModel) -> QString;

        fn icon_get(self: &UnknownActionModel) -> QString;

        fn user_feedback_get(self: &UnknownActionModel) -> QList_QVariant;

        fn shared_with_get(self: &UnknownActionModel) -> QString;

        fn is_valid_get(self: &UnknownActionModel) -> bool;

        fn id_get(self: &UnknownActionModel) -> QString;

        fn sequence_index_get(self: &UnknownActionModel) -> i32;

        fn root_action_id_get(self: &UnknownActionModel) -> QString;

        fn last_in_container_get(self: &UnknownActionModel) -> bool;

        fn can_change_activation_get(self: &UnknownActionModel) -> bool;

        fn action_behavior_get(self: &UnknownActionModel) -> QString;

        fn compatible_actions_get(self: &UnknownActionModel) -> QStringList;

        fn action_label_get(self: &UnknownActionModel) -> QString;
        fn action_label_set(self: Pin<&mut UnknownActionModel>, value: &QString);

        fn activate_on_press_get(self: &UnknownActionModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut UnknownActionModel>, value: bool);

        fn activate_on_release_get(self: &UnknownActionModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut UnknownActionModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &UnknownActionModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(
            self: Pin<&mut UnknownActionModel>,
            action_name: &QString,
            selector: &QString,
        );

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(
            self: Pin<&mut UnknownActionModel>,
            source: i32,
            target: i32,
            method: &QString,
        );

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut UnknownActionModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut UnknownActionModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut UnknownActionModel>, handle: u64, address: usize);
        // END BASE UnknownActionModel

        /// The warning of an action of a type this program doesn't have (04 Q7).
        fn note_get(self: &UnknownActionModel) -> QString;
        // END EDITOR UnknownActionModel
        // EDITORS END (gen_bridge.py)
    }

    // Macro's step list and step models (hand-written; `action_editor_models/macro_editor.rs`).
    #[auto_cxx_name]
    extern "RustQt" {
        /// A hardware event the recorder queued (`token`: the event kept on the Python side).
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

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QPointF, QString, QStringList, QVariant};
use serde_json::{json, Map, Value};

use crate::action_editor_host::{self as host, Handle, Sink};
use crate::action_editors::curve_json::{rc_curve_json, rc_curve_of, rc_deadzone_of};
use crate::action_editors::response_curve::{PointView, ResponseCurveEditor};
use crate::action_editors::simple::{self, SimpleEditor, Val};
use crate::action_editors::{Effect, Outcome, SlotError};

type VariantMap = QMap<QMapPair_QString_QVariant>;

// ---- Qt-side helpers and the base macro (action_editor_models/qt_support.rs) -------------

include!("action_editor_models/qt_support.rs");

// ---- table-driven editors (action_editor_models/simple_support.rs) -------------------------

include!("action_editor_models/simple_support.rs");

// ---- Response Curve (action_editor_models/response_curve.rs) -------------------------------

include!("action_editor_models/response_curve.rs");

// ---- hand-written editors of group B (action_editor_models/group_b.rs) -------------------

include!("action_editor_models/group_b.rs");

// ---- generated editors (gen_bridge.py) ---------------------------------------------------

// ---- editors in their own files -----------------------------------------------------------

include!("action_editor_models/reference_model.rs");
include!("action_editor_models/condition_model.rs");

// ---- generated editors (gen_bridge.py; action_editor_models/simple_editors.rs) ----------

include!("action_editor_models/simple_editors.rs");

// ---- Unknown action (hand-written) ----------------------------------------------------------

/// Rust state behind `UnknownActionModel`: the editor of an action of a type this program
/// doesn't have, a note and nothing to edit (`gremlin/ui/unknown_action_model.py`).
#[derive(Default)]
pub struct UnknownActionModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for UnknownActionModelRust {}

action_base!(UnknownActionModel);

#[cfg(test)]
mod unknown_tests;

impl qobject::UnknownActionModel {
    fn note_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), "note"))
    }
}

// ---- Macro ---------------------------------------------------------------------------------

mod macro_editor;
pub use macro_editor::{macro_orphan_record, MacroModelRust, MacroStepListRust, MacroStepRust};

action_base!(MacroModel);
