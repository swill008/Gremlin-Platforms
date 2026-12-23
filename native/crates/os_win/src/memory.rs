// SPDX-License-Identifier: GPL-3.0-only

//! The program's own memory, read from Windows for the Memory rows of the Trace tab
//! (01 S214-S217): whole-process numbers, graphics memory per card, the graphics drivers that
//! are loaded, and the address-space breakdown. [`WindowsMemory`] is the real
//! `gremlin_core::trace_memory::MemorySource`.
//!
//! * Process numbers (S215): `GetProcessMemoryInfo` (private bytes, memory in RAM, working
//!   set), the handle and thread counts, CPU seconds and the process age.
//! * Graphics per card: the "GPU Process Memory" performance counters (`pdh`), read through
//!   `PdhAddEnglishCounterW` so the English names work on any language, filtered to this
//!   process; card names come from `cards` without creating a graphics device.
//! * Drivers (`drivers`): graphics user-mode drivers among the loaded modules. A read only
//!   looks at the module list; it never loads a vendor driver.
//! * Breakdown (S217): `walk` (committed memory by kind, the largest files) and `heaps`.
//!
//! Every read is on the caller's thread (the Process sampler or the control API, never the
//! window thread: the performance counters cost milliseconds). Counts of GDI and USER objects
//! are not read: the spec's lines don't carry them.
//!
//! The parts that decide something (instance names, per-card sums, driver names, the tally)
//! are plain functions over text and numbers, tested with fakes in `tests.rs`.

mod cards;
mod drivers;
mod gpu;
mod heaps;
mod pdh;
mod walk;

#[cfg(test)]
mod tests;

use std::sync::Mutex;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GetSystemTimeAsFileTime, SYSTEM_INFO,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetProcessHandleCount, GetProcessTimes,
};

use gremlin_core::sync::lock;
use gremlin_core::trace_memory::{Breakdown, CardMemory, MemorySource, ProcessMemory, ScreenCard};

/// Reads the program's memory from Windows.
pub struct WindowsMemory {
    /// The performance query, opened on the first read.
    gpu: Mutex<GpuState>,
    /// Card names by adapter id, filled on demand.
    adapters: Mutex<Vec<(gpu::Luid, String)>>,
}

enum GpuState {
    Closed,
    Open(pdh::GpuCounters),
    /// The counters are missing on this PC; the reason is kept, graphics lists stay empty.
    Failed(String),
}

impl Default for WindowsMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowsMemory {
    pub fn new() -> Self {
        Self {
            gpu: Mutex::new(GpuState::Closed),
            adapters: Mutex::new(Vec::new()),
        }
    }

    /// Graphics memory of this process per card (empty when the counters are missing).
    fn graphics(&self) -> Vec<CardMemory> {
        let mut state = lock(&self.gpu);
        if matches!(*state, GpuState::Closed) {
            *state = match pdh::GpuCounters::open() {
                Ok(open) => GpuState::Open(open),
                Err(why) => GpuState::Failed(why),
            };
        }
        let GpuState::Open(counters) = &*state else {
            return Vec::new();
        };
        let Ok((dedicated, shared)) = counters.read() else {
            return Vec::new();
        };
        drop(state);
        // SAFETY: no arguments; reads the calling process's id.
        let pid = unsafe { GetCurrentProcessId() };
        let usage = gpu::own_usage(pid, &dedicated, &shared);
        gpu::per_card(&usage, &mut |luid| self.card_name(luid))
    }

    /// The name of the card with this adapter id; asks Windows again once when it is new.
    fn card_name(&self, luid: gpu::Luid) -> String {
        let mut known = lock(&self.adapters);
        if !known.iter().any(|(l, _)| *l == luid) {
            *known = cards::adapters();
        }
        known
            .iter()
            .find(|(l, _)| *l == luid)
            .map(|(_, name)| name.clone())
            .unwrap_or_else(|| gpu::unknown_card_name(luid))
    }

    /// The reason the graphics counters are not read, when they are not (for tests and logs).
    pub fn graphics_unavailable(&self) -> Option<String> {
        match &*lock(&self.gpu) {
            GpuState::Failed(why) => Some(why.clone()),
            _ => None,
        }
    }
}

