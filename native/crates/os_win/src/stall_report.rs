// SPDX-License-Identifier: GPL-3.0-only

//! What Windows says about a stuck window thread, as plain text blocks (wait chain,
//! native stack, CPU, Windows facts; 01 S113). The watchdog (`gremlin_app::watchdog`) writes them into system.log
//! when the main loop has not selected for 5 s.
//!
//! Every function runs on the watchdog thread, never the thread it looks at, never panics and
//! never fails: a call that doesn't work gives "... not available (reason)" in that block's
//! place. Waits are real and bounded ([`Event::wait_timeout`]).
//!
//! Several threads may read at once (two Save Diagnostics "Running now" reads, `program.stacks`,
//! the watchdog): wait-chain reads take turns across the process (`WAIT_CHAIN_TURN`, at most
//! [`WAIT_CHAIN_WAIT`]; Windows' wait-chain set-up is not safe beside another open session),
//! and one thread at a time stops another for a stack copy (`SUSPEND_LOCK`).
//!
//! The native stack (Windows x64): the thread is suspended only to copy its registers and
//! stack; walking and naming happen after it is resumed, on the copy, so nothing that may take
//! a lock runs while it is stopped. The old `faulthandler` stacks of every thread were interpreter
//! frames; the Rust program has none, so [`thread_stacks_block`] gives one native sample of
//! every thread in the process instead (frames named by the nearest function their module
//! exports). A module's headers, export table and unwind table are read with
//! ReadProcessMemory, never through a pointer, as it may be unloaded while its frames are
//! walked or named.
//!
//! Lock owners (01 S243, test builds only): built with `gremlin_core`'s `lock-owners` switch,
//! [`thread_stacks_block`] ends with the threads that wait for the program's own lock, the lock,
//! where each waits and the thread holding it (`gremlin_core::sync::lock_waits`, read after
//! every thread is resumed). A release build keeps no lock records, so the block is never there.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, HMODULE, HWND, LPARAM};
use windows::Win32::System::Diagnostics::Debug::{
    CloseThreadWaitChainSession, GetThreadContext, GetThreadWaitChain, OpenThreadWaitChainSession,
    ReadProcessMemory, RtlLookupFunctionEntry, StackWalk64, ADDRESS_MODE, CONTEXT,
    CONTEXT_FULL_AMD64, OPEN_THREAD_WAIT_CHAIN_SESSION_FLAGS, STACKFRAME64, WAITCHAIN_NODE_INFO,
    WAIT_CHAIN_THREAD_OPTIONS, WCT_MAX_NODE_COUNT,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription,
    GetThreadTimes, OpenThread, ResumeThread, SuspendThread, THREAD_ACCESS_RIGHTS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GetClassNameW, GetGUIThreadInfo, GUITHREADINFO,
};

use gremlin_core::clock::Clock;
use gremlin_core::sync::{lock, lock_waits, Event};

/// Frames kept per native sample.
pub const NATIVE_FRAMES: usize = 48;
/// The gap between the main thread's two native samples.
pub const NATIVE_SAMPLE_GAP: Duration = Duration::from_millis(300);
/// The most stack copied from a suspended thread.
pub const STACK_COPY_MAX: usize = 512 * 1024;
/// How long the thread's CPU time is measured.
pub const CPU_WINDOW: Duration = Duration::from_millis(500);

const OBJECT_TYPES: [&str; 12] = [
    "CriticalSection",
    "SendMessage",
    "Mutex",
    "Alpc",
    "Com",
    "ThreadWait",
    "ProcessWait",
    "Thread",
    "ComActivation",
    "Unknown",
    "SocketIo",
    "SmbIo",
];
const OBJECT_STATUSES: [&str; 10] = [
    "NoAccess",
    "Running",
    "Blocked",
    "PidOnly",
    "PidOnlyRpcss",
    "Owned",
    "NotOwned",
    "Abandoned",
    "Unknown",
    "Error",
];
/// `THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION`.
const THREAD_SAMPLE_ACCESS: u32 = 0x0002 | 0x0008 | 0x0040;
const THREAD_QUERY_LIMITED_INFORMATION: u32 = 0x0800;
const MACHINE_AMD64: u32 = 0x8664;

fn enum_name(names: &[&str], value: u32) -> String {
    usize::try_from(value)
        .ok()
        .and_then(|v| v.checked_sub(1))
        .and_then(|i| names.get(i))
        .map_or_else(|| format!("#{value}"), |s| (*s).to_owned())
}

/// One node of a wait chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitNode {
    pub kind: u32,
    pub status: u32,
    /// `(process id, thread id)` of a Thread node.
    pub thread: Option<(u32, u32)>,
    /// The lock object's name (empty for none).
    pub object: String,
}

/// The "Main thread wait chain (Windows):" block, one line per node.
pub fn format_wait_chain(
    nodes: &[WaitNode],
    is_cycle: bool,
    own_pid: u32,
    thread_names: &HashMap<u32, String>,
) -> String {
    let mut lines = vec!["Main thread wait chain (Windows):".to_owned()];
    for n in nodes {
        let kind = enum_name(&OBJECT_TYPES, n.kind);
        let status = enum_name(&OBJECT_STATUSES, n.status);
        let mut text = format!("  {kind}, {status}");
        if kind == "Thread" {
            if let Some((pid, tid)) = n.thread {
                if pid == own_pid {
                    text += &format!(", this process, thread {tid}");
                    if let Some(name) = thread_names.get(&tid) {
                        text += &format!(" ({name})");
                    }
                } else {
                    text += &format!(", process {pid}, thread {tid}");
                }
            }
        } else if !n.object.is_empty() {
            text += &format!(", {}", n.object);
        }
        lines.push(text);
    }
    if is_cycle {
        lines.push("  deadlock cycle".to_owned());
    }
    lines.join("\n")
}

