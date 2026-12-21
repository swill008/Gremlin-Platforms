// SPDX-License-Identifier: GPL-3.0-only

// The table-driven editors of the mapping actions (Map to vJoy, Axis Sensitivity, Map to
// Mouse, Map to Logical Device, Map to Xbox): each one's bridge and its Rust impl (kept by
// hand; the rules are in `action_editors/simple.rs`).

use super::*;

#[path = "../action_editor_map_editors_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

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
