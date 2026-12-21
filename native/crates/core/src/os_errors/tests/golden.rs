// SPDX-License-Identifier: GPL-3.0-only
//! Every code of the golden: the old program's words against ours.

use std::io;

use crate::os_errors::*;

const GOLDEN: &str = include_str!("../../../tests/testdata/os_errors_expected.json");

/// Every code of the golden: the old program's text, errno and class, and `str()` of the error
/// in both styles, as the Library's `os_error_text` words them.
#[test]
fn every_code_reads_as_python_words_it() {
    let rows: Vec<serde_json::Value> = serde_json::from_str(GOLDEN).unwrap();
    assert!(rows.len() > 1400);
    let mut bad = Vec::new();
    let mut no_text = 0;
    for row in &rows {
        let code = row[0].as_i64().unwrap() as i32;
        let error = io::Error::from_raw_os_error(code);
        let path = "p\\'q";
        let got = (
            win_message(code),
            i64::from(win_errno(code)),
            os_error_class(&error).to_owned(),
            os_error_text(&error, path, OsStyle::WinError),
            os_error_text(&error, path, OsStyle::Errno),
        );
        let want = (
            row[1].as_str().unwrap().to_owned(),
            row[2].as_i64().unwrap(),
            row[3].as_str().unwrap().to_owned(),
            row[4].as_str().unwrap().to_owned(),
            row[5].as_str().unwrap().to_owned(),
        );
        // The golden came from a PC whose Windows has message text for every code. A machine
        // lacking the text for a code (a CI runner) gives "Windows Error 0x.." where the old
        // program's table has words; there the text cannot match, so only errno and class are
        // checked.
        let want_text = want.0.clone();
        let machine_lacks_text = got.0 == format!("Windows Error 0x{code:x}") && want_text != got.0;
        let same = if machine_lacks_text {
            no_text += 1;
            (got.1, &got.2) == (want.1, &want.2)
        } else {
            got == want
        };
        if !same {
            bad.push(format!("{code}\n  Python {want:?}\n  Rust   {got:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} differ, first:\n{}",
        bad.len(),
        rows.len(),
        bad.iter().take(6).cloned().collect::<Vec<_>>().join("\n")
    );

    // Most codes must still be compared in full, whatever the machine lacks.
    assert!(
        no_text < rows.len() / 2,
        "{no_text} codes lack machine text"
    );
}