/// One holder at a time across the process, taken with a bounded wait (real time).
struct Turn {
    busy: Mutex<bool>,
    free: Condvar,
}

/// Held while a [`Turn`] is had; dropping it frees the turn.
struct TurnGuard<'a>(&'a Turn);

impl Turn {
    const fn new() -> Self {
        Self {
            busy: Mutex::new(false),
            free: Condvar::new(),
        }
    }

    /// The turn within `wait`; None while another thread keeps it that long.
    fn take(&self, wait: Duration) -> Option<TurnGuard<'_>> {
        let busy = lock(&self.busy);
        let (mut busy, _) = self
            .free
            .wait_timeout_while(busy, wait, |b| *b)
            .unwrap_or_else(PoisonError::into_inner);
        if *busy {
            return None;
        }
        *busy = true;
        Some(TurnGuard(self))
    }
}

impl Drop for TurnGuard<'_> {
    fn drop(&mut self) {
        *lock(&self.0.busy) = false;
        // Every waiter checks again; one takes the turn, the rest wait on.
        self.0.free.notify_all();
    }
}

/// Windows' wait-chain calls, one session at a time in the process. OpenThreadWaitChainSession
/// runs advapi32's set-up until its two calibrations have both worked (the first open of the
/// process, and every open after one failed: a calibration fails when its helper thread is seen
/// waiting for anything else, e.g. suspended by a stack sample), and the set-up empties the table
/// of open sessions. Another thread's open session is then lost: its GetThreadWaitChain fails
/// and its CloseThreadWaitChainSession writes through a null pointer (0xC0000005, the crash of
/// two overlapping Save Diagnostics reads, 2026-12-23; `tests/wait_chain_threads.rs`).
static WAIT_CHAIN_TURN: Turn = Turn::new();
/// How long a wait-chain read waits for another one to end (a read takes a few ms, the first of
/// the process about 0.2 s).
pub const WAIT_CHAIN_WAIT: Duration = Duration::from_secs(5);

fn query_wait_chain(thread_id: u32) -> Result<(Vec<WaitNode>, bool), String> {
    let Some(_turn) = WAIT_CHAIN_TURN.take(WAIT_CHAIN_WAIT) else {
        return Err(format!(
            "another wait-chain read is still running after {} s",
            WAIT_CHAIN_WAIT.as_secs()
        ));
    };
    // SAFETY: the session handle is closed on every path; the node array is sized to the
    // count passed in. No other session is open meanwhile (`WAIT_CHAIN_TURN`).
    unsafe {
        let session = OpenThreadWaitChainSession(OPEN_THREAD_WAIT_CHAIN_SESSION_FLAGS(0), None);
        if session.is_null() {
            return Err("OpenThreadWaitChainSession failed".to_owned());
        }
        let mut nodes = vec![WAITCHAIN_NODE_INFO::default(); WCT_MAX_NODE_COUNT as usize];
        let mut count = WCT_MAX_NODE_COUNT;
        let mut cycle = windows::core::BOOL(0);
        let got = GetThreadWaitChain(
            session,
            None,
            WAIT_CHAIN_THREAD_OPTIONS(0xF),
            thread_id,
            &mut count,
            nodes.as_mut_ptr(),
            &mut cycle,
        );
        CloseThreadWaitChainSession(session);
        got.map_err(|e| format!("GetThreadWaitChain failed ({e})"))?;
        let shown = (count.min(WCT_MAX_NODE_COUNT)) as usize;
        let list = nodes
            .iter()
            .take(shown)
            .map(|n| {
                let kind = n.ObjectType.0 as u32;
                let is_thread = enum_name(&OBJECT_TYPES, kind) == "Thread";
                if is_thread {
                    let t = n.Anonymous.ThreadObject;
                    WaitNode {
                        kind,
                        status: n.ObjectStatus.0 as u32,
                        thread: Some((t.ProcessId, t.ThreadId)),
                        object: String::new(),
                    }
                } else {
                    let name = n.Anonymous.LockObject.ObjectName;
                    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                    WaitNode {
                        kind,
                        status: n.ObjectStatus.0 as u32,
                        thread: None,
                        object: String::from_utf16_lossy(&name[..end]),
                    }
                }
            })
            .collect();
        Ok((list, cycle.as_bool()))
    }
}

/// What Windows reports the thread is waiting on, as plain text. Never fails.
pub fn wait_chain_block(thread_id: u32, thread_names: &HashMap<u32, String>) -> String {
    match query_wait_chain(thread_id) {
        // SAFETY: no arguments.
        Ok((nodes, cycle)) => format_wait_chain(
            &nodes,
            cycle,
            unsafe { GetCurrentProcessId() },
            thread_names,
        ),
        Err(e) => format!("Main thread wait chain: not available ({e})"),
    }
}

// --- native stack ---

struct Capture {
    context: Box<CONTEXT>,
    stack: Vec<u8>,
    start: u64,
}

fn open_thread(tid: u32, access: u32) -> Result<HANDLE, String> {
    // SAFETY: plain call; the handle is closed by the caller.
    unsafe { OpenThread(THREAD_ACCESS_RIGHTS(access), false, tid) }
        .map_err(|e| format!("OpenThread failed ({e})"))
}

