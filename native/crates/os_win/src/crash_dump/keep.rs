// SPDX-License-Identifier: GPL-3.0-only

//! The crash dumps the logs folder keeps (01 S248, S249): the newest N (**Crash dumps to
//! keep**), the oldest deleted. The program prunes at start, after the previous-run check has
//! read the newest dump; the crash filter itself never deletes a file.

use std::path::Path;
use std::time::SystemTime;

/// A crash filter's dump: `crash-<time>[-n].dmp` (on-request dumps are `program-*.dmp`, in the
/// diagnostics folder, and are not crash dumps).
pub fn is_crash_dump(name: &str) -> bool {
    name.starts_with("crash-") && name.ends_with(".dmp")
}

/// Deletes the crash dumps in `folder` past the newest `keep` (newest by the file's time, then
/// by name) and answers the names deleted, oldest last. A dump that can't be deleted is the
/// error; the ones before it are gone.
pub fn prune(folder: &Path, keep: usize) -> std::io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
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
    dumps.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let mut removed = Vec::new();
    for (_, name) in dumps.into_iter().skip(keep) {
        std::fs::remove_file(folder.join(&name))?;
        removed.push(name);
    }
    Ok(removed)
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
        let removed = prune(&dir, 2).unwrap_or_default();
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
        assert!(prune(&dir, 2).unwrap_or_default().is_empty());
        assert!(prune(&dir.join("none"), 1).unwrap_or_default().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
