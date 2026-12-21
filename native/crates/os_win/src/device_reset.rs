// SPDX-License-Identifier: GPL-3.0-only

//! Reset Devices: restart physical USB game controllers so every program opens them again
//! (HidHide only checks a device when a program opens it). Python `gremlin/device_reset.py`;
//! the results log is [`report`] (Python `gremlin/device_reset_log.py`).
//!
//! Listing and the presence checks are read only (SetupAPI / cfgmgr32). The restart itself is
//! one elevated `cmd.exe` running `pnputil /restart-device` per device; Gremlin never runs
//! elevated.
//!
//! * [`list_devices`] turns raw HID rows into the controllers to list (plain function).
//! * [`reset`] runs a [`Runner`], then waits for each device to be [`Env::present`] again on
//!   the program's [`Clock`]; tests pass fakes for all three.
//! * [`ElevatedRunner`] is the real runner (one `ShellExecuteExW` "runas" `cmd.exe`, waited
//!   on for [`RESET_TIMEOUT`] seconds). Under any cargo test it refuses with
//!   [`RunError::Blocked`] and never creates a process; [`real_present`] only reads.
//!
//! Differences from Python: the raw rows come from the caller (`list_devices(rows, ..)`); the
//! walk that makes them from `list_hid_devices` rows (`_rows_from_groups`) is
//! `drivers::hidhide_setup::reset_rows`, because it needs the HID system edge that lives in
//! the drivers crate. Python's `set_runner` / `set_enumerator` / `set_presence` globals are
//! arguments here. A script that cannot be written in the ANSI code page raises in Python
//! (`UnicodeEncodeError`); here it is [`RunError::Os`] with the plain text of the file problem. Either way the temp
//! folder is removed (gap J1-G-1). The temp folder is made by
//! the same private-folder call `power_requests` uses (Python 3.13's `mkdtemp` rights).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::pyfloat::python_int;
use gremlin_core::pytext;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Globalization::{WideCharToMultiByte, CP_ACP, WC_NO_BEST_FIT_CHARS};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW,
};

use crate::process_paths::{self, ProcessSource};

pub mod report;

pub const RESET_TIMEOUT: f64 = 60.0;
pub const BACK_TIMEOUT: f64 = 10.0;
const POLL: Duration = Duration::from_millis(100);

pub const ERROR_CANCELLED: u32 = 1223;
pub const ERROR_SUCCESS_REBOOT_REQUIRED: i64 = 3010;

const VJOY: (i64, i64) = (0x1234, 0xBEAD);
const VIGEM_MARKS: [&str; 2] = ["VIGEM", "VIRTUAL GAMEPAD EMULATION"];
const RESTART: &str = "pnputil /restart-device";
const WORK_PREFIX: &str = "gremlin_reset_";

/// Why a run did not give codes (Python `Cancelled`, `TimeoutError`, `RealRunnerBlocked`,
/// and the `OSError` / `UnicodeEncodeError` that escape `reset`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// The user declined Windows' administrator prompt; nothing was reset.
    Cancelled,
    Timeout(String),
    /// The real runner was called from a test.
    Blocked(String),
    /// An `OSError` or encoding error, with Python's text.
    Os(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Cancelled"),
            Self::Timeout(t) | Self::Blocked(t) | Self::Os(t) => f.write_str(t),
        }
    }
}

impl std::error::Error for RunError {}

/// A controller Reset Devices can restart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResetDevice {
    pub usb_id: String,
    pub hid_ids: Vec<String>,
    pub name: String,
    pub windows_name: String,
    pub vid: i64,
    pub pid: i64,
    pub plugged: bool,
    pub hidden: bool,
    pub in_profile: bool,
}

impl ResetDevice {
    pub fn new(usb_id: &str) -> Self {
        Self {
            usb_id: usb_id.to_owned(),
            hid_ids: Vec::new(),
            name: String::new(),
            windows_name: String::new(),
            vid: 0,
            pid: 0,
            plugged: true,
            hidden: false,
            in_profile: false,
        }
    }

