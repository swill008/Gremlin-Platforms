// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's views (16 S55, D-16-VIEWS, View pass 89 a-99 a): the Overview, with
//! the parts the person unchecked, and the control and device views opened from Setup, each
//! keeping its own zoom, pan and selected boxes, and which one is shown. They are saved in the
//! profile in their own section, `<views current>`, written only when they are not the default
//! (a profile with none is written as it was). Views are never part of what is compared
//! ([`super::strip_places`] takes the section out) and never mark the profile changed: the model
//! keeps them outside its document (`ProfileModel::views`).
//!
//! The one owner of a view's record, its id and its XML.

use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Node};

/// The profile's section of views (a child of `<profile>`).
pub const SECTION: &str = "views";
const VIEW: &str = "view";
const HIDE: &str = "hide";
const SELECT: &str = "select";
/// A new view's zoom, in percent.
pub const ZOOM: i32 = 100;
const OVERVIEW: &str = "overview";
const DEVICE: &str = "device";
const CONTROL: &str = "control";

/// What the Overview hides: the parts the person unchecked in Setup (95 a: a part the list
/// doesn't name is shown, so a new one arrives checked).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    /// Device ids, as the profile spells them.
    pub devices: Vec<String>,
    /// (device, "<input type> <input id>").
    pub controls: Vec<(String, String)>,
    /// Mode names.
    pub modes: Vec<String>,
    /// The Unbound group unchecked.
    pub unbound: bool,
    /// Unbound's mode groups unchecked, by mode name.
    pub unbound_modes: Vec<String>,
}

/// What a view draws: the Overview, one device's controls, or one control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Overview(Hidden),
    Device { device: String },
    Control { device: String, control: String },
}

/// One view: what it draws, its zoom (percent; the editor clamps it to 16 S102's range), its pan
/// (the chart's `panX`/`panY`, rounded) and its selected boxes, by id (leaders, spines and frames
/// are not kept).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewRecord {
    pub kind: ViewKind,
    pub zoom: i32,
    pub pan: (i32, i32),
    pub select: Vec<String>,
}

impl ViewRecord {
    /// A view of `kind` as it first opens: zoom [`ZOOM`], no pan, nothing selected.
    pub fn new(kind: ViewKind) -> Self {
        Self {
            kind,
            zoom: ZOOM,
            pan: (0, 0),
            select: Vec::new(),
        }
    }

    /// "overview", "<device>/" or "<device>/<control>".
    pub fn id(&self) -> String {
        match &self.kind {
            ViewKind::Overview(_) => OVERVIEW.to_owned(),
            ViewKind::Device { device } => format!("{device}/"),
            ViewKind::Control { device, control } => format!("{device}/{control}"),
        }
    }

    /// The id with the device in its canonical spelling: two records with the same key are one
    /// view.
    fn key(&self) -> String {
        match &self.kind {
            ViewKind::Overview(_) => OVERVIEW.to_owned(),
            ViewKind::Device { device } => format!("{}/", normalize_uuid(device)),
            ViewKind::Control { device, control } => {
                format!("{}/{}", normalize_uuid(device), control.trim())
            }
        }
    }
}

/// The views in the order opened, the Overview always first, and the one shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Views {
    pub list: Vec<ViewRecord>,
    pub current: usize,
}

impl Default for Views {
    /// The Overview with everything checked, shown at zoom [`ZOOM`] with no pan.
    fn default() -> Self {
        Self {
            list: vec![ViewRecord::new(ViewKind::Overview(Hidden::default()))],
            current: 0,
        }
    }
}

impl Views {
    /// Nothing to save: the Overview alone, with everything checked, no pan, no selection.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Makes the list whole: a view met twice is kept once (the first), the first Overview is
    /// moved to the front (one is added when there is none), and the view shown stays the same
    /// one; an index past the end is clamped to the last view.
    pub fn tidy(&mut self) {
        let shown = self.list.get(self.current).map(ViewRecord::key);
        let mut list: Vec<ViewRecord> = Vec::with_capacity(self.list.len() + 1);
        for record in self.list.drain(..) {
            if !list.iter().any(|kept| kept.key() == record.key()) {
                list.push(record);
            }
        }
        match list
            .iter()
            .position(|r| matches!(r.kind, ViewKind::Overview(_)))
        {
            Some(0) => {}
            Some(at) => {
                let overview = list.remove(at);
                list.insert(0, overview);
            }
            None => list.insert(0, ViewRecord::new(ViewKind::Overview(Hidden::default()))),
        }
        self.current = shown
            .and_then(|key| list.iter().position(|r| r.key() == key))
            .unwrap_or_else(|| self.current.min(list.len() - 1));
        self.list = list;
    }
}

