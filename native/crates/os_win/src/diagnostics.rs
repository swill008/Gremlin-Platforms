// SPDX-License-Identifier: GPL-3.0-only

//! Help > Save Diagnostics (01 S132): one zip with the program's logs, its settings, the
//! device list and the program and Windows versions, and the open profile only when asked for.
//! The user's name in folder paths becomes `<user name>` in everything written, file names
//! included; the user's folder, the data folder and the Device Library folder become `<user folder>`,
//! `<data folder>` and `<Device Library folder>` (user 2026-12-21, question 33 j).
//! The computer name becomes `<computer name>` (`(computer)` in file names; 01 S238,
//! [`crate::privacy_check`]), crash dumps in the logs folder stay out of the zip (01 S234, setting
//! 27 a), README.txt starts with the doctor's list and gives every file's size (01 S236, S240,
//! [`crate::diag_readme`]), and [`files_by_part`] gives the dialog the files before saving.
//!
//! [`collect`] runs on the main thread (it asks the program, through [`DiagSource`], for the
//! devices and the open profile's text); [`write_zip`] only reads files and writes the zip, so
//! it runs on a worker.
//!
//! Notes:
//! * What the running program holds (`util`, `trace`, `window_state`, the open
//!   profile, the input driver) comes through [`DiagSource`], [`VersionFacts`], and
//!   [`devices`]' inputs, which the app fills; "now" is a [`LocalTime`] the caller makes with
//!   [`now_local`].
//! * [`versions`] takes the Windows build, edition, interpreter and Qt facts as inputs; the Rust
//!   program has no interpreter, so the app gives the strings it wants shown.
//! * [`devices`] takes the lists whole: a failure while the rows are being read (not before)
//!   is not modelled (the old program kept the rows made so far).
//! * The zip's own header fields differ from the old program's zip (creator system and file
//!   attributes bytes); the entries (names, order, text, deflate) are the same.
//! * A path is shown with `/` turned into `\`, as the saved files show it.
//! * Why a file can't be written is `gremlin_core::library_build::write_problem`, the one owner
//!   the Library and the Device Mapping Editor ask too.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use gremlin_core::clock::Clock;
use gremlin_core::device_zip::dumps_indent2;
use gremlin_core::doctor::Scope;
use gremlin_core::fingerprint::windows_lower;
use gremlin_core::library_build::write_problem;
use gremlin_core::os_errors::{os_error_class, os_error_text_paths, os_strerror, OsStyle};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use crate::event_extract::{self, EventEntry};
use crate::privacy_check::{computer_names, scrub_computer, scrub_computer_name};
use crate::process_paths::{self, LocalTime};

mod error;
mod file_rows;
mod privacy_cache;
mod readme_top;
mod running_now;
mod suggest;
mod trace_rows;
pub use error::DiagError;
mod scrub;
pub use scrub::{
    folder_pairs, known_folder_marks, known_folders, scrub, scrub_folders, scrub_name, scrub_text,
    user_folders, user_names, Folder,
};
pub(crate) use scrub::{matches_at, path_name, replace_name};
// The tour build's pieces (01 S251-S254, S213): the file tree, Suggested, the zip's size, the
// privacy check kept per file, the description in README.txt, Running now, the countdown rows.
pub use file_rows::{
    files_by_part, is_older_copy, FileRow, PartFiles, ZipPlan, REPORT_ID, REPORT_LABEL, SHOTS_ROW,
};
pub use privacy_cache::{CheckContext, FileKey, PrivacyCache};
pub use readme_top::{readme, DESCRIPTION_HEADING};
pub use running_now::{Needs, RunningSection, SECTIONS as RUNNING_SECTIONS};
pub use suggest::{suggested, zip_estimate};
pub use trace_rows::{CountdownRows, RowSwitch, COUNTDOWN_ROWS};

pub const USER: &str = "<user name>";
/// What a folder prefix becomes in the zip's texts (see [`scrub_folders`]).
pub const USER_FOLDER: &str = "<user folder>";
pub const DATA_FOLDER: &str = "<data folder>";
pub const LIBRARY_FOLDER: &str = "<Device Library folder>";
/// In a file name: Windows can't make a file with < or > in its name, so the zip's own file
/// names use this instead.
pub const USER_IN_NAMES: &str = "(user)";
/// A log bigger than this goes in as its last part only.
pub const MAX_LOG_BYTES: u64 = 8 * 1024 * 1024;
pub const FAILURE_LEAD: &str = "Diagnostics not saved.";
/// The Input Tester's files in `<data>\tester` (D-02-INPUT-TESTER addendum item 5).
pub const TESTER_FILES: [&str; 4] = ["tester.log", "tester.log.1", "expected.json", "result.json"];
const FALLBACK: &str = "the zip couldn't be written there";
/// The ending of a device export's note when Export failed (`exports/X.not-exported.txt`).
const NOT_EXPORTED: &str = ".not-exported.txt";
/// What one window's picture is counted as before it is taken (the size shown for the
/// screenshots part is an estimate).
pub const SHOT_ESTIMATE_BYTES: u64 = 250 * 1024;

// ---------------------------------------------------------------- the parts

/// One thing the zip can hold (01 S132, S212): the dialog lists these, the zip holds the ticked
/// ones. The one list is [`PARTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagPart {
    pub id: &'static str,
    /// The words on the dialog's tick box.
    pub label: &'static str,
    /// Ticked when the dialog opens.
    pub ticked: bool,
}

/// The parts, in the dialog's order. A part added here needs its label, and its files in
/// [`entries`] / [`binary_entries`] and its rows in [`files_by_part`].
pub const PARTS: [DiagPart; 10] = [
    DiagPart {
        id: "logs",
        label: "Logs (with the trace when there is one)",
        ticked: true,
    },
    DiagPart {
        id: "settings",
        label: "Settings",
        ticked: true,
    },
    DiagPart {
        id: "devices",
        label: "Devices",
        ticked: true,
    },
    DiagPart {
        id: "modules",
        label: "Module files",
        ticked: true,
    },
    DiagPart {
        id: "exports",
        label: "Device exports (.gmap, all modes)",
        ticked: true,
    },
    DiagPart {
        id: "history",
        label: "History",
        ticked: true,
    },
    DiagPart {
        id: "vjoy_report",
        label: "vJoy driver report",
        ticked: true,
    },
    DiagPart {
        id: "screenshots",
        label: "Window screenshots (every open window)",
        ticked: false,
    },
    DiagPart {
        id: "profile",
        label: "The open profile",
        ticked: false,
    },
    // 01 S239: the Windows error extract, unticked by default (setting 7).
    DiagPart {
        id: "windows-errors",
        label: "Windows errors",
        ticked: false,
    },
];

