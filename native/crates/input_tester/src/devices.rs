// SPDX-License-Identifier: GPL-3.0-only

//! What this process sees: DirectInput (dill), XInput pads 1-4 and the HID game devices
//! (Python `gremlin/input_tester/devices.py`). Read only. The OS calls sit behind
//! [`Hardware`]; [`SystemReader`] holds the rules (what a device is called, how a raw
//! value becomes -1..1, which HID paths are kept) and runs over the real drivers or a
//! fake in tests.

use std::fmt::Write as _;

use gremlin_drivers::abi::{DeviceSummary, Guid};
use gremlin_drivers::tester_probe::{self, DillReader, HidScan, XInputGamepad, XInputReader};

pub const VJOY_VID: u32 = 0x1234;
pub const VJOY_PID: u32 = 0xBEAD;
/// Win32 "access denied": HidHide hides the device from this process.
pub const ACCESS_DENIED: u32 = 5;

/// Python `AXIS_NAMES`: the short names of axis numbers 1 to 8.
pub fn axis_name(number: u32) -> String {
    match number {
        1 => "X".to_owned(),
        2 => "Y".to_owned(),
        3 => "Z".to_owned(),
        4 => "Rx".to_owned(),
        5 => "Ry".to_owned(),
        6 => "Rz".to_owned(),
        7 => "S1".to_owned(),
        8 => "S2".to_owned(),
        other => format!("Axis {other}"),
    }
}

/// Which reader a device comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    DirectInput,
    XInput,
}

impl Kind {
    pub fn text(self) -> &'static str {
        match self {
            Self::DirectInput => "directinput",
            Self::XInput => "xinput",
        }
    }
}

/// The DirectInput handle a device is read by; never part of a comparison.
#[derive(Clone, Copy, Debug, Default)]
pub struct Handle(pub Option<Guid>);

impl PartialEq for Handle {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

/// One device this process sees.
#[derive(Clone, Debug, PartialEq)]
pub struct SeenDevice {
    /// `di:<GUID>` or `xi:<pad>`.
    pub key: String,
    pub kind: Kind,
    pub name: String,
    pub vid: u32,
    pub pid: u32,
    /// `{XXXXXXXX-...}` upper case, DirectInput only.
    pub guid: String,
    pub axes: u32,
    pub buttons: u32,
    pub hats: u32,
    pub axis_ids: Vec<u32>,
    /// XInput pad 1 to 4.
    pub pad: u32,
    /// HID instance path (upper case) DirectInput gives for it; "" unknown.
    pub instance_id: String,
    pub handle: Handle,
}

impl SeenDevice {
    pub fn is_vjoy(&self) -> bool {
        self.vid == VJOY_VID && self.pid == VJOY_PID
    }
}

/// Live values of one device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveValues {
    pub axes: Vec<f64>,
    pub buttons: Vec<bool>,
    /// -1 centred, else degrees.
    pub hats: Vec<i32>,
}

/// What a change is compared on: axes rounded to 3 places.
pub type Signature = (Vec<i64>, Vec<bool>, Vec<i32>);

impl LiveValues {
    pub fn signature(&self) -> Signature {
        (
            self.axes
                .iter()
                .map(|a| (a * 1000.0).round() as i64)
                .collect(),
            self.buttons.clone(),
            self.hats.clone(),
        )
    }
}

/// `{XXXXXXXX-XXXX-...}` upper case from any GUID text; "" for empty.
pub fn normalise_guid(value: &str) -> String {
    let text = value
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .to_uppercase();
    if text.is_empty() {
        String::new()
    } else {
        format!("{{{text}}}")
    }
}

/// dill's GUID text (Python `GUID.__str__`): `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX`.
pub fn guid_text(g: &Guid) -> String {
    let mut tail = String::new();
    for byte in &g.data4[2..] {
        let _ = write!(tail, "{byte:02X}");
    }
    format!(
        "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{tail}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1]
    )
}

/// Python `_axis_value`.
pub fn axis_value(raw: i32) -> f64 {
    if raw >= 0 {
        (f64::from(raw) / 32767.0).min(1.0)
    } else {
        (f64::from(raw) / 32768.0).max(-1.0)
    }
}

