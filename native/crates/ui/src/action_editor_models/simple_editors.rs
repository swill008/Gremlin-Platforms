// SPDX-License-Identifier: GPL-3.0-only

// The table-driven editors that only hold settings (Axis Delta, Smart Toggle, Load Profile,
// Description, Pause/Resume, Split Axis, Double Tap, Tempo, Wait): each one's bridge and its Rust
// impl (kept by hand; the rules are in `action_editors/simple.rs`).

use super::*;

#[path = "../action_editor_simple_editors_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

#[derive(Default)]
pub struct AxisDeltaModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for AxisDeltaModelRust {}

action_base!(AxisDeltaModel);

impl qobject::AxisDeltaModel {
    fn change_threshold_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "axis_delta", "changeThreshold"))
    }
    fn change_threshold_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "axis_delta", "changeThreshold", Val::F(value));
    }
}
// END IMPL AxisDeltaModel
// BEGIN IMPL SmartToggleModel
/// Rust state behind `SmartToggleModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct SmartToggleModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for SmartToggleModelRust {}

action_base!(SmartToggleModel);

impl qobject::SmartToggleModel {
    fn delay_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "smart_toggle", "delay"))
    }
    fn delay_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "smart_toggle", "delay", Val::F(value));
    }
}
// END IMPL SmartToggleModel
// BEGIN IMPL LoadProfileModel
/// Rust state behind `LoadProfileModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct LoadProfileModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for LoadProfileModelRust {}

action_base!(LoadProfileModel);

impl qobject::LoadProfileModel {
    fn profile_filename_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "load_profile", "profile_filename"))
    }
    fn profile_filename_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "load_profile",
            "profile_filename",
            Val::S(value.to_string()),
        );
    }
}
// END IMPL LoadProfileModel
// BEGIN IMPL DescriptionModel
/// Rust state behind `DescriptionModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct DescriptionModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for DescriptionModelRust {}

action_base!(DescriptionModel);

impl qobject::DescriptionModel {
    fn description_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "description", "description"))
    }
    fn description_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "description",
            "description",
            Val::S(value.to_string()),
        );
    }
}
// END IMPL DescriptionModel
// BEGIN IMPL PauseResumeModel
/// Rust state behind `PauseResumeModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct PauseResumeModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for PauseResumeModelRust {}

action_base!(PauseResumeModel);

impl qobject::PauseResumeModel {
    fn operation_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "pause_resume", "operation"))
    }
    fn operation_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "pause_resume", "operation", Val::S(value.to_string()));
    }
}
// END IMPL PauseResumeModel
// BEGIN IMPL SplitAxisModel
/// Rust state behind `SplitAxisModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct SplitAxisModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for SplitAxisModelRust {}

action_base!(SplitAxisModel);

impl qobject::SplitAxisModel {
    fn split_value_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "split_axis", "splitValue"))
    }
    fn split_value_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "split_axis", "splitValue", Val::F(value));
    }
}
// END IMPL SplitAxisModel
// BEGIN IMPL DoubleTapModel
/// Rust state behind `DoubleTapModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct DoubleTapModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for DoubleTapModelRust {}

action_base!(DoubleTapModel);

impl qobject::DoubleTapModel {
    fn threshold_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "double_tap", "threshold"))
    }
    fn threshold_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "double_tap", "threshold", Val::F(value));
    }
    fn activate_on_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "double_tap", "activateOn"))
    }
    fn activate_on_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "double_tap", "activateOn", Val::S(value.to_string()));
    }
}
// END IMPL DoubleTapModel
// BEGIN IMPL TempoModel
/// Rust state behind `TempoModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct TempoModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for TempoModelRust {}

action_base!(TempoModel);

impl qobject::TempoModel {
    fn threshold_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "tempo", "threshold"))
    }
    fn threshold_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "tempo", "threshold", Val::F(value));
    }
    fn activate_on_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "tempo", "activateOn"))
    }
    fn activate_on_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "tempo", "activateOn", Val::S(value.to_string()));
    }
}
// END IMPL TempoModel
// BEGIN IMPL WaitModel
/// Rust state behind `WaitModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct WaitModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for WaitModelRust {}

action_base!(WaitModel);

impl qobject::WaitModel {
    fn wait_ms_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "wait", "waitMs"))
    }
    fn wait_ms_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "wait", "waitMs", Val::I(i64::from(value)));
    }
    fn repeat_mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "wait", "repeatMode"))
    }
    fn repeat_mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "wait", "repeatMode", Val::S(value.to_string()));
    }
    fn repeat_count_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "wait", "repeatCount"))
    }
    fn repeat_count_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "wait", "repeatCount", Val::I(i64::from(value)));
    }
}
// END IMPL WaitModel

#[cfg(test)]
mod tests {
    /// 05 S191 / the Wait box's form: the model has the three settings the form binds
    /// (`ModelSpec` `wait` in `action_editors/simple.rs`, written by FORMS-A).
    #[test]
    fn the_wait_model_properties_exist() {
        let bridge = include_str!("../action_editor_simple_editors_bridge.rs");
        let at = bridge.find("type WaitModel").expect("the WaitModel type");
        let from = bridge[..at]
            .rfind("// BEGIN EDITOR WaitModel")
            .expect("its marker");
        let end = bridge
            .find("// END EDITOR WaitModel")
            .expect("its end marker");
        let wait = &bridge[from..end];
        for name in ["waitMs", "repeatMode", "repeatCount"] {
            assert!(
                wait.contains(&format!("cxx_name = \"{name}\"")),
                "WaitModel has no {name}"
            );
        }
        assert!(wait.contains("NOTIFY = changed"));
    }
}