/// Suspends the thread, copies its registers and stack, resumes it. Everything that allocates
/// is made before the thread is stopped.
fn capture(tid: u32) -> Result<Capture, String> {
    // SAFETY: no arguments.
    if tid == unsafe { GetCurrentThreadId() } {
        return Err("can't sample the watchdog thread itself".to_owned());
    }
    let handle = open_thread(tid, THREAD_SAMPLE_ACCESS)?;
    let mut context = Box::new(CONTEXT::default());
    context.ContextFlags = CONTEXT_FULL_AMD64;
    let mut stack = vec![0u8; STACK_COPY_MAX];
    let mut info = MEMORY_BASIC_INFORMATION::default();
    let mut start = 0u64;
    let mut length = 0usize;
    let mut got_context = false;
    let stopping = lock(&SUSPEND_LOCK);
    // SAFETY: the thread is resumed on every path; only syscalls run while it is stopped.
    let suspended = unsafe { SuspendThread(handle) };
    if suspended != u32::MAX {
        unsafe {
            got_context = GetThreadContext(handle, &mut *context).is_ok();
            let rsp = context.Rsp;
            if got_context
                && VirtualQuery(
                    Some(rsp as *const c_void),
                    &mut info,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                ) != 0
            {
                let end = (info.BaseAddress as u64).saturating_add(info.RegionSize as u64);
                if end > rsp {
                    length = usize::try_from(end - rsp)
                        .unwrap_or(STACK_COPY_MAX)
                        .min(STACK_COPY_MAX);
                    start = rsp;
                    let mut read = 0usize;
                    let ok = ReadProcessMemory(
                        GetCurrentProcess(),
                        rsp as *const c_void,
                        stack.as_mut_ptr().cast(),
                        length,
                        Some(&mut read),
                    )
                    .is_ok();
                    length = if ok { read } else { 0 };
                }
            }
            ResumeThread(handle);
        }
    }
    drop(stopping);
    // SAFETY: the handle came from OpenThread.
    unsafe {
        let _ = CloseHandle(handle);
    }
    if suspended == u32::MAX {
        return Err("SuspendThread failed".to_owned());
    }
    if !got_context {
        return Err("GetThreadContext failed".to_owned());
    }
    if length == 0 {
        return Err("stack pointer outside the stack".to_owned());
    }
    stack.truncate(length);
    Ok(Capture {
        context,
        stack,
        start,
    })
}

thread_local! {
    /// The copied stack the walk's memory reads come from: (start address, bytes).
    static WALK_COPY: RefCell<(u64, Vec<u8>)> = const { RefCell::new((0, Vec::new())) };
}

/// dbghelp is single-threaded.
pub(crate) static WALK_LOCK: Mutex<()> = Mutex::new(());

/// One thread at a time stops another: two samplers (two Running now reads, `program.stacks`,
/// the freeze report) that suspend each other at the same moment would both stay suspended.
/// Held only across one capture's syscalls; no sampler stops the thread holding it.
static SUSPEND_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn module_of(address: u64) -> usize {
    let mut handle = HMODULE::default();
    // SAFETY: FROM_ADDRESS treats the pointer as an address, not a name.
    let ok = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            windows::core::PCWSTR(address as *const u16),
            &mut handle,
        )
    };
    if ok.is_ok() {
        handle.0 as usize
    } else {
        0
    }
}

unsafe extern "system" fn read_memory(
    _process: HANDLE,
    address: u64,
    buffer: *mut c_void,
    size: u32,
    done: *mut u32,
) -> windows::core::BOOL {
    let size_u = size as usize;
    let from_copy = WALK_COPY.with(|c| {
        let c = c.borrow();
        let (start, bytes) = (&c.0, &c.1);
        if *start <= address && address + u64::from(size) <= *start + bytes.len() as u64 {
            let offset = (address - *start) as usize;
            // SAFETY: the range was checked against the copy; `buffer` holds `size` bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr().add(offset), buffer.cast(), size_u)
            };
            true
        } else {
            false
        }
    });
    if from_copy {
        if !done.is_null() {
            // SAFETY: StackWalk64 passes a valid out pointer.
            unsafe { *done = size };
        }
        return true.into();
    }
    let mut got = 0usize;
    // SAFETY: a failed read of another address returns an error, not a fault.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            buffer,
            size_u,
            Some(&mut got),
        )
    };
    if ok.is_err() {
        return false.into();
    }
    if !done.is_null() {
        // SAFETY: as above.
        unsafe { *done = got as u32 };
    }
    true.into()
}

thread_local! {
    /// The function-table entry last handed to dbghelp, a copy (begin, end, unwind data):
    /// dbghelp reads it before it asks again, as with its own SymFunctionTableAccess64 buffer,
    /// and the module it came from may be unloaded meanwhile.
    static WALK_ENTRY: Cell<[u32; 3]> = const { Cell::new([0; 3]) };
}

/// A function-table entry's three words from its 12 bytes.
fn entry_words(bytes: &[u8]) -> [u32; 3] {
    let words = u32s(bytes);
    [0, 1, 2].map(|i| words.get(i).copied().unwrap_or(0))
}

