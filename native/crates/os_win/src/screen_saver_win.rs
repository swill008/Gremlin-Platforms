// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's Windows side (program map 12): the real [`WindowsApi`] and
//! [`Listener`] the core crate's `screen_saver` module is written against. Python
//! `gremlin/screen_saver_mode.py` (`WindowsApi`, the device helpers and `InputClock`'s
//! window thread).
//!
//! * [`WinApi`]: Windows' screen saver file and wait (HKCU `Control Panel\Desktop`), the
//!   active power plan's display-off time (powrprof, AC or DC by the power source now), the
//!   idle time, the display-required flag, the locked, full-screen and screen-saver-running
//!   reads, starting the screen saver (`<file> /s`), the one power-off request, and the
//!   device names, parts, makers and physical ids (cfgmgr32, HID, raw input).
//! * [`RawListener`]: Raw Input (`RIDEV_INPUTSINK`) on a hidden top-level window with its own
//!   message loop on a program thread (`gremlin_core::threads`), the display-state
//!   notification, the keep-off re-send timer, the device-wait poll timer and the game
//!   controller usages. The window procedure only calls [`InputClock::note_input`] and the
//!   handlers set with [`RawListener::set_handlers`].
//!
//! * [`RealDisablerSeams`]: the Device Helper's elevated start (ShellExecuteExW "runas"),
//!   its pipe ([`crate::pipe`], link "helper"), the key file and Windows' device status
//!   (cfgmgr32) for `gremlin_core::screen_saver::disabler` (Python `gremlin/device_disable.py`
//!   `_real_launcher`, `_pipe_listener`, `_write_key`, `device_status`).
//!
//! Everything here only reads, except [`WinApi::start_screen_saver`],
//! [`WinApi::power_off_displays`] and [`RealDisablerSeams`]'s launch; tests never call those.

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::screen_saver::device_disable::{DISABLED, ENABLED, NOT_PRESENT};
use gremlin_core::screen_saver::disabler::{
    helper_command, ArrivalFn, DeviceWatch, DisablerSeams, HelperConnection, HelperListener,
    HelperProcess, LaunchError, ERROR_CANCELLED,
};
use gremlin_core::screen_saver::{InputClock, Listener, WindowsApi};
use gremlin_core::screen_saver::{RESET_KEYBOARD, RESET_MOUSE};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, StopFn, ThreadHandle};
use gremlin_core::wire::{Frame, PipeError, FRAME_HARD_CAP, IO_TIMEOUT};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_DevNode_Registry_PropertyW, CM_Get_DevNode_Status,
    CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, CM_DEVNODE_STATUS_FLAGS,
    CM_LOCATE_DEVNODE_NORMAL, CM_PROB,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetProductString, HidP_GetButtonCaps, HidP_GetCaps, HidP_GetValueCaps, HidP_Input,
    HIDP_BUTTON_CAPS, HIDP_CAPS, HIDP_VALUE_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{
    CloseHandle, DEVPROPKEY, ERROR_INSUFFICIENT_BUFFER, HANDLE, HLOCAL, HWND, INVALID_HANDLE_VALUE,
    LPARAM, LRESULT, WPARAM,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{
    CallNtPowerInformation, GetSystemPowerStatus, PowerGetActiveScheme, PowerReadACValueIndex,
    PowerReadDCValueIndex, RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
    HPOWERNOTIFY, POWERBROADCAST_SETTING, POWER_INFORMATION_LEVEL, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE,
};
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, DESKTOP_CONTROL_FLAGS,
    DESKTOP_READOBJECTS, UOI_NAME,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, GetProcessId, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject,
    PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, GetRawInputDeviceList, RegisterRawInputDevices,
    HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTDEVICELIST, RAWINPUTDEVICE_FLAGS, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RIDI_DEVICENAME, RIDI_PREPARSEDDATA, RID_HEADER, RID_INPUT,
    RIM_TYPEHID, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE,
    SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
    GetMessageW, GetWindowThreadProcessId, KillTimer, PeekMessageW, PostMessageW,
    PostThreadMessageW, RegisterClassExW, SetTimer, SystemParametersInfoW, TranslateMessage,
    UnregisterClassW, MSG, PM_NOREMOVE, REGISTER_NOTIFICATION_FLAGS, SPI_GETSCREENSAVERRUNNING,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSEXW,
};

use crate::pipe;
use crate::sendinput::OWN_KEY_MARK;

const WM_INPUT: u32 = 0x00FF;
const WM_QUIT: u32 = 0x0012;
const WM_TIMER: u32 = 0x0113;
const WM_SYSCOMMAND: u32 = 0x0112;
const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const SC_MONITORPOWER: usize = 0xF170;
const MONITOR_OFF: isize = 2;
/// Posted to the listener window so another thread can arm the poll timer (WM_APP + 1).
const WM_ARM_POLL: u32 = 0x8001;
/// wParam 1 listen to game controllers, 0 stop (WM_APP + 2).
const WM_WATCH_CONTROLLERS: u32 = 0x8002;
/// Arms the keep-off re-send timer from another thread (WM_APP + 3; Python arms it on
/// the listener thread only).
const WM_ARM_RETRY: u32 = 0x8003;
/// The keep-off re-send held back by the gap (S6).
const RETRY_TIMER_ID: usize = 1;
/// The device wait before the power-off (S21).
const POLL_TIMER_ID: usize = 2;
const CLASS_NAME: &str = "GremlinPlatformsScreenSaverModeInput";
const THREAD_NAME: &str = "screen saver mode input";
/// `_START_WAIT_S` and `_STOP_WAIT_S` of Python's `InputClock`.
pub const START_WAIT: Duration = Duration::from_secs(2);
pub const STOP_WAIT: Duration = Duration::from_secs(2);
const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
const USAGE_PAGE_GENERIC: u16 = 0x01;
const USAGE_MOUSE: u16 = 0x02;
const USAGE_KEYBOARD: u16 = 0x06;
/// Joystick, gamepad, multi-axis controller (page 1), heard only to name a wake's cause.
const USAGES_CONTROLLER: [u16; 3] = [0x04, 0x05, 0x08];
const RI_KEY_BREAK: u16 = 0x01;
/// RI_MOUSE_LEFT/RIGHT/MIDDLE/BUTTON_4/BUTTON_5 _DOWN; not move, not wheel.
const RI_MOUSE_BUTTONS_DOWN: u16 = 0x0001 | 0x0004 | 0x0010 | 0x0040 | 0x0100;
/// RI_MOUSE_WHEEL, RI_MOUSE_HWHEEL.
const RI_MOUSE_WHEELS: u16 = 0x0400 | 0x0800;
const SYSTEM_EXECUTION_STATE: i32 = 16;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
/// SHQueryUserNotificationState: busy (full screen), D3D full screen, presentation mode.
const QUNS_FULLSCREEN: [i32; 3] = [2, 3, 4];
const CM_DRP_DEVICEDESC: u32 = 0x01;
const CM_DRP_SERVICE: u32 = 0x05;
const CM_DRP_FRIENDLYNAME: u32 = 0x0D;
const DEVPROP_TYPE_STRING: u32 = 0x12;
const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
const MAKER_VJOY: &str = gremlin_core::screen_saver::MAKER_VJOY;
const MAKER_VIGEM: &str = gremlin_core::screen_saver::MAKER_VIGEM;
const XBOX_360_IDS: &str = "VID_045E&PID_028E";

/// SUB_VIDEO and VIDEOIDLE (`powercfg /aliases`).
const GUID_VIDEO_SUBGROUP: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const GUID_VIDEO_IDLE: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
/// GUID_CONSOLE_DISPLAY_STATE: data 0 off, 1 on, 2 dimmed.
const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
/// DEVPKEY_Device_BusReportedDeviceDesc.
const BUS_REPORTED_DESC: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x540b947e_8b40_45bc_a8a2_6a0b894cbda2),
    pid: 4,
};

/// Windows' generic descriptions: worth less than the VID/PID on their own.
const GENERIC_DESC: [&str; 7] = [
    "hid keyboard device",
    "hid-compliant mouse",
    "hid-compliant device",
    "usb input device",
    "hid-compliant consumer control device",
    "hid-compliant system controller",
    "hid-compliant vendor-defined device",
];

/// The input listener's window while it runs: the one window the power-off request is
/// posted to (Python `_power_window`). 0 = none.
static POWER_WINDOW: AtomicUsize = AtomicUsize::new(0);

// ------------------------------------------------------------------ pure helpers

/// `\\?\HID#VID_1&PID_2#7&abc#{guid}` -> `HID\VID_1&PID_2\7&abc`.
pub fn instance_id_from_path(path: &str) -> String {
    let mut text = path;
    for prefix in ["\\\\?\\", "\\??\\", "\\\\.\\"] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest;
            break;
        }
    }
    if let Some(at) = text.rfind("#{") {
        text = &text[..at];
    }
    text.replace('#', "\\")
}

