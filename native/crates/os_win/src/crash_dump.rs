// SPDX-License-Identifier: GPL-3.0-only

//! A hard crash in native code (Qt, vJoy, ViGEm, the joystick driver) leaves a minidump
//! `crash-<time>.dmp` in the logs folder and one line in `crash.log` that names it
//! (decision D-RUST-J-CRASH, user 2026-12-12; replaces Python's `faulthandler`, which wrote
//! every thread's stack to `crash.log`, 01 S100). The dump holds every thread's stack and
//! registers, which the debugger reads with the `.pdb` files CI keeps.
//!
//! [`install`] sets the process's unhandled-exception filter once. `crash.log` is appended
//! to, so an earlier crash is kept. Panics are not crashes: the panic hook logs those.
//!
//! The filter runs after the crash, in the crashing thread. It allocates (the file name and
//! the line); a crash that corrupted the heap can therefore stop it before it writes
//! anything. Python's `faulthandler` avoided allocating, so this is a known difference.

use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::{
    MiniDumpNormal, MiniDumpWithThreadInfo, MiniDumpWithUnloadedModules, MiniDumpWriteDump,
    SetUnhandledExceptionFilter, EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
};

/// The crash log's file name in the logs folder (01 S100).
pub const CRASH_LOG: &str = "crash.log";

/// The logs folder the filter writes to; set once by [`install`].
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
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
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// `crash-20261212-093005.dmp`; `n` > 1 adds `-n` when the name is taken.
pub fn dump_file_name(stamp: &Stamp, n: u32) -> String {
    let base = format!(
        "crash-{:04}{:02}{:02}-{:02}{:02}{:02}",
        stamp.year, stamp.month, stamp.day, stamp.hour, stamp.minute, stamp.second
    );
    if n > 1 {
        format!("{base}-{n}.dmp")
    } else {
        format!("{base}.dmp")
    }
}

/// The one `crash.log` line: when, what crashed and the dump that holds the stacks.
/// `dump` is None when the dump could not be written (`error` says why).
pub fn crash_line(
    stamp: &Stamp,
    code: u32,
    address: u64,
    thread: u32,
    dump: Result<&str, &str>,
) -> String {
    let what = match dump {
        Ok(name) => format!("minidump {name}"),
        Err(error) => format!("no minidump ({error})"),
    };
    format!(
        "{} Crash in native code: exception {code:#010X} at {address:#x} on thread {thread}; {what}",
        stamp.text()
    )
}

/// Makes the crash filter write into `folder` (the logs folder, made if missing). The
/// first call decides the folder; later calls keep it.
pub fn install(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    if FOLDER.set(folder.to_owned()).is_ok() {
        // SAFETY: `filter` is a plain function with the filter's signature.
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }
    Ok(())
}

/// The first free `crash-<time>[-n].dmp` in `folder`, created for writing.
fn create_dump_file(folder: &Path, stamp: &Stamp) -> Result<(std::fs::File, String), String> {
    for n in 1..=20 {
        let name = dump_file_name(stamp, n);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&name))
        {
            Ok(file) => return Ok((file, name)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free file name".to_owned())
}

/// Writes the dump and the line for one crash into `folder`.
fn write_crash(folder: &Path, info: *const EXCEPTION_POINTERS) {
    let stamp = Stamp::now();
    // SAFETY: Windows passes a valid pointer to the filter; None when it is null.
    let record = unsafe { info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) };
    let code = record.map_or(0, |r| r.ExceptionCode.0 as u32);
    let address = record.map_or(0, |r| r.ExceptionAddress as usize as u64);
    // SAFETY: plain query.
    let thread = unsafe { GetCurrentThreadId() };
    let dump = create_dump_file(folder, &stamp).and_then(|(file, name)| {
        let exception = MINIDUMP_EXCEPTION_INFORMATION {
            ThreadId: thread,
            ExceptionPointers: info.cast_mut(),
            ClientPointers: false.into(),
        };
        // SAFETY: this process, a file we hold open for writing, and the exception pointers
        // Windows gave this thread; all outlive the call.
        let written = unsafe {
            MiniDumpWriteDump(
                GetCurrentProcess(),
                GetCurrentProcessId(),
                HANDLE(file.as_raw_handle()),
                MiniDumpNormal | MiniDumpWithThreadInfo | MiniDumpWithUnloadedModules,
                if info.is_null() {
                    None
                } else {
                    Some(&exception)
                },
                None,
                None,
            )
        };
        written.map(|()| name).map_err(|e| e.message())
    });
    let line = crash_line(
        &stamp,
        code,
        address,
        thread,
        dump.as_deref().map_err(String::as_str),
    );
    if let Ok(mut log) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(CRASH_LOG))
    {
        let _ = writeln!(log, "{line}");
    }
}

/// The unhandled-exception filter: write the dump and the line, then let the process end
/// (`EXCEPTION_EXECUTE_HANDLER`).
unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
    if !WRITING.swap(true, Ordering::SeqCst) {
        if let Some(folder) = FOLDER.get() {
            write_crash(folder, info);
        }
    }
    1
}

#[cfg(test)]
mod tests;
