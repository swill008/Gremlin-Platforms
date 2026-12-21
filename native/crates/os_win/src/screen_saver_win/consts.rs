// SPDX-License-Identifier: GPL-3.0-only

//! The Windows message numbers, usages, device property names and the other constants of the Screen Saver Mode's Windows side.

use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use windows::core::GUID;
use windows::Win32::Foundation::DEVPROPKEY;

pub(super) const WM_INPUT: u32 = 0x00FF;
pub(super) const WM_QUIT: u32 = 0x0012;
pub(super) const WM_TIMER: u32 = 0x0113;
pub(super) const WM_SYSCOMMAND: u32 = 0x0112;
pub(super) const WM_POWERBROADCAST: u32 = 0x0218;
pub(super) const PBT_POWERSETTINGCHANGE: usize = 0x8013;
pub(super) const SC_MONITORPOWER: usize = 0xF170;
pub(super) const MONITOR_OFF: isize = 2;
/// Posted to the listener window so another thread can arm the poll timer (WM_APP + 1).
pub(super) const WM_ARM_POLL: u32 = 0x8001;
/// wParam 1 listen to game controllers, 0 stop (WM_APP + 2).
pub(super) const WM_WATCH_CONTROLLERS: u32 = 0x8002;
/// Arms the keep-off re-send timer from another thread (WM_APP + 3; Python arms it on
/// the listener thread only).
pub(super) const WM_ARM_RETRY: u32 = 0x8003;
/// The keep-off re-send held back by the gap (S6).
pub(super) const RETRY_TIMER_ID: usize = 1;
/// The device wait before the power-off (S21).
pub(super) const POLL_TIMER_ID: usize = 2;
pub(super) const CLASS_NAME: &str = "GremlinPlatformsScreenSaverModeInput";
pub(super) const THREAD_NAME: &str = "screen saver mode input";
/// `_START_WAIT_S` and `_STOP_WAIT_S` of Python's `InputClock`.
pub const START_WAIT: Duration = Duration::from_secs(2);
pub const STOP_WAIT: Duration = Duration::from_secs(2);
pub(super) const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
pub(super) const USAGE_PAGE_GENERIC: u16 = 0x01;
pub(super) const USAGE_MOUSE: u16 = 0x02;
pub(super) const USAGE_KEYBOARD: u16 = 0x06;
/// Joystick, gamepad, multi-axis controller (page 1), heard only to name a wake's cause.
pub(super) const USAGES_CONTROLLER: [u16; 3] = [0x04, 0x05, 0x08];
pub(super) const RI_KEY_BREAK: u16 = 0x01;
/// RI_MOUSE_LEFT/RIGHT/MIDDLE/BUTTON_4/BUTTON_5 _DOWN; not move, not wheel.
pub(super) const RI_MOUSE_BUTTONS_DOWN: u16 = 0x0001 | 0x0004 | 0x0010 | 0x0040 | 0x0100;
/// RI_MOUSE_WHEEL, RI_MOUSE_HWHEEL.
pub(super) const RI_MOUSE_WHEELS: u16 = 0x0400 | 0x0800;
pub(super) const SYSTEM_EXECUTION_STATE: i32 = 16;
pub(super) const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
/// SHQueryUserNotificationState: busy (full screen), D3D full screen, presentation mode.
pub(super) const QUNS_FULLSCREEN: [i32; 3] = [2, 3, 4];
pub(super) const CM_DRP_DEVICEDESC: u32 = 0x01;
pub(super) const CM_DRP_SERVICE: u32 = 0x05;
pub(super) const CM_DRP_FRIENDLYNAME: u32 = 0x0D;
pub(super) const DEVPROP_TYPE_STRING: u32 = 0x12;
pub(super) const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
pub(super) const MAKER_VJOY: &str = gremlin_core::screen_saver::MAKER_VJOY;
pub(super) const MAKER_VIGEM: &str = gremlin_core::screen_saver::MAKER_VIGEM;
pub(super) const XBOX_360_IDS: &str = "VID_045E&PID_028E";

/// SUB_VIDEO and VIDEOIDLE (`powercfg /aliases`).
pub(super) const GUID_VIDEO_SUBGROUP: GUID =
    GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
pub(super) const GUID_VIDEO_IDLE: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
/// GUID_CONSOLE_DISPLAY_STATE: data 0 off, 1 on, 2 dimmed.
pub(super) const GUID_CONSOLE_DISPLAY_STATE: GUID =
    GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);
/// DEVPKEY_Device_BusReportedDeviceDesc.
pub(super) const BUS_REPORTED_DESC: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x540b947e_8b40_45bc_a8a2_6a0b894cbda2),
    pid: 4,
};

/// Windows' generic descriptions: worth less than the VID/PID on their own.
pub(super) const GENERIC_DESC: [&str; 7] = [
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
pub(super) static POWER_WINDOW: AtomicUsize = AtomicUsize::new(0);
