// SPDX-License-Identifier: GPL-3.0-only

//! Map to Keyboard: holds its keys while the input is held (05 S85). Python
//! `action_plugins/map_to_keyboard/__init__.py`.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::keys::KeyTables;
use gremlin_core::output::Key;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{Action, ActionContext, ActionFactory, Activation, BuildContext};

use crate::props::{read_bool, read_int, truthy};

/// `MapToKeyboardFunctor`: keys go down in the stored order (modifiers first as recorded)
/// and up in reverse (:50-56); `Outputs` holds them for Stop, as `keyboard.send_key_down`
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

/// The virtual key of a built-in key (`gremlin_core::keys`: the table `key_from_code` checks
/// first, where a later entry with the same scan code and flag wins). Any other key needs
/// this PC's layout, which the build has no access to: it stays 0 and the key sender asks
/// the layout (`WinKeySender`), so the key is the one `key_from_code` gives in Python.
fn built_in_virtual_code(tables: &KeyTables, scan_code: u32, extended: bool) -> u32 {
    tables
        .static_keys()
        .filter(|(_, key)| key.scan_code() == scan_code && key.is_extended() == extended)
        .last()
        .map_or(0, |(_, key)| key.virtual_code())
}

/// `MapToKeyboardData._from_xml` (:90-97): every `<input>` child with "scan-code" and
/// "is-extended". Python's `keyboard.key_from_code` also looks the key up on this PC's layout
/// and fails for an unknown one; core has no layout, so only the built-in keys get their
/// virtual code here (`virtual_code` is 0 for the rest) and the key sender fills in the
/// others, skipping a scan code Windows has no key for.
fn build(element: &Element, _ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let tables = KeyTables::new();
    let mut keys = Vec::new();
    for node in element.elements().filter(|e| e.tag == "input") {
        let scan_code = u32::try_from(read_int(node, "scan-code")?).unwrap_or(0);
        let extended = read_bool(node, "is-extended")?;
        keys.push(Key {
            scan_code,
            extended,
            virtual_code: built_in_virtual_code(&tables, scan_code, extended),
        });
    }
    Ok(Some(Box::new(MapToKeyboard { keys, activation })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("map-to-keyboard", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::testkit::{button, prop, recorded, root, STICK};
    use gremlin_core::output::Write;
    use gremlin_core::profile_xml::{read, Profile};
    use gremlin_core::wiring::Request;

    /// Right Shift (54, extended) is a built-in key with virtual code 0xA1; the others in
    /// these tests are not, so their code is left to the sender.
    fn key(scan: u32, extended: bool, down: bool) -> Write {
        Write::Key(
            Key {
                scan_code: scan,
                extended,
                virtual_code: if (scan, extended) == (54, true) {
                    0xA1
                } else {
                    0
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
    /// again on the release (two actions, test_map_to_keyboard.py's profile).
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

    /// Mirrors test_map_to_keyboard.py `test_single_key`.
    #[test]
    fn single_key() {
        let (mut w, rec) = recorded(&profile(), register);
        assert!(rec.writes().is_empty());
        w.process_event(button(1, true));
        w.process_event(button(1, false));
        assert_eq!(rec.take(), [key(37, false, true), key(37, false, false)]);
    }

    /// Mirrors `test_key_combination`: modifiers down first, up last.
    #[test]
    fn key_combination() {
        let (mut w, rec) = recorded(&profile(), register);
        w.process_event(button(2, true));
        assert_eq!(rec.take(), [key(54, true, true), key(50, false, true)]);
        w.process_event(button(2, false));
        assert_eq!(rec.take(), [key(50, false, false), key(54, true, false)]);
    }

    /// Mirrors `test_sequential`: the press action then the release action, so the key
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

    /// Mirrors test_map_to_keyboard_direct.py (keys go out at once and Stop releases
    /// them, last pressed first).
    #[test]
    fn stop_releases_the_held_keys() {
        let (mut w, rec) = recorded(&profile(), register);
        w.process_event(button(2, true));
        rec.take();
        w.stop();
        assert_eq!(rec.take(), [key(50, false, false), key(54, true, false)]);
    }

    /// Mirrors the mode-change case of test_map_to_keyboard_direct.py (06 S38): the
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

    /// A built-in key gets the virtual code `key_from_code` gives it (F1 is 0x70, the Insert
    /// key 0x2D, Numpad 0 0x60 on the same scan code without the flag); another key waits for the sender (0).
    #[test]
    fn built_in_keys_carry_their_virtual_code() {
        let tables = KeyTables::new();
        assert_eq!(built_in_virtual_code(&tables, 0x3B, false), 0x70);
        assert_eq!(built_in_virtual_code(&tables, 0x52, true), 0x2D);
        assert_eq!(built_in_virtual_code(&tables, 0x52, false), 0x60);
        assert_eq!(built_in_virtual_code(&tables, 0x7F, false), 0);
        assert_eq!(built_in_virtual_code(&tables, 37, false), 0);
    }

    /// An `<input>` without its "is-extended" property fails the build (`read_property`).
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
