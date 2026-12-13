// SPDX-License-Identifier: GPL-3.0-only

//! The joystick input edge: [`JoystickSource`] and its dill implementation.

use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::Result;

use crate::abi::{DeviceSummary, Guid};
use crate::dill::Dill;
use crate::events::{self, EventQueue};

/// Where joystick devices and their input events come from (dill, or a fake in tests).
pub trait JoystickSource: Send + Sync {
    /// Every device the driver lists, in its order.
    fn devices(&self) -> Vec<DeviceSummary>;
    /// Delivers input and device-change events into `queue` from now on.
    fn start(&self, queue: EventQueue) -> Result<()>;
    /// Stops delivery; events that still arrive are dropped and counted. Returns at once.
    fn stop(&self);
    /// `DILL.get_axis(guid, index)`: the device's axis now, raw (signed 16-bit range); none
    /// when the source can't read one (the out-of-step watch's poll, 01 S150).
    fn axis_raw(&self, _guid: &Guid, _index: u32) -> Option<i32> {
        None
    }
    /// `DILL.get_device_name(guid)`: the driver's own name of a device, also one that is not
    /// listed; "" when it can't tell. `guid`: any spelling of the id (dashes, braces, case).
    fn device_name(&self, guid: &str) -> String {
        let wanted = normalised(guid);
        self.devices()
            .iter()
            .find(|d| normalised(&guid_text(&d.device_guid)) == wanted)
            .map(name_of)
            .unwrap_or_default()
    }
}

/// Letters and digits only, lower case: any spelling of an id compares equal.
fn normalised(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn guid_text(guid: &Guid) -> String {
    let d = guid.data4;
    format!(
        "{:08x}{:04x}{:04x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        guid.data1, guid.data2, guid.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
    )
}

/// The id a text spells (32 hex digits; dashes and braces ignored); `None` for any other text.
fn parse_guid(text: &str) -> Option<Guid> {
    let hex = normalised(text);
    if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |from: usize, len: usize| u64::from_str_radix(&hex[from..from + len], 16).ok();
    let mut data4 = [0u8; 8];
    for (i, slot) in data4.iter_mut().enumerate() {
        *slot = u8::try_from(part(16 + i * 2, 2)?).ok()?;
    }
    Some(Guid {
        data1: u32::try_from(part(0, 8)?).ok()?,
        data2: u16::try_from(part(8, 4)?).ok()?,
        data3: u16::try_from(part(12, 4)?).ok()?,
        data4,
    })
}

/// A device summary's name (NUL-terminated, system code page).
fn name_of(summary: &DeviceSummary) -> String {
    #[allow(clippy::cast_sign_loss, reason = "c_char bytes")]
    let bytes: Vec<u8> = summary
        .name
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// dill.dll as the [`JoystickSource`].
pub struct DillSource {
    dill: Dill,
    initialised: AtomicBool,
}

impl DillSource {
    pub fn new(dill: Dill) -> Self {
        Self {
            dill,
            initialised: AtomicBool::new(false),
        }
    }
}

impl JoystickSource for DillSource {
    fn devices(&self) -> Vec<DeviceSummary> {
        let functions = self.dill.functions();
        // SAFETY: the functions belong to the loaded `self.dill`, take and return plain
        // values, and are called with their declared signatures.
        let count = unsafe { (functions.get_device_count)() };
        (0..count)
            // SAFETY: as above; `index` is below the count dill reported.
            .map(|index| unsafe { (functions.get_device_information_by_index)(index) })
            .collect()
    }

    fn start(&self, queue: EventQueue) -> Result<()> {
        events::install(queue);
        let functions = self.dill.functions();
        if !self.initialised.swap(true, Ordering::SeqCst) {
            // SAFETY: dill's `init` takes nothing; called once per loaded DLL (Python DILL.init).
            unsafe { (functions.init)() };
        }
        // SAFETY: the callbacks are `extern "C"` functions with dill's declared signatures
        // that live for the whole program; they only enqueue (AGENTS.md).
        unsafe {
            (functions.set_device_change_callback)(Some(events::on_device_change));
            (functions.set_input_event_callback)(Some(events::on_input_event));
        }
        Ok(())
    }

    fn axis_raw(&self, guid: &Guid, index: u32) -> Option<i32> {
        if !self.initialised.load(Ordering::SeqCst) {
            return None;
        }
        // SAFETY: the function belongs to the loaded `self.dill`, takes a GUID by value and
        // an index, and returns a plain value (Python `DILL.get_axis`).
        Some(unsafe { (self.dill.functions().get_axis)(*guid, index) })
    }

    fn device_name(&self, guid: &str) -> String {
        let Some(guid) = parse_guid(guid) else {
            return String::new();
        };
        let functions = self.dill.functions();
        // SAFETY: the function belongs to the loaded `self.dill`, takes a GUID by value and
        // returns a plain summary (Python `DILL.get_device_name`).
        let summary = unsafe { (functions.get_device_information_by_guid)(guid) };
        name_of(&summary)
    }

    fn stop(&self) {
        // The callbacks stay set (Python sets no-op ones); with no queue they only count.
        events::uninstall();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{stick_guid, FakeJoystickSource, STICK_NAME};

    #[test]
    fn an_id_is_read_in_any_spelling_and_other_text_is_no_id() {
        let guid = stick_guid();
        let dashed = format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            guid.data1,
            guid.data2,
            guid.data3,
            guid.data4[0],
            guid.data4[1],
            guid.data4[2],
            guid.data4[3],
            guid.data4[4],
            guid.data4[5],
            guid.data4[6],
            guid.data4[7]
        );
        assert_eq!(parse_guid(&dashed), Some(guid));
        assert_eq!(parse_guid("not an id"), None);
        assert_eq!(parse_guid(""), None);
    }

    #[test]
    fn a_listed_device_is_named_by_its_id_and_an_unknown_one_has_no_name() {
        let source = FakeJoystickSource::new();
        let listed = guid_text(&stick_guid());
        assert_eq!(source.device_name(&listed.to_uppercase()), STICK_NAME);
        assert_eq!(
            source.device_name("00000000-0000-0000-0000-000000000001"),
            ""
        );
    }
}