    /// `VID 046D · PID C216`.
    pub fn vid_pid_text(&self) -> String {
        format!("VID {:04X} · PID {:04X}", self.vid, self.pid)
    }
}

/// How one device's reset ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    /// Needs a Windows restart.
    Restart,
    /// Absent before the reset.
    NotFound,
    Declined,
    Failed,
}

impl Outcome {
    /// Python's text: "ok", "restart", "not_found", "declined", "failed".
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Restart => "restart",
            Self::NotFound => "not_found",
            Self::Declined => "declined",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResetResult {
    pub usb_id: String,
    pub outcome: Outcome,
    pub code: Option<i64>,
    pub back_after: Option<f64>,
    pub detail: String,
}

impl ResetResult {
    pub fn new(usb_id: &str, outcome: Outcome) -> Self {
        Self {
            usb_id: usb_id.to_owned(),
            outcome,
            code: None,
            back_after: None,
            detail: String::new(),
        }
    }

    /// The result as the window shows it.
    pub fn text(&self) -> String {
        match self.outcome {
            Outcome::Ok => match self.back_after {
                None => format!("reset ✓ · not back after {BACK_TIMEOUT:.0} s"),
                Some(after) => format!("reset ✓ · back after {after:.1} s"),
            },
            Outcome::Restart => {
                "needs a Windows restart, or unplug it and plug it back in".to_owned()
            }
            Outcome::NotFound => "not found".to_owned(),
            Outcome::Declined => "permission declined".to_owned(),
            Outcome::Failed => match self.code {
                None if self.detail.is_empty() => "failed: no result".to_owned(),
                None => format!("failed: {}", self.detail),
                Some(code) => format!("failed: {code} (0x{:08X})", code & 0xFFFF_FFFF),
            },
        }
    }
}

// ---------------------------------------------------------------- listing

/// One HID collection of a USB device, as the raw walk reads it (Python's row dict).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub hid_id: String,
    pub usb_id: String,
    /// The USB device's parents' ids and descriptions (the ViGEm bus shows there).
    pub bus_id: String,
    pub bus_desc: String,
    pub name: String,
    pub windows_name: String,
    pub vid: i64,
    pub pid: i64,
}

fn is_virtual(row: &Row) -> bool {
    if (row.vid, row.pid) == VJOY {
        return true;
    }
    let text = pytext::upper(&format!("{} {}", row.bus_id, row.bus_desc));
    VIGEM_MARKS.iter().any(|mark| text.contains(mark))
}

fn lookup(names: &HashMap<String, String>, keys: &[&str]) -> String {
    for key in keys {
        if let Some(hit) = names.get(&pytext::upper(key)) {
            if !hit.is_empty() {
                return hit.clone();
            }
        }
    }
    String::new()
}

