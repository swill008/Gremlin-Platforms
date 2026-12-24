// SPDX-License-Identifier: GPL-3.0-only

//! Save Diagnostics: the computer-name scrub and the privacy check (01 S238, S240).
//!
//! * [`scrub_computer`] / [`scrub_computer_name`] replace the PC's name by [`COMPUTER`] in a
//!   zip's texts and by [`COMPUTER_IN_NAMES`] in its file names, as the user name is replaced
//!   (01 S132; setting 6 a).
//! * [`check`] reads the files a zip will hold (after the scrub) and counts, per [`Kind`], the
//!   lines that still hold the Windows user name, the computer name, an email address, a
//!   network address, text that looks like a serial number, or a full path outside the folders
//!   the program replaces and outside the folders in `allowed` (the program's install folder,
//!   the Windows folder, Program Files, `C:\Users\Public` and `C:\ProgramData`; setting 33 a). It
//!   only reports: nothing is changed (setting 18 a). The matched text is kept in [`Finding::text`] for the dialog's "first few
//!   lines"; [`PrivacyReport::to_json`] (the `support.bundle` answer) never holds it
//!   (setting 34 a).
//!
//! Notes:
//! * The check is a heuristic and may find false matches (a version number that looks like a
//!   network address, a serial that is not private); that is why it only warns.
//! * Network addresses: dotted IPv4 other than `127.*` and `0.0.0.0`, IPv6 other than `::`
//!   and `::1`, and six-pair MAC addresses. `\\server\share` names are not looked for.
//! * Serial-like text: the word "serial" with a value after it, and the instance part of a
//!   device instance path (`USB\VID_3344&PID_412F\FF0123456789`) when it holds no `&` (Windows
//!   makes an instance part with a `&` itself; one without is the device's own serial).
//! * Our own placeholders (`<user name>`, `<data folder>`, `<Documents>`, `(user)` ...) are
//!   read as one neutral character before a line is read, so a user called "user" or "data" is
//!   not found inside them, and a path that holds one (`C:\Users\<user name>\AppData\...`) is
//!   still one path. A run of backslashes (the JSON files' escape, once or twice over) is read
//!   as one.
//! * The allowed folders are compared as they are, as the scrub writes them (the user's
//!   name replaced) and in their 8.3 short form (`C:\PROGRA~1`), so the install folder is left
//!   out in a scrubbed text too (01 S240). A folder whose name only starts like an allowed one
//!   (`C:\Windows.old`, `C:\Program Files.bak`) is not allowed.
//! * An email address whose local part the scrub replaced (`(user)@host.net`) is found; one
//!   with the `@` written as `%40` is not (no writer of it was found).

use std::path::PathBuf;

use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use crate::diagnostics::{
    known_folder_marks, matches_at, replace_name, scrub, DATA_FOLDER, LIBRARY_FOLDER, USER,
    USER_FOLDER, USER_IN_NAMES,
};

/// What the computer name becomes in the zip's texts.
pub const COMPUTER: &str = "<computer name>";
/// In a file name: Windows can't make a file with < or > in its name, so the zip's own file
/// names use this instead (as [`USER_IN_NAMES`]).
pub const COMPUTER_IN_NAMES: &str = "(computer)";
/// The most places `support.bundle` lists (the counts are always whole).
pub const PLACES_CAP: usize = 200;
/// How much of a line a [`Finding`] keeps.
const LINE_CHARS: usize = 200;

/// The PC's names as a list for the scrub: `COMPUTERNAME` (15 characters at most) and the
/// whole DNS host name (what mDNS and the log's "Too long" line write), two characters or
/// more, longest first.
pub fn computer_names() -> Vec<String> {
    computer_names_with(
        &std::env::var("COMPUTERNAME").unwrap_or_default(),
        crate::osc_discovery::mdns::host_name().as_deref(),
    )
}

/// [`computer_names`] for a given name (tests give their own).
pub fn computer_names_of(name: &str) -> Vec<String> {
    computer_names_with(name, None)
}

/// The short name and the DNS host name as one list: each of two characters or more, longest
/// first (so the whole DNS name is replaced before its 15-character start), no duplicates.
pub fn computer_names_with(name: &str, dns: Option<&str>) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for one in [Some(name), dns].into_iter().flatten() {
        let one = one.trim();
        if one.chars().count() >= 2 && !list.iter().any(|n| n.eq_ignore_ascii_case(one)) {
            list.push(one.to_owned());
        }
    }
    list.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    list
}

