// SPDX-License-Identifier: GPL-3.0-only
//! Exact-text changes to Elite's keybinds files (S27, Rebind in Elite and Make Active).
//!
//! The file is never written back from a parsed tree: only the bytes of the one thing changed
//! are replaced, so everything else stays byte for byte (a BOM, CRLF or LF, tabs, comments,
//! unknown elements, the game's second `MouseGUI`). The model is EliteIntel BindForge's
//! exact-text writer (research editing.md). A slot of a shape this module doesn't know is
//! refused, never guessed. Pure functions: no I/O.

use crate::binds::{self, MAX_FILE_BYTES, MAX_NODES};
use crate::control_text::{ControlText, Part, MAX_MODIFIERS, NO_DEVICE};
use roxmltree::{Document, Node, ParsingOptions};
use std::ops::Range;

/// A UTF-8 byte order mark.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// The slot of a command that is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Primary,
    Secondary,
    /// An axis command's one slot.
    Binding,
}

impl Slot {
    /// The element's name in the file.
    pub fn tag(self) -> &'static str {
        match self {
            Slot::Primary => "Primary",
            Slot::Secondary => "Secondary",
            Slot::Binding => "Binding",
        }
    }

    /// `primary`, `secondary`, `binding` (the names the plugin's methods use).
    pub fn parse(name: &str) -> Option<Slot> {
        match name.to_ascii_lowercase().as_str() {
            "primary" => Some(Slot::Primary),
            "secondary" => Some(Slot::Secondary),
            "binding" => Some(Slot::Binding),
            _ => None,
        }
    }
}

/// Why a change was not made. The file is unchanged in every case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchError {
    TooLarge,
    NotUtf8,
    NotXml(String),
    NoCommand(String),
    NoSlot {
        command: String,
        slot: Slot,
    },
    /// The slot (or the file's part being changed) has a shape this module doesn't know.
    UnknownShape(String),
    /// Text that can't be written into the file as it is.
    BadText(String),
    /// The changed file did not read back as wanted (a fault here, not in the user's file).
    SelfCheck,
}

impl std::fmt::Display for PatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PatchError::TooLarge => write!(f, "The keybinds file is too large."),
            PatchError::NotUtf8 => write!(f, "The keybinds file is not UTF-8 text."),
            PatchError::NotXml(e) => write!(f, "The keybinds file is not usable XML ({e})."),
            PatchError::NoCommand(c) => write!(f, "The keybinds file has no {c}."),
            PatchError::NoSlot { command, slot } => {
                write!(
                    f,
                    "{command} has no {} line in the keybinds file.",
                    slot.tag()
                )
            }
            PatchError::UnknownShape(s) => {
                write!(f, "{s}: Gremlin doesn't change a line of this shape.")
            }
            PatchError::BadText(t) => write!(f, "\"{t}\" can't be written to the keybinds file."),
            PatchError::SelfCheck => write!(f, "The change did not read back as wanted."),
        }
    }
}

/// What a slot should hold after a change, for [`verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expect {
    pub command: String,
    pub slot: Slot,
    pub text: ControlText,
}

/// The file's text after a BOM, and the BOM's length.
fn text_of(raw: &[u8]) -> Result<(&str, usize), PatchError> {
    if raw.len() as u64 > MAX_FILE_BYTES {
        return Err(PatchError::TooLarge);
    }
    let skip = if raw.starts_with(BOM) { BOM.len() } else { 0 };
    let text = std::str::from_utf8(&raw[skip..]).map_err(|_| PatchError::NotUtf8)?;
    Ok((text, skip))
}

fn parse(text: &str) -> Result<Document<'_>, PatchError> {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_NODES,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|e| PatchError::NotXml(e.to_string()))
}

/// Text written into an attribute value: nothing that needs escaping, no control characters.
fn text_ok(value: &str) -> bool {
    !value
        .chars()
        .any(|c| matches!(c, '&' | '<' | '>' | '"' | '\'') || c.is_control())
}

fn check_part(part: &Part) -> Result<(), PatchError> {
    for value in [&part.device, &part.key] {
        if !text_ok(value) {
            return Err(PatchError::BadText(value.clone()));
        }
    }
    if part.device.is_empty() || part.device == NO_DEVICE || part.key.is_empty() {
        return Err(PatchError::BadText(format!("{}/{}", part.device, part.key)));
    }
    Ok(())
}

fn check_text(text: &ControlText) -> Result<(), PatchError> {
    if text.is_none() {
        if !text.key.is_empty() || text.device_index.is_some() || !text.modifiers.is_empty() {
            return Err(PatchError::BadText(NO_DEVICE.to_string()));
        }
        return Ok(());
    }
    check_part(&text.part())?;
    if text.modifiers.len() > MAX_MODIFIERS {
        return Err(PatchError::BadText(format!(
            "{} modifiers",
            text.modifiers.len()
        )));
    }
    text.modifiers.iter().try_for_each(check_part)
}

