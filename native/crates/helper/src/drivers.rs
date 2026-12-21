// SPDX-License-Identifier: GPL-3.0-only

//! Driver facts, the job and result files and the lost-devices file (spec 12 S25a, S25b):
//! the Rust twin of the parts of `gremlin/drivers.py` the helper uses. Registry reads go
//! through the `Registry` trait (real: `gremlin_os_win::registry`; tests: `MemoryRegistry`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::runner::{CommandError, CommandRunner};

/// One driver's facts (Python `DriverInfo`).
#[derive(Clone, Debug)]
pub struct DriverInfo {
    pub key: &'static str,
    pub name: &'static str,
    /// The version the program carries (the Drivers window compares with it).
    pub bundled_version: &'static str,
    pub bundled_file: &'static str,
    /// Empty: not known, never run.
    pub sha256: &'static str,
    pub signer_prefix: &'static str,
    pub install_args: &'static [&'static str],
    pub restart_codes: &'static [i64],
}

const MSI_ARGS: &[&str] = &["/exenoui", "/qn", "/norestart"];

pub const DRIVERS: [DriverInfo; 3] = [
    DriverInfo {
        key: "vjoy",
        name: "vJoy",
        bundled_version: "2.2.2.0",
        bundled_file: "vJoySetup_v2.2.2.0_Win10_Win11.exe",
        sha256: "ef569a3105cd301b89580f18f60c66b339e95296acf2c0dfcaf4b4bbf8ab68fe",
        signer_prefix: "Brunner Elektronik AG",
        install_args: &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"],
        restart_codes: &[8],
    },
    DriverInfo {
        key: "vigembus",
        name: "ViGEmBus",
        bundled_version: "1.22.0",
        bundled_file: "ViGEmBus_1.22.0_x64_x86_arm64.exe",
        sha256: "89220a7865076b342892f98865f3499fb7c4cfd673159e89d352c360fd014c6a",
        signer_prefix: "Nefarius Software Solutions",
        install_args: MSI_ARGS,
        restart_codes: &[3010, 1641],
    },
    DriverInfo {
        key: "hidhide",
        name: "HidHide",
        bundled_version: "1.5.230",
        bundled_file: "HidHide_1.5.230_x64.exe",
        sha256: "f4bbbcb82e6258641b887c74bc81c4c5f66e4aa811808dfc304347687b7605f6",
        signer_prefix: "Nefarius Software Solutions",
        install_args: MSI_ARGS,
        restart_codes: &[3010, 1641],
    },
];

pub fn driver(key: &str) -> Option<&'static DriverInfo> {
    DRIVERS.iter().find(|d| d.key == key)
}

// -- registry ---------------------------------------------------------------

/// Read-only HKLM reads and file versions.
pub trait Registry {
    fn value(&self, path: &str, name: &str) -> Option<String>;
    fn subkeys(&self, path: &str) -> Vec<String>;
    fn file_version(&self, path: &str) -> String;
}

/// The real registry.
pub struct WindowsRegistry;

impl Registry for WindowsRegistry {
    fn value(&self, path: &str, name: &str) -> Option<String> {
        gremlin_os_win::registry::value(path, name)
    }
    fn subkeys(&self, path: &str) -> Vec<String> {
        gremlin_os_win::registry::subkeys(path)
    }
    fn file_version(&self, path: &str) -> String {
        gremlin_os_win::registry::file_version(path)
    }
}

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
const VJOY_UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{8E31F76F-74C3-47F1-9550-E041EEDC5FBB}_is1";
const HIDHIDE_KEY: &str = r"SOFTWARE\Nefarius Software Solutions e.U.\HidHide";
const VIGEMBUS_DISPLAY_NAMES: [&str; 2] = [
    "ViGEm Bus Driver",
    "Nefarius Virtual Gamepad Emulation Bus Driver",
];

/// The first Uninstall subkey whose DisplayName starts with the prefix:
/// (subkey, DisplayName, DisplayVersion, UninstallString).
pub fn uninstall_entry(prefix: &str, reg: &dyn Registry) -> Option<(String, [String; 3])> {
    for name in reg.subkeys(UNINSTALL) {
        let path = format!(r"{UNINSTALL}\{name}");
        let get = |field: &str| reg.value(&path, field).unwrap_or_default();
        if get("DisplayName").starts_with(prefix) {
            return Some((
                name,
                [
                    get("DisplayName"),
                    get("DisplayVersion"),
                    get("UninstallString"),
                ],
            ));
        }
    }
    None
}

/// The installed version of a driver; empty when it is not installed.
pub fn installed_version(key: &str, reg: &dyn Registry, vigembus_sys: &str) -> String {
    // Test mode's fake state (13 S47, set only by `test.set_driver`) before the registry.
    if let Some(state) = gremlin_core::test_drivers::get(key) {
        let bundled = DRIVERS
            .iter()
            .find(|d| d.key == key)
            .map_or("", |d| d.bundled_version);
        return gremlin_core::test_drivers::version(state, bundled);
    }
    registry_version(key, reg, vigembus_sys)
}

/// The installed version from the registry (and ViGEmBus's file), never test mode's fake state.
pub fn registry_version(key: &str, reg: &dyn Registry, vigembus_sys: &str) -> String {
    match key {
        "vjoy" => reg
            .value(VJOY_UNINSTALL, "DisplayVersion")
            .unwrap_or_default(),
        "vigembus" => {
            // The entry first: the .sys file's version can lag the installer's.
            for display in VIGEMBUS_DISPLAY_NAMES {
                if let Some((_, [_, version, _])) = uninstall_entry(display, reg) {
                    if !version.is_empty() {
                        return version;
                    }
                }
            }
            reg.file_version(vigembus_sys)
        }
        "hidhide" => reg.value(HIDHIDE_KEY, "Version").unwrap_or_default(),
        _ => String::new(),
    }
}

