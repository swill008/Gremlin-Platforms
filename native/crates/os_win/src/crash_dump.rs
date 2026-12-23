// SPDX-License-Identifier: GPL-3.0-only

//! A hard crash in native code (Qt, vJoy, ViGEm, the joystick driver) leaves a minidump
//! `crash-<time>.dmp` in the logs folder and one line in `crash.log` that names it
//! (decision D-RUST-J-CRASH, user 2026-12-12; the old program's `faulthandler` wrote
//! every thread's stack to `crash.log`, 01 S100). The dump holds every thread's stack and
//! registers, which the debugger reads with the `.pdb` files CI keeps.
//!
//! Every dump, a crash's and an on-request one ([`write_dump_now`], 13 S156), also lists the
//! open handles and the memory regions (01 S234), and holds no more memory contents.
//!
//! [`install`] sets the process's unhandled-exception filter once. A crash only appends to
//! `crash.log`; the program rotates it at the next start and keeps the newest crash dumps
//! ([`prune`]), after the previous-run check has read them (01 S249). Panics are not crashes:
//! the panic hook logs those.
//!
//! The filter runs after the crash, in the crashing thread, and uses no Rust heap, as
//! `faulthandler` did not allocate: everything it needs is made by [`install`] (the folder
//! path and the two buffers), the file names and the line are formatted into those buffers,
//! and the files are written with the Windows calls directly. (`MiniDumpWriteDump` itself
//! allocates inside Windows; that is outside this code.) The test counts the allocations
//! the filter's code makes.

use std::cell::UnsafeCell;
use std::fmt::{self, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, ERROR_FILE_EXISTS, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_ALWAYS,
};
use windows::Win32::System::Diagnostics::Debug::{
    MiniDumpNormal, MiniDumpWithFullMemoryInfo, MiniDumpWithHandleData, MiniDumpWithThreadInfo,
    MiniDumpWithUnloadedModules, MiniDumpWriteDump, SetUnhandledExceptionFilter,
    EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION, MINIDUMP_TYPE,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
};

/// The crash log's file name in the logs folder (01 S100).
pub const CRASH_LOG: &str = "crash.log";

mod keep;
pub use keep::{is_crash_dump, newest_first_key, prune, Pruned};

/// The most units a file path may have (folder plus name), made by [`install`].
const PATH_UNITS: usize = 1024;
/// The most bytes the `crash.log` line may have.
const LINE_BYTES: usize = 512;
/// How many names `crash-<time>-<n>.dmp` are tried before giving up.
const NAME_TRIES: u32 = 20;
/// `GENERIC_WRITE` and `FILE_APPEND_DATA`.
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_APPEND_DATA: u32 = 0x0000_0004;

/// Everything the filter needs, made once by [`install`]: the folder (with its closing
/// backslash) and the buffers the names and the line are formatted into. One crash at a
/// time uses the buffers (`WRITING`).
struct State {
    /// The folder as UTF-16, ending in a backslash, without a NUL.
    folder: Box<[u16]>,
    path: UnsafeCell<Box<[u16]>>,
    line: UnsafeCell<Box<[u8]>>,
}

// SAFETY: the buffers are touched only by the one crash that wins `WRITING` (or by a test
// that holds the only reference); the folder is never written.
unsafe impl Sync for State {}

static STATE: OnceLock<State> = OnceLock::new();
/// A second crash while the first is being written ends the process at once.
static WRITING: AtomicBool = AtomicBool::new(false);

/// A local date and time to the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

impl Stamp {
    /// Local time now (`GetLocalTime`).
    pub fn now() -> Stamp {
        // SAFETY: plain call that fills and returns a value.
        let t = unsafe { GetLocalTime() };
        Stamp {
            year: t.wYear,
            month: t.wMonth,
            day: t.wDay,
            hour: t.wHour,
            minute: t.wMinute,
            second: t.wSecond,
        }
    }