/// The unwind entry of `address` in the image at `base`, found in its exception table through
/// [`peek_bytes`] the way RtlLookupFunctionEntry finds it (an entry whose unwind data has the
/// low bit set points to the entry to use).
fn image_function_entry(base: usize, address: u64) -> Option<[u32; 3]> {
    let (rva, size) = data_directory(image_headers(base)?, 3)?;
    let target = u32::try_from(address.checked_sub(base as u64)?).ok()?;
    let entry = |at: usize| peek_bytes(at, 12).map(|b| entry_words(&b));
    let (mut low, mut high) = (0usize, size / 12);
    while low < high {
        let mid = low + (high - low) / 2;
        let [begin, end, unwind] = entry(base + rva + 12 * mid)?;
        if target < begin {
            high = mid;
        } else if target >= end {
            low = mid + 1;
        } else if unwind & 1 != 0 {
            return entry(base + (unwind & !1) as usize);
        } else {
            return Some([begin, end, unwind]);
        }
    }
    None
}

unsafe extern "system" fn function_table(_process: HANDLE, address: u64) -> *mut c_void {
    let base = module_of(address);
    let found = if base != 0 {
        image_function_entry(base, address)
    } else {
        // Code outside any image (a JIT's own table): looked up by Windows, copied out.
        let mut image = 0u64;
        // SAFETY: a lookup in the process's unwind tables.
        let entry = unsafe { RtlLookupFunctionEntry(address, &mut image, None) };
        (!entry.is_null())
            .then(|| peek_bytes(entry as usize, 12))
            .flatten()
            .map(|b| entry_words(&b))
    };
    match found {
        Some(copy) => WALK_ENTRY.with(|e| {
            e.set(copy);
            e.as_ptr().cast()
        }),
        None => std::ptr::null_mut(),
    }
}

unsafe extern "system" fn module_base(_process: HANDLE, address: u64) -> u64 {
    module_of(address) as u64
}

/// The addresses of a walk over the copied stack (reads outside it go to
/// `ReadProcessMemory`, which fails safely).
fn walk(capture: Capture) -> Vec<u64> {
    let Capture {
        mut context,
        stack,
        start,
    } = capture;
    WALK_COPY.with(|c| *c.borrow_mut() = (start, stack));
    let mut frame = STACKFRAME64::default();
    frame.AddrPC.Offset = context.Rip;
    frame.AddrFrame.Offset = context.Rsp;
    frame.AddrStack.Offset = context.Rsp;
    let flat = ADDRESS_MODE(3);
    frame.AddrPC.Mode = flat;
    frame.AddrFrame.Mode = flat;
    frame.AddrStack.Mode = flat;
    let mut pcs: Vec<u64> = Vec::new();
    let _guard = lock(&WALK_LOCK);
    for _ in 0..NATIVE_FRAMES {
        // SAFETY: the callbacks only read the copy and this process; the context is ours.
        let ok = unsafe {
            StackWalk64(
                MACHINE_AMD64,
                GetCurrentProcess(),
                HANDLE::default(),
                &mut frame,
                (&mut *context as *mut CONTEXT).cast(),
                Some(read_memory),
                Some(function_table),
                Some(module_base),
                None,
            )
        };
        if !ok.as_bool() {
            break;
        }
        let pc = frame.AddrPC.Offset;
        if pc == 0 || (pcs.last() == Some(&pc) && frame.AddrStack.Offset == 0) {
            break;
        }
        pcs.push(pc);
    }
    WALK_COPY.with(|c| *c.borrow_mut() = (0, Vec::new()));
    pcs
}

type Exports = (String, Vec<u64>, Vec<String>);

/// The export tables read while one report is made: built lazily per module, dropped when its
/// block is written (each block makes its own cache; a sampled stack touches dozens of modules, tens of thousands of names).
#[derive(Default)]
pub struct ExportCache(HashMap<usize, Exports>);

impl ExportCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many modules' tables are held.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.0.len()
    }
}

/// `len` bytes of this process at `address`; None when any of them can't be read. A module is
/// only ever read this way, never through a pointer: another thread may unload it while a
/// sample is walked or named, and ReadProcessMemory then fails where a plain read faults.
/// Windows' wait-chain call loads user32.dll and frees it again on every read; in a process
/// that has no window code of its own (the VM's `wait_chain_threads` test, 2026-12-23) a stack
/// sample beside such a read named frames of a module that was gone a moment later, and the
/// read of its export names faulted (0xC0000005; `tests/stack_sample_unload.rs`).
fn peek_bytes(address: usize, len: usize) -> Option<Vec<u8>> {
    let mut bytes = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: a read of this process into a buffer of `len` bytes; an unreadable range gives
    // an error, not a fault.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            bytes.as_mut_ptr().cast(),
            len,
            Some(&mut got),
        )
    };
    (ok.is_ok() && got == len).then_some(bytes)
}

