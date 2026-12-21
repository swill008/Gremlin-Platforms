// SPDX-License-Identifier: GPL-3.0-only

//! The release notes shipped with the program, for the "Updated" banner (01 S183) and the
//! What's New window, the full list of versions (01 S203-S203f): which versions to list, their
//! dates, tags and notes as HTML, and which sections are open. The notes folder
//! (`release-notes/<version>.md`) is given by the caller. No Qt.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value as Json};

use crate::notes;
use crate::update::FoundRelease;

/// A dotted version as numbers (Python `updater._version_tuple`); `None` when a part is
/// not an integer.
pub fn version_key(version: &str) -> Option<Vec<i64>> {
    version.split('.').map(int_part).collect()
}

/// Python `int(part)` for ASCII digits: surrounding spaces, a sign, `_` between digits.
fn int_part(part: &str) -> Option<i64> {
    let part = part.trim();
    let (negative, digits) = match part.strip_prefix(['+', '-']) {
        Some(rest) => (part.starts_with('-'), rest),
        None => (false, part),
    };
    let ok = !digits.is_empty()
        && !digits.starts_with('_')
        && !digits.ends_with('_')
        && !digits.contains("__")
        && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
    if !ok {
        return None;
    }
    let value: i64 = digits.replace('_', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

/// Every version with a notes file, newest first; `[]` when the folder cannot be read.
pub fn available_versions(notes_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(notes_dir) else {
        return Vec::new();
    };
    let mut found: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let dot = name.rfind('.')?;
            let (stem, ext) = (&name[..dot], &name[dot + 1..]);
            (ext.eq_ignore_ascii_case("md") && version_key(stem).is_some()).then(|| stem.to_owned())
        })
        .collect();
    sort_newest_first(&mut found);
    found
}

fn sort_newest_first(versions: &mut [String]) {
    versions.sort_by_key(|v| std::cmp::Reverse(version_key(v)));
}

/// Versions newer than `last` up to and including `current`, newest first. Versions
/// without a notes file are still listed (they show the "unavailable" text), so a skipped
/// version is never silently dropped: the notes files in that range, plus `current`.
pub fn versions_between(notes_dir: &Path, last: &str, current: &str) -> Vec<String> {
    let (Some(cur), Some(old)) = (version_key(current), version_key(last)) else {
        return Vec::new();
    };
    if cur <= old {
        return Vec::new();
    }
    let mut versions: Vec<String> = available_versions(notes_dir)
        .into_iter()
        .filter(|v| version_key(v).is_some_and(|k| old < k && k <= cur))
        .collect();
    if !versions.iter().any(|v| v == current) {
        versions.push(current.to_owned());
    }
    sort_newest_first(&mut versions);
    versions
}

/// The versions the "Updated" banner covers; `[]` for no banner: a first start (nothing
/// recorded) or the same or a newer version than last time.
pub fn banner_versions(notes_dir: &Path, last: &str, current: &str) -> Vec<String> {
    if last.is_empty() {
        return Vec::new();
    }
    versions_between(notes_dir, last, current)
}

static BANNER: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// Records which versions the "Updated" banner covered at start-up, for the control API's
/// `whatsnew.list` (the model is a Qt object; this copy can be read from any thread). Only the
/// first call counts: the banner is decided once, at start, and nowhere else.
pub fn publish_banner(versions: &[String]) {
    let _ = BANNER.set(versions.to_vec());
}

/// The versions the banner covered at start-up; `None` before the banner was decided.
pub fn banner_snapshot() -> Option<Vec<String>> {
    BANNER.get().cloned()
}

/// The notes file of one version with Python's newline handling; "" when missing or
/// unreadable.
pub fn read_notes(notes_dir: &Path, version: &str) -> String {
    let path = notes_dir.join(format!("{version}.md"));
    let failure = match std::fs::read(&path) {
        Ok(bytes) => match gremlin_core::pyjson::utf8_error_text(&bytes) {
            None => {
                let text = String::from_utf8_lossy(&bytes);
                return text.replace("\r\n", "\n").replace('\r', "\n");
            }
            // `read_text(encoding="utf-8")`: a `UnicodeDecodeError`, a `ValueError`.
            Some(why) => why,
        },
        // `open()`: a C-runtime call, `[Errno 2] No such file or directory: 'p'`.
        Err(e) => gremlin_core::os_errors::os_error_text(
            &e,
            &path.to_string_lossy(),
            gremlin_core::os_errors::OsStyle::Errno,
        ),
    };
    log::warn!(target: "system", "What's New: no notes for {version} ({failure})");
    String::new()
}

