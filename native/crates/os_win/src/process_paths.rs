// SPDX-License-Identifier: GPL-3.0-only

//! Running process paths, and the checks that compare them with HidHide's program list
//! (wrong copy of a game running, old Input Tester entry): Python `gremlin/process_paths.py`.
//!
//! Read only: processes are opened with query rights and nothing else.
//!
//! * The checks ([`game_path_problems`], [`old_tester_entry`], [`tester_path_problem`],
//!   [`started_before`], [`stale_text`]) are plain functions over text and [`LocalTime`].
//! * [`running_programs`] reads the process list through the [`ProcessSource`] seam;
//!   [`WinProcesses`] is the real one (ToolHelp snapshot, then `OpenProcess` with
//!   `PROCESS_QUERY_LIMITED_INFORMATION`).
//! * The path keys are `ntpath.normcase(ntpath.normpath(path.strip()))` ([`key`]) and
//!   `ntpath.basename(path.strip()).casefold()` ([`name`]), checked against Python over a
//!   fixed set of paths (`test/golden_files/make_process_paths_expected.py`).
//!
//! A start time the local clock can't show (before 1970 or after the year 3000) is unknown, in
//! Python as here (gap J1-G-2, fixed in both; Python's `astimezone` used to raise).

use gremlin_core::fingerprint::windows_lower;
use gremlin_core::pytext;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

pub const TESTER_EXE: &str = "Gremlin Input Tester.exe";

/// A local date and time without a zone (Python's naive `datetime`); the field order makes the
/// derived order the time order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub microsecond: u32,
}

