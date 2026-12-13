// SPDX-License-Identifier: GPL-3.0-only

//! What the Gremlin Input Tester reads from the system (Python `gremlin/input_tester/
//! devices.py`, `steam.py`, `gremlin/device_paths.py`): live dill values, XInput pads 1-4,
//! the HID game-device scan, the process list and a DirectInput device's HID instance
//! path. Read only: no device is opened for writing (HID interfaces are opened with no
//! access rights, as Python does). The Qt-free tester logic reaches these through a trait;
//! this file is the OS side.

use core::ffi::c_void;
use std::path::Path;

use libloading::Library;

use crate::abi::{DeviceSummary, Guid};
use crate::dill::Dill;
use crate::DllError;

// -- dill: values ------------------------------------------------------------------------

/// dill.dll for the tester: list devices and read values (the main program reads dill
/// through events; the tester polls `get_axis` / `get_button` / `get_hat`).
pub struct DillReader {
    dill: Dill,
}

impl DillReader {
    /// Loads dill.dll from `path`.
    pub fn load(path: &Path) -> Result<Self, DllError> {
        Ok(Self {
            dill: Dill::load(path)?,
        })
    }

    /// dill's `init` (Python calls `DILL.init()` before every device list).
    pub fn init(&self) {
        // SAFETY: `init` takes nothing and belongs to the loaded `self.dill`.
        unsafe { (self.dill.functions().init)() };
    }

    /// Every device dill lists, in its order.
    pub fn devices(&self) -> Vec<DeviceSummary> {
        let f = self.dill.functions();
        // SAFETY: plain-value functions of the loaded DLL, called with their declared
        // signatures; `index` is below the count dill reported.
        let count = unsafe { (f.get_device_count)() };
        (0..count)
            .map(|index| unsafe { (f.get_device_information_by_index)(index) })
            .collect()
    }

    /// Raw axis value (signed 16-bit range) of DirectInput axis `index`.
    pub fn axis(&self, guid: Guid, index: u32) -> i32 {
        // SAFETY: as in `devices`; the GUID is passed by value.
        unsafe { (self.dill.functions().get_axis)(guid, index) }
    }

    /// Button `number` (1-based, 1 to 128).
    pub fn button(&self, guid: Guid, number: u32) -> bool {
        // SAFETY: as in `devices`; dill returns a C++ bool in one byte, read as `u8`.
        unsafe { (self.dill.functions().get_button)(guid, number) != 0 }
    }

    /// Hat `number` (1-based, 1 to 4) in hundredths of a degree; negative when centred.
    pub fn hat(&self, guid: Guid, number: u32) -> i32 {
        // SAFETY: as in `devices`.
        unsafe { (self.dill.functions().get_hat)(guid, number) }
    }
}

// -- XInput --------------------------------------------------------------------------------

/// `XINPUT_STATE.Gamepad`, laid out as Windows lays it out (`#[repr(C)]`: without it Rust
/// may reorder the fields, and a live pad read its triggers as stick X).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct XInputGamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[repr(C)]
struct RawXInputState {
    packet: u32,
    pad: XInputGamepad,
}

type XInputGetState = unsafe extern "system" fn(u32, *mut RawXInputState) -> u32;

/// XInput loaded by name (`xinput1_4`, else `xinput9_1_0`), as Python does.
pub struct XInputReader {
    loaded: Option<(Library, XInputGetState)>,
}

impl XInputReader {
    /// Loads XInput; with none present every pad reads as not connected. While real mode is
    /// off (a test, test mode, a test exe) nothing is loaded and the answer is the same.
    pub fn load() -> Self {
        if gremlin_core::real_mode::refused() {
            return Self { loaded: None };
        }
        for name in ["xinput1_4.dll", "xinput9_1_0.dll"] {
            // SAFETY: loading a Windows system DLL by name; its initialisation is Windows'.
            let Ok(library) = (unsafe { Library::new(name) }) else {
                continue;
            };
            // SAFETY: `XInputGetState` has this signature in every XInput version.
            let symbol = unsafe { library.get::<XInputGetState>(b"XInputGetState\0") };
            if let Ok(symbol) = symbol {
                let function = *symbol;
                return Self {
                    loaded: Some((library, function)),
                };
            }
        }
        Self { loaded: None }
    }

