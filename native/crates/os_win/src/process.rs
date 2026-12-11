// SPDX-License-Identifier: GPL-3.0-only

//! Is a process still running? `process_alive` is the one-shot check, the Rust twin
//! of `_process_alive` in `gremlin_ctl/client.py`; `ProcessWatch` holds the process
//! open for a long-lived check (the Device Helper's parent).

use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE,
};

const STILL_ACTIVE: u32 = 259;

/// False only when the process is known to be gone. A process that refuses
/// the query (access denied) exists.
pub fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return true;
    }
    // SAFETY: plain query call; the handle is closed below.
    let handle = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(h) => h,
        Err(e) => return e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    };
    let mut code = 0u32;
    // SAFETY: `handle` is open and `code` outlives the call.
    let queried = unsafe { GetExitCodeProcess(handle, &mut code) };
    // SAFETY: `handle` came from OpenProcess and is closed once.
    let _ = unsafe { CloseHandle(handle) };
    queried.is_err() || code == STILL_ACTIVE
}

/// A process opened once, so a new process that reuses the id does not count.
#[derive(Debug)]
pub struct ProcessWatch {
    handle: Option<HANDLE>,
}

// SAFETY: a process handle is a process-wide value; waiting on it and closing it are
// thread-safe in the OS.
unsafe impl Send for ProcessWatch {}
// SAFETY: as above; no Rust-side state is shared through it.
unsafe impl Sync for ProcessWatch {}

impl ProcessWatch {
    /// Opens the process with the right to wait for it; a process that can't be opened
    /// counts as gone (as Python's `parent_watch`).
    pub fn open(pid: u32) -> Self {
        // SAFETY: OpenProcess takes plain values; a failure comes back as Err.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.ok();
        Self { handle }
    }

    /// True while the process runs. A zero-length wait, never blocks.
    pub fn is_alive(&self) -> bool {
        let Some(handle) = self.handle else {
            return false;
        };
        // SAFETY: `handle` is open until drop; a zero timeout returns at once.
        unsafe { WaitForSingleObject(handle, 0) == WAIT_TIMEOUT }
    }
}

impl Drop for ProcessWatch {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            // SAFETY: the handle is owned by this value and closed once.
            let _ = unsafe { CloseHandle(handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_alive() {
        assert!(process_alive(std::process::id()));
    }

    #[test]
    fn a_finished_child_is_gone() {
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "exit 0"])
            .spawn()
            .unwrap_or_else(|e| panic!("spawn: {e}"));
        let pid = child.id();
        let _ = child.wait();
        assert!(!process_alive(pid));
    }

    #[test]
    fn this_process_is_alive_and_a_missing_one_is_not() {
        assert!(ProcessWatch::open(std::process::id()).is_alive());
        assert!(!ProcessWatch::open(0).is_alive());
    }
}