fn hex_at(bytes: &[u8], from: usize, count: usize) -> bool {
    bytes.len() >= from + count && bytes[from..from + count].iter().all(u8::is_ascii_hexdigit)
}

/// "Col01" from a device path with `&COL` or `&Col` and two hex digits, "" when it has none.
pub fn device_part_of_path(path: &str) -> String {
    let bytes = path.as_bytes();
    for at in 0..bytes.len() {
        if bytes.len() >= at + 4
            && bytes[at] == b'&'
            && bytes[at + 1..at + 4].eq_ignore_ascii_case(b"COL")
            && hex_at(bytes, at + 4, 2)
        {
            return format!("Col{}", path[at + 4..at + 6].to_ascii_uppercase());
        }
    }
    String::new()
}

/// "VID_046D PID_C52B" from a device path, "" when it has none.
pub fn vid_pid_text(path: &str) -> String {
    let bytes = path.as_bytes();
    // VID_xxxx.*?PID_xxxx (the dot does not cross a line end).
    for at in 0..bytes.len() {
        if !bytes[at..].starts_with(b"VID_") || !hex_at(bytes, at + 4, 4) {
            continue;
        }
        let mut j = at + 8;
        while j < bytes.len() {
            if bytes[j] == b'\n' {
                break;
            }
            if bytes[j..].starts_with(b"PID_") && hex_at(bytes, j + 4, 4) {
                return format!(
                    "VID_{} PID_{}",
                    path[at + 4..at + 8].to_ascii_uppercase(),
                    path[j + 4..j + 8].to_ascii_uppercase()
                );
            }
            j += 1;
        }
    }
    // VID&xxxx_PID&xxxx: 4 to 8 hex digits for the vendor.
    for at in 0..bytes.len() {
        if !bytes[at..].starts_with(b"VID&") {
            continue;
        }
        let start = at + 4;
        let run = bytes[start..]
            .iter()
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        let after = start + run;
        if (4..=8).contains(&run)
            && bytes[after..].starts_with(b"_PID&")
            && hex_at(bytes, after + 5, 4)
        {
            return format!(
                "VID_{} PID_{}",
                path[start..after].to_ascii_uppercase(),
                path[after + 5..after + 9].to_ascii_uppercase()
            );
        }
    }
    String::new()
}

/// The maker from a device's instance id and the driver services of it and the devices
/// above it: "vjoy", "vigem" (an Xbox 360 pad on ViGEmBus) or "".
pub fn maker_of(instance_id: &str, services: &[String]) -> &'static str {
    let found: Vec<String> = services.iter().map(|s| s.to_lowercase()).collect();
    if found.iter().any(|s| s == MAKER_VJOY) {
        return MAKER_VJOY;
    }
    if found.iter().any(|s| s == "vigembus") && instance_id.to_uppercase().contains(XBOX_360_IDS) {
        return MAKER_VIGEM;
    }
    ""
}

/// A HID collection or a USB interface: part of a physical device.
pub fn is_part(instance_id: &str) -> bool {
    let upper = instance_id.to_uppercase();
    let (enumerator, rest) = upper.split_once('\\').unwrap_or((upper.as_str(), ""));
    let hardware_id = rest.split('\\').next().unwrap_or("");
    enumerator == "HID" || hardware_id.contains("&MI_")
}

/// The display state in a power setting change: Some(true) on or dimmed, Some(false) off,
/// None when it is another setting.
pub fn display_state_on(setting: &GUID, data: &[u8]) -> Option<bool> {
    if *setting != GUID_CONSOLE_DISPLAY_STATE {
        return None;
    }
    data.first().map(|b| *b != 0)
}

/// "input" for keyboard or mouse input that counts (S3), "own" for input Gremlin sent
/// itself (marked [`OWN_KEY_MARK`]), "" for anything else (Python `raw_input_kind`).
pub fn raw_input_kind(dw_type: u32, extra_information: u32) -> &'static str {
    if dw_type == RIM_TYPEMOUSE.0 || dw_type == RIM_TYPEKEYBOARD.0 {
        if u64::from(extra_information) == OWN_KEY_MARK as u64 {
            "own"
        } else {
            "input"
        }
    } else {
        ""
    }
}

/// A key down or a mouse button down (S30); key up, movement and the wheel are not.
pub fn raw_input_press(dw_type: u32, key_flags: u16, mouse_button_flags: u16) -> bool {
    if dw_type == RIM_TYPEKEYBOARD.0 {
        key_flags & RI_KEY_BREAK == 0
    } else if dw_type == RIM_TYPEMOUSE.0 {
        mouse_button_flags & RI_MOUSE_BUTTONS_DOWN != 0
    } else {
        false
    }
}

/// A mouse wheel turn (vertical or horizontal).
pub fn raw_input_wheel(dw_type: u32, mouse_button_flags: u16) -> bool {
    dw_type == RIM_TYPEMOUSE.0 && mouse_button_flags & RI_MOUSE_WHEELS != 0
}

/// What one WM_INPUT frame hands on (the window procedure's hand-off, Python `_window_proc`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawNote {
    /// Not counted, not remembered (a HID report with game controllers off, another type).
    Nothing,
    /// A game controller report: only remembered.
    Controller(u64),
    /// Keyboard or mouse input for [`InputClock::note_input`].
    Input {
        own: bool,
        source: Option<u64>,
        kind: &'static str,
        press: bool,
        wheel: bool,
    },
}

/// The hand-off of one raw input record (`controllers`: the game controller usages are on).
pub fn raw_input_note(raw: &RAWINPUT, controllers: bool) -> RawNote {
    let dw_type = raw.header.dwType;
    let source = raw.header.hDevice.0 as usize as u64;
    if dw_type == RIM_TYPEHID.0 {
        return if controllers {
            RawNote::Controller(source)
        } else {
            RawNote::Nothing
        };
    }
    // SAFETY: the type says which union member the system filled; both are plain integers.
    let (extra, key_flags, button_flags) = unsafe {
        if dw_type == RIM_TYPEMOUSE.0 {
            (
                raw.data.mouse.ulExtraInformation,
                0,
                raw.data.mouse.Anonymous.Anonymous.usButtonFlags,
            )
        } else {
            (
                raw.data.keyboard.ExtraInformation,
                raw.data.keyboard.Flags,
                0,
            )
        }
    };
    let kind = raw_input_kind(dw_type, extra);
    if kind.is_empty() {
        return RawNote::Nothing;
    }
    RawNote::Input {
        own: kind == "own",
        source: (source != 0).then_some(source),
        kind: if dw_type == RIM_TYPEMOUSE.0 {
            RESET_MOUSE
        } else {
            RESET_KEYBOARD
        },
        press: raw_input_press(dw_type, key_flags, button_flags),
        wheel: raw_input_wheel(dw_type, button_flags),
    }
}

/// The display state a WM_POWERBROADCAST carries: only PBT_POWERSETTINGCHANGE of the console
/// display state; dimmed counts as on.
pub fn power_broadcast_display(w_param: usize, setting: &POWERBROADCAST_SETTING) -> Option<bool> {
    if w_param != PBT_POWERSETTINGCHANGE {
        return None;
    }
    let data: &[u8] = if setting.DataLength == 0 {
        &[]
    } else {
        &setting.Data[..1]
    };
    display_state_on(&setting.PowerSetting, data)
}

/// The one power-off message: (window, message, wParam, lParam) to the listener's window;
/// Err when there is none (nothing is sent).
pub fn power_off_message(hwnd: usize) -> Result<(usize, u32, usize, isize), String> {
    if hwnd == 0 {
        return Err("no listener window to send the power-off to".into());
    }
    Ok((hwnd, WM_SYSCOMMAND, SC_MONITORPOWER, MONITOR_OFF))
}

/// 12 S11 / SSM-UAC-HOLD: the workstation is locked. The ordinary desktop ("Default") is
/// never locked. Any other input desktop, or one that cannot be opened (the secure desktop
/// shows both the lock screen and a User Account Control prompt), is locked only when the
/// session's own lock state says so; when that state can't be read, treat it as locked.
pub fn desktop_means_locked(
    desktop_name: Option<&str>,
    session_locked: impl FnOnce() -> Option<bool>,
) -> bool {
    if desktop_name.is_some_and(|n| n.eq_ignore_ascii_case("default")) {
        return false;
    }
    session_locked().unwrap_or(true)
}

/// The name of the desktop that receives input; None when it can't be opened or read.
fn input_desktop_name() -> Option<String> {
    // SAFETY: opens the input desktop with read access; closed below.
    let desktop =
        unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) }.ok()?;
    let mut name = [0u16; 256];
    let mut needed = 0u32;
    // SAFETY: `name` holds the bytes the call is told; `desktop` is open.
    let got = unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast::<c_void>()),
            std::mem::size_of_val(&name) as u32,
            Some(&mut needed),
        )
    };
    // SAFETY: `desktop` came from OpenInputDesktop and is closed once.
    let _ = unsafe { CloseDesktop(desktop) };
    got.ok()?;
    Some(from_wide(&name))
}

