// SPDX-License-Identifier: GPL-3.0-only

//! The shell's Windows calls: the instance lock file, the second-copy scan, closing another
//! copy, Windows message boxes and the emergency exit (Python `joystick_gremlin.py`
//! `acquire_instance_lock`, `_this_process_tree`, `_process_image_name`, `_gremlin_windows`,
//! `_command_line_process_ids`, `_lock_owner_pid`, `_terminate_other_gremlin`,
//! `_message_box`, `_end_at_once`; decision D-RUST-J-SECOND-COPY: ported as is).
//!
//! * [`InstanceLock`] is Qt's `QLockFile` on Windows (the file `gremlin.lock`): the file is
//!   created with `CREATE_NEW` and a share mode that lets others only read it, so while the
//!   handle is open nobody else can create, write or delete it. The content is Qt's
//!   (`pid`, application name, host name, boot id, one per line), so a copy built with Qt's
//!   own `QLockFile` reads our lock and the other way round. A leftover file whose process
//!   is gone (or runs under another name: the id was reused), or that is older than the stale
//!   time, is removed and the lock taken (the same rules, checked against PySide6's
//!   `QLockFile` by `test/golden_files/make_shell_expected.py`).
//! * The scan functions read the process list (ToolHelp), the image names
//!   (`QueryFullProcessImageNameW`) and the top-level windows (`EnumWindows`). The only thing
//!   ToolHelp cannot give is another process's command line, which tells a Python that runs
//!   `joystick_gremlin.py` from any other Python; that one case keeps Python's PowerShell
//!   query ([`command_line_process_ids`]), bounded by 4 s as in Python.
//! * Nothing here asks the user: the dialogs' words and the off-screen rule are the shell's
//!   (`app::shell::dialogs`). [`message_box`] shows whatever it is given.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::Clock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS,
    ERROR_SHARING_VIOLATION, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, DeleteFileW, WriteFile, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
    TerminateProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    MessageBoxW, MESSAGEBOX_STYLE,
};

/// How long a lock file may sit before it counts as left over (Python `setStaleLockTime`).
pub const STALE_LOCK: Duration = Duration::from_millis(30_000);
/// The wait `acquire_instance_lock` gives `tryLock` (Python `tryLock(100)`).
pub const LOCK_WAIT: Duration = Duration::from_millis(100);
/// The Qt lock's first sleep between tries (it doubles up to 5 s).
const FIRST_SLEEP: Duration = Duration::from_millis(100);
const MAX_SLEEP: Duration = Duration::from_millis(5_000);
/// The most the process-list query for Python copies may take (Python `timeout=4`).
pub const COMMAND_LINE_LIMIT: Duration = Duration::from_secs(4);
/// How long `taskkill` may take (Python `timeout=3`).
pub const TASKKILL_LIMIT: Duration = Duration::from_secs(3);
/// How long closing other copies waits afterwards (Python `clock.sleep(0.4)`).
pub const AFTER_TERMINATE: Duration = Duration::from_millis(400);
/// The executable names that are this program, installed build first.
pub const GREMLIN_EXE_NAMES: [&str; 2] = ["gremlin_platforms.exe", "joystick_gremlin.exe"];
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const POLL: Duration = Duration::from_millis(25);

// ---- the lock file -------------------------------------------------------------------------

/// What a lock file says (Qt's `getLockInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockInfo {
    pub pid: u32,
    pub app_name: String,
    pub host_name: String,
    /// The machine's id (Qt writes `MachineGuid`; empty when the writer had none).
    pub host_id: String,
    /// The boot id (Qt writes none on Windows).
    pub boot_id: String,
}

/// Reads a lock file: the process id and the names. None when the file is missing or
/// does not start with a process id (Qt: a file being written, or not a lock file).
pub fn read_lock_info(path: &Path) -> Option<LockInfo> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.split('\n');
    let pid: i64 = lines.next()?.trim_end_matches('\r').trim().parse().ok()?;
    if pid <= 0 {
        return None;
    }
    let mut next = || lines.next().unwrap_or("").trim_end_matches('\r').to_owned();
    let app_name = next();
    let host_name = next();
    let host_id = next();
    let boot_id = next();
    Some(LockInfo {
        pid: u32::try_from(pid).ok()?,
        app_name,
        host_name,
        host_id,
        boot_id,
    })
}

