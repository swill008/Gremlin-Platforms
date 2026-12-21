// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (`include!`), so the bridge sees its private
// items: the table-driven editors' Rust impls (kept by hand).

// BEGIN IMPL AxisDeltaModel
/// Rust state behind `AxisDeltaModel` (table-driven: action_editors/simple.rs).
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
// BEGIN IMPL PlaySoundModel
/// Rust state behind `PlaySoundModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct PlaySoundModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for PlaySoundModelRust {}

action_base!(PlaySoundModel);

impl qobject::PlaySoundModel {
    fn sound_filename_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "play_sound", "soundFilename"))
    }
    fn sound_filename_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "play_sound",
            "soundFilename",
            Val::S(value.to_string()),
        );
    }
    fn sound_shown_get(&self) -> QString {
        QString::from(
            gremlin_core::file_refs::shown(&self.sound_filename_get().to_string()).as_str(),
        )
    }
    fn sound_note_get(&self) -> QString {
        QString::from(
            gremlin_core::device_sounds::kept_note(&self.sound_filename_get().to_string()).as_str(),
        )
    }
    fn keep_sound(mut self: Pin<&mut Self>, url: &QString) -> QString {
        let source = crate::backends::scripts::to_local_path(&url.to_string());
        let outcome = editor_try(self.handle(), |cx| {
            Ok(crate::action_editor_backend::play_sound::keep_sound(
                cx, &source,
            ))
        });
        let why = match outcome {
            Ok(Some(Ok(path))) => {
                self.as_mut()
                    .sound_filename_set(&QString::from(path.as_str()));
                return QString::default();
            }
            Ok(Some(Err(error))) => error,
            Ok(None) => "Nothing was changed.".to_owned(),
            Err(e) => {
                log::error!("keep_sound raised: {e}");
                format!(
                    "The sound couldn't be kept: {}. Nothing was changed.",
                    e.text
                )
            }
        };
        log::warn!(target: "user", "{why}");
        QString::from(why.as_str())
    }
    fn sound_volume_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "play_sound", "soundVolume"))
    }
    fn sound_volume_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "play_sound", "soundVolume", Val::I(i64::from(value)));
    }
}
// END IMPL PlaySoundModel
// BEGIN IMPL RunCommandModel
/// Rust state behind `RunCommandModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct RunCommandModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for RunCommandModelRust {}

action_base!(RunCommandModel);

impl qobject::RunCommandModel {
    fn executable_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "run_command", "executable"))
    }
    fn executable_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "run_command", "executable", Val::S(value.to_string()));
    }
    fn arguments_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "run_command", "arguments"))
    }
    fn arguments_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "run_command", "arguments", Val::S(value.to_string()));
    }
}
// END IMPL RunCommandModel
// BEGIN IMPL TextToSpeechModel
/// Rust state behind `TextToSpeechModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct TextToSpeechModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for TextToSpeechModelRust {}

action_base!(TextToSpeechModel);

impl qobject::TextToSpeechModel {
    fn text_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "text_to_speech", "text"))
    }
    fn text_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "text", Val::S(value.to_string()));
    }
    fn queue_mode_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "text_to_speech", "queueMode"))
    }
    fn queue_mode_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "text_to_speech",
            "queueMode",
            Val::S(value.to_string()),
        );
    }
    fn playback_rate_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackRate"))
    }
    fn playback_rate_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackRate", Val::F(value));
    }
    fn playback_volume_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackVolume"))
    }
    fn playback_volume_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackVolume", Val::F(value));
    }
    fn playback_pitch_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "text_to_speech", "playbackPitch"))
    }
    fn playback_pitch_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "text_to_speech", "playbackPitch", Val::F(value));
    }
}
// END IMPL TextToSpeechModel
// BEGIN IMPL RootModel
/// Rust state behind `RootModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct RootModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for RootModelRust {}

action_base!(RootModel);