/// Python `_hat_degrees`: -1 when centred.
pub fn hat_degrees(raw: i32) -> i32 {
    if !(0..=36000).contains(&raw) {
        -1
    } else {
        (raw / 100) % 360
    }
}

/// dill accepts buttons 1 to 128 and hats 1 to 4 (upstream R16's dill2).
pub const DILL_MAX_BUTTON: u32 = 128;
pub const DILL_MAX_HAT: u32 = 4;

pub const XINPUT_AXES: [&str; 6] = ["LX", "LY", "RX", "RY", "LT", "RT"];
/// `wButtons` bits in order: A B X Y, LB RB, Back Start, LS RS.
pub const XINPUT_BUTTON_BITS: [u16; 10] = [
    0x1000, 0x2000, 0x4000, 0x8000, 0x0100, 0x0200, 0x0020, 0x0010, 0x0040, 0x0080,
];

fn dpad(bits: u16) -> i32 {
    match bits & 0xF {
        0x1 => 0,
        0x9 => 45,
        0x8 => 90,
        0xA => 135,
        0x2 => 180,
        0x6 => 225,
        0x4 => 270,
        0x5 => 315,
        _ => -1,
    }
}

/// Python `xinput_values`.
pub fn xinput_values(g: &XInputGamepad) -> LiveValues {
    LiveValues {
        axes: vec![
            axis_value(i32::from(g.thumb_lx)),
            axis_value(i32::from(g.thumb_ly)),
            axis_value(i32::from(g.thumb_rx)),
            axis_value(i32::from(g.thumb_ry)),
            f64::from(g.left_trigger) / 255.0,
            f64::from(g.right_trigger) / 255.0,
        ],
        buttons: XINPUT_BUTTON_BITS
            .iter()
            .map(|bit| g.buttons & bit != 0)
            .collect(),
        hats: vec![dpad(g.buttons)],
    }
}

/// One HID game device (listed only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidDevice {
    pub path: String,
    pub vid: u32,
    pub pid: u32,
    pub name: String,
}

/// One HID path left out of the list, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidSkip {
    pub path: String,
    pub name: String,
    pub vid: u32,
    pub pid: u32,
    pub reason: String,
    /// Win32 error of the failed step; 0 for "not a game device".
    pub code: u32,
}

impl HidSkip {
    /// Refused at open: HidHide hides it from this process.
    pub fn denied(&self) -> bool {
        self.code == ACCESS_DENIED
    }
}

/// How opening (HID) or reading (DirectInput) one device went, for the log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenResult {
    /// `hid` or `directinput`.
    pub kind: String,
    pub name: String,
    /// HID path, or DirectInput GUID `{...}`.
    pub instance: String,
    pub ok: bool,
    /// Win32 error of a failed HID open.
    pub code: u32,
    /// `ok`, `listed`, `values read ok`, `access denied (5)`, ...
    pub text: String,
    /// HID: why an opened path was left out ("" when kept).
    pub left_out: String,
}

/// An insertion-ordered map `kind:instance` to [`OpenResult`] (a Python dict).
#[derive(Clone, Debug, Default)]
pub struct OpenLog {
    entries: Vec<(String, OpenResult)>,
}

impl OpenLog {
    fn key(result: &OpenResult) -> String {
        format!("{}:{}", result.kind, result.instance)
    }

    /// Sets an entry; an existing key keeps its place.
    pub fn note(&mut self, result: OpenResult) {
        let key = Self::key(&result);
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = result,
            None => self.entries.push((key, result)),
        }
    }

    /// Drops every entry whose key starts with `prefix`.
    pub fn clear_prefix(&mut self, prefix: &str) {
        self.entries.retain(|(k, _)| !k.starts_with(prefix));
    }

    /// HID opens first, then DirectInput devices, each in the order first noted.
    pub fn results(&self) -> Vec<OpenResult> {
        let mut all: Vec<OpenResult> = self.entries.iter().map(|(_, r)| r.clone()).collect();
        all.sort_by_key(|r| r.kind != "hid");
        all
    }

    fn get(&self, key: &str) -> Option<&OpenResult> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, r)| r)
    }
}