// -- file checks ------------------------------------------------------------

/// The checks before a driver installer may run; "" = passed, else why not.
pub trait FileChecks {
    fn bundled(&self, path: &str, info: &DriverInfo) -> String;
    fn download(&self, path: &str, info: &DriverInfo) -> String;
}

pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
    }
    Ok(hex::encode(digest.finalize()))
}

/// "" when the bundled file's SHA-256 matches, else why it must not run.
pub fn check_bundled(path: &str, info: &DriverInfo) -> String {
    if info.sha256.is_empty() {
        return format!("no SHA-256 is known for the bundled {}", info.name);
    }
    if !Path::new(path).is_file() {
        return format!("bundled {} file not found: {path}", info.name);
    }
    match sha256_of(Path::new(path)) {
        Err(error) => format!("bundled {} file couldn't be read: {error}", info.name),
        Ok(actual) if !actual.eq_ignore_ascii_case(info.sha256) => {
            format!(
                "bundled {} file fingerprint (SHA-256) doesn't match",
                info.name
            )
        }
        Ok(_) => String::new(),
    }
}

/// (valid, signer subject) of a file's Windows signature.
pub trait Signer {
    fn sign(&self, path: &str) -> (bool, String);
}

/// The CN part of a certificate subject ("CN=Name, O=..." or quoted).
pub fn subject_cn(subject: &str) -> String {
    let mut rest = subject;
    loop {
        let trimmed = rest.trim_start();
        if let Some(value) = trimmed.strip_prefix("CN=") {
            return if let Some(quoted) = value.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = quoted.chars().peekable();
                while let Some(c) = chars.next() {
                    if c == '"' {
                        if chars.peek() == Some(&'"') {
                            out.push('"');
                            chars.next();
                            continue;
                        }
                        break;
                    }
                    out.push(c);
                }
                out
            } else {
                value.split(',').next().unwrap_or("").trim().to_owned()
            };
        }
        match rest.find(',') {
            Some(at) => rest = &rest[at + 1..],
            None => return String::new(),
        }
    }
}

/// "" when the Windows signature is valid and from the expected signer.
pub fn check_download(path: &str, info: &DriverInfo, signer: &dyn Signer) -> String {
    if !Path::new(path).is_file() {
        return format!("downloaded {} file not found: {path}", info.name);
    }
    let (valid, subject) = signer.sign(path);
    if !valid {
        return format!("downloaded {} has no valid digital signature", info.name);
    }
    let name = subject_cn(&subject);
    if !name.starts_with(info.signer_prefix) {
        let shown = if name.is_empty() {
            "unknown"
        } else {
            name.as_str()
        };
        return format!(
            "downloaded {} is signed by {shown}, not {}",
            info.name, info.signer_prefix
        );
    }
    String::new()
}

/// (valid, subject) from PowerShell's two output lines (UTF-8; bad bytes are replaced).
pub fn signer_output(raw: &[u8]) -> (bool, String) {
    let text = String::from_utf8_lossy(raw);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    match lines.first() {
        None => (false, String::new()),
        Some(first) => (
            *first == "Valid",
            lines.get(1).copied().unwrap_or("").to_owned(),
        ),
    }
}

/// The real signer: PowerShell `Get-AuthenticodeSignature`, bounded.
pub struct PowerShellSigner<'a> {
    pub commands: &'a dyn CommandRunner,
}

const SIGNER_TIMEOUT: Duration = Duration::from_secs(30);

impl Signer for PowerShellSigner<'_> {
    fn sign(&self, path: &str) -> (bool, String) {
        let literal = path.replace('\'', "''");
        let script = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             $s = Get-AuthenticodeSignature -LiteralPath '{literal}'; \
             Write-Output $s.Status; Write-Output $s.SignerCertificate.Subject"
        );
        let command: Vec<String> = [
            "powershell.exe",
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .chain(std::iter::once(script))
        .collect();
        match self.commands.run(&command, SIGNER_TIMEOUT) {
            Ok((_, out)) => signer_output(out.as_bytes()),
            Err(CommandError::Timeout | CommandError::Spawn(_)) => (false, String::new()),
        }
    }
}

/// The real checks: SHA-256 for a bundled file, a signature for a download.
pub struct RealChecks<'a> {
    pub signer: &'a dyn Signer,
}

impl FileChecks for RealChecks<'_> {
    fn bundled(&self, path: &str, info: &DriverInfo) -> String {
        check_bundled(path, info)
    }
    fn download(&self, path: &str, info: &DriverInfo) -> String {
        check_download(path, info, self.signer)
    }
}

// -- vJoy layouts -----------------------------------------------------------

/// vJoyConfig's axis names in order (`gremlin.axis_names.AXES`).
pub const VJOY_AXES: [&str; 8] = ["x", "y", "z", "rx", "ry", "rz", "sl0", "sl1"];
pub const VJOY_AXIS_LABELS: [&str; 8] = ["X", "Y", "Z", "Rx", "Ry", "Rz", "S1", "S2"];
pub const VJOY_MAX_DEVICES: i64 = 16;

/// The axis table's short name: "sl0" -> "S1"; an unknown name upper-cased.
pub fn axis_label(name: &str) -> String {
    let lower = name.to_lowercase();
    VJOY_AXES
        .iter()
        .position(|a| *a == lower)
        .map_or_else(|| name.to_uppercase(), |i| VJOY_AXIS_LABELS[i].to_owned())
}

/// One vJoy device layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VJoyDevice {
    pub id: i64,
    /// Ticked axis names, in `VJOY_AXES` order (unknown names last, sorted).
    pub axes: Vec<String>,
    pub buttons: i64,
    pub hats: i64,
}

