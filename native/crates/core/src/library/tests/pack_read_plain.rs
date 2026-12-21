// SPDX-License-Identifier: GPL-3.0-only

//! Tests: a device file that can't be read is said in plain words (question 22 a).

use super::*;

/// A configuration whose device file can't be opened (a folder stands in its place) answers
/// the plain reason every window shares, never `strerror` ("Permission denied") or the old program's
/// "[Errno ...]". Fails on the old code: `pack_read` answered `os_strerror`'s text.
#[test]
fn an_unreadable_device_file_gives_the_plain_reason() {
    let f = fx();
    let one = save(&f, "test1");
    let key = one.keys[0].clone();
    let rel = rel_of(&f, &key);
    let path = f._dir.0.join(&rel);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir_all(&path).unwrap();
    let Some(Err(why)) = f.lib.pack_read(&key) else {
        panic!("a folder can't be read as a file");
    };
    let expected = crate::os_errors::plain_reason(&std::io::Error::from_raw_os_error(5));
    assert_eq!(why, expected, "{why}");
    for word in ["WinError", "Errno", "Permission denied"] {
        assert!(!why.contains(word), "{why}");
    }
}
