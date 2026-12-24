// SPDX-License-Identifier: GPL-3.0-only

//! The window's open of a profile in another text encoding (04, new encoding statement; answer
//! 13 a), on the real path: File › Load Profile… through the real `BackendRules` over a real
//! `RustBackendLink`, the open profile in `ProfileHost`, what the user was shown read back.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;

use gremlin_core::error::CHARACTERS_REPLACED_SENTENCE;

use super::gripes1::{Window, LOAD_B};
use crate::log_capture::capture;

/// Profile B's XML with `head` (its declaration and anything before the root) in place of its
/// own declaration.
fn b_with(head: &[u8]) -> Vec<u8> {
    let root = LOAD_B.find("<profile").unwrap();
    let mut bytes = head.to_vec();
    bytes.extend_from_slice(&LOAD_B.as_bytes()[root..]);
    bytes
}

/// Bad UTF-8 opens, and the window's "Open Profile" notice says the shared sentence; the log
/// says it once. Fails on the old code: the sentence was logged twice (by the read and again
/// with the load warnings). The notice part passes there (F8 already showed it).
#[test]
fn replaced_characters_are_in_the_open_notice_and_logged_once() {
    let w = Window::new("enc-window-replaced");
    fs::write(
        &w.b_path,
        b_with(b"<?xml version=\"1.0\"?><!-- caf\xE9 -->"),
    )
    .unwrap();
    let lines = capture(|| w.load_profile(&w.b_path.clone()));
    let notice = format!("notice: Open Profile: {CHARACTERS_REPLACED_SENTENCE}");
    assert!(
        w.shown().iter().any(|s| s.starts_with(&notice)),
        "{:?}",
        w.shown()
    );
    let logged = lines
        .iter()
        .filter(|l| l.text.contains(CHARACTERS_REPLACED_SENTENCE))
        .count();
    assert_eq!(logged, 1, "{lines:?}");
}

/// A declared encoding the program can't read: the window's error names it in the refusal's
/// own sentence. Fails on the old code: the window showed the generic "This file can't be read."
#[test]
fn a_refused_encoding_is_named_in_the_window() {
    let w = Window::new("enc-window-refused");
    fs::write(
        &w.b_path,
        b_with(b"<?xml version=\"1.0\" encoding=\"Shift_JIS\"?>"),
    )
    .unwrap();
    w.load_profile(&w.b_path.clone());
    let said = "This profile says it is written in the encoding 'Shift_JIS', which this program \
                can't read. Save it as UTF-8, ISO-8859-1 or Windows-1252.";
    assert!(
        w.shown()
            .iter()
            .any(|s| s.starts_with("error:") && s.contains(said)),
        "{:?}",
        w.shown()
    );
}