impl VJoyDevice {
    pub fn new(id: i64, axes: &[String], buttons: i64, hats: i64) -> Self {
        let mut names: Vec<String> = axes.iter().map(|a| a.to_lowercase()).collect();
        names.sort();
        names.dedup();
        let mut ordered: Vec<String> = VJOY_AXES
            .iter()
            .filter(|a| names.iter().any(|n| n == *a))
            .map(|a| (*a).to_owned())
            .collect();
        ordered.extend(
            names
                .into_iter()
                .filter(|n| !VJOY_AXES.contains(&n.as_str())),
        );
        Self {
            id,
            axes: ordered,
            buttons,
            hats,
        }
    }

    /// A vJoy device with every axis, 128 buttons and 4 hats.
    pub fn full(id: i64) -> Self {
        let axes: Vec<String> = VJOY_AXES.iter().map(|a| (*a).to_owned()).collect();
        Self::new(id, &axes, 128, 4)
    }

    /// "" when the layout can be set up, else why not.
    pub fn problem(&self) -> String {
        if !(1..=VJOY_MAX_DEVICES).contains(&self.id) {
            return format!("device number {} is outside 1-16", self.id);
        }
        let unknown: Vec<&str> = self
            .axes
            .iter()
            .map(String::as_str)
            .filter(|a| !VJOY_AXES.contains(a))
            .collect();
        if !unknown.is_empty() {
            return format!("device {}: unknown axis {}", self.id, unknown.join(", "));
        }
        if !(0..=128).contains(&self.buttons) {
            return format!("device {}: buttons {} outside 0-128", self.id, self.buttons);
        }
        if !(0..=4).contains(&self.hats) {
            return format!("device {}: hats {} outside 0-4", self.id, self.hats);
        }
        String::new()
    }

    fn layout(&self) -> (&[String], i64, i64) {
        (&self.axes, self.buttons, self.hats)
    }
}

// -- the job and result files -------------------------------------------------

pub const JOB_OPS: [&str; 5] = ["install", "update", "remove", "vjoy_setup", "vjoy_restore"];
pub const FILE_KINDS: [&str; 2] = ["download", "bundled"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobFile {
    pub path: String,
    /// "download" | "bundled".
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub op: String,
    pub driver: String,
    pub files: Vec<JobFile>,
    pub devices: Vec<VJoyDevice>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobResult {
    /// "waiting" | "running" | "done" | "failed".
    pub state: String,
    pub message: String,
    pub restart: bool,
    /// "bundled" | "download" | "".
    pub used: String,
    pub lost: Vec<VJoyDevice>,
    pub added: Vec<i64>,
}

impl JobResult {
    pub fn new(state: &str, message: impl Into<String>, restart: bool, used: &str) -> Self {
        Self {
            state: state.to_owned(),
            message: message.into(),
            restart,
            used: used.to_owned(),
            lost: Vec::new(),
            added: Vec::new(),
        }
    }

    pub fn state_only(state: &str) -> Self {
        Self::new(state, "", false, "")
    }
}

fn device_value(d: &VJoyDevice) -> Value {
    json!({"id": d.id, "axes": d.axes, "buttons": d.buttons, "hats": d.hats})
}

fn int_of(value: Option<&Value>, what: &str) -> Result<i64, String> {
    match value {
        Some(Value::Number(n)) if n.is_i64() || n.is_u64() => n
            .as_i64()
            .ok_or_else(|| format!("{what} is not a whole number")),
        _ => Err(format!("{what} is not a whole number")),
    }
}

fn axes_of(value: Option<&Value>) -> Result<Vec<String>, String> {
    let bad = || "axes is not a list of known axis names".to_owned();
    match value {
        None => Ok(VJOY_AXES.iter().map(|a| (*a).to_owned()).collect()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|i| match i.as_str() {
                Some(s) if VJOY_AXES.contains(&s) => Ok(s.to_owned()),
                _ => Err(bad()),
            })
            .collect(),
        Some(_) => Err(bad()),
    }
}

/// A checked device from its file object.
fn device_from(item: &Value, place: &str) -> Result<VJoyDevice, String> {
    let Some(map) = item.as_object() else {
        return Err(format!("{place}: bad device entry {item}"));
    };
    let device = VJoyDevice::new(
        int_of(map.get("id"), "device id")?,
        &axes_of(map.get("axes"))?,
        match map.get("buttons") {
            None => 128,
            other => int_of(other, "buttons")?,
        },
        match map.get("hats") {
            None => 4,
            other => int_of(other, "hats")?,
        },
    );
    let problem = device.problem();
    if problem.is_empty() {
        Ok(device)
    } else {
        Err(format!("{place}: {problem}"))
    }
}

fn is_version_one(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Number(n)) => n.as_f64() == Some(1.0),
        Some(Value::Bool(b)) => *b,
        _ => false,
    }
}

