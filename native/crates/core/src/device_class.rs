// SPDX-License-Identifier: GPL-3.0-only

//! Which class a device is, and what that class can do (03 S90b).
//!
//! Every device is external (Windows lists it with its own id: sticks, throttles, pedals,
//! button boxes), an internal input (Keyboard, OSC, the Logical Device) or an internal output
//! (vJoy N, the program's Xbox pad). This is the one place that knows the built-in devices'
//! ids and names and decides a device's class; other code asks here.
//! A guard test (`guard_tests`) fails when another list of them appears.

use crate::modules::guid_key;

/// The Keyboard's device id (`dill.UUID_Keyboard`).
pub const UUID_KEYBOARD: &str = "6f1d2b61-d5a0-11cf-bfc7-444553540000";
/// OSC's device id.
pub const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
/// The Logical Device's device id (`dill.UUID_LogicalDevice`).
pub const UUID_LOGICAL_DEVICE: &str = "f0af472f-8e17-493b-a1eb-7333ee8543f2";
/// The fixed id of the program's Xbox pad.
pub const UUID_XBOX_TAB: &str = "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60";

/// A device's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    External,
    InternalInput,
    InternalOutput,
}

/// A built-in device. An external device has no kind (`None` where a kind is asked for).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    Keyboard,
    Osc,
    LogicalDevice,
    Xbox,
    VJoy,
}

/// The internal inputs, in the order they are listed.
pub const INTERNAL_INPUTS: [DeviceKind; 3] = [
    DeviceKind::Keyboard,
    DeviceKind::Osc,
    DeviceKind::LogicalDevice,
];

/// Every built-in kind.
pub const ALL_KINDS: [DeviceKind; 5] = [
    DeviceKind::Keyboard,
    DeviceKind::Osc,
    DeviceKind::LogicalDevice,
    DeviceKind::Xbox,
    DeviceKind::VJoy,
];

impl DeviceKind {
    /// The kind's word as the program passes it around ("keyboard", "logical_device", ...);
    /// also the file-name form of its fixed name.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Osc => "osc",
            Self::LogicalDevice => "logical_device",
            Self::Xbox => "xbox",
            Self::VJoy => "vjoy",
        }
    }

    /// The kind with this word; `None` for "" and any other word (an external device).
    pub fn from_slug(slug: &str) -> Option<Self> {
        ALL_KINDS.into_iter().find(|k| k.slug() == slug)
    }

    pub const fn class(self) -> DeviceClass {
        match self {
            Self::Keyboard | Self::Osc | Self::LogicalDevice => DeviceClass::InternalInput,
            Self::Xbox | Self::VJoy => DeviceClass::InternalOutput,
        }
    }

    /// The fixed id (`guid_of_kind`); vJoy has the driver's id, so none.
    pub const fn fixed_id(self) -> Option<&'static str> {
        match self {
            Self::Keyboard => Some(UUID_KEYBOARD),
            Self::Osc => Some(UUID_OSC),
            Self::LogicalDevice => Some(UUID_LOGICAL_DEVICE),
            Self::Xbox => Some(UUID_XBOX_TAB),
            Self::VJoy => None,
        }
    }

    /// The fixed name ("Keyboard", "OSC", "Logical Device", "Xbox 360 Controller", "vJoy").
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::Osc => "OSC",
            Self::LogicalDevice => "Logical Device",
            Self::Xbox => "Xbox 360 Controller",
            Self::VJoy => "vJoy",
        }
    }

    /// The Home card key the user's name for it is stored under (D-01-OWNER-NOTICES): "keyboard",
    /// "osc", "logical", "xbox"; "" for vJoy.
    pub const fn home_key(self) -> &'static str {
        match self {
            Self::LogicalDevice => "logical",
            Self::VJoy => "",
            other => other.slug(),
        }
    }

    /// The built-in device with this fixed id, any id form.
    pub fn of_fixed_id(guid: &str) -> Option<Self> {
        let key = guid_key(guid);
        if key.is_empty() {
            return None;
        }
        ALL_KINDS
            .into_iter()
            .find(|k| k.fixed_id().is_some_and(|id| guid_key(id) == key))
    }

    /// The internal input with this fixed name, spaces collapsed and case ignored.
    pub fn input_by_name(name: &str) -> Option<Self> {
        let plain = name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        INTERNAL_INPUTS
            .into_iter()
            .find(|k| k.display_name().to_lowercase() == plain)
    }

    /// The internal input whose file-name form this is ("logical_device").
    pub fn input_by_slug(slug: &str) -> Option<Self> {
        INTERNAL_INPUTS.into_iter().find(|k| k.slug() == slug)
    }
}

/// The class of a kind; no kind is an external device.
pub fn class_of(kind: Option<DeviceKind>) -> DeviceClass {
    kind.map_or(DeviceClass::External, DeviceKind::class)
}