/// The OS side of the reader: raw dill, XInput, HID and process calls.
pub trait Hardware: Send {
    fn dill_init(&mut self);
    fn dill_devices(&mut self) -> Vec<DeviceSummary>;
    fn dill_axis(&mut self, guid: Guid, index: u32) -> i32;
    fn dill_button(&mut self, guid: Guid, number: u32) -> bool;
    fn dill_hat(&mut self, guid: Guid, number: u32) -> i32;
    fn xinput(&mut self, pad: u32) -> Option<XInputGamepad>;
    fn hid_scan(&mut self) -> HidScan;
    /// DirectInput's HID instance path of a device; "" when not known.
    fn instance_path(&mut self, guid: Guid) -> String;
    fn process_names(&mut self) -> Vec<String>;
}

/// What the tester model asks of its devices.
pub trait DeviceReader: Send {
    /// DirectInput devices, then connected XInput pads.
    fn snapshot(&mut self) -> Result<Vec<SeenDevice>, String>;
    /// Live values of one device (empty when it has gone).
    fn poll(&mut self, device: &SeenDevice) -> Result<LiveValues, String>;
    /// One HID scan: kept game devices and left-out paths.
    fn hid_scan(&mut self) -> (Vec<HidDevice>, Vec<HidSkip>);
    fn open_results(&self) -> Vec<OpenResult>;
    fn steam_running(&mut self) -> bool;
}

/// The reader rules over a [`Hardware`].
pub struct SystemReader<H: Hardware> {
    hw: H,
    log: OpenLog,
}

impl<H: Hardware> SystemReader<H> {
    pub fn new(hw: H) -> Self {
        Self {
            hw,
            log: OpenLog::default(),
        }
    }

    fn directinput_devices(&mut self) -> Vec<SeenDevice> {
        self.hw.dill_init();
        self.log.clear_prefix("directinput:");
        let mut seen = Vec::new();
        for info in self.hw.dill_devices() {
            let guid = normalise_guid(&guid_text(&info.device_guid));
            let count = (info.axis_count as usize).min(info.axis_map.len());
            let axis_ids: Vec<u32> = info.axis_map[..count]
                .iter()
                .filter(|entry| entry.axis_index != 0)
                .map(|entry| entry.axis_index)
                .collect();
            let bytes: Vec<u8> = info.name.iter().map(|&c| c as u8).collect();
            let name = tester_probe::ansi_to_string(&bytes).trim().to_owned();
            let instance_id = self.hw.instance_path(info.device_guid);
            let device = SeenDevice {
                key: format!("di:{guid}"),
                kind: Kind::DirectInput,
                name,
                vid: info.vendor_id,
                pid: info.product_id,
                guid: guid.clone(),
                axes: axis_ids.len() as u32,
                buttons: info.button_count,
                hats: info.hat_count,
                axis_ids,
                pad: 0,
                instance_id,
                handle: Handle(Some(info.device_guid)),
            };
            self.log.note(OpenResult {
                kind: "directinput".to_owned(),
                name: device.name.clone(),
                instance: guid,
                ok: true,
                code: 0,
                text: "listed".to_owned(),
                left_out: String::new(),
            });
            seen.push(device);
        }
        seen
    }

    fn xinput_devices(&mut self) -> Vec<SeenDevice> {
        (1..=4)
            .filter(|&pad| self.hw.xinput(pad).is_some())
            .map(|pad| SeenDevice {
                key: format!("xi:{pad}"),
                kind: Kind::XInput,
                name: format!("Xbox pad {pad}"),
                vid: 0,
                pid: 0,
                guid: String::new(),
                axes: XINPUT_AXES.len() as u32,
                buttons: XINPUT_BUTTON_BITS.len() as u32,
                hats: 1,
                axis_ids: Vec::new(),
                pad,
                instance_id: String::new(),
                handle: Handle(None),
            })
            .collect()
    }

