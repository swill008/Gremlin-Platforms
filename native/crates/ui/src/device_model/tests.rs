// SPDX-License-Identifier: GPL-3.0-only

//! `Device`'s resets stay balanced (MODEL-RESET). The J3 smoke run's `qt.log` held "beginResetModel
//! called on Device(...) without calling endResetModel first": a `guid` change whose facts raised
//! (not a `ValueError`) left its reset open, and the next change began another. Off-screen, in a
//! child copy of the test program (Qt allows one application per process); Qt's messages are
//! read through the message handler.

use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt_lib::QString;
use gremlin_ui_shim::app_ffi::{app_shim, install_message_handler, remove_message_handler};

use super::qobject;

const NAME: &str = "device_model::tests::a_guid_change_that_raises_leaves_no_reset_open";
const CHILD: &str = "GREMLIN_DEVICE_RESET_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
fn in_own_process() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn a_guid_change_that_raises_leaves_no_reset_open() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_device_reset_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&seen);
    install_message_handler(Box::new(move |line| {
        sink.lock().unwrap().push(line.to_owned())
    }));

    // No facts are installed: every device read raises "not installed" (a `RuntimeError`, not
    // the `ValueError` that means "no such device"), as the smoke run's unbuilt facts did.
    let address = qobject::new_device(0);
    assert!(!address.is_null());
    // SAFETY: a new object, alive for the whole test, used on this thread only.
    let mut device = unsafe { Pin::new_unchecked(&mut *address) };
    for guid in [
        "{AAAAAAAA-0000-0000-0000-000000000001}",
        "{AAAAAAAA-0000-0000-0000-000000000002}",
    ] {
        device.as_mut().set_guid(&QString::from(guid));
    }
    device.as_mut().profile_changed();
    remove_message_handler();

    let lines = seen.lock().unwrap().clone();
    let bad: Vec<&String> = lines.iter().filter(|l| l.contains("ResetModel")).collect();
    assert!(bad.is_empty(), "unbalanced resets: {bad:?}");
}
