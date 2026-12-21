// SPDX-License-Identifier: GPL-3.0-only

//! The cxx-qt bridge of the Response Curve editor, its Deadzone and its control point objects (the Rust sides are in
//! `action_editor_models/response_curve.rs`, which declares this module). cxx-qt-build takes
//! one folder of bridge files per QML module, so it is in `src/` with the others.

use super::{ControlPointRust, DeadzoneRust, ResponseCurveModelRust};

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
        // BEGIN BASE ResponseCurveModel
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

    }
}