    /// Only the first read (or a change) of a DirectInput device is worth a line.
    fn note_di_read(&mut self, device: &SeenDevice, ok: bool, text: &str) {
        let key = format!("directinput:{}", device.guid);
        if self.log.get(&key).is_some_and(|prev| prev.text == text) {
            return;
        }
        self.log.note(OpenResult {
            kind: "directinput".to_owned(),
            name: device.name.clone(),
            instance: device.guid.clone(),
            ok,
            code: 0,
            text: text.to_owned(),
            left_out: String::new(),
        });
    }

    fn directinput_values(&mut self, device: &SeenDevice) -> LiveValues {
        let guid = device.handle.0.unwrap_or_default();
        let values = LiveValues {
            axes: device
                .axis_ids
                .iter()
                .map(|&i| axis_value(self.hw.dill_axis(guid, i)))
                .collect(),
            buttons: (1..=device.buttons)
                .map(|n| n <= DILL_MAX_BUTTON && self.hw.dill_button(guid, n))
                .collect(),
            hats: (1..=device.hats)
                .map(|n| {
                    if n <= DILL_MAX_HAT {
                        hat_degrees(self.hw.dill_hat(guid, n))
                    } else {
                        -1
                    }
                })
                .collect(),
        };
        self.note_di_read(device, true, "values read ok");
        values
    }
}

impl<H: Hardware> DeviceReader for SystemReader<H> {
    fn snapshot(&mut self) -> Result<Vec<SeenDevice>, String> {
        let mut seen = self.directinput_devices();
        seen.extend(self.xinput_devices());
        Ok(seen)
    }

    fn poll(&mut self, device: &SeenDevice) -> Result<LiveValues, String> {
        match device.kind {
            Kind::XInput => Ok(self
                .hw
                .xinput(device.pad)
                .map_or_else(LiveValues::default, |state| xinput_values(&state))),
            Kind::DirectInput => Ok(self.directinput_values(device)),
        }
    }

    fn hid_scan(&mut self) -> (Vec<HidDevice>, Vec<HidSkip>) {
        let scan = self.hw.hid_scan();
        self.log.clear_prefix("hid:");
        let mut kept = Vec::new();
        let mut skipped = Vec::new();
        for left in scan.left_out {
            // A path that opened but is no game device, or has no preparsed data, did
            // open: only the open that failed is an error.
            let opened = left.code == 0 || left.reason.starts_with("no preparsed");
            self.log.note(OpenResult {
                kind: "hid".to_owned(),
                name: left.name.clone(),
                instance: left.path.clone(),
                ok: opened,
                code: if opened { 0 } else { left.code },
                text: if opened {
                    "ok".to_owned()
                } else {
                    left.reason.clone()
                },
                left_out: if opened {
                    left.reason.clone()
                } else {
                    String::new()
                },
            });
            skipped.push(HidSkip {
                path: left.path,
                name: left.name,
                vid: u32::from(left.vid),
                pid: u32::from(left.pid),
                reason: left.reason,
                code: left.code,
            });
        }
        for found in scan.kept {
            self.log.note(OpenResult {
                kind: "hid".to_owned(),
                name: found.name.clone(),
                instance: found.path.clone(),
                ok: true,
                code: 0,
                text: "ok".to_owned(),
                left_out: String::new(),
            });
            kept.push(HidDevice {
                path: found.path,
                vid: u32::from(found.vid),
                pid: u32::from(found.pid),
                name: found.name,
            });
        }
        (kept, skipped)
    }

    fn open_results(&self) -> Vec<OpenResult> {
        self.log.results()
    }

    fn steam_running(&mut self) -> bool {
        self.hw.process_names().iter().any(|n| n == "steam.exe")
    }
}

/// The real drivers: dill.dll (when it loads), XInput and the Windows calls.
pub struct RealHardware {
    dill: Option<DillReader>,
    xinput: XInputReader,
}

impl RealHardware {
    /// Loads dill.dll from `dill_path`; without it no DirectInput device is listed (the
    /// reason is logged once).
    pub fn load(dill_path: &std::path::Path) -> Self {
        let dill = match DillReader::load(dill_path) {
            Ok(dill) => Some(dill),
            Err(error) => {
                log::error!(target: "input_tester", "dill.dll not loaded: {error}");
                None
            }
        };
        Self {
            dill,
            xinput: XInputReader::load(),
        }
    }
}