/// The ids ticked when the dialog opens.
pub fn default_ticked() -> Vec<&'static str> {
    PARTS.iter().filter(|p| p.ticked).map(|p| p.id).collect()
}

/// A file that can be missing: its zip name and its bytes, or why it couldn't be made.
pub type Item = (String, Result<Vec<u8>, String>);

// ---------------------------------------------------------------- times and names

/// `datetime.fromtimestamp(clock.now())`: the program clock's time as a local time.
pub fn now_local(clock: &dyn Clock) -> Option<LocalTime> {
    let since = clock
        .now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .ok()?;
    // Rounds to the nearest microsecond, halves to even.
    let nanos = since.subsec_nanos();
    let (mut secs, mut micro) = (since.as_secs() as i64, nanos / 1000);
    let rest = nanos % 1000;
    if rest > 500 || (rest == 500 && micro % 2 == 1) {
        micro += 1;
    }
    if micro == 1_000_000 {
        micro = 0;
        secs += 1;
    }
    process_paths::unix_to_local(secs, micro, &process_paths::local_offset)
}

/// `Gremlin-Platforms diagnostics 2026-01-02 0304.zip`.
pub fn default_name(now: &LocalTime) -> String {
    format!(
        "Gremlin-Platforms diagnostics {:04}-{:02}-{:02} {:02}{:02}.zip",
        now.year, now.month, now.day, now.hour, now.minute
    )
}

/// `datetime.isoformat(timespec="seconds")`.
pub fn made_text(now: &LocalTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

// ---------------------------------------------------------------- versions and devices

/// What `versions()` shows; the app fills it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionFacts {
    pub version: String,
    /// `platform.platform()`.
    pub windows: String,
    /// The interpreter's version; the Rust program has none, so the app gives the text.
    pub python: String,
    /// "10.0.26200"; shown when known.
    pub windows_build: Option<String>,
    pub windows_edition: Option<String>,
    pub qt: Option<String>,
}

/// Windows' version facts, in the form `platform.platform()` gave ("Windows-11-10.0.26200-SP0":
/// release 11 from build 22000 on), "major.minor.build"
/// and `platform.win32_edition()` (the EditionID), from the registry's
/// CurrentVersion key. None when it can't be read.
pub fn windows_facts() -> Option<(String, String, Option<String>)> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let major = crate::registry::value(KEY, "CurrentMajorVersionNumber")?;
    let minor = crate::registry::value(KEY, "CurrentMinorVersionNumber")?;
    let build = crate::registry::value(KEY, "CurrentBuildNumber")?;
    let version = format!("{major}.{minor}.{build}");
    let release = match (major.as_str(), build.parse::<u32>().unwrap_or(0)) {
        ("10", b) if b >= 22000 => "11".to_owned(),
        (m, _) => m.to_owned(),
    };
    let edition = crate::registry::value(KEY, "EditionID");
    Some((format!("Windows-{release}-{version}-SP0"), version, edition))
}

/// The versions entry, keys in the saved file's order.
pub fn versions(facts: &VersionFacts) -> Value {
    let mut out = Map::new();
    out.insert("program".into(), json!("Gremlin-Platforms R2"));
    out.insert("version".into(), json!(facts.version));
    out.insert("windows".into(), json!(facts.windows));
    out.insert("python".into(), json!(facts.python));
    // Always the built program; the key stays in the saved file as it was.
    out.insert("frozen".into(), json!(true));
    for (key, value) in [
        ("windowsBuild", &facts.windows_build),
        ("windowsEdition", &facts.windows_edition),
        ("qt", &facts.qt),
    ] {
        if let Some(value) = value {
            out.insert(key.into(), json!(value));
        }
    }
    Value::Object(out)
}

/// One device the input driver lists now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRow {
    pub name: String,
    /// The device's GUID text as the driver gives it (braces and case as they come).
    pub guid: String,
    pub is_virtual: bool,
    pub vendor_id: i64,
    pub product_id: i64,
    pub axes: i64,
    pub buttons: i64,
    pub hats: i64,
}

/// One device module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRow {
    pub name: String,
    /// The bound device's GUID text ("" when none).
    pub bound_guid: String,
    pub is_output: bool,
    /// The module's device folder name, and its module file's name.
    pub folder: String,
    pub file_name: String,
}

fn guid_text(value: &str) -> String {
    pytext::upper(pytext::strip(value).trim_matches(|c| c == '{' || c == '}'))
}

/// What a read of a list gave: the rows made before it failed (each row is kept as it
/// goes, so a failure in the middle keeps the earlier ones), and the failure if there was one.
#[derive(Debug, Clone)]
pub struct ListRead<T> {
    pub rows: Vec<T>,
    pub error: Option<DiagError>,
}

impl<T: Clone> From<&Result<Vec<T>, DiagError>> for ListRead<T> {
    /// A list read whole: its rows, or no rows and the failure.
    fn from(result: &Result<Vec<T>, DiagError>) -> Self {
        match result {
            Ok(rows) => ListRead {
                rows: rows.clone(),
                error: None,
            },
            Err(error) => ListRead {
                rows: Vec::new(),
                error: Some(error.clone()),
            },
        }
    }
}

/// The device list from the input side: every device the input driver lists now, and every
/// device module (input modules say whether their device is connected). `connected(guid)`
/// is `hardware.device_connected`; an `Err` counts as not connected. The lists are read whole;
/// [`devices_read`] takes the rows kept when a read failed midway.
pub fn devices(
    devices: &Result<Vec<DeviceRow>, DiagError>,
    modules: &Result<Vec<ModuleRow>, DiagError>,
    connected: &dyn Fn(&str) -> Result<bool, DiagError>,
) -> Value {
    devices_read(&devices.into(), &modules.into(), connected)
}

