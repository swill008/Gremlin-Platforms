// SPDX-License-Identifier: GPL-3.0-only

//! A log's older copies (01 S249): the one list every reader uses ([`copies()`]), so no reader
//! assumes a single `.1`, and the one rotation step every writer uses ([`rotate()`]).

use std::io;
use std::path::{Path, PathBuf};

use super::limits::COPIES;

/// `<path>.<n>`: the log's n-th older copy (`.1` is the newest).
pub fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

/// The older copies of the log at `path` that are on disk, newest first (`.1`, `.2`, …), with
/// their numbers. A copy left above today's number (the number was lowered) is listed too; the
/// log itself is not. Only numbers the program makes count (up to the highest **Older copies
/// to keep**, 10): a person's own `system.log.20261201` is not a copy, so rotation never
/// deletes it.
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
            (i64::from(n) <= COPIES.high).then(|| (n, path.with_file_name(&file)))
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

/// `<path>.rotating`: where the log waits while its copies move up. It has no number, so
/// [`numbered_copies`] never lists it.
fn aside(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".rotating");
    PathBuf::from(name)
}

/// A copy another program removed while it was being moved is already out of the way.
fn gone_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Rotates the closed log at `path`, keeping `keep` older copies (at least one): the log
/// becomes `.1`, each copy moves up one number and the copy that would pass `keep` is lost
/// (the oldest). The log is moved aside first, so when it can't be moved (another program
/// holds it) nothing changes and no copy is lost; the writer keeps writing and tries again
/// later. A log that isn't there has nothing to rotate. The writer opens a new log after it.
pub fn rotate(path: &Path, keep: u32) -> io::Result<()> {
    let keep = keep.max(1);
    let waiting = aside(path);
    if waiting.exists() {
        // A rotation cut short (the program ended between its steps) is finished first.
        place(path, &waiting, keep)?;
    }
    match std::fs::rename(path, &waiting) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    place(path, &waiting, keep)
}

/// Moves each copy below `keep` up one number (the move onto `.keep` replaces the oldest
/// copy), then the log waiting at `waiting` becomes `.1`, then copies above `keep` (the number
/// was lowered) are deleted. A copy that can't move stops it with nothing lost: the next
/// rotation carries on from there. When `.1` can't be made, the log goes back to its name.
fn place(path: &Path, waiting: &Path, keep: u32) -> io::Result<()> {
    let existing = numbered_copies(path);
    for (n, copy) in existing.iter().rev() {
        if *n < keep {
            gone_is_fine(std::fs::rename(copy, numbered(path, n + 1)))?;
        }
    }
    if let Err(e) = std::fs::rename(waiting, numbered(path, 1)) {
        // Its lines stay readable as the log; the rotation is tried again later.
        let _ = std::fs::rename(waiting, path);
        return Err(e);
    }
    for (n, copy) in &existing {
        if *n > keep {
            // Only tidying after a lowered number: a copy that can't go now goes next time.
            let _ = gone_is_fine(std::fs::remove_file(copy));
        }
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

    // Fails on the old code: the copies numbered `keep` and up were deleted before the log was
    // moved, so a log another program held (a viewer, a virus scanner) lost a copy at every
    // try and was never rotated.
    #[cfg(windows)]
    #[test]
    fn a_log_held_open_elsewhere_is_not_rotated_and_loses_no_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_WRITE: u32 = 2;
        for keep in [1, 3] {
            let dir = folder(&format!("held{keep}"));
            let log = dir.join("system.log");
            std::fs::write(&log, "live").unwrap_or_default();
            std::fs::write(numbered(&log, 1), "one").unwrap_or_default();
            std::fs::write(numbered(&log, 2), "two").unwrap_or_default();
            // Open without delete sharing: Windows refuses to move the file while it is open.
            let held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .open(&log);
            assert!(held.is_ok(), "the log could be held open");
            for _ in 0..3 {
                assert!(rotate(&log, keep).is_err(), "the move is refused");
            }
            assert_eq!(read(&log), "live", "keep {keep}");
            assert_eq!(read(&numbered(&log, 1)), "one", "keep {keep}");
            assert_eq!(read(&numbered(&log, 2)), "two", "keep {keep}");
            drop(held);
            // Let go: the next rotation goes through.
            assert!(rotate(&log, keep).is_ok());
            assert_eq!(read(&numbered(&log, 1)), "live", "keep {keep}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    // Fails on the old code: with no log the copies still moved up one number.
    #[test]
    fn a_log_that_isnt_there_has_nothing_to_rotate() {
        let dir = folder("missing");
        let log = dir.join("tester.log");
        std::fs::write(numbered(&log, 1), "one").unwrap_or_default();
        assert!(rotate(&log, 2).is_ok());
        assert_eq!(copies(&log), [numbered(&log, 1)]);
        assert_eq!(read(&numbered(&log, 1)), "one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: any `<name>.<digits>` file was a copy, so a rotation deleted a
    // person's own dated copy for good.
    #[test]
    fn only_the_programs_copy_numbers_are_copies_and_others_are_never_deleted() {
        let dir = folder("own");
        let log = dir.join("system.log");
        for name in ["system.log.10", "system.log.11", "system.log.20261201"] {
            std::fs::write(dir.join(name), name).unwrap_or_default();
        }
        assert_eq!(copies(&log), [numbered(&log, 10)]);
        std::fs::write(&log, "live").unwrap_or_default();
        assert!(rotate(&log, 1).is_ok());
        assert_eq!(
            copies(&log),
            [numbered(&log, 1)],
            "the lowered number's copy goes"
        );
        assert_eq!(read(&dir.join("system.log.11")), "system.log.11");
        assert_eq!(
            read(&dir.join("system.log.20261201")),
            "system.log.20261201"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: there was no waiting step; a rotation cut short between its
    // steps is finished by the next one, and its log becomes a copy.
    #[test]
    fn a_rotation_cut_short_is_finished_by_the_next_one() {
        let dir = folder("cut");
        let log = dir.join("qt.log");
        std::fs::write(numbered(&log, 1), "one").unwrap_or_default();
        std::fs::write(aside(&log), "cut short").unwrap_or_default();
        std::fs::write(&log, "live").unwrap_or_default();
        assert!(rotate(&log, 3).is_ok());
        assert!(!aside(&log).exists());
        assert_eq!(read(&numbered(&log, 1)), "live");
        assert_eq!(read(&numbered(&log, 2)), "cut short");
        assert_eq!(read(&numbered(&log, 3)), "one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn due_is_past_the_size_and_never_for_an_empty_log() {
        assert!(!due(0, 5000, 100));
        assert!(!due(90, 10, 100));
        assert!(due(91, 10, 100));
    }
}