fn peek_u16(address: usize) -> Option<u16> {
    peek_bytes(address, 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn peek_u32(address: usize) -> Option<u32> {
    peek_bytes(address, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u32s(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect()
}

/// The most functions or names read from one export table (ordinals are 16 bits).
const EXPORTS_MAX: usize = 0x1_0000;
/// The longest export name read.
const EXPORT_NAME_MAX: usize = 256;
const PAGE: usize = 0x1000;

/// The address of a 64-bit image's NT headers at `base`; None for anything else.
fn image_headers(base: usize) -> Option<usize> {
    if peek_u16(base)? != 0x5A4D {
        return None;
    }
    let nt = base + peek_u32(base + 0x3C)? as usize;
    (peek_u32(nt)? == 0x4550 && peek_u16(nt + 24)? == 0x20B).then_some(nt)
}

/// `(rva, size)` of data directory `index` of the image whose NT headers are at `nt`.
fn data_directory(nt: usize, index: usize) -> Option<(usize, usize)> {
    let at = nt + 24 + 112 + 8 * index;
    Some((peek_u32(at)? as usize, peek_u32(at + 4)? as usize))
}

/// `(file name, sorted export addresses, their names)` of the module at `base`, parsed from its
/// export table on the first lookup of a report and borrowed after that.
fn module_exports(cache: &mut ExportCache, base: usize) -> &Exports {
    cache.0.entry(base).or_insert_with(|| read_exports(base))
}

/// The module's file name and exports; no exports when its table can't be read (the module was
/// unloaded meanwhile: its frames are then `module+0xoff`).
fn read_exports(base: usize) -> Exports {
    let mut buf = [0u16; 520];
    // SAFETY: `base` came from the loader; an unloaded one gives 0.
    let n = unsafe { GetModuleFileNameW(Some(HMODULE(base as *mut c_void)), &mut buf) } as usize;
    let full = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
    let name = if n == 0 {
        format!("0x{base:x}")
    } else {
        full.rsplit(['\\', '/']).next().unwrap_or(&full).to_owned()
    };
    let mut pairs = export_pairs(base).unwrap_or_default();
    pairs.sort();
    let (addrs, names): (Vec<u64>, Vec<String>) = pairs.into_iter().unzip();
    (name, addrs, names)
}

/// The export table of the image at `base` as `(address, name)`, read through [`peek_bytes`];
/// None when any part of it can't be read.
fn export_pairs(base: usize) -> Option<Vec<(u64, String)>> {
    let (exp_rva, exp_size) = data_directory(image_headers(base)?, 0)?;
    if exp_rva == 0 {
        return Some(Vec::new());
    }
    let dir = base + exp_rva;
    let ordinal_base = peek_u32(dir + 16)?;
    let n_funcs = (peek_u32(dir + 20)? as usize).min(EXPORTS_MAX);
    let n_names = (peek_u32(dir + 24)? as usize).min(EXPORTS_MAX);
    let funcs = u32s(&peek_bytes(
        base + peek_u32(dir + 28)? as usize,
        4 * n_funcs,
    )?);
    let name_rvas = u32s(&peek_bytes(
        base + peek_u32(dir + 32)? as usize,
        4 * n_names,
    )?);
    let ords = peek_bytes(base + peek_u32(dir + 36)? as usize, 2 * n_names)?;
    // The names are in the export data in every linked image: one read for all of them.
    let block = peek_bytes(dir, exp_size).unwrap_or_default();
    let mut by_index: HashMap<usize, String> = HashMap::new();
    for (rva, index) in name_rvas.iter().zip(ords.as_chunks::<2>().0) {
        let rva = *rva as usize;
        let from_block = rva
            .checked_sub(exp_rva)
            .and_then(|start| block.get(start..))
            .map(|rest| &rest[..rest.len().min(EXPORT_NAME_MAX)])
            .and_then(|rest| rest.iter().position(|b| *b == 0).map(|end| &rest[..end]));
        let text = match from_block {
            Some(text) => String::from_utf8_lossy(text).into_owned(),
            None => export_name(base + rva)?,
        };
        by_index.insert(usize::from(u16::from_le_bytes(*index)), text);
    }
    let mut pairs = Vec::new();
    for (i, rva) in funcs.iter().enumerate() {
        let rva = *rva as usize;
        // forwarders point into the export table: skip them
        if rva != 0 && !(exp_rva..exp_rva + exp_size).contains(&rva) {
            let label = by_index
                .remove(&i)
                .unwrap_or_else(|| format!("#{}", u64::from(ordinal_base) + i as u64));
            pairs.push(((base + rva) as u64, label));
        }
    }
    Some(pairs)
}

/// The export name at `at` (at most [`EXPORT_NAME_MAX`] bytes), read a page at a time.
fn export_name(at: usize) -> Option<String> {
    let mut text = Vec::new();
    let mut next = at;
    while text.len() < EXPORT_NAME_MAX {
        let room = (PAGE - next % PAGE).min(EXPORT_NAME_MAX - text.len());
        let chunk = peek_bytes(next, room)?;
        if let Some(end) = chunk.iter().position(|b| *b == 0) {
            text.extend_from_slice(&chunk[..end]);
            break;
        }
        text.extend_from_slice(&chunk);
        next += room;
    }
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// `module!nearest_export+0xoff` for a code address in this process.
fn name_address(cache: &mut ExportCache, address: u64) -> String {
    let base = module_of(address);
    if base == 0 {
        return format!("0x{address:x}");
    }
    let (name, addrs, names) = module_exports(cache, base);
    describe(name, addrs, names, base, address)
}

/// The text for `address` against one module's table.
fn describe(name: &str, addrs: &[u64], names: &[String], base: usize, address: u64) -> String {
    let after = addrs.partition_point(|a| *a <= address);
    match after.checked_sub(1) {
        Some(i) => format!("{name}!{}+0x{:x}", names[i], address - addrs[i]),
        None => format!("{name}+0x{:x}", address - base as u64),
    }
}

/// One sample of a thread's native stack as code addresses, innermost first (the freeze
/// sampler names them itself, `freeze_sample`).
pub fn sample_native_pcs(thread_id: u32) -> Result<Vec<u64>, String> {
    let pcs = walk(capture(thread_id)?);
    if pcs.is_empty() {
        return Err("no frames".to_owned());
    }
    Ok(pcs)
}

/// The full path of the module loaded at `base` ("" when Windows doesn't say).
pub(crate) fn module_path(base: usize) -> String {
    let mut buf = [0u16; 520];
    // SAFETY: `base` came from the loader.
    let n = unsafe { GetModuleFileNameW(Some(HMODULE(base as *mut c_void)), &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

/// One sample of a thread's native stack, innermost first, named through the block's `cache`.
pub fn sample_native_stack(thread_id: u32, cache: &mut ExportCache) -> Result<Vec<String>, String> {
    let pcs = walk(capture(thread_id)?);
    if pcs.is_empty() {
        return Err("no frames".to_owned());
    }
    Ok(pcs.into_iter().map(|pc| name_address(cache, pc)).collect())
}

/// The thread's native stack, sampled `samples` times about [`NATIVE_SAMPLE_GAP`] apart (a loop
/// changes between samples, one long call doesn't).
pub fn native_stack_block(thread_id: u32, samples: usize) -> String {
    let mut lines = vec![format!(
        "Main thread native stack (Windows, {samples} samples):"
    )];
    let mut errors: Vec<String> = Vec::new();
    let mut cache = ExportCache::new();
    for i in 0..samples {
        if i > 0 {
            Event::new().wait_timeout(NATIVE_SAMPLE_GAP);
        }
        lines.push(format!("  Sample {}:", i + 1));
        match sample_native_stack(thread_id, &mut cache) {
            Ok(frames) => lines.extend(frames.into_iter().map(|f| format!("    {f}"))),
            Err(e) => {
                lines.push(format!("    not available ({e})"));
                errors.push(e);
            }
        }
    }
    if samples > 0 && errors.len() == samples {
        return format!("Main thread native stack: not available ({})", errors[0]);
    }
    lines.join("\n")
}

/// The id of every thread of this process.
pub fn process_thread_ids() -> Vec<u32> {
    let mut ids = Vec::new();
    // SAFETY: the snapshot handle is closed; the entry's size is set before use.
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

/// The name a thread was given (`std::thread::Builder::name`), if any.
pub fn thread_name(thread_id: u32) -> Option<String> {
    let handle = open_thread(thread_id, THREAD_QUERY_LIMITED_INFORMATION).ok()?;
    // SAFETY: the description is freed with LocalFree, the handle is closed.
    unsafe {
        let described = GetThreadDescription(handle);
        let _ = CloseHandle(handle);
        let text = described.ok()?;
        let name = text.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        name.filter(|n| !n.is_empty())
    }
}

/// Every thread but the caller, with its name and one native sample (the
/// `thread_stacks`: "Threads: ..." and every thread's stack), then, in a test build, the
/// threads that wait for the program's own lock (01 S243).
pub fn thread_stacks_block() -> String {
    // SAFETY: no arguments.
    let me = unsafe { GetCurrentThreadId() };
    let ids: Vec<u32> = process_thread_ids()
        .into_iter()
        .filter(|t| *t != me)
        .collect();
    let names: Vec<String> = ids
        .iter()
        .map(|t| {
            format!(
                "{} = 0x{t:08x}",
                thread_name(*t).unwrap_or_else(|| "(unnamed)".to_owned())
            )
        })
        .collect();
    let mut out = vec![format!("Threads: {}", names.join(", "))];
    let mut cache = ExportCache::new();
    for tid in ids {
        let label = thread_name(tid).unwrap_or_else(|| "(unnamed)".to_owned());
        out.push(format!("Thread 0x{tid:08x} ({label}):"));
        match sample_native_stack(tid, &mut cache) {
            Ok(frames) => out.extend(frames.into_iter().map(|f| format!("  {f}"))),
            Err(e) => out.push(format!("  not available ({e})")),
        }
    }
    let waits = lock_waits_block(&lock_waits());
    if !waits.is_empty() {
        out.push(waits);
    }
    out.join("\n")
}

/// "Lock waits (test build):" and one indented line per thread that waits for the program's
/// own lock (01 S243); empty for none.
fn lock_waits_block(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut out = vec!["Lock waits (test build):".to_owned()];
    out.extend(lines.iter().map(|line| format!("  {line}")));
    out.join("\n")
}

// --- thread facts ---

fn thread_cpu_ms(handle: HANDLE) -> Result<(f64, f64), String> {
    let mut times = [windows::Win32::Foundation::FILETIME::default(); 4];
    let [creation, exit, kernel, user] = &mut times;
    // SAFETY: four valid out pointers.
    unsafe { GetThreadTimes(handle, creation, exit, kernel, user) }
        .map_err(|e| format!("GetThreadTimes failed ({e})"))?;
    let ms = |f: &windows::Win32::Foundation::FILETIME| {
        ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 10_000.0
    };
    Ok((ms(&times[2]), ms(&times[3])))
}

/// The thread's kernel and user CPU time over [`CPU_WINDOW`]: kernel time means busy in
/// Windows, user time busy in Qt or the program.
pub fn cpu_block(thread_id: u32, clock: &dyn Clock) -> String {
    let run = || -> Result<String, String> {
        let handle = open_thread(thread_id, THREAD_QUERY_LIMITED_INFORMATION)?;
        let result = (|| {
            let (k0, u0) = thread_cpu_ms(handle)?;
            let t0 = clock.monotonic();
            Event::new().wait_timeout(CPU_WINDOW);
            let (k1, u1) = thread_cpu_ms(handle)?;
            let took = (clock.monotonic().saturating_sub(t0))
                .as_secs_f64()
                .max(0.001);
            let (kernel, user) = (k1 - k0, u1 - u0);
            let pct = (kernel + user) / (took * 1000.0) * 100.0;
            Ok(format!(
                "Main thread CPU over {} s: kernel {kernel:.0} ms, user {user:.0} ms ({pct:.0} % of one core)",
                CPU_WINDOW.as_secs_f64()
            ))
        })();
        // SAFETY: the handle came from OpenThread.
        unsafe {
            let _ = CloseHandle(handle);
        }
        result
    };
    run().unwrap_or_else(|e| format!("Main thread CPU: not available ({e})"))
}

unsafe extern "system" fn each_window(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    // SAFETY: `lparam` is the address of the Vec `windows_block` passed.
    let classes = unsafe { &mut *(lparam.0 as *mut Vec<String>) };
    let mut buf = [0u16; 256];
    // SAFETY: a window handle from the enumeration.
    let n = unsafe { GetClassNameW(hwnd, &mut buf) }.max(0) as usize;
    classes.push(String::from_utf16_lossy(&buf[..n.min(buf.len())]));
    true.into()
}

/// The top-level windows the thread owns (class names) and its GUI state flags and window
/// handles.
pub fn windows_block(thread_id: u32) -> String {
    let mut classes: Vec<String> = Vec::new();
    // SAFETY: the callback only pushes onto `classes`, which outlives the call.
    unsafe {
        let _ = EnumThreadWindows(
            thread_id,
            Some(each_window),
            LPARAM((&mut classes as *mut Vec<String>) as isize),
        );
    }
    let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &classes {
        *counted.entry(c.as_str()).or_default() += 1;
    }
    let listed = counted
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines = vec![format!("Main thread windows: {} ({listed})", classes.len())];
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info`'s size is set.
    match unsafe { GetGUIThreadInfo(thread_id, &mut info) } {
        Ok(()) => {
            let h = |w: HWND| w.0 as usize;
            lines.push(format!(
                "Main thread GUI state: flags 0x{:X}, active {:#x}, focus {:#x}, capture {:#x}, menu {:#x}, move/size {:#x}",
                info.flags.0,
                h(info.hwndActive),
                h(info.hwndFocus),
                h(info.hwndCapture),
                h(info.hwndMenuOwner),
                h(info.hwndMoveSize),
            ));
        }
        Err(e) => lines.push(format!(
            "Main thread GUI state: not available (GetGUIThreadInfo failed ({e}))"
        )),
    }
    lines.join("\n")
}

/// The calling thread's id (the window thread, when called there).
pub fn current_thread_id() -> u32 {
    // SAFETY: no arguments.
    unsafe { GetCurrentThreadId() }
}

#[cfg(test)]
mod lock_tests;

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    fn node(kind: u32, status: u32) -> WaitNode {
        WaitNode {
            kind,
            status,
            thread: None,
            object: String::new(),
        }
    }

    #[test]
    fn the_wait_chain_has_one_line_per_node_with_python_words() {
        let mut thread = node(8, 3);
        thread.thread = Some((10, 77));
        let mut lock_node = node(3, 7);
        lock_node.object = "Local\\x".to_owned();
        let mut other = node(8, 3);
        other.thread = Some((99, 5));
        let names = HashMap::from([(77u32, "window".to_owned())]);
        let text = format_wait_chain(&[lock_node, thread, other, node(42, 99)], true, 10, &names);
        assert_eq!(
            text,
            "Main thread wait chain (Windows):\n  Mutex, NotOwned, Local\\x\n  Thread, Blocked, this process, thread 77 (window)\n  Thread, Blocked, process 99, thread 5\n  #42, #99\n  deadlock cycle"
        );
    }

    #[test]
    fn a_thread_that_does_not_exist_gives_not_available_not_a_failure() {
        let text = native_stack_block(0xFFFF_FFF0, 2);
        assert!(
            text.starts_with("Main thread native stack: not available ("),
            "{text}"
        );
        assert!(cpu_block(0xFFFF_FFF0, &*gremlin_core::clock::program())
            .starts_with("Main thread CPU: not available ("));
    }

    #[test]
    fn a_sleeping_thread_is_sampled_with_frames_and_resumed() {
        let (tx, rx) = mpsc::channel();
        let done = std::sync::Arc::new(Event::new());
        let stop = done.clone();
        let handle = std::thread::Builder::new()
            .name("stall-report-sleeper".to_owned())
            .spawn(move || {
                let _ = tx.send(current_thread_id());
                stop.wait_timeout(Duration::from_secs(20));
            });
        let tid = rx.recv_timeout(Duration::from_secs(5)).unwrap_or(0);
        assert_ne!(tid, 0);
        let frames = sample_native_stack(tid, &mut ExportCache::new());
        let wait = windows_block(tid);
        let cpu = cpu_block(tid, &*gremlin_core::clock::program());
        let named = thread_name(tid);
        done.set();
        if let Ok(h) = handle {
            let _ = h.join();
        }
        let frames = frames.unwrap_or_default();
        assert!(frames.len() >= 2, "{frames:?}");
        assert!(frames.iter().any(|f| f.contains('!')), "{frames:?}");
        assert!(wait.starts_with("Main thread windows: 0"), "{wait}");
        assert!(cpu.contains("kernel"), "{cpu}");
        assert_eq!(named.as_deref(), Some("stall-report-sleeper"));
    }

    #[test]
    fn a_lookup_borrows_the_table() {
        let here = a_lookup_borrows_the_table as *const () as usize as u64;
        let base = module_of(here);
        assert_ne!(base, 0);
        let mut cache = ExportCache::new();
        let first = module_exports(&mut cache, base) as *const Exports;
        let second = module_exports(&mut cache, base) as *const Exports;
        assert_eq!(first, second, "a second lookup must borrow, not copy");
        assert_eq!(cache.len(), 1);
    }

    /// The address of `name` exported by the loaded module `module`.
    fn export_of(module: windows::core::PCWSTR, name: windows::core::PCSTR) -> u64 {
        use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
        // SAFETY: lookups by name in a loaded module.
        unsafe {
            GetModuleHandleW(module)
                .ok()
                .and_then(|m| GetProcAddress(m, name))
        }
        .map_or(0, |f| f as usize as u64)
    }

    #[test]
    fn exports_read_through_read_process_memory_name_a_function() {
        let at = export_of(
            windows::core::w!("ntdll.dll"),
            windows::core::s!("RtlLookupFunctionEntry"),
        );
        assert_ne!(at, 0);
        let named = name_address(&mut ExportCache::new(), at + 4);
        assert!(named.ends_with("!RtlLookupFunctionEntry+0x4"), "{named}");
        assert!(
            named.to_ascii_lowercase().starts_with("ntdll.dll!"),
            "{named}"
        );
    }

    #[test]
    fn a_module_that_is_gone_reads_as_no_exports_not_a_fault() {
        use windows::Win32::System::Memory::{
            VirtualAlloc, VirtualFree, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS,
        };
        // SAFETY: a region reserved and let go at once: its address is not mapped after.
        let gone = unsafe {
            let at = VirtualAlloc(None, 0x1_0000, MEM_RESERVE, PAGE_NOACCESS);
            assert!(!at.is_null());
            VirtualFree(at, 0, MEM_RELEASE).unwrap();
            at as usize
        };
        let (name, addrs, names) = read_exports(gone);
        assert_eq!(name, format!("0x{gone:x}"));
        assert!(addrs.is_empty() && names.is_empty());
        assert_eq!(image_function_entry(gone, gone as u64 + 0x10), None);
    }

    #[test]
    fn the_unwind_entry_read_is_the_one_windows_finds() {
        let ntdll = export_of(windows::core::w!("ntdll.dll"), windows::core::s!("NtClose"));
        let here = the_unwind_entry_read_is_the_one_windows_finds as *const () as usize as u64;
        for at in [here, here + 8, ntdll, ntdll + 4] {
            let mut image = 0u64;
            // SAFETY: a lookup of loaded code; the entry is read at once.
            let windows = unsafe {
                let e = RtlLookupFunctionEntry(at, &mut image, None);
                assert!(!e.is_null(), "{at:#x}");
                [
                    (*e).BeginAddress,
                    (*e).EndAddress,
                    (*e).Anonymous.UnwindData,
                ]
            };
            assert_eq!(image as usize, module_of(at));
            assert_eq!(
                image_function_entry(module_of(at), at),
                Some(windows),
                "{at:#x}"
            );
        }
    }

    #[test]
    fn an_address_is_named_from_the_nearest_export_below_it() {
        let names = vec!["Alpha".to_owned(), "#7".to_owned()];
        let addrs = [0x1000u64, 0x2000];
        assert_eq!(
            describe("m.dll", &addrs, &names, 0x800, 0x2010),
            "m.dll!#7+0x10"
        );
        assert_eq!(
            describe("m.dll", &addrs, &names, 0x800, 0x1000),
            "m.dll!Alpha+0x0"
        );
        assert_eq!(
            describe("m.dll", &addrs, &names, 0x800, 0x900),
            "m.dll+0x100"
        );
    }

    #[test]
    fn a_turn_held_elsewhere_is_refused_after_the_wait_and_had_once_it_is_freed() {
        static TURN: Turn = Turn::new();
        let held = TURN.take(Duration::ZERO);
        assert!(held.is_some());
        let (tx, rx) = mpsc::channel();
        let other = std::thread::Builder::new()
            .name("stall-report-turn".to_owned())
            .spawn(move || {
                let refused = TURN.take(Duration::from_millis(50)).is_none();
                let _ = tx.send(refused);
                let had = TURN.take(Duration::from_secs(10)).is_some();
                let _ = tx.send(had);
            });
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(true));
        drop(held);
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(true));
        if let Ok(h) = other {
            let _ = h.join();
        }
    }

    #[test]
    fn a_wait_chain_read_waits_while_another_has_the_turn() {
        let held = WAIT_CHAIN_TURN.take(WAIT_CHAIN_WAIT);
        assert!(held.is_some());
        let (tx, rx) = mpsc::channel();
        let me = current_thread_id();
        let reader = std::thread::Builder::new()
            .name("stall-report-wait-chain-reader".to_owned())
            .spawn(move || {
                let _ = tx.send(wait_chain_block(me, &HashMap::new()));
            });
        // Still waiting for the turn while it is held here.
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
        drop(held);
        let text = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_default();
        assert!(
            text.starts_with("Main thread wait chain (Windows):\n"),
            "{text}"
        );
        if let Ok(h) = reader {
            let _ = h.join();
        }
    }

    #[test]
    fn the_block_of_every_thread_lists_names() {
        let text = thread_stacks_block();
        assert!(text.starts_with("Threads: "), "{text}");
    }
}