/// Whether this session is locked, from Windows' own session state (the lock screen, not a
/// User Account Control prompt); None when the state can't be read.
fn session_lock_state() -> Option<bool> {
    let mut buffer = PWSTR::null();
    let mut bytes = 0u32;
    // SAFETY: the call allocates `buffer` and reports its size; freed below.
    let asked = unsafe {
        WTSQuerySessionInformationW(
            Some(WTS_CURRENT_SERVER_HANDLE),
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut bytes,
        )
    };
    asked.ok()?;
    let locked = if (bytes as usize) >= std::mem::size_of::<WTSINFOEXW>() && !buffer.is_null() {
        // SAFETY: the buffer holds a WTSINFOEXW of at least that many bytes (checked above);
        // read unaligned in case the allocation is not aligned for it.
        let info = unsafe { std::ptr::read_unaligned(buffer.0.cast::<WTSINFOEXW>()) };
        if info.Level == 1 {
            // SAFETY: Level 1 means the Level1 member of the union is the one filled.
            let flags = unsafe { info.Data.WTSInfoExLevel1.SessionFlags };
            Some(flags == WTS_SESSIONSTATE_LOCK as i32)
        } else {
            None
        }
    } else {
        None
    };
    // SAFETY: `buffer` was allocated by the call above and is freed once.
    unsafe { WTSFreeMemory(buffer.0.cast::<c_void>()) };
    locked
}

/// SSM2: the window in front is the program's own (by process id; 0 = none in front).
pub fn foreground_is_own_pid(foreground_pid: u32, own_pid: u32) -> bool {
    foreground_pid != 0 && foreground_pid == own_pid
}

/// The screen saver runs: the one this program started still runs (Windows' flag stayed 0
/// while it ran), else Windows' flag.
pub fn screen_saver_runs(started_running: bool, windows_flag: impl FnOnce() -> bool) -> bool {
    started_running || windows_flag()
}

/// The physical device of a raw input device's path ("" when it has no path).
pub fn physical_id_of_path(path: &str, physical: impl FnOnce(&str) -> String) -> String {
    if path.is_empty() {
        return String::new();
    }
    physical(&instance_id_from_path(path))
}

/// The ConfigFlags device property (12 S34: a device counts as disabled while its
/// ConfigFlags disabled bit is set): the Windows SDK's CM_DRP_CONFIGFLAGS, 0x0B. Python
/// read 0x0A (CM_DRP_DRIVER) by mistake until 2026-12-11; both now read 0x0B.
pub const STATUS_FLAGS_PROPERTY: u32 = 0x0B;
const DN_HAS_PROBLEM: u32 = 0x0000_0400;
const CM_PROB_DISABLED: u32 = 22;
const CONFIGFLAG_DISABLED: u32 = 0x0000_0001;

/// Python `device_status`'s decision: not located or no status = "not present"; the
/// disabled problem or the disabled config flag (read: Some) = "disabled"; else "enabled".
pub fn status_of_devnode(status: Option<(u32, u32)>, config_flags: Option<u32>) -> &'static str {
    let Some((status, problem)) = status else {
        return NOT_PRESENT;
    };
    if status & DN_HAS_PROBLEM != 0 && problem == CM_PROB_DISABLED {
        return DISABLED;
    }
    if config_flags.is_some_and(|f| f & CONFIGFLAG_DISABLED != 0) {
        return DISABLED;
    }
    ENABLED
}

/// "enabled" | "disabled" | "not present" from Windows' configuration manager (no admin).
pub fn device_status(device_id: &str) -> String {
    let Some(node) = locate_devnode(device_id) else {
        return NOT_PRESENT.into();
    };
    let mut status = CM_DEVNODE_STATUS_FLAGS(0);
    let mut problem = CM_PROB(0);
    // SAFETY: both are valid out pointers; `node` came from CM_Locate_DevNodeW.
    let rc = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) };
    if rc.0 != 0 {
        return NOT_PRESENT.into();
    }
    let mut flags = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `flags` holds `size` bytes, which the call is told.
    let rc = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            STATUS_FLAGS_PROPERTY,
            None,
            Some((&mut flags as *mut u32).cast::<c_void>()),
            &mut size,
            0,
        )
    };
    status_of_devnode(Some((status.0, problem.0)), (rc.0 == 0).then_some(flags)).into()
}