/// The jobs in a job file; Err(text) for a missing or bad file (the exit-2 case).
pub fn read_jobs(path: &Path) -> Result<Vec<Job>, String> {
    let text = std::fs::read(path).map_err(|e| format!("job file could not be read: {e}"))?;
    let data: Value = String::from_utf8(text.clone())
        .map_err(|_| gremlin_core::pyjson::utf8_error_text(&text).unwrap_or_default())
        .and_then(|t| gremlin_core::pyjson::parse(&t))
        .map_err(|e| format!("job file could not be read: {e}"))?;
    let Some(root) = data
        .as_object()
        .filter(|m| is_version_one(m.get("version")))
    else {
        return Err("job file has no version 1".to_owned());
    };
    let Some(Value::Array(raw_jobs)) = root.get("jobs") else {
        return Err("job file has no job list".to_owned());
    };
    let mut jobs = Vec::new();
    for (index, raw) in raw_jobs.iter().enumerate() {
        let number = index + 1;
        let Some(raw) = raw.as_object() else {
            return Err(format!("job {number} is not an object"));
        };
        let op = raw
            .get("op")
            .and_then(Value::as_str)
            .filter(|o| JOB_OPS.contains(o));
        let Some(op) = op else {
            return Err(format!(
                "job {number}: unknown op {}",
                crate::protocol::py_repr(raw.get("op").unwrap_or(&Value::Null))
            ));
        };
        let driver_name = raw
            .get("driver")
            .and_then(Value::as_str)
            .filter(|d| driver(d).is_some());
        let Some(driver_name) = driver_name else {
            return Err(format!(
                "job {number}: unknown driver {}",
                crate::protocol::py_repr(raw.get("driver").unwrap_or(&Value::Null))
            ));
        };
        let files = match raw.get("files") {
            None => &Vec::new(),
            Some(Value::Array(items)) => items,
            Some(_) => return Err(format!("job {number}: files is not a list")),
        };
        let mut clean_files = Vec::new();
        for item in files {
            let path = item.get("path").and_then(Value::as_str);
            let kind = item
                .get("kind")
                .and_then(Value::as_str)
                .filter(|k| FILE_KINDS.contains(k));
            match (item.is_object(), path, kind) {
                (true, Some(path), Some(kind)) => clean_files.push(JobFile {
                    path: path.to_owned(),
                    kind: kind.to_owned(),
                }),
                _ => {
                    return Err(format!(
                        "job {number}: bad file entry {}",
                        crate::protocol::py_repr(item)
                    ))
                }
            }
        }
        if (op == "install" || op == "update") && clean_files.is_empty() {
            return Err(format!("job {number}: {op} lists no file"));
        }
        let raw_devices = match raw.get("devices") {
            None => &Vec::new(),
            Some(Value::Array(items)) => items,
            Some(_) => return Err(format!("job {number}: devices is not a list")),
        };
        let devices = raw_devices
            .iter()
            .map(|item| device_from(item, &format!("job {number}")))
            .collect::<Result<Vec<_>, _>>()?;
        if (op == "vjoy_setup" || op == "vjoy_restore")
            && (driver_name != "vjoy" || devices.is_empty())
        {
            return Err(format!("job {number}: {op} needs vjoy and devices"));
        }
        if op == "remove" && driver_name != "hidhide" {
            return Err(format!("job {number}: only HidHide can be removed"));
        }
        jobs.push(Job {
            op: op.to_owned(),
            driver: driver_name.to_owned(),
            files: clean_files,
            devices,
        });
    }
    Ok(jobs)
}

/// Writes JSON to `path` through a temporary file in the same folder; a reader holding
/// the file open can block the swap for a moment, so a refused swap is retried
/// (20 tries, 50 ms apart).
pub fn atomic_write_json(path: &Path, data: &Value) -> std::io::Result<()> {
    atomic_write_staged(path, data).map_err(|(e, _)| e)
}

/// Which step of `drivers._atomic_write_json` failed, so the error reads as Python's
/// `OSError` does (the call and its paths decide the text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteStage {
    /// `path.parent.mkdir(parents=True, exist_ok=True)`: a Windows call on the folder.
    Mkdir(PathBuf),
    /// `open(tmp, "w")`: a C-runtime call on the temporary file.
    Open(PathBuf),
    /// Writing, flushing or `os.fsync`: no path in the text.
    Write,
    /// `os.replace(tmp, path)`: a Windows call on both.
    Replace(PathBuf, PathBuf),
}

impl WriteStage {
    /// `str(OSError)` as Python's `drivers._atomic_write_json` raises it for `e`.
    pub fn python_text(&self, e: &std::io::Error) -> String {
        use gremlin_core::os_errors::{os_error_text_paths, OsStyle};
        let shown = |p: &Path| p.to_string_lossy().into_owned();
        match self {
            Self::Mkdir(dir) => os_error_text_paths(e, &[&shown(dir)], OsStyle::WinError),
            Self::Open(tmp) => os_error_text_paths(e, &[&shown(tmp)], OsStyle::Errno),
            Self::Write => os_error_text_paths(e, &[], OsStyle::Errno),
            Self::Replace(from, to) => {
                os_error_text_paths(e, &[&shown(from), &shown(to)], OsStyle::WinError)
            }
        }
    }
}

impl WriteStage {
    /// The plain words for `e` and the name of the file or folder the step worked on
    /// (question 22 a); `fallback` names the job file for a step that has no path.
    pub fn plain_text(&self, e: &std::io::Error, fallback: &Path) -> String {
        let path = match self {
            Self::Mkdir(p) | Self::Open(p) | Self::Replace(_, p) => p.as_path(),
            Self::Write => fallback,
        };
        let name = path.file_name().unwrap_or(path.as_os_str());
        format!(
            "{} ({})",
            gremlin_core::os_errors::plain_reason(e),
            name.to_string_lossy()
        )
    }
}

/// An `OSError` as Python raises it: the class `OSError` becomes for the error's code
/// (`FileNotFoundError`, `PermissionError`, ...) and `str(error)`, which is what
/// `log.warning("... %s", error)` shows and what a traceback's last line says after the class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyOsError {
    pub class: &'static str,
    pub text: String,
}

impl std::fmt::Display for PyOsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl PyOsError {
    fn staged(e: &std::io::Error, stage: &WriteStage) -> Self {
        Self {
            class: gremlin_core::os_errors::os_error_class(e),
            text: stage.python_text(e),
        }
    }

    /// `Path.unlink()`: a Windows call on one path (`[WinError 5] Access is denied: 'p'`).
    fn unlink(e: &std::io::Error, path: &Path) -> Self {
        use gremlin_core::os_errors::{os_error_text_paths, OsStyle};
        Self {
            class: gremlin_core::os_errors::os_error_class(e),
            text: os_error_text_paths(e, &[&path.to_string_lossy()], OsStyle::WinError),
        }
    }
}

/// `Path.unlink(missing_ok=True)`.
fn unlink_missing_ok(path: &Path) -> Result<(), PyOsError> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(PyOsError::unlink(&e, path)),
        _ => Ok(()),
    }
}

