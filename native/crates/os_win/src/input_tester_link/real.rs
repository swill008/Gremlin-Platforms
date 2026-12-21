// SPDX-License-Identifier: GPL-3.0-only

//! The real [`Launcher`] of the Input Tester link: starts the tester detached and raises its
//! window (Python `_default_starter` and `_default_raiser`). Both refuse under any test run
//! and, as Python does off-screen (`QT_QPA_PLATFORM=offscreen`), start and touch nothing.

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use gremlin_core::os_errors::{os_error_text_paths, OsStyle};
use gremlin_core::sync::lock;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    SetForegroundWindow, ShowWindow, GW_OWNER, SW_RESTORE,
};

use super::{Child, Launcher};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;

/// True unless the real program enabled real mode (`gremlin_core::real_mode`), and under any test.
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

fn offscreen() -> bool {
    std::env::var("QT_QPA_PLATFORM").is_ok_and(|v| v.eq_ignore_ascii_case("offscreen"))
}

/// A tester started by [`RealLauncher`].
struct Started {
    pid: u32,
    child: Mutex<std::process::Child>,
}

impl Child for Started {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn running(&self) -> bool {
        matches!(lock(&self.child).try_wait(), Ok(None))
    }
}

/// Starts the tester detached, without a console.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealLauncher;

impl Launcher for RealLauncher {
    fn start(&self, exe: &str, args: &[String]) -> Result<Option<Arc<dyn Child>>, String> {
        if under_test() {
            return Err("Input Tester real launcher called from a test".to_owned());
        }
        if offscreen() {
            ::log::info!(target: "system", "Input Tester not started (off-screen)");
            return Ok(None);
        }
        let mut command = Command::new(exe);
        command
            .args(args)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(folder) = Path::new(exe).parent() {
            command.current_dir(folder);
        }
        let child = command
            .spawn()
            .map_err(|e| os_error_text_paths(&e, &[], OsStyle::WinError))?;
        Ok(Some(Arc::new(Started {
            pid: child.id(),
            child: Mutex::new(child),
        })))
    }

    fn raise(&self, pid: u32) -> Result<(), String> {
        if under_test() {
            return Err("Input Tester real raiser called from a test".to_owned());
        }
        if offscreen() {
            return Ok(());
        }
        raise_window(pid);
        Ok(())
    }
}

struct Search {
    pid: u32,
    found: Option<HWND>,
}

unsafe extern "system" fn each_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` is the `Search` that `raise_window` passed and keeps alive.
    let search = unsafe { &mut *(lparam.0 as *mut Search) };
    let mut owner = 0u32;
    // SAFETY: `owner` outlives the call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut owner)) };
    // GW_OWNER: an unowned visible window is the top-level one.
    // SAFETY: plain window queries on the handle Windows gave.
    let top = unsafe { IsWindowVisible(hwnd) }.as_bool()
        && unsafe { GetWindow(hwnd, GW_OWNER) }.map_or(true, |owner| owner.0.is_null());
    if owner == search.pid && top {
        search.found = Some(hwnd);
        return false.into();
    }
    true.into()
}

/// Brings the top-level window of process `pid` to the front: restores it when minimised,
/// then activates it. No input is sent.
fn raise_window(pid: u32) {
    let mut search = Search { pid, found: None };
    // SAFETY: the callback only reads and writes `search`, which outlives the (synchronous)
    // call.
    let _ = unsafe {
        EnumWindows(
            Some(each_window),
            LPARAM(&mut search as *mut Search as isize),
        )
    };
    let Some(hwnd) = search.found else {
        ::log::info!(target: "system", "Input Tester: no window found for process {pid}");
        return;
    };
    // SAFETY: plain window calls on the handle the scan found.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
}
