// SPDX-License-Identifier: GPL-3.0-only

//! Map to Keyboard: holds its keys while the input is held (05 S85).

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::output::Key;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::props::{read_bool, read_int, truthy};

/// Keys go down in the stored order (modifiers first as recorded)
/// and up in reverse; `Outputs` holds them for Stop, as `keyboard.send_key_down`
/// notes them in `run_scope`.
struct MapToKeyboard {
    keys: Vec<Key>,
    activation: Activation,
}

impl Action for MapToKeyboard {
    fn process(&mut self, _event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        if truthy(value.current) {
            for key in &self.keys {
                ctx.outputs.key_down(*key);
            }
        } else {
            for key in self.keys.iter().rev() {
                ctx.outputs.key_up(*key);
            }
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: every `<input>` child with "scan-code" and
/// "is-extended", each looked up through `keyboard.key_from_code` (the built-in table first,
/// then this PC's layout).
///
/// # Errors
/// `KeyboardError` ("Invalid scan code specified: (...)") for a key Windows has no virtual
/// key for: it is raised while the profile loads, so the profile does not build.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let mut keys = Vec::new();
    for node in element.elements().filter(|e| e.tag == "input") {
        let scan_code = u32::try_from(read_int(node, "scan-code")?).unwrap_or(0);
        let extended = read_bool(node, "is-extended")?;
        keys.push(ctx.keys().key_from_code(scan_code, extended)?);
    }
    // An error in its feedback leaves it out of the Run (05 Q3).
    if !crate::validity::map_to_keyboard(element).is_empty() {
        return Ok(None);
    }
    Ok(Some(Box::new(MapToKeyboard { keys, activation })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-keyboard", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{ActionDeclaration, Heading, Points};
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "map-to-keyboard",
        name: "Map to Keyboard",
        heading: Heading::MapTo,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Presses keyboard keys.",
        form: "action_plugins/map_to_keyboard/MapToKeyboardAction.qml",
        icon: "\u{f451}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::testkit::{button, prop, recorded, root, STICK};
    use crate::testkit::{FAKE_VK_BASE, UNKNOWN_SCAN};
    use gremlin_core::output::Write;
    use gremlin_core::profile_xml::{read, Profile};
    use gremlin_core::wiring::Request;

    /// Right Shift (54, extended) is a built-in key with virtual code 0xA1; the others come
    /// from the test layout (`FAKE_VK_BASE` + the scan code).
    fn key(scan: u32, extended: bool, down: bool) -> Write {
        Write::Key(
            Key {
                scan_code: scan,
                extended,
                virtual_code: if (scan, extended) == (54, true) {
                    0xA1
                } else {
                    FAKE_VK_BASE + scan
                },
            },
            down,
        )
    }

    fn input_xml(scan: &str, extended: &str) -> String {
        format!(
            "<input>{}{}</input>",
            prop("scan-code", "int", scan),
            prop("is-extended", "bool", extended)
        )
    }

    fn keyboard(id: &str, activation: &str, keys: &[(&str, &str)]) -> String {
        let inputs: String = keys.iter().map(|(s, e)| input_xml(s, e)).collect();
        format!(
            "<action id=\"{id}\" type=\"map-to-keyboard\">{inputs}{}</action>",
            prop("activation-mode", "activation-mode", activation)
        )
    }

    /// Button 1: K. Button 2: Right Shift (extended) + M. Button 3: O on the press and
    /// again on the release (two actions).
    fn profile() -> Profile {
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        for (id, r) in [(1, "r1"), (2, "r2"), (3, "r3")] {
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                 <mode>Default</mode><input-id>{id}</input-id><action-configuration>\
                 <root-action>{r}</root-action><behavior>button</behavior>\
                 </action-configuration></input>"
            ));
        }
        xml.push_str("</inputs><library>");
        for a in [
            keyboard("k1", "both", &[("37", "False")]),
            keyboard("k2", "both", &[("54", "True"), ("50", "False")]),
            keyboard("k3p", "press", &[("24", "False")]),
            keyboard("k3r", "release", &[("24", "False")]),
            root("r1", "k1"),
            root("r2", "k2"),
            "<action id=\"r3\" type=\"root\"><actions><action-id>k3p</action-id>\
             <action-id>k3r</action-id></actions>"
                .to_owned()
                + &prop("activation-mode", "activation-mode", "disallowed")
                + "</action>",
        ] {
            xml.push_str(&a);
        }
        xml.push_str("</library><modes><mode>Default</mode><mode>Other</mode></modes></profile>");
        read(&xml).unwrap()
    }

    /// Single key.
    #[test]
    fn single_key() {
        let (mut w, rec) = recorded(&profile(), register);
        assert!(rec.writes().is_empty());
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(rec.take(), [key(37, false, true), key(37, false, false)]);
    }

    /// Key combination: modifiers down first, up last.
    #[test]
    fn key_combination() {
        let (mut w, rec) = recorded(&profile(), register);
        w.process_event(button(2, true));
        assert_eq!(rec.take(), [key(54, true, true), key(50, false, true)]);
        w.process_event(button(2, false));
        assert_eq!(rec.take(), [key(50, false, false), key(54, true, false)]);
    }

    /// Sequential: the press action then the release action, so the key
    /// is down, up, down, up on each tap.
    #[test]
    fn sequential() {
        let (mut w, rec) = recorded(&profile(), register);
        for _ in 0..2 {
            w.process_event(button(3, true));
            assert_eq!(rec.take(), [key(24, false, true)]);
            w.process_event(button(3, false));
            assert_eq!(rec.take(), [key(24, false, false)]);
        }
    }

    /// Direct sending (keys go out at once and Stop releases
    /// them, last pressed first).
    #[test]
    fn stop_releases_the_held_keys() {
        let (mut w, rec) = recorded(&profile(), register);
        w.process_event(button(2, true));
        rec.take();
        w.stop();
        assert_eq!(rec.take(), [key(50, false, false), key(54, true, false)]);
    }

    /// Direct sending across a mode change (06 S38): the
    /// release in another mode still lets the keys go (activation Both).
    #[test]
    fn a_release_after_a_mode_change_lets_go() {
        let (mut w, rec) = recorded(&profile(), register);
        w.process_event(button(2, true));
        rec.take();
        w.apply(Request::SwitchMode("Other".into()));
        w.process_event(button(2, false));
        assert_eq!(rec.take(), [key(50, false, false), key(54, true, false)]);
    }

    fn keys_of(inputs: &[(u32, bool)]) -> Result<Vec<Key>> {
        let list: Vec<(String, String)> = inputs
            .iter()
            .map(|(s, e)| (s.to_string(), if *e { "True" } else { "False" }.to_owned()))
            .collect();
        let refs: Vec<(&str, &str)> = list.iter().map(|(s, e)| (s.as_str(), e.as_str())).collect();
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>             <action-configuration><root-action>r</root-action><behavior>button</behavior>             </action-configuration></input></inputs><library>{}{}</library>             <modes><mode>Default</mode></modes></profile>",
            keyboard("a", "both", &refs),
            root("r", "a")
        );
        let mut w = gremlin_core::wiring::Wiring::build(
            &read(&xml).unwrap(),
            &crate::props::testkit::factory(register),
        )?;
        let (outputs, rec) = gremlin_core::output::Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        w.process_event(button(1, true));
        Ok(rec
            .take()
            .into_iter()
            .filter_map(|w| match w {
                Write::Key(k, _) => Some(k),
                _ => None,
            })
            .collect())
    }

    /// Every key is looked up at build as `key_from_code` does: a built-in key (F1 is 0x70,
    /// the Insert key 0x2D, Numpad 0 0x60 on the same scan code without the flag) gets its
    /// table code, any other the layout's.
    #[test]
    fn keys_resolve_at_build() {
        let keys = keys_of(&[
            (0x3B, false),
            (0x52, true),
            (0x52, false),
            (37, false),
            (0x30, true),
        ])
        .unwrap();
        let codes: Vec<u32> = keys.iter().map(|k| k.virtual_code).collect();
        assert_eq!(
            codes,
            [
                0x70,
                0x2D,
                0x60,
                FAKE_VK_BASE + 37,
                FAKE_VK_BASE + (0xE0 << 8 | 0x30)
            ]
        );
    }

    /// A key Windows has no virtual key for is refused when the profile builds
    /// (`KeyboardError` "Invalid scan code specified" at load), even beside good keys.
    #[test]
    fn an_unknown_key_fails_the_build() {
        let err = keys_of(&[(37, false), (UNKNOWN_SCAN, false)]).unwrap_err();
        assert!(
            err.to_string()
                .contains("Invalid scan code specified: (127, False)"),
            "{err}"
        );
        assert!(keys_of(&[(UNKNOWN_SCAN, true)]).is_err());
    }

    /// An `<input>` without its "is-extended" property fails the build.
    #[test]
    fn a_key_with_a_missing_property_fails_the_build() {
        let broken = profile_with_input(&prop("scan-code", "int", "5"));
        assert!(gremlin_core::wiring::Wiring::build(
            &broken,
            &crate::props::testkit::factory(register)
        )
        .is_err());
    }

    fn profile_with_input(inner: &str) -> Profile {
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>button</behavior>\
             </action-configuration></input></inputs><library>\
             <action id=\"a\" type=\"map-to-keyboard\"><input>{inner}</input>{}</action>{}\
             </library><modes><mode>Default</mode></modes></profile>",
            prop("activation-mode", "activation-mode", "both"),
            root("r", "a")
        );
        read(&xml).unwrap()
    }
}
