// SPDX-License-Identifier: GPL-3.0-only

//! Configure Module's names join the one owner of a control's name (LG19, the user 2026-12-25:
//! "so this wuld need one owner."): the held layouts' waiting names. The window shows a waiting
//! name over its file's, hands each rename (and each Undo or Redo of one) to the owner at once,
//! so the map, Device Bindings and Keyboard show it too, and its Save writes the device's
//! waiting names into the module file with its own settings, then they wait no more. No Qt.

use gremlin_core::modules::Claim;
use serde_json::Value;

use crate::driver_input_window::{Input, SaveInput};

/// What Configure Module asks of the one owner of a device's names.
pub trait NameOwner {
    /// The device's waiting names, key by key (`""`: waiting to be removed).
    fn waiting(&self, guid: &str, device_name: &str) -> Vec<(String, String)>;
    /// Holds one name as the owner holds a rename (`""` removes it).
    fn hold(&self, guid: &str, device_name: &str, key: &str, name: &str);
    /// A Save wrote the device's waiting names into its module file.
    fn written(&self, guid: &str, device_name: &str);
}

/// Configure Module's device has names the owner holds: a stick or the Keyboard with an id and
/// a name. OSC and the Xbox output keep their names in their own files.
pub fn joins(input: &Input) -> bool {
    !input.guid.is_empty() && !input.device_name.is_empty() && !input.is_osc() && !input.is_xbox()
}

/// The module file's claim with the waiting names laid over its friendly names.
pub fn overlay(claim: &mut Claim, waiting: &[(String, String)]) {
    for (key, name) in waiting {
        if name.is_empty() {
            claim.friendly.shift_remove(key);
        } else {
            claim
                .friendly
                .insert(key.clone(), Value::String(name.clone()));
        }
    }
}

/// Hands the owner each name the rows hold that it was not last given (a rename, an Undo or a
/// Redo of one).
pub fn hand_over(input: &mut Input, owner: &dyn NameOwner) {
    if !joins(input) {
        return;
    }
    let (guid, device_name) = (input.guid.clone(), input.device_name.clone());
    for (key, name) in input.take_name_changes() {
        owner.hold(&guid, &device_name, &key, &name);
    }
}

/// A Save writes the waiting names too: each one the owner holds that the window did not edit
/// itself (the window's own edits are the owner's latest already).
pub fn with_waiting(mut save: SaveInput, waiting: &[(String, String)]) -> SaveInput {
    for (key, name) in waiting {
        if !save.edited.iter().any(|(k, _)| k == key) {
            save.edited.push((key.clone(), name.clone()));
        }
    }
    save
}

/// The backend's owner of names, as Configure Module asks it.
pub struct BackendNames<'a>(pub &'a dyn crate::modules_backend::ModulesBackend);

impl NameOwner for BackendNames<'_> {
    fn waiting(&self, guid: &str, device_name: &str) -> Vec<(String, String)> {
        self.0.waiting_names(guid, device_name)
    }
    fn hold(&self, guid: &str, device_name: &str, key: &str, name: &str) {
        self.0.hold_name(guid, device_name, key, name);
    }
    fn written(&self, guid: &str, device_name: &str) {
        self.0.names_written(guid, device_name);
    }
}

/// The held layouts are the owner: Configure Module asks them directly (LG19).
impl NameOwner for gremlin_core::held_layouts::HeldLayouts {
    fn waiting(&self, guid: &str, _device_name: &str) -> Vec<(String, String)> {
        self.waiting_names(guid)
    }

    /// A device with no module file yet has nothing to hold a name against: the window keeps it
    /// until its own Save makes the file.
    fn hold(&self, guid: &str, device_name: &str, key: &str, name: &str) {
        if self.has_file(guid, device_name) {
            self.set_pending_name(guid, key, name, device_name);
        }
    }

    fn written(&self, guid: &str, _device_name: &str) {
        self.names_written(guid);
    }
}

#[cfg(test)]
mod tests;