/// The same rule as `binds::parse`: an element of the root is a command when it has a Primary,
/// Secondary or Binding; the first of a name counts.
fn is_command(node: Node<'_, '_>) -> bool {
    node.children().any(|c| {
        c.is_element()
            && (c.has_tag_name("Primary")
                || c.has_tag_name("Secondary")
                || c.has_tag_name("Binding"))
    })
}

fn find_command<'a, 'i>(doc: &'a Document<'i>, command: &str) -> Option<Node<'a, 'i>> {
    doc.root_element()
        .children()
        .filter(|n| n.is_element() && is_command(*n))
        .find(|n| n.tag_name().name() == command)
}

fn find_slot<'a, 'i>(node: Node<'a, 'i>, slot: Slot) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|c| c.is_element() && c.has_tag_name(slot.tag()))
}

const KNOWN_ATTRIBUTES: [&str; 3] = ["Device", "DeviceIndex", "Key"];

/// An element with only Device, DeviceIndex and Key, both Device and Key present.
fn plain_attributes(node: Node<'_, '_>) -> bool {
    node.attributes()
        .all(|a| a.namespace().is_none() && KNOWN_ATTRIBUTES.contains(&a.name()))
        && node.attribute("Device").is_some()
        && node.attribute("Key").is_some()
}

/// The slot shapes this module changes: the attributes above, children only `Modifier`
/// elements of the same kind (with nothing inside) and white space between them.
fn known_shape(slot: Node<'_, '_>) -> bool {
    plain_attributes(slot)
        && slot.children().all(|c| {
            if c.is_text() {
                c.text().is_some_and(|t| t.trim().is_empty())
            } else {
                c.is_element()
                    && c.has_tag_name("Modifier")
                    && plain_attributes(c)
                    && !c.has_children()
            }
        })
}

/// The line ending in front of `pos` and the white space between that line break and `pos`
/// (the line's indent). No line break in front: LF and no indent.
fn line_before(text: &str, pos: usize) -> (&'static str, &str) {
    let before = &text[..pos];
    match before.rfind('\n') {
        Some(i) => {
            let eol = if before[..i].ends_with('\r') {
                "\r\n"
            } else {
                "\n"
            };
            let indent = &before[i + 1..];
            if indent.chars().all(|c| c == ' ' || c == '\t') {
                (eol, indent)
            } else {
                (eol, "")
            }
        }
        None => ("\n", ""),
    }
}

/// Applies (range, new text) edits to `text` (ranges inside it, not overlapping).
fn apply(text: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
    edits.sort_by_key(|e| std::cmp::Reverse(e.0.start));
    let mut out = text.to_string();
    for (range, new) in edits {
        out.replace_range(range, &new);
    }
    out
}

/// The attribute edits that turn this element's Device / DeviceIndex / Key into `part`'s.
fn attribute_edits(node: Node<'_, '_>, text: &str, part: &Part) -> Vec<(Range<usize>, String)> {
    let mut edits = Vec::new();
    let mut device_end = None;
    let mut old_index = None;
    for a in node.attributes() {
        match a.name() {
            "Device" => {
                edits.push((a.range_value(), part.device.clone()));
                device_end = Some(a.range());
            }
            "Key" => edits.push((a.range_value(), part.key.clone())),
            "DeviceIndex" => old_index = Some((a.range(), a.range_value())),
            _ => {}
        }
    }
    match (old_index, part.device_index) {
        (Some((_, value)), Some(n)) => edits.push((value, n.to_string())),
        (Some((whole, _)), None) => {
            // Remove the attribute with the white space in front of it.
            let start = text[..whole.start].trim_end_matches([' ', '\t']).len();
            edits.push((start..whole.end, String::new()));
        }
        (None, Some(n)) => {
            if let Some(device) = device_end {
                let quote = &text[device.end - 1..device.end];
                edits.push((
                    device.end..device.end,
                    format!(" DeviceIndex={quote}{n}{quote}"),
                ));
            }
        }
        (None, None) => {}
    }
    edits
}

/// `<Modifier Device="Keyboard" Key="Key_LeftControl" />`
fn modifier_line(m: &Part) -> String {
    match m.device_index {
        Some(n) => format!(
            "<Modifier Device=\"{}\" DeviceIndex=\"{n}\" Key=\"{}\" />",
            m.device, m.key
        ),
        None => format!("<Modifier Device=\"{}\" Key=\"{}\" />", m.device, m.key),
    }
}

