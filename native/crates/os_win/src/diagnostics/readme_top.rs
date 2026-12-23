// SPDX-License-Identifier: GPL-3.0-only

//! README.txt with the person's own description at the top (01 S253).

use crate::diag_readme;

/// The heading over the description (the dialog's box has the same words).
pub const DESCRIPTION_HEADING: &str = "Please describe your issue here";

/// README.txt: the description under [`DESCRIPTION_HEADING`] first (nothing when it is empty),
/// then what [`diag_readme::build`] writes (the doctor's list, the zip's facts, the contents).
pub fn readme(
    made: &str,
    description: &str,
    doctor: Option<&str>,
    profile_included: bool,
    contents: &[(String, u64)],
    dumps: &[(String, u64)],
) -> String {
    let body = diag_readme::build(made, doctor, profile_included, contents, dumps);
    let text = description.trim();
    if text.is_empty() {
        return body;
    }
    format!(
        "{DESCRIPTION_HEADING}\n{}\n\n{body}",
        text.replace("\r\n", "\n")
    )
}
