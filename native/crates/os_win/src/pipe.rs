// SPDX-License-Identifier: GPL-3.0-only

//! gremlin-pipe 1 over Windows named pipes: Listener, connect, Connection and
//! write_private_file. The Rust twin of `gremlin/pipe_wire.py`; frames, MACs
//! and handshake messages are in `gremlin_core::wire`.
//!
//! Every wait is bounded: OS waits are at most WAIT_SLICE_MS and wake on the
//! object's close event; a stop flag is polled between slices.

use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use gremlin_core::wire::{
    self, check_client_answer, check_server_answer, check_server_hello, client_answer, decode_body,
    encode_frame, frame_len, server_hello, server_ok, server_refusal, too_large, Frame, PipeError,
    PipeErrorCode, FRAME_HARD_CAP, HANDSHAKE_FRAME_MAX, IO_TIMEOUT, NONCE_BYTES,
};
use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND,
    ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, ERROR_SEM_TIMEOUT, GENERIC_READ, GENERIC_WRITE,
    HANDLE, HLOCAL, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT, WIN32_ERROR,
};
#[cfg(test)]
use windows::Win32::Security::Authorization::GetNamedSecurityInfoW;
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW, GetSecurityInfo,
    SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::{
    CreateDirectoryW, CreateFileW, ReadFile, WriteFile, CREATE_NEW, FILE_ATTRIBUTE_NORMAL,
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    GetNamedPipeServerProcessId, WaitNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcessToken, ResetEvent, SetEvent,
    WaitForMultipleObjects, WaitForSingleObject,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const PIPE_BUFFER: u32 = 64 * 1024;
/// Longest single OS wait; stop flags are polled between slices.
const WAIT_SLICE_MS: u64 = 100;
/// How long a cancelled I/O may take to finish.
const CANCEL_WAIT_MS: u32 = 2000;
const READ_CHUNK: usize = 64 * 1024;
const REFUSE_TIMEOUT: Duration = Duration::from_secs(1);

// ---------------------------------------------------------------------------
// Small helpers

/// An owned kernel handle, closed on drop.
#[derive(Debug)]
struct Handle(HANDLE);

// SAFETY: a kernel handle is a process-wide value; the calls made on it here
// (I/O, wait, set, cancel, close) are thread-safe in the OS.
unsafe impl Send for Handle {}
// SAFETY: as above; no Rust-side state is shared through it.
unsafe impl Sync for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0 .0.is_null() {
            // SAFETY: the handle is owned by this value and closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

fn win32_code(e: &windows::core::Error) -> u32 {
    let h = e.code().0 as u32;
    if h & 0xFFFF_0000 == 0x8007_0000 {
        h & 0xFFFF
    } else {
        h
    }
}

fn last_error() -> u32 {
    // SAFETY: reads the calling thread's last-error value.
    unsafe { GetLastError() }.0
}

fn os_error(what: &str, code: u32) -> PipeError {
    let text = windows::core::Error::from_hresult(WIN32_ERROR(code).to_hresult()).message();
    PipeError::os(format!("{what} failed: {text}"), code)
}

fn closed(text: &str) -> PipeError {
    PipeError::new(PipeErrorCode::Closed, text)
}

fn is_closed_error(code: u32) -> bool {
    [
        ERROR_BROKEN_PIPE,
        ERROR_NO_DATA,
        ERROR_PIPE_NOT_CONNECTED,
        ERROR_OPERATION_ABORTED,
    ]
    .iter()
    .any(|e| e.0 == code)
}

fn new_event() -> Result<Handle, PipeError> {
    // SAFETY: an unnamed manual-reset event with default security.
    unsafe { CreateEventW(None, true, false, None) }
        .map(Handle)
        .map_err(|e| os_error("CreateEventW", win32_code(&e)))
}

fn set_event(h: &Handle) {
    // SAFETY: `h` is a live event handle owned by the caller.
    let _ = unsafe { SetEvent(h.0) };
}

/// Monotonic milliseconds for pipe deadlines (real kernel waits, so the
/// OS tick, not a virtual clock).
fn tick_ms() -> u64 {
    // SAFETY: no arguments, no state.
    unsafe { GetTickCount64() }
}

#[derive(Clone, Copy)]
struct Deadline(Option<u64>);

impl Deadline {
    fn after(d: Option<Duration>) -> Self {
        Deadline(d.map(|d| tick_ms().saturating_add(d.as_millis().min(u64::MAX as u128) as u64)))
    }

    /// Milliseconds for the next OS wait, or None when the deadline passed.
    fn slice_ms(self) -> Option<u32> {
        match self.0 {
            None => Some(WAIT_SLICE_MS as u32),
            Some(at) => {
                let left = at.saturating_sub(tick_ms());
                if left == 0 {
                    None
                } else {
                    Some(left.min(WAIT_SLICE_MS) as u32)
                }
            }
        }
    }

    fn left(self) -> Duration {
        match self.0 {
            None => IO_TIMEOUT,
            Some(at) => Duration::from_millis(at.saturating_sub(tick_ms())),
        }
    }
}

fn wait_two(a: &Handle, b: &Handle, ms: u32) -> Result<Option<usize>, PipeError> {
    let handles = [a.0, b.0];
    // SAFETY: both handles are live events owned by the caller for the call.
    let rc: WAIT_EVENT = unsafe { WaitForMultipleObjects(&handles, false, ms) };
    if rc == WAIT_OBJECT_0 {
        Ok(Some(0))
    } else if rc.0 == WAIT_OBJECT_0.0 + 1 {
        Ok(Some(1))
    } else if rc == WAIT_TIMEOUT {
        Ok(None)
    } else {
        Err(os_error("WaitForMultipleObjects", last_error()))
    }
}

/// A fresh nonce as 64 lowercase hex characters.
pub fn new_nonce() -> Result<String, PipeError> {
    let mut raw = [0u8; NONCE_BYTES];
    getrandom::fill(&mut raw).map_err(|e| {
        PipeError::os(
            format!("random bytes failed: {e}"),
            e.raw_os_error().unwrap_or(0) as u32,
        )
    })?;
    Ok(wire::nonce_hex(&raw))
}

/// Never-freed memory for an I/O the kernel may still write to.
fn leak_io(ov: Box<OVERLAPPED>, buf: &mut Vec<u8>) {
    Box::leak(ov);
    std::mem::forget(std::mem::take(buf));
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// Security

/// The current process user's SID as text (S-1-5-21-...).
pub fn current_user_sid() -> Result<String, PipeError> {
    static SID: OnceLock<String> = OnceLock::new();
    if let Some(s) = SID.get() {
        return Ok(s.clone());
    }
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this process; `token` receives a new handle.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|e| os_error("OpenProcessToken", win32_code(&e)))?;
    let token = Handle(token);
    let mut size = 0u32;
    // SAFETY: size query with no buffer; the expected error is ignored.
    let _ = unsafe { GetTokenInformation(token.0, TokenUser, None, 0, &mut size) };
    // u64 storage keeps the SID pointer inside TOKEN_USER aligned.
    let mut buf = vec![0u64; (size as usize).div_ceil(8).max(1)];
    // SAFETY: `buf` holds at least `size` bytes and outlives the call.
    unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            size,
            &mut size,
        )
    }
    .map_err(|e| os_error("GetTokenInformation", win32_code(&e)))?;
    // SAFETY: the call above filled `buf` with a TOKEN_USER.
    let user = unsafe { &*(buf.as_ptr().cast::<TOKEN_USER>()) };
    let mut text = PWSTR::null();
    // SAFETY: the SID points into `buf`, alive here; `text` is freed below.
    unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) }
        .map_err(|e| os_error("ConvertSidToStringSidW", win32_code(&e)))?;
    // SAFETY: `text` is a NUL-terminated string from the call above.
    let sid = unsafe { text.to_string() }.unwrap_or_default();
    // SAFETY: `text` was allocated with LocalAlloc by the OS.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    Ok(SID.get_or_init(|| sid).clone())
}