/// Python `_lock_owner_pid`: the process id in the lock file, if there is a usable one.
pub fn lock_owner_pid(path: &Path) -> Option<u32> {
    read_lock_info(path)
        .map(|info| info.pid)
        .filter(|p| *p != 0)
}

/// This PC's name as Qt writes it into a lock file: the `COMPUTERNAME` variable (Qt's
/// `machineName()` on Windows, which avoids name resolution).
fn host_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_default()
}

/// `QSysInfo::machineUniqueId()` on Windows: `MachineGuid` under
/// `HKLM\SOFTWARE\Microsoft\Cryptography`; empty when it can't be read.
fn machine_guid() -> String {
    crate::registry::value(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid").unwrap_or_default()
}

/// Qt's `processNameByPid`: the program's file name without its last extension; empty when
/// it can't be read.
fn process_name(pid: u32) -> String {
    process_image_path(pid)
        .map(|path| {
            let name = path.rsplit('\\').next().unwrap_or("");
            name.rfind('.').map_or(name, |i| &name[..i]).to_owned()
        })
        .unwrap_or_default()
}

/// The program name Qt writes into the lock: this process's own `processNameByPid`.
fn own_app_name() -> String {
    process_name(std::process::id())
}

fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Whether the process `pid` runs and still has the name `app_name` (Qt `isProcessRunning`:
/// an id that a different program now holds is not the lock's owner).
fn lock_owner_running(pid: u32, app_name: &str) -> bool {
    // SAFETY: plain query call; the handle is closed below.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) }) else {
        return false;
    };
    let mut code = 0u32;
    // SAFETY: `handle` is open and `code` outlives the call.
    let queried = unsafe { GetExitCodeProcess(handle, &mut code) };
    // SAFETY: `handle` came from OpenProcess and is closed once.
    let _ = unsafe { CloseHandle(handle) };
    // Qt: a failed query counts as exit code 0, so as not running.
    if queried.is_err() || code != 259 {
        return false;
    }
    let name = process_name(pid);
    name.is_empty() || name == app_name
}

/// Why a try at the lock did not give it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attempt {
    Held,
    Refused,
}

/// The lock on `gremlin.lock` (Python `QtCore.QLockFile`, `setStaleLockTime(30000)`).
/// Dropping it unlocks, as `unlock` does.
#[derive(Debug)]
pub struct InstanceLock {
    path: PathBuf,
    handle: Option<HANDLE>,
}

// SAFETY: a file handle is a process-wide value; closing it from another thread is fine.
unsafe impl Send for InstanceLock {}
// SAFETY: as above; the lock has no state that a shared reference changes.
unsafe impl Sync for InstanceLock {}

impl InstanceLock {
    /// Python `acquire_instance_lock`: `lock.tryLock(100)`. Tries, removes a left-over file
    /// when it is stale, and retries after Qt's sleeps until `wait` has passed on `clock`.
    /// None: the lock is held by another copy (or the file can't be made).
    pub fn try_lock(path: &Path, wait: Duration, clock: &dyn Clock) -> Option<InstanceLock> {
        let started = clock.monotonic();
        let mut sleep = FIRST_SLEEP;
        loop {
            match Self::attempt(path) {
                Ok(lock) => return Some(lock),
                Err(Attempt::Refused) => return None,
                Err(Attempt::Held) => {
                    if is_apparently_stale(path, clock) && remove_stale(path, clock) {
                        continue;
                    }
                }
            }
            if wait.is_zero() || clock.monotonic().saturating_sub(started) >= wait {
                return None;
            }
            clock.sleep(sleep);
            sleep = (sleep * 2).min(MAX_SLEEP);
        }
    }

