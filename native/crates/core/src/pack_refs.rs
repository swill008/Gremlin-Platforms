// SPDX-License-Identifier: GPL-3.0-only

//! What an action names outside itself (08 S117-S120): the one list Export, the import window
//! and Import use for a stick, a vJoy, an Xbox pad, a Logical Device or OSC input, an OSC
//! target, a mode, or a file on the PC. A new action that names something is added here only.

use std::collections::BTreeMap;

use crate::action_write::{first_property, py_uuid};
use crate::event::{UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use crate::file_refs::{shown, unlink, Places};
use crate::modules::UUID_OSC;
use crate::profile_model::actions::et_tostring;
use crate::profile_xml::{parse_element, Element, Node};
use crate::pyfloat::python_int;

/// A stick that was never chosen.
const NO_DEVICE: &str = "00000000-0000-0000-0000-000000000000";

/// One thing an action names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackRef {
    /// A stick by its device id (lower case, with dashes).
    Stick(String),
    Vjoy(i64),
    Xbox(i64),
    /// A Logical Device input: its permanent id, its kind ("axis", "button", "hat"; "" when the
    /// action doesn't say) and its number (0 when it doesn't say).
    Logical {
        uid: String,
        kind: String,
        number: i64,
    },
    /// An OSC input, the same way.
    Osc {
        uid: String,
        kind: String,
        number: i64,
    },
    /// A Send OSC target: id and name.
    OscTarget {
        id: String,
        name: String,
    },
    /// A mode a Change Mode goes to.
    Mode(String),
    /// A program, and what it is started with.
    Program {
        path: String,
        arguments: String,
    },
    /// The action types keys (Map to Keyboard, a Macro's key steps).
    Keys,
    /// A sound file or profile on the PC.
    Sound(String),
    Profile(String),
}

/// What [`rewrite`] puts in place of what an action names (missing: left as it is).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefMoves {
    pub sticks: BTreeMap<String, String>,
    pub vjoys: BTreeMap<i64, i64>,
    pub xboxes: BTreeMap<i64, i64>,
    pub modes: BTreeMap<String, String>,
    pub osc_targets: BTreeMap<String, String>,
    pub files: FileMoves,
}

/// What [`rewrite`] does with the files an action names (see `file_refs`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileMoves {
    /// A sound's path -> the path it gets.
    pub sounds: BTreeMap<String, String>,
    /// Programs, their arguments, profiles and sounds lose what names the user (Export).
    pub hide: Option<Places>,
    /// Programs and profiles wait to be linked, except those in `linked` (Import).
    pub unlink: bool,
    /// The path in the file (as `file_refs::shown`) -> the file here the user linked it to.
    pub linked: BTreeMap<String, String>,
}

/// Everything one action block (`<action ...>` text) names, each once, in order.
pub fn refs_of(block: &str) -> Vec<PackRef> {
    let Ok(mut node) = parse_element(block) else {
        return Vec::new();
    };
    let moves = RefMoves::default();
    let mut walk = Walk::new(&moves);
    walk.action(&mut node);
    walk.found
}

/// The block with each thing it names moved. One pass: a swap (1 to 2, 2 to 1) is right.
pub fn rewrite(block: &str, moves: &RefMoves) -> String {
    if *moves == RefMoves::default() {
        return block.to_owned();
    }
    let Ok(mut node) = parse_element(block) else {
        return block.to_owned();
    };
    let mut walk = Walk::new(moves);
    walk.action(&mut node);
    if walk.changed {
        et_tostring(&node)
    } else {
        block.to_owned()
    }
}

/// C3 (Q3c): the Logical Device uids the action names, in the one canonical (lower) case the
/// program writes them in, so every exact lookup (the editor's, the Run's, a script's) finds the
/// input they name. A uid's text changes only when its case or padding differs. True when one did. Called
/// by the one duplicate-id owner of every way in ([`crate::flow::fresh_duplicate_ids`]).
/// THE one canonical form of a Logical Device uid (C3): no spaces around it, and lower case, the
/// way the program writes them (as the import's own reading, `id_text`, takes it). The actions'
/// uids ([`lower_logical_uids`]) and the Logical Device file's two loads (`LogicalRows`,
/// `wiring::LogicalDevice`) all take it from here, so an action and its row match whatever case
/// or padding the file used. The text is the same when it already is in that form.
pub fn canonical_logical_uid(uid: &str) -> String {
    uid.trim().to_lowercase()
}

