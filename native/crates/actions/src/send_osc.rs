// SPDX-License-Identifier: GPL-3.0-only

//! Send OSC: hands one OSC message to the app's OSC output (D-09-OSC-OUTPUT). Conversion
//! of the values, the target lookup and the socket are the output's job; the action checks the address and builds the request.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputValue, Value};
use gremlin_core::output::{OscArg, OscRequest, OscType, OscValue};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, ActivationMode, BuildContext,
};

use crate::props::{read_float, read_string};

/// `osc_output.REPLY`: the last sender.
const REPLY: &str = "reply";

const NO_SLASH: &str = "An OSC address must start with /.";
const BLANK: &str = "Enter an address.";
const NO_PATTERN: &str =
    "An OSC address you send to can't contain pattern characters (* ? [ ] { }).";

/// One `values` entry.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    from_input: bool,
    text: String,
    kind: OscType,
}

/// The text of a JSON value, as the loaded value prints.
fn py_str(value: &serde_json::Value) -> String {
    use serde_json::Value as J;
    match value {
        J::Null => String::new(),
        J::Bool(true) => "True".to_owned(),
        J::Bool(false) => "False".to_owned(),
        J::String(text) => text.clone(),
        J::Number(number) if number.is_f64() => number
            .as_f64()
            .map_or_else(String::new, |f| format!("{f:?}")),
        other => other.to_string(),
    }
}

/// `send_osc.clean_values`: a JSON list of {source, value, type}; anything else is
/// dropped, an unknown source is "fixed", an unknown type "auto".
fn clean_values(text: &str) -> Vec<Entry> {
    let raw: serde_json::Value = serde_json::from_str(if text.is_empty() { "[]" } else { text })
        .unwrap_or(serde_json::Value::Null);
    let Some(list) = raw.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|entry| {
            let entry = entry.as_object()?;
            let kind = match entry.get("type") {
                None | Some(serde_json::Value::Null) => "auto".to_owned(),
                Some(serde_json::Value::String(s)) if s.is_empty() => "auto".to_owned(),
                Some(serde_json::Value::Bool(false)) => "auto".to_owned(),
                Some(serde_json::Value::Number(n)) if n.as_f64() == Some(0.0) => "auto".to_owned(),
                Some(other) => py_str(other),
            };
            Some(Entry {
                from_input: entry.get("source").and_then(serde_json::Value::as_str)
                    == Some("input"),
                text: entry.get("value").map_or_else(String::new, py_str),
                kind: OscType::from_name(&kind).unwrap_or(OscType::Auto),
            })
        })
        .collect()
}

/// `send_osc.address_error` with `osc_pattern.check(..., allow_pattern=False)`: why
/// the address can't be sent to ("" when it can).
fn address_error(address: &str) -> &'static str {
    let address = address.trim();
    if address.is_empty() {
        BLANK
    } else if !address.starts_with('/') {
        NO_SLASH
    } else if address.contains(' ') {
        "An OSC address can't contain a space."
    } else if address.contains('#') {
        "An OSC address can't contain #."
    } else if address.chars().any(|c| "?*[]{}".contains(c)) {
        NO_PATTERN
    } else {
        ""
    }
}

/// The action's functor.
struct SendOsc {
    target: String,
    address: String,
    values: Vec<Entry>,
    input_min: f64,
    input_max: f64,
    activation: Activation,
}

impl SendOsc {
    /// `SendOscFunctor.input_value`: a button gives 1 or 0; an axis (-1..1) is
    /// scaled to min..max; a hat is not a number (0).
    fn input_value(&self, value: &Value) -> f64 {
        match value.current {
            InputValue::Button(pressed) => f64::from(u8::from(pressed)),
            InputValue::Axis(v) => {
                let position = ((v + 1.0) / 2.0).clamp(0.0, 1.0);
                self.input_min + position * (self.input_max - self.input_min)
            }
            InputValue::Hat(_) => 0.0,
        }
    }
}

