// SPDX-License-Identifier: GPL-3.0-only

//! The TouchOSC (Mk2) layout reader (Python `gremlin/osc_tosc.py`, 09 S162): a `.tosc` file
//! into OSC input rows. Pure: it reads the one file; no rows, no Qt, no network.
//!
//! The file is zlib-compressed XML with a `<lexml>` root holding `<node type="...">`
//! elements with `<properties>`, `<values>`, `<messages>` and `<children>`. Each row is the
//! settings `osc_device_model::add_input` takes plus a display-only `label` ([`ToscRow`]).
//!
//! Differences from Python: the words of an XML parse failure are the parser's own
//! (`roxmltree`, not expat); only a UTF-8 file is read (Python's expat also honours an
//! encoding declaration).

use std::io::Read;
use std::path::Path;

use flate2::read::ZlibDecoder;
use serde_json::{Map, Value};

use crate::os_errors::{os_error_text, plain_file_problem, OsStyle};
use crate::pyfloat::python_float;
use crate::pytext;

/// The most bytes read, and the most unpacked.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
/// Containers inside containers; a real layout is a few levels deep.
pub const MAX_DEPTH: usize = 100;

/// A refused `.tosc` file: the reason the window shows (`ToscRefused`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToscRefused(pub String);

impl std::fmt::Display for ToscRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One input the file would add.
#[derive(Debug, Clone, PartialEq)]
pub struct ToscRow {
    pub address: String,
    /// "axis", "button" or "change".
    pub mode: &'static str,
    /// The message argument the value is read from.
    pub source: i64,
    /// An axis input's range (`range_min`, `range_max`).
    pub range: Option<(f64, f64)>,
    pub label: String,
}

impl ToscRow {
    /// The row as Python's dict (`add_input`'s settings plus `label`).
    pub fn to_json(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("address".into(), Value::from(self.address.clone()));
        out.insert("mode".into(), Value::from(self.mode));
        out.insert("source".into(), Value::from(self.source));
        if let Some((low, high)) = self.range {
            out.insert("range_min".into(), Value::from(low));
            out.insert("range_max".into(), Value::from(high));
        }
        out.insert("label".into(), Value::from(self.label.clone()));
        out
    }
}

/// Control kind -> (input mode, display name); kinds left out are skipped. An encoder sends
/// its absolute 0..1 position, so it is an axis (TC4).
fn kind_of(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "FADER" => ("axis", "Fader"),
        "RADIAL" => ("axis", "Radial"),
        "ENCODER" => ("axis", "Encoder"),
        "XY" => ("axis", "XY"),
        "RADAR" => ("axis", "Radar"),
        "BUTTON" => ("button", "Button"),
        "RADIO" => ("change", "Radio"),
        "PAGER" => ("change", "Pager"),
        _ => return None,
    })
}

fn too_deep() -> ToscRefused {
    ToscRefused(format!(
        "The TouchOSC layout is nested too deeply (over {MAX_DEPTH} levels)."
    ))
}

fn read(path: &Path) -> Result<Vec<u8>, ToscRefused> {
    let shown = path.to_string_lossy();
    let file = std::fs::File::open(path).map_err(|e| unreadable(&e, &shown, path))?;
    let mut raw = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| unreadable(&e, &shown, path))?;
    if raw.len() > MAX_BYTES {
        return Err(ToscRefused(
            "The TouchOSC file is too big (over 10 MB).".to_owned(),
        ));
    }
    let mut data = Vec::new();
    let result = ZlibDecoder::new(raw.as_slice())
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data);
    match result {
        Ok(_) => {}
        // A cut-off stream gives what it had, as Python's `decompress` does.
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {}
        Err(_) => {
            return Err(ToscRefused(
                "Not a TouchOSC layout (.tosc) file.".to_owned(),
            ));
        }
    }
    if data.len() > MAX_BYTES {
        return Err(ToscRefused(
            "The TouchOSC layout is too big (over 10 MB unpacked).".to_owned(),
        ));
    }
    Ok(data)
}

/// The window shows the plain words (question 22 a); the log keeps Windows' full text and path.
fn unreadable(error: &std::io::Error, shown: &str, path: &Path) -> ToscRefused {
    log::info!(
        target: "system",
        "Can't read the TouchOSC file: {}",
        os_error_text(error, shown, OsStyle::Errno)
    );
    ToscRefused(plain_file_problem(
        "Can't read the TouchOSC file",
        error,
        path,
    ))
}

/// `_UNSAFE`: `<!` then DOCTYPE or ENTITY (any case, spaces allowed between).
fn has_dtd(data: &[u8]) -> bool {
    let mut at = 0;
    while let Some(i) = data[at..].windows(2).position(|w| w == b"<!") {
        let mut j = at + i + 2;
        while data
            .get(j)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == 0x0b)
        {
            j += 1;
        }
        let rest = &data[j..];
        for word in [&b"DOCTYPE"[..], b"ENTITY"] {
            if rest.len() >= word.len() && rest[..word.len()].eq_ignore_ascii_case(word) {
                return true;
            }
        }
        at += i + 2;
    }
    false
}