/// [`devices`] over reads that may have failed after some rows (`diagnostics.devices` keeps
/// the rows it appended before the exception).
pub fn devices_read(
    devices: &ListRead<DeviceRow>,
    modules: &ListRead<ModuleRow>,
    connected: &dyn Fn(&str) -> Result<bool, DiagError>,
) -> Value {
    let mut out = Map::new();
    let mut device_list = Vec::new();
    for dev in &devices.rows {
        device_list.push(json!({
            "name": dev.name,
            "id": guid_text(&dev.guid),
            "kind": if dev.is_virtual { "vJoy device" } else { "Game controller" },
            "connected": true,
            "vendorId": format!("{:04X}", dev.vendor_id),
            "productId": format!("{:04X}", dev.product_id),
            "axes": dev.axes,
            "buttons": dev.buttons,
            "hats": dev.hats,
        }));
    }
    let mut module_list = Vec::new();
    for module in &modules.rows {
        let mut row = Map::new();
        row.insert("name".into(), json!(module.name));
        row.insert("id".into(), json!(guid_text(&module.bound_guid)));
        row.insert(
            "kind".into(),
            json!(if module.is_output {
                "Output module"
            } else {
                "Input module"
            }),
        );
        row.insert("folder".into(), json!(module.folder));
        row.insert(
            "file".into(),
            json!(format!("{}/{}", module.folder, module.file_name)),
        );
        if !module.is_output {
            let is_connected =
                !module.bound_guid.is_empty() && connected(&module.bound_guid).unwrap_or(false);
            row.insert("connected".into(), json!(is_connected));
        }
        module_list.push(Value::Object(row));
    }
    out.insert("devices".into(), Value::Array(device_list));
    out.insert("modules".into(), Value::Array(module_list));
    if let Some(error) = &devices.error {
        out.insert("devicesError".into(), json!(error.to_string()));
    }
    if let Some(error) = &modules.error {
        out.insert("modulesError".into(), json!(error.to_string()));
    }
    Value::Object(out)
}

// ---------------------------------------------------------------- the plan

/// What goes in the zip: read on the main thread, written on a worker.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub logs: Option<PathBuf>,
    pub settings: Option<PathBuf>,
    pub devices: Value,
    pub versions: Value,
    pub profile_name: String,
    /// The open profile as XML, or `None` when it is left out.
    pub profile_text: Option<String>,
    /// The Input Tester's folder; `None` leaves it out.
    pub tester: Option<PathBuf>,
    pub names: Vec<String>,
    /// The computer names replaced by `<computer name>` in every text and file name of the zip
    /// (01 S238).
    pub computer: Vec<String>,
    /// The doctor's list for the top of README.txt (01 S236), written for the ticked parts
    /// (counts only for a part left out); `None` when the program gave none.
    pub doctor: Option<String>,
    /// The folders hidden in every text of the zip ([`scrub_folders`]).
    pub folders: Vec<Folder>,
    pub made: String,
    /// window-state.txt (read on the main thread) and recent-window-events.txt (01 S132, S177).
    pub window_state: String,
    pub recent_events: String,
    /// state.txt: the trace's state snapshot (01 S146-S150).
    pub state: String,
    /// Part ids left out (not ticked). Empty: every part this plan holds data for.
    pub unticked: Vec<String>,
    /// (device folder, module.json text) of every device module.
    pub modules: Vec<(String, String)>,
    /// Device exports: (device name, the .gmap or why it couldn't be made).
    pub exports: Vec<Item>,
    /// (file name, text) of the History folder's `*.jsonl` files.
    pub history: Vec<(String, String)>,
    /// What the vJoy driver reports for each vJoy device ("" when none).
    pub vjoy_report: String,
    /// (window title, PNG or why it wasn't taken).
    pub screenshots: Vec<Item>,
    /// windows-errors.txt (01 S239), already scrubbed; `None` when the part is left out.
    pub windows_errors: Option<String>,
    /// What the person wrote under "Please describe your issue here" (01 S253); "" writes
    /// nothing.
    pub description: String,
    /// The Running now file's sections (01 S254); empty leaves the file out.
    pub running_now: Vec<RunningSection>,
    /// How many windows are open (the screenshots' one estimated row before they are taken).
    pub window_count: usize,
    /// The files of the zip chosen one by one (their zip names, as [`files_by_part`] lists
    /// them); `None` is every file of every part the plan has. The report (README.txt,
    /// versions.json) is always in. [`SHOTS_ROW`] stands for every window picture (they are
    /// taken only when the zip is written).
    pub only_files: Option<Vec<String>>,
}

impl Plan {
    /// The part is in the zip.
    pub fn has(&self, id: &str) -> bool {
        !self.unticked.iter().any(|u| u == id)
    }

    /// The file (by its zip name) is chosen; the report (README.txt, versions.json) is always
    /// in, and every window picture is when [`SHOTS_ROW`] is chosen. A device export stands for
    /// its device: `exports/X.gmap` and its note `exports/X.not-exported.txt` (when the export
    /// fails) are chosen together, so an export that fails at save time still leaves its note.
    pub fn wants(&self, zip_name: &str) -> bool {
        let chosen = |name: &str| {
            self.only_files.as_ref().is_none_or(|l| {
                l.iter()
                    .any(|n| n == name || (n == SHOTS_ROW && name.starts_with("screenshots/")))
            })
        };
        let other_form = zip_name
            .strip_suffix(".gmap")
            .map(|base| format!("{base}{NOT_EXPORTED}"))
            .or_else(|| {
                zip_name
                    .strip_suffix(NOT_EXPORTED)
                    .map(|base| format!("{base}.gmap"))
            })
            .filter(|_| zip_name.starts_with("exports/"));
        zip_name == "versions.json"
            || zip_name == "README.txt"
            || chosen(zip_name)
            || other_form.is_some_and(|n| chosen(&n))
    }