/// `drivers._atomic_write_json`, its error as Python raises it.
fn atomic_write_py(path: &Path, data: &Value) -> Result<(), PyOsError> {
    atomic_write_staged(path, data).map_err(|(e, stage)| PyOsError::staged(&e, &stage))
}

fn atomic_write_staged(path: &Path, data: &Value) -> Result<(), (std::io::Error, WriteStage)> {
    use std::io::Write;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| (e, WriteStage::Mkdir(parent.to_path_buf())))?;
    }
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    // `json.dump(data, fh, indent=2)`.
    let text = gremlin_core::device_zip::dumps_indent2(data);
    {
        let mut file =
            std::fs::File::create(&tmp).map_err(|e| (e, WriteStage::Open(tmp.clone())))?;
        let wrote = file
            .write_all(text.as_bytes())
            .and_then(|()| file.flush())
            .and_then(|()| file.sync_all());
        wrote.map_err(|e| (e, WriteStage::Write))?;
    }
    for attempt in 0..20 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && attempt < 19 => {
                SystemClock.sleep(Duration::from_millis(50));
            }
            Err(e) => return Err((e, WriteStage::Replace(tmp.clone(), path.to_path_buf()))),
        }
    }
    Ok(())
}

/// Writes the job file the helper reads (`drivers.write_jobs`); the error is the plain reason
/// and the file's name for the step that failed (question 22 a); Python's full `OSError`
/// text goes to the log.
pub fn write_jobs(path: &Path, jobs: &[Job]) -> Result<(), String> {
    atomic_write_staged(path, &jobs_value(jobs)).map_err(|(e, stage)| {
        log::info!(target: "system", "The job file couldn't be written: {}", stage.python_text(&e));
        stage.plain_text(&e, path)
    })
}

pub fn write_results(path: &Path, results: &[JobResult], finished: bool) -> std::io::Result<()> {
    let jobs: Vec<Value> = results
        .iter()
        .map(|r| {
            json!({
                "state": r.state,
                "message": r.message,
                "restart": r.restart,
                "used": r.used,
                "lost": r.lost.iter().map(device_value).collect::<Vec<_>>(),
                "added": r.added,
            })
        })
        .collect();
    atomic_write_json(
        path,
        &json!({"version": 1, "finished": finished, "jobs": jobs}),
    )
}

/// The results and the finished flag; ([], false) when missing or partial.
pub fn read_results(path: &Path) -> (Vec<JobResult>, bool) {
    fn parse(path: &Path) -> Option<(Vec<JobResult>, bool)> {
        let data: Value =
            gremlin_core::pyjson::parse(&String::from_utf8(std::fs::read(path).ok()?).ok()?)
                .ok()?;
        let root = data
            .as_object()
            .filter(|m| is_version_one(m.get("version")))?;
        let mut results = Vec::new();
        for item in root.get("jobs")?.as_array()? {
            let state = item.get("state")?.as_str()?;
            if !["waiting", "running", "done", "failed"].contains(&state) {
                return None;
            }
            let lost = match item.get("lost") {
                None => Vec::new(),
                Some(v) => v
                    .as_array()?
                    .iter()
                    .map(|d| device_from(d, "result"))
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?,
            };
            let added = match item.get("added") {
                None => Vec::new(),
                Some(v) => v
                    .as_array()?
                    .iter()
                    .map(|i| int_of(Some(i), "added id"))
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?,
            };
            results.push(JobResult {
                state: state.to_owned(),
                message: item
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                restart: item
                    .get("restart")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                used: item
                    .get("used")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
                lost,
                added,
            });
        }
        let finished = root
            .get("finished")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some((results, finished))
    }
    parse(path).unwrap_or_default()
}

// -- the lost-devices file (12 S25b) ------------------------------------------

pub const LOST_FILE: &str = "vjoy_lost.json";
/// The data folder below `%USERPROFILE%`.
pub const DATA_FOLDER: &str = "Gremlin Platforms";

/// `%USERPROFILE%\Gremlin Platforms`.
pub fn data_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(DATA_FOLDER)
}

/// The devices a vJoy update lost and nobody has put back; empty when none.
pub fn read_lost(path: &Path) -> Vec<VJoyDevice> {
    fn parse(path: &Path) -> Option<Vec<VJoyDevice>> {
        let data: Value =
            gremlin_core::pyjson::parse(&String::from_utf8(std::fs::read(path).ok()?).ok()?)
                .ok()?;
        let root = data
            .as_object()
            .filter(|m| is_version_one(m.get("version")))?;
        let list = match root.get("devices") {
            None => &Vec::new(),
            Some(v) => v.as_array()?,
        };
        list.iter().map(|d| device_from(d, "lost").ok()).collect()
    }
    let mut devices = parse(path).unwrap_or_default();
    devices.sort_by_key(|d| d.id);
    devices
}

fn store_lost(path: &Path, mut devices: Vec<VJoyDevice>) -> Result<(), PyOsError> {
    if devices.is_empty() {
        return unlink_missing_ok(path);
    }
    devices.sort_by_key(|d| d.id);
    let list: Vec<Value> = devices.iter().map(device_value).collect();
    atomic_write_py(path, &json!({"version": 1, "devices": list}))
}

/// Adds the devices, replacing older entries with the same ids.
pub fn write_lost(path: &Path, devices: &[VJoyDevice]) -> Result<(), PyOsError> {
    if devices.is_empty() {
        return Ok(());
    }
    let mut kept: Vec<VJoyDevice> = read_lost(path)
        .into_iter()
        .filter(|d| !devices.iter().any(|n| n.id == d.id))
        .collect();
    kept.extend(devices.iter().cloned());
    store_lost(path, kept)
}

