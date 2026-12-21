// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's detail pane: a row's facts, Copy as text, search for its target and why
//! Open can't go to its page.

use serde_json::{json, Map, Value};

use super::{target_text, Changes, SearchBackend, SearchWindow, WindowRow};

impl SearchWindow {
    /// `detail`: the row's fields, its binding text, the mode chain, its notes.
    pub fn detail(&self, be: &dyn SearchBackend, row: i64) -> Map<String, Value> {
        let Some(found) = self.found(row) else {
            return Map::new();
        };
        let mut info = self.plain(row);
        let mut lines = vec![found.text.clone()];
        lines.extend(found.targets.iter().map(|t| format!("\u{2192} {t}")));
        info.insert("bindingText".into(), json!(lines.join("\n")));
        info.insert("modeChain".into(), json!(Self::mode_chain(be, &found)));
        info.insert("notes".into(), json!(found.notes));
        info.insert("inheritedFrom".into(), json!(found.inherited_from));
        info
    }

    /// `_mode_chain`: the row's mode and the modes it inherits from (open profile only).
    fn mode_chain(be: &dyn SearchBackend, row: &WindowRow) -> Vec<String> {
        let mut chain = vec![row.mode.clone()];
        if row.source == "open" {
            chain.extend(be.parent_modes(&row.mode));
        }
        chain
    }

    /// `copyText`: a result as one line of text, also put on the clipboard.
    pub fn copy_text(&self, be: &dyn SearchBackend, row: i64) -> String {
        let Some(found) = self.found(row) else {
            return String::new();
        };
        let mut name = found.input_label.clone();
        if !found.custom_name.is_empty() {
            name = format!("{} ({})", found.custom_name, found.input_label);
        }
        let mut mode = found.mode.clone();
        if !found.inherited_from.is_empty() {
            mode = format!("{mode} (Inherited from {})", found.inherited_from);
        }
        let parts: Vec<&str> = [
            found.source_name.as_str(),
            found.device_name.as_str(),
            mode.as_str(),
            name.as_str(),
        ]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
        let mut line = parts.join(" \u{203a} ");
        if !found.text.is_empty() {
            line.push_str(&format!(": {}", found.text));
        }
        if !found.targets.is_empty() {
            line.push_str(&format!(" \u{2192} {}", found.targets.join(", ")));
        }
        let notes: Vec<&str> = found
            .notes
            .iter()
            .map(String::as_str)
            .filter(|n| !n.is_empty())
            .collect();
        if !notes.is_empty() {
            line.push_str(&format!(" \u{b7} Notes: {}", notes.join("; ")));
        }
        be.set_clipboard(&line);
        line
    }

    /// `searchForTarget`: search for every use of the row's first target.
    pub fn search_for_target(&mut self, be: &dyn SearchBackend, row: i64) -> Changes {
        let Some(found) = self.found(row) else {
            return Changes::default();
        };
        let text = target_text(&found, 0, be.labels());
        if text.is_empty() {
            return Changes::default();
        }
        self.search_for(be, &text)
    }

    /// `openMessage`: why Open can't go to the row's page ("" when it can): its device isn't
    /// plugged in and has no module here.
    pub fn open_message(&self, be: &dyn SearchBackend, row: i64) -> String {
        let Some(found) = self.found(row) else {
            return String::new();
        };
        if found.source == "library" || be.can_open(&found) {
            return String::new();
        }
        let mut name = found.device_name.clone();
        if let Some(given) = be.device_name(&found.device_guid) {
            if !given.is_empty() {
                name = given;
            }
        }
        format!(
            "{name} isn't plugged in, so its page can't open. Use Remove binding\u{2026} or \
             Change target\u{2026} here, or plug it in."
        )
    }
}
