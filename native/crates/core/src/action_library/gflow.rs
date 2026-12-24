// SPDX-License-Identifier: GPL-3.0-only

//! The `.gflow` file (16 S170, S176, S184, S186; questions A-Q1 a: XML, A-Q2 a: its own format
//! number from 1): UTF-8, the profile file's XML writer (`profile_xml::document_text`), a byte
//! order mark accepted on reading.
//!
//! Root `<gremlin-flow format program>`, then, in this order: `<name>`, `<description>`,
//! `<level>`, `<origin>` and `<saved>` (folder files only), one `<open-end n to/>` per open end
//! in number order, `<stick id/>` (open end 1's stick, when the flow names one; Q3 a), `<boxes>` holding the `<action>` elements as a version 17 profile's
//! `<library>` holds them, `<osc-targets>` (when a box names one, D-Q9 a; with each target's
//! network address and port in folder files and exports alike, the user's Q4 a), `<osc-inputs>`
//! (one `<osc-input>` per OSC input row a box names, the row as JSON text, in folder files and
//! exports alike; the lead, 2026-12-24), then `<texts>` (built-ins only). `program` is information
//! only, never checked.

use crate::profile_xml::{document_text, parse_element, Element, Node};

use super::flow::{
    stick_id, FlowFault, FlowLevel, FlowNote, FlowOscTarget, FlowTexts, NoteTarget, OpenEnd,
    OscInputRow, SavedFlow,
};
use super::store::{ItemOrigin, SavedAt};
use super::{FLOW_FORMAT, READABLE_FLOW_FORMATS};

const ROOT: &str = "gremlin-flow";
const LANE: &str = "lane";
const IGNORE_HINT: &str = "ignore-hint";

/// Where a written file goes: the folder (with its origin and saved time) or out through Export
/// (16 S184: no origin, no saved time, no texts), or a built-in's own file (with its texts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileUse {
    Folder(ItemOrigin, SavedAt),
    Export,
    BuiltIn,
}

/// What a folder file says of itself beside the flow (None when it names none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FolderFacts {
    pub origin: Option<ItemOrigin>,
    pub saved: Option<SavedAt>,
}

/// 16 S176, S186: why a file can't be read. `Display` is the reason part of
/// "<file> can't be imported: <reason>."
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FlowFileError {
    /// XML whose root isn't `<gremlin-flow>`.
    #[error("it isn't a flow file")]
    NotAFlowFile,
    /// Not XML, or a rule of a kept flow broken; the String goes to the log only.
    #[error("it is damaged")]
    Damaged(String),
    #[error("it was made by a newer version of the program")]
    Newer(u32),
    #[error("it uses an action this program doesn't have ({0})")]
    UnknownAction(String),
}

impl FlowFileError {
    /// The reason as the log line gives it: [`Display`](std::fmt::Display), and for a damaged
    /// file what is wrong with it.
    pub fn log_reason(&self) -> String {
        match self {
            FlowFileError::Damaged(detail) if !detail.is_empty() => format!("{self} ({detail})"),
            _ => self.to_string(),
        }
    }
}

impl From<FlowFault> for FlowFileError {
    fn from(fault: FlowFault) -> FlowFileError {
        match fault {
            FlowFault::UnknownAction(kind) => FlowFileError::UnknownAction(kind),
            other => FlowFileError::Damaged(other.to_string()),
        }
    }
}

