// SPDX-License-Identifier: GPL-3.0-only

//! The real Windows edge of HidHide: [`WinControl`] (the `\\.\HidHide` control device), [`WinHid`]
//! (HID and device-tree lookups) and [`WinVersion`] (file versions and image paths). Split out of
//! `hidhide` (pure move).

use super::{
    normalise_image_path, Control, ControlSession, HidProbe, HidSystem, ImagePath, VersionSource,
    GUID_NULL, VERSION_KEYS,
};
use core::ffi::c_void;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Device_ID_ListW,
    CM_Get_Device_ID_List_SizeW, CM_Get_Parent, CM_Locate_DevNodeW, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    CM_LOCATE_DEVNODE_FLAGS, DIGCF_DEVICEINTERFACE, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetManufacturerString, HidD_GetPreparsedData,
    HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Devices::Properties::{DEVPROPTYPE, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING};
use windows::Win32::Foundation::{
    CloseHandle, DEVPROPKEY, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_SUCCESS, GENERIC_READ,
    HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetFinalPathNameByHandleW,
    GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, QueryDosDeviceW, VerQueryValueW,
    FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_SHARE_DELETE, FILE_SHARE_MODE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, VOLUME_NAME_NT, VS_FIXEDFILEINFO,
};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WOW64_64KEY, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED};

/// The control device path.
const DEVICE_PATH: &str = "\\\\.\\HidHide";
/// How long one IOCTL may take before it is cancelled.
const IOCTL_WAIT_MS: u32 = 5000;
/// How long a cancelled IOCTL may take to finish.
const CANCEL_WAIT_MS: u32 = 1000;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const SHARE_ALL: FILE_SHARE_MODE =
    FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);

/// An owned handle, closed on drop.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn win32_code(e: &windows::core::Error) -> i32 {
    let h = e.code().0 as u32;
    if h & 0xFFFF_0000 == 0x8007_0000 {
        (h & 0xFFFF) as i32
    } else {
        h as i32
    }
}

/// The OS side of [`super::RealHidHide`].
pub struct WinControl;

struct WinSession {
    device: Owned,
    event: Owned,
}

