// SPDX-License-Identifier: GPL-3.0-only

//! The performance counters "GPU Process Memory" (Dedicated Usage and Shared Usage) through
//! PDH. English counter names (`PdhAddEnglishCounterW`) so any display language works. The
//! query is opened once; each read collects on the caller's thread and gives every instance
//! (the caller keeps its own process's rows, `gpu::own_usage`).

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
};

const DEDICATED: &str = "\\GPU Process Memory(*)\\Dedicated Usage";
const SHARED: &str = "\\GPU Process Memory(*)\\Shared Usage";

/// How often a counter array is asked for again when its size changed between the two calls.
const SIZE_TRIES: u32 = 4;

/// One counter row: the instance name and its value in bytes.
pub(super) type Rows = Vec<(String, i64)>;

pub(super) struct GpuCounters {
    query: PDH_HQUERY,
    dedicated: PDH_HCOUNTER,
    shared: PDH_HCOUNTER,
}

// SAFETY: the query and counter handles are plain values; every use goes through the
// `WindowsMemory` mutex, one thread at a time.
unsafe impl Send for GpuCounters {}

impl GpuCounters {
    /// Opens the query and adds both counters; the reason when this PC has no such counters.
    pub fn open() -> Result<Self, String> {
        let mut query = PDH_HQUERY(std::ptr::null_mut());
        // SAFETY: a null data source is the local machine; `query` outlives the call.
        let rc = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        if rc != 0 {
            return Err(format!("PdhOpenQuery failed (0x{rc:08X})"));
        }
        // From here `Drop` closes the query on any error.
        let mut opened = Self {
            query,
            dedicated: PDH_HCOUNTER(std::ptr::null_mut()),
            shared: PDH_HCOUNTER(std::ptr::null_mut()),
        };
        opened.dedicated = opened.add(DEDICATED)?;
        opened.shared = opened.add(SHARED)?;
        Ok(opened)
    }

    fn add(&self, path: &str) -> Result<PDH_HCOUNTER, String> {
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        let mut counter = PDH_HCOUNTER(std::ptr::null_mut());
        // SAFETY: `wide` is NUL-terminated and outlives the call; `counter` outlives it too.
        let rc =
            unsafe { PdhAddEnglishCounterW(self.query, PCWSTR(wide.as_ptr()), 0, &mut counter) };
        if rc != 0 {
            return Err(format!("counter {path} not available (0x{rc:08X})"));
        }
        Ok(counter)
    }

    /// Collects and reads both counters: (dedicated rows, shared rows).
    pub fn read(&self) -> Result<(Rows, Rows), String> {
        // SAFETY: the query is open.
        let rc = unsafe { PdhCollectQueryData(self.query) };
        if rc != 0 {
            return Err(format!("PdhCollectQueryData failed (0x{rc:08X})"));
        }
        Ok((array(self.dedicated)?, array(self.shared)?))
    }
}

impl Drop for GpuCounters {
    fn drop(&mut self) {
        // SAFETY: the query was opened by `open` and is closed once, here.
        unsafe { PdhCloseQuery(self.query) };
    }
}

/// Every instance of one wildcard counter as (name, value).
fn array(counter: PDH_HCOUNTER) -> Result<Rows, String> {
    for _ in 0..SIZE_TRIES {
        let mut size = 0u32;
        let mut count = 0u32;
        // SAFETY: a null buffer with size 0 only asks how much room is needed.
        let rc = unsafe {
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, None)
        };
        if rc == 0 {
            return Ok(Vec::new());
        }
        if rc != PDH_MORE_DATA {
            return Err(format!("PdhGetFormattedCounterArray failed (0x{rc:08X})"));
        }
        // u64 words keep the buffer aligned for the item structs.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // SAFETY: the buffer is at least `size` bytes, aligned, and outlives the call.
        let rc = unsafe {
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, Some(items))
        };
        if rc == PDH_MORE_DATA {
            continue;
        }
        if rc != 0 {
            return Err(format!("PdhGetFormattedCounterArray failed (0x{rc:08X})"));
        }
        // SAFETY: Windows filled `count` items at the start of the buffer; their names point
        // into the same buffer, which is alive until the end of this function.
        let slice = unsafe { std::slice::from_raw_parts(items, count as usize) };
        let mut rows = Vec::with_capacity(slice.len());
        for item in slice {
            let status = item.FmtValue.CStatus;
            if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            // SAFETY: the name is a NUL-terminated string inside the buffer; the value was
            // asked for as a large integer.
            let (name, value) =
                unsafe { (wide_text(item.szName), item.FmtValue.Anonymous.largeValue) };
            if let Some(name) = name {
                rows.push((name, value));
            }
        }
        return Ok(rows);
    }
    Err("the counter list kept changing size".to_string())
}

/// # Safety
/// `name` is null or points at a NUL-terminated UTF-16 string.
unsafe fn wide_text(name: PWSTR) -> Option<String> {
    if name.is_null() {
        return None;
    }
    // SAFETY: the caller promises a NUL-terminated string.
    unsafe { name.to_string() }.ok()
}
