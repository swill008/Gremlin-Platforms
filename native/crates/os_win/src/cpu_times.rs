// SPDX-License-Identifier: GPL-3.0-only

//! CPU seconds used so far by one thread and by the whole program (Python
//! `time.thread_time` / `time.process_time`), for the Timing summary's CPU figure
//! (`gremlin/trace_timing.py` `_cpu`, 01 S179). Reading only; no thread of its own.

use windows::Win32::Foundation::{
    CloseHandle, DuplicateHandle, DUPLICATE_SAME_ACCESS, FILETIME, HANDLE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes,
};

/// Kernel plus user time of a FILETIME pair in seconds (units of 100 ns).
fn seconds_of(kernel: FILETIME, user: FILETIME) -> f64 {
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ticks(kernel).saturating_add(ticks(user))) as f64 / 1e7
}

/// The CPU seconds the whole program has used (none when Windows refuses).
pub fn process_seconds() -> Option<f64> {
    let (mut created, mut exited, mut kernel, mut user) = Default::default();
    // SAFETY: the pseudo handle of the current process needs no close; the four times
    // outlive the call.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    }
    .ok()?;
    Some(seconds_of(kernel, user))
}

/// A thread's own handle, so another thread can read how much CPU it has used.
#[derive(Debug)]
pub struct ThreadCpu {
    handle: HANDLE,
}

// SAFETY: a thread handle is a process-wide value; reading its times and closing it are
// thread-safe in the OS.
unsafe impl Send for ThreadCpu {}
// SAFETY: as above; no Rust-side state is shared through it.
unsafe impl Sync for ThreadCpu {}

impl ThreadCpu {
    /// Takes a real handle of the calling thread (call it on the thread to measure).
    pub fn of_current_thread() -> Option<Self> {
        let mut handle = HANDLE::default();
        // SAFETY: duplicates the current thread's pseudo handle into one that stays valid
        // on other threads; `handle` outlives the call and is closed in `drop`.
        unsafe {
            DuplicateHandle(
                GetCurrentProcess(),
                GetCurrentThread(),
                GetCurrentProcess(),
                &mut handle,
                0,
                false,
                DUPLICATE_SAME_ACCESS,
            )
        }
        .ok()?;
        Some(Self { handle })
    }

    /// The CPU seconds the thread has used so far (none when Windows refuses).
    pub fn seconds(&self) -> Option<f64> {
        let (mut created, mut exited, mut kernel, mut user) = Default::default();
        // SAFETY: `handle` is open until drop; the four times outlive the call.
        unsafe {
            GetThreadTimes(
                self.handle,
                &mut created,
                &mut exited,
                &mut kernel,
                &mut user,
            )
        }
        .ok()?;
        Some(seconds_of(kernel, user))
    }
}

impl Drop for ThreadCpu {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed once.
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_and_a_thread_report_cpu_seconds_that_only_grow() {
        let thread =
            ThreadCpu::of_current_thread().unwrap_or_else(|| panic!("a handle of this thread"));
        let t1 = thread.seconds().unwrap_or_else(|| panic!("thread"));
        let p1 = process_seconds().unwrap_or_else(|| panic!("process"));
        assert!(t1 >= 0.0 && p1 >= 0.0);
        // Burn a little CPU on this thread: neither figure goes backwards.
        let mut x = 0u64;
        for i in 0..20_000_000u64 {
            x = x.wrapping_add(std::hint::black_box(i));
        }
        std::hint::black_box(x);
        assert!(thread.seconds().unwrap_or_else(|| panic!("thread")) >= t1);
        assert!(process_seconds().unwrap_or_else(|| panic!("process")) >= p1);
    }
}