/// Plugged-in physical USB game controllers, one per USB device (a device that isn't plugged
/// in is never listed, 02 S144). `aliases` are the program's own names keyed by id.
pub fn list_devices(
    rows: &[Row],
    hidden_ids: &[&str],
    profile_device_names: &[&str],
    aliases: &HashMap<String, String>,
) -> Vec<ResetDevice> {
    let hidden: Vec<String> = hidden_ids
        .iter()
        .filter(|h| !h.is_empty())
        .map(|h| pytext::upper(h))
        .collect();
    let profile: Vec<String> = profile_device_names
        .iter()
        .filter(|n| !n.is_empty())
        .map(|n| pytext::casefold(n))
        .collect();
    let aliases: HashMap<String, String> = aliases
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| (pytext::upper(k), v.clone()))
        .collect();
    let mut order: Vec<String> = Vec::new();
    let mut by_usb: HashMap<String, ResetDevice> = HashMap::new();
    for row in rows {
        if !pytext::upper(&row.usb_id).starts_with("USB\\") || is_virtual(row) {
            continue;
        }
        let key = pytext::upper(&row.usb_id);
        if !by_usb.contains_key(&key) {
            order.push(key.clone());
            by_usb.insert(
                key.clone(),
                ResetDevice {
                    name: row.name.clone(),
                    windows_name: row.windows_name.clone(),
                    vid: row.vid,
                    pid: row.pid,
                    ..ResetDevice::new(&row.usb_id)
                },
            );
        }
        if let Some(dev) = by_usb.get_mut(&key) {
            if !row.hid_id.is_empty() && !dev.hid_ids.contains(&row.hid_id) {
                dev.hid_ids.push(row.hid_id.clone());
            }
            if dev.name.is_empty() && !row.name.is_empty() {
                dev.name.clone_from(&row.name);
            }
        }
    }
    let mut out: Vec<ResetDevice> = order
        .into_iter()
        .filter_map(|k| by_usb.remove(&k))
        .collect();
    for dev in &mut out {
        dev.hidden = dev
            .hid_ids
            .iter()
            .any(|h| hidden.contains(&pytext::upper(h)));
        let mut keys: Vec<&str> = vec![dev.usb_id.as_str()];
        keys.extend(dev.hid_ids.iter().map(String::as_str));
        let alias = lookup(&aliases, &keys);
        if !alias.is_empty() {
            dev.name = alias;
        }
    }
    for dev in &mut out {
        dev.in_profile = !profile.is_empty()
            && (profile.contains(&pytext::casefold(&dev.name))
                || profile.contains(&pytext::casefold(&dev.windows_name)));
    }
    // A stable sort, like Python's.
    out.sort_by_cached_key(|d| {
        pytext::casefold(if d.name.is_empty() {
            &d.usb_id
        } else {
            &d.name
        })
    });
    out
}

// ---------------------------------------------------------------- reset

/// Runs `pnputil /restart-device` for the ids (one elevated process); gives each id's exit
/// code. `Ok(None)` is Python's `None` (no codes at all).
pub trait Runner {
    fn run(&self, ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError>;
}

/// The seams around a reset: the program's clock and the presence check.
pub struct Env<'a> {
    pub clock: &'a dyn Clock,
    /// `fn(instance_id) -> present now`.
    pub present: &'a dyn Fn(&str) -> bool,
}

/// A device to reset: its USB id, and the HID ids to wait for as well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub usb_id: String,
    pub hid_ids: Vec<String>,
}

impl Target {
    /// A plain id (Python passes a `str`): only the USB id is waited for.
    pub fn id(usb_id: &str) -> Self {
        Self {
            usb_id: usb_id.to_owned(),
            hid_ids: Vec::new(),
        }
    }
}

impl From<&ResetDevice> for Target {
    fn from(device: &ResetDevice) -> Self {
        Self {
            usb_id: device.usb_id.clone(),
            hid_ids: device.hid_ids.clone(),
        }
    }
}

fn outcome_of(code: Option<i64>) -> Outcome {
    match code {
        None => Outcome::Failed,
        Some(0) => Outcome::Ok,
        Some(ERROR_SUCCESS_REBOOT_REQUIRED) => Outcome::Restart,
        Some(_) => Outcome::Failed,
    }
}

