// SPDX-License-Identifier: GPL-3.0-only
//! The tables stay sorted, as the binary-search lookups need.

use crate::os_errors::errno::{ERRNO_CLASS, ERRNO_TEXT};
use crate::os_errors::win_errno_high::WIN_TO_ERRNO_HIGH;
use crate::os_errors::win_errno_low::WIN_TO_ERRNO_LOW;

#[test]
fn the_tables_are_sorted_for_the_lookups() {
    assert!(WIN_TO_ERRNO_LOW.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(WIN_TO_ERRNO_HIGH.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(WIN_TO_ERRNO_LOW.iter().all(|r| r.0 < 11000));
    assert!(WIN_TO_ERRNO_HIGH.iter().all(|r| r.0 >= 11000));
    assert!(ERRNO_TEXT.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(ERRNO_CLASS.windows(2).all(|w| w[0].0 < w[1].0));
}