impl Hardware for RealHardware {
    fn dill_init(&mut self) {
        if let Some(dill) = &self.dill {
            dill.init();
        }
    }

    fn dill_devices(&mut self) -> Vec<DeviceSummary> {
        self.dill
            .as_ref()
            .map(DillReader::devices)
            .unwrap_or_default()
    }

    fn dill_axis(&mut self, guid: Guid, index: u32) -> i32 {
        self.dill.as_ref().map_or(0, |d| d.axis(guid, index))
    }

    fn dill_button(&mut self, guid: Guid, number: u32) -> bool {
        self.dill.as_ref().is_some_and(|d| d.button(guid, number))
    }

    fn dill_hat(&mut self, guid: Guid, number: u32) -> i32 {
        self.dill.as_ref().map_or(-1, |d| d.hat(guid, number))
    }

    fn xinput(&mut self, pad: u32) -> Option<XInputGamepad> {
        self.xinput.state(pad)
    }

    fn hid_scan(&mut self) -> HidScan {
        tester_probe::hid_scan()
    }

    fn instance_path(&mut self, guid: Guid) -> String {
        tester_probe::directinput_instance_path(guid)
    }

    fn process_names(&mut self) -> Vec<String> {
        tester_probe::process_names()
    }
}

#[cfg(test)]
pub mod fakes {
    //! A fake [`Hardware`] for tests: no DLL, no device, no process list.

    use super::*;
    use core::ffi::c_char;
    use gremlin_drivers::abi::AxisMap;
    use gremlin_drivers::tester_probe::{HidFound, HidLeftOut};

    #[derive(Default)]
    pub struct FakeHardware {
        pub devices: Vec<DeviceSummary>,
        pub axes: std::collections::HashMap<(u32, u32), i32>,
        pub buttons: std::collections::HashSet<(u32, u32)>,
        pub hats: std::collections::HashMap<(u32, u32), i32>,
        pub pads: std::collections::HashMap<u32, XInputGamepad>,
        pub hid: HidScan,
        pub instance: String,
        pub processes: Vec<String>,
        pub init_calls: u32,
    }

    pub fn guid(n: u32) -> Guid {
        Guid {
            data1: n,
            data2: 2,
            data3: 3,
            data4: [0xAB, 0xCD, 1, 2, 3, 4, 5, 6],
        }
    }

    pub fn summary(name: &str, n: u32, axes: &[u32], buttons: u32, hats: u32) -> DeviceSummary {
        let mut text = [0 as c_char; 260];
        for (slot, byte) in text.iter_mut().zip(name.bytes()) {
            *slot = byte as c_char;
        }
        let mut map = [AxisMap::default(); 8];
        for (i, a) in axes.iter().enumerate() {
            map[i] = AxisMap {
                linear_index: i as u32 + 1,
                axis_index: *a,
            };
        }
        DeviceSummary {
            device_guid: guid(n),
            vendor_id: 0x044F,
            product_id: 0x0402,
            joystick_id: n,
            name: text,
            axis_count: axes.len() as u32,
            button_count: buttons,
            hat_count: hats,
            axis_map: map,
        }
    }

    pub fn found(path: &str, name: &str) -> HidFound {
        HidFound {
            path: path.to_owned(),
            vid: 0x044F,
            pid: 0x0402,
            name: name.to_owned(),
        }
    }

    pub fn left_out(path: &str, reason: &str, code: u32) -> HidLeftOut {
        HidLeftOut {
            path: path.to_owned(),
            reason: reason.to_owned(),
            code,
            ..HidLeftOut::default()
        }
    }