type Elem<'a, 'i> = roxmltree::Node<'a, 'i>;

/// The direct children named `tag`.
fn children<'a, 'i>(elem: Elem<'a, 'i>, tag: &str) -> Vec<Elem<'a, 'i>> {
    elem.children()
        .filter(|c| {
            c.is_element() && c.tag_name().name() == tag && c.tag_name().namespace().is_none()
        })
        .collect()
}

/// `elem.findall("./a/b")`.
fn find_all<'a, 'i>(elem: Elem<'a, 'i>, path: &[&str]) -> Vec<Elem<'a, 'i>> {
    let mut found = vec![elem];
    for tag in path {
        found = found.into_iter().flat_map(|e| children(e, tag)).collect();
    }
    found
}

/// `_text(elem, tag)`: the first such child's text (up to its first child element), stripped.
fn text_of(elem: Option<Elem<'_, '_>>, tag: &str) -> String {
    let Some(child) = elem.and_then(|e| children(e, tag).into_iter().next()) else {
        return String::new();
    };
    let mut text = String::new();
    for node in child.children() {
        if node.is_element() {
            break;
        }
        if node.is_text() {
            text.push_str(node.text().unwrap_or_default());
        }
    }
    pytext::strip(&text).to_owned()
}

fn float_of(elem: Elem<'_, '_>, tag: &str, default: f64) -> f64 {
    python_float(&text_of(Some(elem), tag)).unwrap_or(default)
}

struct Node<'p, 'a, 'i> {
    elem: Elem<'a, 'i>,
    parent: Option<&'p Node<'p, 'a, 'i>>,
    /// 1-based position in the parent's children, 0 for the top node.
    index: usize,
    kind: String,
    props: Vec<(String, String)>,
    name: String,
}

impl<'p, 'a, 'i> Node<'p, 'a, 'i> {
    fn new(elem: Elem<'a, 'i>, parent: Option<&'p Node<'p, 'a, 'i>>, index: usize) -> Self {
        let mut props: Vec<(String, String)> = Vec::new();
        for prop in find_all(elem, &["properties", "property"]) {
            let key = text_of(Some(prop), "key");
            if key.is_empty() {
                continue;
            }
            let value = text_of(Some(prop), "value");
            match props.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => props.push((key, value)),
            }
        }
        let name = prop_of(&props, "name").unwrap_or_default();
        Self {
            elem,
            parent,
            index,
            kind: pytext::upper(elem.attribute("type").unwrap_or_default()),
            props,
            name,
        }
    }

    /// A PROPERTY partial's value: "name", "parent.name", ...
    fn lookup(&self, reference: &str) -> Option<String> {
        let mut node: Option<&Node<'_, '_, '_>> = Some(self);
        let mut parts: Vec<&str> = reference.split('.').collect();
        while parts.len() > 1 && parts[0] == "parent" {
            node = node.and_then(|n| n.parent);
            parts.remove(0);
        }
        match node {
            Some(n) if parts.len() == 1 => prop_of(&n.props, parts[0]),
            _ => None,
        }
    }
}

