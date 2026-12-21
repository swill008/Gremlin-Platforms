// SPDX-License-Identifier: GPL-3.0-only

//! The Precision button of the Sensitivity window (PACK-SENS piece D; the old program
//! `_SensButton` and `c_make_button`, `c_button_name`, `c_button_test`): a stick button or
//! a keyboard key, told apart by its ident (JSON text as the old program's `json.dumps` writes it),
//! its shown name, its state now, and the Condition's test it becomes when the axis is
//! written (05 S157, S160, S161).

#[cfg(test)]
use gremlin_core::action_write::{bool_prop, property_node, push_all};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::profile_xml::Element;
#[cfg(test)]
use gremlin_core::profile_xml::Node;
use serde_json::{json, Value};

use super::{SensitivityRust, SensitivityWorld};
use crate::editor_error::EditorError;

/// The precision button: a stick button or a keyboard key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Button {
    /// A button of a stick: its device guid (as `str(uuid.UUID(..))`) and button number.
    Stick { device: String, input_id: i64 },
    /// A keyboard key: scan code and the extended flag.
    Key { scan: i64, extended: bool },
}

impl Button {
    /// `c_make_button`'s spec: `{"kind": "button"/"key", "device_uuid", "input_id", "key":
    /// [scan, extended]}`.
    pub fn from_spec(spec: &Value) -> Result<Button, EditorError> {
        let kind = spec
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| EditorError::NotFound("'kind'".into()))?;
        if kind == "key" {
            let key = spec.get("key").and_then(Value::as_array).ok_or_else(|| {
                EditorError::WrongType("the key spec has no [scan code, extended] pair".into())
            })?;
            let scan = key.first().and_then(Value::as_i64);
            let extended = key.get(1).and_then(Value::as_bool);
            return match (scan, extended) {
                (Some(scan), Some(extended)) => Ok(Button::Key { scan, extended }),
                _ => Err(EditorError::BadValue(
                    "the key spec needs a scan code and an extended flag".into(),
                )),
            };
        }
        let device = spec
            .get("device_uuid")
            .and_then(Value::as_str)
            .map(normalize_uuid)
            .filter(|text| is_uuid(text))
            .ok_or_else(|| EditorError::BadValue("not a valid device id".into()))?;
        let input_id = spec
            .get("input_id")
            .and_then(Value::as_i64)
            .ok_or_else(|| EditorError::WrongType("the input id is not a whole number".into()))?;
        Ok(Button::Stick { device, input_id })
    }

    /// The tested input of a Condition the window wrote (`_SensButton.from_input` of
    /// `recognise`'s `condition_input`); `condition` is the Condition action. None when it
    /// does not test one stick button or one key.
    pub fn from_condition(condition: &Element) -> Option<Button> {
        let test = condition.child("condition")?;
        let input = test.child("input")?;
        match property(test, "condition-type")?.as_str() {
            "joystick" => Some(Button::Stick {
                device: normalize_uuid(&property(input, "device-guid")?),
                input_id: property(input, "input-id")?.trim().parse().ok()?,
            }),
            "keyboard" => Some(Button::Key {
                scan: property(input, "scan-code")?.trim().parse().ok()?,
                extended: matches!(
                    property(input, "is-extended")?
                        .trim()
                        .to_lowercase()
                        .as_str(),
                    "true" | "1"
                ),
            }),
            _ => None,
        }
    }

    /// `_SensButton.ident()`: `["button", "<guid>", <id>, null]` or
    /// `["key", null, null, [<scan>, <extended>]]`, as `json.dumps` writes them (", "
    /// between items).
    pub fn ident(&self) -> String {
        match self {
            Button::Stick { device, input_id } => {
                format!("[\"button\", {}, {input_id}, null]", json!(device))
            }
            Button::Key { scan, extended } => {
                format!("[\"key\", null, null, [{scan}, {extended}]]")
            }
        }
    }

    /// `_SensButton.name()`: the name the condition would show.
    pub fn name(&self, world: &dyn SensitivityWorld) -> String {
        match self {
            Button::Stick { device, input_id } => {
                let input = world
                    .input_name(device, InputType::JoystickButton, *input_id)
                    .unwrap_or_else(|| format!("Button {input_id}"));
                let shown = world.shown_name(device).filter(|name| !name.is_empty());
                format!("{} - {input}", shown.as_deref().unwrap_or(device))
            }
            Button::Key { scan, extended } => {
                let name = world.key_name(*scan, *extended);
                if name.is_empty() {
                    "Key".to_owned()
                } else {
                    name
                }
            }
        }
    }

    /// `_SensButton.test(works)`: the button's state now (Pressed, or Toggled on for
    /// "switched").
    pub fn test(&self, world: &dyn SensitivityWorld, works: &str) -> bool {
        let switched = works == "switched";
        match self {
            Button::Stick { device, input_id } => world.button_state(device, *input_id, switched),
            Button::Key { scan, extended } => world.key_state(*scan, *extended, switched),
        }
    }

    /// `_SensButton.condition(mode)` as written into a Condition action: the `<condition>`
    /// element testing this button for Pressed, with `works` ("switched" or anything else
    /// for pressed) as its test. Piece C puts it into the Condition it writes.
    #[cfg(test)]
    pub fn condition_element(&self, works: &str) -> Element {
        let (kind, input) = match self {
            Button::Stick { device, input_id } => (
                "joystick",
                vec![
                    property_node("uuid", "device-guid", device),
                    property_node("input_type", "input-type", InputType::JoystickButton.name()),
                    property_node("int", "input-id", &input_id.to_string()),
                ],
            ),
            Button::Key { scan, extended } => (
                "keyboard",
                vec![
                    property_node("int", "scan-code", &scan.to_string()),
                    bool_prop("is-extended", *extended),
                ],
            ),
        };
        let mut comparator = Element::new("comparator");
        push_all(
            &mut comparator,
            [
                property_node("string", "comparator-type", "pressed"),
                bool_prop("is-pressed", true),
                property_node(
                    "string",
                    "test",
                    if works == "switched" {
                        "switched"
                    } else {
                        "pressed"
                    },
                ),
            ],
        );
        let mut input_node = Element::new("input");
        push_all(&mut input_node, input);
        let mut condition = Element::new("condition");
        condition.children.push(Node::Element(property_node(
            "string",
            "condition-type",
            kind,
        )));
        condition.children.push(Node::Element(comparator));
        condition.children.push(Node::Element(input_node));
        condition
    }
}

/// `util.read_property`'s text of a property of a node.
fn property(node: &Element, name: &str) -> Option<String> {
    node.elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
}

/// `normalize_uuid` leaves text that is not a UUID as it was.
fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        })
}

impl SensitivityRust {
    /// `c_make_button`: the button of a spec, remembered by its ident.
    pub(super) fn make_button(&self, handle: u64, spec: &Value) -> Result<Value, EditorError> {
        let button = Button::from_spec(spec)?;
        let ident = button.ident();
        let name = button.name(&*self.world);
        self.record(handle, |rec| rec.buttons.insert(ident.clone(), button));
        Ok(json!({"ident": ident, "name": name}))
    }

    /// `c_button_name`: the shown name, "" for an ident not made.
    pub(super) fn button_name(&self, handle: u64, ident: &str) -> String {
        self.button(handle, ident)
            .map_or_else(String::new, |button| button.name(&*self.world))
    }

    /// `c_button_test`: the button's state now; false for an unknown ident.
    pub(super) fn button_test(&self, handle: u64, ident: &str, works: &str) -> bool {
        self.button(handle, ident)
            .is_some_and(|button| button.test(&*self.world, works))
    }
}
