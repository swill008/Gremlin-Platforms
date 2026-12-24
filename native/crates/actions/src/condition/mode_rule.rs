// SPDX-License-Identifier: GPL-3.0-only

//! The mode test's unfinished rule (16 S44; 05 S66, S99, S195). `validity::condition_rule` calls it
//! for each mode test (3.4a): a test left with no mode, as when the last mode it named was deleted,
//! makes the Condition unfinished, so Save asks first and the Run leaves the whole Condition out.

use gremlin_core::profile_xml::Element;

use super::mode_test::{is_mode_test, modes_of};

/// The error of a mode test that lists no mode.
pub(crate) const NO_MODE: &str = "The current mode is … test has no mode chosen.";

/// One `current_mode` `<condition>`'s errors: none when it lists a mode.
pub(crate) fn finished(test: &Element) -> Vec<String> {
    if is_mode_test(test) && modes_of(test).is_empty() {
        vec![NO_MODE.to_owned()]
    } else {
        Vec::new()
    }
}
