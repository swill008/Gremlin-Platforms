// SPDX-License-Identifier: GPL-3.0-only

//! The Device Helper's seams: its elevated start, its pipe, the key file and Windows' device status.

use super::devnodes::device_status;
use super::text::wide;
use crate::pipe;
use gremlin_core::screen_saver::disabler::{
    helper_command, ArrivalFn, DeviceWatch, DisablerSeams, HelperConnection, HelperListener,
    HelperProcess, LaunchError, ERROR_CANCELLED,
};
use gremlin_core::sync::lock;
use gremlin_core::wire::{Frame, PipeError, FRAME_HARD_CAP, IO_TIMEOUT};
use std::ffi::c_void;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{GetProcessId, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
};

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
    pub(super) helper_dir: std::path::PathBuf,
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
            log::info!(target: "system", "[Errno {code}] ShellExecuteExW failed");
            let io = std::io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(0));
            return Err(LaunchError::Failed(format!(
                "Windows couldn't start the elevated step: {}",
                gremlin_core::os_errors::plain_reason(&io)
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