    /// `2026-12-12 09:30:05`, the log files' time format.
    pub fn text(&self) -> String {
        let mut text = String::new();
        let _ = write!(text, "{self}");
        text
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// Writes `crash-20261212-093005.dmp` (`-n` before the extension when `n` > 1).
fn write_dump_name(out: &mut impl fmt::Write, stamp: &Stamp, n: u32) -> fmt::Result {
    write!(
        out,
        "crash-{:04}{:02}{:02}-{:02}{:02}{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    )?;
    if n > 1 {
        write!(out, "-{n}")?;
    }
    out.write_str(".dmp")
}

/// `crash-20261212-093005.dmp`; `n` > 1 adds `-n` when the name is taken.
#[cfg(test)]
pub fn dump_file_name(stamp: &Stamp, n: u32) -> String {
    let mut name = String::new();
    let _ = write_dump_name(&mut name, stamp, n);
    name
}

/// What the line says about the dump.
pub enum DumpResult<'a> {
    /// The dump's file name (UTF-16, as it was made).
    Written(&'a [u16]),
    /// The Windows error that stopped it.
    Failed(u32),
}

/// Writes the one `crash.log` line, without its newline: when, what crashed and the dump
/// that holds the stacks.
pub fn write_crash_line(
    out: &mut impl fmt::Write,
    stamp: &Stamp,
    code: u32,
    address: u64,
    thread: u32,
    dump: DumpResult<'_>,
) -> fmt::Result {
    write!(
        out,
        "{stamp} Crash in native code: exception {code:#010X} at {address:#x} on thread {thread}; "
    )?;
    match dump {
        DumpResult::Written(name) => {
            out.write_str("minidump ")?;
            for unit in char::decode_utf16(name.iter().copied()) {
                out.write_char(unit.unwrap_or(char::REPLACEMENT_CHARACTER))?;
            }
            Ok(())
        }
        DumpResult::Failed(error) => write!(out, "no minidump (error {error:#010X})"),
    }
}

/// The line as text, for a dump file name and no error (tests and tools).
#[cfg(test)]
pub fn crash_line(stamp: &Stamp, code: u32, address: u64, thread: u32, dump: &str) -> String {
    let name: Vec<u16> = dump.encode_utf16().collect();
    let mut line = String::new();
    let _ = write_crash_line(
        &mut line,
        stamp,
        code,
        address,
        thread,
        DumpResult::Written(&name),
    );
    line
}

/// A fixed buffer of UTF-16 units that formatting writes into.
struct Wide<'a> {
    buf: &'a mut [u16],
    len: usize,
}

impl fmt::Write for Wide<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for unit in s.encode_utf16() {
            *self.buf.get_mut(self.len).ok_or(fmt::Error)? = unit;
            self.len += 1;
        }
        Ok(())
    }
}

/// A fixed buffer of bytes that formatting writes into.
struct Bytes<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl fmt::Write for Bytes<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        self.buf
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// Makes the crash filter write into `folder` (the logs folder, made if missing). The
/// first call decides the folder; later calls keep it. Err when the folder can't be made or
/// its path is too long for the buffers.
pub fn install(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut units: Vec<u16> = {
        use std::os::windows::ffi::OsStrExt;
        folder.as_os_str().encode_wide().collect()
    };
    if units.last() != Some(&u16::from(b'\\')) {
        units.push(u16::from(b'\\'));
    }
    if units.len() + 64 > PATH_UNITS {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the logs folder's path is too long for the crash filter",
        ));
    }
    let state = State {
        folder: units.into_boxed_slice(),
        path: UnsafeCell::new(vec![0u16; PATH_UNITS].into_boxed_slice()),
        line: UnsafeCell::new(vec![0u8; LINE_BYTES].into_boxed_slice()),
    };
    if STATE.set(state).is_ok() {
        // SAFETY: `filter` is a plain function with the filter's signature.
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }
    Ok(())
}