/// A SID in its full `S-1-...` form. SDDL writes well-known SIDs as aliases
/// ("BA", "SY", "LA"); this turns any of them into the long text so two SIDs
/// compare equal when they are the same account.
pub fn canonical_sid(text: &str) -> Result<String, PipeError> {
    let mut sid = PSID::default();
    // SAFETY: `text` is a live HSTRING; `sid` receives a LocalAlloc'd SID freed below.
    unsafe { ConvertStringSidToSidW(&HSTRING::from(text), &mut sid) }
        .map_err(|e| os_error("ConvertStringSidToSidW", win32_code(&e)))?;
    let mut out = PWSTR::null();
    // SAFETY: `sid` is the valid SID from the call above; `out` is freed below.
    let res = unsafe { ConvertSidToStringSidW(sid, &mut out) };
    // SAFETY: `sid` was allocated with LocalAlloc by the OS and is not used again.
    unsafe { LocalFree(Some(HLOCAL(sid.0))) };
    res.map_err(|e| os_error("ConvertSidToStringSidW", win32_code(&e)))?;
    // SAFETY: `out` is a NUL-terminated string from the call above.
    let canon = unsafe { out.to_string() }.unwrap_or_default();
    // SAFETY: `out` was allocated with LocalAlloc by the OS.
    unsafe { LocalFree(Some(HLOCAL(out.0.cast()))) };
    Ok(canon)
}

/// A self-relative security descriptor made from SDDL, freed on drop.
struct SecurityDescriptor {
    ptr: PSECURITY_DESCRIPTOR,
}

// SAFETY: the descriptor is read-only after creation and owned by this value.
unsafe impl Send for SecurityDescriptor {}
// SAFETY: as above.
unsafe impl Sync for SecurityDescriptor {}