    fn attempt(path: &Path) -> Result<InstanceLock, Attempt> {
        let name = wide(path);
        // SAFETY: `name` is NUL-terminated and outlives the call; others may only read the file.
        let created = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                0x4000_0000, // GENERIC_WRITE
                FILE_SHARE_READ,
                None,
                CREATE_NEW,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        };
        let handle = match created {
            Ok(handle) if handle != INVALID_HANDLE_VALUE => handle,
            Ok(_) => return Err(Attempt::Refused),
            Err(error) => {
                let code = error.code();
                let held = [
                    ERROR_SHARING_VIOLATION,
                    ERROR_ALREADY_EXISTS,
                    ERROR_FILE_EXISTS,
                ]
                .iter()
                .any(|e| e.to_hresult() == code);
                return Err(if held {
                    Attempt::Held
                } else if ERROR_ACCESS_DENIED.to_hresult() == code && path.exists() {
                    // Read-only file, or one still open in another process.
                    Attempt::Held
                } else {
                    Attempt::Refused
                });
            }
        };
        // Qt's content: pid, program name, machine name, machine id, boot id (none on
        // Windows), each ending its line.
        let content = format!(
            "{}\n{}\n{}\n{}\n\n",
            std::process::id(),
            own_app_name(),
            host_name(),
            machine_guid()
        );
        let mut written = 0u32;
        // SAFETY: `handle` is open for writing; the slice outlives the call.
        let wrote =
            unsafe { WriteFile(handle, Some(content.as_bytes()), Some(&mut written), None) };
        if wrote.is_err() {
            // SAFETY: `handle` is ours and is closed once; the half-made file goes with it.
            unsafe {
                let _ = CloseHandle(handle);
                let _ = DeleteFileW(PCWSTR(name.as_ptr()));
            }
            return Err(Attempt::Refused);
        }
        Ok(InstanceLock {
            path: path.to_owned(),
            handle: Some(handle),
        })
    }

    /// Python `lock.unlock()`: the file is closed and removed.
    pub fn unlock(mut self) {
        self.release();
    }

    fn release(&mut self) {
        if let Some(handle) = self.handle.take() {
            let name = wide(&self.path);
            // SAFETY: `handle` is ours and is closed once, before the file is deleted.
            unsafe {
                let _ = CloseHandle(handle);
                let _ = DeleteFileW(PCWSTR(name.as_ptr()));
            }
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        self.release();
    }
}

/// Qt `isApparentlyStale`: the owner is gone or is another program now, or the file is older
/// than [`STALE_LOCK`].
fn is_apparently_stale(path: &Path, clock: &dyn Clock) -> bool {
    if let Some(info) = read_lock_info(path) {
        let mut same_host = info.host_name.is_empty() || info.host_name == host_name();
        if !info.host_id.is_empty() {
            // The machine id overrides the name, when this PC has one.
            let ours = machine_guid();
            if !ours.is_empty() {
                same_host = ours == info.host_id;
            }
        }
        // A boot id that is not ours means the PC was restarted since (ours is none).
        if same_host && (!info.boot_id.is_empty() || !lock_owner_running(info.pid, &info.app_name))
        {
            return true;
        }
    }
    let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
        return false;
    };
    let age = match clock.now().duration_since(modified) {
        Ok(age) => age,
        Err(error) => error.duration(),
    };
    age > STALE_LOCK
}

/// Removes a stale lock file; two copies do not do it at once (Qt's `.rmlock`).
fn remove_stale(path: &Path, clock: &dyn Clock) -> bool {
    let mut name = path.as_os_str().to_owned();
    name.push(".rmlock");
    let Some(guard) = InstanceLock::guard(Path::new(&name), clock) else {
        return false;
    };
    let removed = is_apparently_stale(path, clock) && std::fs::remove_file(path).is_ok();
    drop(guard);
    removed
}

impl InstanceLock {
    fn guard(path: &Path, clock: &dyn Clock) -> Option<InstanceLock> {
        Self::try_lock(path, Duration::ZERO, clock)
    }
}

// ---- the process list ----------------------------------------------------------------------

/// Python `_this_process_tree`: this process and the one that started it, so the scan never
/// counts the program itself or its launcher.
pub fn this_process_tree() -> BTreeSet<u32> {
    let own = std::process::id();
    let parents = process_parents();
    let mut tree = BTreeSet::from([own]);
    // Python adds `os.getppid()` first; its loop then finds that parent already in the
    // tree and stops, so the tree is the process and its parent (kept as is).
    if let Some(parent) = parents.get(&own) {
        tree.insert(*parent);
    }
    let mut pid = own;
    for _ in 0..8 {
        let parent = parents.get(&pid).copied().unwrap_or(0);
        if parent == 0 || tree.contains(&parent) || parent <= 4 {
            break;
        }
        tree.insert(parent);
        pid = parent;
    }
    tree
}

/// Process id to parent process id, for every process (ToolHelp snapshot).
pub fn process_parents() -> BTreeMap<u32, u32> {
    let mut parents = BTreeMap::new();
    // SAFETY: a snapshot of the process list; the handle is closed below.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return parents;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `snapshot` is open and `entry.dwSize` is set.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok();
    while more {
        parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) }.is_ok();
    }
    // SAFETY: `snapshot` came from the call above and is closed once.
    let _ = unsafe { CloseHandle(snapshot) };
    parents
}

