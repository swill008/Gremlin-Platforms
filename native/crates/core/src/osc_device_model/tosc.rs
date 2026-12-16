// SPDX-License-Identifier: GPL-3.0-only

//! The model's TouchOSC import (Python `gremlin/ui/osc_device_model.py` `touchosc_rows`,
//! `touchosc_preview`, `import_touchosc` and the slots `previewTouchOsc`, `importTouchOsc`,
//! 09 S162): the reader's rows ([`crate::osc_tosc`]) shown as a ticked list, then added
//! through `add_input` like Import's lines.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::{add_input_in, find_duplicate, normalize_settings, uid_text, OscDevice};
use crate::module_pictures::local_path;
use crate::osc_rows::OscRow;
use crate::osc_tosc::{self, ToscRow};
use crate::trace::{OscArea, OscOpts, Tracer};

/// What the window shows for each mode (`_KIND_TEXT`).
fn kind_text(mode: &str) -> String {
    match mode {
        "axis" => "Axis".to_owned(),
        "button" => "Button".to_owned(),
        "change" => "Change".to_owned(),
        "encoder" => "Encoder".to_owned(),
        other => {
            let mut chars = other.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
            })
        }
    }
}

fn setup(tracer: &Tracer, text: &str, blocked: bool) {
    tracer.osc(
        OscArea::Setup,
        text,
        OscOpts {
            blocked,
            ..OscOpts::default()
        },
    );
}

/// `touchosc_rows(path_or_url)`: (rows, skipped notes, error) for a TouchOSC layout file. A
/// refused file is shown in the window, with one log line and no traceback (E7).
pub fn touchosc_rows(tracer: &Tracer, path_or_url: &str) -> (Vec<ToscRow>, Vec<String>, String) {
    let path = local_path(path_or_url);
    let shown = path.to_string_lossy().into_owned();
    match osc_tosc::parse(Path::new(&path)) {
        Err(refused) => {
            let why = refused.to_string();
            log::warn!(target: "system", "TouchOSC file {shown} refused: {why}");
            #[cfg(test)]
            crate::error::LOGGED.with(|l| {
                l.borrow_mut()
                    .push(format!("WARNING: TouchOSC file {shown} refused: {why}"));
            });
            setup(tracer, &format!("TouchOSC {shown} refused: {why}"), true);
            (Vec::new(), Vec::new(), why)
        }
        Ok((rows, skipped)) => {
            for note in &skipped {
                let text = note.strip_suffix(", skipped").unwrap_or(note);
                setup(tracer, &format!("TouchOSC skipped {text}"), false);
            }
            setup(
                tracer,
                &format!(
                    "TouchOSC {shown}: {} inputs, {} skipped",
                    rows.len(),
                    skipped.len()
                ),
                false,
            );
            (rows, skipped, String::new())
        }
    }
}

impl OscDevice {
    /// `touchosc_preview(path_or_url)`: the list shown before adding, each row ticked unless
    /// an input already answers it.
    pub fn touchosc_preview(&self, path_or_url: &str) -> Value {
        let (rows, skipped, error) = touchosc_rows(&self.tracer, path_or_url);
        let shown: Vec<Value> = self.with_rows(|owned| {
            rows.iter()
                .enumerate()
                .map(|(index, row)| {
                    let fields = normalize_settings(&row.to_json());
                    let exists = find_duplicate(owned, &row.address, &fields, "").is_some();
                    let mode = fields
                        .get("mode")
                        .and_then(Value::as_str)
                        .unwrap_or("button")
                        .to_owned();
                    json!({
                        "index": index,
                        "address": row.address,
                        "label": row.label,
                        "mode": mode,
                        "kindText": kind_text(&mode),
                        "exists": exists,
                        "ticked": !exists,
                    })
                })
                .collect()
        });
        let count = shown.len();
        json!({"error": error, "rows": shown, "skipped": skipped, "count": count})
    }

    /// `import_touchosc(path_or_url, chosen)`: adds the chosen preview rows through the
    /// Import path (`add_input`); existing ones are skipped. "Added N, skipped M" plus notes.
    pub fn import_touchosc(&self, path_or_url: &str, chosen: &[i64]) -> (Vec<OscRow>, String) {
        let (rows, skipped_notes, error) = touchosc_rows(&self.tracer, path_or_url);
        if !error.is_empty() {
            return (Vec::new(), error);
        }
        let mut wanted: Vec<usize> = chosen
            .iter()
            .filter(|i| **i >= 0 && (**i as usize) < rows.len())
            .map(|i| *i as usize)
            .collect();
        wanted.sort_unstable();
        wanted.dedup();
        let mut added: Vec<OscRow> = Vec::new();
        let mut skipped = 0;
        let mut notes: Vec<String> = Vec::new();
        self.with_rows(|owned| {
            for index in wanted {
                let mut settings: Map<String, Value> = rows[index].to_json();
                settings.remove("label");
                let (row, why) = add_input_in(owned, &self.tracer, &settings);
                match row {
                    Some(row) if why.is_empty() => added.push(row),
                    _ => {
                        skipped += 1;
                        notes.push(format!("{}: {why}", rows[index].label));
                    }
                }
            }
        });
        // Gripe 101: the count includes the layout's controls left out (a label, a control
        // that sends no OSC), so it never says "skipped 0" above a list of skipped lines.
        let skipped = skipped + skipped_notes.len();
        let mut lines = vec![format!("Added {}, skipped {skipped}", added.len())];
        lines.extend(notes);
        lines.extend(skipped_notes);
        (added, lines.join("\n"))
    }

    /// The slot `importTouchOsc(path, chosen)`: adds the ticked rows as Import does, one page
    /// Undo step; the answer text and the input to select (the last one added).
    pub fn import_touchosc_inputs(
        &self,
        path_or_url: &str,
        chosen: &[i64],
    ) -> (String, Option<String>) {
        let (added, result) = self.import_touchosc(path_or_url, chosen);
        let Some(last) = added.last() else {
            return (result, None);
        };
        let label = if added.len() == 1 {
            format!("Import {}", added[0].label)
        } else {
            "Import TouchOSC Layout".to_owned()
        };
        self.announce(&label);
        (result, Some(uid_text(last)))
    }
}
