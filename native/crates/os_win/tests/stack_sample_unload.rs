// SPDX-License-Identifier: GPL-3.0-only

//! Stack samples (`stall_report::sample_native_stack`) of a thread that loads and unloads a DLL
//! while it is sampled. A sample names each frame from its module's export table, and another
//! thread may unload the module while that table is read. Windows' wait-chain call loads
//! user32.dll and frees it again on every read; in a process with no window code of its own
//! (the VM's `wait_chain_threads` run of 2026-12-23) the stack samples of a "Running now" read
//! beside wait-chain reads named frames of a module that was unloaded meanwhile.
//!
//! Its own test binary: on the old code the reads of the unloaded table faulted (0xC0000005 in
//! `stall_report::read<u16>`/`read<u8>` under `read_exports`; 5 of 5 runs here, 600 samples),
//! which takes the whole test process down. That crash is the old code's failure.
//!
//! cabinet.dll is the DLL: it is in every Windows, imports only ntdll (so it loads in any
//! session) and is not loaded here otherwise, and FDICreate calls the caller's allocator, so
//! the thread is inside the DLL (its frame on the stack) while the allocator runs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

use gremlin_os_win::stall_report::{current_thread_id, sample_native_stack, ExportCache};
use windows::core::{s, w};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{GetProcessHeap, HeapAlloc, HeapFree, HEAP_FLAGS};

/// Samples taken; each names every frame with a fresh table cache, so each one reads the
/// DLL's table again.
const SAMPLES: usize = 600;
/// The most the test waits for the loading thread to end.
const WAIT: Duration = Duration::from_secs(30);

type Alloc = unsafe extern "C" fn(u32) -> *mut c_void;
type Free = unsafe extern "C" fn(*mut c_void);
type Open = unsafe extern "C" fn(*mut u8, i32, i32) -> isize;
type ReadWrite = unsafe extern "C" fn(isize, *mut c_void, u32) -> u32;
type Close = unsafe extern "C" fn(isize) -> i32;
type Seek = unsafe extern "C" fn(isize, i32, i32) -> i32;
type FdiCreate = unsafe extern "C" fn(
    Alloc,
    Free,
    Open,
    ReadWrite,
    ReadWrite,
    Close,
    Seek,
    i32,
    *mut Erf,
) -> *mut c_void;
type FdiDestroy = unsafe extern "C" fn(*mut c_void) -> i32;

#[repr(C)]
#[derive(Default)]
struct Erf {
    oper: i32,
    kind: i32,
    error: i32,
}

/// How long the allocator keeps the thread inside FDICreate, in spin steps; changed each call.
static SPIN: AtomicU32 = AtomicU32::new(1);

unsafe extern "C" fn alloc(cb: u32) -> *mut c_void {
    // A different stay each time, so the unload falls at every point of a sample's naming.
    let next = SPIN
        .load(Ordering::Relaxed)
        .wrapping_mul(1_103_515_245)
        .wrapping_add(12_345);
    SPIN.store(next, Ordering::Relaxed);
    for _ in 0..(next >> 8) % 40_000 {
        std::hint::spin_loop();
    }
    // SAFETY: the process heap; freed in `free`.
    unsafe { HeapAlloc(GetProcessHeap().unwrap(), HEAP_FLAGS(0), cb as usize) }
}

unsafe extern "C" fn free(pv: *mut c_void) {
    // SAFETY: memory from `alloc`.
    unsafe {
        let _ = HeapFree(
            GetProcessHeap().unwrap(),
            HEAP_FLAGS(0),
            Some(pv.cast_const()),
        );
    }
}

unsafe extern "C" fn open(_: *mut u8, _: i32, _: i32) -> isize {
    -1
}
unsafe extern "C" fn read_write(_: isize, _: *mut c_void, _: u32) -> u32 {
    u32::MAX
}
unsafe extern "C" fn close(_: isize) -> i32 {
    -1
}
unsafe extern "C" fn seek(_: isize, _: i32, _: i32) -> i32 {
    -1
}

/// Loads cabinet.dll, enters it (FDICreate, which calls `alloc`), leaves it and unloads it,
/// until `stop`; then says so on `ended`.
fn load_and_unload(stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        // SAFETY: the DLL is let go on every path; its functions are called with the
        // signatures fdi.h gives them.
        unsafe {
            let dll = LoadLibraryW(w!("cabinet.dll")).unwrap();
            let create: Option<FdiCreate> =
                GetProcAddress(dll, s!("FDICreate")).map(|f| std::mem::transmute(f));
            let destroy: Option<FdiDestroy> =
                GetProcAddress(dll, s!("FDIDestroy")).map(|f| std::mem::transmute(f));
            if let (Some(create), Some(destroy)) = (create, destroy) {
                let mut erf = Erf::default();
                let fdi = create(
                    alloc, free, open, read_write, read_write, close, seek, -1, &mut erf,
                );
                if !fdi.is_null() {
                    destroy(fdi);
                }
            }
            let _ = FreeLibrary(dll);
        }
    }
}

#[test]
fn samples_of_a_thread_that_unloads_a_dll_name_its_frames_or_give_addresses() {
    // SAFETY: a lookup by name.
    let loaded_before = unsafe { GetModuleHandleW(w!("cabinet.dll")) }.is_ok();
    assert!(
        !loaded_before,
        "cabinet.dll is already loaded: the test would not unload it"
    );
    let stop = Arc::new(AtomicBool::new(false));
    let (ids, id) = channel();
    let (ended_tx, ended) = channel();
    let flag = Arc::clone(&stop);
    std::thread::Builder::new()
        .name("unload-loader".to_owned())
        .spawn(move || {
            ids.send(current_thread_id()).unwrap();
            load_and_unload(&flag);
            let _ = ended_tx.send(());
        })
        .unwrap();
    let target = id.recv_timeout(Duration::from_secs(5)).unwrap();
    let mut inside = 0usize;
    for _ in 0..SAMPLES {
        if let Ok(frames) = sample_native_stack(target, &mut ExportCache::new()) {
            if frames
                .iter()
                .any(|f| f.to_ascii_lowercase().starts_with("cabinet.dll!"))
            {
                inside += 1;
            }
        }
    }
    stop.store(true, Ordering::Relaxed);
    assert!(
        ended.recv_timeout(WAIT).is_ok(),
        "the loading thread never ended"
    );
    // The samples did reach the DLL's frames, so its table was read while it came and went.
    assert!(
        inside > 0,
        "no sample of {SAMPLES} named a cabinet.dll frame"
    );
}