/// Forgets the ids; the file goes when nothing is left.
pub fn clear_lost(path: &Path, ids: &[i64]) -> Result<(), PyOsError> {
    store_lost(
        path,
        read_lost(path)
            .into_iter()
            .filter(|d| !ids.contains(&d.id))
            .collect(),
    )
}

/// Forgets remembered devices that are present again with the same layout.
pub fn prune_lost(path: &Path, current: &[VJoyDevice]) -> Result<(), PyOsError> {
    let remembered = read_lost(path);
    let kept: Vec<VJoyDevice> = remembered
        .iter()
        .filter(|d| {
            !current
                .iter()
                .any(|c| c.id == d.id && c.layout() == d.layout())
        })
        .cloned()
        .collect();
    if kept.len() != remembered.len() {
        store_lost(path, kept)?;
    }
    Ok(())
}

/// (lost, added): lost = before-devices missing after or with another layout, as they
/// were before; added = new ids.
pub fn compare_devices(before: &[VJoyDevice], after: &[VJoyDevice]) -> (Vec<VJoyDevice>, Vec<i64>) {
    let mut lost: Vec<VJoyDevice> = before
        .iter()
        .filter(|d| {
            !after
                .iter()
                .any(|a| a.id == d.id && a.layout() == d.layout())
        })
        .cloned()
        .collect();
    lost.sort_by_key(|d| d.id);
    let mut added: Vec<i64> = after
        .iter()
        .filter(|a| !before.iter().any(|d| d.id == a.id))
        .map(|a| a.id)
        .collect();
    added.sort_unstable();
    (lost, added)
}

// -- the Drivers window's pieces (H8) ----------------------------------------
//
// What Tools > Drivers decides, shared with the helper's facts above: the Rust twin of the
// rest of `gremlin/drivers.py` that `gremlin/ui/drivers_model.py` used (versions and state,
// the vJoy presets and checks, the box texts, the job file writer and the HidHide
// `pending.json`). The window itself is `gremlin_ui::drivers_window`.

/// The digit runs of a version text ("1.5.230" -> [1, 5, 230]); any script's decimal
/// digits count, as in Python.
pub fn version_tuple(text: &str) -> Vec<u64> {
    version_runs(text)
        .iter()
        .map(|run| {
            run.parse::<u64>()
                .unwrap_or(if run.is_empty() { 0 } else { u64::MAX })
        })
        .collect()
}

/// The digit runs of a version text (any script's decimal digits, as Python's regex digit
/// class takes them and `int()` reads them) with leading zeros dropped, so any length
/// compares as the whole number (Python's `int` has no upper limit; a `u64` would clamp).
fn version_runs(text: &str) -> Vec<String> {
    let mut runs = Vec::new();
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if let Some(digit) = gremlin_core::pytext::decimal_digit(c) {
            run.push(char::from_digit(digit, 10).unwrap_or('0'));
        } else if !run.is_empty() {
            runs.push(run.trim_start_matches('0').to_owned());
            run.clear();
        }
    }
    runs
}

/// -1, 0 or 1: `a` older than, the same as or newer than `b` (missing parts count as 0).
pub fn compare_versions(a: &str, b: &str) -> i32 {
    let (mut left, mut right) = (version_runs(a), version_runs(b));
    let width = left.len().max(right.len());
    left.resize(width, String::new());
    right.resize(width, String::new());
    // A run without its zeros is longer when it is bigger; equal lengths compare as text.
    let order = left
        .iter()
        .zip(&right)
        .map(|(x, y)| x.len().cmp(&y.len()).then_with(|| x.cmp(y)))
        .find(|o| o.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal);
    match order {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// One driver as the window lists it (Python `DriverStatus`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverStatus {
    pub key: String,
    pub name: String,
    pub installed: String,
    pub bundled: String,
    /// "missing" | "older" | "same" | "newer".
    pub state: &'static str,
}

/// The status of a driver whose installed version is `installed` ("" = not installed).
pub fn status_of(info: &DriverInfo, installed: &str) -> DriverStatus {
    let state = if installed.is_empty() {
        "missing"
    } else {
        match compare_versions(installed, info.bundled_version) {
            -1 => "older",
            0 => "same",
            _ => "newer",
        }
    };
    DriverStatus {
        key: info.key.to_owned(),
        name: info.name.to_owned(),
        installed: installed.to_owned(),
        bundled: info.bundled_version.to_owned(),
        state,
    }
}

/// The row's version text (01 S187).
pub fn label_for(status: &DriverStatus) -> String {
    match status.state {
        "missing" => "not installed".to_owned(),
        "older" => format!(
            "update available: {} \u{2192} {}",
            status.installed, status.bundled
        ),
        _ => status.installed.clone(),
    }
}

/// Button count of a new device: vJoy 1 = 128, 2 = 127, ... 0-128.
pub fn default_buttons(vjoy_id: i64) -> i64 {
    (129 - vjoy_id).clamp(0, 128)
}

/// A new device: all axes, the countdown button count, 4 hats.
pub fn new_device(vjoy_id: i64) -> VJoyDevice {
    let axes: Vec<String> = VJOY_AXES.iter().map(|a| (*a).to_owned()).collect();
    VJoyDevice::new(vjoy_id, &axes, default_buttons(vjoy_id), 4)
}

/// The preset names, in the order the list shows them.
pub const PRESET_NAMES: [&str; 2] = ["1 device, full", "2 devices, full"];

/// The devices of a preset; `None` for a name that is not one.
pub fn preset(name: &str) -> Option<Vec<VJoyDevice>> {
    match name {
        "1 device, full" => Some(vec![new_device(1)]),
        "2 devices, full" => Some(vec![new_device(1), new_device(2)]),
        _ => None,
    }
}

impl VJoyDevice {
    /// The program's own sameness rule: axes, buttons, hats.
    pub fn layout_key(&self) -> (usize, i64, i64) {
        (self.axes.len(), self.buttons, self.hats)
    }

    /// The layout the helper compares: axes, buttons, hats.
    pub fn same_layout(&self, other: &VJoyDevice) -> bool {
        self.layout() == other.layout()
    }
}

/// Groups of 2+ device ids with the same layout, sorted.
pub fn alike_devices(devices: &[VJoyDevice]) -> Vec<Vec<i64>> {
    let mut by_key: Vec<((usize, i64, i64), Vec<i64>)> = Vec::new();
    for dev in devices {
        let key = dev.layout_key();
        match by_key.iter_mut().find(|(k, _)| *k == key) {
            Some((_, ids)) => ids.push(dev.id),
            None => by_key.push((key, vec![dev.id])),
        }
    }
    let mut groups: Vec<Vec<i64>> = by_key
        .into_iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(_, mut ids)| {
            ids.sort_unstable();
            ids
        })
        .collect();
    groups.sort();
    groups
}

