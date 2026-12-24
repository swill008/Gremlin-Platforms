// SPDX-License-Identifier: GPL-3.0-only

//! `profile.state`'s `settings_open` and `profile.import` of a file in the old layout (13 S68,
//! S185; 16 S305), over the desk of `tests.rs` through the control API's own dispatch. Every test
//! fails on the old code: the key was `pane_open`, and an old file came back as "couldn't be read:
//! <reason>".

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use super::profile::per_device;
use super::tests::desk;
use super::*;
use gremlin_core::profile_model::InputSnapshot;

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

/// 16 S97: the controls of a device go in with ONE add, and a box two of them share is in that
/// add once, so the profile gets one box reached by both (one control at a time gave each its own
/// copy). Two devices stay two batches. Fails on the old code: `per_device` is new and the import
/// added each control alone.
#[test]
fn an_import_gives_a_device_one_add_with_the_shared_box_once() {
    use gremlin_core::event::InputType;
    let shared = r#"<action id="B1" type="map-to-keyboard"/>"#.to_owned();
    let only_second = r#"<action id="B2" type="map-to-keyboard"/>"#.to_owned();
    let item = |device: &str, id: i64, input: &str, actions: &[&String]| {
        (
            InputKey::new(device, InputType::JoystickButton, id, "Default"),
            InputSnapshot {
                input: input.to_owned(),
                actions: actions.iter().map(|a| (*a).clone()).collect(),
            },
            String::new(),
        )
    };
    let items = [
        item("AAAA", 1, "<input id=\"1\"/>", &[&shared]),
        item("BBBB", 1, "<input id=\"1\"/>", &[&shared]),
        item("aaaa", 2, "<input id=\"2\"/>", &[&shared, &only_second]),
    ];
    let take: Vec<&(InputKey, InputSnapshot, String)> = items.iter().collect();
    let batches = per_device(&take);
    assert_eq!(batches.len(), 2, "one batch per device");
    let first = &batches[0];
    assert_eq!(first.keys.len(), 2);
    assert_eq!(first.inputs.len(), 2);
    assert_eq!(
        first.actions,
        vec![shared.clone(), only_second],
        "the box both controls share is in the batch once"
    );
    assert_eq!(batches[1].actions, vec![shared]);
}

/// The open profile exported, its declaration replaced by `head` and `body` put before its root.
fn exported_with(desk: &super::tests::Desk, head: &str, body: &[u8]) -> std::path::PathBuf {
    let path = desk.dir.0.join("exported.xml");
    desk.ok(
        "profile.export",
        json!({"path": path.display().to_string()}),
    );
    let bytes = std::fs::read(&path).unwrap();
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let root = bytes.windows(8).position(|w| w == b"<profile").unwrap();
    let mut out = head.as_bytes().to_vec();
    out.extend_from_slice(body);
    out.extend_from_slice(&bytes[root..]);
    let import = desk.dir.0.join("import.xml");
    std::fs::write(&import, out).unwrap();
    import
}

/// 04 (new encoding statement, answer 13 a): the API's import reads through the one decoder, so
/// a declared encoding the program can't read answers `failed`, naming it. Fails on the old
/// code: the file was read as UTF-8 and imported.
#[test]
fn profile_import_of_another_declared_encoding_answers_failed_naming_it() {
    let desk = desk();
    let path = exported_with(&desk, "<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>", b"");
    let answer = desk.call(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(answer["code"], "failed", "{answer}");
    let error = answer["error"].as_str().unwrap_or_default();
    assert!(error.contains("the encoding 'Shift_JIS'"), "{answer}");
}

/// Characters the read replaced are said in the import's answer (`load_warnings`), never
/// silently. Fails on the old code: the answer had no `load_warnings`.
#[test]
fn profile_import_says_the_characters_its_read_replaced() {
    let desk = desk();
    let path = exported_with(&desk, "<?xml version=\"1.0\"?>", b"<!-- caf\xE9 -->");
    let answer = desk.ok(
        "profile.import",
        json!({"path": path.display().to_string()}),
    );
    assert_eq!(
        answer["load_warnings"],
        json!([gremlin_core::error::CHARACTERS_REPLACED_SENTENCE]),
        "{answer}"
    );
}