    /// True when an XInput DLL was loaded.
    #[cfg(test)]
    pub(crate) fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    /// The state of pad 1 to 4; `None` when no pad is connected there.
    pub fn state(&self, pad: u32) -> Option<XInputGamepad> {
        let (_library, function) = self.loaded.as_ref()?;
        let mut raw = RawXInputState {
            packet: 0,
            pad: XInputGamepad::default(),
        };
        // SAFETY: `raw` is a 16-byte XINPUT_STATE; the DLL stays loaded in `self`.
        let rc = unsafe { function(pad.checked_sub(1)?, &mut raw) };
        let _ = raw.packet;
        (rc == 0).then_some(raw.pad)
    }
}

// -- Windows: HID scan, processes, DirectInput path -----------------------------------------

/// One HID game device kept by the scan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidFound {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
}

/// One HID path left out of the list, and why.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HidLeftOut {
    pub path: String,
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    pub reason: String,
    /// Win32 error of the failed step; 0 for "not a game device".
    pub code: u32,
    pub usage_page: u16,
    pub usage: u16,
}

/// The result of one HID scan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HidScan {
    pub kept: Vec<HidFound>,
    pub left_out: Vec<HidLeftOut>,
}

#[cfg(windows)]
pub use win::{ansi_to_string, directinput_instance_path, hid_scan, process_names};

/// Not Windows: the bytes as UTF-8.
#[cfg(not(windows))]
pub fn ansi_to_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Not Windows: nothing is seen.
#[cfg(not(windows))]
pub fn hid_scan() -> HidScan {
    HidScan::default()
}

/// Not Windows: no processes.
#[cfg(not(windows))]
pub fn process_names() -> Vec<String> {
    Vec::new()
}

/// Not Windows: no path.
#[cfg(not(windows))]
pub fn directinput_instance_path(_guid: Guid) -> String {
    String::new()
}