/// The full path of a process's program, None when it can't be opened.
fn process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: plain query call; the handle is closed below.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .or_else(|_| {
            // Python's second try, with the older query right.
            // SAFETY: as above.
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, pid) }
        })
        .ok()?;
    let mut buffer = vec![0u16; 32768];
    let mut size = buffer.len() as u32;
    // SAFETY: `buffer` holds `size` units and outlives the call.
    let queried = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    // SAFETY: `handle` is ours and is closed once.
    let _ = unsafe { CloseHandle(handle) };
    queried.ok()?;
    Some(String::from_utf16_lossy(&buffer[..size as usize]))
}

/// Python `_process_image_name`: the program's file name in lower case, "" when it can't be
/// read.
pub fn process_image_name(pid: u32) -> String {
    process_image_path(pid)
        .and_then(|p| {
            Path::new(&p)
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
        })
        .unwrap_or_default()
}

// ---- windows -------------------------------------------------------------------------------

/// A top-level window with "Gremlin-Platforms" in its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitledWindow {
    pub pid: u32,
    pub title: String,
    pub visible: bool,
}

struct Scan<'a> {
    found: Vec<TitledWindow>,
    protected: &'a BTreeSet<u32>,
    is_gremlin: &'a mut dyn FnMut(u32) -> bool,
}

unsafe extern "system" fn collect_window(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    // SAFETY: `lparam` is the `Scan` that `gremlin_windows` passed and keeps alive.
    let scan = unsafe { &mut *(lparam.0 as *mut Scan<'_>) };
    // SAFETY: plain window queries on the handle Windows gave.
    let length = unsafe { GetWindowTextLengthW(hwnd) } + 1;
    let mut buffer = vec![0u16; length.max(1) as usize];
    // SAFETY: `buffer` holds `length` units.
    let got = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    let title = String::from_utf16_lossy(&buffer[..got.max(0) as usize]);
    if title.is_empty() || !title.contains("Gremlin-Platforms") {
        return true.into();
    }
    let mut pid = 0u32;
    // SAFETY: `pid` outlives the call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 || scan.protected.contains(&pid) || !(scan.is_gremlin)(pid) {
        return true.into();
    }
    scan.found.push(TitledWindow {
        pid,
        title,
        // SAFETY: plain query.
        visible: unsafe { IsWindowVisible(hwnd) }.as_bool(),
    });
    true.into()
}

/// Python `_gremlin_windows`: every window another copy has open, found in one scan.
/// `is_gremlin` decides whether a process id is a copy of this program.
pub fn gremlin_windows(
    protected: &BTreeSet<u32>,
    is_gremlin: &mut dyn FnMut(u32) -> bool,
) -> Vec<TitledWindow> {
    let mut scan = Scan {
        found: Vec::new(),
        protected,
        is_gremlin,
    };
    // SAFETY: the callback only reads `scan`, which outlives the (synchronous) call.
    let _ = unsafe {
        EnumWindows(
            Some(collect_window),
            LPARAM(&mut scan as *mut Scan<'_> as isize),
        )
    };
    scan.found
}

// ---- the Python copies' command lines ---------------------------------------------------

/// The PowerShell query of Python `_command_line_process_ids`: the processes that are one of
/// the program's executables, or a Python running `joystick_gremlin.py`.
pub fn command_line_query() -> Vec<String> {
    let exe_match = GREMLIN_EXE_NAMES
        .iter()
        .map(|name| format!("$_.Name -eq '{name}'"))
        .collect::<Vec<_>>()
        .join(" -or ");
    let script = format!(
        "Get-CimInstance Win32_Process | Where-Object {{ {exe_match} -or \
         (($_.Name -eq 'python.exe' -or $_.Name -eq 'pythonw.exe') -and \
         $_.CommandLine -and ($_.CommandLine -match 'joystick_gremlin\\.py'))\
         }} | ForEach-Object {{ $_.ProcessId }}"
    );
    vec![
        "powershell".to_owned(),
        "-NoProfile".to_owned(),
        "-Command".to_owned(),
        script,
    ]
}

/// Process ids from the query's output: the lines that are digits only.
pub fn parse_pids(output: &str) -> BTreeSet<u32> {
    output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|l| l.parse().ok())
        .collect()
}

/// Runs a command with no window, its output in a temporary file, for at most `limit` on
/// `clock`; None when it can't start or takes longer (it is ended then).
///
/// Refused (None, nothing started) unless the real program enabled real mode: it starts any
/// program it is given (SAFETY-REAL-MODE).
pub fn run_bounded(command: &[String], limit: Duration, clock: &dyn Clock) -> Option<String> {
    if gremlin_core::real_mode::refused() {
        return None;
    }
    run_bounded_unchecked(command, limit, clock)
}

/// [`run_bounded`] without the real-mode check: its own tests run harmless commands through it.
fn run_bounded_unchecked(command: &[String], limit: Duration, clock: &dyn Clock) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let (program, args) = command.split_first()?;
    let nonce = crate::pipe::new_nonce().ok()?;
    let out_path = std::env::temp_dir().join(format!(
        "gremlin-scan-{}-{}.txt",
        std::process::id(),
        &nonce[..12]
    ));
    let out = std::fs::File::create(&out_path).ok()?;
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    let result = match spawned {
        Err(_) => None,
        Ok(mut child) => {
            let started = clock.monotonic();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break std::fs::read(&out_path).ok(),
                    Ok(None) => {}
                    Err(_) => break None,
                }
                if clock.monotonic().saturating_sub(started) >= limit {
                    let _ = child.kill();
                    for _ in 0..40 {
                        if matches!(child.try_wait(), Ok(Some(_))) {
                            break;
                        }
                        clock.sleep(POLL);
                    }
                    break None;
                }
                clock.sleep(POLL);
            }
        }
    };
    let _ = std::fs::remove_file(&out_path);
    result.map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Python `_command_line_process_ids` with the real PowerShell. Empty when the query fails
