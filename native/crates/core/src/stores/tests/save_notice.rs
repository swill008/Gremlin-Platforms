// SPDX-License-Identifier: GPL-3.0-only

//! The failed-save notice belongs to its own save.

use super::{last_write_failure_notice, plain_save_failure_closed};
use crate::clock::SystemClock;
use crate::module_file_io::{begin_save, write_bytes, write_bytes_unnoted};

fn blocked(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("gg4x2-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, "x").unwrap();
    // A file where the folder should be: any write below it fails.
    (dir, blocker.join("inner.xml"))
}

/// Gripe 93: the notice belongs to the save. Fails on the old code: `begin_save` and
/// `write_bytes_unnoted` did not exist; a failed History write replaced the file named, and
/// a save that failed without writing showed the older save's file.
#[test]
fn a_save_that_does_not_write_shows_no_older_file_and_history_does_not_replace_it() {
    let (dir, target) = blocked("notice");
    let (dir2, other) = blocked("history");
    let clock = SystemClock;
    assert!(write_bytes(&target, b"a", &clock).is_err());
    assert!(last_write_failure_notice().starts_with("inner.xml wasn't saved: "));

    // History's own write fails on another file: the notice still names the save's file.
    assert!(write_bytes_unnoted(&other, b"b", &clock).is_err());
    assert!(last_write_failure_notice().starts_with("inner.xml wasn't saved: "));

    // The next save starts and fails without writing: no file from before is named.
    begin_save();
    assert!(last_write_failure_notice()
        .starts_with("The file couldn't be written, so nothing was saved."));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

#[test]
fn the_closed_wording_leaves_out_the_open_changes_sentence() {
    let text = plain_save_failure_closed("C:/x/configuration.json", "OSError", "disk");
    assert_eq!(
        text,
        "configuration.json wasn't saved: it couldn't be written."
    );
}
