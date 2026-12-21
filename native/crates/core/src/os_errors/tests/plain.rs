// SPDX-License-Identifier: GPL-3.0-only
//! The plain words for a file error.

use std::io;
use std::path::Path;

use crate::os_errors::*;

#[test]
fn every_mapped_code_has_its_plain_words() {
    let cases: [(&[i32], &str); 12] = [
        (&[2, 3], "it isn't there"),
        (
            &[5],
            "access was refused, because it's read-only or the program isn't allowed to write there",
        ),
        (&[1314], "the program doesn't have the right to do that"),
        (&[32, 33], "another program has it open"),
        (&[39, 112], "the disk is full"),
        (&[19], "the disk is write-protected"),
        (&[183, 80], "it already exists"),
        (&[145], "the folder isn't empty"),
        (&[123, 161], "the name isn't valid"),
        (&[206], "the path is too long"),
        (&[21], "the drive isn't ready"),
        (&[15], "the drive isn't there"),
    ];
    for (codes, words) in cases {
        for &code in codes {
            let e = io::Error::from_raw_os_error(code);
            assert_eq!(plain_reason(&e), words, "code {code}");
        }
    }
}

#[test]
fn another_code_is_windows_own_message_lowercased_without_a_full_stop() {
    // 1: "Incorrect function." on every Windows language that has it in English.
    let e = io::Error::from_raw_os_error(1);
    let expected = {
        let m = win_message(1);
        let mut c = m.chars();
        c.next()
            .unwrap()
            .to_lowercase()
            .chain(c)
            .collect::<String>()
    };
    assert_eq!(plain_reason(&e), expected);
    assert!(!plain_reason(&e).ends_with('.'));
    assert!(plain_reason(&e).chars().next().unwrap().is_lowercase());
}

#[test]
fn an_error_without_a_code_is_its_own_text() {
    let e = io::Error::other("nothing here");
    assert_eq!(plain_reason(&e), "nothing here");
}

#[test]
fn a_file_problem_names_the_file_only() {
    let e = io::Error::from_raw_os_error(32);
    let path = Path::new(r"C:\Users\someone\modules\module.json");
    assert_eq!(
        plain_file_problem("The module file couldn't be deleted", &e, path),
        "The module file couldn't be deleted: another program has it open (module.json)."
    );
}

#[test]
fn the_codes_that_were_once_joined_read_differently() {
    let words = |c| plain_reason(&io::Error::from_raw_os_error(c)).into_owned();
    assert_ne!(words(15), words(21));
    assert_ne!(words(1314), words(5));
}

#[test]
fn a_code_windows_has_no_text_for_keeps_its_capital() {
    let e = io::Error::from_raw_os_error(0x7fff_0000);
    assert!(
        plain_reason(&e).starts_with("Windows Error 0x"),
        "{}",
        plain_reason(&e)
    );
}

#[test]
fn a_named_reason_is_reason_and_file_name() {
    let e = io::Error::from_raw_os_error(2);
    assert_eq!(
        plain_reason_named(&e, Path::new(r"C:\a\b\x.json")),
        "it isn't there (x.json)"
    );
}

#[test]
fn an_hresult_over_i32_max_keeps_windows_words_not_success() {
    // ERROR_CANCELLED as an HRESULT (0x800704C7): the old `i32::try_from(code).unwrap_or(0)`
    // turned it into code 0, "the operation completed successfully".
    let text = plain_reason_code(0x8007_04C7);
    assert!(
        !text.to_lowercase().contains("completed successfully"),
        "{text}"
    );
    assert!(!text.is_empty());
}

#[test]
fn a_carried_file_error_is_its_plain_reason_and_anything_else_its_own_text() {
    use crate::error::{ErrorText, GremlinError};
    let refused = GremlinError::Io {
        context: r"[WinError 5] Access is denied: 'C:\x\module.json.tmp'".into(),
        source: io::Error::from_raw_os_error(5),
    };
    assert_eq!(
        plain_error_reason(&refused),
        "access was refused, because it's read-only or the program isn't allowed to write there"
    );
    // UNLOGGED: a test text, not a made error.
    let other = GremlinError::Gremlin(ErrorText::unlogged("write failed"));
    assert_eq!(plain_error_reason(&other), "write failed");
}