fn word_edge(c: Option<char>) -> bool {
    c.is_none_or(|c| !pytext::is_alnum(c))
}

/// `text` with the computer name replaced by [`COMPUTER`] wherever it stands as a whole word
/// (not next to a letter or digit), in any case.
pub fn scrub_computer(text: &str, computer: &[String]) -> String {
    swap(text, computer, COMPUTER)
}

/// A file name with the computer name replaced by [`COMPUTER_IN_NAMES`].
pub fn scrub_computer_name(file_name: &str, computer: &[String]) -> String {
    swap(file_name, computer, COMPUTER_IN_NAMES)
}

fn swap(text: &str, computer: &[String], repl: &str) -> String {
    let mut text = text.to_owned();
    for name in computer.iter().filter(|n| !n.is_empty()) {
        text = replace_name(&text, name, repl, &|before, after| {
            word_edge(before) && word_edge(after)
        });
    }
    text
}

/// The folders whose paths are not findings: the program's install folder, the Windows folder,
/// Program Files, and the two shared folders `C:\Users\Public` and `C:\ProgramData`, which hold
/// nothing of the user's (01 S240).
pub fn allowed_folders() -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    {
        list.push(dir);
    }
    for var in [
        "SystemRoot",
        "windir",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "PUBLIC",
        "ProgramData",
    ] {
        if let Some(value) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            list.push(PathBuf::from(value));
        }
    }
    list
}

// ---------------------------------------------------------------- the report

/// What a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    UserName,
    ComputerName,
    Email,
    NetworkAddress,
    Serial,
    FullPath,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::UserName,
        Kind::ComputerName,
        Kind::Email,
        Kind::NetworkAddress,
        Kind::Serial,
        Kind::FullPath,
    ];

    /// The key `support.bundle` uses.
    pub fn key(self) -> &'static str {
        match self {
            Kind::UserName => "user_name",
            Kind::ComputerName => "computer_name",
            Kind::Email => "email",
            Kind::NetworkAddress => "network_address",
            Kind::Serial => "serial",
            Kind::FullPath => "full_path",
        }
    }

    /// The words the dialog shows (picture save-diagnostics-future).
    pub fn label(self) -> &'static str {
        match self {
            Kind::UserName => "User name",
            Kind::ComputerName => "Computer name",
            Kind::Email => "Email address",
            Kind::NetworkAddress => "Network address",
            Kind::Serial => "Serial number",
            Kind::FullPath => "Full path",
        }
    }
}

/// One place in the zip's files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: Kind,
    /// The entry's name in the zip.
    pub file: String,
    /// Counted from 1.
    pub line: usize,
    /// The line (cut at 200 characters) for the dialog. Never given to API clients.
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrivacyReport {
    /// In file order, then line order.
    pub findings: Vec<Finding>,
}

impl PrivacyReport {
    pub fn count(&self, kind: Kind) -> usize {
        self.findings.iter().filter(|f| f.kind == kind).count()
    }

    /// The count of every kind, in [`Kind::ALL`]'s order.
    pub fn counts(&self) -> Vec<(Kind, usize)> {
        Kind::ALL.iter().map(|k| (*k, self.count(*k))).collect()
    }

    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    /// The first `n` findings (the dialog's "first few lines").
    pub fn first(&self, n: usize) -> &[Finding] {
        &self.findings[..n.min(self.findings.len())]
    }

    /// The entries that hold a finding, once each, in order (the parts the person may clear).
    pub fn files(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in &self.findings {
            if !out.contains(&f.file) {
                out.push(f.file.clone());
            }
        }
        out
    }

    /// `support.bundle`'s `privacy`: the counts and the places (at most [`PLACES_CAP`]), never
    /// the matched text.
    pub fn to_json(&self) -> Value {
        let mut counts = Map::new();
        for (kind, n) in self.counts() {
            counts.insert(kind.key().to_owned(), json!(n));
        }
        let places: Vec<Value> = self
            .findings
            .iter()
            .take(PLACES_CAP)
            .map(|f| json!({"kind": f.kind.key(), "file": f.file, "line": f.line}))
            .collect();
        json!({"counts": Value::Object(counts), "places": places})
    }
}