impl MemorySource for WindowsMemory {
    fn process(&self) -> Result<ProcessMemory, String> {
        let counters = process_counters()?;
        let (created, cpu_seconds) = process_times();
        Ok(ProcessMemory {
            private_bytes: counters.PrivateUsage as u64,
            private_ram_bytes: counters.PrivateWorkingSetSize as u64,
            working_set_bytes: counters.WorkingSetSize as u64,
            graphics: self.graphics(),
            threads: crate::stall_report::process_thread_ids().len() as u32,
            handles: handle_count(),
            drivers: drivers::loaded(),
            cpu_seconds,
            cpu_count: cpu_count(),
            uptime_s: uptime_seconds(created, now_ticks()),
        })
    }

    fn breakdown(&self, top_files: usize) -> Result<Breakdown, String> {
        let clock = gremlin_core::clock::program();
        let started = clock.monotonic();
        let mut tally = walk::Tally::default();
        walk::walk_address_space(&mut tally);
        let heaps = heaps::process_heaps();
        let took = clock.monotonic().saturating_sub(started);
        Ok(tally.finish(took.as_secs_f64() * 1000.0, top_files, heaps))
    }

    fn screen_cards(&self) -> Vec<ScreenCard> {
        cards::screens()
    }
}

fn process_counters() -> Result<PROCESS_MEMORY_COUNTERS_EX2, String> {
    // SAFETY: an all-zero counters struct is valid; `cb` is set before the call.
    let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    // SAFETY: the current-process pseudo handle needs no close; the struct is the EX2 layout
    // (its first fields are the base struct's) and `cb` says so.
    unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            std::ptr::from_mut(&mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    }
    .map_err(|e| format!("GetProcessMemoryInfo failed: {e}"))?;
    Ok(counters)
}

fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

/// The process's creation time (100 ns ticks since 1601) and its CPU seconds, user plus kernel.
fn process_times() -> (u64, f64) {
    let (mut created, mut exited, mut kernel, mut user) = Default::default();
    // SAFETY: the pseudo handle needs no close; the four out values outlive the call.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    }
    .is_ok();
    if !ok {
        return (0, 0.0);
    }
    (ticks(created), cpu_seconds_of(ticks(kernel), ticks(user)))
}

/// The moment Windows created this process (the loader's start, before `main`), or `None`
/// when `GetProcessTimes` fails. The start-up figure counts from here (01 S230).
pub fn process_created() -> Option<std::time::SystemTime> {
    let (created, _) = process_times();
    system_time_of(created)
}

/// Ticks between 1601-01-01 and 1970-01-01 (100 ns units).
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

/// A Windows file time (100 ns ticks since 1601) as a `SystemTime`; `None` for 0 (no time) or
/// a time before 1970.
pub(crate) fn system_time_of(ticks: u64) -> Option<std::time::SystemTime> {
    let since_unix = ticks.checked_sub(UNIX_EPOCH_TICKS).filter(|_| ticks != 0)?;
    std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_nanos(
        since_unix.checked_mul(100)?,
    ))
}

fn now_ticks() -> u64 {
    // SAFETY: no arguments; reads the system clock.
    ticks(unsafe { GetSystemTimeAsFileTime() })
}

fn handle_count() -> u32 {
    let mut count = 0u32;
    // SAFETY: the pseudo handle needs no close; `count` outlives the call.
    let _ = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    count
}

fn cpu_count() -> u32 {
    // SAFETY: an all-zero SYSTEM_INFO is valid; the call fills it.
    let mut info: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: `info` outlives the call.
    unsafe { GetSystemInfo(&mut info) };
    info.dwNumberOfProcessors.max(1)
}

/// CPU seconds of a kernel and a user time in 100 ns ticks.
pub(crate) fn cpu_seconds_of(kernel: u64, user: u64) -> f64 {
    kernel.saturating_add(user) as f64 / 1e7
}

/// Seconds between the creation time and now (both 100 ns ticks since 1601); 0 for a missing
/// creation time or a clock that went back.
pub(crate) fn uptime_seconds(created: u64, now: u64) -> f64 {
    if created == 0 {
        return 0.0;
    }
    now.saturating_sub(created) as f64 / 1e7
}
