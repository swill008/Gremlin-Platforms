// SPDX-License-Identifier: GPL-3.0-only

//! The plain sentence for a failed save.

use super::{plain_save_failure, plain_save_failure_closed};

/// Gripe 93: the file's name and the reason, each time. Fails on the old code: there was
/// no such sentence, the box said "Not written. It is still only on this screen."
#[test]
fn a_failed_save_names_the_file_and_the_reason() {
    let dir = std::env::temp_dir().join(format!("gg4e2-ro-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("race.xml");
    std::fs::write(&file, "x").unwrap();
    let mut perms = std::fs::metadata(&file).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&file, perms.clone()).unwrap();
    let ro = plain_save_failure(
        &file.to_string_lossy(),
        "PermissionError",
        "[Errno 13] Permission denied",
    );
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&file, perms).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        ro,
        "race.xml wasn't saved: access was refused, because it's read-only or the program isn't allowed to write there. Your changes are still open."
    );
    // The same words for a refusal whatever the file's attribute: plain_reason's, code 5.
    let refused = plain_save_failure("C:\\Profiles\\race.xml", "PermissionError", "[Errno 13]");
    assert_eq!(
        refused,
        "race.xml wasn't saved: access was refused, because it's read-only or the program isn't allowed to write there. Your changes are still open."
    );
    // A missing file on a save is its folder: never "it isn't there", which reads as if the
    // file being saved were missing (fails on the old code, which said "it isn't there").
    let gone = plain_save_failure("D:/x/a.xml", "FileNotFoundError", "[Errno 2] No such file");
    assert_eq!(
        gone,
        "a.xml wasn't saved: its folder isn't there. Your changes are still open."
    );
    for (class, text) in [
        (
            "FileNotFoundError",
            "[WinError 3] The system cannot find the path specified",
        ),
        (
            "OSError",
            "The system cannot find the file specified. (os error 2)",
        ),
        ("FileNotFoundError", ""),
    ] {
        assert_eq!(
            plain_save_failure_closed("D:/x/a.xml", class, text),
            "a.xml wasn't saved: its folder isn't there.",
            "{text}"
        );
    }
    let open = plain_save_failure(
        "a.xml",
        "PermissionError",
        "[WinError 32] The process cannot access the file because it is being used by another process",
    );
    assert!(open.starts_with("a.xml wasn't saved: another program has it open."));
    let full = plain_save_failure("a.xml", "OSError", "[Errno 28] No space left on device");
    assert!(full.contains("the disk is full"));
    assert!(!ro.contains("Errno"));
}

/// 22 a: the failed-save sentence and `plain_reason` are one thing. Fails on the old code: a
/// "[WinError 1314]" or "[Errno 13]" cause had its own words ("it couldn't be written", "the
/// program isn't allowed to write there").
#[test]
fn the_reason_is_plain_reasons_for_the_code_in_the_cause() {
    use crate::os_errors::plain_reason;
    let words = |code: i32| plain_reason(&std::io::Error::from_raw_os_error(code)).into_owned();
    for (class, text, code) in [
        (
            "OSError",
            "[WinError 1314] A required privilege is not held",
            1314,
        ),
        (
            "PermissionError",
            "[Errno 13] Permission denied: 'a.xml'",
            5,
        ),
        (
            "OSError",
            "[WinError 32] The process cannot access the file",
            32,
        ),
        ("OSError", "Access is denied. (os error 5)", 5),
    ] {
        assert_eq!(
            plain_save_failure("C:/x/a.xml", class, text),
            format!(
                "a.xml wasn't saved: {}. Your changes are still open.",
                words(code)
            ),
            "{text}"
        );
    }
}

/// The errno in "[Errno n]" is the Windows C runtime's, not Linux's: only 2, 13, 17, 28 and 41
/// stand for one Windows code. Any other falls to the class, else "it couldn't be written".
/// Fails on the old code: errno 32 (broken pipe) read "another program has it open", 12 (not
/// enough space) took Windows code 12's words and 22 (invalid argument) read "the name isn't
/// valid"; and "[Errno 41] Directory not empty" fell through as Windows code 41.
#[test]
fn an_errno_with_no_one_windows_code_never_borrows_unrelated_words() {
    use crate::os_errors::plain_reason;
    let words = |code: i32| plain_reason(&std::io::Error::from_raw_os_error(code)).into_owned();
    for text in [
        "[Errno 32] Broken pipe",
        "[Errno 12] Not enough space",
        "[Errno 22] Invalid argument: 'C:/x/a.xml'",
    ] {
        let said = plain_save_failure_closed("C:/x/a.xml", "OSError", text);
        assert_eq!(
            said, "a.xml wasn't saved: it couldn't be written.",
            "{text}"
        );
        for code in [12, 32, 123] {
            assert!(!said.contains(&words(code)), "{said}");
        }
    }
    // The class still names the cause when the errno doesn't.
    assert_eq!(
        plain_save_failure_closed(
            "C:/x/a.xml",
            "PermissionError",
            "[Errno 22] Invalid argument"
        ),
        format!("a.xml wasn't saved: {}.", words(5))
    );
    assert_eq!(
        plain_save_failure_closed("C:/x/a.xml", "OSError", "[Errno 41] Directory not empty"),
        format!("a.xml wasn't saved: {}.", words(145))
    );
}
