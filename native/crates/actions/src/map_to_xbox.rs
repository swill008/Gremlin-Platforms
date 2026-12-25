// SPDX-License-Identifier: GPL-3.0-only

//! Map to Xbox: buttons, sticks, triggers (full or upper half), the D-pad, and a hat on a
//! stick, passed to the Xbox output (no claims, 05 S54).

use gremlin_core::error::Result;
use gremlin_core::event::{Event, HatDirection, InputType, InputValue, Value};
use gremlin_core::output::{XboxTarget, XboxValue};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::math::clamp;
use crate::props::{hat_pressed, read_bool, read_int, read_string};

/// What a control needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Stick,
    Trigger,
    Hat,
    Button,
}

fn kind_of(target: XboxTarget) -> Kind {
    match target {
        XboxTarget::LeftStickX
        | XboxTarget::LeftStickY
        | XboxTarget::RightStickX
        | XboxTarget::RightStickY => Kind::Stick,
        XboxTarget::LeftTrigger | XboxTarget::RightTrigger => Kind::Trigger,
        XboxTarget::Dpad => Kind::Hat,
        _ => Kind::Button,
    }
}

const ALL_TARGETS: [XboxTarget; 22] = [
    XboxTarget::LeftStickX,
    XboxTarget::LeftStickY,
    XboxTarget::RightStickX,
    XboxTarget::RightStickY,
    XboxTarget::LeftTrigger,
    XboxTarget::RightTrigger,
    XboxTarget::A,
    XboxTarget::B,
    XboxTarget::X,
    XboxTarget::Y,
    XboxTarget::LeftShoulder,
    XboxTarget::RightShoulder,
    XboxTarget::LeftThumb,
    XboxTarget::RightThumb,
    XboxTarget::Start,
    XboxTarget::Back,
    XboxTarget::Guide,
    XboxTarget::DpadUp,
    XboxTarget::DpadDown,
    XboxTarget::DpadLeft,
    XboxTarget::DpadRight,
    XboxTarget::Dpad,
];

/// `XboxTarget.from_string`: trimmed, lower case, "-" as "_".
fn target_from_string(text: &str) -> Option<XboxTarget> {
    let key = text.trim().to_lowercase().replace('-', "_");
    ALL_TARGETS.iter().copied().find(|t| t.name() == key)
}

