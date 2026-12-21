// SPDX-License-Identifier: GPL-3.0-only
//! The wording of common codes.

use std::io;

use crate::os_errors::*;

/// Tests moved from the Library: the wording of common codes.
#[test]
fn os_errors_read_as_python_words_them() {
    // str(OSError) from open() / os.unlink on Windows, as the old program ran it (saved answers,
    // kept by hand).
    let path = r"C:\x\a.gmap";
    let err = |code| io::Error::from_raw_os_error(code);
    assert_eq!(
        os_error_text(&err(5), path, OsStyle::Errno),
        r"[Errno 13] Permission denied: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_error_text(&err(5), path, OsStyle::WinError),
        r"[WinError 5] Access is denied: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_strerror(&err(2), OsStyle::Errno),
        "No such file or directory"
    );
    assert_eq!(
        os_strerror(&err(2), OsStyle::WinError),
        "The system cannot find the file specified"
    );
    assert_eq!(
        os_strerror(&err(112), OsStyle::Errno),
        "No space left on device"
    );
    assert_eq!(
        os_strerror(&err(32), OsStyle::WinError),
        "The process cannot access the file because it is being used by another process"
    );
    assert_eq!(
        os_strerror(&err(206), OsStyle::Errno),
        "No such file or directory"
    );
    // The class the old program's OSError takes for the code (by its errno).
    assert_eq!(os_error_class(&err(2)), "FileNotFoundError");
    assert_eq!(os_error_class(&err(5)), "PermissionError");
    assert_eq!(os_error_class(&err(183)), "FileExistsError");
    assert_eq!(os_error_class(&err(267)), "NotADirectoryError");
    assert_eq!(os_error_class(&err(112)), "OSError");
    // A code with no entry of its own: EINVAL for the errno, "Windows Error 0x..." as
    // the old program words a code Windows has no text for (every code: `os_errors` tests).
    assert_eq!(
        os_error_text(&err(9999), path, OsStyle::Errno),
        r"[Errno 22] Invalid argument: 'C:\\x\\a.gmap'"
    );
    assert_eq!(
        os_error_text(&err(9999), path, OsStyle::WinError),
        r"[WinError 9999] Windows Error 0x270f: 'C:\\x\\a.gmap'"
    );
    // `repr` picks double quotes for a path with an apostrophe.
    assert_eq!(
        os_error_text(&err(5), r"C:\O'Brien", OsStyle::WinError),
        r#"[WinError 5] Access is denied: "C:\\O'Brien""#
    );
}
