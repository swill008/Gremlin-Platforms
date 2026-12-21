// SPDX-License-Identifier: GPL-3.0-only

//! The names a row shows for an input and a device, from the usage facts or the held profile.

use super::*;

/// The program's names for controls and devices, as `search_query.display` reads them
/// (no holding profile: a device is named as the open profile stores it).
pub struct FactsLabels<'a>(pub &'a dyn UsageFacts);

/// [`FactsLabels`] for one profile's rows: a device is named as that profile stores it.
pub(super) struct HeldLabels<'a> {
    pub(super) facts: &'a dyn UsageFacts,
    pub(super) held: &'a Profile,
}

/// A device's label by the one rule (`uuid.UUID(hex=guid_key)`); anything else is no device
/// id and the rule names it by its own text.
fn label_device(facts: &dyn UsageFacts, guid: &Value, held: Option<&Profile>) -> String {
    let key = guid.as_str().map(guid_key).unwrap_or_default();
    if key.len() == 32 && key.chars().all(|c| c.is_ascii_hexdigit()) {
        refs::device_name(facts, &key, held)
    } else {
        value_str(guid)
    }
}

fn input_type_of(number: i64) -> Option<InputType> {
    Some(match number {
        1 => InputType::Keyboard,
        2 => InputType::JoystickAxis,
        3 => InputType::JoystickButton,
        4 => InputType::JoystickHat,
        5 => InputType::Mouse,
        6 => InputType::VirtualButton,
        _ => return None,
    })
}

fn id_of(value: &Value) -> Option<IdKey> {
    Some(match value {
        Value::Number(n) => match n.as_i64() {
            Some(n) => IdKey::Num(n),
            None => IdKey::Wide(n.as_u64()?.into()),
        },
        Value::Array(pair) => match pair.as_slice() {
            [scan, ext] => IdKey::Key(scan.as_i64()?, ext.as_bool()?),
            _ => return None,
        },
        Value::String(text) => IdKey::Text(text.clone()),
        _ => return None,
    })
}

impl Labels for FactsLabels<'_> {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        let kind = input_type_of(input_type)?;
        Some(refs::input_label(self.0, kind, &id_of(input_id)?))
    }

    fn device_name(&self, guid: &Value) -> String {
        label_device(self.0, guid, None)
    }
}

impl Labels for HeldLabels<'_> {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        FactsLabels(self.facts).input_label(input_type, input_id)
    }

    fn device_name(&self, guid: &Value) -> String {
        label_device(self.facts, guid, Some(self.held))
    }
}

type NameKey = (String, i64, IdKey, String);

pub(super) fn name_key(guid: &str, input_type: i64, input_id: &IdKey, mode: &str) -> NameKey {
    (
        guid_key(guid),
        input_type,
        input_id.clone(),
        mode.to_owned(),
    )
}

/// `_custom_names`: the user's names for inputs, by device, type, id and mode.
pub(super) fn custom_names(profile: &Profile) -> HashMap<NameKey, String> {
    let mut names = HashMap::new();
    for item in &profile.inputs {
        if item.action_name.is_empty() {
            continue;
        }
        let Ok(kind) = InputType::from_name(&item.input_type) else {
            continue;
        };
        let id = crate::usages::input_id_of(item);
        names.insert(
            name_key(&item.device_id, refs::type_number(kind), &id, &item.mode),
            item.action_name.clone(),
        );
    }
    names
}
