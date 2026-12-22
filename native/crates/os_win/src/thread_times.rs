// SPDX-License-Identifier: GPL-3.0-only

//! Every thread of this process with its Windows id, name and processor time, for
//! `threads.list` and `perf.cpu` (01 S235, 13 S145). Reading only; no thread of its own.
//! Includes Qt's and the drivers' threads, which the program's own thread list does not know.

use windows::Win32::Foundation::{CloseHandle, LocalFree, FILETIME, HANDLE, HLOCAL};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription, GetThreadTimes, OpenThread,
    THREAD_ACCESS_RIGHTS,
};

/// `THREAD_QUERY_LIMITED_INFORMATION`: enough for the times and the description.
const QUERY_LIMITED: u32 = 0x0800;

/// One thread of this process.
#[derive(Clone, Debug, PartialEq)]
pub struct OsThread {
    /// The Windows thread id.
    pub os_id: u32,
    /// The name the thread was given (`None` for a thread without one).
    pub name: Option<String>,
    /// Kernel plus user time used so far, in seconds.
    pub cpu_s: f64,
}

/// The calling thread's Windows id (what the program's thread list notes at each start).
pub fn current_thread_id() -> u32 {
    // SAFETY: no arguments, no state.
    unsafe { GetCurrentThreadId() }
}

/// Kernel plus user time of a FILETIME pair in seconds (units of 100 ns).
fn seconds_of(kernel: FILETIME, user: FILETIME) -> f64 {
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ticks(kernel).saturating_add(ticks(user))) as f64 / 1e7
}

/// The ids of this process's threads, by Toolhelp snapshot (empty when it can't be taken).
fn thread_ids() -> Vec<u32> {
    let mut ids = Vec::new();
    // SAFETY: the snapshot handle is closed below; the entry's size is set before use.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else {
            return ids;
        };
        let pid = GetCurrentProcessId();
        let mut entry = THREADENTRY32 {
            dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        let mut more = Thread32First(snapshot, &mut entry).is_ok();
        while more {
            if entry.th32OwnerProcessID == pid {
                ids.push(entry.th32ThreadID);
            }
            more = Thread32Next(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    ids
}

/// One thread as it is now; `None` when Windows refuses (the thread ended meanwhile).
fn read_thread(os_id: u32) -> Option<OsThread> {
    // SAFETY: the handle is closed on every path; the times outlive the call; the description
    // is freed with LocalFree.
    unsafe {
        let handle: HANDLE = OpenThread(THREAD_ACCESS_RIGHTS(QUERY_LIMITED), false, os_id).ok()?;
        let (mut created, mut exited, mut kernel, mut user) = Default::default();
        let times = GetThreadTimes(handle, &mut created, &mut exited, &mut kernel, &mut user);
        let name = GetThreadDescription(handle).ok().and_then(|text| {
            let name = text.to_string().ok();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            name.filter(|n| !n.is_empty())
        });
        let _ = CloseHandle(handle);
        times.ok()?;
        Some(OsThread {
            os_id,
            name,
            cpu_s: seconds_of(kernel, user),
        })
    }
}

/// Every thread of this process with its processor time so far (a thread that can't be read
/// is left out). Order: by Windows id.
pub fn process_threads() -> Vec<OsThread> {
    let mut ids = thread_ids();
    ids.sort_unstable();
    ids.into_iter().filter_map(read_thread).collect()
}

#[cfg(test)]
mod tests;