/// The banner's state at start-up (01 S183, S121, S204): made before the running version is
/// recorded, from the version that ran last ("" on a first start, or when **Show What's New
/// after an update** is off, so there is no banner).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhatsNew {
    pub current: String,
    /// The versions the banner covers, newest first; empty: no banner.
    pub versions: Vec<String>,
}

impl WhatsNew {
    pub fn new(notes_dir: &Path, current: &str, last_run: &str) -> Self {
        Self {
            current: current.to_owned(),
            versions: banner_versions(notes_dir, last_run, current),
        }
    }

    pub fn banner_shown(&self) -> bool {
        !self.versions.is_empty()
    }

    pub fn banner_title(&self) -> String {
        format!("Updated to {}", self.current)
    }

    pub fn banner_message(&self) -> &'static str {
        "See what changed in this version."
    }
}

/// How many versions the window lists at first, and how many more each **Show more** adds
/// (01 S203b).
pub const SHOW_STEP: usize = 10;

/// One fold-out section of the What's New window (01 S203).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub version: String,
    /// "YYYY-MM-DD"; the window writes it in the PC's own date format.
    pub date: Option<String>,
    /// The "Latest version" tag: the newest version in the list (S203a, S203c).
    pub latest: bool,
    /// The "Installed" tag: the running version (S203a).
    pub installed: bool,
    /// The **Get Update…** button: the newest version the update check found (S203c).
    pub get_update: bool,
    pub open: bool,
    /// The notes as HTML; never empty ("Release notes unavailable.").
    pub html: String,
}

impl Section {
    pub fn to_json(&self) -> Json {
        json!({
            "version": self.version,
            "date": self.date.clone().unwrap_or_default(),
            "latest": self.latest,
            "installed": self.installed,
            "getUpdate": self.get_update,
            "open": self.open,
            "html": self.html,
        })
    }
}

/// One listed version before it is shown: a shipped notes file, or a release the update
/// check found (which wins when both exist).
struct Entry {
    version: String,
    found: Option<usize>,
}

/// The What's New window's list (01 S203-S203e): every shipped notes file plus the newer
/// releases the update check found, newest first, ten at a time, with what is open kept for
/// as long as the program runs (the model lives as long as the program).
pub struct Changelog {
    current: String,
    notes_dir: PathBuf,
    shipped: Vec<String>,
    found: Vec<FoundRelease>,
    /// The sections opened or closed by hand; the rest follow [`Changelog::starts_open`].
    open: HashMap<String, bool>,
    shown: usize,
    /// A shipped file's date and HTML, read the first time it is shown.
    files: HashMap<String, (Option<String>, String)>,
}

impl Changelog {
    pub fn new(notes_dir: &Path, current: &str) -> Self {
        Self {
            current: current.to_owned(),
            notes_dir: notes_dir.to_path_buf(),
            shipped: available_versions(notes_dir),
            found: Vec::new(),
            open: HashMap::new(),
            shown: SHOW_STEP,
            files: HashMap::new(),
        }
    }

    /// The releases the update check found (S203c); only those newer than the running
    /// version are kept, newest first.
    pub fn set_found(&mut self, found: Vec<FoundRelease>) {
        let current = version_key(&self.current);
        let mut found: Vec<FoundRelease> = found
            .into_iter()
            .filter(|r| version_key(&r.version).is_some_and(|k| Some(&k) > current.as_ref()))
            .collect();
        found.sort_by_key(|r| std::cmp::Reverse(version_key(&r.version)));
        self.found = found;
    }

