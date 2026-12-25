// SPDX-License-Identifier: GPL-3.0-only

//! Box lines that wrap (16 S371; to-do 272 L24 a, the user: "approved"): a line too long for its
//! box goes onto a second row and the box is as tall as its rows, every box keeping one width.
//! Only the screen can measure text, so the QML measures each box's lines at the chosen Text
//! Sizes (`flow_values.js` `neededRows`) and the canvas tells the editor the rows a box needs
//! where they differ from the chart's (`flowEditor.measuredRows`). The editor keeps them by box
//! (or start) id and makes the chart again; the layout then takes each box's height from them
//! (`box_lines.rs` `rows_of`), so the rows below keep clear and the points stay attached. They are
//! the window's view state: nothing goes in the profile, no Undo step, no History line.

use std::collections::HashMap;

use serde_json::Value;

use super::FlowEditor;

/// The rows each box's lines need as the screen last measured them, by box or start id.
pub type Wraps = HashMap<String, usize>;

impl FlowEditor {
    /// `flowEditor.measuredRows(json)`: `{"<box or start id>": rows, ...}`, the rows each named
    /// box's lines take under its title once wrapped. A change makes the chart again; the same
    /// rows again change nothing. "" when taken, else why not.
    pub fn measured_rows(&mut self, json: &str) -> String {
        let Ok(Value::Object(told)) = serde_json::from_str::<Value>(json) else {
            return self.refuse("The measured rows aren't a JSON object.".to_owned());
        };
        let mut changed = false;
        for (id, rows) in told {
            let Some(rows) = rows.as_u64().and_then(|n| usize::try_from(n).ok()) else {
                continue;
            };
            if self.wraps.insert(id, rows) != Some(rows) {
                changed = true;
            }
        }
        if changed {
            self.refresh();
        }
        String::new()
    }

    /// The rows the screen measured (the chart's read, `known`).
    pub(super) fn wraps(&self) -> Wraps {
        self.wraps.clone()
    }
}
