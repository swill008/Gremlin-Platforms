// SPDX-License-Identifier: GPL-3.0-only

//! A log's older copies (01 S249): the one list every reader uses ([`copies()`]), so no reader
//! assumes a single `.1`, and the one rotation step every writer uses ([`rotate()`]).

use std::io;
use std::path::{Path, PathBuf};

/// `<path>.<n>`: the log's n-th older copy (`.1` is the newest).
pub fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

/// The older copies of the log at `path` that are on disk, newest first (`.1`, `.2`, …), with
/// their numbers. A copy left above today's number (the number was lowered) is listed too; the
/// log itself is not.
pub fn numbered_copies(path: &Path) -> Vec<(u32, PathBuf)> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return Vec::new();
    };
    let folder = if folder.as_os_str().is_empty() {
        Path::new(".")
    } else {
        folder
    };
    let prefix = format!("{}.", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(u32, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let file = e.file_name().to_string_lossy().into_owned();
            let digits = file.strip_prefix(&prefix)?;
            let plain = !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && !digits.starts_with('0');
            let n = plain.then(|| digits.parse::<u32>().ok()).flatten()?;
            Some((n, path.with_file_name(&file)))
        })
        .collect();
    found.sort_by_key(|(n, _)| *n);
    found
}

/// [`numbered_copies`] without the numbers: the older copies, newest first.
pub fn copies(path: &Path) -> Vec<PathBuf> {
    numbered_copies(path).into_iter().map(|(_, p)| p).collect()
}

/// Whether a log of `size` bytes rotates before `adding` more: it would pass `max_bytes`. An
/// empty log never rotates (a single line longer than the size is still written).
pub fn due(size: u64, adding: u64, max_bytes: u64) -> bool {
    size > 0 && size.saturating_add(adding) > max_bytes
}

/// Rotates the closed log at `path`, keeping `keep` older copies (at least one): every copy
/// numbered `keep` or more is deleted (the oldest copy is lost), each other copy moves up one
/// number, and the log becomes `.1`. The writer opens a new log after it.
pub fn rotate(path: &Path, keep: u32) -> io::Result<()> {
    let keep = keep.max(1);
    let existing = numbered_copies(path);
    for (n, copy) in existing.iter().rev() {
        if *n >= keep {
            std::fs::remove_file(copy)?;
        }
    }
    for (n, copy) in existing.iter().rev() {
        if *n < keep {
            std::fs::rename(copy, numbered(path, n + 1))?;
        }
    }
    if path.exists() {
        std::fs::rename(path, numbered(path, 1))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("log_copies_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    // Fails on the old code: there was no list of copies; each reader read `<name>.1` only.
    #[test]
    fn copies_are_listed_newest_first_and_other_names_are_left_out() {
        let dir = folder("list");
        let log = dir.join("system.log");
        for name in [
            "system.log",
            "system.log.1",
            "system.log.3",
            "system.log.10",
            "system.log.2",
            "system.log.01",
            "system.log.x",
            "system.log.1.bak",
            "system.logger.1",
            "user.log.1",
        ] {
            std::fs::write(dir.join(name), name).unwrap_or_default();
        }
        let names: Vec<String> = copies(&log)
            .iter()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            [
                "system.log.1",
                "system.log.2",
                "system.log.3",
                "system.log.10"
            ]
        );
        assert!(copies(&dir.join("none.log")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: a rotation kept one fixed number of copies, set when the file
    // opened.
    #[test]
    fn a_rotation_keeps_the_number_of_copies_and_drops_the_oldest() {
        let dir = folder("rotate");
        let log = dir.join("a.log");
        for round in 1..=4 {
            std::fs::write(&log, format!("round {round}")).unwrap_or_default();
            rotate(&log, 3).unwrap_or_default();
        }
        assert!(!log.exists());
        assert_eq!(read(&numbered(&log, 1)), "round 4");
        assert_eq!(read(&numbered(&log, 2)), "round 3");
        assert_eq!(read(&numbered(&log, 3)), "round 2");
        assert!(!numbered(&log, 4).exists(), "the oldest copy is lost");
        // A lower number: the copies above it go at the next rotation.
        std::fs::write(&log, "round 5").unwrap_or_default();
        rotate(&log, 1).unwrap_or_default();
        assert_eq!(copies(&log), [numbered(&log, 1)]);
        assert_eq!(read(&numbered(&log, 1)), "round 5");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn due_is_past_the_size_and_never_for_an_empty_log() {
        assert!(!due(0, 5000, 100));
        assert!(!due(90, 10, 100));
        assert!(due(91, 10, 100));
    }
}