/// Python `os.path.expandvars` on Windows (`ntpath.expandvars`): `%NAME%`, `$NAME`,
/// `${NAME}`, `%%` and `$$` for the sign itself, a single-quoted run left as it is; a
/// name that is not set stays as typed.
pub fn expand_vars(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let var = |name: &str| std::env::var(name).ok();
    let mut out = String::new();
    let mut i = 0;
    let find = |from: usize, c: char| chars[from..].iter().position(|x| *x == c).map(|p| p + from);
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\'' => match find(i + 1, '\'') {
                Some(end) => {
                    out.extend(&chars[i..=end]);
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '%' if next == Some('%') => {
                out.push('%');
                i += 1;
            }
            '%' => match find(i + 1, '%') {
                Some(end) => {
                    let name: String = chars[i + 1..end].iter().collect();
                    match var(&name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push('%');
                            out.push_str(&name);
                            out.push('%');
                        }
                    }
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '$' if next == Some('$') => {
                out.push('$');
                i += 1;
            }
            '$' if next == Some('{') => match find(i + 2, '}') {
                Some(end) => {
                    let name: String = chars[i + 2..end].iter().collect();
                    match var(&name) {
                        Some(v) => out.push_str(&v),
                        None => {
                            out.push_str("${");
                            out.push_str(&name);
                            out.push('}');
                        }
                    }
                    i = end;
                }
                None => {
                    out.extend(&chars[i..]);
                    i = chars.len() - 1;
                }
            },
            '$' => {
                let mut end = i + 1;
                while end < chars.len()
                    && (chars[end].is_ascii_alphanumeric() || "_-".contains(chars[end]))
                {
                    end += 1;
                }
                let name: String = chars[i + 1..end].iter().collect();
                match var(&name) {
                    Some(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('$');
                        out.push_str(&name);
                    }
                }
                i = end - 1;
            }
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn handle_of(handle: u64) -> HANDLE {
    HANDLE(handle as usize as *mut c_void)
}

// ------------------------------------------------------------------ registry (HKCU)

enum RegData {
    Text(String),
    Number(u32),
}

/// A value of `HKCU\Control Panel\Desktop`; None when it is missing or unreadable.
fn desktop_value(name: &str) -> Option<RegData> {
    let sub = wide(r"Control Panel\Desktop");
    let mut key = HKEY::default();
    // SAFETY: `sub` is a NUL-ended wide string that lives for the call; `key` is a valid out
    // pointer.
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub.as_ptr()),
            None,
            KEY_READ,
            &mut key,
        )
    };
    if rc.0 != 0 {
        return None;
    }
    let value = read_value(key, name);
    // SAFETY: `key` was opened above and is closed once.
    let _ = unsafe { RegCloseKey(key) };
    value
}

fn read_value(key: HKEY, name: &str) -> Option<RegData> {
    let wname = wide(name);
    let mut kind = REG_VALUE_TYPE(0);
    let mut size = 0u32;
    // SAFETY: asks for the type and size only; the out pointers are valid for the call.
    let rc = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if rc.0 != 0 || size == 0 || size > 1 << 20 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` holds `size` bytes, which the call is told.
    let rc = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(wname.as_ptr()),
            None,
            Some(&mut kind),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if rc.0 != 0 {
        return None;
    }
    buf.truncate(size as usize);
    if kind == REG_DWORD && buf.len() >= 4 {
        return Some(RegData::Number(u32::from_le_bytes([
            buf[0], buf[1], buf[2], buf[3],
        ])));
    }
    if kind == REG_SZ || kind == REG_EXPAND_SZ {
        let units: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        return Some(RegData::Text(from_wide(&units)));
    }
    None
}

/// Python `int(value)` for the timeout value: a number or text with a number in it;
/// anything else 0.
fn timeout_seconds(value: Option<RegData>) -> i64 {
    match value {
        Some(RegData::Number(n)) => i64::from(n),
        Some(RegData::Text(t)) => gremlin_core::pyfloat::python_int(&t).unwrap_or(0).max(0),
        None => 0,
    }
}

// ------------------------------------------------------------------ raw input devices

/// `GetRawInputDeviceInfoW(RIDI_DEVICENAME)`: the device's path, "" when none.
pub fn raw_device_path(handle: u64) -> String {
    let h = handle_of(handle);
    let mut size = 0u32;
    // SAFETY: a size query with no data pointer; `size` is a valid out pointer.
    let _ = unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_DEVICENAME, None, &mut size) };
    if size == 0 || size > 4096 {
        return String::new();
    }
    let mut buf = vec![0u16; size as usize + 1];
    // SAFETY: `buf` holds `size` + 1 characters, which RIDI_DEVICENAME counts in.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(h),
            RIDI_DEVICENAME,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
        )
    };
    if got == u32::MAX || got == 0 {
        return String::new();
    }
    from_wide(&buf)
}

/// `GetRawInputDeviceList`: (handle, "keyboard" | "mouse") of each keyboard and mouse part
/// (S28). A device plugged in between the two calls is retried (three tries).
pub fn raw_input_device_list() -> Result<Vec<(u64, String)>, String> {
    let item = std::mem::size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0u32;
    // SAFETY: a count query with no list pointer; `count` is a valid out pointer.
    let first = unsafe { GetRawInputDeviceList(None, &mut count, item) };
    if first == u32::MAX {
        return Err(windows::core::Error::from_thread().to_string());
    }
    for _ in 0..3 {
        let mut items = vec![RAWINPUTDEVICELIST::default(); count.max(1) as usize];
        count = items.len() as u32;
        // SAFETY: `items` holds `count` entries and `count` is a valid in/out pointer.
        let got = unsafe { GetRawInputDeviceList(Some(items.as_mut_ptr()), &mut count, item) };
        if got != u32::MAX {
            return Ok(items
                .iter()
                .take(got as usize)
                .filter(|d| !d.hDevice.is_invalid())
                .filter_map(|d| {
                    let kind = if d.dwType == RIM_TYPEKEYBOARD {
                        RESET_KEYBOARD
                    } else if d.dwType == RIM_TYPEMOUSE {
                        RESET_MOUSE
                    } else {
                        return None;
                    };
                    Some((d.hDevice.0 as usize as u64, kind.to_owned()))
                })
                .collect());
        }
        let error = windows::core::Error::from_thread();
        if error.code() != ERROR_INSUFFICIENT_BUFFER.to_hresult() {
            return Err(error.to_string());
        }
    }
    Err(windows::core::Error::from(ERROR_INSUFFICIENT_BUFFER).to_string())
}

/// The product string the device reports, opened with no access rights.
fn hid_product(path: &str) -> String {
    let wpath = wide(path);
    // SAFETY: `wpath` is a NUL-ended wide string that lives for the call; no access rights
    // are asked and nothing is written to the device.
    let opened = unsafe {
        CreateFileW(
            PCWSTR(wpath.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    let Ok(handle) = opened else {
        return String::new();
    };
    if handle == INVALID_HANDLE_VALUE {
        return String::new();
    }
    let mut buf = [0u16; 127];
    // SAFETY: `buf` is 127 characters and the call is told its size in bytes.
    let ok = unsafe {
        HidD_GetProductString(
            handle,
            buf.as_mut_ptr().cast::<c_void>(),
            std::mem::size_of_val(&buf) as u32,
        )
    };
    // SAFETY: `handle` came from CreateFileW and is closed once.
    let _ = unsafe { CloseHandle(handle) };
    if ok {
        from_wide(&buf).trim().to_owned()
    } else {
        String::new()
    }
}

fn locate_devnode(instance_id: &str) -> Option<u32> {
    let wid = wide(instance_id);
    let mut node = 0u32;
    // SAFETY: `wid` is a NUL-ended wide string; `node` is a valid out pointer.
    let rc =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(wid.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    (rc.0 == 0).then_some(node)
}

fn parent_node(node: u32) -> Option<u32> {
    let mut parent = 0u32;
    // SAFETY: `parent` is a valid out pointer.
    let rc = unsafe { CM_Get_Parent(&mut parent, node, 0) };
    (rc.0 == 0).then_some(parent)
}

fn device_id_of(node: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: `buf` is a valid buffer; the call takes its length from the slice.
    let rc = unsafe { CM_Get_Device_IDW(node, &mut buf, 0) };
    (rc.0 == 0).then(|| from_wide(&buf))
}

/// A string property of the device's node (DEVPKEY), "" when missing or not a string.
fn bus_desc(node: u32) -> String {
    let mut kind = DEVPROPTYPE(0);
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` holds `size` bytes, which the call is told; the key outlives the call.
    let rc = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &BUS_REPORTED_DESC,
            &mut kind,
            Some(buf.as_mut_ptr().cast::<u8>()),
            &mut size,
            0,
        )
    };
    if rc.0 != 0 || kind.0 != DEVPROP_TYPE_STRING {
        return String::new();
    }
    from_wide(&buf).trim().to_owned()
}

/// A registry property of the device's node (CM_DRP_*), "" when missing.
fn registry_property(node: u32, property: u32) -> String {
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` holds `size` bytes, which the call is told.
    let rc = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            property,
            None,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
            0,
        )
    };
    if rc.0 != 0 {
        return String::new();
    }
    from_wide(&buf).trim().to_owned()
}

fn is_generic(name: &str) -> bool {
    GENERIC_DESC.contains(&name.to_lowercase().as_str())
}

/// (name, generic): the bus-reported name of the device or its parent, else its friendly
/// name or description.
fn devnode_name(instance_id: &str) -> (String, bool) {
    let Some(node) = locate_devnode(instance_id) else {
        return (String::new(), false);
    };
    let mut nodes = vec![node];
    if let Some(parent) = parent_node(node) {
        nodes.push(parent);
    }
    for devinst in nodes {
        let name = bus_desc(devinst);
        if !name.is_empty() && !is_generic(&name) {
            return (name, false);
        }
    }
    let mut name = registry_property(node, CM_DRP_FRIENDLYNAME);
    if name.is_empty() {
        name = registry_property(node, CM_DRP_DEVICEDESC);
    }
    let generic = name.is_empty() || is_generic(&name);
    (name, generic)
}

/// A raw input device's name for people ("" when none is found).
pub fn device_name_of(handle: u64) -> String {
    let path = raw_device_path(handle);
    if path.is_empty() {
        return String::new();
    }
    if path.to_uppercase().contains("HID#") {
        let name = hid_product(&path);
        if !name.is_empty() {
            return name;
        }
    }
    let instance = instance_id_from_path(&path);
    let (name, generic) = devnode_name(&instance);
    let vid_pid = vid_pid_text(&path);
    if !name.is_empty() && !generic {
        return name;
    }
    if !name.is_empty() && !vid_pid.is_empty() {
        return format!("{name} ({vid_pid})");
    }
    if !name.is_empty() {
        return name;
    }
    if !vid_pid.is_empty() {
        return vid_pid;
    }
    instance
}

/// The physical device a device belongs to (S3): the first device above it that is neither
/// a HID collection nor a USB interface, as an upper-case instance id; "" when Windows
/// doesn't know it.
pub fn physical_device(instance_id: &str) -> String {
    if instance_id.is_empty() {
        return String::new();
    }
    let Some(mut node) = locate_devnode(instance_id) else {
        return String::new();
    };
    let mut current = instance_id.to_uppercase();
    for _ in 0..8 {
        if !is_part(&current) {
            return current;
        }
        let Some(parent) = parent_node(node) else {
            return current;
        };
        let Some(id) = device_id_of(parent) else {
            return current;
        };
        node = parent;
        current = id.to_uppercase();
    }
    current
}

/// MAKER_VJOY, MAKER_VIGEM or "": read from the device tree only, never by opening the
/// device.
pub fn device_maker(instance_id: &str) -> &'static str {
    if instance_id.is_empty() {
        return "";
    }
    let Some(mut node) = locate_devnode(instance_id) else {
        return "";
    };
    let mut services = Vec::new();
    for _ in 0..8 {
        let mut buf = [0u16; 256];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: `buf` holds `size` bytes, which the call is told.
        let rc = unsafe {
            CM_Get_DevNode_Registry_PropertyW(
                node,
                CM_DRP_SERVICE,
                None,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                &mut size,
                0,
            )
        };
        if rc.0 == 0 {
            services.push(from_wide(&buf).trim().to_owned());
        }
        match parent_node(node) {
            Some(parent) => node = parent,
            None => break,
        }
    }
    maker_of(instance_id, &services)
}

/// The one input report id of a raw input HID device, 0 when it has none or several. From
/// raw input's preparsed data: the device is never opened (vJoy gives device N report id N).
pub fn hid_report_id(handle: u64) -> u8 {
    let h = handle_of(handle);
    let mut size = 0u32;
    // SAFETY: a size query with no data pointer; `size` is a valid out pointer.
    let _ = unsafe { GetRawInputDeviceInfoW(Some(h), RIDI_PREPARSEDDATA, None, &mut size) };
    if size == 0 || size > 1 << 20 {
        return 0;
    }
    // u64 elements: the preparsed data wants 8-byte alignment.
    let mut data = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: `data` holds at least `size` bytes.
    let got = unsafe {
        GetRawInputDeviceInfoW(
            Some(h),
            RIDI_PREPARSEDDATA,
            Some(data.as_mut_ptr().cast::<c_void>()),
            &mut size,
        )
    };
    if got == 0 || got == u32::MAX {
        return 0;
    }
    let preparsed = PHIDP_PREPARSED_DATA(data.as_mut_ptr() as isize);
    let mut caps = HIDP_CAPS::default();
    // SAFETY: `preparsed` points at the preparsed data just read; `caps` is a valid out struct.
    if unsafe { HidP_GetCaps(preparsed, &mut caps) }.0 != HIDP_STATUS_SUCCESS {
        return 0;
    }
    let mut ids: Vec<u8> = Vec::new();
    if caps.NumberInputButtonCaps > 0 {
        let mut n = caps.NumberInputButtonCaps;
        let mut list = vec![HIDP_BUTTON_CAPS::default(); usize::from(n)];
        // SAFETY: `list` holds `n` entries, which the call is told; `preparsed` as above.
        let rc = unsafe { HidP_GetButtonCaps(HidP_Input, list.as_mut_ptr(), &mut n, preparsed) };
        if rc.0 == HIDP_STATUS_SUCCESS {
            ids.extend(list.iter().take(usize::from(n)).map(|c| c.ReportID));
        }
    }
    if caps.NumberInputValueCaps > 0 {
        let mut n = caps.NumberInputValueCaps;
        let mut list = vec![HIDP_VALUE_CAPS::default(); usize::from(n)];
        // SAFETY: `list` holds `n` entries, which the call is told; `preparsed` as above.
        let rc = unsafe { HidP_GetValueCaps(HidP_Input, list.as_mut_ptr(), &mut n, preparsed) };
        if rc.0 == HIDP_STATUS_SUCCESS {
            ids.extend(list.iter().take(usize::from(n)).map(|c| c.ReportID));
        }
    }
    ids.sort_unstable();
    ids.dedup();
    match ids.as_slice() {
        [one] if *one != 0 => *one,
        _ => 0,
    }
}

// ------------------------------------------------------------------ foreground

fn foreground_pid() -> u32 {
    // SAFETY: no arguments; a null window means none is in front.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return 0;
    }
    let mut pid = 0u32;
    // SAFETY: `hwnd` came from GetForegroundWindow; `pid` is a valid out pointer.
    let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn foreground_program_name() -> String {
    let pid = foreground_pid();
    if pid == 0 {
        return String::new();
    }
    // SAFETY: a query-only open; the handle is closed below.
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
    else {
        return String::new();
    };
    let mut buf = [0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` holds `size` characters, which the call is told.
    let got = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    };
    // SAFETY: `process` came from OpenProcess and is closed once.
    let _ = unsafe { CloseHandle(process) };
    if got.is_err() {
        return String::new();
    }
    let full = from_wide(&buf[..size as usize]);
    full.rsplit(['\\', '/']).next().unwrap_or("").to_owned()
}