/// or takes over [`COMMAND_LINE_LIMIT`].
pub fn command_line_process_ids(clock: &dyn Clock) -> BTreeSet<u32> {
    run_bounded(&command_line_query(), COMMAND_LINE_LIMIT, clock)
        .map(|text| parse_pids(&text))
        .unwrap_or_default()
}

// ---- closing another copy ------------------------------------------------------------------

/// Python `_terminate_other_gremlin` (after its off-screen check, which is the shell's): ends
/// each process but this program's own tree, `taskkill` when it can't be opened for ending,
/// then waits [`AFTER_TERMINATE`].
pub fn terminate_processes(pids: &[u32], clock: &dyn Clock) {
    if gremlin_core::real_mode::refused() {
        return; // ends other programs: real mode only (SAFETY-REAL-MODE)
    }
    terminate_unchecked(pids, clock);
}

/// [`terminate_processes`] without the real-mode check: its own test ends a child it started.
fn terminate_unchecked(pids: &[u32], clock: &dyn Clock) {
    let protected = this_process_tree();
    for pid in pids {
        if protected.contains(pid) {
            continue;
        }
        // SAFETY: plain call; the handle is closed below.
        if let Ok(handle) = unsafe { OpenProcess(PROCESS_TERMINATE, false, *pid) } {
            // SAFETY: `handle` is open with the right to end the process.
            let _ = unsafe { TerminateProcess(handle, 1) };
            // SAFETY: `handle` came from OpenProcess and is closed once.
            let _ = unsafe { CloseHandle(handle) };
            continue;
        }
        let _ = run_bounded_unchecked(
            &[
                "taskkill".to_owned(),
                "/PID".to_owned(),
                pid.to_string(),
                "/F".to_owned(),
            ],
            TASKKILL_LIMIT,
            clock,
        );
    }
    clock.sleep(AFTER_TERMINATE);
}

// ---- boxes and the emergency exit ----------------------------------------------------------

/// Python `ctypes.windll.user32.MessageBoxW(None, text, title, flags)`: shows the box and
/// returns the button pressed (6 Yes, 7 No, 2 Cancel, 1 OK). The caller never calls this
/// off-screen.
pub fn message_box(text: &str, title: &str, flags: u32) -> i32 {
    if gremlin_core::real_mode::refused() {
        return 0; // MessageBoxW's own "could not show" answer (SAFETY-REAL-MODE)
    }
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    // SAFETY: both texts are NUL-terminated and outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MESSAGEBOX_STYLE(flags),
        )
    }
    .0
}

/// Python `_end_at_once`: ends the process without Qt's DLL unload (01 S154): output flushed,
/// then `TerminateProcess` on this process.
pub fn end_at_once(code: u32) -> ! {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    // SAFETY: ends this process; nothing runs after it.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), code);
    }
    std::process::exit(code as i32)
}

#[cfg(test)]
mod tests;
