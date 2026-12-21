// SPDX-License-Identifier: GPL-3.0-only

//! The display state, the locked session and the foreground: what Windows says about the screen right now.

use super::consts::{
    GUID_CONSOLE_DISPLAY_STATE, MONITOR_OFF, PBT_POWERSETTINGCHANGE, SC_MONITORPOWER, WM_SYSCOMMAND,
};
use super::text::from_wide;
use std::ffi::c_void;
use windows::core::{GUID, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Power::POWERBROADCAST_SETTING;
use windows::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, DESKTOP_CONTROL_FLAGS,
    DESKTOP_READOBJECTS, UOI_NAME,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SystemParametersInfoW,
    SPI_GETSCREENSAVERRUNNING, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};

/// The display state in a power setting change: Some(true) on or dimmed, Some(false) off,
/// None when it is another setting.
pub fn display_state_on(setting: &GUID, data: &[u8]) -> Option<bool> {
    if *setting != GUID_CONSOLE_DISPLAY_STATE {
        return None;
    }
    data.first().map(|b| *b != 0)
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
pub(super) fn input_desktop_name() -> Option<String> {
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
pub(super) fn session_lock_state() -> Option<bool> {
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

pub(super) fn foreground_pid() -> u32 {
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

pub(super) fn foreground_program_name() -> String {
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

pub(super) fn spi_screen_saver_running() -> bool {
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