fn spi_screen_saver_running() -> bool {
    let mut running = 0i32;
    // SAFETY: SPI_GETSCREENSAVERRUNNING writes one BOOL to `running`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENSAVERRUNNING,
            0,
            Some((&mut running as *mut i32).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && running != 0
}

// ------------------------------------------------------------------ WindowsApi

/// The real [`WindowsApi`].
#[derive(Default)]
pub struct WinApi {
    /// The screen saver this program started, kept to tell whether it still runs.
    saver: Mutex<Option<Child>>,
}

impl WinApi {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WindowsApi for WinApi {
    fn screen_saver_path(&self) -> Result<String, String> {
        Ok(match desktop_value("SCRNSAVE.EXE") {
            Some(RegData::Text(t)) => expand_vars(&t).trim().to_owned(),
            _ => String::new(),
        })
    }

    fn screen_saver_wait_s(&self) -> Result<i64, String> {
        if self.screen_saver_path()?.is_empty() {
            return Ok(0);
        }
        Ok(timeout_seconds(desktop_value("ScreenSaveTimeOut")))
    }

    fn display_off_wait_s(&self) -> Result<i64, String> {
        let mut scheme: *mut GUID = std::ptr::null_mut();
        // SAFETY: `scheme` is a valid out pointer; Windows allocates the GUID, freed below.
        if unsafe { PowerGetActiveScheme(None, &mut scheme) }.0 != 0 || scheme.is_null() {
            return Ok(0);
        }
        let mut power = SYSTEM_POWER_STATUS::default();
        // SAFETY: `power` is a valid out struct.
        let on_battery =
            unsafe { GetSystemPowerStatus(&mut power) }.is_ok() && power.ACLineStatus == 0;
        let mut value = 0u32;
        // SAFETY: `scheme` is the GUID PowerGetActiveScheme returned; the other GUIDs and
        // `value` live for the call.
        let rc = unsafe {
            if on_battery {
                PowerReadDCValueIndex(
                    None,
                    Some(scheme),
                    Some(&GUID_VIDEO_SUBGROUP),
                    Some(&GUID_VIDEO_IDLE),
                    &mut value,
                )
            } else {
                PowerReadACValueIndex(
                    None,
                    Some(scheme),
                    Some(&GUID_VIDEO_SUBGROUP),
                    Some(&GUID_VIDEO_IDLE),
                    &mut value,
                )
                .0
            }
        };
        // SAFETY: `scheme` was allocated by PowerGetActiveScheme with LocalAlloc and is freed once.
        let _ = unsafe { windows::Win32::Foundation::LocalFree(Some(HLOCAL(scheme.cast()))) };
        Ok(if rc == 0 { i64::from(value) } else { 0 })
    }

    fn windows_idle_s(&self) -> f64 {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: `info` is a valid LASTINPUTINFO with its size set.
        if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
            return 0.0;
        }
        // SAFETY: no arguments.
        let now = unsafe { GetTickCount() };
        f64::from(now.wrapping_sub(info.dwTime)) / 1000.0
    }

    fn display_required(&self) -> bool {
        let mut state = 0u32;
        // SAFETY: `state` is a 4-byte output buffer, which the call is told.
        let status = unsafe {
            CallNtPowerInformation(
                POWER_INFORMATION_LEVEL(SYSTEM_EXECUTION_STATE),
                None,
                0,
                Some((&mut state as *mut u32).cast::<c_void>()),
                std::mem::size_of::<u32>() as u32,
            )
        };
        status.0 == 0 && state & ES_DISPLAY_REQUIRED != 0
    }

    fn screen_saver_running(&self) -> bool {
        let started = {
            let mut saver = lock(&self.saver);
            let runs = matches!(saver.as_mut().map(Child::try_wait), Some(Ok(None)));
            if !runs {
                *saver = None;
            }
            runs
        };
        screen_saver_runs(started, spi_screen_saver_running)
    }

    fn foreground_is_own(&self) -> bool {
        foreground_is_own_pid(foreground_pid(), std::process::id())
    }

    fn fullscreen_busy(&self) -> bool {
        // SAFETY: no arguments.
        match unsafe { SHQueryUserNotificationState() } {
            Ok(state) => QUNS_FULLSCREEN.contains(&state.0),
            Err(_) => false,
        }
    }

    fn locked(&self) -> bool {
        desktop_means_locked(input_desktop_name().as_deref(), session_lock_state)
    }

    fn start_screen_saver(&self, path: &str) -> Result<bool, String> {
        if gremlin_core::real_mode::refused() {
            return Err(gremlin_core::real_mode::REFUSED_TEXT.into());
        }
        match Command::new(path).arg("/s").spawn() {
            Ok(child) => {
                *lock(&self.saver) = Some(child);
                Ok(true)
            }
            Err(e) => {
                log::error!(target: "system", "Screen Saver Mode: could not start {path}: {e}");
                Ok(false)
            }
        }
    }

    /// ONE request, posted to the listener's own hidden window, whose thread hands it to
    /// Windows. Not a broadcast: that reaches every window of every program (found on the
    /// user's PC 2026-11-15).
    fn power_off_displays(&self) -> Result<(), String> {
        if gremlin_core::real_mode::refused() {
            return Err(gremlin_core::real_mode::REFUSED_TEXT.into());
        }
        let (hwnd, msg, w, l) = power_off_message(POWER_WINDOW.load(Ordering::SeqCst))?;
        // SAFETY: posting to a window that may be gone only makes the call fail.
        unsafe { PostMessageW(Some(HWND(hwnd as *mut c_void)), msg, WPARAM(w), LPARAM(l)) }
            .map_err(|e| e.to_string())
    }

    fn foreground_program(&self) -> String {
        foreground_program_name()
    }

    fn device_name(&self, handle: u64) -> String {
        device_name_of(handle)
    }

    fn device_part(&self, handle: u64) -> String {
        device_part_of_path(&raw_device_path(handle))
    }

    fn device_output(&self, handle: u64) -> (String, u32) {
        let path = raw_device_path(handle);
        if path.is_empty() {
            return (String::new(), 0);
        }
        let maker = device_maker(&instance_id_from_path(&path));
        if maker == MAKER_VJOY {
            return (maker.into(), u32::from(hid_report_id(handle)));
        }
        (maker.into(), 0)
    }

    fn device_physical_id(&self, handle: u64) -> String {
        physical_id_of_path(&raw_device_path(handle), physical_device)
    }

    fn raw_input_parts(&self) -> Result<Vec<(u64, String)>, String> {
        raw_input_device_list()
    }

    fn device_path(&self, handle: u64) -> String {
        raw_device_path(handle)
    }
}

// ------------------------------------------------------------------ the listener

/// Called on the listener thread with each display state (true on).
pub type DisplayStateHandler = Arc<dyn Fn(bool) + Send + Sync>;
/// Called on the listener thread when a timer fires; seconds still to wait, None when done.
pub type TimerHandler = Arc<dyn Fn() -> Option<f64> + Send + Sync>;

#[derive(Default)]
struct Handlers {
    display_state: Option<DisplayStateHandler>,
    retry: Option<TimerHandler>,
    poll: Option<TimerHandler>,
}

struct Shared {
    input: Arc<InputClock>,
    running: AtomicBool,
    registered: AtomicBool,
    /// The window handle while it exists, 0 = none.
    hwnd: AtomicUsize,
    thread_id: AtomicU32,
    controllers: AtomicBool,
    ready: Event,
    error: Mutex<String>,
    notify_error: Mutex<String>,
    handlers: Mutex<Handlers>,
}

thread_local! {
    /// The listener thread's own state, read by the window procedure (it runs on this thread).
    static CURRENT: RefCell<Option<Arc<Shared>>> = const { RefCell::new(None) };
}

impl Shared {
    fn hwnd(&self) -> Option<HWND> {
        match self.hwnd.load(Ordering::SeqCst) {
            0 => None,
            h => Some(HWND(h as *mut c_void)),
        }
    }

    fn on_listener_thread(&self) -> bool {
        // SAFETY: no arguments.
        self.thread_id.load(Ordering::SeqCst) == unsafe { GetCurrentThreadId() }
    }

    fn set_error(&self, text: String) {
        *lock(&self.error) = text;
    }
}

fn post_quit(thread_id: u32) {
    if thread_id != 0 {
        // SAFETY: PostThreadMessageW takes plain values; a dead thread id only makes it fail.
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

fn timer_ms(delay_s: f64) -> u32 {
    ((delay_s * 1000.0) as i64 + 1).clamp(10, i64::from(u32::MAX)) as u32
}

fn device(usage: u16, flags: RAWINPUTDEVICE_FLAGS, target: Option<HWND>) -> RAWINPUTDEVICE {
    RAWINPUTDEVICE {
        usUsagePage: USAGE_PAGE_GENERIC,
        usUsage: usage,
        dwFlags: flags,
        hwndTarget: target.unwrap_or_default(),
    }
}

/// Listener thread: registers or removes the game controller usages.
fn set_controllers(shared: &Shared, on: bool) {
    if on == shared.controllers.load(Ordering::SeqCst) {
        return;
    }
    let hwnd = if on { shared.hwnd() } else { None };
    let flags = if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE };
    let devices: Vec<RAWINPUTDEVICE> = USAGES_CONTROLLER
        .iter()
        .map(|u| device(*u, flags, hwnd))
        .collect();
    // SAFETY: `devices` is a valid array and the size passed is one element's.
    let done =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    match done {
        Ok(()) => {
            shared.controllers.store(on, Ordering::SeqCst);
            if !on {
                shared.input.controllers_off();
            }
        }
        Err(e) => log::warn!(
            target: "system",
            "Screen Saver Mode: game controller input not {} ({e})",
            if on { "registered" } else { "removed" }
        ),
    }
}

fn raw_input(shared: &Shared, l_param: LPARAM) {
    // SAFETY: zeroed RAWINPUT is a valid all-zero record.
    let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
    let header = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let handle = HRAWINPUT(l_param.0 as *mut c_void);
    // SAFETY: `raw` holds `size` bytes, which the call is told; `handle` is the message's.
    let mut got = unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            Some((&mut raw as *mut RAWINPUT).cast::<c_void>()),
            &mut size,
            header,
        )
    };
    if got == u32::MAX && shared.controllers.load(Ordering::SeqCst) {
        // A game controller report is larger than RAWINPUT: its header is enough.
        size = header;
        // SAFETY: as above, with the header's size.
        got = unsafe {
            GetRawInputData(
                handle,
                RID_HEADER,
                Some((&mut raw.header as *mut RAWINPUTHEADER).cast::<c_void>()),
                &mut size,
                header,
            )
        };
    }
    if got == u32::MAX || got == 0 {
        return;
    }
    match raw_input_note(&raw, shared.controllers.load(Ordering::SeqCst)) {
        RawNote::Nothing => {}
        // Only remembered, never counted (no per-report trace).
        RawNote::Controller(source) => shared.input.note_controller(source),
        RawNote::Input {
            own,
            source,
            kind,
            press,
            wheel,
        } => shared.input.note_input(own, source, kind, press, wheel),
    }
}