impl Action for SendOsc {
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if matches!(value.current, InputValue::Button(_)) {
            if !self.activation.should_execute(value, false) {
                return false;
            }
        } else if self.activation.mode == ActivationMode::Deactivated {
            return false;
        }
        let why = address_error(&self.address);
        if !why.is_empty() {
            // E9: the refusal is not silent; the log has it.
            log::debug!(target: "system", "Send OSC refused: {:?}: {why}", self.address);
            return false;
        }
        let args = self
            .values
            .iter()
            .map(|entry| OscArg {
                value: if entry.from_input {
                    OscValue::Number(self.input_value(value))
                } else {
                    OscValue::Text(entry.text.clone())
                },
                kind: entry.kind,
            })
            .collect();
        // A refused or failed send is traced (and logged) by the OSC output.
        ctx.outputs.osc().send(OscRequest {
            target: self.target.clone(),
            address: self.address.trim().to_owned(),
            args,
            source: "Send OSC".to_owned(),
        });
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// A String property that may be absent (read with a default).
fn string_or(element: &Element, name: &str, default: &str) -> Result<String> {
    if property_text(element, name).is_none() {
        return Ok(default.to_owned());
    }
    read_string(element, name)
}

/// A Float property that may be absent.
fn float_or(element: &Element, name: &str, default: f64) -> Result<f64> {
    if property_text(element, name).is_none() {
        return Ok(default);
    }
    read_float(element, name)
}

/// The data read from XML: "activation-mode" (base activation mode)
/// is required; "target" (default reply), "address", "values" (JSON), "input-min" (0) and
/// "input-max" (1) may be absent. "target-name" only helps the editor.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    // An error in its feedback leaves it out of the Run (05 Q3).
    if !crate::validity::send_osc(element).is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(SendOsc {
        target: string_or(element, "target", REPLY)?,
        address: string_or(element, "address", "")?,
        values: clean_values(&string_or(element, "values", "[]")?),
        input_min: float_or(element, "input-min", 0.0)?,
        input_max: float_or(element, "input-max", 1.0)?,
        activation,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("send-osc", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, SharedItem, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "send-osc",
        name: "Send OSC",
        short_name: "OSC",
        heading: Heading::Other,
        inputs: &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::Keyboard,
        ],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Sends an Open Sound Control message.",
        form: "action_plugins/send_osc/SendOscAction.qml",
        icon: "\u{f1d8}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "target",
                label: "Target",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "target_address",
                label: "Target address",
                line: 1,
                editor: ValueEditor::Text,
                shared: Some(SharedItem::OscTarget),
            },
            BoxValue {
                key: "address",
                label: "Address",
                line: 2,
                editor: ValueEditor::Text,
                shared: None,
            },
            BoxValue {
                key: "values",
                label: "Values",
                line: 3,
                editor: ValueEditor::Card,
                shared: None,
            },
            BoxValue {
                key: "min",
                label: "Min",
                line: 3,
                editor: ValueEditor::Number {
                    step: 0.1,
                    min: -100000.0,
                    max: 100000.0,
                    decimals: 2,
                    scale: 1.0,
                    unit: "",
                },
                shared: None,
            },
            BoxValue {
                key: "max",
                label: "Max",
                line: 3,
                editor: ValueEditor::Number {
                    step: 0.1,
                    min: -100000.0,
                    max: 100000.0,
                    decimals: 2,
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
    use gremlin_core::event::{HatDirection, InputId, InputType};
    use gremlin_core::output::{HostCall, HostRecorder, Outputs};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// Input 1 of `input_type` (button, axis or hat) runs one Send OSC action.
    fn wiring(
        input_type: &str,
        activation: &str,
        props: &[(&str, &str, &str)],
    ) -> (Wiring, HostRecorder) {
        let mut body = prop("string", "activation-mode", activation);
        for (kind, name, value) in props {
            body.push_str(&prop(kind, name, value));
        }
        let xml = format!(
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>{input_type}</input-type><mode>Default</mode><input-id>1</input-id>\
             <binding id=\"r\"><behavior>{input_type}</behavior><connect id=\"c-r\" to=\"a\"/></binding>\
             </input></inputs><library>\
             <action id=\"a\" type=\"send-osc\">{body}</action>\
             </library><modes><mode>Default</mode></modes></profile>"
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

    fn feed(w: &mut Wiring, kind: InputType, value: InputValue) {
        w.process_event(Event::new(kind, InputId::Index(1), STICK, value));
    }

    fn sent(target: &str, address: &str, args: Vec<OscArg>) -> HostCall {
        HostCall::Osc(OscRequest {
            target: target.into(),
            address: address.into(),
            args,
            source: "Send OSC".into(),
        })
    }

    fn arg(value: OscValue, kind: OscType) -> OscArg {
        OscArg { value, kind }
    }

    const FIXED_AND_INPUT: &str = r#"[{"source":"fixed","value":"2","type":"int"},{"source":"input","value":"","type":"auto"}]"#;

    /// The functor sends fixed and input values (button half).
    #[test]
    fn a_button_sends_its_fixed_and_input_values_on_the_press_only() {
        let (mut w, host) = wiring(
            "button",
            "press",
            &[
                ("string", "target", "t1"),
                ("string", "address", "/go"),
                ("string", "values", &FIXED_AND_INPUT.replace('"', "&quot;")),
            ],
        );
        feed(&mut w, InputType::JoystickButton, InputValue::Button(true));
        feed(&mut w, InputType::JoystickButton, InputValue::Button(false));
        assert_eq!(
            host.take(),
            [sent(
                "t1",
                "/go",
                vec![
                    arg(OscValue::Text("2".into()), OscType::Int),
                    arg(OscValue::Number(1.0), OscType::Auto)
                ]
            )]
        );
    }

    /// The axis half: 0.5 with min 0, max 100 sends 75.0.
    #[test]
    fn an_axis_is_scaled_to_min_and_max() {
        let (mut w, host) = wiring(
            "axis",
            "press",
            &[
                ("string", "address", "/vol"),
                (
                    "string",
                    "values",
                    r#"[{&quot;source&quot;:&quot;input&quot;}]"#,
                ),
                ("float", "input-min", "0.0"),
                ("float", "input-max", "100.0"),
            ],
        );
        feed(&mut w, InputType::JoystickAxis, InputValue::Axis(0.5));
        feed(&mut w, InputType::JoystickAxis, InputValue::Axis(-1.0));
        feed(&mut w, InputType::JoystickAxis, InputValue::Axis(1.0));
        let numbers: Vec<f64> = host
            .take()
            .into_iter()
            .map(|call| match call {
                HostCall::Osc(request) => match &request.args[..] {
                    [OscArg {
                        value: OscValue::Number(n),
                        ..
                    }] => *n,
                    other => panic!("not one number: {other:?}"),
                },
                other => panic!("not OSC: {other:?}"),
            })
            .collect();
        assert_eq!(numbers, [75.0, 0.0, 100.0]);
    }

    #[test]
    fn a_deactivated_axis_sends_nothing_and_a_hat_is_zero() {
        let values = r#"[{&quot;source&quot;:&quot;input&quot;}]"#;
        let (mut w, host) = wiring(
            "axis",
            "deactivated",
            &[("string", "address", "/a"), ("string", "values", values)],
        );
        feed(&mut w, InputType::JoystickAxis, InputValue::Axis(0.5));
        assert!(host.take().is_empty());
        let (mut w, host) = wiring(
            "hat",
            "press",
            &[("string", "address", "/h"), ("string", "values", values)],
        );
        feed(
            &mut w,
            InputType::JoystickHat,
            InputValue::Hat(HatDirection::North),
        );
        assert_eq!(
            host.take(),
            [sent(
                "reply",
                "/h",
                vec![arg(OscValue::Number(0.0), OscType::Auto)]
            )]
        );
    }

    /// Send osc refuses a pattern address.
    #[test]
    fn a_bad_address_is_refused_before_the_output() {
        for address in ["/fader/*", "fader", "", "/a b", "/a#1", "/x[1]"] {
            let (mut w, host) = wiring("button", "press", &[("string", "address", address)]);
            feed(&mut w, InputType::JoystickButton, InputValue::Button(true));
            assert!(host.take().is_empty(), "{address:?}");
        }
        assert_eq!(address_error("/fader/*"), NO_PATTERN);
        assert_eq!(address_error("/fader/1"), "");
        assert_eq!(address_error("  "), BLANK);
        assert_eq!(address_error("a"), NO_SLASH);
    }

    #[test]
    fn missing_properties_take_their_defaults() {
        let (mut w, host) = wiring("button", "both", &[("string", "address", " /x ")]);
        feed(&mut w, InputType::JoystickButton, InputValue::Button(true));
        feed(&mut w, InputType::JoystickButton, InputValue::Button(false));
        // Target reply, no values; the address is trimmed as `osc_output.send` does.
        assert_eq!(
            host.take(),
            [sent("reply", "/x", vec![]), sent("reply", "/x", vec![])]
        );
    }

    #[test]
    fn clean_values_matches_python() {
        assert_eq!(clean_values("not json"), []);
        assert_eq!(clean_values(r#"{"a":1}"#), []);
        assert_eq!(
            clean_values(
                r#"[1, {"source":"input","type":"float"}, {"value":7,"type":"bogus"}, {"value":null,"type":0}]"#
            ),
            [
                Entry {
                    from_input: true,
                    text: String::new(),
                    kind: OscType::Float
                },
                Entry {
                    from_input: false,
                    text: "7".into(),
                    kind: OscType::Auto
                },
                Entry {
                    from_input: false,
                    text: String::new(),
                    kind: OscType::Auto
                },
            ]
        );
    }
}
