// SPDX-License-Identifier: GPL-3.0-only

//! The PATH line's time words (01 S225, 16 S112).

use super::super::{BindingReason, ClaimStep, PathRecord, Reason};
use crate::wiring::BindingId;

/// A press of button 1 that ran in `total` microseconds.
fn press(total: u64) -> PathRecord {
    PathRecord {
        device: "dev".to_owned(),
        device_name: "Stick".to_owned(),
        control: "button 1".to_owned(),
        raw: 1.0,
        claim: ClaimStep::Free,
        mode: "Default".to_owned(),
        bindings: vec![BindingReason {
            binding: BindingId {
                device: "dev".to_owned(),
                control: "button 1".to_owned(),
                mode: "Default".to_owned(),
                n: 1,
            },
            ran: true,
            why: Reason::Ran,
        }],
        steps: Vec::new(),
        round: None,
        actions: Vec::new(),
        outputs: Vec::new(),
        steps_us: vec![("total".to_owned(), total)],
    }
}

/// 16 S112 with 01 S225 (CHECK-PF-TEXT nit 7): Trace's Path row writes the whole time with the
/// editor's status bar's precision, so one quick event reads the same in both: three decimals
/// under 0.01 ms, two above. Fails on the old code: the Path row read "0.00 ms" where the
/// status bar read "0.004 ms".
#[test]
fn the_path_row_writes_a_quick_events_time_as_the_status_bar_does() {
    let line = press(4).line_text();
    assert!(line.ends_with(" · 0.004 ms"), "{line}");
    let line = press(60).line_text();
    assert!(line.ends_with(" · 0.06 ms"), "{line}");
    let line = press(0).line_text();
    assert!(line.ends_with(" · 0.00 ms"), "{line}");
}
