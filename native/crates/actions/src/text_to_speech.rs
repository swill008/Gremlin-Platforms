// SPDX-License-Identifier: GPL-3.0-only

//! Text to Speech: hands words to the app's speech service, which passes them to the main
//! thread. The voice is the service's option.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::output::{SpeechQueueMode, SpeechRequest};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::props::{read_float, read_string};

/// `string.Template(text).safe_substitute({"current_mode": mode})`: `$$` is a dollar sign,
/// `$current_mode` and `${current_mode}` the mode; every other `$` stays as written.
fn substitute_mode(text: &str, mode: &str) -> String {
    fn is_start(c: char) -> bool {
        c == '_' || c.is_ascii_alphabetic()
    }
    fn is_part(c: char) -> bool {
        c == '_' || c.is_ascii_alphanumeric()
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '$' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        match chars.get(i + 1).copied() {
            Some('$') => {
                out.push('$');
                i += 2;
            }
            Some(c) if is_start(c) => {
                let end = (i + 1..chars.len())
                    .find(|&j| !is_part(chars[j]))
                    .unwrap_or(chars.len());
                let name: String = chars[i + 1..end].iter().collect();
                if name == "current_mode" {
                    out.push_str(mode);
                } else {
                    out.extend(&chars[i..end]);
                }
                i = end;
            }
            Some('{') => {
                let name_end = (i + 2..chars.len())
                    .find(|&j| !is_part(chars[j]))
                    .unwrap_or(chars.len());
                let named =
                    name_end > i + 2 && is_start(chars[i + 2]) && chars.get(name_end) == Some(&'}');
                let name: String = chars[i + 2..name_end].iter().collect();
                if named && name == "current_mode" {
                    out.push_str(mode);
                    i = name_end + 1;
                } else {
                    // Unknown name or not a name: kept; safe_substitute never fails.
                    out.push('$');
                    i += 1;
                }
            }
            _ => {
                out.push('$');
                i += 1;
            }
        }
    }
    out
}

/// The action's functor.
struct TextToSpeech {
    text: String,
    /// None: the profile's `queue-mode` is not a queue mode (it fails at the press).
    queue_mode: Option<SpeechQueueMode>,
    rate: f64,
    volume: f64,
    pitch: f64,
    activation: Activation,
    queue_mode_warned: bool,
}

impl Action for TextToSpeech {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        let Some(mode) = self.queue_mode else {
            if !self.queue_mode_warned {
                self.queue_mode_warned = true;
                log::warn!(target: "user", "Text to Speech: unknown queue mode, nothing said");
            }
            return false;
        };
        // The event's mode is the current mode (the wiring fills it in before dispatch).
        ctx.outputs.speech().speak(
            SpeechRequest {
                text: substitute_mode(&self.text, &event.mode),
                rate: self.rate,
                volume: self.volume,
                pitch: self.pitch,
            },
            mode,
        );
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: "activation-mode" (base
/// activation mode), "text", "queue-mode" (String), "playback-rate", "playback-volume"
/// and "playback-pitch" (Float), all required.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let text = read_string(element, "text")?;
    let queue_mode = read_string(element, "queue-mode")?;
    let rate = read_float(element, "playback-rate")?;
    let volume = read_float(element, "playback-volume")?;
    let pitch = read_float(element, "playback-pitch")?;
    // An error in its feedback leaves it out of the Run (05 Q3).
    if !crate::validity::text_to_speech(element).is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(TextToSpeech {
        text,
        queue_mode: SpeechQueueMode::from_name(&queue_mode),
        rate,
        volume,
        pitch,
        activation,
        queue_mode_warned: false,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("text-to-speech", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "text-to-speech",
        name: "Text to Speech",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Speaks a text aloud.",
        form: "action_plugins/text_to_speech/TextToSpeechAction.qml",
        icon: "\u{f484}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "text",
                label: "Text",
                line: 1,
                editor: ValueEditor::Text,
                shared: None,
            },
            BoxValue {
                key: "rate",
                label: "Rate",
                line: 2,
                editor: ValueEditor::Card,
                shared: None,
            },
            BoxValue {
                key: "volume",
                label: "Volume",
                line: 2,
                editor: ValueEditor::Card,
                shared: None,
            },
            BoxValue {
                key: "pitch",
                label: "Pitch",
                line: 2,
                editor: ValueEditor::Card,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType, InputValue};
    use gremlin_core::output::{HostCall, HostRecorder, Outputs};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn wiring(text: &str, queue_mode: &str, modes: &str) -> (Wiring, HostRecorder) {
        let xml = format!(
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <binding id=\"r\"><behavior>button</behavior><connect id=\"c-r\" to=\"a\"/></binding>\
             </input></inputs><library>\
             <action id=\"a\" type=\"text-to-speech\">{}{}{}{}{}{}</action>\
             </library><modes>{modes}</modes></profile>",
            prop("string", "text", text),
            prop("string", "queue-mode", queue_mode),
            prop("float", "playback-rate", "0.25"),
            prop("float", "playback-volume", "0.5"),
            prop("float", "playback-pitch", "-0.5"),
            prop("string", "activation-mode", "press"),
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        let mut w = Wiring::build(&profile, &factory).unwrap();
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

    fn spoken(text: &str, rate: f64, volume: f64, pitch: f64, mode: SpeechQueueMode) -> HostCall {
        HostCall::Speech(
            SpeechRequest {
                text: text.into(),
                rate,
                volume,
                pitch,
            },
            mode,
        )
    }

    #[test]
    fn a_press_speaks_with_its_rate_volume_pitch_and_queue_mode() {
        let (mut w, host) = wiring("Gear down", "queue-front", "<mode>Default</mode>");
        button(&mut w, true);
        button(&mut w, false); // press only
        assert_eq!(
            host.take(),
            [spoken(
                "Gear down",
                0.25,
                0.5,
                -0.5,
                SpeechQueueMode::QueueFront
            )]
        );
    }

    #[test]
    fn current_mode_is_filled_in() {
        let (mut w, host) = wiring(
            "Mode $current_mode, ${current_mode}, $$current_mode, $other, ${x}, $ 5",
            "interrupt",
            "<mode>Default</mode>",
        );
        button(&mut w, true);
        assert_eq!(
            host.take(),
            [spoken(
                "Mode Default, Default, $current_mode, $other, ${x}, $ 5",
                0.25,
                0.5,
                -0.5,
                SpeechQueueMode::Interrupt
            )]
        );
    }

    #[test]
    fn an_unknown_queue_mode_says_nothing() {
        let (mut w, host) = wiring("hi", "sideways", "<mode>Default</mode>");
        button(&mut w, true);
        assert!(host.take().is_empty());
    }

    #[test]
    fn safe_substitute_keeps_what_python_keeps() {
        assert_eq!(substitute_mode("$current_modes", "M"), "$current_modes");
        assert_eq!(substitute_mode("a$", "M"), "a$");
        assert_eq!(substitute_mode("${current_mode", "M"), "${current_mode");
        assert_eq!(substitute_mode("$current_mode.", "M"), "M.");
        assert_eq!(substitute_mode("${current_mode}x", "M"), "Mx");
        assert_eq!(substitute_mode("${1a}", "M"), "${1a}");
    }
}