    fn entries(&self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self
            .found
            .iter()
            .enumerate()
            .map(|(at, r)| Entry {
                version: r.version.clone(),
                found: Some(at),
            })
            .collect();
        for version in &self.shipped {
            if !entries.iter().any(|e| &e.version == version) {
                entries.push(Entry {
                    version: version.clone(),
                    found: None,
                });
            }
        }
        entries.sort_by_key(|e| std::cmp::Reverse(version_key(&e.version)));
        entries
    }

    /// The newest version starts open, and so does each version the update check found
    /// (S203a, S203c); every other one starts folded.
    fn starts_open(index: usize, entry: &Entry) -> bool {
        index == 0 || entry.found.is_some()
    }

    /// The listed sections: the first ten, plus ten for each **Show more** (S203b).
    pub fn sections(&mut self) -> Vec<Section> {
        let entries = self.entries();
        let newest_found = self.found.first().map(|r| r.version.clone());
        let mut sections = Vec::new();
        for (index, entry) in entries.iter().enumerate().take(self.shown) {
            let (date, html) = match entry.found {
                Some(at) => {
                    let release = &self.found[at];
                    (
                        release.date.clone(),
                        notes::version_html(&release.notes, &release.version),
                    )
                }
                None => self.file(&entry.version),
            };
            let open = self
                .open
                .get(&entry.version)
                .copied()
                .unwrap_or_else(|| Self::starts_open(index, entry));
            sections.push(Section {
                version: entry.version.clone(),
                date,
                latest: index == 0,
                installed: entry.version == self.current,
                get_update: newest_found.as_ref() == Some(&entry.version),
                open,
                html: if html.is_empty() {
                    format!("<p class=\"none\">{}</p>", notes::UNAVAILABLE)
                } else {
                    html
                },
            });
        }
        sections
    }

    fn file(&mut self, version: &str) -> (Option<String>, String) {
        if let Some(read) = self.files.get(version) {
            return read.clone();
        }
        let body = read_notes(&self.notes_dir, version);
        let read = (
            notes::released_date(&body, version),
            notes::version_html(&body, version),
        );
        self.files.insert(version.to_owned(), read.clone());
        read
    }

    /// Whether **Show more** is there: older versions are not listed yet.
    pub fn has_more(&self) -> bool {
        self.entries().len() > self.shown
    }

    /// **Show more**: the next ten older versions.
    pub fn show_more(&mut self) {
        self.shown += SHOW_STEP;
    }

    /// A click on a section's header opens or closes it.
    pub fn toggle(&mut self, version: &str) {
        let entries = self.entries();
        let Some((index, entry)) = entries
            .iter()
            .enumerate()
            .find(|(_, e)| e.version == version)
        else {
            return;
        };
        let open = self
            .open
            .get(version)
            .copied()
            .unwrap_or_else(|| Self::starts_open(index, entry));
        self.open.insert(version.to_owned(), !open);
    }