/// Reads one file's text. `Ok` holds the flow and what a folder file names of itself.
/// A `<lane>` or an `<ignore-hint>` (G's child, stage 3; dropped by name, so it holds before G
/// lands) in a box is dropped, unknown root children are ignored; everything else follows the
/// rules of a kept flow ([`SavedFlow::check`]).
pub fn read_gflow(text: &str) -> Result<(SavedFlow, FolderFacts), FlowFileError> {
    let root = parse_element(text).map_err(|e| FlowFileError::Damaged(e.to_string()))?;
    if root.tag != ROOT {
        return Err(FlowFileError::NotAFlowFile);
    }
    let format = root
        .attribute("format")
        .and_then(|f| f.trim().parse::<u32>().ok())
        .ok_or_else(|| damaged("its format isn't a number"))?;
    if format > FLOW_FORMAT {
        return Err(FlowFileError::Newer(format));
    }
    if !READABLE_FLOW_FORMATS.contains(&format) {
        return Err(damaged(&format!("format {format} can't be read")));
    }
    let name = leaf(&root, "name")?.ok_or_else(|| damaged("it has no <name>"))?;
    let description = leaf(&root, "description")?.unwrap_or_default();
    let level_word = leaf(&root, "level")?.ok_or_else(|| damaged("it has no <level>"))?;
    let level = FlowLevel::of_word(level_word.trim()).ok_or_else(|| {
        damaged(&format!(
            "its level {level_word:?} isn't simple or advanced"
        ))
    })?;
    let origin = match leaf(&root, "origin")? {
        None => None,
        Some(word) => Some(
            ItemOrigin::of_word(word.trim())
                .ok_or_else(|| damaged(&format!("its origin {word:?} isn't mine or imported")))?,
        ),
    };
    let saved = match leaf(&root, "saved")? {
        None => None,
        Some(text) => Some(SavedAt(text.trim().parse::<u64>().map_err(|_| {
            damaged(&format!("its saved time {text:?} isn't a number"))
        })?)),
    };
    let mut open_ends = Vec::new();
    for end in root.elements().filter(|e| e.tag == "open-end") {
        let n = end
            .attribute("n")
            .and_then(|n| n.trim().parse::<u32>().ok())
            .ok_or_else(|| damaged("an open end has no number"))?;
        let to = end
            .attribute("to")
            .ok_or_else(|| damaged("an open end leads nowhere"))?;
        open_ends.push(OpenEnd {
            n,
            to: to.to_owned(),
        });
    }
    // In its one form; one that isn't a device id is refused by `check` (FlowFault::Stick).
    let stick = root
        .child("stick")
        .map(|node| stick_id(node.attribute("id").unwrap_or_default()));
    let boxes_node = root
        .child("boxes")
        .ok_or_else(|| damaged("it has no <boxes>"))?;
    let mut boxes = Vec::new();
    for node in boxes_node.elements() {
        if node.tag != "action" {
            return Err(damaged(&format!("<boxes> holds a <{}>", node.tag)));
        }
        let mut b = node.clone();
        b.children.retain(
            |child| !matches!(child, Node::Element(e) if e.tag == LANE || e.tag == IGNORE_HINT),
        );
        boxes.push(b);
    }
    let osc_targets = match root.child("osc-targets") {
        None => Vec::new(),
        Some(node) => read_osc_targets(node)?,
    };
    let osc_inputs = match root.child("osc-inputs") {
        None => Vec::new(),
        Some(node) => read_osc_inputs(node)?,
    };
    let texts = match root.child("texts") {
        None => None,
        Some(node) => Some(read_texts(node)?),
    };
    let flow = SavedFlow {
        name,
        description,
        level,
        boxes,
        open_ends,
        stick,
        osc_targets,
        osc_inputs,
        texts,
    };
    flow.check()?;
    Ok((flow, FolderFacts { origin, saved }))
}

/// The file's text. `flow` must already be `normalized` (the store does it); `<texts>` only with
/// [`FileUse::BuiltIn`].
pub fn write_gflow(flow: &SavedFlow, used: FileUse, program_version: &str) -> String {
    let mut root = Element::new(ROOT);
    root.set_attribute("format", &FLOW_FORMAT.to_string());
    root.set_attribute("program", program_version);
    push(&mut root, Element::with_text("name", &flow.name));
    push(
        &mut root,
        Element::with_text("description", &flow.description),
    );
    push(&mut root, Element::with_text("level", flow.level.word()));
    if let FileUse::Folder(origin, saved) = used {
        push(&mut root, Element::with_text("origin", origin.word()));
        push(&mut root, Element::with_text("saved", &saved.0.to_string()));
    }
    for end in &flow.open_ends {
        let mut node = Element::new("open-end");
        node.set_attribute("n", &end.n.to_string());
        node.set_attribute("to", &end.to);
        push(&mut root, node);
    }
    // The user's Q3 a: open end 1's stick, in folder files and exports alike (it names no host).
    if let Some(stick) = &flow.stick {
        let mut node = Element::new("stick");
        node.set_attribute("id", stick);
        push(&mut root, node);
    }
    let mut boxes = Element::new("boxes");
    for b in &flow.boxes {
        push(&mut boxes, b.clone());
    }
    push(&mut root, boxes);
    // The user's Q4 a (2026-12-24): every file, an export too, holds each named OSC target's
    // network address and port, so an exported flow carries them to whoever gets it.
    if !flow.osc_targets.is_empty() {
        let mut targets = Element::new("osc-targets");
        for t in &flow.osc_targets {
            let mut node = Element::new("osc-target");
            node.set_attribute("id", &t.id);
            node.set_attribute("name", &t.name);
            node.set_attribute("host", &t.host);
            node.set_attribute("port", &t.port.to_string());
            push(&mut targets, node);
        }
        push(&mut root, targets);
    }
    // The lead (2026-12-24, the same reasoning as Q4 a): every file, an export too, holds the row
    // of each OSC input a box names, so an insert can Create a missing one with its address.
    if !flow.osc_inputs.is_empty() {
        let mut inputs = Element::new("osc-inputs");
        for row in &flow.osc_inputs {
            let json = serde_json::Value::Object(row.clone()).to_string();
            push(&mut inputs, Element::with_text("osc-input", &json));
        }
        push(&mut root, inputs);
    }
    if let (FileUse::BuiltIn, Some(texts)) = (used, &flow.texts) {
        push(&mut root, write_texts(texts));
    }
    document_text(&root)
}

