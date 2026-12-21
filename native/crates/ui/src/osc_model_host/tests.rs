// SPDX-License-Identifier: GPL-3.0-only

//! The OSC models' Qt-free rules, against what the old program's OSC device model answers.
//! They fail on the old code because none of them existed in the Rust program: the OSC
//! page's Add / Import windows made `OscDeviceManagementModel` through `ModelFactory`, which
//! knew no such type.

use gremlin_core::osc::Value as Osc;
use serde_json::{json, Map, Value};

use super::{learned_settings, read_import_text, IMPORT_TEXT_MAX};

fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_osc_model_host_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn import_text_reads_a_file_as_python_text_mode_does() {
    let path = temp_file("lines.txt", b"/a 1\r\n/b,A\r/c\xff\n");
    let (text, error) = read_import_text(path.to_str().unwrap());
    assert_eq!(error, "");
    assert_eq!(text, "/a 1\n/b,A\n/c\u{fffd}\n");
}

#[test]
fn import_text_refuses_a_big_or_missing_file_with_pythons_words() {
    let big = temp_file(
        "big.txt",
        &vec![b'x'; usize::try_from(IMPORT_TEXT_MAX).unwrap() + 1],
    );
    assert_eq!(
        read_import_text(big.to_str().unwrap()),
        (
            String::new(),
            "The file is too big to import (over 1 MB).".to_owned()
        )
    );
    let missing = std::env::temp_dir().join("gremlin_osc_model_host_missing.txt");
    assert_eq!(
        read_import_text(missing.to_str().unwrap()),
        (
            String::new(),
            // The old program: `os.path.getsize` raises the Windows error, whose text is kept.
            "The file can't be read: The system cannot find the file specified".to_owned()
        )
    );
}

#[test]
fn import_text_errors_use_the_words_python_gives_for_each_failing_call() {
    // A folder that isn't there: the size check fails (WinError 3).
    let no_folder = std::env::temp_dir().join("gremlin_osc_model_host_no_folder/x.txt");
    assert_eq!(
        read_import_text(no_folder.to_str().unwrap()).1,
        "The file can't be read: The system cannot find the path specified"
    );
    // A folder named as the file: the size check passes, `open()` fails with errno
    // EACCES (the C library's text, not "Access is denied").
    let folder = temp_file("a_folder_file.txt", b"x")
        .parent()
        .unwrap()
        .to_path_buf();
    assert_eq!(
        read_import_text(folder.to_str().unwrap()).1,
        "The file can't be read: Permission denied"
    );
}

#[test]
fn the_c_library_text_of_a_windows_error_is_the_one_python_shows() {
    let why = |code: i32| super::crt_why(&std::io::Error::from_raw_os_error(code));
    assert_eq!(why(2), "No such file or directory");
    assert_eq!(why(5), "Permission denied");
    assert_eq!(why(32), "Permission denied");
    assert_eq!(why(87), "Invalid argument");
    assert_eq!(why(4), "Too many open files");
}

#[test]
fn a_learned_message_takes_the_capture_settings() {
    let none = Map::new();
    // No mode in the capture: a value strictly between 0 and 1 is an axis, 0 or 1 a button.
    let axis = learned_settings(&none, "/fader", &[Osc::Float(0.5)]);
    assert_eq!(axis["mode"], json!("axis"));
    assert_eq!(axis["address"], json!("/fader"));
    assert_eq!(axis["data"], json!([]));
    let button = learned_settings(&none, "/b", &[Osc::Int(1)]);
    assert_eq!(button["mode"], json!("button"));
    // A mode in the capture stays; data mode keeps every value as the old program's `str()`.
    let mut capture = Map::new();
    capture.insert("mode".into(), Value::from("encoder"));
    capture.insert("cmd_mode".into(), Value::from("data"));
    let data = learned_settings(&capture, "/e", &[Osc::Int(3), Osc::Str("x".into())]);
    assert_eq!(data["mode"], json!("encoder"));
    assert_eq!(data["data"], json!(["3", "x"]));
}