/// False when `name` is the device's only ticked axis (vJoyConfig without -a would give
/// the device every axis).
pub fn can_untick_axis(device: &VJoyDevice, name: &str) -> bool {
    !(device.axes.iter().any(|a| a == name) && device.axes.len() <= 1)
}

fn names_of(ids: &[i64]) -> Vec<String> {
    ids.iter().map(|i| format!("vJoy {i}")).collect()
}

/// The Yes/No question before changing devices another program holds.
pub fn in_use_warning(ids: &[i64]) -> String {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    if ids.is_empty() {
        return String::new();
    }
    let names = names_of(&ids);
    let (who, verb, them) = if names.len() == 1 {
        (names[0].clone(), "is", "it")
    } else {
        (
            format!(
                "{} and {}",
                names[..names.len() - 1].join(", "),
                names[names.len() - 1]
            ),
            "are",
            "them",
        )
    };
    format!(
        "{who} {verb} in use by another program. Changing {them} can stop that program's \
         controls working until it restarts. Change {them} anyway?"
    )
}

/// One sentence per group of alike devices; "" when there are none.
pub fn alike_warning(groups: &[Vec<i64>]) -> String {
    groups
        .iter()
        .map(|group| {
            let names = names_of(group);
            let who = format!(
                "{} and {}",
                names[..names.len() - 1].join(", "),
                names[names.len() - 1]
            );
            format!(
                "{who} have the same number of axes, buttons and hats, so Gremlin-Platforms \
                 can't tell them apart and won't use them."
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn counted(n: i64, singular: &str, plural: &str) -> String {
    format!("{n} {}", if n == 1 { singular } else { plural })
}

fn joined(parts: &[String]) -> String {
    match parts.len() {
        0 => String::new(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    }
}

/// "vJoy 4 (8 axes, 32 buttons, 0 hats)".
pub fn device_brief(d: &VJoyDevice) -> String {
    format!(
        "vJoy {} ({}, {}, {})",
        d.id,
        counted(d.axes.len() as i64, "axis", "axes"),
        counted(d.buttons, "button", "buttons"),
        counted(d.hats, "hat", "hats")
    )
}

/// The "The vJoy update lost a device" text; "" when none.
pub fn lost_text(devices: &[VJoyDevice]) -> String {
    let mut devices = devices.to_vec();
    devices.sort_by_key(|d| d.id);
    if devices.is_empty() {
        return String::new();
    }
    let who = joined(&devices.iter().map(device_brief).collect::<Vec<_>>());
    if devices.len() == 1 {
        format!(
            "After updating vJoy, {who} is missing. It was probably set up with an older \
             vJoy tool that the new vJoy doesn't read. Gremlin-Platforms can put it back \
             exactly as it was."
        )
    } else {
        format!(
            "After updating vJoy, {who} are missing. They were probably set up with an older \
             vJoy tool that the new vJoy doesn't read. Gremlin-Platforms can put them back \
             exactly as they were."
        )
    }
}

/// "vJoy 1 was added by the vJoy update"; "" when none.
pub fn added_text(ids: &[i64]) -> String {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    if ids.is_empty() {
        return String::new();
    }
    let verb = if ids.len() == 1 { "was" } else { "were" };
    format!(
        "{} {verb} added by the vJoy update",
        joined(&names_of(&ids))
    )
}

/// The "vJoy update and your devices" text.
pub fn update_info_text(devices: &[VJoyDevice]) -> String {
    if devices.is_empty() {
        return "vJoy's devices couldn't be read before the update, so they can't be checked \
                afterwards. Check them in Tools \u{203A} Drivers after the update."
            .to_owned();
    }
    let mut ids: Vec<i64> = devices.iter().map(|d| d.id).collect();
    ids.sort_unstable();
    let names = names_of(&ids).join(", ");
    let noted = counted(ids.len() as i64, "vJoy device", "vJoy devices");
    format!(
        "Updating vJoy can lose vJoy devices that were set up with older vJoy tools. \
         Gremlin-Platforms has noted your {noted} ({names}) and checks them after the update. \
         If one is missing or different, you'll be asked whether to repair it."
    )
}

fn jobs_value(jobs: &[Job]) -> Value {
    let list: Vec<Value> = jobs
        .iter()
        .map(|job| {
            json!({
                "op": job.op,
                "driver": job.driver,
                "files": job
                    .files
                    .iter()
                    .map(|f| json!({"path": f.path, "kind": f.kind}))
                    .collect::<Vec<_>>(),
                "devices": job.devices.iter().map(device_value).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({"version": 1, "jobs": list})
}

/// `<app>\drivers\pending.json`: the HidHide update's second half waits here.
pub fn pending_path(app: &Path) -> PathBuf {
    app.join("drivers").join("pending.json")
}

/// The pending file's object; `None` when missing, bad or empty.
pub fn read_pending(app: &Path) -> Option<Map<String, Value>> {
    let text = std::fs::read(pending_path(app)).ok()?;
    match gremlin_core::pyjson::parse(&String::from_utf8(text).ok()?).ok()? {
        Value::Object(map) if !map.is_empty() => Some(map),
        _ => None,
    }
}

pub fn write_pending(app: &Path, data: &Value) -> Result<(), PyOsError> {
    atomic_write_py(&pending_path(app), data)
}

pub fn clear_pending(app: &Path) -> Result<(), PyOsError> {
    unlink_missing_ok(&pending_path(app))
}

/// A fake registry for tests: values by (lower-case path, name) and file versions.
#[derive(Default)]
pub struct MemoryRegistry {
    pub values: Map<String, Value>,
    pub paths: Vec<String>,
    pub files: Vec<(String, String)>,
}

impl MemoryRegistry {
    pub fn set(&mut self, path: &str, name: &str, value: &str) {
        self.paths.push(path.to_owned());
        self.values
            .insert(format!("{}|{name}", path.to_lowercase()), json!(value));
    }
}

impl Registry for MemoryRegistry {
    fn value(&self, path: &str, name: &str) -> Option<String> {
        self.values
            .get(&format!("{}|{name}", path.to_lowercase()))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }
    fn subkeys(&self, path: &str) -> Vec<String> {
        let prefix = format!("{}\\", path.to_lowercase().trim_end_matches('\\'));
        let mut names: Vec<String> = Vec::new();
        for key in &self.paths {
            if key.to_lowercase().starts_with(&prefix) {
                let name = key[prefix.len()..]
                    .split('\\')
                    .next()
                    .unwrap_or("")
                    .to_owned();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }
    fn file_version(&self, path: &str) -> String {
        self.files
            .iter()
            .find(|(p, _)| p.eq_ignore_ascii_case(path))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod json_reader_tests {
    use super::*;

    #[test]
    fn pending_and_jobs_read_python_only_values() {
        let dir =
            std::env::temp_dir().join(format!("gp-json-readers-helper-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(pending_path(&dir).parent().unwrap()).unwrap();
        std::fs::write(
            pending_path(&dir),
            r#"{"a": NaN, "b": 123456789012345678901234567890, "c": "\ud800"}"#,
        )
        .unwrap();
        assert!(read_pending(&dir).is_some());
        let jobs = dir.join("jobs.json");
        std::fs::write(&jobs, "{\"version\": 1, \"jobs\": [").unwrap();
        let err = read_jobs(&jobs).unwrap_err();
        assert!(err.contains("Expecting value: line 1 column"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod json_writer_tests {
    use super::*;
    use gremlin_core::pyjson::parse;

    /// The case texts Python wrote (`core/src/pyjson_writers_testdata/make_writers.py`).
    fn expected() -> (String, Map<String, Value>) {
        let raw = include_str!("../../core/src/pyjson_writers_testdata/expected.json");
        let Ok(Value::Object(mut doc)) = parse(raw) else {
            panic!("expected.json");
        };
        let Some(Value::String(source)) = doc.remove("source") else {
            panic!("source");
        };
        let Some(Value::Object(cases)) = doc.remove("cases") else {
            panic!("cases");
        };
        (source, cases)
    }

    #[test]
    fn driver_files_are_written_as_json_dump_indent_2() {
        let (source, cases) = expected();
        let dir = std::env::temp_dir().join(format!("gp-json-writers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pending.json");
        // NaN, Infinity, a big int, a lone surrogate, non-ASCII and DEL, as Python wrote them.
        let data = parse(&source).unwrap();
        atomic_write_json(&path, &data).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, cases["indent2"].as_str().unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    /// Python `drivers.compare` with `int` parts: a part past u64 still orders.
    #[test]
    fn compare_versions_orders_numbers_of_any_length() {
        let big = "1.99999999999999999999";
        let bigger = "1.100000000000000000000";
        assert_eq!(compare_versions(big, bigger), -1);
        assert_eq!(compare_versions(bigger, big), 1);
        assert_eq!(compare_versions(big, big), 0);
        assert_eq!(compare_versions("1.05.230", "1.5.230.0"), 0);
        assert_eq!(compare_versions("", "0"), 0);
        assert_eq!(compare_versions("1.5.230", "1.5.231"), -1);
    }

    /// Python's digit class takes every script's decimal digits and `int()` reads them.
    #[test]
    fn compare_versions_reads_unicode_digits() {
        assert_eq!(compare_versions("1.5.\u{662}\u{663}\u{660}", "1.5.230"), 0);
        assert_eq!(
            compare_versions("\u{ff11}.\u{ff15}.\u{ff12}\u{ff13}\u{ff11}", "1.5.230"),
            1
        );
        assert_eq!(version_tuple("\u{9e7}.\u{9eb}"), vec![1, 5]);
        // Superscripts and Roman numerals are not decimal digits.
        assert_eq!(version_tuple("1.\u{b2}.\u{2166}"), vec![1]);
    }

    /// The Tools > Drivers row reads the installer's `Version` value, never the .sys file
    /// (Python `drivers.installed_version`); the bundled comparison builds on it.
    #[test]
    fn hidhide_row_uses_the_registry_value_and_compares_to_the_bundle() {
        let mut reg = MemoryRegistry::default();
        reg.files.push((
            r"C:\Windows\System32\drivers\HidHide.sys".to_owned(),
            "1.4.181.0".to_owned(),
        ));
        assert_eq!(installed_version("hidhide", &reg, ""), "");
        reg.set(HIDHIDE_KEY, "Version", "1.5.230");
        let installed = installed_version("hidhide", &reg, "");
        assert_eq!(installed, "1.5.230");
        let info = driver("hidhide").unwrap();
        assert_eq!(status_of(info, &installed).state, "same");
        assert_eq!(status_of(info, "1.4.181.0").state, "older");
        assert_eq!(status_of(info, "").state, "missing");
    }
}