/// Restarts every device in one elevated process (one prompt), then waits up to
/// [`BACK_TIMEOUT`] per device for it to be present again. Blocks: run it off the UI thread.
/// A device that isn't present before the reset is `NotFound` and isn't sent to pnputil.
pub fn reset(
    targets: &[Target],
    runner: &dyn Runner,
    env: &Env<'_>,
) -> Result<Vec<ResetResult>, RunError> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }
    let absent: Vec<String> = targets
        .iter()
        .filter(|t| !(env.present)(&t.usb_id))
        .map(|t| pytext::upper(&t.usb_id))
        .collect();
    let is_absent = |usb: &str| absent.contains(&pytext::upper(usb));
    let send: Vec<String> = targets
        .iter()
        .filter(|t| !is_absent(&t.usb_id))
        .map(|t| t.usb_id.clone())
        .collect();
    let mut codes: Vec<(String, i64)> = Vec::new();
    if !send.is_empty() {
        match runner.run(&send) {
            Ok(got) => codes = got.unwrap_or_default(),
            Err(RunError::Cancelled) => {
                return Ok(targets
                    .iter()
                    .map(|t| {
                        let outcome = if is_absent(&t.usb_id) {
                            Outcome::NotFound
                        } else {
                            Outcome::Declined
                        };
                        ResetResult::new(&t.usb_id, outcome)
                    })
                    .collect());
            }
            Err(RunError::Timeout(_)) => {
                return Ok(targets
                    .iter()
                    .map(|t| {
                        if is_absent(&t.usb_id) {
                            ResetResult::new(&t.usb_id, Outcome::NotFound)
                        } else {
                            ResetResult {
                                detail: "timed out".to_owned(),
                                ..ResetResult::new(&t.usb_id, Outcome::Failed)
                            }
                        }
                    })
                    .collect());
            }
            Err(other) => return Err(other),
        }
    }
    // A dict keyed by the upper-case id; a later entry for the same id wins.
    let mut upper: HashMap<String, i64> = HashMap::new();
    for (k, v) in &codes {
        upper.insert(pytext::upper(k), *v);
    }
    let started = env.clock.monotonic();
    let mut results = Vec::new();
    for target in targets {
        if is_absent(&target.usb_id) {
            results.push(ResetResult::new(&target.usb_id, Outcome::NotFound));
            continue;
        }
        let code = upper.get(&pytext::upper(&target.usb_id)).copied();
        let mut result = ResetResult {
            code,
            ..ResetResult::new(&target.usb_id, outcome_of(code))
        };
        if result.outcome == Outcome::Ok {
            let mut watch: Vec<&str> = vec![target.usb_id.as_str()];
            watch.extend(target.hid_ids.iter().map(String::as_str));
            result.back_after = wait_back(&watch, started, env);
        }
        results.push(result);
    }
    Ok(results)
}

/// The clock as one float (a correctly rounded `ns / 1e9`), the form Python's `monotonic()` has.
fn float_secs(t: Duration) -> f64 {
    t.as_nanos() as f64 / 1e9
}

fn wait_back(ids: &[&str], started: Duration, env: &Env<'_>) -> Option<f64> {
    // Python's float arithmetic (`started + BACK_TIMEOUT`, `monotonic() - started` on floats): a
    // clock exactly on the edge can land one rounding step either side of it.
    let started = float_secs(started);
    let deadline = started + BACK_TIMEOUT;
    loop {
        if ids.iter().all(|i| (env.present)(i)) {
            let now = float_secs(env.clock.monotonic());
            return Some((now - started).max(0.0));
        }
        if float_secs(env.clock.monotonic()) >= deadline {
            return None;
        }
        env.clock.sleep(POLL);
    }
}

/// The real presence check: `CM_Locate_DevNodeW` with `CM_LOCATE_DEVNODE_NORMAL` (only devices
/// that are present now). Read only.
pub fn real_present(instance: &str) -> bool {
    let mut devinst = 0u32;
    // SAFETY: `devinst` is a valid out pointer; the id string lives for the call.
    let rc = unsafe {
        CM_Locate_DevNodeW(
            &mut devinst,
            &HSTRING::from(instance),
            CM_LOCATE_DEVNODE_NORMAL,
        )
    };
    rc == CR_SUCCESS
}

// ---------------------------------------------------------------- the batch file

