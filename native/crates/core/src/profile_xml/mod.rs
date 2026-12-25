// SPDX-License-Identifier: GPL-3.0-only

//! Profile files: reading and writing the XML of a profile, format version 17 (16 S3): each
//! input's binding starts (`<binding>`, the control's box) with their places, gate places and
//! connections, the library's boxes (`<action>`) with their settings, places, connections and
//! lanes, and each mode lane's inherited chip place. The older
//! layouts are the one-time converter's (16 S279).
//!
//! User decision 3a (`claude/plans/rust-port.md`): the saved file keeps its
//! MEANING, not its layout. Values are kept as the text they were read as, so
//! The old number spellings (`1e-05`, `inf`, `True`) survive a save; a value
//! the program changes is written with [`crate::py_repr::float_repr`] / [`py_bool`].
//!
//! Every box is an [`Element`] tree kept as read, so known and unknown kinds both
//! round-trip with their connections and places (16 S5). Raw XML with mixed content is
//! written without added indentation, so repeated saves do not grow it (to-do 168, quirk Q1).

mod read;
mod write;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_v17;

pub(crate) use read::{canonical_ids, read_input, OLD_VERSIONS};
pub use read::{
    is_new_layout, is_old_layout, mode_warnings, parse_element, read, read_with_fresh_ids,
    read_with_warnings, MAX_DEPTH,
};
pub(crate) use write::qualify_namespaces;
#[cfg(test)]
pub use write::to_file_bytes;
pub use write::{document_text, input_element, write};

use crate::error::{GremlinError, Result};

/// The version a new profile is written with.
pub const CURRENT_VERSION: u32 = 17;
/// The tag of the Binding Flow Editor's own layout section ([`Profile::flow_layout`]), after
/// `<devices>`. A reader that doesn't know it leaves it alone.
pub const FLOW_LAYOUT: &str = "flow-layout";
/// The versions that can be read (04 S25).
pub const READABLE_VERSIONS: [u32; 1] = [17];

const BOM: char = '\u{feff}';

/// What a load warning says the reader did (H9, the lead 2026-12-24): each warning declares its
/// kind where it is made, so a new warning can't slip through unmarked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningKind {
    /// The reader changed something to read the file (a fresh id, a mode made top-level, a
    /// setting replaced): a save writes the change.
    Repaired,
    /// The reader left something of the file out (a connection, a mode listed twice).
    Dropped,
    /// What the file holds is kept as it is; the warning only says how it behaves.
    Note,
}

/// A load warning: its text, said on screen, and its [`WarningKind`]. The only way to make one
/// is [`LoadWarning::new`], which takes the kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadWarning {
    kind: WarningKind,
    text: String,
}

impl LoadWarning {
    pub fn new(kind: WarningKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    pub fn kind(&self) -> WarningKind {
        self.kind
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// True when the reader repaired or dropped something: what was read is not what the file
    /// holds.
    pub fn changes_what_was_read(&self) -> bool {
        self.kind != WarningKind::Note
    }
}

impl std::fmt::Display for LoadWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// One piece of an element's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// An XML element kept as read: tag, attributes in file order, content.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(tag: &str) -> Self {
        Self {
            tag: tag.to_owned(),
            ..Self::default()
        }
    }

