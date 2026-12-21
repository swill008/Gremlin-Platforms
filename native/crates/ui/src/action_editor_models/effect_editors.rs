// SPDX-License-Identifier: GPL-3.0-only

// The table-driven editors of the actions that run something or change what runs (Play
// Sound, Run Command, Text to Speech, Root, Change Mode, Hat Buttons, Chain): each one's
// bridge and its Rust impl (kept by hand; the rules are in `action_editors/simple.rs`).

use super::*;

#[path = "../action_editor_effect_editors_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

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
                    e.detail()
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
