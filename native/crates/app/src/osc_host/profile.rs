// SPDX-License-Identifier: GPL-3.0-only

//! The profile side of OSC: which items are OSC inputs and how they follow the file's rows.

use super::rows::OscRows;
use gremlin_core::event::InputType;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::profile_xml::Profile;

fn is_osc_device(device_id: &str) -> bool {
    gremlin_core::event::normalize_guid(device_id) == gremlin_core::event::normalize_guid(UUID_OSC)
}

/// `osc.profile_uses_osc`: the profile has an input item on the OSC device.
pub fn profile_uses_osc(profile: &Profile) -> bool {
    profile
        .inputs
        .iter()
        .any(|input| is_osc_device(&input.device_id))
}

/// `Profile.refresh_osc_items` and `_setup_profile`: every OSC input item takes its uid's
/// current type and number (a saved uid wins, else type and number find the row); an item
/// whose input OSC's file doesn't have is dropped. Returns how many were dropped.
pub fn refresh_osc_items(profile: &mut Profile, rows: &OscRows) -> usize {
    let before = profile.inputs.len();
    profile.inputs.retain_mut(|input| {
        if !is_osc_device(&input.device_id) {
            return true;
        }
        let found = match &input.osc_uid {
            Some(uid) => rows.by_uid(uid),
            None => {
                let number = gremlin_core::pyfloat::python_int(&input.input_id)
                    .and_then(|n| u32::try_from(n).ok());
                match (InputType::from_name(&input.input_type).ok(), number) {
                    (Some(kind), Some(number)) => rows.by_number(kind, number),
                    _ => None,
                }
            }
        };
        match found {
            Some(row) => {
                input.osc_uid = Some(row.uid.clone());
                input.input_type = row.input_type.name().to_owned();
                input.input_id = row.id.to_string();
                true
            }
            None => false,
        }
    });
    before - profile.inputs.len()
}
