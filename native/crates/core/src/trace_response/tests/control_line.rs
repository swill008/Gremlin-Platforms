// SPDX-License-Identifier: GPL-3.0-only

//! A RESPONSE line with its own control column (01 S229, contract 2.2).

use super::*;
use crate::trace_response::Part;

/// Fails on the old code: `response_control_line` did not exist (does not compile there); the
/// only RESPONSE lines had the control "Response Times".
#[test]
fn a_control_line_has_the_window_in_the_control_column_and_needs_its_part() {
    let (t, _clock) = traced();
    t.set_response_all(false);
    t.response_control_line(Part::CallsPerWindowOpen, "Options", "opened in 8 ms");
    assert!(t.lines().iter().all(|l| l.point != "RESPONSE"));
    t.set_response(Part::CallsPerWindowOpen, true);
    t.response_control_line(Part::CallsPerWindowOpen, "Options", "opened in 8 ms");
    let got: Vec<_> = t
        .lines()
        .into_iter()
        .filter(|l| l.point == "RESPONSE")
        .map(|l| (l.control, l.detail))
        .collect();
    assert_eq!(got, [("Options".to_owned(), "opened in 8 ms".to_owned())]);
}
