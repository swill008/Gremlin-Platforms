// SPDX-License-Identifier: GPL-3.0-only

//! The real [`WindowsApi`] over the reads in the other files.

use super::consts::{
    ES_DISPLAY_REQUIRED, GUID_VIDEO_IDLE, GUID_VIDEO_SUBGROUP, MAKER_VJOY, POWER_WINDOW,
    QUNS_FULLSCREEN, SYSTEM_EXECUTION_STATE,
};
use super::device_paths::{device_part_of_path, instance_id_from_path, physical_id_of_path};
use super::devnodes::{device_maker, device_name_of, physical_device};
use super::hid::hid_report_id;
use super::raw_input::{raw_device_path, raw_input_device_list};
use super::registry::{desktop_value, timeout_seconds, RegData};
use super::session::{
    desktop_means_locked, foreground_is_own_pid, foreground_pid, foreground_program_name,
    input_desktop_name, power_off_message, screen_saver_runs, session_lock_state,
    spi_screen_saver_running,
};
use super::text::expand_vars;
use gremlin_core::screen_saver::WindowsApi;
use gremlin_core::sync::lock;
use std::ffi::c_void;
use std::process::{Child, Command};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use windows::core::GUID;
use windows::Win32::Foundation::{HLOCAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Power::{
    CallNtPowerInformation, GetSystemPowerStatus, PowerGetActiveScheme, PowerReadACValueIndex,
    PowerReadDCValueIndex, POWER_INFORMATION_LEVEL, SYSTEM_POWER_STATUS,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// The real [`WindowsApi`].
#[derive(Default)]
pub struct WinApi {
    /// The screen saver this program started, kept to tell whether it still runs.
    pub(super) saver: Mutex<Option<Child>>,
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