#[cfg(windows)]
mod win {
    use super::{c_void, Guid, HidFound, HidLeftOut, HidScan};
    use windows::core::{Interface, GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        DirectInput8Create, HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid,
        HidD_GetPreparsedData, HidD_GetProductString, HidP_GetCaps, IDirectInput8W,
        DIPROPGUIDANDPATH, DIPROPHEADER, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HINSTANCE};
    use windows::Win32::Globalization::{
        MultiByteToWideChar, CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    struct Owned(HANDLE);

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn win32_code(e: &windows::core::Error) -> u32 {
        let h = e.code().0 as u32;
        if h & 0xFFFF_0000 == 0x8007_0000 {
            h & 0xFFFF
        } else {
            h
        }
    }

    fn from_wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// Python `_hid_vid_pid`: `vid_XXXX ... pid_XXXX` in the path, 0 when absent.
    fn vid_pid_of(path: &str) -> (u16, u16) {
        let lower = path.to_ascii_lowercase();
        let Some(v) = lower.find("vid_") else {
            return (0, 0);
        };
        let hex = |text: &str| text.get(..4).and_then(|h| u16::from_str_radix(h, 16).ok());
        let Some(vid) = hex(&lower[v + 4..]) else {
            return (0, 0);
        };
        let rest = &lower[v + 4 + 4..];
        let Some(p) = rest.find("pid_") else {
            return (0, 0);
        };
        match hex(&rest[p + 4..]) {
            Some(pid) => (vid, pid),
            None => (0, 0),
        }
    }

    fn is_game_usage(page: u16, usage: u16) -> bool {
        page == 0x05 || (page == 0x01 && (usage == 0x04 || usage == 0x05))
    }

    /// Present HID interface paths (Python `_hid_paths`).
    fn hid_paths() -> Vec<String> {
        // SAFETY: HidD_GetHidGuid only reads the class GUID into a local.
        let hid_guid = unsafe { HidD_GetHidGuid() };
        // SAFETY: lists present HID interfaces; the GUID outlives the call.
        let Ok(devs) = (unsafe {
            SetupDiGetClassDevsW(
                Some(&hid_guid),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            )
        }) else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        let mut index = 0u32;
        loop {
            let mut iface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: `iface` has its size set and outlives the call.
            if unsafe { SetupDiEnumDeviceInterfaces(devs, None, &hid_guid, index, &mut iface) }
                .is_err()
            {
                break;
            }
            index += 1;
            let mut needed = 0u32;
            // SAFETY: a size query: no detail buffer is passed.
            let _ = unsafe {
                SetupDiGetDeviceInterfaceDetailW(devs, &iface, None, 0, Some(&mut needed), None)
            };
            if !(8..=65536).contains(&needed) {
                continue;
            }
            // 8-byte aligned storage for SP_DEVICE_INTERFACE_DETAIL_DATA_W.
            let mut storage = vec![0u64; (needed as usize).div_ceil(8) + 1];
            let detail = storage
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            // SAFETY: `storage` holds at least `needed` bytes; cbSize is the fixed header size.
            let filled = unsafe {
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                SetupDiGetDeviceInterfaceDetailW(devs, &iface, Some(detail), needed, None, None)
            };
            if filled.is_err() {
                continue;
            }
            // SAFETY: the driver wrote a NUL-terminated path at DevicePath inside `storage`.
            if let Ok(path) = unsafe { PCWSTR((*detail).DevicePath.as_ptr()).to_string() } {
                paths.push(path);
            }
        }
        // SAFETY: `devs` came from SetupDiGetClassDevsW above and is destroyed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(devs) };
        paths
    }

    enum Queried {
        Found(HidFound),
        Left(HidLeftOut),
    }

    /// Python `_hid_query`: opens with no access rights to read usage and names.
    fn query(path: &str) -> Queried {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: opening a device path with no access rights; `wide` is NUL-terminated.
        let opened = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        let file = match opened {
            Ok(handle) => Owned(handle),
            Err(error) => {
                let code = win32_code(&error);
                let (vid, pid) = vid_pid_of(path);
                return Queried::Left(HidLeftOut {
                    path: path.to_owned(),
                    vid,
                    pid,
                    reason: describe_open_error(code),
                    code,
                    ..HidLeftOut::default()
                });
            }
        };
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        // SAFETY: `attrs` has its size set and outlives the call.
        let (vid, pid) = if unsafe { HidD_GetAttributes(file.0, &mut attrs) } {
            (attrs.VendorID, attrs.ProductID)
        } else {
            vid_pid_of(path)
        };
        let mut name_buf = [0u16; 256];
        // SAFETY: `name_buf` is 512 bytes, the size passed.
        let name = if unsafe { HidD_GetProductString(file.0, name_buf.as_mut_ptr().cast(), 512) } {
            from_wide(&name_buf).trim().to_owned()
        } else {
            String::new()
        };
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        // SAFETY: `preparsed` receives the handle the next calls use and free.
        if !unsafe { HidD_GetPreparsedData(file.0, &mut preparsed) } {
            let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            return Queried::Left(HidLeftOut {
                path: path.to_owned(),
                name,
                vid,
                pid,
                reason: format!("no preparsed data (error {code})"),
                code,
                ..HidLeftOut::default()
            });
        }
        let mut caps = HIDP_CAPS::default();
        // SAFETY: `preparsed` is valid until freed below; `caps` outlives the call.
        let _ = unsafe { HidP_GetCaps(preparsed, &mut caps) };
        // SAFETY: frees the data HidD_GetPreparsedData returned, once.
        let _ = unsafe { HidD_FreePreparsedData(preparsed) };
        let (page, usage) = (caps.UsagePage, caps.Usage);
        if !is_game_usage(page, usage) {
            return Queried::Left(HidLeftOut {
                path: path.to_owned(),
                name,
                vid,
                pid,
                reason: format!("not a game device (usage page 0x{page:04X}, usage 0x{usage:04X})"),
                code: 0,
                usage_page: page,
                usage,
            });
        }
        Queried::Found(HidFound {
            path: path.to_owned(),
            vid,
            pid,
            name,
        })
    }

    /// Python `describe_open_error`.
    fn describe_open_error(code: u32) -> String {
        if code == 5 {
            return "access denied (5)".to_owned();
        }
        let text = std::io::Error::from_raw_os_error(code as i32).to_string();
        let text = text
            .split(" (os error")
            .next()
            .unwrap_or("")
            .trim()
            .to_owned();
        format!("error {code}: {text}")
    }

    /// One HID scan: kept game devices, and the paths left out with reasons.
    pub fn hid_scan() -> HidScan {
        let mut scan = HidScan::default();
        for path in hid_paths() {
            match query(&path) {
                Queried::Found(found) => scan.kept.push(found),
                Queried::Left(left) => scan.left_out.push(left),
            }
        }
        scan
    }

    /// Exe names of every running process (casefolded), by Toolhelp snapshot.
    pub fn process_names() -> Vec<String> {
        // SAFETY: a snapshot of the process list; closed below.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
            return Vec::new();
        };
        let snapshot = Owned(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut names = Vec::new();
        // SAFETY: `entry` has its size set and outlives the calls.
        let mut ok = unsafe { Process32FirstW(snapshot.0, &mut entry) }.is_ok();
        while ok {
            names.push(from_wide(&entry.szExeFile).to_lowercase());
            // SAFETY: as above.
            ok = unsafe { Process32NextW(snapshot.0, &mut entry) }.is_ok();
        }
        names
    }

    /// Bytes in the system ANSI code page (dill's device names) as text; stops at the
    /// first NUL (Python `cp<GetACP()>` decoding, `errors="ignore"`).
    pub fn ansi_to_string(bytes: &[u8]) -> String {
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        let bytes = &bytes[..end];
        if bytes.is_empty() {
            return String::new();
        }
        if bytes.is_ascii() {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        // SAFETY: a size query, then a conversion into a buffer of that size; the input
        // slice outlives both calls.
        unsafe {
            let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
            if n <= 0 {
                return String::from_utf8_lossy(bytes).into_owned();
            }
            let mut wide = vec![0u16; n as usize];
            let m = MultiByteToWideChar(
                CP_ACP,
                MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
                bytes,
                Some(&mut wide),
            );
            String::from_utf16_lossy(&wide[..m.max(0) as usize])
        }
    }

    fn to_windows_guid(g: Guid) -> GUID {
        GUID {
            data1: g.data1,
            data2: g.data2,
            data3: g.data3,
            data4: g.data4,
        }
    }

    /// `instance_id` (Python `device_paths`): `\\?\hid#vid_045e&pid_02ff&ig_00#8&325e&0&0000#{..}`
    /// becomes `HID\VID_045E&PID_02FF&IG_00\8&325E&0&0000` (upper case); "" when it is
    /// not one.
    pub fn instance_id(interface_path: &str) -> String {
        let mut text = interface_path.trim();
        if text.starts_with("\\\\?\\") || text.starts_with("\\\\.\\") {
            text = &text[4..];
        }
        let parts: Vec<&str> = text.split('#').collect();
        if parts.len() < 3 || parts[0].is_empty() || parts[1].is_empty() || parts[2].is_empty() {
            return String::new();
        }
        parts[..3].join("\\").to_uppercase()
    }

    /// The HID instance path DirectInput gives for the device (DIPROP_GUIDANDPATH, asked in
    /// this process); "" when it can't be read.
    pub fn directinput_instance_path(guid: Guid) -> String {
        let guid = to_windows_guid(guid);
        // SAFETY: the module handle of this process; the DirectInput object is created
        // for it, released when the wrapper drops, and the device likewise.
        unsafe {
            let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
                return String::new();
            };
            let mut raw: *mut c_void = std::ptr::null_mut();
            let created = DirectInput8Create(
                HINSTANCE(module.0),
                0x0800,
                &IDirectInput8W::IID,
                &mut raw,
                None::<&windows::core::IUnknown>,
            );
            if created.is_err() || raw.is_null() {
                return String::new();
            }
            let di = IDirectInput8W::from_raw(raw);
            let mut device = None;
            if di
                .CreateDevice(&guid, &mut device, None::<&windows::core::IUnknown>)
                .is_err()
            {
                return String::new();
            }
            let Some(device) = device else {
                return String::new();
            };
            let mut prop = DIPROPGUIDANDPATH {
                diph: DIPROPHEADER {
                    dwSize: std::mem::size_of::<DIPROPGUIDANDPATH>() as u32,
                    dwHeaderSize: std::mem::size_of::<DIPROPHEADER>() as u32,
                    dwObj: 0,
                    dwHow: 0,
                },
                ..Default::default()
            };
            // MAKEDIPROP(12): the property id is passed as a pointer value.
            let property = 12usize as *const GUID;
            if device.GetProperty(property, &mut prop.diph).is_err() {
                return String::new();
            }
            instance_id(&from_wide(&prop.wszPath))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn instance_id_matches_python() {
            assert_eq!(
                instance_id("\\\\?\\hid#vid_045e&pid_02ff&ig_00#8&325ecaab&0&0000#{4d1e55b2}"),
                "HID\\VID_045E&PID_02FF&IG_00\\8&325ECAAB&0&0000"
            );
            assert_eq!(instance_id("nothing"), "");
            assert_eq!(instance_id("\\\\?\\a##c"), "");
        }

        #[test]
        fn vid_pid_from_path() {
            assert_eq!(
                vid_pid_of("\\\\?\\hid#vid_045e&pid_02ff&ig_00#x"),
                (0x045e, 0x02ff)
            );
            assert_eq!(vid_pid_of("\\\\?\\hid#none"), (0, 0));
        }

        #[test]
        fn game_usage_pages() {
            assert!(is_game_usage(0x05, 0));
            assert!(is_game_usage(0x01, 4));
            assert!(is_game_usage(0x01, 5));
            assert!(!is_game_usage(0x01, 6));
            assert!(!is_game_usage(0x0C, 4));
        }

        #[test]
        fn open_error_text() {
            assert_eq!(describe_open_error(5), "access denied (5)");
            assert!(describe_open_error(2).starts_with("error 2: "));
        }
    }
}

#[cfg(test)]
mod xinput_layout_tests {
    use super::XInputGamepad;
    use std::mem::{offset_of, size_of};

    /// Windows' XINPUT_GAMEPAD: wButtons 0, bLeftTrigger 2, bRightTrigger 3, sThumbLX 4,
    /// sThumbLY 6, sThumbRX 8, sThumbRY 10; 12 bytes.
    #[test]
    fn xinput_gamepad_has_windows_layout() {
        assert_eq!(offset_of!(XInputGamepad, buttons), 0);
        assert_eq!(offset_of!(XInputGamepad, left_trigger), 2);
        assert_eq!(offset_of!(XInputGamepad, right_trigger), 3);
        assert_eq!(offset_of!(XInputGamepad, thumb_lx), 4);
        assert_eq!(offset_of!(XInputGamepad, thumb_ly), 6);
        assert_eq!(size_of::<XInputGamepad>(), 12);
    }
}
