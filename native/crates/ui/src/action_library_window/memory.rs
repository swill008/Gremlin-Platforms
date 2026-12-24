// SPDX-License-Identifier: GPL-3.0-only

//! What the window remembers (01 S262; 16 S155; B-Q4 a): **Show** and **Level** in the program's
//! settings, in the setting Search keeps its filters in (`tool-rows`, `global/internal`), under
//! the name `action-library`: `{"show": "flows", "level": "simple"}`. **Find** and **Fits** are
//! never kept: Find starts empty, Fits starts as the editor's shown control's kind, else any
//! control. No new settings key.

use serde_json::{json, Value};

use super::rows::{FitsFilter, LevelFilter, ShowFilter};
use crate::window_placement::{save_tool_row_state, tool_row_state, Store};

/// The window's entry in `tool-rows`.
pub const NAME: &str = "action-library";

/// Show and Level as the window was left (unknown or missing words: All, Any).
pub fn load(store: &dyn Store) -> (ShowFilter, LevelFilter) {
    let state: Value = serde_json::from_str(&tool_row_state(store, NAME)).unwrap_or(Value::Null);
    let word = |key: &str| state.get(key).and_then(Value::as_str).unwrap_or_default();
    (
        ShowFilter::of_word(word("show")).unwrap_or_default(),
        LevelFilter::of_word(word("level")).unwrap_or_default(),
    )
}

/// Keeps Show and Level (nothing else).
pub fn save(store: &dyn Store, show: ShowFilter, level: LevelFilter) {
    let state = json!({"show": show.word(), "level": level.word()});
    save_tool_row_state(store, NAME, &state.to_string());
}

/// Fits at open (16 S155): the editor's shown control's kind (its `control_input`: "button",
/// "axis", "hat"), else any control ("", a key, no editor).
pub fn fits_at_open(control_input: &str) -> FitsFilter {
    FitsFilter::of_word(control_input).unwrap_or_default()
}