fn modifiers_of(slot: Node<'_, '_>) -> Vec<Part> {
    slot.children()
        .filter(|c| c.is_element() && c.has_tag_name("Modifier"))
        .map(|c| Part {
            device: c.attribute("Device").unwrap_or("").to_string(),
            device_index: c
                .attribute("DeviceIndex")
                .and_then(|d| d.trim().parse::<u32>().ok()),
            key: c.attribute("Key").unwrap_or("").to_string(),
        })
        .collect()
}

/// Changes one slot of one command: the first command of that name, as the reader shows it.
/// Every byte outside the slot's element stays as it was. A slot with modifiers before or after
/// is written again as a whole element, in the file's own line ending and indent; otherwise
/// only the attribute values change.
pub fn set_slot(
    raw: &[u8],
    command: &str,
    slot: Slot,
    text: &ControlText,
) -> Result<Vec<u8>, PatchError> {
    check_text(text)?;
    let (body, skip) = text_of(raw)?;
    let doc = parse(body)?;
    let cmd = find_command(&doc, command).ok_or(PatchError::NoCommand(command.to_string()))?;
    let node = find_slot(cmd, slot).ok_or(PatchError::NoSlot {
        command: command.to_string(),
        slot,
    })?;
    if !known_shape(node) {
        return Err(PatchError::UnknownShape(format!(
            "{command} {}",
            slot.tag()
        )));
    }
    let element = node.range();
    let old_modifiers = modifiers_of(node);
    let edits = attribute_edits(node, body, &text.part());

    let new_body = if old_modifiers.is_empty() && text.modifiers.is_empty() {
        apply(body, edits)
    } else {
        // The open tag without its end (`>` or ` />`), the attribute edits applied to it.
        let last_attr_end = node
            .attributes()
            .map(|a| a.range().end)
            .max()
            .unwrap_or(element.start + 1 + slot.tag().len());
        let close = body[last_attr_end..element.end]
            .find('>')
            .map(|i| last_attr_end + i)
            .ok_or(PatchError::UnknownShape(format!(
                "{command} {}",
                slot.tag()
            )))?;
        let mut core_end = close;
        if body[..core_end].ends_with('/') {
            core_end -= 1;
        }
        let core_end = body[..core_end].trim_end_matches([' ', '\t']).len();
        let core_end = core_end.max(last_attr_end);
        let core_edits = edits
            .into_iter()
            .map(|(r, s)| ((r.start - element.start)..(r.end - element.start), s))
            .collect();
        let core = apply(&body[element.start..core_end], core_edits);

        let (eol, slot_indent) = line_before(body, element.start);
        let child_indent = match node
            .children()
            .find(|c| c.is_element() && c.has_tag_name("Modifier"))
        {
            Some(first) => line_before(body, first.range().start).1.to_string(),
            None => {
                let (_, cmd_indent) = line_before(body, cmd.range().start);
                let unit = match slot_indent.strip_prefix(cmd_indent) {
                    Some(u) if !u.is_empty() => u.to_string(),
                    _ if slot_indent.contains('\t') => "\t".to_string(),
                    _ => "  ".to_string(),
                };
                format!("{slot_indent}{unit}")
            }
        };
        let new_element = if text.modifiers.is_empty() {
            format!("{core} />")
        } else {
            let mut s = format!("{core}>");
            for m in &text.modifiers {
                s.push_str(eol);
                s.push_str(&child_indent);
                s.push_str(&modifier_line(m));
            }
            s.push_str(eol);
            s.push_str(slot_indent);
            s.push_str(&format!("</{}>", slot.tag()));
            s
        };
        let mut out = String::with_capacity(body.len() + new_element.len());
        out.push_str(&body[..element.start]);
        out.push_str(&new_element);
        out.push_str(&body[element.end..]);
        out
    };

    let mut out = Vec::with_capacity(skip + new_body.len());
    out.extend_from_slice(&raw[..skip]);
    out.extend_from_slice(new_body.as_bytes());
    let expect = Expect {
        command: command.to_string(),
        slot,
        text: text.clone(),
    };
    if !verify_change(raw, &out, &expect) {
        return Err(PatchError::SelfCheck);
    }
    Ok(out)
}

/// A preset name as a file name and an attribute value: not empty, at most 100 characters, no
/// path parts (the same rule as `binds::parse_start_preset`) and nothing that needs escaping.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name.trim() == name
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && text_ok(name)
}