    /// The trace recorded since `since` joins the chosen files (01 S213, the trace-first save):
    /// `trace.log` and each of its older copies written since then (a rotation during the
    /// countdown), and the logs part with them, so the zip holds the trace the countdown recorded
    /// even when the dialog listed no trace file when it opened. A copy older than `since` stays
    /// as chosen. Nothing when the plan takes every file.
    pub fn take_trace_since(&mut self, since: std::time::SystemTime) {
        let Some(logs) = self.logs.clone() else {
            return;
        };
        let trace = logs.join(gremlin_core::trace::FILE_NAME);
        let written: Vec<String> = std::iter::once(trace.clone())
            .chain(gremlin_core::log_file::copies(&trace))
            .filter(|path| {
                std::fs::metadata(path)
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| t >= since)
            })
            .map(|path| clean_name(self, &format!("logs/{}", file_name(&path))))
            .collect();
        if written.is_empty() {
            return;
        }
        let Some(list) = self.only_files.as_mut() else {
            return;
        };
        for name in written {
            if !list.contains(&name) {
                list.push(name);
            }
        }
        self.unticked.retain(|id| id != "logs");
    }

    /// The chosen log files found by their modified time as well as their name (01 S212, S213,
    /// S251): `listed` is (zip name, modified time) of each chosen file when the dialog listed
    /// it. A rotation renames the older copies (`trace.log.1` becomes `trace.log.2`) and keeps
    /// their times, so a chosen copy now under another name of the same log (the same base,
    /// [`log_base`]) and the same time is taken under its new name only: its old name holds a
    /// file nobody chose. (A trace-first save's [`Plan::take_trace_since`] adds back, by time,
    /// the trace written since the countdown began.) A chosen file found under neither stays as
    /// chosen (a log that grew). Nothing when the plan takes every file.
    pub fn follow_renamed(&mut self, listed: &[(String, std::time::SystemTime)]) {
        let Some(logs) = self.logs.clone().filter(|p| p.is_dir()) else {
            return;
        };
        let paths: Vec<PathBuf> = std::fs::read_dir(&logs)
            .map(|rd| rd.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default();
        let now: Vec<(String, std::time::SystemTime)> = paths
            .iter()
            .filter_map(|path| {
                let time = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
                let name = clean_name(self, &format!("logs/{}", file_name(path)));
                Some((name, time))
            })
            .collect();
        let Some(list) = self.only_files.as_mut() else {
            return;
        };
        // (old name, new name) of each chosen copy a rotation renamed.
        let moved: Vec<(&String, &String)> = listed
            .iter()
            .filter(|(n, _)| n.starts_with("logs/"))
            .filter(|(name, time)| !now.iter().any(|(n, t)| n == name && t == time))
            .filter_map(|(name, time)| {
                now.iter()
                    .find(|(n, t)| t == time && log_base(n) == log_base(name))
                    .map(|(n, _)| (name, n))
            })
            .collect();
        // Every old name goes first, so a name that is now another chosen copy's comes back.
        list.retain(|n| !moved.iter().any(|(old, _)| *old == n));
        for (_, new) in moved {
            if !list.contains(new) {
                list.push(new.clone());
            }
        }
    }

    /// The Running now file's sections (01 S254), read now from the program when the logs part
    /// is in. Its reads can wait (HidHide, a stack sample of every thread, OSC): call it off the
    /// window's thread (the dialog's list and check workers, the save worker).
    pub fn read_running_now(&mut self, source: &dyn DiagSource) {
        if self.has("logs") {
            self.running_now = source.running_now();
        }
    }

    /// Some file whose zip name starts with `prefix` is chosen.
    fn wants_any(&self, prefix: &str) -> bool {
        self.only_files
            .as_ref()
            .is_none_or(|l| l.iter().any(|n| n.starts_with(prefix)))
    }
}

/// The open profile.
#[derive(Clone, Debug)]
pub struct ProfileFacts {
    /// The profile's file ("" when it has none yet).
    pub fpath: String,
    /// Its text as it is now (unsaved changes included), or why that failed.
    pub xml: Result<String, DiagError>,
}

/// What `collect` asks the running program (the program holds these in `util`, `trace`,
/// `window_state`, the current profile, `input_tester_link`, the input side). A failing read is the
/// error the program caught.
pub trait DiagSource {
    fn logs_dir(&self) -> Result<PathBuf, DiagError>;
    /// `Path(util.userprofile_path()) / "configuration.json"`.
    fn settings_path(&self) -> Result<PathBuf, DiagError>;
    fn tester_dir(&self) -> Result<PathBuf, DiagError>;
    fn devices(&self) -> Value;
    fn versions(&self) -> Value;
    /// The current profile; `None` when none is open.
    fn profile(&self) -> Option<ProfileFacts>;
    fn window_state(&self) -> Result<String, DiagError>;
    fn recent_lines(&self) -> Result<Vec<String>, DiagError>;
    fn snapshot_text(&self) -> Result<String, DiagError>;
    /// The program's own failure line.
    fn log_exception(&self, text: &str);
    /// The doctor's list as text for README.txt (01 S236): lines holding profile or settings
    /// details only for the parts `scope` allows, counts only otherwise. Read on the main
    /// thread; `None` when the program has no doctor.
    fn doctor_text(&self, _scope: Scope) -> Option<String> {
        None
    }
    /// The folders the zip's texts hide ([`scrub_folders`]): the data folder and the Library
    /// folder (the user's own folder is added by the dialog's backend, which knows it).
    fn folders(&self) -> Vec<Folder> {
        Vec::new()
    }
    /// (device folder, module.json text) of every device module (no pictures, no maps).
    fn module_files(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Every device with a module as a .gmap, all modes, through Device Pack export.
    fn device_exports(&self) -> Vec<Item> {
        Vec::new()
    }
    /// (file name, text) of the History folder's `*.jsonl` files.
    fn history_files(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Each vJoy device's axes, buttons and hats as the driver reports them ("" when none).
    fn vjoy_report(&self) -> String {
        String::new()
    }
    /// How many windows are open (the screenshots' size estimate).
    fn window_count(&self) -> usize {
        0
    }
    /// One picture of every open window; runs on the main thread, within a bounded wait.
    fn window_screenshots(&self) -> Vec<Item> {
        Vec::new()
    }
    /// The Running now file's sections (01 S254), read now from the existing read-only calls;
    /// none leaves the file out.
    fn running_now(&self) -> Vec<RunningSection> {
        Vec::new()
    }
    /// The Windows error extract (01 S239), read now (only for a zip that holds the part), with
    /// `scrub` replacing the user name, the computer name and the folders before each entry is
    /// cut. The real Windows Event Log; the tests give their own.
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        event_extract::read(event_extract::DAYS, event_extract::LIMIT, scrub)
    }
}

/// windows-errors.txt: the extract as [`event_extract::part_text`], scrubbed as every text of
/// the zip (the user's folder included, before an entry is cut); why it couldn't be read
/// otherwise.
fn windows_errors_text(source: &dyn DiagSource, names: &[String], computer: &[String]) -> String {
    let mut folders = source.folders();
    folders.extend(user_folders(
        &std::env::var("USERPROFILE").unwrap_or_default(),
    ));
    let clean = |text: &str| scrub_computer(&scrub_text(text, names, &folders), computer);
    match source.windows_errors(&clean) {
        Ok(entries) => event_extract::part_text(&entries),
        Err(error) => format!(
            "The Windows event log couldn't be read: {}\n",
            clean(&error)
        ),
    }
}

/// The open profile's file name and its text as it is now; when the text can't be made, the
/// saved file's text; `Err` when that can't be read either (an error).
fn profile_of(source: &dyn DiagSource) -> Result<(String, Option<String>), String> {
    let Some(profile) = source.profile() else {
        return Ok((String::new(), None));
    };
    let name = if profile.fpath.is_empty() {
        "Untitled.xml".to_owned()
    } else {
        path_name(&profile.fpath)
    };
    match profile.xml {
        Ok(text) => Ok((name, Some(text))),
        Err(_) => {
            source.log_exception("Diagnostics: profile text");
            if !profile.fpath.is_empty() && Path::new(&profile.fpath).is_file() {
                let bytes = std::fs::read(&profile.fpath).map_err(|e| e.to_string())?;
                let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
                let text = String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())?;
                Ok((name, Some(text)))
            } else {
                Ok((name, None))
            }
        }
    }
}

