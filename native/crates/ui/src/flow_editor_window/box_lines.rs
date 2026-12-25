// SPDX-License-Identifier: GPL-3.0-only

//! A box's lines and height in chart_json (16 S67, S324; contract 3.5; ruling 3): the one place
//! a box's `"lines"`, `"values"` and `"h"` are made, for an action box from
//! `box_values::lines_of` and for the control box from `box_values::control_lines` (3.11). The
//! words are the readers' own (the row chips' and Search's, `binding_summary`); this file only
//! lays them out as parts, marks the shared ones and counts the box's height.
//!
//! A box is as tall as its title and its rows at Options › Text Size's sizes
//! ([`TextSizes::box_h`], G10). At the default sizes an action box is `BOX.h` high with one line
//! and 16 more per line after the first (README-C: 56 to 88 for three lines). A control box
//! keeps its device line (its device and "Combat's own" in a child mode, drawn by the QML, 16
//! S85, L21, L22) as its first row and its value lines follow it, one row each, so it is `BOX.h`
//! with no value line and 16 more for each
//! (G6: 72 for one, 104 for three), as the QML's `flow_text.js` `boxHeight` counts them. The
//! points don't move with a taller box (the QML's, 5.5).
//!
//! A line too long for the box wraps onto a second row (16 S371, L24 a): the screen measures the
//! lines and tells the editor the rows a box needs (`wraps.rs`), and the box is as tall as those
//! rows, at most [`WRAP_ROWS`] for each line; the entry then carries `"rows"`.

use std::collections::HashMap;

use gremlin_core::action_registry::{self, BoxValue, ValueEditor};
use gremlin_core::binding_summary;
use gremlin_core::profile_model::box_name;
use gremlin_core::profile_xml::{Binding, Element, Input, Profile};
use gremlin_core::usages::shared_items::{boxes_using, SharedRef};
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Map, Value};

use super::text_sizes::TextSizes;
use super::values::{editor_word, item_id, item_word};
use crate::action_editor_backend::box_values::{self, Own, ValueFacts, ValuePart};

/// The most lines a box shows (16 S324: up to three value lines).
pub const MOST_LINES: usize = 3;

/// The most rows one line takes: a longer one ends in "…" (16 S371, L24 a).
pub const WRAP_ROWS: usize = 2;

/// The rows of a box of `own` rows (one per line) that the screen `measured` its lines to need:
/// never fewer than its own, at most [`WRAP_ROWS`] for each; its own rows while unmeasured.
pub fn rows_of(own: usize, measured: Option<usize>) -> usize {
    measured.map_or(own, |m| m.clamp(own, own.saturating_mul(WRAP_ROWS)))
}

/// An action box of `lines` lines (one row for none) at the `text` sizes, its lines taking the
/// rows the screen `measured` (rows_of): at the default sizes `BOX.h` for one row, 16 more for
/// each after the first.
pub fn height_of(lines: usize, measured: Option<usize>, text: &TextSizes) -> i32 {
    text.box_h(rows_of(lines.clamp(1, MOST_LINES), measured))
}

/// How many boxes use each shared item, counted once per chart (`boxes_using`, EDIT-CORE's one
/// walk), so a chart of many boxes walks the profile once per item, not once per box.
pub struct UsedBy<'a> {
    profile: &'a Profile,
    facts: &'a dyn UsageFacts,
    counts: HashMap<(&'static str, String), usize>,
}

impl<'a> UsedBy<'a> {
    pub fn new(profile: &'a Profile, facts: &'a dyn UsageFacts) -> Self {
        Self {
            profile,
            facts,
            counts: HashMap::new(),
        }
    }

    /// "used by N boxes" (3.7).
    pub fn count(&mut self, item: &SharedRef) -> usize {
        let key = (item_word(item), item_id(item).to_owned());
        if let Some(n) = self.counts.get(&key) {
            return *n;
        }
        let n = boxes_using(self.profile, self.facts, item).len();
        self.counts.insert(key, n);
        n
    }
}