    impl Hardware for FakeHardware {
        fn dill_init(&mut self) {
            self.init_calls += 1;
        }
        fn dill_devices(&mut self) -> Vec<DeviceSummary> {
            self.devices.clone()
        }
        fn dill_axis(&mut self, g: Guid, index: u32) -> i32 {
            self.axes.get(&(g.data1, index)).copied().unwrap_or(0)
        }
        fn dill_button(&mut self, g: Guid, number: u32) -> bool {
            self.buttons.contains(&(g.data1, number))
        }
        fn dill_hat(&mut self, g: Guid, number: u32) -> i32 {
            self.hats.get(&(g.data1, number)).copied().unwrap_or(-1)
        }
        fn xinput(&mut self, pad: u32) -> Option<XInputGamepad> {
            self.pads.get(&pad).copied()
        }
        fn hid_scan(&mut self) -> HidScan {
            self.hid.clone()
        }
        fn instance_path(&mut self, _guid: Guid) -> String {
            self.instance.clone()
        }
        fn process_names(&mut self) -> Vec<String> {
            self.processes.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fakes::*;
    use super::*;

    #[test]
    fn raw_values_follow_python() {
        assert_eq!(axis_value(0), 0.0);
        assert_eq!(axis_value(32767), 1.0);
        assert_eq!(axis_value(40000), 1.0);
        assert_eq!(axis_value(-32768), -1.0);
        assert_eq!(axis_value(-40000), -1.0);
        assert!((axis_value(16384) - 16384.0 / 32767.0).abs() < 1e-12);
        assert_eq!(hat_degrees(-1), -1);
        assert_eq!(hat_degrees(0), 0);
        assert_eq!(hat_degrees(9000), 90);
        assert_eq!(hat_degrees(31500), 315);
        assert_eq!(hat_degrees(36000), 0);
        assert_eq!(hat_degrees(36001), -1);
    }

    #[test]
    fn guid_text_matches_dill() {
        assert_eq!(
            guid_text(&guid(0x0E)),
            "0000000E-0002-0003-ABCD-010203040506"
        );
        assert_eq!(normalise_guid(" {0e-a} "), "{0E-A}".to_owned());
        assert_eq!(normalise_guid("  "), "");
    }

    #[test]
    fn xinput_buttons_and_dpad() {
        let pad = XInputGamepad {
            buttons: 0x1000 | 0x0020 | 0x0009,
            left_trigger: 255,
            thumb_lx: 32767,
            thumb_ly: -32768,
            ..XInputGamepad::default()
        };
        let v = xinput_values(&pad);
        assert_eq!(v.axes[0], 1.0);
        assert_eq!(v.axes[1], -1.0);
        assert_eq!(v.axes[4], 1.0);
        assert_eq!(v.axes[5], 0.0);
        assert_eq!(v.buttons.iter().filter(|b| **b).count(), 2);
        assert!(v.buttons[0] && v.buttons[6]);
        assert_eq!(v.hats, [45]);
        assert_eq!(dpad(0), -1);
        assert_eq!(dpad(0x4), 270);
    }

    #[test]
    fn signature_rounds_axes() {
        let a = LiveValues {
            axes: vec![0.0004, 0.5],
            buttons: vec![true],
            hats: vec![-1],
        };
        let b = LiveValues {
            axes: vec![0.0001, 0.5],
            ..a.clone()
        };
        assert_eq!(a.signature(), b.signature());
        let c = LiveValues {
            axes: vec![0.0014, 0.5],
            ..a.clone()
        };
        assert_ne!(a.signature(), c.signature());
    }

    #[test]
    fn snapshot_lists_dill_then_connected_pads() {
        let mut hw = FakeHardware {
            devices: vec![summary("Warthog Stick", 1, &[1, 2, 3, 0, 5], 20, 1)],
            instance: "HID\\VID_044F&PID_0402\\7&1".to_owned(),
            ..FakeHardware::default()
        };
        hw.pads.insert(2, XInputGamepad::default());
        let mut reader = SystemReader::new(hw);
        let seen = reader.snapshot().unwrap_or_default();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].key, "di:{00000001-0002-0003-ABCD-010203040506}");
        assert_eq!(seen[0].name, "Warthog Stick");
        // The axis map entry with index 0 is skipped; axis_count limits the slice first.
        assert_eq!(seen[0].axis_ids, [1, 2, 3, 5]);
        assert_eq!(seen[0].axes, 4);
        assert_eq!(seen[0].instance_id, "HID\\VID_044F&PID_0402\\7&1");
        assert_eq!(seen[1].key, "xi:2");
        assert_eq!(seen[1].name, "Xbox pad 2");
        assert_eq!(seen[1].buttons, 10);
    }