impl Control for WinControl {
    fn open(&self) -> Result<Box<dyn ControlSession>, i32> {
        if gremlin_core::real_mode::refused() {
            // ERROR_ACCESS_DENIED: real ports are off (not the real program, or a test).
            return Err(5);
        }
        // SAFETY: a plain open of a fixed device path; no pointers are kept.
        let device = unsafe {
            CreateFileW(
                &HSTRING::from(DEVICE_PATH),
                GENERIC_READ.0,
                SHARE_ALL,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .map(Owned)
        .map_err(|e| win32_code(&e))?;
        // SAFETY: creates an unnamed manual-reset event owned by the session.
        let event = unsafe { CreateEventW(None, true, false, None) }
            .map(Owned)
            .map_err(|e| win32_code(&e))?;
        Ok(Box::new(WinSession { device, event }))
    }

    fn gremlin_exe(&self) -> String {
        let mut buf = vec![0u16; 32768];
        // SAFETY: fills `buf` with this process's image path; the length is its size.
        let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
        if len > 0 && len < buf.len() {
            return String::from_utf16_lossy(&buf[..len]);
        }
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }

    fn hid_system(&self) -> Option<&dyn HidSystem> {
        Some(&WinHid)
    }

    fn version_source(&self) -> Option<&dyn VersionSource> {
        Some(&WinVersion)
    }

    fn full_image_name(&self, path: &str) -> String {
        match normalise_image_path(path) {
            None => String::new(),
            Some(ImagePath::Final(text)) => text,
            Some(ImagePath::Dos(text)) => nt_image_path(&text)
                .or_else(|| volume_image_path(&text))
                .unwrap_or_default(),
        }
    }
}

impl ControlSession for WinSession {
    fn ioctl(&mut self, code: u32, input: &[u8], out_size: usize) -> Result<Vec<u8>, i32> {
        let mut out = vec![0u8; out_size];
        let mut ov = Box::new(OVERLAPPED {
            hEvent: self.event.0,
            ..Default::default()
        });
        let ovp: *mut OVERLAPPED = &mut *ov;
        let mut returned = 0u32;
        let in_ptr = (!input.is_empty()).then_some(input.as_ptr().cast::<c_void>());
        let out_ptr = (!out.is_empty()).then_some(out.as_mut_ptr().cast::<c_void>());
        // SAFETY: `input`, `out` and `ov` outlive the call; if the I/O has not ended
        // by the end of this function the buffers are leaked (below), never freed.
        let started = unsafe {
            DeviceIoControl(
                self.device.0,
                code,
                in_ptr,
                input.len() as u32,
                out_ptr,
                out.len() as u32,
                Some(&mut returned),
                Some(ovp),
            )
        };
        if let Err(e) = started {
            let err = win32_code(&e);
            if err != ERROR_IO_PENDING.0 as i32 {
                return Err(err);
            }
            // SAFETY: waits on the session's own event, bounded.
            let waited = unsafe { WaitForSingleObject(self.event.0, IOCTL_WAIT_MS) };
            if waited != WAIT_OBJECT_0 {
                // SAFETY: cancels only this OVERLAPPED's I/O, then waits a bounded time.
                unsafe {
                    let _ = CancelIoEx(self.device.0, Some(ovp));
                    WaitForSingleObject(self.event.0, CANCEL_WAIT_MS);
                }
            }
        }
        // SAFETY: `ov` belongs to the I/O started above on this handle; does not wait.
        match unsafe { GetOverlappedResult(self.device.0, ovp, &mut returned, false) } {
            Ok(()) => {
                out.truncate(returned as usize);
                Ok(out)
            }
            Err(e) => {
                let err = win32_code(&e);
                if err == ERROR_IO_INCOMPLETE.0 as i32 {
                    // The kernel may still write: never free these.
                    Box::leak(ov);
                    std::mem::forget(out);
                }
                Err(err)
            }
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// -----------------------------------------------------------------------
// The device walk and the version lookup

const CR_SUCCESS: u32 = 0;
const CM_GETIDLIST_FILTER_CLASS: u32 = 0x0000_0200;
const CM_LOCATE_DEVNODE_PHANTOM: u32 = 1;
const HID_CLASS: &str = "{745A17A0-74D3-11D0-B6FE-00A0C90F57DA}";
/// A device-property read may need this many bytes at most.
const PROPERTY_LIMIT: usize = 4096;
/// `GetFileVersionInfoSizeW` sizes above this are not a real version resource.
const VERSION_INFO_LIMIT: u32 = 1 << 20;

const KEY_DEVICE_DESC: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
    pid: 2,
};
const KEY_CONTAINER_ID: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C),
    pid: 2,
};

/// The OS side of [`HidSystem`]: SetupAPI, cfgmgr32 and hid.dll.
pub struct WinHid;

fn dev_node(instance: &str, flags: u32) -> Option<u32> {
    let mut node = 0u32;
    // SAFETY: writes one u32; the id is a NUL-terminated copy that lives for the call.
    let rc = unsafe {
        CM_Locate_DevNodeW(
            &mut node,
            PCWSTR(wide(instance).as_ptr()),
            CM_LOCATE_DEVNODE_FLAGS(flags),
        )
    };
    (rc.0 == CR_SUCCESS).then_some(node)
}

/// One device property as raw bytes and its DEVPROP type.
fn property(instance: &str, key: &DEVPROPKEY, flags: u32) -> Option<(DEVPROPTYPE, Vec<u8>)> {
    let node = dev_node(instance, flags)?;
    let mut kind = DEVPROPTYPE(0);
    let mut size = 0u32;
    // SAFETY: a size query: no buffer is passed, `size` receives the needed length.
    unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, None, &mut size, 0) };
    if size == 0 || size as usize > PROPERTY_LIMIT {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` is `size` bytes and outlives the call.
    let rc = unsafe {
        CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(buf.as_mut_ptr()), &mut size, 0)
    };
    (rc.0 == CR_SUCCESS).then(|| {
        buf.truncate(size as usize);
        (kind, buf)
    })
}

fn guid_text(raw: &[u8]) -> String {
    if raw.len() < 16 {
        return GUID_NULL.to_owned();
    }
    let d1 = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let d2 = u16::from_le_bytes([raw[4], raw[5]]);
    let d3 = u16::from_le_bytes([raw[6], raw[7]]);
    let tail: String = raw[10..16].iter().map(|b| format!("{b:02X}")).collect();
    format!(
        "{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{tail}",
        raw[8], raw[9]
    )
}

/// The HID interface path of one device instance; `None` when it has none.
fn hid_link(instance: &str) -> Option<String> {
    let hid_guid = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);
    // SAFETY: lists the HID interfaces of one device; the instance id is a
    // NUL-terminated copy that lives for the call.
    let devs = unsafe {
        SetupDiGetClassDevsW(
            Some(&hid_guid),
            PCWSTR(wide(instance).as_ptr()),
            None,
            DIGCF_DEVICEINTERFACE,
        )
    }
    .ok()?;
    let link = (|| {
        let mut iface = SP_DEVICE_INTERFACE_DATA {
            cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
            ..Default::default()
        };
        // SAFETY: `iface` has its size set and outlives the call.
        unsafe { SetupDiEnumDeviceInterfaces(devs, None, &hid_guid, 0, &mut iface) }.ok()?;
        let mut needed = 0u32;
        // SAFETY: a size query: no detail buffer is passed.
        let _ = unsafe {
            SetupDiGetDeviceInterfaceDetailW(devs, &iface, None, 0, Some(&mut needed), None)
        };
        if !(8..=65536).contains(&needed) {
            return None;
        }
        // 8-byte aligned storage for SP_DEVICE_INTERFACE_DETAIL_DATA_W.
        let mut storage = vec![0u64; (needed as usize).div_ceil(8) + 1];
        let detail = storage
            .as_mut_ptr()
            .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        // SAFETY: `storage` holds at least `needed` bytes; cbSize is the fixed header size.
        unsafe {
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            SetupDiGetDeviceInterfaceDetailW(devs, &iface, Some(detail), needed, None, None)
        }
        .ok()?;
        // SAFETY: the driver wrote a NUL-terminated path at DevicePath inside `storage`.
        let path = unsafe { PCWSTR((*detail).DevicePath.as_ptr()).to_string() }.ok()?;
        Some(path)
    })();
    // SAFETY: `devs` came from SetupDiGetClassDevsW above and is destroyed once.
    let _ = unsafe { SetupDiDestroyDeviceInfoList(devs) };
    link.filter(|l| l.starts_with('\\'))
}

fn hid_string(file: &Owned, read: unsafe fn(HANDLE, *mut c_void, u32) -> bool) -> String {
    let mut buf = [0u16; 127];
    // SAFETY: `buf` is 254 bytes, the size passed.
    let ok = unsafe { read(file.0, buf.as_mut_ptr().cast(), 254) };
    if ok {
        from_wide(&buf).trim().to_owned()
    } else {
        String::new()
    }
}

impl HidSystem for WinHid {
    fn class_instances(&self) -> Vec<String> {
        let filter = wide(HID_CLASS);
        let mut size = 0u32;
        // SAFETY: a size query into one u32; the filter is NUL-terminated.
        let rc = unsafe {
            CM_Get_Device_ID_List_SizeW(
                &mut size,
                PCWSTR(filter.as_ptr()),
                CM_GETIDLIST_FILTER_CLASS,
            )
        };
        if rc.0 != CR_SUCCESS || !(2..=(1 << 22)).contains(&size) {
            return Vec::new();
        }
        let mut buf = vec![0u16; size as usize];
        // SAFETY: `buf` is `size` characters, the size the call was given.
        let rc = unsafe {
            CM_Get_Device_ID_ListW(PCWSTR(filter.as_ptr()), &mut buf, CM_GETIDLIST_FILTER_CLASS)
        };
        if rc.0 != CR_SUCCESS {
            return Vec::new();
        }
        buf.split(|&c| c == 0)
            .filter(|part| !part.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }

    fn probe(&self, instance: &str) -> Option<HidProbe> {
        let link = hid_link(instance)?;
        // SAFETY: a plain read-only open of the HID interface path; the handle is
        // closed on drop.
        let opened = unsafe {
            CreateFileW(
                &HSTRING::from(link.as_str()),
                GENERIC_READ.0,
                SHARE_ALL,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        let file = match opened {
            Ok(handle) => Owned(handle),
            Err(e) => {
                let err = win32_code(&e);
                return Some(HidProbe {
                    denied: err == 5 || err == 32,
                    ..HidProbe::default()
                });
            }
        };
        let mut probe = HidProbe {
            opened: true,
            ..HidProbe::default()
        };
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        // SAFETY: `attrs` has its size set and outlives the call.
        if unsafe { HidD_GetAttributes(file.0, &mut attrs) } {
            probe.vid = Some(attrs.VendorID);
            probe.pid = Some(attrs.ProductID);
        }
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        // SAFETY: on success `preparsed` is a handle freed below, after its one use.
        if unsafe { HidD_GetPreparsedData(file.0, &mut preparsed) } {
            let mut caps = HIDP_CAPS::default();
            // SAFETY: `preparsed` is valid until freed on the next line.
            let _ = unsafe { HidP_GetCaps(preparsed, &mut caps) };
            probe.usage_page = caps.UsagePage;
            probe.usage = caps.Usage;
            // SAFETY: frees the data got above, once.
            let _ = unsafe { HidD_FreePreparsedData(preparsed) };
        }
        probe.product = hid_string(&file, HidD_GetProductString);
        probe.vendor = hid_string(&file, HidD_GetManufacturerString);
        Some(probe)
    }

    fn description(&self, instance: &str) -> String {
        match property(instance, &KEY_DEVICE_DESC, 1) {
            Some((kind, raw)) if kind == DEVPROP_TYPE_STRING => {
                let wide: Vec<u16> = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                from_wide(&wide).trim().to_owned()
            }
            _ => String::new(),
        }
    }

    fn container_id(&self, instance: &str) -> String {
        match property(instance, &KEY_CONTAINER_ID, CM_LOCATE_DEVNODE_PHANTOM) {
            Some((kind, raw)) if kind == DEVPROP_TYPE_GUID => guid_text(&raw),
            _ => GUID_NULL.to_owned(),
        }
    }

    fn parent_instance(&self, instance: &str) -> String {
        let Some(node) = dev_node(instance, 1) else {
            return String::new();
        };
        let mut parent = 0u32;
        // SAFETY: writes one u32.
        if unsafe { CM_Get_Parent(&mut parent, node, 0) }.0 != CR_SUCCESS {
            return String::new();
        }
        let mut buf = [0u16; 512];
        // SAFETY: `buf` is 512 characters, the length the call is told.
        if unsafe { CM_Get_Device_IDW(parent, &mut buf, 0) }.0 != CR_SUCCESS {
            return String::new();
        }
        from_wide(&buf)
    }
}

/// The OS side of [`VersionSource`]: the registry, the environment and version resources.
pub struct WinVersion;

/// A registry key opened for reading, closed on drop.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key is owned by this value and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl VersionSource for WinVersion {
    fn registry_version(&self, key: &str) -> Option<String> {
        debug_assert!(VERSION_KEYS.contains(&key));
        let mut handle = HKEY::default();
        // SAFETY: opens a key for reading; `handle` is closed by `Key`.
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(wide(key).as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut handle,
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let key = Key(handle);
        let name = wide("Version");
        let mut kind = REG_VALUE_TYPE(0);
        let mut bytes = 0u32;
        // SAFETY: asks for the type and size only; the out pointers are valid.
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                None,
                Some(&mut bytes),
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u8; bytes as usize + 2];
        let mut got = bytes;
        // SAFETY: `data` has `bytes` + 2 bytes; `got` says how many may be written.
        let rc = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr()),
                Some(&mut got),
            )
        };
        if rc != ERROR_SUCCESS {
            return None;
        }
        data.truncate(got as usize);
        Some(super::registry_version_text(kind.0, &data))
    }

    fn system_root(&self) -> Option<String> {
        std::env::var("SystemRoot").ok()
    }

    fn file_version(&self, path: &str) -> String {
        if !std::path::Path::new(path).is_file() {
            return String::new();
        }
        let wpath = wide(path);
        let mut ignored = 0u32;
        // SAFETY: a size query on a NUL-terminated path.
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), Some(&mut ignored)) };
        if size == 0 || size > VERSION_INFO_LIMIT {
            return String::new();
        }
        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` is `size` bytes, the size the call is given.
        if unsafe {
            GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), None, size, buf.as_mut_ptr().cast())
        }
        .is_err()
        {
            return String::new();
        }
        let mut info: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: on success `info` points into `buf`, which outlives the read below.
        let found = unsafe {
            VerQueryValueW(
                buf.as_ptr().cast(),
                PCWSTR(wide("\\").as_ptr()),
                &mut info,
                &mut len,
            )
        };
        if !found.as_bool()
            || info.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return String::new();
        }
        // SAFETY: `info` points at `len` bytes inside `buf`, at least a VS_FIXEDFILEINFO.
        let fixed = unsafe { std::ptr::read_unaligned(info.cast::<VS_FIXEDFILEINFO>()) };
        super::format_file_version(fixed.dwFileVersionMS, fixed.dwFileVersionLS)
    }
}

