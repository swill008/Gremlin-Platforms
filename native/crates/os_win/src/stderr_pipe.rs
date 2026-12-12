// SPDX-License-Identifier: GPL-3.0-only

//! The error stream into a pipe (Python `gremlin/qt_log.py` `install`, `_attach_c_stderr`,
//! `_stop`; 01 S101, S98a): file 2 of the C library goes into a pipe a thread can read, so
//! everything written to the error stream reaches `qt.log` — Qt's messages, and what any
//! native library (a driver DLL) writes with the C library's `stderr`.
//!
//! In a program with no console (the installed exe) the C library's `stderr` starts with no
//! file at all (number -2), so moving file 2 alone would lose every such write. The stream is
//! then reopened onto the same pipe. It must be the C library already loaded, never a second
//! copy: the functions here are the ones this program is linked with.
//!
//! The reader (a thread, not here) calls [`Reader::read`] until it returns 0, and
//! [`Stopper::stop`] gives the stream back, which closes the pipe and ends the reading.

use std::ffi::c_void;
use std::io;

const O_BINARY: i32 = 0x8000;
const O_NOINHERIT: i32 = 0x80;
const O_WRONLY: i32 = 0x1;
const IONBF: i32 = 0x0004;
/// The pipe's size, as Python's `os.pipe()` (the C library's default).
const PIPE_SIZE: u32 = 4096;
/// The longest one read takes (Python `os.read(fd, 65536)`).
pub const READ_SIZE: usize = 65_536;

extern "C" {
    fn _dup(fd: i32) -> i32;
    fn _dup2(from: i32, to: i32) -> i32;
    fn _close(fd: i32) -> i32;
    fn _pipe(fds: *mut i32, size: u32, mode: i32) -> i32;
    fn _read(fd: i32, buffer: *mut u8, count: u32) -> i32;
    fn _write(fd: i32, buffer: *const u8, count: u32) -> i32;
    fn _fileno(stream: *mut c_void) -> i32;
    fn __acrt_iob_func(index: u32) -> *mut c_void;
    fn _wfreopen(path: *const u16, mode: *const u16, stream: *mut c_void) -> *mut c_void;
    fn setvbuf(stream: *mut c_void, buffer: *mut i8, mode: i32, size: usize) -> i32;
    fn _wopen(path: *const u16, flags: i32, ...) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A file number of the C library, closed on drop.
fn close(fd: i32) {
    // SAFETY: closing a file number this module opened; a bad number is refused.
    unsafe { _close(fd) };
}

/// Points file `fd` at the null device (Python `os.open(os.devnull, O_WRONLY)` + `dup2`).
fn point_at_null(fd: i32) {
    let name = wide("NUL");
    // SAFETY: `name` is NUL-terminated; the file number it returns is closed below.
    unsafe {
        let null = _wopen(name.as_ptr(), O_WRONLY);
        if null >= 0 {
            _dup2(null, fd);
            _close(null);
        }
    }
}

/// Python `_attach_c_stderr`: when the C library's `stderr` has no file of its own (number
/// other than 2, as in a program without a console), gives it one and makes that file the
/// pipe too. The file number it now uses; None when nothing was needed or it can't be done.
fn attach_c_stderr() -> Option<i32> {
    // SAFETY: the C library's own stream table; the stream pointer is valid for the call.
    unsafe {
        let stream = __acrt_iob_func(2);
        if stream.is_null() || _fileno(stream) == 2 {
            return None;
        }
        // The stream gets a file (the lowest free number), then that file becomes the pipe.
        let null = wide("NUL");
        let mode = wide("w");
        if _wfreopen(null.as_ptr(), mode.as_ptr(), stream).is_null() {
            return None;
        }
        let fd = _fileno(stream);
        if fd < 0 || _dup2(2, fd) != 0 {
            return None;
        }
        setvbuf(stream, std::ptr::null_mut(), IONBF, 0);
        Some(fd)
    }
}

/// The reading end of the error stream's pipe, with the console it came from.
#[derive(Debug)]
pub struct Reader {
    read_fd: i32,
    /// What file 2 was (the console, or none): the reader copies to it.
    console: Option<i32>,
}

/// What gives the error stream back.
#[derive(Debug)]
pub struct Stopper {
    /// A second copy of the console kept to give file 2 back.
    saved: Option<i32>,
    /// The C library stream's own file, when it had none.
    crt_fd: Option<i32>,
    stopped: bool,
}

/// Python `install`'s stream part: file 2 goes into a new pipe. Err when the pipe can't be
/// made or file 2 can't be moved (nothing changes then).
pub fn start() -> io::Result<(Reader, Stopper)> {
    // SAFETY: plain C library calls on file numbers; each one made here is closed on every
    // path below.
    unsafe {
        let console = match _dup(2) {
            fd if fd >= 0 => Some(fd),
            _ => None,
        };
        let mut fds = [0i32; 2];
        if _pipe(fds.as_mut_ptr(), PIPE_SIZE, O_BINARY | O_NOINHERIT) != 0 || _dup2(fds[1], 2) != 0
        {
            let error = io::Error::last_os_error();
            if let Some(fd) = console {
                _close(fd);
            }
            return Err(error);
        }
        _close(fds[1]);
        let crt_fd = attach_c_stderr();
        let saved = console.and_then(|fd| match _dup(fd) {
            copy if copy >= 0 => Some(copy),
            _ => None,
        });
        Ok((
            Reader {
                read_fd: fds[0],
                console,
            },
            Stopper {
                saved,
                crt_fd,
                stopped: false,
            },
        ))
    }
}

impl Reader {
    /// One read of the pipe, at most `buffer.len()` bytes; 0 once the pipe is closed (or on
    /// an error), which ends the reader.
    pub fn read(&self, buffer: &mut [u8]) -> usize {
        let count = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        // SAFETY: `buffer` holds `count` bytes; `read_fd` is open until drop.
        let got = unsafe { _read(self.read_fd, buffer.as_mut_ptr(), count) };
        usize::try_from(got).unwrap_or(0)
    }

    /// Copies a chunk to the console the stream had; false (and no more tries) when there
    /// was none or the write failed (Python `os.write(console, chunk)`).
    pub fn write_console(&mut self, chunk: &[u8]) -> bool {
        let Some(fd) = self.console else {
            return false;
        };
        let count = u32::try_from(chunk.len()).unwrap_or(u32::MAX);
        // SAFETY: `chunk` holds `count` bytes; `fd` is a console copy open until drop.
        let wrote = unsafe { _write(fd, chunk.as_ptr(), count) };
        if wrote < 0 {
            close(fd);
            self.console = None;
            return false;
        }
        true
    }
}

impl Drop for Reader {
    /// The reader has ended: its end of the pipe and the console copy close.
    fn drop(&mut self) {
        close(self.read_fd);
        if let Some(fd) = self.console.take() {
            close(fd);
        }
    }
}

impl Stopper {
    /// Python `_stop`: gives the error stream back: the C stream's copy of the pipe goes, and
    /// file 2 is the console again (or the null device when there was none), so the pipe's
    /// last writer closes and the reader ends. Safe to call twice.
    pub fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        if let Some(fd) = self.crt_fd.take() {
            point_at_null(fd);
        }
        match self.saved.take() {
            Some(saved) => {
                // SAFETY: both are open file numbers of this process.
                unsafe { _dup2(saved, 2) };
                close(saved);
            }
            None => point_at_null(2),
        }
    }
}

#[cfg(test)]
mod tests;
