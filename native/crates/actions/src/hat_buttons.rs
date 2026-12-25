// SPDX-License-Identifier: GPL-3.0-only

//! Hat as Buttons: each hat direction (4 or 8, and Center) is a button with its own
//! actions; moving onto a direction presses it, leaving it releases it.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, ModeType, Value, UUID_VIRTUAL,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, Activation, BuildContext, Explain, InputState,
};

use crate::props::read_int;

/// The names of the direction buttons: each is the name of the point it leaves by (16 S48).
const FOUR: [&str; 5] = ["North", "East", "South", "West", "Center"];
const EIGHT: [&str; 9] = [
    "North",
    "North-East",
    "East",
    "South-East",
    "South",
    "South-West",
    "West",
    "North-West",
    "Center",
];

/// `DirectionalButton`: one direction's virtual button; its connections are those of the
/// point named after the direction.
struct DirectionalButton {
    name: &'static str,
    direction: HatDirection,
    identifier: u32,
    down: bool,
}

impl DirectionalButton {
    /// Runs one direction button for one event.
    fn process(&mut self, event: &Event, value: &Value, ctx: &mut ActionContext<'_>) {
        let is_pressed = event.value == InputValue::Hat(self.direction);
        // The press happened in another mode (06 S38, S38c): only a pressed direction
        // lets go; nothing is pressed here.
        if value.mode_type() == ModeType::Foreign && (is_pressed || !self.down) {
            return;
        }
        let mut button = Event::new(
            InputType::VirtualButton,
            InputId::Index(self.identifier),
            UUID_VIRTUAL,
            InputValue::Button(is_pressed),
        );
        button.mode = event.mode.clone();
        // Made from the hat, not by the hardware (02 S44).
        button.synthetic = true;
        // The up/down machine: only a change runs what the point leads to.
        if self.down != is_pressed {
            self.down = is_pressed;
            let button_value = Value::new(InputValue::Button(is_pressed), value.mode_type());
            ctx.emit(self.name, &button, &button_value);
        }
        // `virtual_event.emit(virtual_btn_event)`: after every call, a change or
        // not, the event goes through the event handler like any input, so the Input
        // Monitor sees it and a binding on this virtual button runs.
        ctx.send_logical(button);
    }
}

/// The action's functor.
struct HatButtons {
    buttons: Vec<DirectionalButton>,
}

impl Action for HatButtons {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        for button in &mut self.buttons {
            button.process(event, value, ctx);
        }
        true
    }

    /// A pressed direction waits for the hat to leave it, even when what it leads to acts on
    /// press only (06 S38).
    fn waits_for_end(&self) -> bool {
        self.buttons.iter().any(|b| b.down)
    }

    /// The point `value` presses, as a press would take it (none when that direction is down
    /// already: no change runs nothing).
    fn explain(&self, value: &Value, _: &dyn InputState, _: &str) -> Explain {
        Explain::Points(
            self.buttons
                .iter()
                .filter(|b| !b.down && value.current == InputValue::Hat(b.direction))
                .map(|b| b.name.to_owned())
                .collect(),
        )
    }
}

