// SPDX-License-Identifier: GPL-3.0-only

//! The one cleaning step of the naming rule (spec 02 S151): a name loses the white space at
//! its ends and runs of white space inside it become one space. Case is kept; the helpers that
//! compare names call this and then lower-case.
//!
//! Callers today: device history (`Seen::of`), `binding_edit::device_name`, the History line
//! text (`history::describe`), the internal-input lookup (`device_class::input_by_name`), and
//! the Device Library, fingerprint and module-file name comparisons. The places not yet moved
//! are listed in 02 S151. `test/unit/test_naming_rule.py` fails when another copy of the
//! squeeze appears in a file that owns a name.

/// The name with its ends trimmed and runs of white space squeezed to one space, case kept
/// (`str.split()` splits on Unicode white space, as `char::is_whitespace` does).
pub fn clean(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `clean`, lower-cased: the text names are compared by (fingerprint keys, Device Library
/// lookups).
pub(crate) fn clean_lower(name: &str) -> String {
    clean(name).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{clean, clean_lower};

    #[test]
    fn trims_and_squeezes_keeping_case() {
        assert_eq!(clean(" VKBsim Gladiator EVO R  "), "VKBsim Gladiator EVO R");
        assert_eq!(
            clean(" VKBSim NXT  SEM THQ FSM.GA "),
            "VKBSim NXT SEM THQ FSM.GA"
        );
        assert_eq!(clean("\tA \u{a0}\n B"), "A B");
        assert_eq!(clean("   "), "");
    }

    #[test]
    fn clean_lower_cleans_then_lower_cases() {
        assert_eq!(clean_lower(" VKB  Stick "), "vkb stick");
    }
}