impl SecurityDescriptor {
    fn new(sddl: &str) -> Result<Self, PipeError> {
        let mut ptr = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `ptr` receives a LocalAlloc'd descriptor, freed on drop.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &mut ptr,
                None,
            )
        }
        .map_err(|e| {
            os_error(
                "ConvertStringSecurityDescriptorToSecurityDescriptorW",
                win32_code(&e),
            )
        })?;
        Ok(Self { ptr })
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.ptr.0,
            bInheritHandle: false.into(),
        }
    }

    fn dacl(&self) -> Result<*mut ACL, PipeError> {
        let mut present = windows::core::BOOL::default();
        let mut defaulted = windows::core::BOOL::default();
        let mut dacl: *mut ACL = std::ptr::null_mut();
        // SAFETY: the descriptor is valid while `self` lives; the DACL points into it.
        unsafe { GetSecurityDescriptorDacl(self.ptr, &mut present, &mut dacl, &mut defaulted) }
            .map_err(|e| os_error("GetSecurityDescriptorDacl", win32_code(&e)))?;
        Ok(dacl)
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.ptr.0.is_null() {
            // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW.
            unsafe { LocalFree(Some(HLOCAL(self.ptr.0))) };
        }
    }
}

/// The pipe's SDDL: the current user, plus administrators when asked.
pub fn pipe_sddl(allow_admins: bool) -> Result<String, PipeError> {
    let mut sddl = format!("D:P(A;;GA;;;{})", current_user_sid()?);
    if allow_admins {
        sddl.push_str("(A;;GA;;;BA)");
    }
    Ok(sddl)
}

/// Makes the new folder `path` with a protected DACL made from `sddl` (Python 3.13
/// `os.mkdir(path, 0o700)` on Windows, which `tempfile.mkdtemp` uses). Fails when the
/// folder exists.
pub fn create_private_dir(path: &Path, sddl: &str) -> Result<(), PipeError> {
    let sd = SecurityDescriptor::new(sddl)?;
    let sa = sd.attributes();
    let target = path.as_os_str().to_string_lossy().into_owned();
    // SAFETY: `sa` and the descriptor live for the call.
    unsafe { CreateDirectoryW(&HSTRING::from(target.as_str()), Some(&sa)) }
        .map_err(|e| os_error("CreateDirectoryW", win32_code(&e)))
}

/// The DACL of a file or folder as the OS holds it (SDDL text), read back with
/// GetNamedSecurityInfoW. Tests use it to check who may open a folder.
#[cfg(test)]
pub fn path_dacl_sddl(path: &Path) -> Result<String, PipeError> {
    let target = path.as_os_str().to_string_lossy().into_owned();
    let mut psd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: `psd` receives a descriptor allocated by the OS, freed below.
    let rc = unsafe {
        GetNamedSecurityInfoW(
            &HSTRING::from(target.as_str()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut psd,
        )
    };
    if rc.0 != 0 {
        return Err(os_error("GetNamedSecurityInfoW", rc.0));
    }
    let mut text = PWSTR::null();
    // SAFETY: `psd` is the valid descriptor from the call above.
    let converted = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            psd,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            None,
        )
    };
    // SAFETY: allocated by GetNamedSecurityInfoW with LocalAlloc.
    unsafe { LocalFree(Some(HLOCAL(psd.0))) };
    converted.map_err(|e| {
        os_error(
            "ConvertSecurityDescriptorToStringSecurityDescriptorW",
            win32_code(&e),
        )
    })?;
    // SAFETY: `text` is a NUL-terminated string from the call above.
    let sddl = unsafe { text.to_string() }.unwrap_or_default();
    // SAFETY: allocated with LocalAlloc by the OS.
    unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
    Ok(sddl)
}

