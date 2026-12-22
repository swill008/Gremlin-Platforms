// SPDX-License-Identifier: GPL-3.0-only

//! The Windows heaps of this process (`HeapSummary`): committed and allocated bytes each,
//! the process heap marked. The C and Rust allocators sit on these.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Memory::{GetProcessHeap, GetProcessHeaps, HeapSummary, HEAP_SUMMARY};

use gremlin_core::trace_memory::HeapMemory;

/// Every heap, the one with the most committed memory first.
pub(super) fn process_heaps() -> Vec<HeapMemory> {
    // SAFETY: no arguments; the handle is only compared, never freed.
    let process_heap = unsafe { GetProcessHeap() }.ok();
    let mut handles = vec![HANDLE::default(); 64];
    // SAFETY: the slice is valid for its length.
    let count = unsafe { GetProcessHeaps(&mut handles) } as usize;
    if count > handles.len() {
        handles = vec![HANDLE::default(); count + 16];
        // SAFETY: as above.
        let again = unsafe { GetProcessHeaps(&mut handles) } as usize;
        handles.truncate(again.min(handles.len()));
    } else {
        handles.truncate(count);
    }
    let mut heaps = Vec::with_capacity(handles.len());
    for handle in handles {
        let mut summary = HEAP_SUMMARY {
            cb: std::mem::size_of::<HEAP_SUMMARY>() as u32,
            cbAllocated: 0,
            cbCommitted: 0,
            cbReserved: 0,
            cbMaxReserve: 0,
        };
        // SAFETY: the handle came from GetProcessHeaps; `cb` is set; the summary outlives
        // the call. Windows takes the heap's own lock for the read.
        let ok = unsafe { HeapSummary(handle, 0, &mut summary) }.as_bool();
        if !ok {
            continue;
        }
        heaps.push(HeapMemory {
            process_heap: process_heap == Some(handle),
            committed_bytes: summary.cbCommitted as u64,
            allocated_bytes: summary.cbAllocated as u64,
        });
    }
    heaps.sort_by(|a, b| b.committed_bytes.cmp(&a.committed_bytes));
    heaps
}