/// The path HidHide stores, from the open file (`VOLUME_NAME_NT`).
fn nt_image_path(path: &str) -> Option<String> {
    // SAFETY: opens the file for attribute reads only; the handle is closed on drop.
    let file = unsafe {
        CreateFileW(
            &HSTRING::from(path),
            FILE_READ_ATTRIBUTES,
            SHARE_ALL,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map(Owned)
    .ok()?;
    let mut buf = vec![0u16; 32768];
    // SAFETY: fills `buf`; the length it returns is checked below.
    let wrote = unsafe { GetFinalPathNameByHandleW(file.0, &mut buf, VOLUME_NAME_NT) } as usize;
    if wrote == 0 || wrote >= buf.len() {
        return None;
    }
    let text = String::from_utf16_lossy(&buf[..wrote]);
    let text = text.trim();
    let text = text.strip_prefix("\\\\?\\").unwrap_or(text);
    text.to_lowercase()
        .starts_with("\\device\\")
        .then(|| text.to_owned())
}

/// Volume mount point plus the rest of the path, for files that cannot be opened.
fn volume_image_path(text: &str) -> Option<String> {
    let mut mount_buf = vec![0u16; 32768];
    // SAFETY: fills `mount_buf` from a NUL-terminated copy of `text` that lives for the call.
    unsafe { GetVolumePathNameW(PCWSTR(wide(text).as_ptr()), &mut mount_buf) }.ok()?;
    let mount = from_wide(&mount_buf);
    if !text.to_lowercase().starts_with(&mount.to_lowercase()) {
        return None;
    }
    let mut volume_buf = vec![0u16; 512];
    // SAFETY: fills `volume_buf` from a NUL-terminated copy of `mount` that lives for the call.
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(wide(&mount).as_ptr()), &mut volume_buf) }
        .ok()?;
    let volume = from_wide(&volume_buf);
    let inner = volume.strip_prefix("\\\\?\\")?.strip_suffix('\\')?;
    let mut device_buf = vec![0u16; 1024];
    // SAFETY: fills `device_buf` from a NUL-terminated copy of `inner` that lives for the call.
    let got = unsafe { QueryDosDeviceW(PCWSTR(wide(inner).as_ptr()), Some(&mut device_buf)) };
    if got == 0 {
        return None;
    }
    let device = from_wide(&device_buf);
    let device = device.trim_end_matches('\\');
    let rest = text.get(mount.len()..)?.trim_start_matches('\\');
    Some(if rest.is_empty() {
        device.to_owned()
    } else {
        format!("{device}\\{rest}")
    })
}