// ---------------------------------------------------------------- the check

/// Reads every `(entry name, text)` and reports what is still private in it. `names` are the
/// user names ([`crate::diagnostics::user_names`]), `computer` the computer names, `allowed`
/// the folders whose full paths are not findings.
pub fn check(
    entries: &[(String, String)],
    names: &[String],
    computer: &[String],
    allowed: &[PathBuf],
) -> PrivacyReport {
    let allowed = allowed_keys(allowed, names, computer);
    let mut findings = Vec::new();
    for (file, text) in entries {
        for (index, raw) in text.lines().enumerate() {
            let line: Vec<char> = neutral(raw).chars().collect();
            let mut kinds: Vec<Kind> = Vec::new();
            word_hits(&line, names, &mut kinds, Kind::UserName);
            word_hits(&line, computer, &mut kinds, Kind::ComputerName);
            email_hits(&line, &mut kinds);
            network_hits(&line, &mut kinds);
            serial_hits(&line, &mut kinds);
            instance_serial_hits(&line, &mut kinds);
            path_hits(&line, &allowed, &mut kinds);
            for kind in kinds {
                findings.push(Finding {
                    kind,
                    file: file.clone(),
                    line: index + 1,
                    text: raw.chars().take(LINE_CHARS).collect(),
                });
            }
        }
    }
    PrivacyReport { findings }
}

/// What stands for one of our placeholders while a line is read: a character that is no letter,
/// digit, control character or path end, so a placeholder inside a path does not end the path.
const PLACEHOLDER: char = '\u{E000}';

/// The line with each of our placeholders made [`PLACEHOLDER`] and every run of backslashes (the
/// JSON files' escape) made one.
fn neutral(line: &str) -> String {
    let mut text = line.to_owned();
    let fixed = [
        USER,
        COMPUTER,
        USER_FOLDER,
        DATA_FOLDER,
        LIBRARY_FOLDER,
        USER_IN_NAMES,
        COMPUTER_IN_NAMES,
    ];
    for mark in fixed.into_iter().chain(known_folder_marks()) {
        text = text.replace(mark, &PLACEHOLDER.to_string());
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c != '\\' || !out.ends_with('\\') {
            out.push(c);
        }
    }
    out
}

/// The allowed folders as compared: as written, and as the scrub writes them (the user's name
/// and the computer's name replaced), each read as [`neutral`] reads a line.
fn allowed_keys(allowed: &[PathBuf], names: &[String], computer: &[String]) -> Vec<String> {
    allowed_keys_with(allowed, names, computer, &crate::diagnostics::short_path)
}