/// One pnputil line per device, then `<index>|<exit code>` to the result file (indexes, so ids
/// with `&` need no escaping in `echo`).
pub fn batch_text(ids: &[String], result_path: &str, command: &str) -> String {
    let mut lines = vec!["@echo off".to_owned()];
    for (n, usb) in ids.iter().enumerate() {
        let safe = usb.replace('%', "%%").replace('"', "");
        lines.push(format!("{command} \"{safe}\" >nul 2>&1"));
        lines.push(format!(">>\"{result_path}\" echo {n}^|%errorlevel%"));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// The `<index>|<exit code>` lines as `{id: code}` (a bad line or index is skipped; an index
/// counts from the end when negative, as a Python list index does).
pub fn parse_results(text: &str, ids: &[String]) -> Vec<(String, i64)> {
    let mut out: Vec<(String, i64)> = Vec::new();
    for line in text.lines_py() {
        let line = pytext::strip(line);
        let (index, code) = match line.split_once('|') {
            Some((a, b)) => (a, b),
            None => (line, ""),
        };
        let (Some(index), Some(code)) = (python_int(index), python_int(code)) else {
            continue;
        };
        let len = ids.len() as i64;
        let at = if index < 0 { index + len } else { index };
        let Some(id) = usize::try_from(at).ok().and_then(|i| ids.get(i)) else {
            continue;
        };
        match out.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = code,
            None => out.push((id.clone(), code)),
        }
    }
    out
}

/// Python's `str.splitlines()` for the line ends a result file holds.
trait LinesPy {
    fn lines_py(&self) -> Vec<&str>;
}

impl LinesPy for str {
    fn lines_py(&self) -> Vec<&str> {
        let mut lines = Vec::new();
        let mut start = 0;
        let bytes: Vec<(usize, char)> = self.char_indices().collect();
        let mut i = 0;
        while i < bytes.len() {
            let (pos, c) = bytes[i];
            let breaks = matches!(
                c,
                '\n' | '\r'
                    | '\x0b'
                    | '\x0c'
                    | '\x1c'
                    | '\x1d'
                    | '\x1e'
                    | '\u{85}'
                    | '\u{2028}'
                    | '\u{2029}'
            );
            if breaks {
                lines.push(&self[start..pos]);
                if c == '\r' && bytes.get(i + 1).is_some_and(|(_, n)| *n == '\n') {
                    i += 1;
                }
                start = bytes.get(i + 1).map_or(self.len(), |(p, _)| *p);
            }
            i += 1;
        }
        if start < self.len() {
            lines.push(&self[start..]);
        }
        lines
    }
}

/// `text.encode("mbcs")` (the ANSI code page, strict). The error is Python's
/// `UnicodeEncodeError` text.
fn encode_ansi(text: &str) -> Result<Vec<u8>, RunError> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return Ok(Vec::new());
    }
    let convert = |units: &[u16]| -> Option<Vec<u8>> {
        let mut used_default = windows::core::BOOL(0);
        // SAFETY: a size query, then a conversion into a buffer of that size.
        let n = unsafe {
            WideCharToMultiByte(
                CP_ACP,
                WC_NO_BEST_FIT_CHARS,
                units,
                None,
                windows::core::PCSTR::null(),
                Some(&mut used_default),
            )
        };
        if n <= 0 || used_default.as_bool() {
            return None;
        }
        let mut out = vec![0u8; n as usize];
        let mut used = windows::core::BOOL(0);
        // SAFETY: `out` has the size the query asked for.
        let m = unsafe {
            WideCharToMultiByte(
                CP_ACP,
                WC_NO_BEST_FIT_CHARS,
                units,
                Some(&mut out),
                windows::core::PCSTR::null(),
                Some(&mut used),
            )
        };
        (m > 0 && !used.as_bool()).then_some(out)
    };
    if let Some(bytes) = convert(&wide) {
        return Ok(bytes);
    }
    // Find the first character that does not convert, for Python's message.
    for (position, c) in text.chars().enumerate() {
        let mut buf = [0u16; 2];
        if convert(c.encode_utf16(&mut buf)).is_none() {
            let shown = match u32::from(c) {
                n if n < 0x100 => format!("\\x{n:02x}"),
                n if n < 0x10000 => format!("\\u{n:04x}"),
                n => format!("\\U{n:08x}"),
            };
            log::info!(
                target: "system",
                "'mbcs' codec can't encode character '{shown}' in position {position}: invalid character"
            );
            return Err(RunError::Os(NAME_CHARACTER_TEXT.to_owned()));
        }
    }
    log::info!(target: "system", "'mbcs' codec can't encode the text");
    Err(RunError::Os(NAME_CHARACTER_TEXT.to_owned()))
}