/// A declared value as chart_json lists it (3.5): `{key, label, editor}` and a number's step,
/// range, decimals, scale and unit.
pub fn value_json(value: &BoxValue) -> Value {
    let mut out = json!({
        "key": value.key,
        "label": value.label,
        "editor": editor_word(value.editor),
    });
    if let ValueEditor::Number {
        step,
        min,
        max,
        decimals,
        scale,
        unit,
    } = value.editor
    {
        out["step"] = json!(step);
        out["min"] = json!(min);
        out["max"] = json!(max);
        out["decimals"] = json!(decimals);
        out["scale"] = json!(scale);
        out["unit"] = json!(unit);
    }
    out
}

/// One part as chart_json gives it: `{"text"}` for a joining word, `{"text", "key"}` for a
/// value, with `"card": true` for a Card value, `"cant_send": true` for a part that names what
/// can't be sent, and `"shared"` for a shared item's value.
fn part_json(part: &ValuePart, declared: &[BoxValue], shared: Option<Value>) -> Value {
    let mut out = Map::new();
    out.insert("text".into(), json!(part.text));
    if let Some(key) = part.key {
        out.insert("key".into(), json!(key));
        if declared
            .iter()
            .any(|v| v.key == key && v.editor == ValueEditor::Card)
        {
            out.insert("card".into(), json!(true));
        }
    }
    if part.cant_send {
        out.insert("cant_send".into(), json!(true));
    }
    if let Some(shared) = shared {
        out.insert("shared".into(), shared);
    }
    Value::Object(out)
}

/// The lines without empty ones, at most [`MOST_LINES`].
fn kept(lines: Vec<Vec<ValuePart>>) -> Vec<Vec<ValuePart>> {
    lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .take(MOST_LINES)
        .collect()
}

/// The `"rows"` a box's entry carries: the rows its wrapped lines take, only when that is more
/// than one per line (the QML reads them, `flow_values.js` `givenRows`).
fn put_rows(made: &mut Value, own: usize, measured: Option<usize>) {
    let rows = rows_of(own, measured);
    if rows > own {
        made["rows"] = json!(rows);
    }
}

/// An action box's `{"lines", "values"}` and its height (3.5), from its element only (draw
/// time: no draft, no editor); `measured` is the rows the screen measured its lines to need.
pub fn box_lines_json(
    value_facts: &ValueFacts,
    action: &Element,
    own: Own<'_>,
    used_by: &mut UsedBy<'_>,
    (text, measured): (&TextSizes, Option<usize>),
) -> (Value, i32) {
    let kind = action.attribute("type").unwrap_or_default();
    let declared = action_registry::get(kind).map_or(&[][..], |d| d.box_values);
    let lines = kept(box_values::lines_of(action, value_facts, own));
    let mut shared: HashMap<&str, Value> = HashMap::new();
    for value in declared.iter().filter(|v| v.shared.is_some()) {
        if let Some((item, name)) = box_values::shared_item_of(action, value.key, value_facts) {
            let n = used_by.count(&item);
            shared.insert(
                value.key,
                json!({"item": item_word(&item), "id": item_id(&item), "name": name, "usedBy": n}),
            );
        }
    }
    let lines_json: Vec<Value> = lines
        .iter()
        .map(|line| {
            Value::Array(
                line.iter()
                    .map(|p| part_json(p, declared, p.key.and_then(|k| shared.get(k).cloned())))
                    .collect(),
            )
        })
        .collect();
    let values: Vec<Value> = declared.iter().map(value_json).collect();
    let h = height_of(lines.len(), measured, text);
    let mut made = json!({"lines": lines_json, "values": values});
    put_rows(&mut made, lines.len().clamp(1, MOST_LINES), measured);
    (made, h)
}

/// A control box of `lines` value lines at the `text` sizes: a row for its own line and one for
/// each value line, since they are drawn under it (G6; `flow_values.js` `firstRow`). At the
/// default sizes `BOX.h` for none, 16 more for each; more when the screen `measured` its lines
/// to wrap (rows_of).
pub fn control_height_of(lines: usize, measured: Option<usize>, text: &TextSizes) -> i32 {
    text.box_h(rows_of(1 + lines.min(MOST_LINES), measured))
}