    /// An element holding only `text`.
    pub fn with_text(tag: &str, text: &str) -> Self {
        let mut element = Self::new(tag);
        element.set_text(text);
        element
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// Sets an attribute, keeping its place when it already exists.
    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|(key, _)| key == name) {
            Some(slot) => slot.1 = value.to_owned(),
            None => self.attributes.push((name.to_owned(), value.to_owned())),
        }
    }

    /// The child elements, in order.
    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    /// The first child element named `tag`.
    pub fn child(&self, tag: &str) -> Option<&Element> {
        self.elements().find(|element| element.tag == tag)
    }

    /// The text of an element with no child elements ("" when empty); None
    /// when it has child elements.
    pub fn text(&self) -> Option<String> {
        let mut out = String::new();
        for node in &self.children {
            match node {
                Node::Text(text) => out.push_str(text),
                Node::Element(_) => return None,
            }
        }
        Some(out)
    }

    /// Replaces the content with `text` ("" leaves the element empty).
    pub fn set_text(&mut self, text: &str) {
        self.children.clear();
        if !text.is_empty() {
            self.children.push(Node::Text(text.to_owned()));
        }
    }

    /// Writes a changed float value in its `str()` form.
    pub fn set_float(&mut self, value: f64) {
        self.set_text(&crate::py_repr::float_repr(value));
    }

    /// Writes a changed bool value in its `str()` form.
    pub fn set_bool(&mut self, value: bool) {
        self.set_text(py_bool(value));
    }

    fn child_text(&self, tag: &str) -> Option<String> {
        self.child(tag).and_then(Element::text)
    }

    fn required_text(&self, tag: &str) -> Result<String> {
        self.child_text(tag)
            // A missing entry is a profile error here (logged when made).
            .ok_or_else(|| GremlinError::profile(format!("<{}> has no <{tag}> entry", self.tag)))
    }

    fn is_mixed(&self) -> bool {
        let has_text = self.children.iter().any(|n| matches!(n, Node::Text(_)));
        has_text && self.elements().next().is_some()
    }
}

/// One mode; `parent` names the mode it inherits from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mode {
    pub name: String,
    pub parent: Option<String>,
}

/// One binding start of an input (`<binding>`): the control's box (16 S70, S85; 04 S69). Its
/// place among its input's starts, from 1, is its `BindingId.n`. The default is for filling a
/// literal's layout parts (no place, whole gate leaders); its id and Treat as are always given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Binding {
    pub id: String,
    /// Treat as.
    pub behavior: String,
    /// Axis- or hat-as-button settings, kept as read.
    pub virtual_button: Option<Element>,
    /// The Note ("" when there is none).
    pub note: String,
    /// The plugin command it was made from, `<plugin id>:<command id>` (15 S10), when it was.
    pub plugin_command: Option<String>,
    pub place: Option<crate::flow::Place>,
    /// Its Mode and Claim gates' places, each from `place` (`<place gate>`, D-16-MOVE-ANY).
    pub gate_places: crate::flow::GatePlaces,
    /// The size the person gave its control box (`w`, `h` on its `<place>`, gates pass 31 a).
    pub size: crate::flow::SavedSize,
    /// The sizes the person gave its gates (on their `<place gate>`).
    pub gate_sizes: crate::flow::GateSizes,
    /// The leaders into its Mode and Claim gates (`<gate-leader>`, gates pass 35 a): while one
    /// is not whole the binding is cut and the Run follows nothing from it.
    pub gate_leaders: crate::flow::GateLeaders,
    /// Its connections, from its one point `out`, in order; `from` is `id`.
    pub connections: Vec<crate::flow::BoxConnection>,
}

/// One bound input (`<input>`); values are the text as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub device_id: String,
    pub input_type: String,
    pub mode: String,
    pub input_id: String,
    pub osc_uid: Option<String>,
    pub bindings: Vec<Binding>,
    pub action_name: String,
}

/// One entry of the device list (`<device>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub device_id: String,
    pub device_name: String,
}

