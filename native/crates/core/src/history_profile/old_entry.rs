// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): an entry saved before the Binding Flow Editor is kept as it was saved on disk
//! and read as if it had been saved in the new layout (16 S302; 08 S30, S145, S146). The one
//! converter does it, in memory; nothing here writes the entry.

use crate::converter;
use crate::profile_model::InputSnapshot;
use crate::profile_xml::{is_old_layout, parse_element};

/// ONE-TIME (OT-8): the entry's input or one of its boxes has the old shape (16 S279).
pub fn is_old_snapshot(input: &str, actions: &[String]) -> bool {
    std::iter::once(input)
        .chain(actions.iter().map(String::as_str))
        .any(|text| parse_element(text).is_ok_and(|root| is_old_layout(&root)))
}

/// ONE-TIME (OT-8): the input's snapshot in the new layout; one already in it comes back as it is.
pub fn snapshot_in_new_layout(snapshot: &InputSnapshot) -> Result<InputSnapshot, String> {
    if !is_old_snapshot(&snapshot.input, &snapshot.actions) {
        return Ok(snapshot.clone());
    }
    // Ids made from the entry, so it reads the same way each time (box review E-16).
    let seed = format!("{}\n{}", snapshot.input, snapshot.actions.join("\n"));
    converter::convert_snapshot(snapshot, &mut converter::ids_from(&seed))
        .map_err(|e| e.to_string())
}

/// ONE-TIME (OT-8): an entry's input text and box texts, in the new layout.
pub fn in_new_layout(input: &str, actions: &[String]) -> Result<(String, Vec<String>), String> {
    let snapshot = InputSnapshot {
        input: input.to_owned(),
        actions: actions.to_vec(),
    };
    let new = snapshot_in_new_layout(&snapshot)?;
    Ok((new.input, new.actions))
}

/// ONE-TIME (OT-8): a whole profile's text in the new layout (a restore writes this copy, the
/// profile diff reads it); a profile already in it comes back as it is.
pub fn profile_in_new_layout(text: &str) -> Result<String, String> {
    if !converter::is_old_layout_profile(text) {
        return Ok(text.to_owned());
    }
    converter::convert_profile_text(text, &mut converter::ids_from(text))
        .map(|converted| converted.text)
        .map_err(|e| e.to_string())
}