/// The control box's `{"lines", "values"}` and its height (3.11). Its value lines (Treat as, the
/// Activate between range, the Note) are drawn under today's own line, so each adds 16 to the
/// box (G6). A control box with no values (a button with no Note) is `BOX.h` at the default
/// sizes, as today. `measured` is the rows the screen measured its lines to need.
pub fn control_lines_json(
    input: &Input,
    binding: &Binding,
    (text, measured): (&TextSizes, Option<usize>),
) -> (Value, i32) {
    let declared = box_values::control_values();
    let lines = box_values::control_lines(input, binding);
    let rows = lines
        .iter()
        .filter(|line| !line.is_empty())
        .count()
        .min(MOST_LINES);
    let lines_json: Vec<Value> = lines
        .iter()
        .take(MOST_LINES)
        .map(|line| Value::Array(line.iter().map(|p| part_json(p, declared, None)).collect()))
        .collect();
    let shown: Vec<Value> = declared
        .iter()
        .filter(|v| {
            v.key == super::control_values::NOTE
                || lines.iter().flatten().any(|p| p.key == Some(v.key))
        })
        .map(value_json)
        .collect();
    let mut made = json!({"lines": lines_json, "values": shown});
    put_rows(&mut made, 1 + rows, measured);
    (made, control_height_of(rows, measured, text))
}

/// Puts a box's lines, values and height into its chart_json entry (the merge line of chart.rs
/// calls this for `box_json` and `control_json`).
pub fn put(entry: &mut Value, (lines, h): (Value, i32)) {
    if let (Some(entry), Value::Object(made)) = (entry.as_object_mut(), lines) {
        for (key, value) in made {
            entry.insert(key, value);
        }
        entry.insert("h".into(), json!(h));
    }
}

/// A box's chip (LG5, 47 a; 51 a, 52 a): its short kind and key detail, "Map · vJoy 1 B12"; the
/// one text the chart's box and chips both read, so a chip is never cut to a part of it. The kind
/// word is the kind's own `short_name` (a kind with none shows its full title); the detail is the
/// box's destination with its control names shortened ([`short_controls`]).
pub fn chip_of(facts: &dyn UsageFacts, action: &Element) -> String {
    let tag = action.attribute("type").unwrap_or_default();
    let name = if tag.is_empty() {
        box_name(action)
    } else {
        action_registry::chip_name(tag)
    };
    let line = short_controls(&binding_summary::action_destination(
        facts,
        action,
        binding_summary::LINE_JOINER,
    ));
    if line.is_empty() || line == name {
        name
    } else {
        format!("{name} \u{b7} {line}")
    }
}

/// A chip's control names in their short form: Button 7 to B7, X Axis to X, X Rotation to XR,
/// Slider 1 to S1, Hat 1 to H1 (51 a, 52 a). Other words stay as they are.
pub fn short_controls(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let next = words.get(i + 1).copied().unwrap_or("");
        let numbered = next.chars().next().is_some_and(|c| c.is_ascii_digit());
        let (short, used) = match (words[i], next) {
            ("Button", _) if numbered => (format!("B{next}"), 2),
            ("Hat", _) if numbered => (format!("H{next}"), 2),
            ("Slider", _) if numbered => (format!("S{next}"), 2),
            ("X" | "Y" | "Z", "Axis") => (words[i].to_owned(), 2),
            ("X" | "Y" | "Z", "Rotation") => (format!("{}R", words[i]), 2),
            _ => (words[i].to_owned(), 1),
        };
        out.push(short);
        i += used;
    }
    out.join(" ")
}

/// A box's lines as one text, " " between lines (the tests' reads that took the old `"line"`).
#[cfg(test)]
pub fn joined_text(entry: &Value) -> String {
    entry["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|line| {
            line.as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["text"].as_str())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}