/// Shown on the row when the text can't be written in the ANSI code page (the detail is logged).
const NAME_CHARACTER_TEXT: &str = "the device name has a character Windows can't use here";

/// `tempfile.mkdtemp(prefix="gremlin_reset_")` (see `power_requests::make_work_folder`).
fn make_work_folder() -> Result<PathBuf, RunError> {
    const ALPHABET: &[u8; 37] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    for _ in 0..10000 {
        let mut name = String::from(WORK_PREFIX);
        while name.len() < WORK_PREFIX.len() + 8 {
            let mut byte = [0u8; 1];
            getrandom::fill(&mut byte).map_err(|e| {
                log::info!(target: "system", "Reset Devices: no random bytes for the work folder name: {e}");
                RunError::Os(NO_FREE_FOLDER_NAME_TEXT.to_owned())
            })?;
            // 222 = 6 * 37: no modulo bias.
            if byte[0] < 222 {
                name.push(char::from(ALPHABET[usize::from(byte[0]) % 37]));
            }
        }
        let folder = std::env::temp_dir().join(name);
        match crate::pipe::create_private_dir(&folder, crate::power_requests::WORK_FOLDER_SDDL) {
            Ok(()) => return Ok(folder),
            // ERROR_ALREADY_EXISTS (183): the name is taken, try another.
            Err(e) if e.winerror == 183 => {}
            Err(e) => {
                log::info!(target: "system", "Reset Devices couldn't make its work folder: {}", e.message);
                return Err(RunError::Os(folder_error(e.winerror, &folder)));
            }
        }
    }
    log::info!(target: "system", "[Errno 17] No usable temporary directory name found");
    Err(RunError::Os(NO_FREE_FOLDER_NAME_TEXT.to_owned()))
}

/// The row's text when the work folder can't be made: the reason in plain words and the
/// folder's name (question 22 a).
fn folder_error(winerror: u32, folder: &std::path::Path) -> String {
    let code = i32::try_from(winerror).unwrap_or(i32::MAX);
    let os = std::io::Error::from_raw_os_error(code);
    gremlin_core::os_errors::plain_reason_named(&os, folder).into_owned()
}

/// Shown on the row when no work folder name could be made (the detail is logged).
const NO_FREE_FOLDER_NAME_TEXT: &str = "no free name was found for the work folder";

/// Writes reset.cmd, has `launch(script, folder)` run it to the end, then reads the exit codes
/// back. `command` is the line each device gets (Python's `_RESTART`).
pub fn run_batch(
    ids: &[String],
    launch: &dyn Fn(&str, &str) -> Result<(), RunError>,
    command: &str,
) -> Result<Vec<(String, i64)>, RunError> {
    run_batch_in(&make_work_folder, ids, launch, command)
}

/// [`run_batch`] with the folder maker given (tests record the folder).
fn run_batch_in(
    make_folder: &dyn Fn() -> Result<PathBuf, RunError>,
    ids: &[String],
    launch: &dyn Fn(&str, &str) -> Result<(), RunError>,
    command: &str,
) -> Result<Vec<(String, i64)>, RunError> {
    let folder = make_folder()?;
    let folder_text = folder.display().to_string();
    let outcome = run_in_folder(ids, launch, command, &folder_text);
    // Best effort, whatever happened: a file the elevated cmd left (owned by Administrators)
    // may not go.
    let _ = std::fs::remove_dir_all(&folder);
    outcome
}

fn run_in_folder(
    ids: &[String],
    launch: &dyn Fn(&str, &str) -> Result<(), RunError>,
    command: &str,
    folder_text: &str,
) -> Result<Vec<(String, i64)>, RunError> {
    let script = format!("{folder_text}\\reset.cmd");
    let result_path = format!("{folder_text}\\result.txt");
    let bytes = encode_ansi(&batch_text(ids, &result_path, command))?;
    std::fs::write(&script, bytes).map_err(|e| RunError::Os(work_file_error(&e, &script)))?;
    // The folder only lets SYSTEM, Administrators and the owner in: a result file made by the
    // elevated cmd would be Administrators' and unreadable here, so make it now and let the
    // batch append to it.
    std::fs::File::create(&result_path).map_err(|e| RunError::Os(work_file_error(&e, &result_path)))?;
    launch(&script, folder_text)?;
    Ok(match std::fs::read(&result_path) {
        Ok(bytes) => parse_results(&String::from_utf8_lossy(&bytes), ids),
        Err(_) => Vec::new(),
    })
}

