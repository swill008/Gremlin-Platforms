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
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// A UTF-8 byte order mark.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// The slot of a command that is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// One slot change for [`set_slots`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub command: String,
    pub slot: Slot,
    pub text: ControlText,
}

/// The new text of one slot's element: (the element's range in `body`, its replacement).
fn slot_edit(
    doc: &Document<'_>,
    body: &str,
    command: &str,
    slot: Slot,
    text: &ControlText,
) -> Result<(Range<usize>, String), PatchError> {
    check_text(text)?;
    let cmd = find_command(doc, command).ok_or(PatchError::NoCommand(command.to_string()))?;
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
    // Every attribute edit lies inside the element, so it is applied to the element's own text.
    let edits: Vec<(Range<usize>, String)> = attribute_edits(node, body, &text.part())
        .into_iter()
        .map(|(r, s)| ((r.start - element.start)..(r.end - element.start), s))
        .collect();

    if old_modifiers.is_empty() && text.modifiers.is_empty() {
        let new_element = apply(&body[element.clone()], edits);
        return Ok((element, new_element));
    }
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
    let core = apply(&body[element.start..core_end], edits);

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
    Ok((element, new_element))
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
    set_slots(
        raw,
        &[Change {
            command: command.to_string(),
            slot,
            text: text.clone(),
        }],
    )
}

/// [`set_slot`] for many slots at once (Make Active, moving a device's binds; M15): the file is
/// read once, every slot's element is changed against that one read, and the result is checked
/// once at the end. The bytes are the same as changing the slots one after another (each change
/// touches only its own element). A slot named twice is refused.
pub fn set_slots(raw: &[u8], changes: &[Change]) -> Result<Vec<u8>, PatchError> {
    let (body, skip) = text_of(raw)?;
    let doc = parse(body)?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::with_capacity(changes.len());
    let mut seen: HashSet<(&str, Slot)> = HashSet::with_capacity(changes.len());
    for c in changes {
        if !seen.insert((c.command.as_str(), c.slot)) {
            return Err(PatchError::UnknownShape(format!(
                "{} {} changed twice",
                c.command,
                c.slot.tag()
            )));
        }
        edits.push(slot_edit(&doc, body, &c.command, c.slot, &c.text)?);
    }
    let new_body = apply(body, edits);

    let mut out = Vec::with_capacity(skip + new_body.len());
    out.extend_from_slice(&raw[..skip]);
    out.extend_from_slice(new_body.as_bytes());
    let expects: Vec<Expect> = changes
        .iter()
        .map(|c| Expect {
            command: c.command.clone(),
            slot: c.slot,
            text: c.text.clone(),
        })
        .collect();
    if !verify_changes(raw, &out, &expects) {
        return Err(PatchError::SelfCheck);
    }
    Ok(out)
}

/// Characters Windows refuses in a file name (with `/`, `\` and the control characters).
const WINDOWS_FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Windows' device names: a file named one of these (with any extension) is the device.
fn windows_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    match stem.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            let bytes = stem.as_bytes();
            bytes.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && (b'1'..=b'9').contains(&bytes[3])
        }
    }
}

/// A preset name as a file name and an attribute value: not empty, at most 100 characters, no
/// path parts (the same rule as `binds::parse_start_preset`), nothing that needs escaping, and
/// a name Windows takes as a file name: none of `< > : " / \ | ? *`, not a device name (CON,
/// PRN, AUX, NUL, COM1-9, LPT1-9) and no dot or space at the end.
pub fn name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && name.trim() == name
        && !name.ends_with('.')
        && !name.contains(WINDOWS_FORBIDDEN)
        && !name.contains("..")
        && !windows_device_name(name)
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

/// The first command element of each name (the reader's rule), for lookups against one parse.
fn command_nodes<'a, 'i>(doc: &'a Document<'i>) -> HashMap<&'a str, Node<'a, 'i>> {
    let mut out = HashMap::new();
    for n in doc
        .root_element()
        .children()
        .filter(|n| n.is_element() && is_command(*n))
    {
        out.entry(n.tag_name().name()).or_insert(n);
    }
    out
}

/// The slot element holds exactly what `expect` says: Device, DeviceIndex (present or not), Key
/// and the modifiers in order.
fn slot_holds(slot: Node<'_, '_>, expect: &Expect) -> bool {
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
    find_command(&doc, &expect.command)
        .and_then(|c| find_slot(c, expect.slot))
        .is_some_and(|slot| slot_holds(slot, expect))
}

/// [`verify`] plus: everything else the reader shows is unchanged, and the bytes differ only
/// inside the slot's element of the original. The self-check after a change and the read-back.
pub fn verify_change(original: &[u8], patched: &[u8], expect: &Expect) -> bool {
    verify_changes(original, patched, std::slice::from_ref(expect))
}

/// [`verify_change`] for many slots, against one read of each file: every slot in `expects`
/// holds what it says, every other slot and command reads as before, and the bytes outside the
/// changed slots' elements (and the BOM) are the same.
pub fn verify_changes(original: &[u8], patched: &[u8], expects: &[Expect]) -> bool {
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
    let (Ok(old_doc), Ok(new_doc)) = (parse(old_body), parse(new_body)) else {
        return false;
    };
    let (old_cmds, new_cmds) = (command_nodes(&old_doc), command_nodes(&new_doc));

    // Each changed slot: where it was, where it is now, and what it holds now.
    let mut ranges: Vec<(Range<usize>, Range<usize>)> = Vec::with_capacity(expects.len());
    let mut changed: HashSet<(&str, Slot)> = HashSet::with_capacity(expects.len());
    for e in expects {
        let old = old_cmds
            .get(e.command.as_str())
            .and_then(|c| find_slot(*c, e.slot));
        let new = new_cmds
            .get(e.command.as_str())
            .and_then(|c| find_slot(*c, e.slot));
        let (Some(old), Some(new)) = (old, new) else {
            return false;
        };
        if !slot_holds(new, e) || !changed.insert((e.command.as_str(), e.slot)) {
            return false;
        }
        ranges.push((old.range(), new.range()));
    }

    if before.preset_name != after.preset_name || before.commands.len() != after.commands.len() {
        return false;
    }
    for (a, b) in before.commands.iter().zip(&after.commands) {
        if a.id != b.id {
            return false;
        }
        let kept = |slot: Slot, x: &Option<binds::Slot>, y: &Option<binds::Slot>| {
            changed.contains(&(a.id.as_str(), slot)) || x == y
        };
        let same = a.shape == b.shape
            && kept(Slot::Primary, &a.primary, &b.primary)
            && kept(Slot::Secondary, &a.secondary, &b.secondary)
            && kept(Slot::Binding, &a.binding, &b.binding);
        if !same {
            return false;
        }
    }

    // Bytes: the BOM and the text between the changed elements are the same in both files.
    if original[..skip] != patched[..skip] {
        return false;
    }
    ranges.sort_by_key(|(old, _)| old.start);
    let (old_b, new_b) = (old_body.as_bytes(), new_body.as_bytes());
    let (mut old_at, mut new_at) = (0usize, 0usize);
    for (old, new) in &ranges {
        if old.start < old_at || new.start < new_at {
            return false; // overlapping or out of order
        }
        if old_b[old_at..old.start] != new_b[new_at..new.start] {
            return false;
        }
        old_at = old.end;
        new_at = new.end;
    }
    old_b[old_at..] == new_b[new_at..]
}