impl LocalTime {
    /// "HH:MM" (Python `strftime("%H:%M")`).
    pub fn hhmm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// A running program: its full image path and, when readable, when it started.
pub type Program = (String, Option<LocalTime>);

// ---------------------------------------------------------------- ntpath pieces

fn is_sep(c: char) -> bool {
    c == '\\' || c == '/'
}

/// `ntpath.splitroot`: (drive, root, rest) of `path` (Python 3.13).
fn splitroot(path: &str) -> (String, String, String) {
    let chars: Vec<char> = path.chars().collect();
    let text = |from: usize, to: usize| -> String {
        chars[from.min(chars.len())..to.min(chars.len())]
            .iter()
            .collect()
    };
    let find_sep = |from: usize| (from..chars.len()).find(|&i| is_sep(chars[i]));
    if chars.first().is_some_and(|c| is_sep(*c)) {
        if chars.get(1).is_some_and(|c| is_sep(*c)) {
            // \\server\share or \\?\UNC\server\share
            let prefix: String = text(0, 8).replace('/', "\\").to_uppercase();
            let start = if prefix == "\\\\?\\UNC\\" { 8 } else { 2 };
            let Some(index) = find_sep(start) else {
                return (path.to_owned(), String::new(), String::new());
            };
            let Some(index2) = find_sep(index + 1) else {
                return (path.to_owned(), String::new(), String::new());
            };
            return (
                text(0, index2),
                text(index2, index2 + 1),
                text(index2 + 1, chars.len()),
            );
        }
        // \Windows
        return (String::new(), text(0, 1), text(1, chars.len()));
    }
    if chars.get(1) == Some(&':') {
        if chars.get(2).is_some_and(|c| is_sep(*c)) {
            return (text(0, 2), text(2, 3), text(3, chars.len()));
        }
        return (text(0, 2), String::new(), text(2, chars.len()));
    }
    (String::new(), String::new(), path.to_owned())
}

/// `ntpath.splitdrive` (Python 3.13): the drive (or UNC share) and the rest, root included.
pub fn nt_splitdrive(path: &str) -> (String, String) {
    let (drive, root, rest) = splitroot(path);
    (drive, format!("{root}{rest}"))
}

/// `ntpath.basename`.
pub fn nt_basename(path: &str) -> String {
    let (_, _, rest) = splitroot(path);
    match rest.rfind(is_sep) {
        Some(i) => rest[i + 1..].to_owned(),
        None => rest,
    }
}

/// `ntpath.normpath` (Python 3.13).
pub fn nt_normpath(path: &str) -> String {
    let path = path.replace('/', "\\");
    let (drive, root, rest) = splitroot(&path);
    let prefix = format!("{drive}{root}");
    let mut comps: Vec<&str> = rest.split('\\').collect();
    let mut i = 0;
    while i < comps.len() {
        if comps[i].is_empty() || comps[i] == "." {
            comps.remove(i);
        } else if comps[i] == ".." {
            if i > 0 && comps[i - 1] != ".." {
                comps.drain(i - 1..=i);
                i -= 1;
            } else if i == 0 && !root.is_empty() {
                comps.remove(i);
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    if prefix.is_empty() && comps.is_empty() {
        comps.push(".");
    }
    format!("{prefix}{}", comps.join("\\"))
}

/// `ntpath.normcase(ntpath.normpath(path.strip()))`: two spellings of one path compare equal.
pub fn key(path: &str) -> String {
    windows_lower(&nt_normpath(pytext::strip(path)).replace('/', "\\"))
}

/// `ntpath.basename(path.strip()).casefold()`: the exe name to compare.
pub fn name(path: &str) -> String {
    pytext::casefold(&nt_basename(pytext::strip(path)))
}

// ---------------------------------------------------------------- the process list

/// The process list edge: every process with its image path and start time.
pub trait ProcessSource {
    /// (exe file name from the snapshot, image path, start time) of each process whose
    /// image path could be read. `wanted` (case-folded exe names): only those are opened.
    fn processes(&self, wanted: Option<&std::collections::HashSet<String>>) -> Vec<Program>;
}

/// The names a call asks for: `None` is everything; `Some(empty)` is nothing
/// (Python returns `[]` before touching Windows).
fn wanted_names(names: Option<&[&str]>) -> Option<std::collections::HashSet<String>> {
    names.map(|list| {
        list.iter()
            .filter(|n| !n.is_empty())
            .map(|n| name(n))
            .collect()
    })
}

/// Python `running_programs(names)`: (full image path, local start time) of the running
/// processes; ones that can't be opened are skipped, a start time that can't be read is
/// `None`. `names` (exe file names): only processes with one of these names are opened.
pub fn running_programs(source: &dyn ProcessSource, names: Option<&[&str]>) -> Vec<Program> {
    let wanted = wanted_names(names);
    if wanted
        .as_ref()
        .is_some_and(std::collections::HashSet::is_empty)
    {
        return Vec::new();
    }
    source.processes(wanted.as_ref())
}

/// Python `running_images()`: the full image paths only.
pub fn running_images(source: &dyn ProcessSource) -> Vec<String> {
    running_programs(source, None)
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

/// True when the snapshot's exe name is one of the wanted ones.
pub fn is_wanted(exe: &str, wanted: Option<&std::collections::HashSet<String>>) -> bool {
    wanted.is_none_or(|set| set.contains(&pytext::casefold(exe)))
}

/// The real process list.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinProcesses;

impl ProcessSource for WinProcesses {
    fn processes(&self, wanted: Option<&std::collections::HashSet<String>>) -> Vec<Program> {
        let pids = snapshot_pids(wanted);
        let mut images = Vec::new();
        for pid in pids {
            if pid == 0 {
                continue;
            }
            // SAFETY: a plain query open; the handle is closed below.
            let Ok(handle) =
                (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
            else {
                continue;
            };
            if let Some(image) = image_of(handle) {
                images.push((image, start_of(handle)));
            }
            // SAFETY: the handle came from OpenProcess and is closed once.
            let _ = unsafe { CloseHandle(handle) };
        }
        images
    }
}

fn snapshot_pids(wanted: Option<&std::collections::HashSet<String>>) -> Vec<u32> {
    // SAFETY: a process snapshot; the handle is closed below.
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let mut pids = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `entry.dwSize` is set; `snap` is a live snapshot.
    let mut ok = unsafe { Process32FirstW(snap, &mut entry) }.is_ok();
    while ok {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if is_wanted(&exe, wanted) {
            pids.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        ok = unsafe { Process32NextW(snap, &mut entry) }.is_ok();
    }
    // SAFETY: the snapshot handle is closed once.
    let _ = unsafe { CloseHandle(snap) };
    pids
}

fn image_of(handle: HANDLE) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut size = buf.len() as u32;
    // SAFETY: `buf` holds `size` UTF-16 units; the handle is open.
    unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    }
    .ok()?;
    Some(String::from_utf16_lossy(&buf[..size as usize]))
}

fn start_of(handle: HANDLE) -> Option<LocalTime> {
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the handle is open; the four out pointers are valid.
    unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }.ok()?;
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    filetime_to_local(ticks as i64, &local_offset)
}

/// The local zone's offset at a Unix time, in seconds (None when the system can't say).
pub fn local_offset(unix_secs: i64) -> Option<i32> {
    let utc = time::OffsetDateTime::from_unix_timestamp(unix_secs).ok()?;
    let offset = time::UtcOffset::local_offset_at(utc).ok()?;
    Some(offset.whole_seconds())
}

/// The newest Unix time Windows' `localtime` takes (3000-12-31 23:59:59 UTC), which is as
/// far as Python's `astimezone` goes.
const MAX_LOCALTIME: i64 = 32_535_215_999;
const EPOCH_FILETIME_SECS: i64 = 11_644_473_600;

/// Python `_filetime(ticks)`: a FILETIME (100 ns since 1601, UTC) as a local time without
/// zone; `None` for a value of 0 or less (and for one `astimezone` cannot take).
/// `offset(unix_secs)` is the zone's offset in seconds at that time.
pub fn filetime_to_local(ticks: i64, offset: &dyn Fn(i64) -> Option<i32>) -> Option<LocalTime> {
    if ticks <= 0 {
        return None;
    }
    let micros_total = ticks / 10;
    let unix = micros_total.div_euclid(1_000_000) - EPOCH_FILETIME_SECS;
    let micro = micros_total.rem_euclid(1_000_000) as u32;
    unix_to_local(unix, micro, offset)
}

/// Python `datetime.fromtimestamp(unix_secs + micro / 1e6)` for a whole-second Unix time and
/// its microseconds: the local time without zone; `None` outside what `localtime` takes
/// (before 1970, after the year 3000).
pub fn unix_to_local(
    unix: i64,
    micro: u32,
    offset: &dyn Fn(i64) -> Option<i32>,
) -> Option<LocalTime> {
    if !(0..=MAX_LOCALTIME).contains(&unix) {
        return None;
    }
    let local = unix + i64::from(offset(unix)?);
    let days = local.div_euclid(86_400);
    let secs = local.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    Some(LocalTime {
        year,
        month,
        day,
        hour: (secs / 3600) as u32,
        minute: (secs % 3600 / 60) as u32,
        second: (secs % 60) as u32,
        microsecond: micro,
    })
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    (year, month, day)
}

// ---------------------------------------------------------------- the checks

/// One message per running path whose exe name matches a listed game but whose full path
/// isn't on the list. `games` are the listed games' `path` values (empty ones are skipped).
pub fn game_path_problems(games: &[&str], images: &[&str]) -> Vec<String> {
    let listed: std::collections::HashSet<String> = games
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| key(p))
        .collect();
    let names: std::collections::HashSet<String> = listed.iter().map(|p| name(p)).collect();
    let mut problems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for image in images {
        if image.is_empty() {
            continue;
        }
        let k = key(image);
        if listed.contains(&k) || seen.contains(&k) || !names.contains(&name(image)) {
            continue;
        }
        seen.insert(k);
        problems.push(format!(
            "{} is running from {image}, which isn't on the list",
            nt_basename(image)
        ));
    }
    problems
}

/// The first list entry that is an Input Tester but not the current one ("" when none).
pub fn old_tester_entry(apps: &[&str], current: &str) -> String {
    if current.is_empty() {
        return String::new();
    }
    let cur = key(current);
    let tester = pytext::casefold(TESTER_EXE);
    for app in apps {
        if name(app) == tester && key(app) != cur {
            return (*app).to_owned();
        }
    }
    String::new()
}

/// Message when the list holds an Input Tester from another folder; "" when it doesn't (or the
/// current copy is also there).
pub fn tester_path_problem(apps: &[&str], current: &str) -> String {
    if !current.is_empty() && apps.iter().any(|a| key(a) == key(current)) {
        return String::new();
    }
    let old = old_tester_entry(apps, current);
    if old.is_empty() {
        return String::new();
    }
    format!("The Input Tester on the list is an old copy ({old}). The current one is {current}. Press Update path to use it.")
}

/// (path, start) of each running program on the listed paths that started before `when`; one
/// per path (the earliest). Nothing when `when` is `None` (no change known).
pub fn started_before(
    programs: &[Program],
    listed: &[&str],
    when: Option<LocalTime>,
) -> Vec<(String, LocalTime)> {
    let Some(when) = when else {
        return Vec::new();
    };
    let keys: std::collections::HashSet<String> = listed
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| key(p))
        .collect();
    if keys.is_empty() {
        return Vec::new();
    }
    // Insertion order of the first path seen per key, like a Python dict.
    let mut order: Vec<String> = Vec::new();
    let mut found: std::collections::HashMap<String, (String, LocalTime)> =
        std::collections::HashMap::new();
    for (path, start) in programs {
        let Some(start) = start else { continue };
        if path.is_empty() || *start >= when {
            continue;
        }
        let k = key(path);
        if !keys.contains(&k) {
            continue;
        }
        match found.get(&k) {
            Some((_, earliest)) if *earliest <= *start => {}
            Some(_) => {
                found.insert(k, (path.clone(), *start));
            }
            None => {
                order.push(k.clone());
                found.insert(k, (path.clone(), *start));
            }
        }
    }
    order.into_iter().filter_map(|k| found.remove(&k)).collect()
}

/// The warning for a program started before the last HidHide change.
pub fn stale_text(path: &str, start: LocalTime, change: LocalTime) -> String {
    let (started, changed) = (start.hhmm(), change.hhmm());
    if name(path) == pytext::casefold(TESTER_EXE) {
        return format!(
            "Gremlin Input Tester was started ({started}) before the last HidHide change \
             ({changed}): restart it so the change applies. Restart Input Tester opens a new \
             one; close the old window."
        );
    }
    format!(
        "{} was started ({started}) before the last HidHide change ({changed}): restart it so \
         the change applies. HidHide only checks devices when a program opens them.",
        nt_basename(pytext::strip(path))
    )
}

#[cfg(test)]
mod tests;