fn prop_of(props: &[(String, String)], key: &str) -> Option<String> {
    props.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

/// The message's address, None when it is built at run time.
fn resolve_path(node: &Node<'_, '_, '_>, osc: Elem<'_, '_>) -> Option<String> {
    let partials = find_all(osc, &["path", "partial"]);
    if partials.is_empty() {
        return None;
    }
    let mut out = String::new();
    for partial in partials {
        let value = text_of(Some(partial), "value");
        match pytext::upper(&text_of(Some(partial), "type")).as_str() {
            "CONSTANT" => out.push_str(&value),
            "PROPERTY" => out.push_str(&node.lookup(&value)?),
            "INDEX" => out.push_str(&node.index.to_string()),
            _ => return None,
        }
    }
    (out.starts_with('/') && out.chars().count() > 1).then_some(out)
}

/// (argument index, value name, scaleMin, scaleMax) per VALUE argument.
fn value_args(osc: Elem<'_, '_>) -> Vec<(i64, String, f64, f64)> {
    let mut out = Vec::new();
    for (index, partial) in find_all(osc, &["arguments", "partial"])
        .into_iter()
        .enumerate()
    {
        if pytext::upper(&text_of(Some(partial), "type")) == "VALUE" {
            out.push((
                index as i64,
                text_of(Some(partial), "value"),
                float_of(partial, "scaleMin", 0.0),
                float_of(partial, "scaleMax", 1.0),
            ));
        }
    }
    out
}

fn rows_for(
    node: &Node<'_, '_, '_>,
    osc: Elem<'_, '_>,
    address: &str,
    title: &str,
) -> (Vec<ToscRow>, Option<String>) {
    let (mode, display) = kind_of(&node.kind).unwrap_or(("button", ""));
    let args = value_args(osc);
    let label = format!("{title} ({display})");
    if matches!(node.kind.as_str(), "XY" | "RADAR") {
        let mut rows = Vec::new();
        for (index, value, low, high) in &args {
            let point = match value.as_str() {
                "x" => "P1",
                "y" => "P2",
                _ => continue,
            };
            rows.push(ToscRow {
                address: address.to_owned(),
                mode: "axis",
                source: *index,
                range: Some((*low, *high)),
                label: format!("{title} ({display} {point})"),
            });
        }
        if rows.is_empty() {
            return (
                Vec::new(),
                Some(format!(
                    "{title} ({display}): no x or y value in its message, skipped"
                )),
            );
        }
        return (rows, None);
    }
    let wanted = if node.kind == "PAGER" { "page" } else { "x" };
    let arg = args.iter().find(|a| a.1 == wanted).or_else(|| args.first());
    let mut row = ToscRow {
        address: address.to_owned(),
        mode,
        source: arg.map_or(0, |a| a.0),
        range: None,
        label: label.clone(),
    };
    if mode == "axis" {
        let Some(arg) = arg else {
            return (
                Vec::new(),
                Some(format!("{label}: no value in its message, skipped")),
            );
        };
        row.range = Some((arg.2, arg.3));
    }
    (vec![row], None)
}

fn walk(
    node: &Node<'_, '_, '_>,
    rows: &mut Vec<ToscRow>,
    skipped: &mut Vec<String>,
    depth: usize,
) -> Result<(), ToscRefused> {
    if depth > MAX_DEPTH {
        return Err(too_deep());
    }
    let title = if node.name.is_empty() {
        pytext::lower(&node.kind)
    } else {
        node.name.clone()
    };
    if kind_of(&node.kind).is_some() {
        let sends: Vec<Elem<'_, '_>> = find_all(node.elem, &["messages", "osc"])
            .into_iter()
            .filter(|osc| {
                text_of(Some(*osc), "enabled") == "1" && text_of(Some(*osc), "send") == "1"
            })
            .collect();
        if sends.is_empty() {
            skipped.push(format!("{title} ({}): sends no OSC, skipped", node.kind));
        }
        for osc in sends {
            let Some(address) = resolve_path(node, osc) else {
                skipped.push(format!(
                    "{title} ({}): OSC path is built at run time or can't be read, skipped",
                    node.kind
                ));
                continue;
            };
            let (new_rows, note) = rows_for(node, osc, &address, &title);
            rows.extend(new_rows);
            skipped.extend(note);
        }
    } else if matches!(node.kind.as_str(), "LABEL" | "TEXT" | "BOX") {
        skipped.push(format!("{title} ({}): not an input, skipped", node.kind));
    } else if !matches!(node.kind.as_str(), "GROUP" | "GRID") {
        let kind = if node.kind.is_empty() {
            "?"
        } else {
            &node.kind
        };
        skipped.push(format!("{title} ({kind}): unknown control, skipped"));
    }
    // Pager pages are GROUP children, walked like any container's.
    for (index, child) in find_all(node.elem, &["children", "node"])
        .into_iter()
        .enumerate()
    {
        walk(
            &Node::new(child, Some(node), index + 1),
            rows,
            skipped,
            depth + 1,
        )?;
    }
    Ok(())
}

/// Rows and skipped notes for the layout's XML text.
fn parse_xml(data: &[u8]) -> Result<(Vec<ToscRow>, Vec<String>), ToscRefused> {
    if has_dtd(data) {
        return Err(ToscRefused(
            "The TouchOSC layout holds a DOCTYPE or ENTITY; refused.".to_owned(),
        ));
    }
    let not_xml = |why: &str| ToscRefused(format!("The TouchOSC layout isn't valid XML: {why}"));
    let bytes = data.strip_prefix(&[0xef, 0xbb, 0xbf][..]).unwrap_or(data);
    let text = std::str::from_utf8(bytes).map_err(|e| not_xml(&e.to_string()))?;
    let doc = roxmltree::Document::parse(text).map_err(|e| not_xml(&e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "lexml" || root.tag_name().namespace().is_some() {
        return Err(ToscRefused(
            "Not a TouchOSC layout (.tosc) file.".to_owned(),
        ));
    }
    let mut rows = Vec::new();
    let mut skipped = Vec::new();
    for elem in children(root, "node") {
        walk(&Node::new(elem, None, 0), &mut rows, &mut skipped, 0)?;
    }
    Ok((rows, skipped))
}

/// `parse(path)`: the rows and the notes for what was skipped, or why the file is refused.
pub fn parse(path: &Path) -> Result<(Vec<ToscRow>, Vec<String>), ToscRefused> {
    parse_xml(&read(path)?)
}

#[cfg(test)]
pub(crate) mod tests;
