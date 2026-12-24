// SPDX-License-Identifier: GPL-3.0-only

//! Hat as Buttons: each hat direction (4 or 8, and Center) is a button with its own
//! actions; moving onto a direction presses it, leaving it releases it.

use std::collections::HashMap;

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{
    Event, HatDirection, InputId, InputType, InputValue, ModeType, Value, UUID_VIRTUAL,
};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    action_ids, Action, ActionContext, ActionFactory, Activation, BuildContext, InputState, Reason,
};

use crate::props::read_int;

/// The names of the direction buttons.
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

/// `DirectionalButton`: one direction's virtual button and actions.
struct DirectionalButton {
    direction: HatDirection,
    identifier: u32,
    down: bool,
    actions: Vec<Box<dyn Action>>,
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
        // The up/down machine: only a change runs the actions.
        if self.down != is_pressed {
            self.down = is_pressed;
            let mut button_value = Value::new(InputValue::Button(is_pressed), value.mode_type());
            for action in &mut self.actions {
                action.process(&button, &mut button_value, ctx);
            }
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

    /// A pressed direction waits for the hat to leave it, even when its actions act on
    /// press only (06 S38).
    fn waits_for_end(&self) -> bool {
        self.buttons
            .iter()
            .any(|b| b.down || b.actions.iter().any(|a| a.waits_for_end()))
    }

    fn reset(&mut self) {
        for button in &mut self.buttons {
            for action in &mut button.actions {
                action.reset();
            }
        }
    }

    /// Found at the unplug; its actions run from a hat's direction, never from an axis
    /// value, so none is worked out again.
    fn reads_axes_of(&self, device_guid: &str) -> bool {
        self.buttons
            .iter()
            .flat_map(|b| &b.actions)
            .any(|a| a.reads_axes_of(device_guid))
    }

    /// The answer of the actions of the direction `value` presses, as they get the press (none
    /// when that direction is down already: no change runs nothing).
    fn explain(&self, value: &Value, inputs: &dyn InputState) -> Option<Reason> {
        let press = Value::new(InputValue::Button(true), value.mode_type());
        self.buttons
            .iter()
            .filter(|b| !b.down && value.current == InputValue::Hat(b.direction))
            .flat_map(|b| &b.actions)
            .find_map(|a| a.explain(&press, inputs))
    }
}

/// Every element at or below `element` that has an `action-id` child, by tag; a later
/// one wins.
fn containers<'a>(element: &'a Element, out: &mut HashMap<String, &'a Element>) {
    for child in element.elements() {
        if child.elements().any(|e| e.tag == "action-id") {
            out.insert(child.tag.clone(), child);
        }
        containers(child, out);
    }
}

/// The data read from XML: "button-count" 4 or 8 (else a profile error), each
/// direction's action ids under the element named after it, and the base class's
/// "activation-mode" (unused: the action is ActivateDisabled).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Activation::from_element(element)?;
    let count = read_int(element, "button-count")?;
    let names: &[&str] = match count {
        4 => &FOUR,
        8 => &EIGHT,
        _ => {
            return Err(GremlinError::profile(format!(
                "Hat Buttons action {}: button count {count} must be 4 or 8.",
                element.attribute("id").unwrap_or("?")
            )));
        }
    };
    let mut found = HashMap::new();
    containers(element, &mut found);
    let mut buttons = Vec::new();
    for name in names {
        let actions = match found.get(*name) {
            Some(list) => ctx.build_ids_as(&action_ids(list), InputType::JoystickButton)?,
            None => Vec::new(),
        };
        buttons.push(DirectionalButton {
            direction: HatDirection::from_name(name)?,
            identifier: ctx.next_virtual_id(),
            down: false,
            actions,
        });
    }
    Ok(Some(Box::new(HatButtons { buttons })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("hat-buttons", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "hat-buttons",
        name: "Hat as Buttons",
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

    fn hat_buttons(id: &str, count: u32, lists: &[(&str, &[&str])]) -> String {
        let body: String = lists.iter().map(|(name, l)| ids(name, l)).collect();
        action(
            id,
            "hat-buttons",
            &format!(
                "{}{body}{}",
                prop("int", "button-count", &count.to_string()),
                prop("activation-mode", "activation-mode", "disallowed")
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
        assert!(Wiring::build(&p, &factory(&[register])).is_err());
    }
}