pub fn lower_logical_uids(action: &mut Element) -> bool {
    let moves = RefMoves::default();
    let mut walk = Walk::new(&moves);
    walk.lower_logical = true;
    walk.action(action);
    walk.changed
}

/// [`lower_logical_uids`] on an action block's text: the block as it is when no uid's case
/// differs, else written again. For a comparison made before the one owner runs (the import's
/// "same box already here?").
pub fn lower_logical_uids_in(block: &str) -> String {
    let Ok(mut node) = parse_element(block) else {
        return block.to_owned();
    };
    if lower_logical_uids(&mut node) {
        et_tostring(&node)
    } else {
        block.to_owned()
    }
}

/// One walk over an action: lists what it names and moves it, so the two never differ.
struct Walk<'a> {
    moves: &'a RefMoves,
    found: Vec<PackRef>,
    changed: bool,
    /// [`lower_logical_uids`]: a Logical Device uid is written in lower case.
    lower_logical: bool,
}

impl<'a> Walk<'a> {
    fn new(moves: &'a RefMoves) -> Walk<'a> {
        Walk {
            moves,
            found: Vec::new(),
            changed: false,
            lower_logical: false,
        }
    }

    /// The names are those the write hooks use (`actions/src/gmap_write/*.rs`).
    fn action(&mut self, node: &mut Element) {
        let tag = node.attribute("type").unwrap_or_default().to_owned();
        match tag.as_str() {
            "merge-axis" | "dual-axis-deadzone" => {
                self.axis(node, "axis1-guid", "axis1-axis");
                self.axis(node, "axis2-guid", "axis2-axis");
            }
            "condition" => each_below(node, "condition", &mut |c| self.condition(c)),
            "macro" => each_below(node, "macro-action", &mut |step| self.step(step)),
            "map-to-vjoy" => self.vjoy(node, "vjoy-device-id"),
            "map-to-xbox" => self.xbox(node),
            "map-to-logical-device" => {
                self.lower_value(node, "logical-input-uid");
                let uid = id_text(value(node, "logical-input-uid"));
                let kind = word(node, "logical-input-type");
                let number = number(node, "logical-input-id");
                self.add(PackRef::Logical { uid, kind, number });
            }
            "send-osc" => self.osc_target(node),
            "change-mode" => {
                // Previous and Unwind go to no mode by name.
                let named = !matches!(
                    value(node, "change-type").as_deref(),
                    Some("Previous" | "Unwind")
                );
                each_below(node, "target-mode", &mut |t| self.mode(t, named));
            }
            "map-to-keyboard" => self.add(PackRef::Keys),
            "run-command" => {
                let arguments = value(node, "arguments").unwrap_or_default();
                if let Some(hidden) = self.hidden(&arguments) {
                    self.set(node, "arguments", &hidden);
                }
                if let Some(path) = self.linked_file(node, "executable") {
                    self.add(PackRef::Program { path, arguments });
                }
            }
            "play-sound" => self.sound(node),
            "load-profile" => {
                if let Some(path) = self.linked_file(node, "load-profile") {
                    self.add(PackRef::Profile(path));
                }
            }
            _ => {}
        }
    }

    fn add(&mut self, found: PackRef) {
        if !self.found.contains(&found) {
            self.found.push(found);
        }
    }

    fn set(&mut self, node: &mut Element, name: &str, text: &str) {
        self.changed |= set_value(node, name, text);
    }

    /// [`lower_logical_uids`]: the property's text in the canonical form, when it differs.
    fn lower_value(&mut self, node: &mut Element, name: &str) {
        let Some(text) = value(node, name).filter(|_| self.lower_logical) else {
            return;
        };
        let lower = canonical_logical_uid(&text);
        if lower != text {
            self.set(node, name, &lower);
        }
    }

    /// [`lower_logical_uids`]: the attribute's text in the canonical form, when it differs.
    fn lower_attribute(&mut self, node: &mut Element, name: &str) {
        let Some(text) = node.attribute(name).filter(|_| self.lower_logical) else {
            return;
        };
        let lower = canonical_logical_uid(text);
        if lower != text {
            node.set_attribute(name, &lower);
            self.changed = true;
        }
    }

    /// An axis of a stick, or of the Logical Device or OSC by number or permanent id.
    fn axis(&mut self, node: &mut Element, guid: &str, axis: &str) {
        let text = value(node, axis).unwrap_or_default();
        let (number, uid) = match python_int(&text).filter(|n| u32::try_from(*n).is_ok()) {
            Some(n) => (n, String::new()),
            None => (0, py_uuid(text.trim()).unwrap_or_default()),
        };
        self.device(node, guid, uid, "axis".to_owned(), number);
    }

    /// A device by id: the Logical Device and OSC have the same id on every PC, so there
    /// it is the input that is named.
    fn device(&mut self, node: &mut Element, name: &str, uid: String, kind: String, number: i64) {
        let Some(text) = value(node, name) else {
            return;
        };
        let Some(id) = py_uuid(text.trim()) else {
            return;
        };
        match id.as_str() {
            NO_DEVICE | UUID_KEYBOARD => {}
            UUID_LOGICAL_DEVICE => self.add(PackRef::Logical { uid, kind, number }),
            UUID_OSC => self.add(PackRef::Osc { uid, kind, number }),
            _ => {
                let new = self
                    .moves
                    .sticks
                    .iter()
                    .find(|(old, _)| py_uuid(old.trim()).as_deref() == Some(id.as_str()))
                    .and_then(|(_, new)| py_uuid(new.trim()));
                if let Some(new) = new.filter(|new| *new != id) {
                    self.set(node, name, &spelled_like(&text, &new));
                }
                self.add(PackRef::Stick(id));
            }
        }
    }

    fn condition(&mut self, node: &mut Element) {
        match value(node, "condition-type").as_deref() {
            Some("joystick") => {
                for input in children(node, "input") {
                    let uid = id_text(value(input, "osc-uid"));
                    let (kind, number) = (word(input, "input-type"), number(input, "input-id"));
                    self.device(input, "device-guid", uid, kind, number);
                }
            }
            Some("vjoy") => self.vjoy(node, "vjoy-id"),
            // The mode test (16 S41) names modes in `<modes><mode>..</mode></modes>`.
            Some("current_mode") => {
                for modes in children(node, "modes") {
                    for entry in children(modes, "mode") {
                        self.mode_entry(entry);
                    }
                }
            }
            Some("logical_device") => {
                self.lower_value(node, "uid");
                let uid = id_text(value(node, "uid"));
                let (kind, number) = (word(node, "input-type"), number(node, "input-id"));
                self.add(PackRef::Logical { uid, kind, number });
            }
            _ => {}
        }
    }

    fn step(&mut self, node: &mut Element) {
        let tag = node.attribute("type").unwrap_or_default().to_owned();
        if tag == "logical-device" {
            self.lower_attribute(node, "uid");
        }
        let uid = id_text(node.attribute("uid").map(str::to_owned));
        let (kind, number) = (word(node, "input-type"), number(node, "input-id"));
        match tag.as_str() {
            "joystick" => self.device(node, "device-guid", uid, kind, number),
            "vjoy" => self.vjoy(node, "vjoy-id"),
            "logical-device" => self.add(PackRef::Logical { uid, kind, number }),
            "osc" => self.add(PackRef::Osc { uid, kind, number }),
            "key" => self.add(PackRef::Keys),
            _ => {}
        }
    }

    fn vjoy(&mut self, node: &mut Element, name: &str) {
        let Some(old) = value(node, name)
            .and_then(|t| python_int(&t))
            .filter(|n| *n > 0)
        else {
            return;
        };
        if let Some(new) = self.moves.vjoys.get(&old).copied() {
            self.set(node, name, &new.to_string());
        }
        self.add(PackRef::Vjoy(old));
    }

    /// A pad that is missing or out of range reads as the program reads it: 1 to 4.
    fn xbox(&mut self, node: &mut Element) {
        let old = value(node, "xbox-device-id")
            .and_then(|t| python_int(&t))
            .unwrap_or(1)
            .clamp(1, 4);
        if let Some(new) = self.moves.xboxes.get(&old).copied() {
            self.set(node, "xbox-device-id", &new.to_string());
        }
        self.add(PackRef::Xbox(old));
    }

    /// "reply" answers whoever sent: no target of OSC's list.
    fn osc_target(&mut self, node: &mut Element) {
        let id = value(node, "target").unwrap_or_default().trim().to_owned();
        if id.is_empty() || id == "reply" {
            return;
        }
        if let Some(new) = self.moves.osc_targets.get(&id).cloned() {
            self.set(node, "target", &new);
        }
        let name = value(node, "target-name").unwrap_or_default();
        self.add(PackRef::OscTarget { id, name });
    }

    fn mode(&mut self, node: &mut Element, named: bool) {
        let Some(name) = value(node, "name").filter(|n| !n.is_empty()) else {
            return;
        };
        if let Some(new) = self.moves.modes.get(&name).cloned() {
            self.set(node, "name", &new);
        }
        if named {
            self.add(PackRef::Mode(name));
        }
    }

    /// A mode of a mode test: the entry's own text, moved the way a Change Mode's name is.
    fn mode_entry(&mut self, entry: &mut Element) {
        let Some(name) = entry
            .text()
            .map(|t| t.trim().to_owned())
            .filter(|n| !n.is_empty())
        else {
            return;
        };
        if let Some(new) = self.moves.modes.get(&name).cloned() {
            entry.set_text(&new);
            self.changed = true;
        }
        self.add(PackRef::Mode(name));
    }

    /// The text without what names the user, when Export asks for that.
    fn hidden(&self, text: &str) -> Option<String> {
        Some(self.moves.files.hide.as_ref()?.hide(text))
    }

    /// A program or a profile: its path, moved. The answer is the path it had.
    fn linked_file(&mut self, node: &mut Element, name: &str) -> Option<String> {
        let old = value(node, name).filter(|p| !p.trim().is_empty())?;
        let mut new = self.hidden(&shown(&old)).unwrap_or_else(|| old.clone());
        if let Some(here) = self.moves.files.linked.get(&shown(&new)) {
            new.clone_from(here);
        } else if self.moves.files.unlink {
            new = unlink(&new);
        }
        self.set(node, name, &new);
        Some(old)
    }

    fn sound(&mut self, node: &mut Element) {
        let Some(old) = value(node, "filename").filter(|p| !p.trim().is_empty()) else {
            return;
        };
        let new = self.moves.files.sounds.get(&old).cloned();
        if let Some(new) = new.or_else(|| self.hidden(&old)) {
            self.set(node, "filename", &new);
        }
        self.add(PackRef::Sound(old));
    }
}

/// Every `<tag>` below the node, any depth, as the actions read them.
fn each_below(node: &mut Element, tag: &str, see: &mut dyn FnMut(&mut Element)) {
    for child in &mut node.children {
        let Node::Element(child) = child else {
            continue;
        };
        if child.tag == tag {
            see(child);
        }
        each_below(child, tag, see);
    }
}

fn children<'n>(node: &'n mut Element, tag: &'n str) -> impl Iterator<Item = &'n mut Element> + 'n {
    node.children.iter_mut().filter_map(move |n| match n {
        Node::Element(e) if e.tag == tag => Some(e),
        _ => None,
    })
}