/// What a device can do (Python `device_class.CAN`); [`can`] answers by its kind and class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Can {
    /// A device row in the Device Library (input module files only): external devices.
    LibraryDevice,
    /// The Library's Built-in inputs section (10 S6): the internal inputs.
    LibraryBuiltin,
    /// No plugged-in buttons, axes and hats to check an imported file against (10 S6a, S55):
    /// Keyboard and the Logical Device.
    NoHardwareLimits,
    /// Keeps the keys of an imported module file (the Keyboard's claim).
    KeyClaim,
    /// Copy and swap are for external devices only (S90b).
    Copy,
    Swap,
    /// Inputs that run without an input-module claim: OSC and the Logical Device.
    NoClaimNeeded,
    /// Its module folder holds a device photo (07 S157): not an output, not the Logical Device.
    DevicePhoto,
    /// Its axes are numbered ("Axis 1"), never named X / Y: OSC and the Logical Device.
    NumberedAxes,
}

/// Whether a device of this kind can do `action`.
pub fn can(action: Can, kind: Option<DeviceKind>) -> bool {
    use DeviceKind::{Keyboard, LogicalDevice, Osc, VJoy, Xbox};
    let class = class_of(kind);
    match action {
        Can::LibraryDevice | Can::Copy | Can::Swap => class == DeviceClass::External,
        Can::LibraryBuiltin => class == DeviceClass::InternalInput,
        Can::NoHardwareLimits => matches!(kind, Some(Keyboard | LogicalDevice)),
        Can::KeyClaim => kind == Some(Keyboard),
        Can::NoClaimNeeded | Can::NumberedAxes => matches!(kind, Some(Osc | LogicalDevice)),
        Can::DevicePhoto => !matches!(kind, Some(LogicalDevice | VJoy | Xbox)),
    }
}

/// [`can`] for a kind's word ("" or any other word: an external device).
pub fn can_kind(action: Can, kind: &str) -> bool {
    can(action, DeviceKind::from_slug(kind))
}

/// Whether this kind's word is an internal input (Keyboard, OSC, the Logical Device).
pub fn is_input_kind(kind: &str) -> bool {
    class_of(DeviceKind::from_slug(kind)) == DeviceClass::InternalInput
}

/// The fixed name of a kind's word; "" for an external device.
pub fn display_name(kind: &str) -> &'static str {
    DeviceKind::from_slug(kind).map_or("", DeviceKind::display_name)
}

/// The Home card key of a kind's word; "" for vJoy and an external device.
pub fn home_key(kind: &str) -> &'static str {
    DeviceKind::from_slug(kind).map_or("", DeviceKind::home_key)
}

/// Whether this is the fixed id of a built-in device.
pub fn is_fixed_id(guid: &str) -> bool {
    DeviceKind::of_fixed_id(guid).is_some()
}

/// The fixed name of the internal input with this id; `None` for any other device.
pub fn internal_input_name(guid: &str) -> Option<&'static str> {
    DeviceKind::of_fixed_id(guid)
        .filter(|k| k.class() == DeviceClass::InternalInput)
        .map(DeviceKind::display_name)
}

/// The fixed ids of the devices that can do `action`.
pub fn fixed_ids_that(action: Can) -> impl Iterator<Item = &'static str> {
    ALL_KINDS
        .into_iter()
        .filter(move |k| can(action, Some(*k)))
        .filter_map(DeviceKind::fixed_id)
}

/// Which built-in device this is (Python `device_class.device_kind`, id and name, no module
/// file).
///
/// A built-in id decides; then a live vJoy device's id (`is_live_vjoy`, given the
/// [`guid_key`]); any other id is external. With no id, Keyboard / OSC / Logical Device are
/// known by their fixed names; a vJoy / Xbox output name (`output_kind`, the caller's name
/// rule) is that output whatever its id.
pub fn device_kind(
    guid: &str,
    name: &str,
    is_live_vjoy: &dyn Fn(&str) -> bool,
    output_kind: &dyn Fn(&str) -> Option<DeviceKind>,
) -> Option<DeviceKind> {
    let key = guid_key(guid);
    if let Some(kind) = DeviceKind::of_fixed_id(&key) {
        return Some(kind);
    }
    if !key.is_empty() && is_live_vjoy(&key) {
        return Some(DeviceKind::VJoy);
    }
    if name.is_empty() {
        return None;
    }
    if key.is_empty() {
        if let Some(kind) = DeviceKind::input_by_name(name) {
            return Some(kind);
        }
    }
    output_kind(name)
}

/// The output a module name names (`registry.is_output_name`, `is_gremlin_xbox_name`).
pub fn output_kind(name: &str) -> Option<DeviceKind> {
    use crate::modules::{is_gremlin_xbox_name, is_output_name};
    if !is_output_name(name) {
        None
    } else if is_gremlin_xbox_name(name) {
        Some(DeviceKind::Xbox)
    } else {
        Some(DeviceKind::VJoy)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod guard_tests;