impl qobject::RootModel {}
// END IMPL RootModel
// BEGIN IMPL MapToVjoyModel
/// Rust state behind `MapToVjoyModel` (table-driven: action_editors/simple.rs).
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
// BEGIN IMPL ChangeModeModel
/// Rust state behind `ChangeModeModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct ChangeModeModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for ChangeModeModelRust {}

action_base!(ChangeModeModel);

impl qobject::ChangeModeModel {
    fn change_type_get(&self) -> QString {
        let (h, _a) = (self.handle(), self.rust().address);
        val_qstring(simple_get(h, "change_mode", "changeType"))
    }
    fn change_type_set(self: Pin<&mut Self>, value: &QString) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "change_mode", "changeType", Val::S(value.to_string()));
    }
    fn target_modes_get(&self) -> QList<QVariant> {
        let (h, _a) = (self.handle(), self.rust().address);
        val_list(simple_get(h, "change_mode", "targetModes"))
    }
    fn target_modes_set(self: Pin<&mut Self>, value: &QList<QVariant>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(
            h,
            a,
            "change_mode",
            "targetModes",
            val_from_variant(&QVariant::from(value)),
        );
    }
    fn add_target_mode(self: Pin<&mut Self>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "change_mode", "addTargetMode", &[]);
    }
    fn delete_target_mode(self: Pin<&mut Self>, a0: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(
            h,
            a,
            "change_mode",
            "deleteTargetMode",
            &[Val::I(i64::from(a0))],
        );
    }
    fn set_target_mode(self: Pin<&mut Self>, a0: &QString, a1: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(
            h,
            a,
            "change_mode",
            "setTargetMode",
            &[Val::S(a0.to_string()), Val::I(i64::from(a1))],
        );
    }
}
// END IMPL ChangeModeModel
// BEGIN IMPL HatButtonsModel
/// Rust state behind `HatButtonsModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct HatButtonsModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for HatButtonsModelRust {}

action_base!(HatButtonsModel);

impl qobject::HatButtonsModel {
    fn button_count_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "hat_buttons", "buttonCount"))
    }
    fn button_count_set(self: Pin<&mut Self>, value: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        let count = i64::from(value);
        let changed = editor_call(h, "setButtonCount", |cx| {
            crate::action_editor_backend::hat_set_button_count(cx, count)
        });
        if changed == Some(true) {
            setter_changed(h, a, "setButtonCount", &["changed"], None);
        }
    }
    fn button_name(self: Pin<&mut Self>, a0: i32) -> QString {
        let (h, a) = (self.handle(), self.rust().address);
        val_qstring(simple_call(
            h,
            a,
            "hat_buttons",
            "buttonName",
            &[Val::I(i64::from(a0))],
        ))
    }
    fn actions_dropped_by(self: Pin<&mut Self>, a0: i32) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        editor_call(h, "actionsDroppedBy", |cx| {
            crate::action_editor_backend::hat_actions_dropped_by(cx, i64::from(a0))
        })
        .map_or(0, |n| i32::try_from(n).unwrap_or(0))
    }
}
// END IMPL HatButtonsModel
// BEGIN IMPL ChainModel
/// Rust state behind `ChainModel` (table-driven: action_editors/simple.rs).
#[derive(Default)]
pub struct ChainModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for ChainModelRust {}

action_base!(ChainModel);

impl qobject::ChainModel {
    fn chain_count_get(&self) -> i32 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_i32(simple_get(h, "chain", "chainCount"))
    }
    fn timeout_get(&self) -> f64 {
        let (h, _a) = (self.handle(), self.rust().address);
        val_f64(simple_get(h, "chain", "timeout"))
    }
    fn timeout_set(self: Pin<&mut Self>, value: f64) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_set(h, a, "chain", "timeout", Val::F(value));
    }
    fn add_sequence(self: Pin<&mut Self>) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "chain", "addSequence", &[]);
    }
    fn remove_sequence(self: Pin<&mut Self>, a0: i32) {
        let (h, a) = (self.handle(), self.rust().address);
        simple_call(h, a, "chain", "removeSequence", &[Val::I(i64::from(a0))]);
    }
}
// END IMPL ChainModel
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
// IMPLS END