fn run_timer(shared: &Shared, hwnd: HWND, id: usize, which: fn(&Handlers) -> Option<TimerHandler>) {
    // The timer is one-shot: killed here (this thread owns the window), armed again only
    // when the handler wants more time.
    // SAFETY: `hwnd` is this thread's window; a timer that is not there only fails.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
    let handler = which(&lock(&shared.handlers));
    let again = handler.and_then(|h| h());
    if let Some(delay) = again {
        // SAFETY: as above.
        let _ = unsafe { SetTimer(Some(hwnd), id, timer_ms(delay), None) };
    }
}

fn dispatch(
    shared: &Shared,
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> Option<LRESULT> {
    match msg {
        WM_INPUT => {
            raw_input(shared, l_param);
            None
        }
        WM_TIMER if w_param.0 == RETRY_TIMER_ID => {
            run_timer(shared, hwnd, RETRY_TIMER_ID, |h| h.retry.clone());
            Some(LRESULT(0))
        }
        WM_TIMER if w_param.0 == POLL_TIMER_ID => {
            run_timer(shared, hwnd, POLL_TIMER_ID, |h| h.poll.clone());
            Some(LRESULT(0))
        }
        WM_WATCH_CONTROLLERS => {
            set_controllers(shared, w_param.0 != 0);
            Some(LRESULT(0))
        }
        WM_ARM_POLL => {
            // SAFETY: this thread's own window.
            let _ = unsafe { SetTimer(Some(hwnd), POLL_TIMER_ID, w_param.0.max(10) as u32, None) };
            Some(LRESULT(0))
        }
        WM_ARM_RETRY => {
            // SAFETY: this thread's own window.
            let _ = unsafe { SetTimer(Some(hwnd), RETRY_TIMER_ID, w_param.0.max(10) as u32, None) };
            Some(LRESULT(0))
        }
        WM_POWERBROADCAST if w_param.0 == PBT_POWERSETTINGCHANGE => {
            if l_param.0 != 0 {
                // SAFETY: for PBT_POWERSETTINGCHANGE Windows passes a POWERBROADCAST_SETTING
                // that stays valid during the message; its data is read within DataLength.
                let on = unsafe {
                    power_broadcast_display(
                        w_param.0,
                        &*(l_param.0 as *const POWERBROADCAST_SETTING),
                    )
                };
                let handler = lock(&shared.handlers).display_state.clone();
                if let (Some(on), Some(handler)) = (on, handler) {
                    handler(on);
                }
            }
            None
        }
        _ => None,
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let shared = CURRENT.with(|c| c.borrow().clone());
    if let Some(shared) = shared {
        let handled = catch_unwind(AssertUnwindSafe(|| {
            dispatch(&shared, hwnd, msg, w_param, l_param)
        }));
        match handled {
            Ok(Some(result)) => return result,
            Ok(None) => {}
            Err(_) => {
                log::error!(target: "system", "Screen Saver Mode: window message {msg:#x} failed")
            }
        }
    }
    // SAFETY: the window procedure's own arguments, passed on unchanged.
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

/// The listener thread: a hidden top-level window (RIDEV_INPUTSINK needs one, not a
/// message-only window), raw input for keyboard and mouse, the display-state notification,
/// then the message loop until WM_QUIT.
fn listen(shared: Arc<Shared>) {
    CURRENT.with(|c| *c.borrow_mut() = Some(Arc::clone(&shared)));
    let mut msg = MSG::default();
    // SAFETY: PeekMessageW only creates this thread's message queue so that
    // PostThreadMessageW from `stop` cannot be lost; `msg` is a valid MSG.
    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: no arguments.
    shared
        .thread_id
        .store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let (hwnd, notify, class_made, instance) = open_window(&shared);
    if let Some(hwnd) = hwnd {
        if shared.registered.load(Ordering::SeqCst) {
            while shared.running.load(Ordering::SeqCst) {
                // SAFETY: `msg` is a valid MSG owned by this thread.
                let got = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                if got.0 <= 0 {
                    break;
                }
                // SAFETY: `msg` was filled by GetMessageW.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        close_window(&shared, hwnd, notify, class_made, instance);
    } else if class_made {
        let name = wide(CLASS_NAME);
        // SAFETY: the class this thread registered above.
        let _ = unsafe { UnregisterClassW(PCWSTR(name.as_ptr()), instance) };
    }
    shared.registered.store(false, Ordering::SeqCst);
    shared.thread_id.store(0, Ordering::SeqCst);
    shared.ready.set();
    CURRENT.with(|c| *c.borrow_mut() = None);
}

type Opened = (
    Option<HWND>,
    Option<HPOWERNOTIFY>,
    bool,
    Option<windows::Win32::Foundation::HINSTANCE>,
);

/// Registers the class, makes the window and raw input; on success sets `registered`.
fn open_window(shared: &Shared) -> Opened {
    // SAFETY: no arguments; the module handle of this program.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }
        .ok()
        .map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
    let name = wide(CLASS_NAME);
    let class = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(window_proc),
        hInstance: instance.unwrap_or_default(),
        lpszClassName: PCWSTR(name.as_ptr()),
        ..Default::default()
    };
    // SAFETY: `class` is a valid WNDCLASSEXW; the name outlives the call.
    let class_made = unsafe { RegisterClassExW(&class) } != 0;
    if !class_made {
        let code = windows::core::Error::from_thread().code().0 as u32 & 0xFFFF;
        if code != ERROR_CLASS_ALREADY_EXISTS {
            shared.set_error(format!(
                "window class not registered (Windows error {code})"
            ));
            return (None, None, false, instance);
        }
    }
    // SAFETY: a hidden top-level window of the class above, owned by this thread.
    let made = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(name.as_ptr()),
            PCWSTR(wide("").as_ptr()),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            instance,
            None,
        )
    };
    let hwnd = match made {
        Ok(h) => h,
        Err(e) => {
            shared.set_error(format!("input window not made ({e})"));
            return (None, None, class_made, instance);
        }
    };
    let devices = [
        device(USAGE_MOUSE, RIDEV_INPUTSINK, Some(hwnd)),
        device(USAGE_KEYBOARD, RIDEV_INPUTSINK, Some(hwnd)),
    ];
    // SAFETY: `devices` is a valid array and the size passed is one element's.
    let registered =
        unsafe { RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    if let Err(e) = registered {
        shared.set_error(format!("raw input not registered ({e})"));
        return (Some(hwnd), None, class_made, instance);
    }
    // Windows' display state, for keeping the displays off (S6). Without it the timers still
    // work; the reason is reported.
    *lock(&shared.notify_error) = String::new();
    // SAFETY: the window is this thread's; the GUID lives for the call.
    let notify = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_CONSOLE_DISPLAY_STATE,
            REGISTER_NOTIFICATION_FLAGS(0),
        )
    };
    let notify = match notify {
        Ok(n) => Some(n),
        Err(e) => {
            *lock(&shared.notify_error) =
                format!("display state notification not registered ({e})");
            None
        }
    };
    POWER_WINDOW.store(hwnd.0 as usize, Ordering::SeqCst);
    shared.hwnd.store(hwnd.0 as usize, Ordering::SeqCst);
    shared.registered.store(true, Ordering::SeqCst);
    shared.ready.set();
    (Some(hwnd), notify, class_made, instance)
}

fn close_window(
    shared: &Shared,
    hwnd: HWND,
    notify: Option<HPOWERNOTIFY>,
    class_made: bool,
    instance: Option<windows::Win32::Foundation::HINSTANCE>,
) {
    let _ = POWER_WINDOW.compare_exchange(hwnd.0 as usize, 0, Ordering::SeqCst, Ordering::SeqCst);
    set_controllers(shared, false);
    shared.controllers.store(false, Ordering::SeqCst);
    shared.hwnd.store(0, Ordering::SeqCst);
    shared.registered.store(false, Ordering::SeqCst);
    shared.ready.set();
    if let Some(n) = notify {
        // SAFETY: `n` was returned by RegisterPowerSettingNotification and is released once.
        let _ = unsafe { UnregisterPowerSettingNotification(n) };
    }
    let remove = [
        device(USAGE_MOUSE, RIDEV_REMOVE, None),
        device(USAGE_KEYBOARD, RIDEV_REMOVE, None),
    ];
    // SAFETY: a valid array; the size passed is one element's.
    let _ =
        unsafe { RegisterRawInputDevices(&remove, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
    // SAFETY: the window this thread made, destroyed once on its own thread.
    let _ = unsafe { DestroyWindow(hwnd) };
    if class_made {
        let name = wide(CLASS_NAME);
        // SAFETY: the class this thread registered.
        let _ = unsafe { UnregisterClassW(PCWSTR(name.as_ptr()), instance) };
    }
}

/// The real [`Listener`] (Python `InputClock`'s window thread).
pub struct RawListener {
    shared: Arc<Shared>,
    hooks: bool,
    thread: Mutex<Option<ThreadHandle>>,
}

impl RawListener {
    /// `input` is the clock the window procedure feeds; `hooks_enabled` false (tests) makes
    /// [`Listener::start`] fail without registering anything.
    pub fn new(input: Arc<InputClock>, hooks_enabled: bool) -> Self {
        Self {
            shared: Arc::new(Shared {
                input,
                running: AtomicBool::new(false),
                registered: AtomicBool::new(false),
                hwnd: AtomicUsize::new(0),
                thread_id: AtomicU32::new(0),
                controllers: AtomicBool::new(false),
                ready: Event::new(),
                error: Mutex::new(String::new()),
                notify_error: Mutex::new(String::new()),
                handlers: Mutex::new(Handlers::default()),
            }),
            hooks: hooks_enabled,
            thread: Mutex::new(None),
        }
    }

    /// The handlers the window thread calls: the display state (`ScreenSaverMode::
    /// on_display_state`), the keep-off re-send timer (`on_retry_timer`) and the device wait
    /// poll timer (`on_power_wait_timer`).
    pub fn set_handlers(
        &self,
        display_state: Option<DisplayStateHandler>,
        retry: Option<TimerHandler>,
        poll: Option<TimerHandler>,
    ) {
        *lock(&self.shared.handlers) = Handlers {
            display_state,
            retry,
            poll,
        };
    }

    fn arm(&self, id: usize, post: u32, delay_s: f64) -> bool {
        let Some(hwnd) = self.shared.hwnd() else {
            return false;
        };
        let ms = timer_ms(delay_s);
        if self.shared.on_listener_thread() {
            // SAFETY: SetTimer on the window's own thread.
            return unsafe { SetTimer(Some(hwnd), id, ms, None) } != 0;
        }
        // SAFETY: posting to a window that may be gone only makes the call fail.
        unsafe { PostMessageW(Some(hwnd), post, WPARAM(ms as usize), LPARAM(0)) }.is_ok()
    }
}

impl Listener for RawListener {
    fn start(&self) -> Result<(), String> {
        let mut thread = lock(&self.thread);
        if self.shared.running.load(Ordering::SeqCst) {
            return if self.listening_now(&thread) {
                Ok(())
            } else {
                Err("not listening".into())
            };
        }
        self.shared.set_error(String::new());
        // Tests turn the hooks off: no raw input is registered on their PC.
        if !self.hooks {
            return Err("input hooks are off".into());
        }
        if gremlin_core::real_mode::refused() {
            return Err(gremlin_core::real_mode::REFUSED_TEXT.into());
        }
        self.shared.running.store(true, Ordering::SeqCst);
        self.shared.registered.store(false, Ordering::SeqCst);
        self.shared.ready.clear();
        let stop_shared = Arc::clone(&self.shared);
        let stop: StopFn = Box::new(move || {
            stop_shared.running.store(false, Ordering::SeqCst);
            post_quit(stop_shared.thread_id.load(Ordering::SeqCst));
        });
        let run_shared = Arc::clone(&self.shared);
        let started = threads::start(THREAD_NAME, move || listen(run_shared), Some(stop));
        let handle = match started {
            Ok(h) => h,
            Err(e) => {
                self.shared.running.store(false, Ordering::SeqCst);
                return Err(e.to_string());
            }
        };
        *thread = Some(handle);
        drop(thread);
        self.shared.ready.wait_timeout(START_WAIT);
        if !self.shared.registered.load(Ordering::SeqCst) {
            let mut reason = lock(&self.shared.error).clone();
            if reason.is_empty() {
                reason = format!("no answer within {} s", START_WAIT.as_secs());
            }
            self.stop();
            return Err(reason);
        }
        Ok(())
    }

    /// Bounded: WM_QUIT is posted again until the thread ends (one posted before the thread
    /// had its message queue would be lost), for at most [`STOP_WAIT`].
    fn stop(&self) {
        let handle = lock(&self.thread).take();
        self.shared.running.store(false, Ordering::SeqCst);
        let Some(handle) = handle else { return };
        let slice = Duration::from_millis(50);
        let mut waited = Duration::ZERO;
        while handle.is_alive() && waited < STOP_WAIT {
            post_quit(self.shared.thread_id.load(Ordering::SeqCst));
            if handle.wait(slice) {
                break;
            }
            waited += slice;
        }
        if handle.is_alive() {
            log::warn!(target: "system", "{} did not stop", handle.name());
        }
        self.shared.registered.store(false, Ordering::SeqCst);
    }

    fn listening(&self) -> bool {
        let thread = lock(&self.thread);
        self.listening_now(&thread)
    }

    fn hooks_enabled(&self) -> bool {
        self.hooks
    }

    fn notify_error(&self) -> String {
        lock(&self.shared.notify_error).clone()
    }

    fn arm_timer(&self, delay_s: f64) -> bool {
        self.arm(RETRY_TIMER_ID, WM_ARM_RETRY, delay_s)
    }

    fn arm_poll_timer(&self, delay_s: f64) -> bool {
        self.arm(POLL_TIMER_ID, WM_ARM_POLL, delay_s)
    }

    /// Hears game controller reports (on) or stops (off), only to name the last input before
    /// a wake. Any thread: from another thread it posts to the listener, which registers.
    fn watch_controllers(&self, on: bool) -> bool {
        let Some(hwnd) = self.shared.hwnd() else {
            return false;
        };
        if self.shared.on_listener_thread() {
            set_controllers(&self.shared, on);
            return true;
        }
        // SAFETY: posting to a window that may be gone only makes the call fail.
        unsafe {
            PostMessageW(
                Some(hwnd),
                WM_WATCH_CONTROLLERS,
                WPARAM(usize::from(on)),
                LPARAM(0),
            )
        }
        .is_ok()
    }
}

impl RawListener {
    fn listening_now(&self, thread: &Option<ThreadHandle>) -> bool {
        self.shared.running.load(Ordering::SeqCst)
            && self.shared.registered.load(Ordering::SeqCst)
            && thread.as_ref().is_some_and(ThreadHandle::is_alive)
    }
}

// ------------------------------------------------------------------ the Device Helper seams

/// The launched helper (Python `_ElevatedProcess`); the handle is closed once.
struct ElevatedProcess {
    handle: Mutex<Option<isize>>,
    pid: Option<u32>,
}

impl HelperProcess for ElevatedProcess {
    fn pid(&self) -> Option<u32> {
        self.pid
    }

    fn running(&self) -> bool {
        let Some(h) = *lock(&self.handle) else {
            return true; // Windows gave no handle; rely on the connection wait
        };
        // SAFETY: a zero wait on the process handle this object owns.
        unsafe { WaitForSingleObject(HANDLE(h as *mut c_void), 0) }.0 != 0
    }

    fn close(&self) {
        if let Some(h) = lock(&self.handle).take() {
            // SAFETY: the handle came from ShellExecuteExW and is closed once (taken).
            let _ = unsafe { CloseHandle(HANDLE(h as *mut c_void)) };
        }
    }
}

impl Drop for ElevatedProcess {
    fn drop(&mut self) {
        HelperProcess::close(self);
    }
}

struct PipeConnection(pipe::Connection);

impl HelperConnection for PipeConnection {
    fn send(&self, request: &Frame) -> Result<(), PipeError> {
        self.0.send(request, IO_TIMEOUT)
    }

    fn recv(&self, timeout: Duration) -> Result<Frame, PipeError> {
        self.0.recv(Some(timeout), FRAME_HARD_CAP)
    }

    fn close(&self) {
        self.0.close();
    }
}

struct PipeListener(pipe::Listener);

impl HelperListener for PipeListener {
    fn accept(
        &self,
        stop: &AtomicBool,
        timeout: Duration,
        expect_pid: Option<u32>,
    ) -> Result<Option<Arc<dyn HelperConnection>>, PipeError> {
        Ok(self
            .0
            .accept(stop, Some(timeout), expect_pid)?
            .map(|c| Arc::new(PipeConnection(c)) as Arc<dyn HelperConnection>))
    }

    fn close(&self) {
        self.0.close();
    }
}

/// The real [`DisablerSeams`]: elevation, the helper pipe, the key file and the device
/// status, and the real device watch (`device_watch_win::real_watch`, one
/// `CM_Register_Notification` per device id, as `gremlin/device_watch.py`).
pub struct RealDisablerSeams {
    /// The folder the helper exe is in.
    helper_dir: std::path::PathBuf,
}

impl RealDisablerSeams {
    /// The helper exe next to the program's own exe.
    pub fn new() -> Self {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(std::path::Path::to_path_buf))
            .unwrap_or_default();
        Self::with_helper_dir(dir)
    }

    pub fn with_helper_dir(helper_dir: std::path::PathBuf) -> Self {
        Self { helper_dir }
    }
}

impl Default for RealDisablerSeams {
    fn default() -> Self {
        Self::new()
    }
}

impl DisablerSeams for RealDisablerSeams {
    fn helper_command(
        &self,
        pipe: &str,
        journal: &std::path::Path,
        key: &std::path::Path,
    ) -> (String, String) {
        helper_command(&self.helper_dir, pipe, journal, key, std::process::id())
    }

    /// ShellExecuteExW "runas" of the helper, hidden; does not wait.
    fn launch(&self, file: &str, parameters: &str) -> Result<Arc<dyn HelperProcess>, LaunchError> {
        if gremlin_core::real_mode::refused() {
            return Err(LaunchError::Failed(
                gremlin_core::real_mode::REFUSED_TEXT.to_owned(),
            ));
        }
        let verb = wide("runas");
        let wfile = wide(file);
        let wparams = wide(parameters);
        let dir = std::path::Path::new(file)
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let wdir = wide(&dir);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(wfile.as_ptr()),
            lpParameters: PCWSTR(wparams.as_ptr()),
            lpDirectory: if dir.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(wdir.as_ptr())
            },
            nShow: 0, // SW_HIDE
            ..Default::default()
        };
        // SAFETY: `info` is a valid SHELLEXECUTEINFOW whose strings outlive the call.
        if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
            if e.code() == windows::core::HRESULT::from_win32(ERROR_CANCELLED) {
                return Err(LaunchError::Refused);
            }
            // Python's `OSError(get_last_error(), "ShellExecuteExW failed")`.
            let h = e.code().0 as u32;
            let code = if h & 0xFFFF_0000 == 0x8007_0000 {
                h & 0xFFFF
            } else {
                h
            };
            return Err(LaunchError::Failed(format!(
                "[Errno {code}] ShellExecuteExW failed"
            )));
        }
        let handle = (!info.hProcess.0.is_null()).then_some(info.hProcess.0 as isize);
        // The helper exe is the process that connects: the pipe expects its process id.
        let pid = handle
            // SAFETY: a live process handle from ShellExecuteExW.
            .map(|h| unsafe { GetProcessId(HANDLE(h as *mut c_void)) })
            .filter(|p| *p != 0);
        Ok(Arc::new(ElevatedProcess {
            handle: Mutex::new(handle),
            pid,
        }))
    }

    /// The helper pipe: the current user and elevated administrators may open it.
    fn listen(&self, address: &str, authkey: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
        pipe::Listener::new(address, authkey, "helper", true)
            .map(|l| Arc::new(PipeListener(l)) as Arc<dyn HelperListener>)
            .map_err(|e| e.to_string())
    }

    fn write_key(&self, path: &std::path::Path, key: &[u8]) -> Result<(), String> {
        pipe::write_private_file(path, key).map_err(|e| e.to_string())
    }

    fn status(&self, device_id: &str) -> Result<String, String> {
        Ok(device_status(device_id))
    }

    fn watch(&self, on_arrival: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
        Ok(crate::device_watch_win::real_watch(on_arrival))
    }

    fn random_bytes(&self, n: usize) -> Vec<u8> {
        let mut out = vec![0u8; n];
        if getrandom::fill(&mut out).is_err() {
            log::error!(target: "system", "Screen Saver Mode: no random bytes for the helper key");
        }
        out
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn timeout_text_is_read_as_python_int() {
        assert_eq!(
            timeout_seconds(Some(RegData::Text("\u{ff14}\u{ff12}".into()))),
            42
        );
        assert_eq!(timeout_seconds(Some(RegData::Text(" 6_0 ".into()))), 60);
    }
}
