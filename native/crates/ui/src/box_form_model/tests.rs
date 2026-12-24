// SPDX-License-Identifier: GPL-3.0-only

//! `BoxForm` (L15): a box draft's form gets its editor model and lets it go. Off-screen, in a
//! child copy of the test program (Qt allows one application per process), like
//! `action_editor_models::unknown_tests`. The test drives the form's own state
//! ([`BoxFormRust`]), which the Qt element's setter and `Drop` call.

use std::sync::Arc;

use gremlin_ui_shim::app_ffi::app_shim;

use super::*;
use crate::action_editor_backend as backend;
use crate::action_editor_backend::unknown_tests::open;
use crate::profile_qml::with_open;

const NAME: &str = "box_form_model::tests::a_box_form_gives_the_drafts_model_and_lets_it_go";
const CHILD: &str = "GREMLIN_BOX_FORM_CHILD";
const DESCRIPTION: &str = "b0000000-0000-4000-8000-000000000001";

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

/// Fails today: there is no `BoxForm`; the editors were made by the action tree's node editors.
#[test]
fn a_box_form_gives_the_drafts_model_and_lets_it_go() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_box_form_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let (port, editors) = open();
    let draft = with_open(&*port, |m| m.open_box_draft(DESCRIPTION).unwrap()).unwrap();
    let editors = Arc::new(editors);
    backend::install(Arc::clone(&editors));

    let mut form = BoxFormRust::default();
    // No draft (0) and a draft that is not open: no model.
    assert!(!form.open_for(0));
    assert!(!form.open_for(999));
    assert!(!form.open_for(-1), "a negative number is no draft");
    assert!(form.open.is_none());
    // The draft's editor: a record over the draft, and a model for it.
    let number = i64::try_from(draft.number()).unwrap();
    assert!(form.open_for(number));
    let (handle, address) = form.open.expect("an open editor");
    assert_ne!(address, 0, "the kind has a model");
    let record = editors.record(handle).expect("the record");
    assert_eq!(record.draft(), Some(draft));
    assert_eq!(record.tag, "description");
    // Letting go closes the record; a second time is nothing.
    form.let_go();
    assert!(form.open.is_none());
    assert!(
        editors.record(handle).is_none(),
        "the record is closed with the form"
    );
    form.let_go();
    // The form's Drop does the same.
    let mut second = BoxFormRust::default();
    assert!(second.open_for(number));
    let (again, _) = second.open.expect("an open editor");
    drop(second);
    assert!(editors.record(again).is_none());
    backend::uninstall();
}
