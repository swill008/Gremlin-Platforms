// SPDX-License-Identifier: GPL-3.0-only

//! The crash dumps the logs folder keeps (01 S248, S249): the newest N (**Crash dumps to
//! keep**), the oldest deleted. The program prunes at start, after the previous-run check has
//! read the newest dump, and again when the setting changes; the crash filter itself never
//! deletes a file.

use std::path::Path;
use std::time::SystemTime;

/// A crash filter's dump: `crash-<yyyymmdd>-<hhmmss>[-<n>].dmp`, exactly the names the filter
/// writes. On-request dumps are `program-*.dmp` (in the diagnostics folder), and any other
/// `crash-*.dmp` is the person's own file: not a crash dump, never listed or deleted as one.
pub fn is_crash_dump(name: &str) -> bool {
    dump_order(name).is_some()
}

/// A dump name's time part (`yyyymmdd-hhmmss`) and its `-<n>` (1 when the name has none: the
/// filter adds `-n` only from the second dump of one second). None when the name is not a
/// crash dump's.
fn dump_order(name: &str) -> Option<(&str, u32)> {
    let stem = name.strip_prefix("crash-")?.strip_suffix(".dmp")?;
    let digits =
        |text: &str, len: usize| text.len() == len && text.bytes().all(|b| b.is_ascii_digit());
    let mut parts = stem.split('-');
    let (day, clock) = (parts.next()?, parts.next()?);
    let number = match parts.next() {
        None => 1,
        Some(n) if n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0') => {
            n.parse::<u32>().ok().filter(|n| *n > 1)?
        }
        Some(_) => return None,
    };
    (parts.next().is_none() && digits(day, 8) && digits(clock, 6))
        .then(|| (&stem[..day.len() + 1 + clock.len()], number))
}

/// The sort key of a file name for "newest first" once the file times are equal: a dump by its
/// time and `-<n>` (plain text order puts `crash-T.dmp` above the later `crash-T-2.dmp`), any
/// other name as it is.
pub fn newest_first_key(name: &str) -> (String, u32) {
    dump_order(name).map_or_else(|| (name.to_owned(), 0), |(time, n)| (time.to_owned(), n))
}

/// What a prune did: the dumps it deleted (the oldest last) and the ones it could not.
#[derive(Debug, Default)]
pub struct Pruned {
    pub removed: Vec<String>,
    pub failed: Vec<(String, std::io::Error)>,
}