fn value(node: &Element, name: &str) -> Option<String> {
    first_property(node, name)?.child("value")?.text()
}

/// A type word ("axis", "button", "hat"), lower case.
fn word(node: &Element, name: &str) -> String {
    value(node, name).unwrap_or_default().trim().to_lowercase()
}

fn number(node: &Element, name: &str) -> i64 {
    value(node, name)
        .and_then(|t| python_int(&t))
        .unwrap_or_default()
}

fn id_text(uid: Option<String>) -> String {
    uid.unwrap_or_default().trim().to_lowercase()
}

/// Sets the first property of this name; false when there is none, or it says so already.
fn set_value(node: &mut Element, name: &str, text: &str) -> bool {
    let property = children(node, "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name));
    let Some(property) = property else {
        return false;
    };
    let Some(held) = children(property, "value").next() else {
        return false;
    };
    if held.text().as_deref() == Some(text) {
        return false;
    }
    held.set_text(text);
    true
}

/// `new` (lower case, with dashes) in the spelling of `old`: braces, dashes and case.
pub(crate) fn spelled_like(old: &str, new: &str) -> String {
    let mut text = new.to_owned();
    if !old.contains('-') {
        text.retain(|c| c != '-');
    }
    let upper = old.chars().any(|c| c.is_ascii_uppercase());
    if upper && !old.chars().any(|c| c.is_ascii_lowercase()) {
        text = text.to_ascii_uppercase();
    }
    if old.trim().starts_with('{') {
        text = format!("{{{text}}}");
    }
    text
}

#[cfg(test)]
mod tests;