/// What to save, read on the main thread: the default parts, and the open profile when
/// `include_profile`. `names` are [`user_names`] of the program's environment; `now` is
/// [`now_local`] of the program clock. `Err` is a failed clock read.
pub fn collect(
    include_profile: bool,
    source: &dyn DiagSource,
    names: Vec<String>,
    now: &LocalTime,
) -> Result<Plan, String> {
    let mut ticked = default_ticked();
    if include_profile {
        ticked.push("profile");
    }
    collect_parts(&ticked, source, names, now)
}

/// [`collect`] for the ticked parts: only those are read from the program (the screenshots
/// are taken now, on the main thread). The Running now file is not read here: its reads can
/// wait (HidHide, a stack sample of every thread, OSC), so the caller reads it off the window's
/// thread with [`Plan::read_running_now`].
pub fn collect_parts(
    ticked: &[&str],
    source: &dyn DiagSource,
    names: Vec<String>,
    now: &LocalTime,
) -> Result<Plan, String> {
    let on = |id: &str| ticked.contains(&id);
    let (profile_name, profile_text) = if on("profile") {
        profile_of(source)?
    } else {
        (String::new(), None)
    };
    let window_state = source
        .window_state()
        .unwrap_or_else(|e| format!("The window state isn't available: {e}"));
    let recent = source.recent_lines().unwrap_or_default();
    let recent_events = if recent.is_empty() {
        "No recent window events.".to_owned()
    } else {
        recent.join("\n")
    };
    let state = source
        .snapshot_text()
        .unwrap_or_else(|e| format!("The state isn't available: {e}"));
    let computer = computer_names();
    let windows_errors =
        on("windows-errors").then(|| windows_errors_text(source, &names, &computer));
    Ok(Plan {
        logs: source.logs_dir().ok(),
        settings: source.settings_path().ok(),
        devices: source.devices(),
        versions: source.versions(),
        profile_name,
        profile_text,
        tester: source.tester_dir().ok(),
        names,
        computer,
        doctor: source.doctor_text(Scope {
            profile: on("profile"),
            settings: on("settings"),
        }),
        folders: source.folders(),
        made: made_text(now),
        window_state,
        recent_events,
        state,
        unticked: PARTS
            .iter()
            .filter(|p| !on(p.id))
            .map(|p| p.id.to_owned())
            .collect(),
        modules: if on("modules") {
            source.module_files()
        } else {
            Vec::new()
        },
        exports: if on("exports") {
            source.device_exports()
        } else {
            Vec::new()
        },
        history: if on("history") {
            source.history_files()
        } else {
            Vec::new()
        },
        vjoy_report: if on("vjoy_report") {
            source.vjoy_report()
        } else {
            String::new()
        },
        screenshots: if on("screenshots") {
            source.window_screenshots()
        } else {
            Vec::new()
        },
        windows_errors,
        description: String::new(),
        // Read apart, off the window's thread ([`Plan::read_running_now`]).
        running_now: Vec::new(),
        window_count: source.window_count(),
        only_files: None,
    })
}

impl Plan {
    /// This plan, made for every part (as the dialog's file list makes it), narrowed to the
    /// `ticked` parts as [`collect_parts`] would have made it for them, without asking the
    /// program again: the parts a change of selection can't change (the device exports, the
    /// Event Log, the module files, History) are read once for the dialog. The doctor's list is
    /// left as it is (its scope follows the parts; the caller asks for it again).
    pub fn for_parts(&self, ticked: &[&str]) -> Plan {
        let on = |id: &str| ticked.contains(&id);
        let keep = |id: &str, field: &Vec<Item>| if on(id) { field.clone() } else { Vec::new() };
        Plan {
            unticked: PARTS
                .iter()
                .filter(|p| !on(p.id))
                .map(|p| p.id.to_owned())
                .collect(),
            profile_name: if on("profile") {
                self.profile_name.clone()
            } else {
                String::new()
            },
            profile_text: self.profile_text.clone().filter(|_| on("profile")),
            modules: if on("modules") {
                self.modules.clone()
            } else {
                Vec::new()
            },
            exports: keep("exports", &self.exports),
            history: if on("history") {
                self.history.clone()
            } else {
                Vec::new()
            },
            vjoy_report: if on("vjoy_report") {
                self.vjoy_report.clone()
            } else {
                String::new()
            },
            screenshots: keep("screenshots", &self.screenshots),
            windows_errors: self.windows_errors.clone().filter(|_| on("windows-errors")),
            running_now: if on("logs") {
                self.running_now.clone()
            } else {
                Vec::new()
            },
            devices: self.devices.clone(),
            versions: self.versions.clone(),
            logs: self.logs.clone(),
            settings: self.settings.clone(),
            tester: self.tester.clone(),
            names: self.names.clone(),
            computer: self.computer.clone(),
            doctor: self.doctor.clone(),
            folders: self.folders.clone(),
            made: self.made.clone(),
            window_state: self.window_state.clone(),
            recent_events: self.recent_events.clone(),
            state: self.state.clone(),
            description: self.description.clone(),
            window_count: self.window_count,
            only_files: self.only_files.clone(),
        }
    }
}