/// The views of the profile's `<views>` section, tolerant: a `<view>` of no known kind or
/// without its device (or control) is left out, a bad number reads as the new view's, a view met
/// twice is kept once, the Overview is first, and `current` names the same view after that (a
/// view left out: the Overview; past the end: the last view). No section: the default.
pub fn views_of(section: Option<&Element>) -> Views {
    let Some(section) = section else {
        return Views::default();
    };
    let wanted = section
        .attribute("current")
        .and_then(|c| c.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let mut list = Vec::new();
    let mut current = None;
    let mut count = 0;
    for (at, node) in section.elements().filter(|e| e.tag == VIEW).enumerate() {
        count = at + 1;
        if let Some(record) = record_of(node) {
            if at == wanted {
                current = Some(list.len());
            }
            list.push(record);
        }
    }
    let left_out = current.is_none() && wanted < count;
    let mut views = Views {
        list,
        current: current.unwrap_or(usize::MAX),
    };
    views.tidy();
    if left_out {
        views.current = 0;
    }
    views
}

/// One `<view>`, or None when its kind or target is missing.
fn record_of(node: &Element) -> Option<ViewRecord> {
    let text = |name: &str| {
        node.attribute(name)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    let number = |name: &str, or: i32| {
        node.attribute(name)
            .and_then(|n| n.trim().parse::<i32>().ok())
            .unwrap_or(or)
    };
    let kind = match node.attribute("kind").map(str::trim)? {
        OVERVIEW => ViewKind::Overview(hidden_of(node)),
        DEVICE => ViewKind::Device {
            device: text(DEVICE)?,
        },
        CONTROL => ViewKind::Control {
            device: text(DEVICE)?,
            control: text(CONTROL)?,
        },
        _ => return None,
    };
    let mut select: Vec<String> = Vec::new();
    for id in node
        .elements()
        .filter(|e| e.tag == SELECT)
        .filter_map(|e| e.attribute("id"))
        .map(normalize_uuid)
        .filter(|id| !id.is_empty())
    {
        if !select.contains(&id) {
            select.push(id);
        }
    }
    Some(ViewRecord {
        kind,
        zoom: number("zoom", ZOOM),
        pan: (number("x", 0), number("y", 0)),
        select,
    })
}

/// The Overview's `<hide>` entries; one that names nothing known is left out, one met twice is
/// read once.
fn hidden_of(node: &Element) -> Hidden {
    fn push<T: PartialEq>(list: &mut Vec<T>, item: T) {
        if !list.contains(&item) {
            list.push(item);
        }
    }
    let mut hidden = Hidden::default();
    for hide in node.elements().filter(|e| e.tag == HIDE) {
        let text = |name: &str| {
            hide.attribute(name)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        };
        match (text(DEVICE), text(CONTROL)) {
            (Some(device), Some(control)) => push(&mut hidden.controls, (device, control)),
            (Some(device), None) => push(&mut hidden.devices, device),
            _ => {}
        }
        if let Some(mode) = text("mode") {
            push(&mut hidden.modes, mode);
        }
        if text("unbound").is_some() {
            hidden.unbound = true;
        }
        if let Some(mode) = text("unbound-mode") {
            push(&mut hidden.unbound_modes, mode);
        }
    }
    hidden
}

/// The `<views>` section of `views`; None when they are the default (a profile with none is
/// written as it was).
pub fn views_element(views: &Views) -> Option<Element> {
    if views.is_default() {
        return None;
    }
    let mut section = Element::new(SECTION);
    section.set_attribute("current", &views.current.to_string());
    for record in &views.list {
        section.children.push(Node::Element(record_element(record)));
    }
    Some(section)
}

fn record_element(record: &ViewRecord) -> Element {
    let mut node = Element::new(VIEW);
    match &record.kind {
        ViewKind::Overview(_) => node.set_attribute("kind", OVERVIEW),
        ViewKind::Device { device } => {
            node.set_attribute("kind", DEVICE);
            node.set_attribute(DEVICE, device);
        }
        ViewKind::Control { device, control } => {
            node.set_attribute("kind", CONTROL);
            node.set_attribute(DEVICE, device);
            node.set_attribute(CONTROL, control);
        }
    }
    for (name, value) in [
        ("zoom", record.zoom),
        ("x", record.pan.0),
        ("y", record.pan.1),
    ] {
        node.set_attribute(name, &value.to_string());
    }
    let mut child = |pairs: &[(&str, &str)], tag: &str| {
        let mut entry = Element::new(tag);
        for (name, value) in pairs {
            entry.set_attribute(name, value);
        }
        node.children.push(Node::Element(entry));
    };
    if let ViewKind::Overview(hidden) = &record.kind {
        for device in &hidden.devices {
            child(&[(DEVICE, device.as_str())], HIDE);
        }
        for (device, control) in &hidden.controls {
            child(
                &[(DEVICE, device.as_str()), (CONTROL, control.as_str())],
                HIDE,
            );
        }
        for mode in &hidden.modes {
            child(&[("mode", mode.as_str())], HIDE);
        }
        if hidden.unbound {
            child(&[("unbound", "all")], HIDE);
        }
        for mode in &hidden.unbound_modes {
            child(&[("unbound-mode", mode.as_str())], HIDE);
        }
    }
    for id in &record.select {
        child(&[("id", id.as_str())], SELECT);
    }
    node
}
