// SPDX-License-Identifier: GPL-3.0-only

//! The error stream into a pipe, checked in a child test program (file 2 is process-wide, so
//! the test must not move it in the test runner itself): the child writes with the C
//! library's `stderr` and with Rust's, reads both from the pipe, gives the stream back and
//! writes once more; the parent checks what the child read and what reached the child's real
//! error stream (the console copy).

use std::ffi::c_void;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

/// Set in the child process a test starts: the file the child writes what it read to.
const CHILD_ENV: &str = "GREMLIN_STDERR_PIPE_CHILD";

extern "C" {
    fn fputs(text: *const u8, stream: *mut c_void) -> i32;
}

/// Writes with the C library's `stderr`, as a native library would.
fn c_stderr(text: &str) {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    // SAFETY: NUL-terminated text and the C library's own stderr stream.
    unsafe { fputs(bytes.as_ptr(), __acrt_iob_func(2)) };
}

/// The child: captures, writes, reads, stops, writes again. Does nothing unless a test
/// started it.
#[test]
fn stderr_child() {
    let Some(out) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    let (mut reader, mut stopper) = start().unwrap();
    c_stderr("from the C library\n");
    {
        use std::io::Write;
        let _ = std::io::stderr().write_all(
            b"from Rust
",
        );
    }
    let mut got = Vec::new();
    let mut buffer = vec![0u8; READ_SIZE];
    while !(String::from_utf8_lossy(&got).contains("from Rust")
        && String::from_utf8_lossy(&got).contains("from the C library"))
    {
        let n = reader.read(&mut buffer);
        assert!(n > 0, "the pipe closed early");
        reader.write_console(&buffer[..n]);
        got.extend_from_slice(&buffer[..n]);
    }
    stopper.stop();
    stopper.stop();
    // The stream is back: this reaches the child's real error stream, not the pipe, and the
    // reader sees the pipe close.
    c_stderr("after the stream was given back\n");
    assert_eq!(reader.read(&mut buffer), 0, "the pipe closed");
    std::fs::write(PathBuf::from(out), got).unwrap();
}

#[test]
fn what_native_code_writes_to_stderr_reaches_the_pipe_and_the_console_copy() {
    let folder = std::env::temp_dir().join(format!("gremlin_stderr_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let out = folder.join("read.txt");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "stderr_pipe::tests::stderr_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, &out)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let clock = SystemClock;
    let started = clock.monotonic();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if clock.monotonic() - started > Duration::from_secs(60) {
            let _ = child.kill();
            break None;
        }
        clock.sleep(Duration::from_millis(50));
    };
    let mut console = String::new();
    if let Some(mut err) = child.stderr.take() {
        std::io::Read::read_to_string(&mut err, &mut console).unwrap();
    }
    assert!(
        status.is_some_and(|s| s.success()),
        "the child failed: {console}"
    );
    let read = std::fs::read_to_string(&out).unwrap();
    assert!(read.contains("from the C library\n"), "{read}");
    assert!(read.contains("from Rust\n"), "{read}");
    assert!(!read.contains("after the stream"), "{read}");
    // What the pipe carried was also copied to the console the child had, and what came
    // after the stream was given back went there directly.
    assert!(console.contains("from the C library"), "{console}");
    assert!(console.contains("from Rust"), "{console}");
    assert!(
        console.contains("after the stream was given back"),
        "{console}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}