/// Saves the ticked parts as a zip at `path` (the zip's own part-file-then-rename write),
/// returning the path. Runs on the main thread: the program is read now, the screenshots are
/// taken now. `Err` is the sentence [`failure_text`] makes.
pub fn write_zip(source: &dyn DiagSource, ticked: &[&str], path: &Path) -> Result<PathBuf, String> {
    let clock = gremlin_core::clock::program();
    let now = now_local(clock.as_ref())
        .ok_or_else(|| format!("{FAILURE_LEAD} the clock couldn't be read."))?;
    let mut plan = collect_parts(ticked, source, program_user_names(), &now)?;
    plan.read_running_now(source);
    write_plan_zip(&plan, path, &now)
        .map(|()| path.to_path_buf())
        .map_err(|e| failure_text(path, Some(&e.failure())))
}

// ---------------------------------------------------------------- writing

/// `str(Path)`: backslashes.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('/', "\\")
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The log a name is a copy of: the name without its rotation number (`logs/trace.log.2` is a
/// copy of `logs/trace.log`), as `gremlin_core::log_file::numbered_copies` numbers them; any
/// other name is its own.
fn log_base(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((base, n))
            if !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()) =>
        {
            base
        }
        _ => name,
    }
}

/// A read that failed, as `{path}: {strerror or error}`.
fn read_error(path: &Path, error: &io::Error, style: OsStyle) -> String {
    format!("{}: {}", shown(path), os_strerror(error, style))
}

/// The file as text (`errors="replace"`); a file over `max` bytes as its
/// last `max` bytes with a line saying so.
fn read_text(path: &Path, max: u64) -> Result<String, (io::Error, OsStyle)> {
    let size = std::fs::metadata(path)
        .map_err(|e| (e, OsStyle::WinError))?
        .len();
    let mut file = std::fs::File::open(path).map_err(|e| (e, OsStyle::Errno))?;
    if size > max {
        file.seek(SeekFrom::Start(size - max))
            .map_err(|e| (e, OsStyle::Errno))?;
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)
        .map_err(|e| (e, OsStyle::Errno))?;
    let text = String::from_utf8_lossy(&data).into_owned();
    if size > max {
        let kept = max / 1024;
        return Ok(format!(
            "[only the last {kept} KB of {} KB]\n{text}",
            size / 1024
        ));
    }
    Ok(text)
}

/// A crash dump (`*.dmp`): the logs part leaves these out (setting 27 a).
fn is_dump(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dmp"))
}

/// The user names of this program's environment ([`user_names`] of `USERNAME`, `USERPROFILE`).
fn program_user_names() -> Vec<String> {
    user_names(
        &std::env::var("USERNAME").unwrap_or_default(),
        &std::env::var("USERPROFILE").unwrap_or_default(),
    )
}

/// The one scrub of a zip text: folders and user name ([`scrub_text`]), then the computer name.
fn clean_text(plan: &Plan, text: &str) -> String {
    scrub_computer(
        &scrub_text(text, &plan.names, &plan.folders),
        &plan.computer,
    )
}

/// The one scrub of a zip file name: the user name, then the computer name.
fn clean_name(plan: &Plan, name: &str) -> String {
    scrub_computer_name(&scrub_name(name, &plan.names), &plan.computer)
}

/// Why a zip was not written: the error, how the log shows it, and which
/// kind of call raised it (the text of an error differs by call).
#[derive(Debug)]
pub struct WriteError {
    pub error: io::Error,
    /// `str(exc)`.
    pub text: String,
    pub style: OsStyle,
}

impl WriteError {
    fn from_io(error: io::Error, paths: &[&str], style: OsStyle) -> Self {
        Self {
            text: os_error_text_paths(&error, paths, style),
            error,
            style,
        }
    }

    /// What `failure_text` needs of the exception.
    pub fn failure(&self) -> Failure {
        Failure {
            os_class: Some(os_error_class(&self.error).to_owned()),
            reason: os_strerror(&self.error, self.style),
        }
    }
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// One text entry of the zip before it is read: a text made now, or a file on disk read when the
/// zip is written (and when the privacy check needs it, [`PrivacyCache::check_plan`]).
pub(crate) enum Source {
    /// The entry's text as made (scrubbed when it is read).
    Text(String),
    /// A file read when the zip is written. When it can't be read, its `note` entry (a
    /// `.not-read.txt` name) says why: the note comes with the file whenever the file is chosen.
    Disk { path: PathBuf, note: String },
}

/// One text entry: its zip name (already scrubbed as a file name) and where its text comes from.
pub(crate) struct Pending {
    pub name: String,
    pub source: Source,
}

impl Pending {
    /// The entry's name and its text as the zip writes it (scrubbed): a file is read now; one
    /// that can't be read becomes its note.
    pub(crate) fn read(&self, plan: &Plan, max_log_bytes: u64) -> (String, String) {
        match &self.source {
            Source::Text(text) => (self.name.clone(), clean_text(plan, text)),
            Source::Disk { path, note } => match read_text(path, max_log_bytes) {
                Ok(text) => (self.name.clone(), clean_text(plan, &text)),
                Err((error, style)) => (
                    note.clone(),
                    clean_text(plan, &read_error(path, &error, style)),
                ),
            },
        }
    }
}

/// The crash dumps in the logs folder: (scrubbed name, size).
pub(crate) type Dumps = Vec<(String, u64)>;

/// The chosen text entries, in the zip's order.
struct Pendings<'p> {
    plan: &'p Plan,
    list: Vec<Pending>,
}