/// A profile file as a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The version read; a new profile has [`CURRENT_VERSION`].
    pub version: u32,
    pub inputs: Vec<Input>,
    /// `<settings>` kept as read.
    pub settings: Element,
    /// The boxes: the `<action>` elements of `<library>`, kept as read (settings, `<place>`,
    /// `<connect>`s and `<lane>`).
    pub library: Vec<Element>,
    /// Modes in the saved order (each parent before its children).
    pub modes: Vec<Mode>,
    /// The place of each mode lane's inherited chip (16 S74), by mode, a point on the chart's
    /// world plane (`<modes><place mode x y>`, D-16-MOVE-ANY, D-16-WORLD-CANVAS); a lane with
    /// none draws it at the left of its row.
    pub lane_places: std::collections::BTreeMap<String, crate::flow::Place>,
    /// The control boxes put on the chart with no binding yet, in the order put there (16 S63,
    /// D-16-FREE-CONTROL): layout entries at the end of `<inputs>`, never bindings (04 S68).
    pub free_controls: Vec<crate::flow::FreeControl>,
    /// FRAMES (pf9/frames, D-16-FRAMES): the chart's labelled frames, in the order drawn, each a
    /// rectangle on the chart's world plane (`<frames>`, written only when there is one).
    pub frames: Vec<crate::flow::Frame>,
    /// Leaders (to-do 272, 16 S3): the leaders with a free end, layout only (`<leaders>` after
    /// `<frames>`, written only when there is one); a leader with both ends on points is a
    /// `<connect>`.
    pub leaders: Vec<crate::flow::LooseLeader>,
    /// The Binding Flow Editor's views (16 S55, D-16-VIEWS): the Overview's checks, the views
    /// opened and the one shown (`<views>` after `<leaders>`, written only when not the default).
    /// A model keeps them outside its document (`ProfileModel::views`), so the text it compares
    /// never holds them; a file read and written outside a model keeps them.
    pub views: crate::flow::Views,
    /// GRID hook (D-16-NO-BANDS, 16 S339): the Flow Editor's ruler guides, layout entries after the
    /// free control boxes (`<inputs><place guide x>`, [`crate::flow::grid`]).
    pub guides: crate::flow::grid::Guides,
    /// `<scripts>` kept as read.
    pub scripts: Element,
    pub devices: Vec<Device>,
    /// `<flow-layout>` kept as read: the Binding Flow Editor's own layout choices (16 S70: the
    /// central boxes the person made, `flow_layout::joined`). None when the file has none; a
    /// profile without it is written as before.
    pub flow_layout: Option<Element>,
}

impl Default for Profile {
    /// A new profile (`test/golden_files/profile/empty.xml`).
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            inputs: Vec::new(),
            settings: default_settings(),
            library: Vec::new(),
            modes: vec![Mode {
                name: "Default".to_owned(),
                parent: None,
            }],
            lane_places: std::collections::BTreeMap::new(),
            free_controls: Vec::new(),
            frames: Vec::new(),
            leaders: Vec::new(),
            views: crate::flow::Views::default(),
            guides: crate::flow::grid::Guides::default(),
            scripts: Element::new("scripts"),
            devices: Vec::new(),
            flow_layout: None,
        }
    }
}

impl Profile {
    /// The box with this id.
    pub fn action(&self, id: &str) -> Option<&Element> {
        self.library.iter().find(|a| a.attribute("id") == Some(id))
    }

    /// `name` and the modes it inherits from, nearest first ([`mode_chain`]).
    pub fn mode_chain<'a>(&'a self, name: &'a str) -> Vec<&'a str> {
        mode_chain(name, |mode| {
            let found = self.modes.iter().find(|m| m.name == mode)?;
            Some(found.parent.as_deref())
        })
    }
}

/// The one rule of mode inheritance (04; 07 G12): `name`, then its parent, its parent's
/// parent... nearest first. `parent` gives a mode's parent (`Some(None)` for a top mode) and
/// `None` for a mode that does not exist. A mode that does not exist is its own chain
/// (`[name]`); a parent that does not exist ends the chain before it; the walk stops at the
/// first mode met twice (a parent loop).
pub fn mode_chain<'a>(
    name: &'a str,
    parent: impl Fn(&str) -> Option<Option<&'a str>>,
) -> Vec<&'a str> {
    let mut chain: Vec<&'a str> = vec![name];
    let mut next = parent(name).flatten();
    while let Some(mode) = next {
        if chain.contains(&mode) {
            break;
        }
        let Some(above) = parent(mode) else {
            break;
        };
        chain.push(mode);
        next = above;
    }
    chain
}

fn default_settings() -> Element {
    let mut settings = Element::new("settings");
    for (tag, text) in [
        ("startup-mode", "Last Active"),
        ("macro-default-delay", "0.05"),
        ("macro-delay-source", "options"),
    ] {
        settings
            .children
            .push(Node::Element(Element::with_text(tag, text)));
    }
    settings
}

/// A bool as its `str` text (`True` or `False`).
pub fn py_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}
