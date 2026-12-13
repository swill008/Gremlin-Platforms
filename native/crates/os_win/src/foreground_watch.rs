// SPDX-License-Identifier: GPL-3.0-only

//! The real foreground-window reader of the program watcher (Python
//! `gremlin/process_monitor.py`: `GetForegroundWindow`, `GetWindowThreadProcessId`,
//! `QueryFullProcessImageNameW`). The loop and the de-duplication are
//! `gremlin_core::process_monitor`. Read only: the process is opened with query rights.
//!
//! A real port: it reads nothing while real mode is off (a test, or test mode).

use gremlin_core::process_monitor::ForegroundSource;
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::process_paths::nt_normpath;

/// The program in front of the Windows desktop.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinForeground;

fn refused() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

impl ForegroundSource for WinForeground {
    fn foreground_pid(&self) -> u32 {
        if refused() {
            return 0;
        }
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

    fn image_path(&self, pid: u32) -> String {
        image_path_of(pid, refused())
    }
}

/// The path of process `pid` (`os.path.normpath`, `/` separators); "" when it can't be read.
/// `refuse` is the real-mode answer, given by the caller so tests can reach both branches.
fn image_path_of(pid: u32, refuse: bool) -> String {
    if refuse || pid == 0 {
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
    if got.is_err() || size == 0 {
        return String::new();
    }
    nt_normpath(&String::from_utf16_lossy(&buf[..size as usize])).replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_program_path_when_allowed() {
        // This test process: a readable, normalised path (shows the reader itself works).
        let path = image_path_of(std::process::id(), false);
        assert!(path.ends_with(".exe"), "{path}");
        assert!(!path.contains('\\'));
    }

    #[test]
    fn the_real_port_reads_nothing_in_a_test() {
        // Fails on a port without the real-mode guard: it would answer the foreground window
        // and this test's own path.
        assert_eq!(WinForeground.foreground_pid(), 0);
        assert_eq!(WinForeground.image_path(std::process::id()), "");
        assert_eq!(image_path_of(std::process::id(), true), "");
    }
}
