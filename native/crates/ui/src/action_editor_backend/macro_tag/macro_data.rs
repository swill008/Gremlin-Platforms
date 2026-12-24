// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the macro's own settings read from its element, list places and the commit of
//! edits.

use super::*;

// ---- the macro's own settings ----------------------------------------------------------------

pub(super) struct MacroData {
    pub(super) repeat_mode: &'static str,
    pub(super) count: i64,
    pub(super) delay: f64,
    pub(super) exclusive: bool,
    pub(super) preemptive: bool,
}

pub(super) fn profile_error(text: String) -> EditorError {
    EditorError::ProfileData(text)
}

pub(super) fn read_macro(action: &Element) -> Result<MacroData, EditorError> {
    let exclusive = bool_prop(action, "is-exclusive").map_err(profile_error)?;
    let preemptive = match first_property(action, "is-preemptive") {
        None => false,
        Some(_) => bool_prop(action, "is-preemptive").map_err(profile_error)?,
    };
    let text = text_prop(action, "repeat-mode", "string").map_err(profile_error)?;
    let repeat_mode = match gremlin_core::pytext::lower(&text).as_str() {
        "single" => "Single",
        "count" => "Count",
        "toggle" => "Toggle",
        "hold" => "Hold",
        _ => return Err(gremlin_error(&format!("Invalid macro repeat mode: {text}"))),
    };
    Ok(MacroData {
        repeat_mode,
        count: int_prop(action, "repeat-count").map_err(profile_error)?,
        delay: float_prop(action, "repeat-delay").map_err(profile_error)?,
        exclusive,
        preemptive,
    })
}

/// The list place an insert at `row` takes.
pub(super) fn insert_place(row: i64, len: usize) -> usize {
    let len = i64::try_from(len).unwrap_or(i64::MAX);
    let at = if row < 0 {
        (len + row).max(0)
    } else {
        row.min(len)
    };
    usize::try_from(at).unwrap_or(0)
}

/// A list index (negative counts from the end); None when out of range.
pub(super) fn index_of(row: i64, len: usize) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let at = if row < 0 { len + row } else { row };
    (0..len)
        .contains(&at)
        .then(|| usize::try_from(at).unwrap_or(0))
}

/// Applies the edits: the change to the draft's settings, and the edit count (`_pad`: at
/// least `total` edits, and one for a change).
pub(super) fn commit(
    cx: &CallCx<'_>,
    total: usize,
    change: Option<Change<'_>>,
) -> Result<(), EditorError> {
    let mut count = total;
    if let Some(change) = change {
        cx.write_settings(|_, a| {
            change(a);
            Ok(())
        })?;
        count = count.max(1);
    }
    if count > 0 {
        cx.backend.with_profile(|m| {
            for _ in 0..count {
                m.note_edit();
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// A change to the macro's element.
pub(super) type Change<'a> = Box<dyn FnOnce(&mut Element) + 'a>;

/// The step the key names: its place in the list or a step taken out.
pub(super) enum Place {
    At(usize),
    Gone,
}