/// Changes the root's `PresetName` (Make Active: the added file carries its own name).
pub fn set_preset_name(raw: &[u8], name: &str) -> Result<Vec<u8>, PatchError> {
    if !name_ok(name) {
        return Err(PatchError::BadText(name.to_string()));
    }
    let (body, skip) = text_of(raw)?;
    let doc = parse(body)?;
    let attr = doc
        .root_element()
        .attributes()
        .find(|a| a.name() == "PresetName" && a.namespace().is_none())
        .ok_or(PatchError::UnknownShape(
            "The file's PresetName".to_string(),
        ))?;
    let new_body = apply(body, vec![(attr.range_value(), name.to_string())]);
    let mut out = raw[..skip].to_vec();
    out.extend_from_slice(new_body.as_bytes());
    let ok = text_of(&out)
        .ok()
        .and_then(|(t, _)| binds::parse(t).ok())
        .is_some_and(|f| f.preset_name == name);
    if !ok {
        return Err(PatchError::SelfCheck);
    }
    Ok(out)
}

/// `StartPreset.4.start` with the chosen lines changed: four lines, General, Ship, SRV, On
/// Foot; `None` keeps that line's text. The file's line ending is kept (CRLF when it has one,
/// else LF), and the result has no line ending after the last line (as the game writes it,
/// research editing.md). A BOM is kept.
pub fn start_preset_lines(raw: &[u8], names: [Option<&str>; 4]) -> Result<Vec<u8>, PatchError> {
    let (body, skip) = text_of(raw)?;
    let eol = if body.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = body.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop(); // the line ending after the last line
    }
    if lines.len() > 4 {
        return Err(PatchError::UnknownShape(format!(
            "StartPreset.4.start with {} lines",
            lines.len()
        )));
    }
    let mut out_lines: Vec<String> = Vec::with_capacity(4);
    for (i, name) in names.iter().enumerate() {
        match name {
            Some(n) => {
                if !name_ok(n) {
                    return Err(PatchError::BadText((*n).to_string()));
                }
                out_lines.push((*n).to_string());
            }
            None => match lines.get(i) {
                Some(l) => out_lines.push((*l).to_string()),
                None => {
                    return Err(PatchError::UnknownShape(format!(
                        "StartPreset.4.start with {} lines",
                        lines.len()
                    )))
                }
            },
        }
    }
    let mut out = raw[..skip].to_vec();
    out.extend_from_slice(out_lines.join(eol).as_bytes());
    Ok(out)
}

/// True when the file reads (by this module's rules and by the plugin's reader) and the slot
/// holds exactly what `expect` says: Device, DeviceIndex (present or not), Key and the
/// modifiers in order.
pub fn verify(raw: &[u8], expect: &Expect) -> bool {
    let Ok((body, _)) = text_of(raw) else {
        return false;
    };
    if binds::parse(body).is_err() {
        return false;
    }
    let Ok(doc) = parse(body) else {
        return false;
    };
    let Some(slot) = find_command(&doc, &expect.command).and_then(|c| find_slot(c, expect.slot))
    else {
        return false;
    };
    if !known_shape(slot) {
        return false;
    }
    let index = match slot.attribute("DeviceIndex") {
        Some(d) => match d.trim().parse::<u32>() {
            Ok(n) => Some(n),
            Err(_) => return false,
        },
        None => None,
    };
    let t = &expect.text;
    slot.attribute("Device") == Some(t.device.as_str())
        && slot.attribute("Key") == Some(t.key.as_str())
        && index == t.device_index
        && modifiers_of(slot) == t.modifiers
}

/// [`verify`] plus: everything else the reader shows is unchanged, and the bytes differ only
/// inside the slot's element of the original. The self-check after a change and the read-back.
pub fn verify_change(original: &[u8], patched: &[u8], expect: &Expect) -> bool {
    if !verify(patched, expect) {
        return false;
    }
    let (Ok((old_body, skip)), Ok((new_body, new_skip))) = (text_of(original), text_of(patched))
    else {
        return false;
    };
    if skip != new_skip {
        return false;
    }
    let (Ok(before), Ok(after)) = (binds::parse(old_body), binds::parse(new_body)) else {
        return false;
    };
    if before.preset_name != after.preset_name || before.commands.len() != after.commands.len() {
        return false;
    }
    for (a, b) in before.commands.iter().zip(&after.commands) {
        if a.id != b.id {
            return false;
        }
        let same = if a.id == expect.command {
            (expect.slot == Slot::Primary || a.primary == b.primary)
                && (expect.slot == Slot::Secondary || a.secondary == b.secondary)
                && (expect.slot == Slot::Binding || a.binding == b.binding)
        } else {
            a == b
        };
        if !same {
            return false;
        }
    }
    // Bytes: only the old slot element's range may differ.
    let Ok(doc) = parse(old_body) else {
        return false;
    };
    let Some(old) = find_command(&doc, &expect.command).and_then(|c| find_slot(c, expect.slot))
    else {
        return false;
    };
    let range = old.range();
    let (start, end) = (range.start + skip, range.end + skip);
    let prefix = original
        .iter()
        .zip(patched)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = original
        .iter()
        .rev()
        .zip(patched.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    prefix >= start && suffix >= original.len() - end
}
