// SPDX-License-Identifier: GPL-3.0-only

//! Play Sound: plays a sound file through the app's audio player. How a sound treats one
//! already playing (Sequential, Interrupt, Overlap) is the player's option, not the
//! action's.

use std::fs::File;
use std::path::Path;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::file_refs::shown;
use gremlin_core::output::SoundRequest;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::log_once::log_once;

use crate::props::{read_int, read_string};

/// The action's functor.
struct PlaySound {
    filename: String,
    volume: i32,
    activation: Activation,
}

/// `util.file_exists_and_is_accessible`.
fn file_exists_and_is_accessible(file: &Path) -> bool {
    !file.as_os_str().is_empty() && file.is_file() && File::open(file).is_ok()
}

impl Action for PlaySound {
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        // A kept sound is in its device's folder: the host finds it by the device's id.
        let file = ctx
            .outputs
            .sound()
            .resolve(&self.filename)
            .filter(|file| file_exists_and_is_accessible(file));
        let shown = shown(&self.filename);
        let Some(file) = file else {
            let message = format!("Play Sound: '{shown}' not found, nothing played");
            log_once(
                ctx,
                "user",
                "play-sound-missing",
                &shown,
                log::Level::Warn,
                &message,
            );
            return false;
        };
        let request = SoundRequest {
            file: file.to_string_lossy().into_owned(),
            volume: self.volume,
        };
        if let Err(error) = ctx.outputs.sound().play(request) {
            let message = format!("Play Sound: could not play '{shown}': {error}");
            log_once(
                ctx,
                "user",
                "play-sound-unreadable",
                &shown,
                log::Level::Warn,
                &message,
            );
            return false;
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: "activation-mode" (base
/// activation mode), "filename" and "volume" (Int), all required. A missing file does
/// not stop the profile from loading.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let filename = read_string(element, "filename")?;
    let volume = read_int(element, "volume")?;
    // An error in its feedback leaves it out of the Run (05 Q3).
    if !crate::validity::play_sound(element).is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(PlaySound {
        filename,
        volume: i32::try_from(volume).unwrap_or(if volume < 0 { i32::MIN } else { i32::MAX }),
        activation,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("play-sound", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "play-sound",
        name: "Play Sound",
        short_name: "Sound",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Plays a sound file.",
        form: "action_plugins/play_sound/PlaySoundAction.qml",
        icon: "\u{f49e}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "file",
                label: "Audio filename",
                line: 1,
                editor: ValueEditor::Card,
                shared: None,
            },
            BoxValue {
                key: "volume",
                label: "Volume",
                line: 1,
                editor: ValueEditor::Number {
                    step: 1.0,
                    min: 0.0,
                    max: 100.0,
                    decimals: 0,
                    scale: 1.0,
                    unit: "",
                },
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType, InputValue};
    use gremlin_core::output::{HostCall, HostRecorder, Outputs, PlaybackMode, SoundPlayer};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(kind: &str, name: &str, value: &str) -> String {
        let value = value.replace('<', "&lt;");
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn profile(body: &str) -> Result<Wiring> {
        let xml = format!(
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <binding id=\"r\"><behavior>button</behavior><connect id=\"c-r\" to=\"a\"/></binding></input></inputs>\
             <library><action id=\"a\" type=\"play-sound\">{body}</action></library>\
             <modes><mode>Default</mode></modes></profile>"
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        crate::testkit::strict(Wiring::build(&profile, &factory))
    }

    fn wiring(filename: &str, activation: &str) -> (Wiring, HostRecorder) {
        let body = format!(
            "{}{}{}",
            prop("string", "filename", filename),
            prop("int", "volume", "35"),
            prop("string", "activation-mode", activation),
        );
        let mut w = profile(&body).unwrap();
        let (outputs, _rec, host) = Outputs::recording_with_host();
        w.set_outputs(outputs);
        w.start("Default");
        (w, host)
    }

    fn button(w: &mut Wiring, pressed: bool) {
        w.process_event(Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            STICK,
            InputValue::Button(pressed),
        ));
    }

    /// A real file the action finds; removed when dropped.
    struct TempSound(std::path::PathBuf);

    impl TempSound {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("gremlin-test-{}-{name}", std::process::id()));
            std::fs::write(&path, b"RIFF").unwrap();
            Self(path)
        }

        fn path(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for TempSound {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// A press queues the file with its volume on the audio player.
    #[test]
    fn a_press_plays_the_file_at_its_volume() {
        let sound = TempSound::new("beep.wav");
        let (mut w, host) = wiring(&sound.path(), "press");
        button(&mut w, true);
        button(&mut w, false); // press only
        assert_eq!(
            host.take(),
            [HostCall::Sound(
                SoundRequest {
                    file: sound.path(),
                    volume: 35
                },
                PlaybackMode::Sequential
            )]
        );
    }

    /// The playback mode is the player's option: the action plays under whatever it holds.
    #[test]
    fn the_playback_mode_is_the_players() {
        let sound = TempSound::new("mode.wav");
        let (mut w, host) = wiring(&sound.path(), "press");
        let mut player = host.clone();
        player.set_playback_mode(PlaybackMode::Overlap);
        button(&mut w, true);
        assert!(matches!(
            host.take().as_slice(),
            [HostCall::Sound(_, PlaybackMode::Overlap)]
        ));
    }

    /// 03 S152: a kept sound is named by its device's id and played from that device's folder.
    #[test]
    fn a_kept_sound_plays_from_its_device_folder() {
        let id = "03357ca0-a6e3-11f1-8001-444553540000";
        let folder = std::env::temp_dir().join(format!("gremlin-kept-{}", std::process::id()));
        let sounds = folder.join("sounds");
        std::fs::create_dir_all(&sounds).unwrap();
        std::fs::write(sounds.join("beep.wav"), b"RIFF").unwrap();
        let path = gremlin_core::file_refs::Kept {
            device: id.into(),
            file: "beep.wav".into(),
        }
        .path();
        let body = format!(
            "{}{}{}",
            prop("string", "filename", &path),
            prop("int", "volume", "35"),
            prop("string", "activation-mode", "press"),
        );
        let mut w = profile(&body).unwrap();
        let (outputs, _rec, host) = Outputs::recording_with_host();
        w.set_outputs(outputs);
        w.start("Default");
        // No folder of that device on this PC: nothing plays.
        button(&mut w, true);
        button(&mut w, false);
        assert!(host.take().is_empty());
        host.set_device_folder(id, &folder);
        button(&mut w, true);
        let want = sounds.join("beep.wav").to_string_lossy().into_owned();
        assert_eq!(
            host.take(),
            [HostCall::Sound(
                SoundRequest {
                    file: want,
                    volume: 35
                },
                PlaybackMode::Sequential
            )]
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Pressing with a missing file plays nothing.
    #[test]
    fn a_missing_file_plays_nothing() {
        let missing = std::env::temp_dir().join("gremlin-test-moved.wav");
        let (mut w, host) = wiring(&missing.to_string_lossy(), "press");
        button(&mut w, true);
        button(&mut w, true);
        assert!(host.take().is_empty());
    }

    #[test]
    fn no_file_chosen_plays_nothing() {
        let (mut w, host) = wiring("", "press");
        button(&mut w, true);
        assert!(host.take().is_empty());
    }

    /// Pressing with an unreadable file does not raise: the player says it
    /// cannot decode the file; the press still asked once and nothing panics.
    #[test]
    fn an_unreadable_file_does_not_stop_the_run() {
        let sound = TempSound::new("damaged.wav");
        let (mut w, host) = wiring(&sound.path(), "press");
        host.fail_sounds(Some("cannot decode"));
        button(&mut w, true);
        assert_eq!(host.take().len(), 1);
        host.fail_sounds(None);
        button(&mut w, true);
        assert_eq!(host.take().len(), 1);
    }

    #[test]
    fn release_mode_plays_on_the_release() {
        let sound = TempSound::new("release.wav");
        let (mut w, host) = wiring(&sound.path(), "release");
        button(&mut w, true);
        assert!(host.take().is_empty());
        button(&mut w, false);
        assert_eq!(host.take().len(), 1);
    }

    #[test]
    fn the_volume_and_filename_are_required() {
        for missing in ["filename", "volume"] {
            let mut body = String::new();
            for (kind, name, value) in [
                ("string", "filename", "x.wav"),
                ("int", "volume", "10"),
                ("string", "activation-mode", "press"),
            ] {
                if name != missing {
                    body.push_str(&prop(kind, name, value));
                }
            }
            assert!(profile(&body).is_err(), "{missing}");
        }
    }
}
