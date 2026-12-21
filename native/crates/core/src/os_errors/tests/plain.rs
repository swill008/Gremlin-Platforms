// SPDX-License-Identifier: GPL-3.0-only
//! The plain words for a file error.

use std::io;
use std::path::Path;

use crate::os_errors::*;

#[test]
fn every_mapped_code_has_its_plain_words() {
    let cases: [(&[i32], &str); 10] = [
        (&[2, 3], "it isn't there"),
        (
            &[5, 1314],
            "access was refused (read-only, or the program isn't allowed to write there)",
        ),
        (&[32, 33], "another program has it open"),
        (&[39, 112], "the disk is full"),
        (&[19], "the disk is write-protected"),
        (&[183, 80], "it already exists"),
        (&[145], "the folder isn't empty"),
        (&[123, 161], "the name isn't valid"),
        (&[206], "the path is too long"),
        (&[21, 15], "the drive isn't ready"),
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