impl Pendings<'_> {
    /// A text made now, when chosen.
    fn text(&mut self, arcname: &str, text: &str) {
        let name = clean_name(self.plan, arcname);
        if self.plan.wants(&name) {
            self.list.push(Pending {
                name,
                source: Source::Text(text.to_owned()),
            });
        }
    }

    /// A file on disk, when chosen; `note` is its entry's name when it can't be read.
    fn disk(&mut self, arcname: &str, note: &str, path: &Path) {
        let name = clean_name(self.plan, arcname);
        if self.plan.wants(&name) {
            self.list.push(Pending {
                name,
                source: Source::Disk {
                    path: path.to_path_buf(),
                    note: clean_name(self.plan, note),
                },
            });
        }
    }
}

/// The zip's text entries but README.txt (it is made from the others), in the zip's order,
/// unread; and the crash dumps in the logs folder (named in README.txt, not put in the zip,
/// setting 27 a). `Err` when the logs folder can't be listed.
pub(crate) fn pending(plan: &Plan) -> Result<(Vec<Pending>, Dumps), WriteError> {
    let names = &plan.names;
    let mut out = Pendings {
        plan,
        list: Vec::new(),
    };
    let mut dumps: Dumps = Vec::new();
    out.text("versions.json", &dumps_indent2(&plan.versions));
    if plan.has("devices") {
        out.text("devices.json", &dumps_indent2(&plan.devices));
    }
    if let Some(settings) = plan.settings.as_ref().filter(|_| plan.has("settings")) {
        out.disk(
            &format!("settings/{}", file_name(settings)),
            "settings/not-read.txt",
            settings,
        );
    }
    if let Some(logs) = plan
        .logs
        .as_ref()
        .filter(|p| plan.has("logs") && p.is_dir())
    {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(logs)
            .map_err(|e| WriteError::from_io(e, &[&shown(logs)], OsStyle::WinError))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        // `sorted(iterdir())` compares Windows paths without regard to case.
        paths.sort_by_key(|p| windows_lower(&file_name(p)));
        for path in paths.iter().filter(|p| p.is_file()) {
            let name = file_name(path);
            if is_dump(path) {
                let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
                dumps.push((clean_name(plan, &name), bytes));
                continue;
            }
            out.disk(
                &format!("logs/{name}"),
                &format!("logs/{name}.not-read.txt"),
                path,
            );
        }
    }
    if let Some(tester) = plan.tester.as_ref().filter(|_| plan.has("logs")) {
        for name in TESTER_FILES {
            let path = tester.join(name);
            if path.is_file() {
                out.disk(
                    &format!("tester/{name}"),
                    &format!("tester/{name}.not-read.txt"),
                    &path,
                );
            }
        }
    }
    if plan.has("logs") {
        out.text(
            "window-state.txt",
            if plan.window_state.is_empty() {
                "The window state isn't available."
            } else {
                &plan.window_state
            },
        );
        out.text(
            "recent-window-events.txt",
            if plan.recent_events.is_empty() {
                "No recent window events."
            } else {
                &plan.recent_events
            },
        );
        // The profile's file name is in it: scrubbed as a file name.
        let state = if plan.state.is_empty() {
            "The state isn't available."
        } else {
            &plan.state
        };
        let state: Vec<String> = state
            .split('\n')
            .map(|x| scrub_name(&scrub_folders(x, &plan.folders), names))
            .collect();
        out.text("state.txt", &state.join("\n"));
        if !plan.running_now.is_empty() {
            let scope = Scope {
                profile: plan.has("profile") && plan.wants_any("profile/"),
                settings: plan.has("settings") && plan.wants_any("settings/"),
            };
            out.text(
                running_now::FILE_NAME,
                &running_now::build(&plan.running_now, scope),
            );
        }
    }
    for (folder, text) in &plan.modules {
        out.text(&format!("modules/{folder}/module.json"), text);
    }
    for (name, result) in &plan.exports {
        if let Err(why) = result {
            out.text(&format!("exports/{name}{NOT_EXPORTED}"), why);
        }
    }
    for (name, text) in &plan.history {
        out.text(&format!("history/{name}"), text);
    }
    if !plan.vjoy_report.is_empty() {
        out.text("vjoy-report.txt", &plan.vjoy_report);
    }
    for (name, result) in &plan.screenshots {
        if let Err(why) = result {
            out.text(&format!("screenshots/{name}.not-taken.txt"), why);
        }
    }
    if let Some(text) = &plan.profile_text {
        let name = if plan.profile_name.is_empty() {
            "profile.xml"
        } else {
            &plan.profile_name
        };
        out.text(&format!("profile/{name}"), text);
    }
    if let Some(text) = &plan.windows_errors {
        out.text("windows-errors.txt", text);
    }
    Ok((out.list, dumps))
}

/// README.txt for a zip whose text entries are `texts` (name, size as written) and whose crash
/// dumps are `dumps`: the description, the doctor's list and every file with its size.
pub(crate) fn readme_of(plan: &Plan, texts: &[(String, u64)], dumps: &[(String, u64)]) -> String {
    let mut included = texts.to_vec();
    included.extend(binary_sizes(plan));
    let doctor = plan.doctor.as_deref().map(|d| clean_text(plan, d));
    readme_top::readme(
        &plan.made,
        &clean_text(plan, &plan.description),
        doctor.as_deref(),
        plan.profile_text.is_some(),
        &included,
        dumps,
    )
}

/// The names and texts of the zip's entries, README first.
pub fn entries(plan: &Plan, max_log_bytes: u64) -> Result<Vec<(String, String)>, WriteError> {
    let (list, dumps) = pending(plan)?;
    let texts: Vec<(String, String)> = list.iter().map(|p| p.read(plan, max_log_bytes)).collect();
    let sizes: Vec<(String, u64)> = texts
        .iter()
        .map(|(n, t)| (n.clone(), t.len() as u64))
        .collect();
    let mut all = vec![("README.txt".to_owned(), readme_of(plan, &sizes, &dumps))];
    all.extend(texts);
    Ok(all)
}

