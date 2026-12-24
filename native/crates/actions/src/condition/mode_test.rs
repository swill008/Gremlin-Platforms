// SPDX-License-Identifier: GPL-3.0-only

//! The Condition's test **current mode is …** (16 S41-S46; 05 S195): one mode or several, true when
//! the mode the program is in when the Condition runs is any of them. It is one more `<condition>`
//! of the Condition, joined with the others by its All / Any:
//!
//! ```xml
//! <condition>
//!     <property type="string"><name>condition-type</name><value>current_mode</value></property>
//!     <modes><mode>Default</mode><mode>Combat</mode></modes>
//! </condition>
//! ```

use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::property_text;

/// The `condition-type` of the mode test.
pub const CURRENT_MODE: &str = "current_mode";

/// The chart's label of a Condition's false point when its tests are all mode tests (16 S46).
pub const ANY_OTHER_MODE: &str = "any other mode";

/// True for a `<condition>` that tests the current mode.
pub fn is_mode_test(test: &Element) -> bool {
    test.tag == "condition"
        && property_text(test, "condition-type").as_deref() == Some(CURRENT_MODE)
}

/// The modes a mode test lists, in file order; an empty `<mode>` names none.
pub fn modes_of(test: &Element) -> Vec<String> {
    test.child("modes")
        .map(|modes| {
            modes
                .elements()
                .filter(|e| e.tag == "mode")
                .filter_map(Element::text)
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The modes a Condition box's settings name: those of every **current mode is …** test in it,
/// trimmed, each once, in file order (the registry's `modes`, 16 S91; 04 S46).
pub fn modes_named(action: &Element) -> Vec<String> {
    let mut tests = Vec::new();
    super::conditions(action, &mut tests);
    let mut out: Vec<String> = Vec::new();
    for test in tests.into_iter().filter(|t| is_mode_test(t)) {
        for mode in modes_of(test) {
            let mode = mode.trim().to_owned();
            if !mode.is_empty() && !out.contains(&mode) {
                out.push(mode);
            }
        }
    }
    out
}

/// The label a Condition's point has on the chart in place of its own name: **any other mode** for
/// the false point of a Condition whose every test is a mode test (16 S46, S76). None: the point's
/// plain label, as for a Condition that joins a mode test with other tests.
pub fn point_label(action: &Element, point: &str) -> Option<String> {
    if action.attribute("type") != Some("condition") || point != super::FALSE {
        return None;
    }
    let mut tests = Vec::new();
    super::conditions(action, &mut tests);
    let only_modes = !tests.is_empty() && tests.iter().all(|t| is_mode_test(t));
    only_modes.then(|| ANY_OTHER_MODE.to_owned())
}

/// A mode test as the Run reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModeTest {
    modes: Vec<String>,
}

impl ModeTest {
    pub(crate) fn from_element(test: &Element) -> Self {
        Self {
            modes: modes_of(test),
        }
    }

    /// Only the mode the program is in counts (16 S42): a mode that inherits a listed mode is not
    /// that mode, so a test lists every mode of a family it means. It reads no input (06 S46).
    pub(crate) fn holds(&self, current_mode: &str) -> bool {
        self.modes.iter().any(|m| m == current_mode)
    }
}

#[cfg(test)]
mod tests;