    #[test]
    fn poll_reads_axes_buttons_and_hats_within_dill_limits() {
        let mut hw = FakeHardware {
            devices: vec![summary("Stick", 1, &[1, 2], 130, 5)],
            ..FakeHardware::default()
        };
        hw.axes.insert((1, 1), 32767);
        hw.axes.insert((1, 2), -32768);
        hw.buttons.insert((1, 1));
        hw.buttons.insert((1, 129));
        hw.hats.insert((1, 1), 9000);
        hw.hats.insert((1, 5), 9000);
        let mut reader = SystemReader::new(hw);
        let seen = reader.snapshot().unwrap_or_default();
        let v = reader.poll(&seen[0]).unwrap_or_default();
        assert_eq!(v.axes, [1.0, -1.0]);
        assert_eq!(v.buttons.len(), 130);
        assert!(v.buttons[0]);
        // Button 129 is past dill's limit of 128: false whatever dill says.
        assert!(!v.buttons[128]);
        assert_eq!(v.hats, [90, -1, -1, -1, -1]);
    }

    #[test]
    fn a_missing_pad_reads_empty() {
        let mut hw = FakeHardware::default();
        hw.pads.insert(1, XInputGamepad::default());
        let mut reader = SystemReader::new(hw);
        let seen = reader.snapshot().unwrap_or_default();
        reader.hw.pads.clear();
        assert_eq!(reader.poll(&seen[0]), Ok(LiveValues::default()));
    }

    #[test]
    fn open_results_hid_first_and_di_reads_noted_once() {
        let hw = FakeHardware {
            devices: vec![summary("Stick", 1, &[1], 2, 0)],
            hid: HidScan {
                kept: vec![found("\\\\?\\hid#a", "Stick")],
                left_out: vec![
                    left_out("\\\\?\\hid#b", "access denied (5)", 5),
                    left_out(
                        "\\\\?\\hid#c",
                        "not a game device (usage page 0x0001, usage 0x0006)",
                        0,
                    ),
                    left_out("\\\\?\\hid#d", "no preparsed data (error 1)", 1),
                ],
            },
            ..FakeHardware::default()
        };
        let mut reader = SystemReader::new(hw);
        let seen = reader.snapshot().unwrap_or_default();
        let (kept, skipped) = reader.hid_scan();
        assert_eq!(kept.len(), 1);
        assert_eq!(skipped.len(), 3);
        assert!(skipped[0].denied());
        assert!(!skipped[1].denied());
        let results = reader.open_results();
        assert_eq!(results[0].kind, "hid");
        let kinds: Vec<&str> = results.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, ["hid", "hid", "hid", "hid", "directinput"]);
        // b: refused (not opened); c and d: opened, left out.
        let by_path = |p: &str| results.iter().find(|r| r.instance.ends_with(p)).cloned();
        let b = by_path("#b").unwrap_or_else(|| results[0].clone());
        assert!(!b.ok);
        assert_eq!(b.code, 5);
        assert_eq!(b.text, "access denied (5)");
        let c = by_path("#c").unwrap_or_else(|| results[0].clone());
        assert!(c.ok);
        assert_eq!(c.text, "ok");
        assert!(c.left_out.starts_with("not a game device"));
        let d = by_path("#d").unwrap_or_else(|| results[0].clone());
        assert!(d.ok && d.code == 0 && d.left_out.starts_with("no preparsed"));
        // The DirectInput line says "listed", then "values read ok" once.
        assert_eq!(results[4].text, "listed");
        let _ = reader.poll(&seen[0]);
        let _ = reader.poll(&seen[0]);
        let after = reader.open_results();
        assert_eq!(after[4].text, "values read ok");
        assert_eq!(after.len(), 5);
    }

    #[test]
    fn steam_is_found_by_exe_name() {
        let hw = FakeHardware {
            processes: vec!["explorer.exe".to_owned()],
            ..FakeHardware::default()
        };
        let mut reader = SystemReader::new(hw);
        assert!(!reader.steam_running());
        reader.hw.processes.push("steam.exe".to_owned());
        assert!(reader.steam_running());
    }
}