/// The chosen picture and .gmap entries: (name in the zip, the bytes).
fn binary_parts(plan: &Plan) -> impl Iterator<Item = (String, &Vec<u8>)> {
    let exports = plan.exports.iter().filter_map(|(name, result)| {
        let bytes = result.as_ref().ok()?;
        Some((clean_name(plan, &format!("exports/{name}.gmap")), bytes))
    });
    let shots = plan.screenshots.iter().filter_map(|(name, result)| {
        let bytes = result.as_ref().ok()?;
        Some((clean_name(plan, &format!("screenshots/{name}.png")), bytes))
    });
    exports.chain(shots).filter(|(name, _)| plan.wants(name))
}

/// The sizes of [`binary_entries`], without copying their bytes.
fn binary_sizes(plan: &Plan) -> Vec<(String, u64)> {
    binary_parts(plan)
        .map(|(name, bytes)| (name, bytes.len() as u64))
        .collect()
}

/// The zip's picture and .gmap entries (bytes; the .gmap is already cleaned of the user's
/// names by Export, the names of the files are scrubbed here).
pub fn binary_entries(plan: &Plan) -> Vec<(String, Vec<u8>)> {
    binary_parts(plan)
        .map(|(name, bytes)| (name, bytes.clone()))
        .collect()
}

/// Writes a plan's zip at `dest` (a part file, then swapped in, so a failure leaves no half
/// zip). `stamp` is the time the entries are marked with.
pub fn write_plan_zip(plan: &Plan, dest: &Path, stamp: &LocalTime) -> Result<(), WriteError> {
    write_zip_limited(plan, dest, stamp, MAX_LOG_BYTES)
}

/// [`write_zip`] with the size limit of a log given (tests use a small one).
pub fn write_zip_limited(
    plan: &Plan,
    dest: &Path,
    stamp: &LocalTime,
    max_log_bytes: u64,
) -> Result<(), WriteError> {
    let mut part_name = dest.as_os_str().to_owned();
    part_name.push(".part");
    let part = PathBuf::from(part_name);
    let result = write_part(plan, &part, stamp, max_log_bytes).and_then(|()| {
        std::fs::rename(&part, dest)
            .map_err(|e| WriteError::from_io(e, &[&shown(&part), &shown(dest)], OsStyle::WinError))
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

fn write_part(
    plan: &Plan,
    part: &Path,
    stamp: &LocalTime,
    max_log_bytes: u64,
) -> Result<(), WriteError> {
    let entries = entries(plan, max_log_bytes)?;
    let part_text = shown(part);
    let file = std::fs::File::create(part)
        .map_err(|e| WriteError::from_io(e, &[&part_text], OsStyle::Errno))?;
    let to_error = |e: zip::result::ZipError| {
        let io_error = match e {
            zip::result::ZipError::Io(io_error) => io_error,
            other => io::Error::other(other.to_string()),
        };
        WriteError {
            text: os_error_text_paths(&io_error, &[], OsStyle::Errno),
            error: io_error,
            style: OsStyle::Errno,
        }
    };
    let mut zip = zip::ZipWriter::new(file);
    // `ZipFile.writestr(name, data)`: `external_attr` is `0o600 << 16` (no file-type bits).
    let mut options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .external_attributes(0o600 << 16);
    if let Ok(year) = u16::try_from(stamp.year) {
        if let Ok(time) = zip::DateTime::from_date_and_time(
            year,
            stamp.month as u8,
            stamp.day as u8,
            stamp.hour as u8,
            stamp.minute as u8,
            stamp.second as u8,
        ) {
            options = options.last_modified_time(time);
        }
    }
    for (name, text) in &entries {
        zip.start_file(name.as_str(), options).map_err(to_error)?;
        zip.write_all(text.as_bytes())
            .map_err(|e| WriteError::from_io(e, &[], OsStyle::Errno))?;
    }
    for (name, bytes) in binary_entries(plan) {
        zip.start_file(name.as_str(), options).map_err(to_error)?;
        zip.write_all(&bytes)
            .map_err(|e| WriteError::from_io(e, &[], OsStyle::Errno))?;
    }
    zip.finish().map_err(to_error)?;
    Ok(())
}

// ---------------------------------------------------------------- failures

/// An exception as `failure_text` reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Failure {
    /// The exception class name when it is an `OSError` (`PermissionError`, `FileNotFoundError`,
    /// `OSError` ...); `None` for any other exception.
    pub os_class: Option<String>,
    /// `str(exc.strerror or exc)`.
    pub reason: String,
}

/// Which file, which folder and why (as 07 Q19).
pub fn failure_text(dest: &Path, failure: Option<&Failure>) -> String {
    let reason = failure
        .filter(|f| {
            f.os_class
                .as_deref()
                .is_some_and(|c| c != "PermissionError" && c != "FileNotFoundError")
        })
        .map(|f| f.reason.clone())
        .unwrap_or_default();
    let why = if reason.is_empty() {
        write_problem(dest, FALLBACK)
    } else {
        reason
    };
    let parent = dest
        .parent()
        .map(shown)
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| ".".to_owned());
    format!(
        "{FAILURE_LEAD} {} couldn't be written to {parent}: {why}.",
        file_name(dest)
    )
}

/// `write_zip`, then (ok, message): where the zip went, or the failure. A failure is logged to
/// `log` as the "system" log's warning.
pub fn save(
    plan: &Plan,
    dest: &Path,
    stamp: &LocalTime,
    log: &mut dyn FnMut(&str),
) -> (bool, String) {
    match write_plan_zip(plan, dest, stamp) {
        Ok(()) => (true, format!("Diagnostics saved to {}.", shown(dest))),
        Err(error) => {
            log(&format!(
                "Diagnostics: {} not written: {error}",
                shown(dest)
            ));
            (false, failure_text(dest, Some(&error.failure())))
        }
    }
}

#[cfg(test)]
mod scrub_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tour_tests;
#[cfg(test)]
mod windows_errors_tests;
#[cfg(test)]
mod zip_tests;
