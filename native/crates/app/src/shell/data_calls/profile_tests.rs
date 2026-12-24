// SPDX-License-Identifier: GPL-3.0-only

//! `profile.state`'s `settings_open` and `profile.import` of a file in the old layout (13 S68,
//! S185; 16 S305), over the desk of `tests.rs` through the control API's own dispatch. Every test
//! fails on the old code: the key was `pane_open`, and an old file came back as "couldn't be read:
//! <reason>".

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use super::tests::desk;
use super::*;

/// 13 S68: `profile.state` answers `settings_open` (a box's settings dialog has edits not
/// applied) and no longer `pane_open`; with nothing open it is false.
#[test]
fn profile_state_has_settings_open_and_no_pane_open() {
    let desk = desk();
    let state = desk.ok("profile.state", json!({}));
    assert_eq!(state["settings_open"], false, "{state}");
    assert!(state.get("pane_open").is_none(), "{state}");
}

/// 13 S185, 16 S305: importing a profile in the old layout answers `failed` with exactly the
/// sentence; nothing is added and nothing opens.
#[test]
fn profile_import_of_an_old_file_answers_failed_with_the_sentence() {
    let desk = desk();
    let path = desk.dir.0.join("old.xml");
    std::fs::write(
        &path,
        include_str!("../../../../core/src/converter/testdata/raw_xml_v16.xml"),
    )
    .unwrap();
    let before = desk.xml();
    let answer = desk.call(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(answer["ok"], false, "{answer}");
    assert_eq!(answer["code"], "failed", "{answer}");
    assert_eq!(
        answer["error"], "This file uses the old layout. Update it to open it.",
        "{answer}"
    );
    assert_eq!(desk.xml(), before, "nothing was added");
}
