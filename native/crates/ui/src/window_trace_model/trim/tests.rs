// SPDX-License-Identifier: GPL-3.0-only

use super::*;

fn trims(trim: &Trim, steps: &[(&str, bool)]) -> u32 {
    let mut calls = 0;
    for (what, released) in steps {
        match *what {
            "close" => trim.closed(),
            _ => trim.after_release(*released, &mut || calls += 1),
        }
    }
    calls
}

// 01 S232. Fails on the old code: no trim followed a close (the module did not exist).
#[test]
fn with_the_flag_one_trim_follows_the_release_a_close_asked_for() {
    let trim = Trim::new();
    trim.set(true);
    assert_eq!(trims(&trim, &[("close", true), ("release", true)]), 1);
}

// 01 S232: without the flag, none.
#[test]
fn without_the_flag_no_trim_is_made() {
    let trim = Trim::new();
    assert_eq!(trims(&trim, &[("close", true), ("release", true)]), 0);
}

// Only a release that follows a tool window's close; a page unload's release is not trimmed.
#[test]
fn a_release_nothing_closed_for_is_not_trimmed() {
    let trim = Trim::new();
    trim.set(true);
    assert_eq!(trims(&trim, &[("release", true)]), 0);
}

// Once per close, however many releases come after it.
#[test]
fn the_trim_is_made_once_per_close() {
    let trim = Trim::new();
    trim.set(true);
    let steps = [("close", true), ("release", true), ("release", true)];
    assert_eq!(trims(&trim, &steps), 1);
}

// A skipped release (no engine, or the program closing) gives the close up.
#[test]
fn a_skipped_release_makes_no_trim_and_forgets_the_close() {
    let trim = Trim::new();
    trim.set(true);
    let steps = [("close", true), ("release", false), ("release", true)];
    assert_eq!(trims(&trim, &steps), 0);
}

// Off means off: a close while off waits for nothing, even if the flag comes on later.
#[test]
fn a_close_while_off_is_not_remembered() {
    let trim = Trim::new();
    trim.closed();
    trim.set(true);
    assert_eq!(trims(&trim, &[("release", true)]), 0);
}