/// The row's "failed: <reason> (<file name>)" text (question 22 a); Windows' full text with the
/// path goes to the log.
fn work_file_error(e: &std::io::Error, path: &str) -> String {
    log::info!(
        target: "system",
        "Reset Devices couldn't use its work file: {}",
        gremlin_core::os_errors::os_error_text(e, path, gremlin_core::os_errors::OsStyle::Errno)
    );
    gremlin_core::os_errors::plain_reason_named(e, std::path::Path::new(path))
}

/// The real runner: ONE elevated, hidden `cmd.exe` for all the devices.
#[derive(Clone, Copy, Debug, Default)]
pub struct ElevatedRunner;

/// True unless the real program enabled real mode (`gremlin_core::real_mode`), and under any test.
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

impl Runner for ElevatedRunner {
    fn run(&self, ids: &[String]) -> Result<Option<Vec<(String, i64)>>, RunError> {
        if under_test() {
            return Err(RunError::Blocked(
                "device_reset real runner called from a test".to_owned(),
            ));
        }
        run_batch(ids, &elevated_launch, RESTART).map(Some)
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Runs `script` in one elevated cmd.exe and waits for it (at most [`RESET_TIMEOUT`]).
fn elevated_launch(script: &str, folder: &str) -> Result<(), RunError> {
    if under_test() {
        return Err(RunError::Blocked(
            "device_reset elevated launch called from a test".to_owned(),
        ));
    }
    let verb = wide("runas");
    let file = wide("cmd.exe");
    let params = wide(&format!("/d /c \"\"{script}\"\""));
    let dir = wide(folder);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR(dir.as_ptr()),
        nShow: 0, // SW_HIDE
        ..Default::default()
    };
    // SAFETY: `info` is a valid SHELLEXECUTEINFOW whose strings outlive the call.
    if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
        let h = e.code().0 as u32;
        let code = if h & 0xFFFF_0000 == 0x8007_0000 {
            h & 0xFFFF
        } else {
            h
        };
        if code == ERROR_CANCELLED {
            return Err(RunError::Cancelled);
        }
        log::info!(target: "system", "[Errno {code}] ShellExecuteExW failed");
        let io = std::io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(0));
        return Err(RunError::Os(format!(
            "Windows couldn't start the elevated step: {}",
            gremlin_core::os_errors::plain_reason(&io)
        )));
    }
    let process: HANDLE = info.hProcess;
    if process.0.is_null() {
        return Ok(());
    }
    // SAFETY: waits on the live process handle, bounded by the timeout.
    let waited = unsafe { WaitForSingleObject(process, (RESET_TIMEOUT * 1000.0) as u32) };
    // SAFETY: the handle came from ShellExecuteExW and is closed once.
    let _ = unsafe { CloseHandle(process) };
    if waited != WAIT_OBJECT_0 {
        return Err(RunError::Timeout(
            "pnputil didn't finish in time".to_owned(),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- running games

/// Exe names of the listed programs (their paths) that are running now.
pub fn running_listed_games(games: &[&str], source: &dyn ProcessSource) -> Vec<String> {
    let mut listed: Vec<String> = Vec::new();
    for path in games.iter().filter(|p| !p.is_empty()) {
        let key = process_paths::key(path);
        if !listed.contains(&key) {
            listed.push(key);
        }
    }
    if listed.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = listed
        .iter()
        .map(|p| process_paths::nt_basename(p))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut out: Vec<String> = Vec::new();
    for (image, _start) in process_paths::running_programs(source, Some(&names)) {
        let name = process_paths::nt_basename(&image);
        if listed.contains(&process_paths::key(&image)) && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

#[cfg(test)]
mod tests;