    /// The banner's **What's New** (S183): these versions unfolded, every other one folded,
    /// and listed far enough to show them all.
    pub fn unfold_only(&mut self, versions: &[String]) {
        let entries = self.entries();
        let mut last = None;
        for (index, entry) in entries.iter().enumerate() {
            let open = versions.contains(&entry.version);
            if open {
                last = Some(index);
            }
            self.open.insert(entry.version.clone(), open);
        }
        if let Some(last) = last {
            let needed = (last / SHOW_STEP + 1) * SHOW_STEP;
            self.shown = self.shown.max(needed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A notes folder with 1.0.9 to 1.0.12 and a README, removed on drop.
    struct Notes(PathBuf);

    impl Notes {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("gremlin_ui_whats_new_{tag}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            for v in ["1.0.9", "1.0.10", "1.0.11", "1.0.12"] {
                std::fs::write(
                    dir.join(format!("{v}.md")),
                    format!("## What's new in {v}\r\n\r\n### New\r\n- thing {v}\r\n"),
                )
                .unwrap();
            }
            std::fs::write(dir.join("README.md"), "readme").unwrap();
            Self(dir)
        }
    }

    impl Drop for Notes {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn version_keys_follow_python_int() {
        assert_eq!(version_key("1.0.12"), Some(vec![1, 0, 12]));
        assert_eq!(version_key(" 1. +2.-3"), Some(vec![1, 2, -3]));
        assert_eq!(version_key("1_0.2"), Some(vec![10, 2]));
        assert_eq!(version_key("README"), None);
        assert_eq!(version_key(""), None);
        assert_eq!(version_key("1..2"), None);
        assert!(version_key("1.0.10") > version_key("1.0.9"));
        assert!(version_key("1.0.1") < version_key("1.0.1.0"));
    }

    #[test]
    fn range_is_numeric_newest_first() {
        let n = Notes::new("range");
        assert_eq!(
            versions_between(&n.0, "1.0.9", "1.0.12"),
            strings(&["1.0.12", "1.0.11", "1.0.10"])
        );
        assert_eq!(
            available_versions(&n.0),
            strings(&["1.0.12", "1.0.11", "1.0.10", "1.0.9"])
        );
    }

    #[test]
    fn range_none_when_same_or_newer() {
        let n = Notes::new("same");
        assert!(versions_between(&n.0, "1.0.12", "1.0.12").is_empty());
        assert!(versions_between(&n.0, "1.0.13", "1.0.12").is_empty());
        assert!(versions_between(&n.0, "x", "1.0.12").is_empty());
    }

    #[test]
    fn running_version_listed_without_a_file() {
        let n = Notes::new("nofile");
        assert_eq!(
            versions_between(&n.0, "1.0.11", "1.0.14"),
            strings(&["1.0.14", "1.0.12"])
        );
    }

    #[test]
    fn first_install_has_no_banner() {
        let n = Notes::new("first");
        assert!(banner_versions(&n.0, "", "1.0.12").is_empty());
        assert_eq!(
            banner_versions(&n.0, "1.0.11", "1.0.12"),
            strings(&["1.0.12"])
        );
        assert!(!WhatsNew::new(&n.0, "1.0.12", "").banner_shown());
        assert!(!WhatsNew::new(&n.0, "1.0.12", "1.0.12").banner_shown());
    }

    #[test]
    fn banner_state() {
        let n = Notes::new("state");
        let w = WhatsNew::new(&n.0, "1.0.12", "1.0.10");
        assert!(w.banner_shown());
        assert_eq!(w.banner_title(), "Updated to 1.0.12");
        assert_eq!(w.banner_message(), "See what changed in this version.");
        assert_eq!(w.versions, strings(&["1.0.12", "1.0.11"]));
    }

    /// A notes folder with `count` versions 1.0.1, 1.0.2, ... each dated 2026-11-<n>, the
    /// newest with its own wording.
    fn many(tag: &str, count: usize) -> Notes {
        let n = Notes::new(tag);
        for f in ["1.0.9", "1.0.10", "1.0.11", "1.0.12", "README"] {
            std::fs::remove_file(n.0.join(format!("{f}.md"))).unwrap();
        }
        for i in 1..=count {
            std::fs::write(
                n.0.join(format!("1.0.{i}.md")),
                format!(
                    "## What's new in 1.0.{i}\nReleased 2026-11-{i:02}\n\n### New\n- thing {i}\n"
                ),
            )
            .unwrap();
        }
        n
    }

    fn found(version: &str, date: Option<&str>) -> FoundRelease {
        FoundRelease {
            version: version.to_owned(),
            date: date.map(str::to_owned),
            notes: format!(
                "## What's new in {version}\n\n### ✨ New Features\n- new in {version}\n\n## How to install\n- run it\n"
            ),
        }
    }

    fn versions(sections: &[Section]) -> Vec<String> {
        sections.iter().map(|s| s.version.clone()).collect()
    }

    /// 01 S203, S203a, S203f: every shipped version newest first, dated from its file, the
    /// newest open and tagged "Latest version" and "Installed", its notes without the
    /// heading or the date line.
    #[test]
    fn the_window_lists_every_shipped_version_newest_first() {
        let n = many("list", 3);
        let mut c = Changelog::new(&n.0, "1.0.3");
        let s = c.sections();
        assert_eq!(versions(&s), strings(&["1.0.3", "1.0.2", "1.0.1"]));
        assert_eq!(s[0].date.as_deref(), Some("2026-11-03"));
        assert!(s[0].latest && s[0].installed && s[0].open && !s[0].get_update);
        assert!(!s[1].latest && !s[1].installed && !s[1].open);
        assert_eq!(
            s[0].html,
            "<p class=\"kind\"><b>New</b></p><ul><li>thing 3</li></ul>"
        );
        assert!(!c.has_more());
        let json = s[0].to_json();
        assert_eq!(json["version"], "1.0.3");
        assert_eq!(json["date"], "2026-11-03");
        assert_eq!(json["getUpdate"], false);
    }

    /// S203: a file with no date line shows no date; an unreadable one says so.
    #[test]
    fn no_date_line_no_date() {
        let n = Notes::new("nodate");
        let mut c = Changelog::new(&n.0, "1.0.12");
        let s = c.sections();
        assert_eq!(s[0].date, None);
        assert_eq!(s[0].to_json()["date"], "");
        std::fs::write(n.0.join("1.0.11.md"), "no heading at all").unwrap();
        let s = Changelog::new(&n.0, "1.0.12").sections();
        assert_eq!(
            s[1].html,
            "<p class=\"none\">Release notes unavailable.</p>"
        );
    }

    /// S203b: ten at first, ten more per Show more, until all are listed.
    #[test]
    fn ten_at_a_time() {
        let n = many("ten", 23);
        let mut c = Changelog::new(&n.0, "1.0.23");
        assert_eq!(c.sections().len(), 10);
        assert!(c.has_more());
        c.show_more();
        assert_eq!(c.sections().len(), 20);
        assert!(c.has_more());
        c.show_more();
        let s = c.sections();
        assert_eq!(s.len(), 23);
        assert_eq!(s[22].version, "1.0.1");
        assert!(!c.has_more());
    }

    /// S203a: what is opened or closed stays that way (the model lives while the program runs).
    #[test]
    fn open_and_closed_are_remembered() {
        let n = many("toggle", 3);
        let mut c = Changelog::new(&n.0, "1.0.3");
        c.toggle("1.0.3");
        c.toggle("1.0.1");
        c.toggle("9.9.9"); // not listed: nothing happens
        let open: Vec<bool> = c.sections().iter().map(|s| s.open).collect();
        assert_eq!(open, vec![false, false, true]);
        c.toggle("1.0.1");
        assert!(!c.sections()[2].open);
    }

    /// S203c: the found releases at the top, open, dated from GitHub; only the newest is
    /// "Latest version" with Get Update…; the running version keeps only "Installed". A found
    /// version that also has a file is listed once, from the check.
    #[test]
    fn found_releases_come_first() {
        let n = many("found", 3);
        let mut c = Changelog::new(&n.0, "1.0.2");
        c.set_found(vec![
            found("1.0.3", Some("2026-12-01")),
            found("1.0.5", Some("2026-12-09")),
            found("1.0.4", None),
            found("1.0.2", None), // not newer: dropped
        ]);
        let s = c.sections();
        assert_eq!(
            versions(&s),
            strings(&["1.0.5", "1.0.4", "1.0.3", "1.0.2", "1.0.1"])
        );
        assert!(s[0].latest && s[0].get_update && s[0].open);
        assert_eq!(s[0].date.as_deref(), Some("2026-12-09"));
        assert_eq!(
            s[0].html,
            "<p class=\"kind\"><b>✨ New Features</b></p><ul><li>new in 1.0.5</li></ul>"
        );
        assert!(!s[1].latest && !s[1].get_update && s[1].open);
        assert_eq!(s[1].date, None);
        assert_eq!(s[2].date.as_deref(), Some("2026-12-01"));
        assert!(s[3].installed && !s[3].latest && !s[3].open);
        c.set_found(Vec::new());
        let s = c.sections();
        assert_eq!(versions(&s), strings(&["1.0.3", "1.0.2", "1.0.1"]));
        assert_eq!(s[0].date.as_deref(), Some("2026-11-03"));
    }

    /// S183: the banner's What's New unfolds the versions the update brought, folds every
    /// other one, and lists far enough to reach them.
    #[test]
    fn the_banner_unfolds_the_update() {
        let n = many("banner", 25);
        let mut c = Changelog::new(&n.0, "1.0.25");
        let brought = WhatsNew::new(&n.0, "1.0.25", "1.0.13").versions;
        assert_eq!(brought.len(), 12);
        c.toggle("1.0.1");
        c.unfold_only(&brought);
        let s = c.sections();
        assert_eq!(s.len(), 20);
        assert!(s[..12].iter().all(|s| s.open));
        assert!(s[12..].iter().all(|s| !s.open));
        assert!(c.has_more());
    }

    /// The QML the model drives (01 S203-S203e; no off-screen window test): the window reads
    /// the model's list and Show more, its header button is Help › Check for Updates, the
    /// date is the PC's own format, and Help › What's New… only opens the window.
    #[test]
    fn the_window_qml_reads_the_list() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap();
        let window = read("qml/WindowWhatsNew.qml");
        for needed in [
            "whatsNew.sectionsJson",
            "whatsNew.toggleSection(",
            "whatsNew.showMore()",
            "whatsNew.hasMore",
            "function onScrollToTop()",
            "Commands.trigger(\"help.updates\")",
            "Locale.ShortFormat",
            "\"Gremlin-Platforms \" + _section.modelData.version",
            "qsTr(\"Every version of Gremlin-Platforms and what changed in it.\")",
            "qsTr(\"Latest version\")",
            "qsTr(\"Installed\")",
            "qsTr(\"Show more\")",
            "qsTr(\"Get Update…\")",
            "qsTr(\"Check for Updates\")",
        ] {
            assert!(window.contains(needed), "WindowWhatsNew.qml lacks {needed}");
        }
        let commands = read("qml/main_commands.js");
        let help = &commands[commands.find("id: \"help.whatsNew\"").unwrap()..];
        let help = &help[..help.find("},").unwrap()];
        assert!(help.contains("openTool(\"WindowWhatsNew.qml\")"));
        assert!(!commands.contains("showCurrentNotes"));
        assert!(read("qml/WhatsNewBanner.qml").contains("whatsNew.showBannerNotes()"));
    }

    /// 01 S203f: every released version's file has its date line right after its heading.
    #[test]
    fn shipped_files_carry_their_release_date() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let dir = root.join("release-notes");
        for version in ["1.0.26", "1.0.39", "1.1.0", "1.1.3"] {
            let body = read_notes(&dir, version);
            let second = body.lines().nth(1).unwrap_or_default();
            assert!(second.starts_with("Released 20"), "{version}: {second:?}");
            assert!(notes::released_date(&body, version).is_some(), "{version}");
        }
    }

    #[test]
    fn shipped_notes_include_running_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let version_json = std::fs::read_to_string(root.join("version.json")).unwrap();
        let shipped = available_versions(&root.join("release-notes"));
        assert!(
            shipped
                .iter()
                .any(|v| version_json.contains(&format!("\"{v}\""))),
            "{shipped:?}"
        );
    }

    /// `whats_new.read_notes` (`gremlin/whats_new.py:65-73` before the port): the warning
    /// carries the `OSError` text of `open()` or the `UnicodeDecodeError` text.
    #[test]
    fn an_unreadable_notes_file_warns_with_pythons_error_text() {
        use crate::test_log::{capture_logs, logged};
        capture_logs();
        let notes = Notes::new("read_errors");
        assert_eq!(read_notes(&notes.0, "9.9.9"), "");
        let missing = notes.0.join("9.9.9.md");
        assert!(logged(&format!(
            "WARN: What's New: no notes for 9.9.9 ([Errno 2] No such file or directory: {})",
            gremlin_core::py_repr::str_repr(&missing.to_string_lossy())
        )));
        std::fs::write(notes.0.join("8.8.8.md"), b"ab\xffcd").unwrap();
        assert_eq!(read_notes(&notes.0, "8.8.8"), "");
        assert!(logged(
            "WARN: What's New: no notes for 8.8.8 ('utf-8' codec can't decode byte 0xff in position 2: invalid start byte)"
        ));
    }
}
