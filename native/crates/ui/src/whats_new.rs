// SPDX-License-Identifier: GPL-3.0-only

//! The release notes shipped with the program, for the "Updated" banner and the What's New
//! window (01 S183): which versions to show and their notes as HTML. Moved from
//! `gremlin/whats_new.py`. The notes folder (`release-notes/<version>.md`) is given by the
//! caller. No Qt.

use std::path::Path;

use crate::notes;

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
        Err(e) => gremlin_core::library::os_error_text(
            &e,
            &path.to_string_lossy(),
            gremlin_core::library::OsStyle::Errno,
        ),
    };
    log::warn!(target: "system", "What's New: no notes for {version} ({failure})");
    String::new()
}

/// The notes of these versions in the order given, as HTML; never empty ("Release notes
/// unavailable." when nothing can be shown).
pub fn notes_html(notes_dir: &Path, versions: &[String]) -> String {
    let entries: Vec<(String, String)> = versions
        .iter()
        .map(|v| (v.clone(), read_notes(notes_dir, v)))
        .collect();
    let html = notes::notes_html(&entries);
    if html.is_empty() {
        format!("<p class=\"none\">{}</p>", notes::UNAVAILABLE)
    } else {
        html
    }
}

/// The banner's state at start-up (01 S183, S121): made before the running version is
/// recorded, from the version that ran last ("" on a first start).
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

    /// What the banner's What's New link shows: the covered versions (the running one if
    /// none).
    pub fn banner_notes_versions(&self) -> Vec<String> {
        if self.versions.is_empty() {
            vec![self.current.clone()]
        } else {
            self.versions.clone()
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
    fn notes_newest_first_and_missing_file() {
        let n = Notes::new("notes");
        let text = notes_html(&n.0, &strings(&["1.0.12", "1.0.10"]));
        assert!(text.find("1.0.12") < text.find("1.0.10"));
        assert!(text.contains("thing 1.0.12"));
        std::fs::remove_file(n.0.join("1.0.12.md")).unwrap();
        let unavailable = "Release notes unavailable.";
        assert!(notes_html(&n.0, &strings(&["1.0.12"])).contains(unavailable));
        assert!(notes_html(&n.0, &[]).contains(unavailable));
    }

    #[test]
    fn banner_state() {
        let n = Notes::new("state");
        let w = WhatsNew::new(&n.0, "1.0.12", "1.0.10");
        assert!(w.banner_shown());
        assert_eq!(w.banner_title(), "Updated to 1.0.12");
        assert_eq!(w.banner_message(), "See what changed in this version.");
        assert_eq!(w.banner_notes_versions(), strings(&["1.0.12", "1.0.11"]));
        let none = WhatsNew::new(&n.0, "1.0.12", "1.0.12");
        assert_eq!(none.banner_notes_versions(), strings(&["1.0.12"]));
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