/// [`allowed_keys`] with the 8.3 reader given (`C:\Program Files` is also `C:\PROGRA~1`): the
/// short form of a folder is the same folder (tests give their own).
fn allowed_keys_with(
    allowed: &[PathBuf],
    names: &[String],
    computer: &[String],
    short: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for folder in allowed {
        let raw = folder.to_string_lossy();
        let scrubbed = scrub_computer(&scrub(&raw, names), computer);
        let mut forms = vec![raw.to_string(), scrubbed];
        forms.extend(short(&raw));
        for form in forms {
            let key = path_key(&neutral(&form));
            if !key.is_empty() && !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

/// A path as compared: backslashes, lower case.
fn path_key(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn word_hits(line: &[char], names: &[String], out: &mut Vec<Kind>, kind: Kind) {
    let mut taken: Vec<(usize, usize)> = Vec::new();
    for name in names.iter().filter(|n| n.chars().count() >= 2) {
        let name: Vec<char> = name.chars().collect();
        let mut at = 0;
        while at + name.len() <= line.len() {
            let before = at.checked_sub(1).map(|p| line[p]);
            let after = line.get(at + name.len()).copied();
            let end = at + name.len();
            if matches_at(line, at, &name)
                && word_edge(before)
                && word_edge(after)
                && !taken.iter().any(|(s, e)| at < *e && *s < end)
            {
                taken.push((at, end));
                out.push(kind);
                at = end;
            } else {
                at += 1;
            }
        }
    }
}

fn email_hits(line: &[char], out: &mut Vec<Kind>) {
    // A local part the scrub replaced (`(user)`) is one placeholder character. A `%40` written
    // for the `@` is not read: no writer of one was found.
    let local = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c) || c == PLACEHOLDER;
    let host = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    let mut i = 0;
    while i < line.len() {
        if line[i] != '@' {
            i += 1;
            continue;
        }
        let has_local = i > 0 && local(line[i - 1]);
        let mut end = i + 1;
        while end < line.len() && host(line[end]) {
            end += 1;
        }
        let domain: String = line[i + 1..end].iter().collect();
        let domain = domain.trim_end_matches('.');
        let last = domain.rsplit('.').next().unwrap_or("");
        if has_local
            && !domain.starts_with('.')
            && domain.contains('.')
            && last.len() >= 2
            && last.chars().all(|c| c.is_ascii_alphabetic())
        {
            out.push(Kind::Email);
        }
        i = end.max(i + 1);
    }
}

/// True when a word that ends in "version" stands earlier on the line, in any case, with no other
/// dotted number between it and `start`: the first dotted number after the word is a version (as in
/// "Version of our file: 1.0.0.0"), a later one is read as an address (01 S240).
fn version_earlier(line: &[char], start: usize) -> bool {
    let original: String = line[..start].iter().collect();
    let before = original.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = before[from..].find("version") {
        let at = from + at;
        let edge_after = before[at + 7..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        // Only a word that names a version counts: "version", "file_version", "DriverVersion" and the
        // known lower-case forms; "inversion", "diversion", "Subversion" and "conversion" do not.
        let lead: String = before[..at]
            .chars()
            .rev()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let names_version = lead.is_empty()
            || original[at..].starts_with('V')
            || matches!(lead.as_str(), "file" | "product" | "driver");
        if edge_after && names_version {
            let word_end = original[..at + 7].chars().count();
            if !has_dotted_number(&line[word_end..start]) {
                return true;
            }
        }
        from = at + 7;
    }
    false
}

/// True when `text` holds a dotted number: a `.` with a digit on each side (`1.2`, `10.0.0.1`).
fn has_dotted_number(text: &[char]) -> bool {
    text.windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == '.' && w[2].is_ascii_digit())
}

/// True when the word just before `start` (past spaces, `:` or `=`) is a version word such as
/// "Version", "v", "ver", "build" or "release": the dotted number is then a version, not an address.
fn after_version_word(line: &[char], start: usize) -> bool {
    let mut j = start;
    while j > 0 && matches!(line[j - 1], ' ' | '\t' | ':' | '=' | '.' | '"' | '\'') {
        j -= 1;
    }
    let end = j;
    while j > 0 && line[j - 1].is_ascii_alphabetic() {
        j -= 1;
    }
    let word: String = line[j..end].iter().collect::<String>().to_ascii_lowercase();
    matches!(word.as_str(), "version" | "ver" | "v" | "build" | "release")
}

fn network_hits(line: &[char], out: &mut Vec<Kind>) {
    // Dotted IPv4: a run of digits and dots, not next to a letter or digit.
    let mut i = 0;
    while i < line.len() {
        if !line[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < line.len() && (line[i].is_ascii_digit() || line[i] == '.') {
            i += 1;
        }
        let mut end = i;
        while end > start && line[end - 1] == '.' {
            end -= 1;
        }
        let run: String = line[start..end].iter().collect();
        let before = start.checked_sub(1).map(|p| line[p]);
        let after = line.get(end).copied();
        let parts: Vec<&str> = run.split('.').collect();
        let quad = parts.len() == 4
            && parts
                .iter()
                .all(|p| (1..=3).contains(&p.len()) && p.parse::<u16>().is_ok_and(|n| n <= 255));
        let quiet = run != "0.0.0.0" && parts[0] != "127";
        if quad
            && quiet
            && word_edge(before)
            && before != Some('.')
            && !after_version_word(line, start)
            && !version_earlier(line, start)
            && after.is_none_or(|c| !c.is_ascii_alphanumeric())
        {
            out.push(Kind::NetworkAddress);
        }
    }
    let taken = ipv6_hits(line, out);
    // A MAC address: six hex pairs with one separator, `:` or `-`. One inside an IPv6 address
    // already counted (an eight-group `ab:cd:ef:01:23:45:67:89`) is not a second finding.
    let mut at = 0;
    while at + 17 <= line.len() {
        let w = &line[at..at + 17];
        let sep = w[2];
        let mac = (sep == ':' || sep == '-')
            && (0..6).all(|k| {
                w[k * 3].is_ascii_hexdigit()
                    && w[k * 3 + 1].is_ascii_hexdigit()
                    && (k == 5 || w[k * 3 + 2] == sep)
            });
        if mac
            && !taken.iter().any(|(s, e)| at < *e && *s < at + 17)
            && word_edge(at.checked_sub(1).map(|p| line[p]))
            && word_edge(line.get(at + 17).copied())
        {
            out.push(Kind::NetworkAddress);
            at += 17;
        } else {
            at += 1;
        }
    }
}

/// An IPv6 address: a run of hex digits and `:` (inside `[ ]` or not, before a `%zone` or not)
/// with two colons or more that parses as one, other than `::` and `::1`. A run with a dot is an
/// IPv4-mapped address, which the dotted scan has read already. Times (`12:30:45`), MAC
/// addresses and hex ids do not parse as IPv6. Returns the spans (start, end) it counted.
fn ipv6_hits(line: &[char], out: &mut Vec<Kind>) -> Vec<(usize, usize)> {
    let mut taken: Vec<(usize, usize)> = Vec::new();
    let in_run = |c: char| c.is_ascii_hexdigit() || c == ':' || c == '.';
    let mut i = 0;
    while i < line.len() {
        if !in_run(line[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < line.len() && in_run(line[i]) {
            i += 1;
        }
        // A sentence's full stop right after the address ("fd12::5.") is not part of it.
        let mut end = i;
        while end > start && line[end - 1] == '.' {
            end -= 1;
        }
        let run: String = line[start..end].iter().collect();
        if run.matches(':').count() < 2 || run.contains('.') || !ipv6_shaped(&run) {
            continue;
        }
        let before = start.checked_sub(1).map(|p| line[p]);
        let after = line.get(end).copied();
        if !word_edge(before) || !word_edge(after) {
            continue;
        }
        // A sentence's colon right after the address ("fd12::5: blocked") is not part of it.
        let parsed = run
            .parse::<std::net::Ipv6Addr>()
            .ok()
            .or_else(|| run.strip_suffix(':').and_then(|r| r.parse().ok()));
        if parsed.is_some_and(|a| !a.is_unspecified() && !a.is_loopback()) {
            out.push(Kind::NetworkAddress);
            taken.push((start, end));
        }
    }
    taken
}

/// Whether a run of hex digits and colons has the shape of an address rather than of hex words
/// around `::` (`ab::cd`, `dead::beef`): a group with a decimal digit in it, all eight groups
/// written out, or a `::` run of three or more groups.
fn ipv6_shaped(run: &str) -> bool {
    run.chars().any(|c| c.is_ascii_digit())
        || (!run.contains("::") && run.trim_matches(':').split(':').count() == 8)
        || (run.contains("::") && run.split(':').filter(|g| !g.is_empty()).count() >= 3)
}

/// "serial", an optional "number", a separator, then six or more letters, digits or dashes with
/// a digit among them.
fn serial_hits(line: &[char], out: &mut Vec<Kind>) {
    let lower: Vec<char> = line.iter().map(char::to_ascii_lowercase).collect();
    let starts = |at: usize, word: &str| {
        word.chars()
            .enumerate()
            .all(|(k, c)| lower.get(at + k) == Some(&c))
    };
    let mut i = 0;
    while i + 6 <= lower.len() {
        if !starts(i, "serial") {
            i += 1;
            continue;
        }
        let mut j = i + 6;
        let mut seps = " \t:=\"'#";
        let mut k = j;
        while k < lower.len() && (lower[k] == ' ' || lower[k] == '_') {
            k += 1;
        }
        if starts(k, "number") {
            j = k + 6;
        } else if starts(k, "no") && lower.get(k + 2).is_none_or(|c| !c.is_ascii_alphanumeric()) {
            j = k + 2;
            // "serial no. 123456": the full stop after "no" is part of the separator.
            seps = " \t:=.\"'#";
        }
        let sep_start = j;
        while j < line.len() && seps.contains(line[j]) {
            j += 1;
        }
        let tok_start = j;
        while j < line.len() && (line[j].is_ascii_alphanumeric() || line[j] == '-') {
            j += 1;
        }
        let token = &line[tok_start..j];
        if tok_start > sep_start && token.len() >= 6 && token.iter().any(char::is_ascii_digit) {
            out.push(Kind::Serial);
        }
        i = j.max(i + 6);
    }
}

/// A device instance path (`BUS\\HARDWARE_ID\\instance`, as event_extract reads it) whose instance
/// part holds no `&`: Windows builds an instance part with `&` itself, so one without is the
/// device's own serial number (Reset Devices writes these into system.log).
fn instance_serial_hits(line: &[char], out: &mut Vec<Kind>) {
    let ends = |c: char| c.is_whitespace() || "\"',;()[]<>=:".contains(c);
    for token in line.split(|c| ends(*c)) {
        let token: String = token.iter().collect();
        let mut parts = token.splitn(3, '\\');
        let (Some(bus), Some(hardware), Some(instance)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let instance = instance.split('\\').next().unwrap_or("");
        if device_bus(bus)
            && device_hardware_id(hardware)
            && instance.len() >= 4
            && !instance.contains('&')
        {
            out.push(Kind::Serial);
        }
    }
}

/// A bus that gives devices instance ids (`USB\VID_..\serial`, in any case); `ROOT`, `SWD` and
/// registry or settings paths such as `HKLM\SYSTEM\...` are not devices with a serial number.
fn device_bus(bus: &str) -> bool {
    matches!(
        bus.to_ascii_uppercase().as_str(),
        "USB"
            | "HID"
            | "BTHENUM"
            | "BTHLE"
            | "BTH"
            | "USBSTOR"
            | "HDAUDIO"
            | "SCSI"
            | "PCI"
            | "ACPI"
    )
}

/// A hardware id of a device: `VID_xxxx`, `PID_xxxx`, `VEN_xxxx`, `DEV_xxxx`, or one that carries
/// `VID&` / `PID&` (Bluetooth and HID ids), or a class GUID.
fn device_hardware_id(hardware: &str) -> bool {
    let upper = hardware.to_ascii_uppercase();
    ["VID_", "PID_", "VEN_", "DEV_", "VID&", "PID&", "{"]
        .iter()
        .any(|mark| upper.contains(mark))
}

fn is_slash(c: char) -> bool {
    c == '\\' || c == '/'
}

/// `X:\` or `X:/` at `at`, with nothing alphanumeric before it.
fn drive_at(line: &[char], at: usize) -> bool {
    at + 2 < line.len()
        && line[at].is_ascii_alphabetic()
        && line[at + 1] == ':'
        && is_slash(line[at + 2])
        && word_edge(at.checked_sub(1).map(|p| line[p]))
}

/// True when `rest` (what follows an allowed folder's name in a path) ends that folder: nothing,
/// a separator, white space, or a mark that cannot go on a folder name (`C:\Windows in 3 ms`,
/// `(C:\Windows)`, `C:\Program Files: 2 files`, `C:\Windows.`). A name character
/// (`C:\WindowsX`) or a dot followed by one (`C:\Windows.old`, `C:\Program Files.bak`) goes on
/// the name: that is another folder.
fn ends_the_folder(rest: &str) -> bool {
    let name_char = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '~' | '$');
    let mut chars = rest.chars();
    match chars.next() {
        None => true,
        Some('.') => !chars.next().is_some_and(name_char),
        Some(c) => !name_char(c),
    }
}

fn path_hits(line: &[char], allowed: &[String], out: &mut Vec<Kind>) {
    let mut i = 0;
    while i < line.len() {
        if !drive_at(line, i) {
            i += 1;
            continue;
        }
        let mut end = i + 3;
        while end < line.len()
            && !"\"'<>|*?".contains(line[end])
            && !line[end].is_control()
            && !drive_at(line, end)
        {
            end += 1;
        }
        let path: String = line[i..end].iter().collect();
        let key = path_key(&path);
        let fine = allowed
            .iter()
            .any(|a| key.strip_prefix(a.as_str()).is_some_and(ends_the_folder));
        if !fine {
            out.push(Kind::FullPath);
        }
        i = end.max(i + 3);
    }
}

#[cfg(test)]
mod tests;
