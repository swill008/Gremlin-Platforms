// SPDX-License-Identifier: GPL-3.0-only

//! The Library's settings (S36).

use super::*;

impl Library {
    // ---- settings (S36) ----

    /// `settings()`: the number of autosaves kept and what Copy and Swap tick.
    pub fn settings(&self) -> Settings {
        let doc = self.read();
        let stored = doc.get("settings").and_then(Value::as_object);
        let keep = stored
            .and_then(|s| s.get("keep"))
            .map_or(Some(DEFAULT_KEEP), py_int)
            .map_or(DEFAULT_KEEP, |k| k.max(1));
        let parts = match stored.and_then(|s| s.get("default_parts")) {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(Value::as_str)
                .filter(|p| PARTS.contains(p))
                .map(str::to_owned)
                .collect(),
            _ => DEFAULT_PARTS.iter().map(|p| (*p).to_owned()).collect(),
        };
        Settings {
            keep,
            default_parts: parts,
        }
    }

    /// `set_settings` for keep and default_parts (the folder move is the
    /// caller's). The autosaves the new limit drops are taken out of the
    /// list and, once it is written, their files are removed too (S19).
    pub fn set_settings(&self, keep: Option<i64>, default_parts: Option<&[String]>) -> LibResult {
        let title = "Changed the Device Library's settings";
        let mut removed = Vec::new();
        let out = self.changing(title, false, || {
            match self.editing(|doc| {
                if !doc.get("settings").is_some_and(Value::is_object) {
                    doc.insert("settings".into(), json!({}));
                }
                if let Some(Value::Object(s)) = doc.get_mut("settings") {
                    if let Some(k) = keep {
                        s.insert("keep".into(), json!(k.max(1)));
                    }
                    if let Some(p) = default_parts {
                        let kept: Vec<&str> = PARTS
                            .iter()
                            .copied()
                            .filter(|x| p.iter().any(|y| y == x))
                            .collect();
                        s.insert("default_parts".into(), json!(kept));
                    }
                }
                Ok(self.apply_limits(doc, None))
            }) {
                Ok(gone) => {
                    removed = gone;
                    LibResult {
                        titles: vec![title.to_owned()],
                        ..LibResult::good()
                    }
                }
                Err(e) => LibResult::bad(e),
            }
        });
        // Only once the list without them is written (S19); outside the change's entry, as
        // Python removed them after its `_editing` block.
        self.remove_files(&removed);
        out
    }
}