/// Formats `folder + name` into `path` as a NUL-terminated path; false when it does not fit.
fn format_path(
    path: &mut [u16],
    folder: &[u16],
    name: impl FnOnce(&mut Wide<'_>) -> fmt::Result,
) -> bool {
    if folder.len() + 1 > path.len() {
        return false;
    }
    path[..folder.len()].copy_from_slice(folder);
    let mut wide = Wide {
        buf: &mut path[folder.len()..],
        len: 0,
    };
    if name(&mut wide).is_err() {
        return false;
    }
    let end = folder.len() + wide.len;
    match path.get_mut(end) {
        Some(slot) => {
            *slot = 0;
            true
        }
        None => false,
    }
}

/// Writes the dump and the line for one crash. Uses the buffers `install` made and no heap.
/// `info` is what Windows gave the filter (null in the allocation test).
fn write_crash(state: &State, info: *const EXCEPTION_POINTERS) {
    let stamp = Stamp::now();
    // SAFETY: Windows passes a valid pointer to the filter; None when it is null.
    let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
    let code = record.map_or(0, |r| r.ExceptionCode.0 as u32);
    let address = record.map_or(0, |r| r.ExceptionAddress as usize as u64);
    // SAFETY: plain query.
    let thread = unsafe { GetCurrentThreadId() };
    // SAFETY: the one crash that holds `WRITING` is the only user of the buffers.
    let path = unsafe { &mut *state.path.get() };
    // SAFETY: as above.
    let line = unsafe { &mut *state.line.get() };

    // The dump: the first free name, then the dump into it.
    let mut result: Result<usize, u32> = Err(0);
    for n in 1..=NAME_TRIES {
        if !format_path(path, &state.folder, |w| write_dump_name(w, &stamp, n)) {
            break;
        }
        // SAFETY: `path` is NUL-terminated; the handle is closed below.
        let created = unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                GENERIC_WRITE,
                FILE_SHARE_READ,
                None,
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        match created {
            Ok(file) if file != INVALID_HANDLE_VALUE => {
                result = dump_into(file, info, thread)
                    .map(|()| path.iter().position(|u| *u == 0).unwrap_or(0));
                // SAFETY: `file` is ours and is closed once.
                let _ = unsafe { CloseHandle(file) };
                break;
            }
            Err(error) if error.code() == ERROR_FILE_EXISTS.to_hresult() => {}
            Err(error) => {
                result = Err(error.code().0 as u32);
                break;
            }
            Ok(_) => break,
        }
    }

    // The line, written into its buffer; the name is the part of `path` after the folder.
    let end = {
        let mut bytes = Bytes {
            buf: &mut line[..],
            len: 0,
        };
        let name_end = *result.as_ref().unwrap_or(&0);
        let dump = match result {
            Ok(_) => DumpResult::Written(&path[state.folder.len()..name_end]),
            Err(error) => DumpResult::Failed(error),
        };
        let _ = write_crash_line(&mut bytes, &stamp, code, address, thread, dump);
        let _ = bytes.write_char('\n');
        bytes.len
    };

    // crash.log, appended to: its path goes into the same buffer.
    if format_path(path, &state.folder, |w| w.write_str(CRASH_LOG)) {
        // SAFETY: `path` is NUL-terminated; the handle is closed below.
        let opened = unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                FILE_APPEND_DATA,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        if let Ok(file) = opened {
            if file != INVALID_HANDLE_VALUE {
                let mut written = 0u32;
                // SAFETY: `file` is open for appending; the bytes outlive the call.
                let _ = unsafe { WriteFile(file, Some(&line[..end]), Some(&mut written), None) };
                // SAFETY: `file` is ours and is closed once.
                let _ = unsafe { CloseHandle(file) };
            }
        }
    }
}

/// What every dump holds (01 S234, setting 9 a): the threads, the unloaded modules, the list of
/// open handles and the list of memory regions. No more memory contents than a normal
/// minidump: the stream lists name files and regions, they do not copy file or heap data.
fn dump_type() -> MINIDUMP_TYPE {
    MiniDumpNormal
        | MiniDumpWithThreadInfo
        | MiniDumpWithUnloadedModules
        | MiniDumpWithHandleData
        | MiniDumpWithFullMemoryInfo
}

/// `program-20261212-093005.dmp`, the name of an on-request dump in the diagnostics folder
/// (13 S156); `n` > 1 adds `-n` when the name is taken.
pub fn on_request_name(stamp: &Stamp, n: u32) -> String {
    let mut name = String::new();
    let _ = write!(
        name,
        "program-{:04}{:02}{:02}-{:02}{:02}{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    );
    if n > 1 {
        let _ = write!(name, "-{n}");
    }
    name.push_str(".dmp");
    name
}

/// Writes a dump of this running process into a new file at `path` (13 S156) and answers its
/// size in bytes. No exception is recorded. Call it from a helper thread, never the window
/// thread: Windows stops the other threads while it writes. Err names the Windows error; a
/// file that exists is never overwritten, and a failed dump leaves no file.
pub fn write_dump_now(path: &Path) -> Result<u64, String> {
    use std::os::windows::io::AsRawHandle;
    if let Some(folder) = path.parent().filter(|f| !f.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|e| format!("cannot make the folder ({e})"))?;
    }
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("cannot create the dump file ({e})"))?;
    let handle = HANDLE(file.as_raw_handle());
    let written = dump_into(handle, std::ptr::null(), 0);
    let size = file.metadata().map(|m| m.len());
    drop(file);
    match (written, size) {
        (Ok(()), Ok(size)) => Ok(size),
        (Err(code), _) => {
            let _ = std::fs::remove_file(path);
            Err(format!("MiniDumpWriteDump failed (error {code:#010X})"))
        }
        (Ok(()), Err(e)) => {
            let _ = std::fs::remove_file(path);
            Err(format!("cannot read the dump's size ({e})"))
        }
    }
}

/// The dump itself into an open file; Err is the Windows error.
fn dump_into(file: HANDLE, info: *const EXCEPTION_POINTERS, thread: u32) -> Result<(), u32> {
    let exception = MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: thread,
        ExceptionPointers: info.cast_mut(),
        ClientPointers: false.into(),
    };
    // SAFETY: this process, a file we hold open for writing, and the exception pointers
    // Windows gave this thread (or none); all outlive the call.
    unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            file,
            dump_type(),
            if info.is_null() {
                None
            } else {
                Some(&exception)
            },
            None,
            None,
        )
    }
    .map_err(|e| e.code().0 as u32)
}

/// The unhandled-exception filter: write the dump and the line, then let the process end
/// (`EXCEPTION_EXECUTE_HANDLER`).
unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
    if !WRITING.swap(true, Ordering::SeqCst) {
        if let Some(state) = STATE.get() {
            write_crash(state, info);
        }
    }
    1
}

#[cfg(test)]
mod stream_tests;
#[cfg(test)]
mod tests;
