// SPDX-License-Identifier: GPL-3.0-only

//! The start's recovery dialog (04 S94) as QML runs it: `offerProfileRecovery` is cut out of the
//! real `qml/MainProfile.qml` (so an old or new source is what runs) and run off-screen over a
//! stand-in backend and a stand-in dialog that writes down what it was asked to show. What the
//! dialog shows of the damaged-file study's recovery faults (findings/q3b-damaged-files.md, R1):
//! a copy read with a replaced byte says the shared sentence in its own paragraph (R1), and
//! the copies kept aside are said once each (R2). The child
//! copy of the test program is the one-application-per-process guard (the platform is set
//! inside Qt and asserted before any Qt work).

use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::{json, Value};

use crate::profile_qml_model::qml_check;
use crate::qml_text_tests::block;

/// The dialog over each offer of `offers` (JSON, `null` for none), one line each: what the
/// dialog was asked to show, or "" when it was asked nothing.
fn offer_qml(offers: &Value) -> String {
    let func = block(
        include_str!("../../../../qml/MainProfile.qml"),
        "_profileRecoveryGate.recoveryPath",
        "function offerProfileRecovery(",
    );
    let tpl = r#"
import QtQml

QtObject {
    id: host
    property string result: ""
    Component.onCompleted: result = run()
    property var offer: null
    property string asked: ""
    property QtObject _backend: QtObject {
        id: backend
        function takeRecoveryOffer() { return host.offer }
    }
    property QtObject _gate: QtObject {
        id: _profileRecoveryGate
        property string recoveryPath: ""
        property string cancelText: ""
        function choose(title, message, acceptLabel, middleLabel) {
            host.asked += ["choose", title, message, acceptLabel, middleLabel].join("|")
        }
        function inform(title, message) {
            host.asked += ["inform", title, message].join("|")
        }
    }
FUNC
    function run() {
        var offers = OFFERS
        var out = []
        try {
            for (var i = 0; i < offers.length; ++i) {
                offer = offers[i]
                asked = ""
                offerProfileRecovery()
                out.push(asked)
            }
        } catch (e) {
            out.push("exception: " + e)
        }
        return JSON.stringify(out)
    }
}
"#;
    tpl.replace("FUNC", &func)
        .replace("OFFERS", &offers.to_string())
}

const PLAIN: &str = "choose|Unsaved Edits Found|The profile p.xml has edits from 2026-12-24 at 07:00:00 that you never saved, probably because the program closed unexpectedly.\n\n";
const BUTTONS: &str =
    "Restore opens them, and you save to keep them. Discard deletes them.|Restore|Discard";

/// R1 (the lead's words, W3's `Offer.warning`): the shared sentence is its own paragraph right
/// after the first one, before what the buttons do; a copy that read cleanly shows as before.
/// FAILS on ea1c74c7f: the dialog showed no warning.
fn a_copy_read_with_a_replaced_byte_says_so_in_its_own_paragraph() {
    let warning = gremlin_core::error::CHARACTERS_REPLACED_SENTENCE;
    let offer = json!({"path": "C:/p.xml", "name": "p.xml", "savedAt": "2026-12-24T07:00:00"});
    let mut damaged = offer.clone();
    damaged["warning"] = json!(warning);
    let got = qml_check(&offer_qml(&json!([offer, damaged, null])), &[]);
    let got: Vec<String> = serde_json::from_str(&got).unwrap_or_else(|_| vec![got]);
    assert_eq!(
        got,
        [
            format!("{PLAIN}{BUTTONS}"),
            format!("{PLAIN}{warning}\n\n{BUTTONS}"),
            String::new(),
        ]
    );
}

/// R2 (W3's `take_set_aside`; the lead's calls on DISPLAY questions 2 and 3): each set-aside
/// sentence is one paragraph at the end of the offer; with no copy to offer they are a notice
/// of their own, "Recovery Copy Kept" ("Recovery Copies Kept" for 2 or more). FAILS on
/// ea1c74c7f: the sentences were not shown, and with no offer nothing opened.
fn copies_kept_aside_are_said_at_the_end_or_in_a_notice_of_their_own() {
    let first = "A recovery copy couldn't be read and was kept as C:\\r\\a (couldn't be read 2026-12-24 070000).json.";
    let second = "A recovery copy was kept as C:\\r\\b (kept 2026-12-24 070100).json.";
    let mut offer = json!({"path": "C:/p.xml", "name": "p.xml", "savedAt": "2026-12-24T07:00:00"});
    offer["setAside"] = json!([first, second]);
    let got = qml_check(
        &offer_qml(&json!([
            offer,
            {"setAside": [first]},
            {"setAside": [first, second]},
            {},
        ])),
        &[],
    );
    let got: Vec<String> = serde_json::from_str(&got).unwrap_or_else(|_| vec![got]);
    assert_eq!(
        got,
        [
            format!("{PLAIN}Restore opens them, and you save to keep them. Discard deletes them.\n\n{first}\n\n{second}|Restore|Discard"),
            format!("inform|Recovery Copy Kept|{first}"),
            format!("inform|Recovery Copies Kept|{first}\n\n{second}"),
            String::new(),
        ]
    );
}

const NAME: &str = "recovery_offer_qml_tests::the_start_recovery_dialog_shows_what_the_copies_say";
const CHILD: &str = "GREMLIN_RECOVERY_OFFER_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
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
fn the_start_recovery_dialog_shows_what_the_copies_say() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_recovery_offer_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    a_copy_read_with_a_replaced_byte_says_so_in_its_own_paragraph();
    copies_kept_aside_are_said_at_the_end_or_in_a_notice_of_their_own();
}