/// The data read from XML: "button-count" 4 or 8 (else a profile error), and the base
/// class's "activation-mode" (unused: the action is ActivateDisabled).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let count = read_int(element, "button-count")?;
    let names: &'static [&'static str] = match count {
        4 => &FOUR,
        8 => &EIGHT,
        _ => {
            return Err(GremlinError::profile(format!(
                "Hat Buttons action {}: button count {count} must be 4 or 8.",
                element.attribute("id").unwrap_or("?")
            )));
        }
    };
    let mut buttons = Vec::new();
    for &name in names {
        buttons.push(DirectionalButton {
            name,
            direction: HatDirection::from_name(name)?,
            identifier: ctx.next_virtual_id(),
            down: false,
        });
    }
    Ok(Some(Box::new(HatButtons { buttons })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("hat-buttons", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "hat-buttons",
        name: "Hat as Buttons",
        short_name: "Hat Buttons",
        heading: Heading::AxisAndHat,
        inputs: &[InputType::JoystickHat],
        points: Points::FromSettings {
            set: "directions",
            names: point_names,
        },
        point_type: Some(InputType::JoystickButton),
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Turns each direction of a hat into its own button.",
        form: "action_plugins/hat_buttons/HatButtonsAction.qml",
        icon: "\u{f687}",
        modes: None,
        box_values: &[BoxValue {
            key: "button_count",
            label: "Button mode",
            line: 1,
            editor: ValueEditor::List,
            shared: None,
        }],
    }
}

/// Hat as Buttons' points: the compass names and Center of its `button-count`, 8 or else 4.
fn point_names(element: &Element) -> Vec<String> {
    let names: &[&str] = match read_int(element, "button-count") {
        Ok(8) => &EIGHT,
        _ => &FOUR,
    };
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::*;
    use gremlin_core::output::{Recorder, VJoyWrite};
    use gremlin_core::wiring::{LogicalDevice, Request, Wiring};
    use HatDirection::*;

    /// A Hat as Buttons box; each (point, boxes) is the connections leaving that point.
    fn hat_buttons(id: &str, count: u32, points: &[(&str, &[&str])]) -> String {
        let body: String = points
            .iter()
            .map(|(point, to)| connects(id, point, to))
            .collect();
        action(
            id,
            "hat-buttons",
            &format!(
                "{}{}{body}",
                prop("int", "button-count", &count.to_string()),
                prop("activation-mode", "activation-mode", "disallowed"),
            ),
        )
    }

    /// test/behaviour/profiles/hat_to_buttons.xml: North vJoy 1, East vJoy 2, South
    /// vJoy 1, West nothing.
    fn setup() -> (Wiring, Recorder) {
        let p = profile(
            &[(STICK, "hat", "1", "r")],
            &[
                probe("n", 1, "both"),
                probe("e", 2, "both"),
                probe("s", 1, "both"),
                hat_buttons(
                    "hb",
                    4,
                    &[
                        ("North", &["n"]),
                        ("East", &["e"]),
                        ("South", &["s"]),
                        ("West", &[]),
                    ],
                ),
                root("r", &["hb"]),
            ],
        );
        wiring(&p, &factory(&[register]), LogicalDevice::default())
    }

    #[test]
    fn basic() {
        let (mut w, rec) = setup();
        w.process_event(hat(STICK, 1, North));
        w.process_event(hat(STICK, 1, Center));
        w.process_event(hat(STICK, 1, East));
        w.process_event(hat(STICK, 1, Center));
        w.process_event(hat(STICK, 1, West));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Button(1, true),
                VJoyWrite::Button(1, false),
                VJoyWrite::Button(2, true),
                VJoyWrite::Button(2, false)
            ]
        );
    }

    /// The direction button's virtual event is emitted after every call, a change
    /// or not: it goes through the event handler, so a binding on that virtual button runs
    /// (the Input Monitor records the same event). North is the first virtual id (1).
    #[test]
    fn each_direction_button_emits_its_virtual_event() {
        let p = profile(
            &[
                (STICK, "hat", "1", "r"),
                (UUID_VIRTUAL, "virtual-button", "1", "rv"),
            ],
            &[
                probe("n", 1, "both"),
                probe("seen", 7, "both"),
                hat_buttons("hb", 4, &[("North", &["n"])]),
                root("r", &["hb"]),
                root("rv", &["seen"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), LogicalDevice::default());
        w.process_event(hat(STICK, 1, North));
        // North's own actions, then its virtual event reaches the binding on it.
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(1, true), VJoyWrite::Button(7, true)]
        );
        // East: North lets go, and every other button emits too (nothing bound on them).
        w.process_event(hat(STICK, 1, East));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(1, false), VJoyWrite::Button(7, false)]
        );
        // The hat moves on to South: North's button was already up, yet its virtual event
        // (a release) is emitted again.
        w.process_event(hat(STICK, 1, South));
        assert_eq!(writes(&rec), [VJoyWrite::Button(7, false)]);
    }

    #[test]
    fn transition() {
        let (mut w, rec) = setup();
        w.process_event(hat(STICK, 1, North));
        w.process_event(hat(STICK, 1, East));
        w.process_event(hat(STICK, 1, Center));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Button(1, true),
                VJoyWrite::Button(1, false),
                VJoyWrite::Button(2, true),
                VJoyWrite::Button(2, false)
            ]
        );
    }

    #[test]
    fn transition_multiple() {
        // North and South both drive vJoy 1: South's press comes after North's release.
        // The buttons run in North, East, South, West order, so on East, East presses
        // before South lets go (the order is fixed; the test checks only the end state).
        let (mut w, rec) = setup();
        w.process_event(hat(STICK, 1, North));
        w.process_event(hat(STICK, 1, South));
        w.process_event(hat(STICK, 1, East));
        assert_eq!(
            writes(&rec),
            [
                VJoyWrite::Button(1, true),
                VJoyWrite::Button(1, false),
                VJoyWrite::Button(1, true),
                VJoyWrite::Button(2, true),
                VJoyWrite::Button(1, false)
            ]
        );
    }

    #[test]
    fn eight_buttons_press_the_diagonals() {
        let p = profile(
            &[(STICK, "hat", "1", "r")],
            &[
                probe("ne", 3, "both"),
                hat_buttons("hb", 8, &[("North-East", &["ne"])]),
                root("r", &["hb"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), LogicalDevice::default());
        w.process_event(hat(STICK, 1, NorthEast));
        w.process_event(hat(STICK, 1, North));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(3, true), VJoyWrite::Button(3, false)]
        );
    }

    #[test]
    fn a_pressed_direction_is_released_after_a_mode_change() {
        // 06 S38, S38c: the press mode's binding gets the centred hat as Foreign, and
        // only the pressed direction lets go.
        let p = profile(
            &[(STICK, "hat", "1", "r")],
            &[
                probe("n", 1, "both"),
                hat_buttons("hb", 4, &[("North", &["n"])]),
                root("r", &["hb"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), LogicalDevice::default());
        w.process_event(hat(STICK, 1, North));
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(hat(STICK, 1, East));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(1, true), VJoyWrite::Button(1, false)]
        );
    }

    #[test]
    fn a_count_other_than_4_or_8_fails_the_build() {
        let p = profile(
            &[(STICK, "hat", "1", "r")],
            &[hat_buttons("hb", 5, &[]), root("r", &["hb"])],
        );
        assert!(crate::testkit::strict(Wiring::build(&p, &factory(&[register]))).is_err());
    }

    /// 16 S23, S48: a 4-way box has five points (the four directions and Center), an 8-way box
    /// nine; every point is named after its direction.
    #[test]
    fn four_way_has_five_points_and_eight_way_nine() {
        let four = point_names(
            &gremlin_core::profile_xml::parse_element(&hat_buttons("hb", 4, &[])).unwrap(),
        );
        assert_eq!(four, ["North", "East", "South", "West", "Center"]);
        let eight = point_names(
            &gremlin_core::profile_xml::parse_element(&hat_buttons("hb", 8, &[])).unwrap(),
        );
        assert_eq!(eight.len(), 9);
        assert_eq!(eight[1], "North-East");
        assert_eq!(eight[8], "Center");
    }

    /// 16 S18: the Center direction is a point too: a hat at rest presses it and what it leads
    /// to runs; leaving it lets go.
    #[test]
    fn center_is_a_point_of_its_own() {
        let p = profile(
            &[(STICK, "hat", "1", "r")],
            &[
                probe("c", 5, "both"),
                hat_buttons("hb", 4, &[("Center", &["c"])]),
                root("r", &["hb"]),
            ],
        );
        let (mut w, rec) = wiring(&p, &factory(&[register]), LogicalDevice::default());
        w.process_event(hat(STICK, 1, Center));
        w.process_event(hat(STICK, 1, North));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(5, true), VJoyWrite::Button(5, false)]
        );
    }
}