fn damaged(detail: &str) -> FlowFileError {
    FlowFileError::Damaged(detail.to_owned())
}

fn push(parent: &mut Element, child: Element) {
    parent.children.push(Node::Element(child));
}

/// The text of the root's first `<tag>`; None when it has none; an error when it holds elements.
fn leaf(root: &Element, tag: &str) -> Result<Option<String>, FlowFileError> {
    match root.child(tag) {
        None => Ok(None),
        Some(node) => node
            .text()
            .map(Some)
            .ok_or_else(|| damaged(&format!("its <{tag}> holds elements"))),
    }
}

/// OSC's default port, for a row with no port.
const DEFAULT_OSC_PORT: u16 = 8001;

/// The `<osc-target>` rows: one with no `id`, or a `port` that isn't 0..=65535, is damaged (the
/// lead's note, ~07:05); a missing `name` or `host` reads as "", a missing `port` as 8001.
fn read_osc_targets(node: &Element) -> Result<Vec<FlowOscTarget>, FlowFileError> {
    node.elements()
        .filter(|e| e.tag == "osc-target")
        .map(|t| {
            let text = |name: &str| t.attribute(name).unwrap_or_default().to_owned();
            if text("id").trim().is_empty() {
                return Err(damaged("an OSC target has no id"));
            }
            let port = match t.attribute("port") {
                None => DEFAULT_OSC_PORT,
                Some(p) => p
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| damaged("an OSC target's port isn't a port number"))?,
            };
            Ok(FlowOscTarget {
                id: text("id"),
                name: text("name"),
                host: text("host"),
                port,
            })
        })
        .collect()
}

/// The `<osc-input>` rows, each OSC's own row as JSON text: one that isn't a JSON object, or has
/// no text `uid`, is damaged (main's Q5 a; the details go to the log only).
fn read_osc_inputs(node: &Element) -> Result<Vec<OscInputRow>, FlowFileError> {
    node.elements()
        .filter(|e| e.tag == "osc-input")
        .map(|e| {
            let row = e
                .text()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
            let Some(serde_json::Value::Object(row)) = row else {
                return Err(damaged("an OSC input row isn't a set of settings"));
            };
            let uid = row.get("uid").and_then(serde_json::Value::as_str);
            if uid.is_none_or(|uid| uid.trim().is_empty()) {
                return Err(damaged("an OSC input has no uid"));
            }
            Ok(row)
        })
        .collect()
}

fn read_texts(node: &Element) -> Result<FlowTexts, FlowFileError> {
    let text =
        |tag: &str| -> Result<String, FlowFileError> { Ok(leaf(node, tag)?.unwrap_or_default()) };
    let mut how_it_flows = Vec::new();
    if let Some(how) = node.child("how-it-flows") {
        for note in how.elements().filter(|e| e.tag == "note") {
            let target = match (note.attribute("open-end"), note.attribute("box")) {
                (Some(n), None) => NoteTarget::OpenEnd(
                    n.trim()
                        .parse::<u32>()
                        .map_err(|_| damaged("a note's open end isn't a number"))?,
                ),
                (None, Some(b)) => NoteTarget::Box(b.to_owned()),
                _ => return Err(damaged("a note names no open end or box")),
            };
            let text = note
                .text()
                .ok_or_else(|| damaged("a note holds elements"))?;
            how_it_flows.push(FlowNote { target, text });
        }
    }
    Ok(FlowTexts {
        where_to_use: text("where-to-use")?,
        how_it_flows,
        settings_to_change: text("settings-to-change")?,
    })
}

fn write_texts(texts: &FlowTexts) -> Element {
    let mut node = Element::new("texts");
    push(
        &mut node,
        Element::with_text("where-to-use", &texts.where_to_use),
    );
    let mut how = Element::new("how-it-flows");
    for note in &texts.how_it_flows {
        let mut n = Element::with_text("note", &note.text);
        match &note.target {
            NoteTarget::OpenEnd(end) => n.set_attribute("open-end", &end.to_string()),
            NoteTarget::Box(id) => n.set_attribute("box", id),
        }
        push(&mut how, n);
    }
    push(&mut node, how);
    push(
        &mut node,
        Element::with_text("settings-to-change", &texts.settings_to_change),
    );
    node
}