/// Deletes the crash dumps in `folder` past the newest `keep` (newest by the file's time, then
/// by the name's own order). A dump that can't be deleted (locked, read-only) is listed in
/// `failed` and the others still go. The folder not being readable is the error.
pub fn prune(folder: &Path, keep: usize) -> std::io::Result<Pruned> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Pruned::default());
        }
        Err(error) => return Err(error),
    };
    let mut dumps: Vec<(SystemTime, String)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = entry.metadata().ok().filter(std::fs::Metadata::is_file)?;
            is_crash_dump(&name).then(|| (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), name))
        })
        .collect();
    dumps.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| newest_first_key(&b.1).cmp(&newest_first_key(&a.1)))
    });
    let mut done = Pruned::default();
    for (_, name) in dumps.into_iter().skip(keep) {
        match std::fs::remove_file(folder.join(&name)) {
            Ok(()) => done.removed.push(name),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => done.failed.push((name, error)),
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dump_keep_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    fn dump_at(dir: &Path, name: &str, secs: u64) {
        let path = dir.join(name);
        std::fs::write(&path, name).unwrap_or_default();
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs);
        if let Ok(file) = std::fs::OpenOptions::new().write(true).open(&path) {
            let _ = file.set_modified(time);
        }
    }

    // Fails on the old code: crash dumps were never deleted (no `prune`), so they piled up
    // without a limit.
    #[test]
    fn the_newest_dumps_are_kept_and_other_files_are_left_alone() {
        let dir = folder("prune");
        dump_at(&dir, "crash-20261201-100000.dmp", 10);
        dump_at(&dir, "crash-20261202-100000.dmp", 20);
        dump_at(&dir, "crash-20261203-100000.dmp", 30);
        dump_at(&dir, "crash-20261203-100000-2.dmp", 31);
        dump_at(&dir, "program-20261101-100000.dmp", 1);
        dump_at(&dir, "crash.log", 2);
        let removed = prune(&dir, 2).unwrap_or_default().removed;
        assert_eq!(
            removed,
            ["crash-20261202-100000.dmp", "crash-20261201-100000.dmp"]
        );
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .map(|e| {
                e.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        left.sort();
        assert_eq!(
            left,
            [
                "crash-20261203-100000-2.dmp",
                "crash-20261203-100000.dmp",
                "crash.log",
                "program-20261101-100000.dmp"
            ]
        );
        assert!(prune(&dir, 2).unwrap_or_default().removed.is_empty());
        assert!(prune(&dir.join("none"), 1)
            .unwrap_or_default()
            .removed
            .is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut left: Vec<String> = std::fs::read_dir(dir)
            .map(|e| {
                e.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        left.sort();
        left
    }

    // Fails on the old code: any `crash-*.dmp` counted, so a person's own file went with the
    // program's dumps.
    #[test]
    fn only_the_names_the_crash_filter_writes_are_crash_dumps() {
        for yes in [
            "crash-20261203-100000.dmp",
            "crash-20261203-100000-2.dmp",
            "crash-20261203-100000-13.dmp",
        ] {
            assert!(is_crash_dump(yes), "{yes}");
        }
        for no in [
            "crash-notes.dmp",
            "crash-1.dmp",
            "crash-20261203-100000.DMP",
            "CRASH-20261203-100000.dmp",
            "crash-20261203-100000-1.dmp",
            "crash-20261203-100000-02.dmp",
            "crash-20261203-100000-2-3.dmp",
            "crash-2026-12-03-100000.dmp",
            "crash-20261203-100000.dmp.bak",
            "program-20261203-100000.dmp",
        ] {
            assert!(!is_crash_dump(no), "{no}");
        }
        let dir = folder("own");
        dump_at(&dir, "crash-20261201-100000.dmp", 1);
        dump_at(&dir, "crash-20261202-100000.dmp", 2);
        dump_at(&dir, "crash-my-own-notes.dmp", 0);
        dump_at(&dir, "crash-1.dmp", 0);
        assert_eq!(
            prune(&dir, 1).unwrap_or_default().removed,
            ["crash-20261201-100000.dmp"]
        );
        assert_eq!(
            names_in(&dir),
            [
                "crash-1.dmp",
                "crash-20261202-100000.dmp",
                "crash-my-own-notes.dmp"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: text order put `crash-T.dmp` above `crash-T-2.dmp` when the file
    // times were equal, so the older dump was kept and the newer one deleted.
    #[test]
    fn dumps_of_one_second_keep_the_later_one_when_the_times_are_equal() {
        let dir = folder("ties");
        dump_at(&dir, "crash-20261203-100000.dmp", 5);
        dump_at(&dir, "crash-20261203-100000-2.dmp", 5);
        dump_at(&dir, "crash-20261203-100000-10.dmp", 5);
        assert_eq!(
            prune(&dir, 1).unwrap_or_default().removed,
            ["crash-20261203-100000-2.dmp", "crash-20261203-100000.dmp"]
        );
        assert_eq!(names_in(&dir), ["crash-20261203-100000-10.dmp"]);
        assert!(
            newest_first_key("crash-20261203-100000-2.dmp")
                > newest_first_key("crash-20261203-100000.dmp")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: the `?` on the first dump that could not be deleted ended the
    // whole prune, so the dumps after it stayed.
    #[test]
    fn one_locked_dump_does_not_stop_the_others_going() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = folder("locked");
        dump_at(&dir, "crash-20261201-100000.dmp", 1);
        dump_at(&dir, "crash-20261202-100000.dmp", 2);
        dump_at(&dir, "crash-20261203-100000.dmp", 3);
        dump_at(&dir, "crash-20261204-100000.dmp", 4);
        // The second oldest is held open without sharing delete: removing it fails.
        let hold = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(dir.join("crash-20261202-100000.dmp"))
            .unwrap();
        let done = prune(&dir, 1).unwrap();
        assert_eq!(
            done.removed,
            ["crash-20261203-100000.dmp", "crash-20261201-100000.dmp"]
        );
        assert_eq!(done.failed.len(), 1);
        assert_eq!(done.failed[0].0, "crash-20261202-100000.dmp");
        drop(hold);
        // Once it is free the next prune takes it.
        assert_eq!(
            prune(&dir, 1).unwrap_or_default().removed,
            ["crash-20261202-100000.dmp"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
