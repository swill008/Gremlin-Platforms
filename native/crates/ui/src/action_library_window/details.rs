// SPDX-License-Identifier: GPL-3.0-only

//! The details of the selected row (16 S162, S164-S166): the name, one facts line, the four
//! sections (an empty one left out, How it flows always there for a flow) and the buttons. A
//! Plain action shows its heading, what it does, the inputs it fits and its connection points
//! as lines under its name, and only its box with its points, no chart (S166). Words: B-Q9 a.
//!
//! The buttons at S2-2: **Duplicate to Mine** and **Export Flow...** for a flow, none for a
//! Plain action. **Use in Flow Editor** comes with group D (D2, contract B 2.3).

use gremlin_actions::condition::mode_test;
use gremlin_core::action_library::{ItemOrigin, LibraryItem};
use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::profile_xml::Element;
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use super::how_it_flows::how_it_flows;
use super::rows::{level_word, plain_fits, RowKey};
use crate::flow_editor_window::chart::type_words;

/// The four sections' titles (16 S162).
pub const WHAT_IT_DOES: &str = "What it does";
pub const WHERE_TO_USE: &str = "Where to use it";
pub const HOW_IT_FLOWS: &str = "How it flows";
pub const SETTINGS: &str = "Settings you'll want to change";

/// The details buttons' words and ids (16 S164; 13 S179).
pub const DUPLICATE: (&str, &str) = ("Duplicate to Mine", "actionLibrary.duplicateToMine");
pub const EXPORT: (&str, &str) = ("Export Flow...", "actionLibrary.export");

/// "a, b or c".
pub fn or_list(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// The words of what a flow fits (16 S162; B-Q9 a): "fits a button or an axis", "fits any
/// control" when it fits all three; None when it fits none of them (the piece is left out).
pub fn fits_piece(fits: &[InputType]) -> Option<String> {
    match fits.len() {
        0 => None,
        3 => Some("fits any control".to_owned()),
        _ => Some(format!(
            "fits {}",
            or_list(&fits.iter().map(|i| type_words(*i)).collect::<Vec<_>>())
        )),
    }
}

/// "a flow of 2 boxes with 1 open end" (16 S162; B-Q9 a: "with no open end").
pub fn size_piece(boxes: usize, open_ends: usize) -> String {
    let boxes = if boxes == 1 {
        "1 box".to_owned()
    } else {
        format!("{boxes} boxes")
    };
    let ends = match open_ends {
        0 => "no open end".to_owned(),
        1 => "1 open end".to_owned(),
        n => format!("{n} open ends"),
    };
    format!("a flow of {boxes} with {ends}")
}

/// The origin's word on the facts line (16 S162).
pub fn origin_word(origin: ItemOrigin) -> &'static str {
    match origin {
        ItemOrigin::BuiltIn => "Built-in",
        ItemOrigin::Mine => "Mine",
        ItemOrigin::Imported => "Imported",
    }
}

/// The facts line (16 S162, glossary 290, picture 11): "Built-in · Simple · fits a button · a
/// flow of 2 boxes with 1 open end · read-only".
pub fn facts_line(item: &LibraryItem) -> String {
    let flow = &item.flow;
    let mut pieces = vec![
        origin_word(item.origin).to_owned(),
        level_word(flow.level).to_owned(),
    ];
    pieces.extend(fits_piece(&flow.fits_inputs()));
    pieces.push(size_piece(flow.boxes.len(), flow.open_ends.len()));
    if item.origin == ItemOrigin::BuiltIn {
        pieces.push("read-only".to_owned());
    }
    pieces.join(" · ")
}

fn section(title: &str, text: &str) -> Option<Value> {
    (!text.trim().is_empty()).then(|| json!({"title": title, "text": text}))
}

fn button((text, action): (&str, &str)) -> Value {
    json!({"actionId": action, "text": text, "enabled": true, "reason": ""})
}

/// A flow's details (contract B 3.4 `details_json`).
pub fn flow_details(item: &LibraryItem, facts: &dyn UsageFacts) -> Value {
    let flow = &item.flow;
    let texts = flow.texts.clone().unwrap_or_default();
    let mut sections: Vec<Value> = Vec::new();
    sections.extend(section(WHAT_IT_DOES, &flow.description));
    sections.extend(section(WHERE_TO_USE, &texts.where_to_use));
    sections.push(json!({"title": HOW_IT_FLOWS, "chart": true}));
    sections.extend(section(SETTINGS, &texts.settings_to_change));
    json!({
        "key": RowKey::Item(item.key.clone()).text(),
        "kind": "flow",
        "name": flow.name,
        "facts": facts_line(item),
        "lines": [],
        "sections": sections,
        "chart": how_it_flows(flow, facts),
        "plainBox": Value::Null,
        "buttons": [button(DUPLICATE), button(EXPORT)],
    })
}

/// "Fits a button, an axis or a hat" (16 S166; B-Q9 a); None when it fits none of the three.
pub fn plain_fits_line(fits: &[InputType]) -> Option<String> {
    (!fits.is_empty()).then(|| {
        format!(
            "Fits {}",
            or_list(&fits.iter().map(|i| type_words(*i)).collect::<Vec<_>>())
        )
    })
}

/// "Connection points: short, long" (16 S166; B-Q9 a); None for a kind with none.
pub fn points_line(points: &[String]) -> Option<String> {
    (!points.is_empty()).then(|| format!("Connection points: {}", points.join(", ")))
}

/// A Plain action's details (16 S166): the name; its heading, what it does, what it fits and its
/// connection points, each a line; the box with its points; no facts line, no sections, no
/// chart, no buttons at S2-2. A kind whose points come from its settings (Chain, Hat as Buttons)
/// has none before it is set up, so that line is left out.
pub fn plain_details(tag: &'static str, name: &str) -> Value {
    let declared = action_registry::get(tag);
    let mut element = Element::new("action");
    element.set_attribute("type", tag);
    let points = action_registry::point_names(tag, &element);
    let mut lines: Vec<String> = Vec::new();
    if let Some(d) = declared {
        lines.push(d.heading.title().to_owned());
        if !d.what_it_does.is_empty() {
            lines.push(d.what_it_does.to_owned());
        }
    }
    lines.extend(plain_fits_line(&plain_fits(tag)));
    lines.extend(points_line(&points));
    let one = points.len() == 1;
    let box_points: Vec<Value> = points
        .iter()
        .map(|p| {
            let label = if one {
                String::new()
            } else {
                mode_test::point_label(&element, p).unwrap_or_else(|| p.clone())
            };
            json!({"name": p, "label": label})
        })
        .collect();
    json!({
        "key": RowKey::Plain(tag).text(),
        "kind": "plain",
        "name": name,
        "facts": "",
        "lines": lines,
        "sections": [],
        "chart": Value::Null,
        "plainBox": {"name": name, "points": box_points},
        "buttons": [],
    })
}