/// By the behaviour the action works as: an axis is Left Stick
/// X, a hat is the D-pad, anything else button A.
fn default_target(behavior: InputType) -> XboxTarget {
    match behavior {
        InputType::JoystickAxis => XboxTarget::LeftStickX,
        InputType::JoystickHat => XboxTarget::Dpad,
        _ => XboxTarget::A,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TriggerRange {
    Full,
    Upper,
}

/// A button, key or hat is a full pull or none; an axis in the
/// upper half rests at 0 and pulls fully at +1.
fn trigger_value(current: InputValue, range: TriggerRange) -> f64 {
    match current {
        InputValue::Button(_) | InputValue::Hat(_) => {
            if hat_pressed(current) {
                1.0
            } else {
                -1.0
            }
        }
        InputValue::Axis(v) => {
            if range == TriggerRange::Upper {
                clamp(v, 0.0, 1.0) * 2.0 - 1.0
            } else {
                v
            }
        }
    }
}

/// A hat moves the stick with its x (X targets) or y (Y targets).
fn stick_value(current: InputValue, target: XboxTarget) -> f64 {
    match current {
        InputValue::Hat(direction) => {
            let (x, y) = direction.xy();
            let is_y = matches!(target, XboxTarget::LeftStickY | XboxTarget::RightStickY);
            f64::from(if is_y { y } else { x })
        }
        InputValue::Axis(v) => v,
        InputValue::Button(pressed) => f64::from(u8::from(pressed)),
    }
}

/// The action's functor.
struct MapToXbox {
    pad_id: u32,
    target: XboxTarget,
    inverted: bool,
    trigger_range: TriggerRange,
    activation: Activation,
}

impl Action for MapToXbox {
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        let current = value.current;
        let (target, pad) = (self.target, self.pad_id);
        match kind_of(target) {
            Kind::Button => {
                let pressed = hat_pressed(current) != self.inverted;
                ctx.outputs
                    .write_xbox(pad, target, XboxValue::Button(pressed));
            }
            Kind::Trigger => {
                let raw = trigger_value(current, self.trigger_range);
                ctx.outputs.write_xbox(pad, target, XboxValue::Axis(raw));
            }
            Kind::Stick => {
                ctx.outputs
                    .write_xbox(pad, target, XboxValue::Axis(stick_value(current, target)));
            }
            Kind::Hat => {
                // A pressed button is North, anything
                // else not a hat is Center.
                let direction = match current {
                    InputValue::Hat(d) => d,
                    InputValue::Button(true) => HatDirection::North,
                    _ => HatDirection::Center,
                };
                ctx.outputs
                    .write_xbox(pad, target, XboxValue::Hat(direction));
            }
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// A missing or unreadable property takes its default. The ProfileError
/// of a missing property is logged when made.
fn quiet<T>(read: Result<T>, default: T) -> T {
    read.unwrap_or(default)
}

/// The data read from XML: "xbox-device-id" (1..4), "xbox-target",
/// "button-inverted" and "trigger-range" ("upper" or anything else full).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let pad = quiet(read_int(element, "xbox-device-id"), 1).clamp(1, 4);
    // :192-201: a missing property takes the behaviour's default; a text that is no target
    // (`from_string` raises) takes it too.
    let fallback = default_target(ctx.behavior());
    let target = read_string(element, "xbox-target")
        .ok()
        .and_then(|t| target_from_string(&t))
        .unwrap_or(fallback);
    let inverted = quiet(read_bool(element, "button-inverted"), false);
    let range = if quiet(read_string(element, "trigger-range"), String::new()) == "upper" {
        TriggerRange::Upper
    } else {
        TriggerRange::Full
    };
    Ok(Some(Box::new(MapToXbox {
        pad_id: u32::try_from(pad).unwrap_or(1),
        target,
        inverted,
        trigger_range: range,
        activation,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-xbox", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "map-to-xbox",
        name: "Map to Xbox",
        short_name: "Xbox",
        heading: Heading::MapTo,
        inputs: &[
            InputType::JoystickAxis,
            InputType::JoystickButton,
            InputType::JoystickHat,
            InputType::Keyboard,
        ],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Sends the input to a virtual Xbox 360 controller.",
        form: "action_plugins/map_to_xbox/MapToXboxAction.qml",
        icon: "\u{f11b}",
        modes: None,
        box_values: &[
            BoxValue {
                key: "pad",
                label: "Xbox",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "target",
                label: "Target",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::testkit::{action, axis, button, hat, profile, recorded, root, single};
    use gremlin_core::output::{Recorder, Write};

    fn one(
        kind: &str,
        target: &str,
        extra: &[(&str, &str, &str)],
    ) -> gremlin_core::profile_xml::Profile {
        let mut props = vec![
            ("xbox-device-id", "int", "1"),
            ("xbox-target", "string", target),
        ];
        props.extend_from_slice(extra);
        single(kind, "1", "map-to-xbox", &props)
    }

    fn written(rec: &Recorder) -> Vec<(XboxTarget, XboxValue)> {
        rec.take()
            .into_iter()
            .map(|w| match w {
                Write::Xbox(1, t, v) => (t, v),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    /// A button presses and releases its bit; the other buttons do the same.
    #[test]
    fn button_presses_and_releases() {
        for (name, target) in [
            ("a", XboxTarget::A),
            ("left_shoulder", XboxTarget::LeftShoulder),
            ("start", XboxTarget::Start),
            ("right_thumb", XboxTarget::RightThumb),
        ] {
            let (mut w, rec) = recorded(&one("button", name, &[]), register);
            w.process_event(button(1, true));
            w.process_event(button(1, false));
            assert_eq!(
                written(&rec),
                [
                    (target, XboxValue::Button(true)),
                    (target, XboxValue::Button(false))
                ]
            );
        }
    }

    /// A button can press a dpad direction.
    #[test]
    fn a_button_can_press_a_dpad_direction() {
        let (mut w, rec) = recorded(&one("button", "dpad_up", &[]), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::DpadUp, XboxValue::Button(true)),
                (XboxTarget::DpadUp, XboxValue::Button(false))
            ]
        );
    }

    /// Inverted button is down until pressed.
    #[test]
    fn inverted_button_is_down_until_pressed() {
        let p = one("button", "b", &[("button-inverted", "bool", "True")]);
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::B, XboxValue::Button(false)),
                (XboxTarget::B, XboxValue::Button(true))
            ]
        );
    }

    /// Stick axes: the value goes through as is (-1..1).
    #[test]
    fn stick_axes() {
        for (name, target) in [
            ("left_stick_x", XboxTarget::LeftStickX),
            ("left_stick_y", XboxTarget::LeftStickY),
            ("right_stick_x", XboxTarget::RightStickX),
            ("right_stick_y", XboxTarget::RightStickY),
        ] {
            let (mut w, rec) = recorded(&one("axis", name, &[]), register);
            for v in [1.0, -1.0, 0.0] {
                w.process_event(axis(1, v));
            }
            assert_eq!(
                written(&rec),
                [
                    (target, XboxValue::Axis(1.0)),
                    (target, XboxValue::Axis(-1.0)),
                    (target, XboxValue::Axis(0.0))
                ]
            );
        }
    }

    /// Trigger full range.
    #[test]
    fn trigger_full_range() {
        let (mut w, rec) = recorded(&one("axis", "left_trigger", &[]), register);
        w.process_event(axis(1, 1.0));
        w.process_event(axis(1, -1.0));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::LeftTrigger, XboxValue::Axis(1.0)),
                (XboxTarget::LeftTrigger, XboxValue::Axis(-1.0))
            ]
        );
    }

    /// Trigger upper half range: at rest (0) and below is no pull.
    #[test]
    fn trigger_upper_half_range() {
        let p = one(
            "axis",
            "right_trigger",
            &[("trigger-range", "string", "upper")],
        );
        let (mut w, rec) = recorded(&p, register);
        for v in [1.0, -0.5, 0.0, 0.5] {
            w.process_event(axis(1, v));
        }
        let got: Vec<XboxValue> = written(&rec).into_iter().map(|(_, v)| v).collect();
        assert_eq!(
            got,
            [
                XboxValue::Axis(1.0),
                XboxValue::Axis(-1.0),
                XboxValue::Axis(-1.0),
                XboxValue::Axis(0.0)
            ]
        );
    }

    /// Button pulls a trigger fully (05 S84).
    #[test]
    fn button_pulls_a_trigger_fully() {
        let (mut w, rec) = recorded(&one("button", "left_trigger", &[]), register);
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::LeftTrigger, XboxValue::Axis(1.0)),
                (XboxTarget::LeftTrigger, XboxValue::Axis(-1.0))
            ]
        );
    }

    /// Hat drives the dpad.
    #[test]
    fn hat_drives_the_dpad() {
        let (mut w, rec) = recorded(&one("hat", "dpad", &[]), register);
        let dirs = [
            HatDirection::North,
            HatDirection::NorthEast,
            HatDirection::SouthWest,
            HatDirection::East,
            HatDirection::Center,
        ];
        for d in dirs {
            w.process_event(hat(1, d));
        }
        let got: Vec<XboxValue> = written(&rec).into_iter().map(|(_, v)| v).collect();
        let want: Vec<XboxValue> = dirs.iter().map(|d| XboxValue::Hat(*d)).collect();
        assert_eq!(got, want);
    }

    /// Hat moves a stick in its direction (05 S84): x on an X target; on a
    /// Y target up is +1.
    #[test]
    fn hat_moves_a_stick_in_its_direction() {
        let (mut w, rec) = recorded(&one("hat", "right_stick_x", &[]), register);
        w.process_event(hat(1, HatDirection::East));
        w.process_event(hat(1, HatDirection::West));
        w.process_event(hat(1, HatDirection::Center));
        let got: Vec<XboxValue> = written(&rec).into_iter().map(|(_, v)| v).collect();
        assert_eq!(
            got,
            [
                XboxValue::Axis(1.0),
                XboxValue::Axis(-1.0),
                XboxValue::Axis(0.0)
            ]
        );
        let (mut w, rec) = recorded(&one("hat", "left_stick_y", &[]), register);
        w.process_event(hat(1, HatDirection::North));
        w.process_event(hat(1, HatDirection::South));
        let got: Vec<XboxValue> = written(&rec).into_iter().map(|(_, v)| v).collect();
        assert_eq!(got, [XboxValue::Axis(1.0), XboxValue::Axis(-1.0)]);
    }

    /// A hat on a button target: pressed when off centre.
    #[test]
    fn a_hat_on_a_button_is_pressed_off_centre() {
        let (mut w, rec) = recorded(&one("hat", "x", &[]), register);
        w.process_event(hat(1, HatDirection::East));
        w.process_event(hat(1, HatDirection::Center));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::X, XboxValue::Button(true)),
                (XboxTarget::X, XboxValue::Button(false))
            ]
        );
    }

    /// The pad id is clamped to 1..4; a missing or unknown target is quiet.
    #[test]
    fn pad_and_defaults_are_read_quietly() {
        let p = single(
            "button",
            "1",
            "map-to-xbox",
            &[
                ("xbox-device-id", "int", "9"),
                ("xbox-target", "string", "Nope"),
            ],
        );
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        assert_eq!(
            rec.take(),
            [Write::Xbox(4, XboxTarget::A, XboxValue::Button(true))]
        );
        let (mut w, rec) = recorded(&single("button", "1", "map-to-xbox", &[]), register);
        w.process_event(button(1, true));
        assert_eq!(
            rec.take(),
            [Write::Xbox(1, XboxTarget::A, XboxValue::Button(true))]
        );
    }

    /// An axis with no target is Left Stick X, a hat the D-pad,
    /// a button A; an unknown text takes the same default.
    #[test]
    fn a_missing_target_takes_the_behaviours_default() {
        for (kind, text, want) in [
            ("axis", None, XboxTarget::LeftStickX),
            ("hat", None, XboxTarget::Dpad),
            ("button", None, XboxTarget::A),
            ("axis", Some("Nope"), XboxTarget::LeftStickX),
            ("hat", Some("Nope"), XboxTarget::Dpad),
        ] {
            let props: Vec<(&str, &str, &str)> = text
                .map(|t| vec![("xbox-target", "string", t)])
                .unwrap_or_default();
            let (mut w, rec) = recorded(&single(kind, "1", "map-to-xbox", &props), register);
            match kind {
                "axis" => w.process_event(axis(1, 0.5)),
                "hat" => w.process_event(hat(1, HatDirection::North)),
                _ => w.process_event(button(1, true)),
            }
            let got = rec.take();
            assert!(
                matches!(got.as_slice(), [Write::Xbox(1, t, _)] if *t == want),
                "{kind} {text:?}: {got:?}"
            );
        }
    }

    /// Two inputs, one stick each, do not disturb each other.
    #[test]
    fn two_bindings_write_their_own_controls() {
        let p = profile(
            &[("axis", "1", "r1"), ("button", "1", "r2")],
            &[
                root("r1", "a1"),
                root("r2", "a2"),
                action(
                    "a1",
                    "map-to-xbox",
                    &[("xbox-target", "string", "left_stick_x")],
                ),
                action("a2", "map-to-xbox", &[("xbox-target", "string", "a")]),
            ],
        );
        let (mut w, rec) = recorded(&p, register);
        w.process_event(button(1, true));
        w.process_event(axis(1, 0.5));
        assert_eq!(
            written(&rec),
            [
                (XboxTarget::A, XboxValue::Button(true)),
                (XboxTarget::LeftStickX, XboxValue::Axis(0.5))
            ]
        );
    }
}