/// Writes `data` to `path` readable by the current user only: a new file in
/// the same folder made with a protected current-user DACL replaces `path`,
/// then the DACL is set again on the final name.
pub fn write_private_file(path: &Path, data: &[u8]) -> Result<(), PipeError> {
    let mut suffix = [0u8; 6];
    getrandom::fill(&mut suffix)
        .map_err(|e| PipeError::os(format!("random bytes failed: {e}"), 0))?;
    let target = path.as_os_str().to_string_lossy().into_owned();
    let tmp = format!(
        "{target}.{}.tmp",
        suffix
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let sd = SecurityDescriptor::new(&format!("D:P(A;;FA;;;{})", current_user_sid()?))?;
    let sa = sd.attributes();
    // SAFETY: `sa` and the descriptor live for the call; CREATE_NEW never opens an existing file.
    let h = unsafe {
        CreateFileW(
            &HSTRING::from(tmp.as_str()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            Some(&sa),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .map(Handle)
    .map_err(|e| os_error("CreateFileW", win32_code(&e)))?;
    let mut done = 0usize;
    while done < data.len() {
        let mut written = 0u32;
        let end = (done + (1 << 30)).min(data.len());
        // SAFETY: synchronous write from a live slice to an open handle.
        if let Err(e) = unsafe { WriteFile(h.0, Some(&data[done..end]), Some(&mut written), None) }
        {
            drop(h);
            let _ = std::fs::remove_file(&tmp);
            return Err(os_error("WriteFile", win32_code(&e)));
        }
        done += written as usize;
    }
    drop(h);
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(PipeError::os(
            format!("replacing {target} failed: {e}"),
            e.raw_os_error().unwrap_or(0) as u32,
        ));
    }
    let dacl = sd.dacl()?;
    // SAFETY: the DACL points into `sd`, alive for the call.
    let err = unsafe {
        SetNamedSecurityInfoW(
            &HSTRING::from(target.as_str()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(dacl),
            None,
        )
    };
    if err.0 != 0 {
        return Err(os_error("SetNamedSecurityInfoW", err.0));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Connection

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum How {
    Io,
    Timeout,
    Closed,
}

/// One connected pipe end, server or client side.
///
/// `send` and `recv` may run on different threads at once; `close` is safe
/// from any thread and wakes both. The handle is closed on drop.
#[derive(Debug)]
pub struct Connection {
    /// The other end's process id.
    pub peer_pid: u32,
    h: Handle,
    closed: AtomicBool,
    /// An I/O did not finish cancelling: its event stays open for good.
    stuck: AtomicBool,
    close_event: Handle,
    read_event: Option<Handle>,
    write_event: Option<Handle>,
    read_lock: Mutex<()>,
    write_lock: Mutex<()>,
}

impl Connection {
    fn new(h: Handle, peer_pid: u32) -> Result<Self, PipeError> {
        Ok(Self {
            peer_pid,
            h,
            closed: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            close_event: new_event()?,
            read_event: Some(new_event()?),
            write_event: Some(new_event()?),
            read_lock: Mutex::new(()),
            write_lock: Mutex::new(()),
        })
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Closes the connection; wakes a running send or recv.
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            set_event(&self.close_event);
            // SAFETY: cancels this handle's I/O; the handle lives until drop.
            let _ = unsafe { CancelIoEx(self.h.0, None) };
        }
    }

    fn check_open(&self) -> Result<(), PipeError> {
        if self.is_closed() {
            Err(closed("the pipe is closed"))
        } else {
            Ok(())
        }
    }

    fn wait(&self, event: &Handle, deadline: Deadline) -> Result<How, PipeError> {
        loop {
            let Some(ms) = deadline.slice_ms() else {
                return Ok(How::Timeout);
            };
            match wait_two(event, &self.close_event, ms)? {
                Some(0) => return Ok(How::Io),
                Some(_) => return Ok(How::Closed),
                None => {}
            }
        }
    }

    /// One overlapped ReadFile/WriteFile on `buf[off..off + len]`.
    fn io(
        &self,
        write: bool,
        buf: &mut Vec<u8>,
        off: usize,
        len: usize,
        deadline: Deadline,
    ) -> Result<(usize, How), PipeError> {
        let slot = if write {
            &self.write_event
        } else {
            &self.read_event
        };
        let Some(event) = slot.as_ref() else {
            return Err(closed("the pipe is closed"));
        };
        let mut ov = Box::new(OVERLAPPED {
            hEvent: event.0,
            ..Default::default()
        });
        // SAFETY: a live event owned by this connection.
        let _ = unsafe { ResetEvent(event.0) };
        let ovp: *mut OVERLAPPED = &mut *ov;
        let started = if write {
            // SAFETY: `buf` and `ov` stay alive (or are leaked) until the I/O ends.
            unsafe { WriteFile(self.h.0, Some(&buf[off..off + len]), None, Some(ovp)) }
        } else {
            // SAFETY: as above.
            unsafe { ReadFile(self.h.0, Some(&mut buf[off..off + len]), None, Some(ovp)) }
        };
        let mut how = How::Io;
        if let Err(e) = started {
            let code = win32_code(&e);
            if code != ERROR_IO_PENDING.0 {
                if is_closed_error(code) {
                    return Err(closed("the other end closed the pipe"));
                }
                return Err(os_error(if write { "WriteFile" } else { "ReadFile" }, code));
            }
            how = self.wait(event, deadline)?;
            if how != How::Io {
                // SAFETY: cancels only this OVERLAPPED's I/O, then waits a bounded time.
                unsafe {
                    let _ = CancelIoEx(self.h.0, Some(ovp));
                    WaitForSingleObject(event.0, CANCEL_WAIT_MS);
                }
            }
        }
        let mut done = 0u32;
        // SAFETY: `ov` belongs to the I/O started above on this handle.
        if let Err(e) = unsafe { GetOverlappedResult(self.h.0, ovp, &mut done, false) } {
            let code = win32_code(&e);
            if code == ERROR_IO_INCOMPLETE.0 {
                self.stuck.store(true, Ordering::SeqCst);
                leak_io(ov, buf);
                self.close();
                return Err(closed("pipe I/O did not stop"));
            }
            if code == ERROR_OPERATION_ABORTED.0 && how == How::Timeout {
                return Ok((0, How::Timeout));
            }
            if is_closed_error(code) || self.is_closed() {
                return Err(closed("the pipe is closed"));
            }
            return Err(os_error("GetOverlappedResult", code));
        }
        if how != How::Io && done == 0 {
            if how == How::Closed {
                return Err(closed("the pipe is closed"));
            }
            return Ok((0, how));
        }
        Ok((done as usize, How::Io))
    }

    fn timed_out(&self, text: &str) -> PipeError {
        self.close();
        PipeError::new(PipeErrorCode::Timeout, text)
    }

    fn read_exact(&self, n: usize, deadline: Deadline) -> Result<Vec<u8>, PipeError> {
        let mut out = vec![0u8; n];
        let mut got_total = 0;
        while got_total < n {
            let want = (n - got_total).min(READ_CHUNK);
            let (got, how) = self.io(false, &mut out, got_total, want, deadline)?;
            if how == How::Timeout {
                return Err(self.timed_out("the frame did not arrive in time"));
            }
            got_total += got;
        }
        Ok(out)
    }

    fn skip(&self, n: usize, deadline: Deadline) -> Result<(), PipeError> {
        let mut buf = vec![0u8; n.clamp(1, READ_CHUNK)];
        let mut left = n;
        while left > 0 {
            let want = left.min(buf.len());
            let (got, how) = self.io(false, &mut buf, 0, want, deadline)?;
            if how == How::Timeout {
                return Err(self.timed_out("the frame did not arrive in time"));
            }
            left -= got;
        }
        Ok(())
    }

    /// Writes bytes as they are (tests use it to send broken frames).
    pub fn write_raw(&self, data: &[u8], timeout: Duration) -> Result<(), PipeError> {
        self.check_open()?;
        let _guard = lock(&self.write_lock);
        let deadline = Deadline::after(Some(timeout));
        let mut buf = data.to_vec();
        let mut done = 0;
        while done < buf.len() {
            let len = buf.len() - done;
            let (got, how) = self.io(true, &mut buf, done, len, deadline)?;
            if how == How::Timeout {
                return Err(self.timed_out("the other end did not read in time"));
            }
            done += got;
        }
        Ok(())
    }

    /// Sends one frame; a timeout drops the connection.
    pub fn send(&self, obj: &Frame, timeout: Duration) -> Result<(), PipeError> {
        let data = encode_frame(obj);
        if data.len() - 4 > FRAME_HARD_CAP {
            return Err(too_large(data.len() - 4, FRAME_HARD_CAP));
        }
        self.write_raw(&data, timeout)
    }

    /// Receives one frame. `timeout` bounds the wait for the frame to start
    /// (None: until close); the rest must come within IO_TIMEOUT. A frame over
    /// `max_size` (within FRAME_HARD_CAP) is read, dropped and refused with the
    /// connection kept; over FRAME_HARD_CAP the connection closes.
    pub fn recv(&self, timeout: Option<Duration>, max_size: usize) -> Result<Frame, PipeError> {
        self.recv_inner(timeout, max_size, true)
    }

    fn recv_inner(
        &self,
        timeout: Option<Duration>,
        max_size: usize,
        discard: bool,
    ) -> Result<Frame, PipeError> {
        self.check_open()?;
        let _guard = lock(&self.read_lock);
        let mut header = vec![0u8; 4];
        let (got, how) = self.io(false, &mut header, 0, 4, Deadline::after(timeout))?;
        if how == How::Timeout {
            return Err(PipeError::new(
                PipeErrorCode::Timeout,
                "no frame arrived in time",
            ));
        }
        let frame_deadline = Deadline::after(Some(IO_TIMEOUT));
        if got < 4 {
            let rest = self.read_exact(4 - got, frame_deadline)?;
            header[got..].copy_from_slice(&rest);
        }
        let size = frame_len([header[0], header[1], header[2], header[3]]);
        if size > FRAME_HARD_CAP {
            self.close();
            return Err(too_large(size, FRAME_HARD_CAP));
        }
        if size > max_size {
            if !discard {
                self.close();
                return Err(too_large(size, max_size));
            }
            self.skip(size, frame_deadline)?;
            return Err(too_large(size, max_size));
        }
        let body = if size > 0 {
            self.read_exact(size, frame_deadline)?
        } else {
            Vec::new()
        };
        decode_body(&body)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.close();
        if self.stuck.load(Ordering::SeqCst) {
            // The kernel may still signal these: keep them open for good.
            std::mem::forget(self.read_event.take());
            std::mem::forget(self.write_event.take());
        }
    }
}

fn peer_pid(h: &Handle, server_side: bool) -> Result<u32, PipeError> {
    let mut pid = 0u32;
    // SAFETY: `h` is a connected pipe handle; `pid` is a valid out pointer.
    let r = unsafe {
        if server_side {
            GetNamedPipeClientProcessId(h.0, &mut pid)
        } else {
            GetNamedPipeServerProcessId(h.0, &mut pid)
        }
    };
    r.map_err(|e| os_error("GetNamedPipe*ProcessId", win32_code(&e)))?;
    Ok(pid)
}

// ---------------------------------------------------------------------------
// Handshake

fn refuse(conn: &Connection, code: PipeErrorCode, text: &str) -> PipeError {
    let _ = conn.send(&server_refusal(code, text), REFUSE_TIMEOUT);
    PipeError::new(code, text)
}

fn server_handshake(conn: &Connection, key: &[u8], link: &str) -> Result<(), PipeError> {
    let server_nonce = new_nonce()?;
    conn.send(&server_hello(link, &server_nonce), IO_TIMEOUT)?;
    let msg = match conn.recv_inner(Some(IO_TIMEOUT), HANDSHAKE_FRAME_MAX, false) {
        Ok(m) => m,
        Err(e) if matches!(e.code, PipeErrorCode::BadFrame | PipeErrorCode::TooLarge) => {
            return Err(refuse(
                conn,
                PipeErrorCode::AuthFailed,
                "malformed handshake",
            ));
        }
        Err(e) => return Err(e),
    };
    match check_client_answer(key, link, &server_nonce, &msg) {
        Ok(client_nonce) => conn.send(
            &server_ok(key, link, &server_nonce, &client_nonce),
            IO_TIMEOUT,
        ),
        Err(e) => Err(refuse(conn, e.code, &e.message)),
    }
}

fn client_handshake(
    conn: &Connection,
    key: &[u8],
    link: &str,
    deadline: Deadline,
    interrupted: &dyn Fn() -> bool,
) -> Result<(), PipeError> {
    let left = || deadline.left().min(IO_TIMEOUT);
    let hello = recv_sliced(conn, &left, interrupted)?;
    let server_nonce = check_server_hello(&hello)?;
    let client_nonce = new_nonce()?;
    conn.send(
        &client_answer(key, link, &server_nonce, &client_nonce),
        left().max(Duration::from_millis(1)),
    )?;
    let answer = recv_sliced(conn, &left, interrupted)?;
    check_server_answer(key, link, &server_nonce, &client_nonce, &answer)
}

/// One handshake frame, waited for in short slices so `interrupted` is asked between them (a
/// slice that times out read nothing, so the next one loses no bytes).
fn recv_sliced(
    conn: &Connection,
    left: &dyn Fn() -> Duration,
    interrupted: &dyn Fn() -> bool,
) -> Result<Frame, PipeError> {
    loop {
        let remaining = left();
        let slice = remaining.min(Duration::from_millis(WAIT_SLICE_MS));
        match conn.recv_inner(Some(slice), HANDSHAKE_FRAME_MAX, false) {
            Err(e) if e.code == PipeErrorCode::Timeout => {
                if interrupted() {
                    return Err(interrupted_error());
                }
                if remaining <= slice {
                    return Err(e);
                }
            }
            other => return other,
        }
    }
}

fn interrupted_error() -> PipeError {
    PipeError::new(PipeErrorCode::Closed, "interrupted")
}

// ---------------------------------------------------------------------------
// Listener (server)

/// The server end of one pipe name. It always holds one waiting instance,
/// so the name can't be taken by another program while it lives.
pub struct Listener {
    pub name: String,
    key: Vec<u8>,
    link: String,
    sd: SecurityDescriptor,
    closed: AtomicBool,
    /// An accept holds the waiting instance (Python's `_accepting`).
    accepting: AtomicBool,
    /// A connect did not finish cancelling: its event stays open for good.
    stuck: AtomicBool,
    close_event: Handle,
    connect_event: Option<Handle>,
    /// The waiting instance; held for the whole of an accept.
    pending: Mutex<Option<Handle>>,
}

impl Listener {
    /// Creates the first instance at once (first-instance flag, remote
    /// clients rejected, byte mode, overlapped) with a current-user DACL
    /// [+ administrators].
    pub fn new(name: &str, key: &[u8], link: &str, allow_admins: bool) -> Result<Self, PipeError> {
        let sd = SecurityDescriptor::new(&pipe_sddl(allow_admins)?)?;
        let mut me = Self {
            name: wire::pipe_path(name),
            key: key.to_vec(),
            link: link.to_owned(),
            sd,
            closed: AtomicBool::new(false),
            accepting: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            close_event: new_event()?,
            connect_event: Some(new_event()?),
            pending: Mutex::new(None),
        };
        let first = me.create(true)?;
        *me.pending.get_mut().unwrap_or_else(|e| e.into_inner()) = Some(first);
        Ok(me)
    }

    fn create(&self, first: bool) -> Result<Handle, PipeError> {
        let mut mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
        if first {
            mode |= FILE_FLAG_FIRST_PIPE_INSTANCE;
        }
        let sa = self.sd.attributes();
        // SAFETY: `sa` and the descriptor live for the call.
        let h = unsafe {
            CreateNamedPipeW(
                &HSTRING::from(self.name.as_str()),
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                Some(&sa),
            )
        };
        if h.is_invalid() {
            return Err(os_error(
                &format!("CreateNamedPipeW({})", self.name),
                last_error(),
            ));
        }
        Ok(Handle(h))
    }

    /// The DACL of the waiting pipe instance as the OS holds it (SDDL text), read
    /// back with GetSecurityInfo. Tests use it to check who may connect; it waits
    /// for a running accept to finish.
    pub fn dacl_sddl(&self) -> Result<String, PipeError> {
        let pending = lock(&self.pending);
        let Some(handle) = pending.as_ref() else {
            return Err(closed("the listener has no waiting pipe instance"));
        };
        let mut psd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the handle is a live pipe instance; `psd` receives a descriptor
        // allocated by the OS, freed below.
        let rc = unsafe {
            GetSecurityInfo(
                handle.0,
                SE_KERNEL_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                None,
                None,
                Some(&mut psd),
            )
        };
        if rc.0 != 0 {
            return Err(os_error("GetSecurityInfo", rc.0));
        }
        let mut text = PWSTR::null();
        // SAFETY: `psd` is the valid descriptor from the call above.
        let converted = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                psd,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text,
                None,
            )
        };
        // SAFETY: allocated by GetSecurityInfo with LocalAlloc.
        unsafe { LocalFree(Some(HLOCAL(psd.0))) };
        converted.map_err(|e| {
            os_error(
                "ConvertSecurityDescriptorToStringSecurityDescriptorW",
                win32_code(&e),
            )
        })?;
        // SAFETY: `text` is a NUL-terminated string from the call above.
        let sddl = unsafe { text.to_string() }.unwrap_or_default();
        // SAFETY: allocated with LocalAlloc by the OS.
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        Ok(sddl)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// True while an accept holds the waiting instance: from then on a
    /// `close` or `stop` ends it with `Ok(None)`. Tests wait on it instead of
    /// on the clock.
    pub fn is_accepting(&self) -> bool {
        self.accepting.load(Ordering::SeqCst)
    }

    /// Closes the listener; wakes a running accept.
    pub fn close(&self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            set_event(&self.close_event);
        }
    }

    /// Waits for a client and runs the server handshake. `Ok(None)` when
    /// `stop` is set, the listener closes or `timeout` passes. A failed
    /// handshake returns its error; the listener stays usable.
    pub fn accept(
        &self,
        stop: &AtomicBool,
        timeout: Option<Duration>,
        expect_pid: Option<u32>,
    ) -> Result<Option<Connection>, PipeError> {
        let Some(conn) = self.accept_raw(stop, timeout, expect_pid)? else {
            return Ok(None);
        };
        match server_handshake(&conn, &self.key, &self.link) {
            Ok(()) => Ok(Some(conn)),
            Err(e) => {
                conn.close();
                Err(e)
            }
        }
    }

    /// Waits for a client; no handshake.
    pub fn accept_raw(
        &self,
        stop: &AtomicBool,
        timeout: Option<Duration>,
        expect_pid: Option<u32>,
    ) -> Result<Option<Connection>, PipeError> {
        let deadline = Deadline::after(timeout);
        if self.is_closed() {
            return Err(closed("the listener is closed"));
        }
        let handle = {
            let mut pending = lock(&self.pending);
            self.accepting.store(true, Ordering::SeqCst);
            let got = self.connected_instance(&mut pending, stop, deadline);
            self.accepting.store(false, Ordering::SeqCst);
            got?
        };
        let Some(handle) = handle else {
            return Ok(None);
        };
        let peer = peer_pid(&handle, true)?;
        let conn = Connection::new(handle, peer)?;
        if let Some(want) = expect_pid {
            if peer != want {
                conn.close();
                return Err(PipeError::new(
                    PipeErrorCode::WrongProcess,
                    format!("pipe client is process {peer}, expected {want}"),
                ));
            }
        }
        Ok(Some(conn))
    }

    fn wait_connect(
        &self,
        event: &Handle,
        stop: &AtomicBool,
        deadline: Deadline,
    ) -> Result<bool, PipeError> {
        loop {
            if stop.load(Ordering::SeqCst) {
                return Ok(false);
            }
            let Some(ms) = deadline.slice_ms() else {
                return Ok(false);
            };
            match wait_two(event, &self.close_event, ms)? {
                Some(0) => return Ok(true),
                Some(_) => return Ok(false),
                None => {}
            }
        }
    }

    fn connected_instance(
        &self,
        pending: &mut Option<Handle>,
        stop: &AtomicBool,
        deadline: Deadline,
    ) -> Result<Option<Handle>, PipeError> {
        let Some(event) = self.connect_event.as_ref() else {
            return Ok(None);
        };
        loop {
            if self.is_closed() || stop.load(Ordering::SeqCst) {
                return Ok(None);
            }
            if pending.is_none() {
                *pending = Some(self.create(false)?);
            }
            let Some(h) = pending.as_ref().map(|h| h.0) else {
                continue;
            };
            let mut ov = Box::new(OVERLAPPED {
                hEvent: event.0,
                ..Default::default()
            });
            let ovp: *mut OVERLAPPED = &mut *ov;
            // SAFETY: a live event owned by this listener.
            let _ = unsafe { ResetEvent(event.0) };
            // SAFETY: `ov` stays alive (or is leaked) until the connect ends.
            let mut connected = true;
            if let Err(e) = unsafe { ConnectNamedPipe(h, Some(ovp)) } {
                let code = win32_code(&e);
                if code == ERROR_PIPE_CONNECTED.0 {
                    connected = true;
                } else if code == ERROR_NO_DATA.0 {
                    // The client came and went already: reuse the instance.
                    // SAFETY: `h` is our pipe instance.
                    let _ = unsafe { DisconnectNamedPipe(h) };
                    continue;
                } else if code == ERROR_IO_PENDING.0 {
                    connected = false;
                } else {
                    return Err(os_error("ConnectNamedPipe", code));
                }
            }
            if !connected {
                let got = self.wait_connect(event, stop, deadline)?;
                if !got {
                    // SAFETY: cancels only this connect, then waits a bounded time.
                    unsafe {
                        let _ = CancelIoEx(h, Some(ovp));
                        WaitForSingleObject(event.0, CANCEL_WAIT_MS);
                    }
                }
                let mut done = 0u32;
                // SAFETY: `ov` belongs to the connect started above.
                if let Err(e) = unsafe { GetOverlappedResult(h, ovp, &mut done, false) } {
                    let code = win32_code(&e);
                    if code == ERROR_IO_INCOMPLETE.0 {
                        // Cancel didn't finish: drop the instance, keep the OVERLAPPED.
                        self.stuck.store(true, Ordering::SeqCst);
                        Box::leak(ov);
                        *pending = None;
                        return Ok(None);
                    }
                    if code == ERROR_OPERATION_ABORTED.0 && !got {
                        return Ok(None);
                    }
                    if code == ERROR_NO_DATA.0 {
                        // SAFETY: `h` is our pipe instance.
                        let _ = unsafe { DisconnectNamedPipe(h) };
                        continue;
                    }
                    return Err(os_error("ConnectNamedPipe", code));
                }
                if !got {
                    // A client got in during the cancel; let it go so the
                    // instance stays free for the next accept.
                    // SAFETY: `h` is our pipe instance.
                    let _ = unsafe { DisconnectNamedPipe(h) };
                    return Ok(None);
                }
            }
            // Connected: hand this instance out and keep a fresh one waiting
            // so the name stays ours.
            let handle = pending.take();
            *pending = self.create(false).ok();
            return Ok(handle);
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.close();
        if self.stuck.load(Ordering::SeqCst) {
            std::mem::forget(self.connect_event.take());
        }
    }
}

// ---------------------------------------------------------------------------
// Client

fn open_client(
    name: &str,
    deadline: Deadline,
    interrupted: &dyn Fn() -> bool,
) -> Result<Connection, PipeError> {
    let path = wire::pipe_path(name);
    let wpath = HSTRING::from(path.as_str());
    let h = loop {
        // SAFETY: opens an existing pipe; identification-level impersonation only.
        let r = unsafe {
            CreateFileW(
                &wpath,
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                None,
            )
        };
        let code = match r {
            Ok(h) => break Handle(h),
            Err(e) => win32_code(&e),
        };
        if code != ERROR_PIPE_BUSY.0 {
            if code == ERROR_FILE_NOT_FOUND.0 {
                return Err(PipeError::os(format!("no pipe named {path}"), code));
            }
            return Err(os_error(&format!("CreateFileW({path})"), code));
        }
        if interrupted() {
            return Err(interrupted_error());
        }
        let Some(ms) = deadline.slice_ms() else {
            return Err(PipeError::new(
                PipeErrorCode::Timeout,
                format!("pipe {path} stayed busy"),
            ));
        };
        // SAFETY: waits at most `ms` for a free instance.
        if !unsafe { WaitNamedPipeW(&wpath, ms) }.as_bool() {
            let code = last_error();
            if ![
                ERROR_SEM_TIMEOUT.0,
                ERROR_FILE_NOT_FOUND.0,
                ERROR_PIPE_BUSY.0,
            ]
            .contains(&code)
            {
                return Err(os_error("WaitNamedPipeW", code));
            }
        }
    };
    let peer = peer_pid(&h, false)?;
    Connection::new(h, peer)
}

/// Opens the pipe, checks the server's process id when `expect_pid` is
/// given and runs the client handshake.
pub fn connect(
    name: &str,
    key: &[u8],
    link: &str,
    timeout: Duration,
    expect_pid: Option<u32>,
) -> Result<Connection, PipeError> {
    connect_interruptible(name, key, link, timeout, expect_pid, &|| false)
}

/// [`connect`] that asks `interrupted` between short waits (a busy pipe, a silent server) and
/// gives up with a `Closed` error ("interrupted") when it answers true.
pub fn connect_interruptible(
    name: &str,
    key: &[u8],
    link: &str,
    timeout: Duration,
    expect_pid: Option<u32>,
    interrupted: &dyn Fn() -> bool,
) -> Result<Connection, PipeError> {
    let deadline = Deadline::after(Some(timeout));
    let conn = open_client(name, deadline, interrupted)?;
    if let Some(want) = expect_pid {
        if conn.peer_pid != want {
            conn.close();
            return Err(PipeError::new(
                PipeErrorCode::WrongProcess,
                format!("pipe server is process {}, expected {want}", conn.peer_pid),
            ));
        }
    }
    if let Err(e) = client_handshake(&conn, key, link, deadline, interrupted) {
        conn.close();
        return Err(e);
    }
    Ok(conn)
}
