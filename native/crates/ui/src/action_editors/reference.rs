// SPDX-License-Identifier: GPL-3.0-only

//! The Reference editor (`action_plugins/reference/model.py`): the list of actions it offers
//! (`actions`: ancestors left out, only the input's behaviour, each action once under the
//! first input that holds it as "[mode] device - input › action", inputs sorted with numbers
//! by value) and the two flows that replace the placeholder (`referenceAction`,
//! `duplicateAction`). No Qt.
//!
//! Part b (the Qt model) must:
//! - give [`ReferenceEditor::actions`] the library's actions (`actions_by_predicate`
//!   reads: every action with its children), the pick list as a closure over the library's
//!   `pick_list(selector, self.data, item)` (the library owns what "mine + in use" means), the
//!   pane's input (`item`, in a pane its draft) and the library's inputs (`_inputs()`, the
//!   item among them flagged `is_item`), with each input's shown names from
//!   `references.place_parts` and its root action ids from `Profile.roots_of`;
//! - keep the returned [`Listing`] as the list handed to QML: a listing with `reused: true`
//!   is the one it already holds, a new one replaces it (the old one is `deleteLater()`d and
//!   its selected value is kept in the new one by the rule here);
//! - for `referenceAction`/`duplicateAction`, perform the [`Effect::Backend`] lines in the
//!   order given, passing in what `library.get_action`, `library.adopt` and `library.duplicate`
//!   answered (a missing action makes `get_action` log `Invalid key for library action: <id>`,
//!   done here when `exists` is false); none of them emits a Qt signal.

use std::collections::HashSet;

use gremlin_core::pytext;

use super::condition::{py_int_base, It};
use super::{Effect, Outcome, SlotError};

/// The library's `pick_list`: the actions it offers for a selector.
pub type PickList<'a> = dyn Fn(&dyn Fn(&Act) -> bool) -> Vec<Act> + 'a;

/// One action of the library, as the list needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub id: String,
    pub tag: String,
    pub behavior: It,
    pub label: String,
    pub icon: String,
    /// `get_actions()[0]` ids.
    pub children: Vec<String>,
}

/// One input of the profile: the shown names of `references.place_parts` and its roots.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub mode: String,
    pub device: String,
    pub name: String,
    pub uid: String,
    /// `Profile.roots_of([input])` ids.
    pub roots: Vec<String>,
    /// This is the input being edited (it is listed first among equals).
    pub is_item: bool,
}

/// One entry of the list handed to QML.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub value: String,
    pub icon: String,
}

/// The list handed to QML (`LabelValueSelectionModel`) and the selection it keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// The row QML selected (`_current_index`).
    pub selected: usize,
    /// This is the listing the editor already held.
    pub reused: bool,
}

/// One part of `natural_key`: text casefolded, or a number by value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Text(String),
    /// Digits without leading zeros: shorter is smaller, then by digits.
    Num(usize, String),
}

/// `natural_key(text)`: numbers by value, capitals ignored (`str.casefold`), the text itself
/// breaks ties. Digits are Python's `\d`: every script's decimal digits.
fn natural_key(text: &str) -> (Vec<Part>, String) {
    let mut parts = Vec::new();
    let mut run = String::new();
    let mut digits = false;
    let flush = |run: &mut String, digits: bool, parts: &mut Vec<Part>| {
        if digits {
            let ascii: String = run
                .chars()
                .filter_map(|c| pytext::decimal_digit(c).and_then(|d| char::from_digit(d, 10)))
                .collect();
            let t = ascii.trim_start_matches('0');
            let t = if t.is_empty() { "0" } else { t };
            parts.push(Part::Num(t.len(), t.to_owned()));
        } else {
            parts.push(Part::Text(pytext::casefold(run)));
        }
        run.clear();
    };
    // Python's split puts a (possibly empty) text part first, then alternates.
    if text
        .chars()
        .next()
        .is_some_and(|c| pytext::decimal_digit(c).is_some())
    {
        parts.push(Part::Text(String::new()));
    }
    for c in text.chars() {
        let is_digit = pytext::decimal_digit(c).is_some();
        if !run.is_empty() && is_digit != digits {
            flush(&mut run, digits, &mut parts);
        }
        digits = is_digit;
        run.push(c);
    }
    if !run.is_empty() {
        flush(&mut run, digits, &mut parts);
    }
    // Text must end the alternation like `re.split`: a trailing number is followed by "".
    if matches!(parts.last(), Some(Part::Num(..))) {
        parts.push(Part::Text(String::new()));
    }
    if parts.is_empty() {
        parts.push(Part::Text(String::new()));
    }
    (parts, text.to_owned())
}

/// `uuid.UUID(text)` then `str()`: lower-case with hyphens. The 32 characters go through
/// Python's `int(hex, 16)` (sign, `0x`, spaces, underscores), then must fit 128 bits.
fn py_uuid(text: &str) -> Result<String, SlotError> {
    let hex = text.replace("urn:", "").replace("uuid:", "");
    let hex = hex.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if hex.chars().count() != 32 {
        return Err(SlotError::new(
            "ValueError",
            "badly formed hexadecimal UUID string",
        ));
    }
    let n = py_int_base(&hex, 16).map_err(|e| SlotError::new("ValueError", e))?;
    if n < 0 {
        return Err(SlotError::new(
            "ValueError",
            "int is out of range (need a 128-bit value)",
        ));
    }
    let h = format!("{n:032x}");
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    ))
}

/// The editor of one Reference action.
#[derive(Default)]
pub struct ReferenceEditor {
    held: Option<Listing>,
    out: Vec<Effect>,
}

impl ReferenceEditor {
    pub fn new() -> Self {
        Self::default()
    }

    fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Outcome<T> {
        self.out.clear();
        let result = f(self);
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    /// QML selected a row of the list (`_current_index`).
    pub fn select(&mut self, row: usize) {
        if let Some(l) = &mut self.held {
            l.selected = row;
        }
    }

    /// The ids of the actions that hold `own` (the ancestors), found as the library says.
    fn ancestors(own: &str, library: &[Act]) -> HashSet<String> {
        let mut found: HashSet<String> = HashSet::new();
        let mut queue = vec![own.to_owned()];
        while !queue.is_empty() {
            let aid = queue.remove(0);
            for a in library {
                if a.children.contains(&aid) && found.insert(a.id.clone()) {
                    queue.push(a.id.clone());
                }
            }
        }
        found
    }

    /// `actions`: the list to pick from. `pick` is the library's `pick_list` over the
    /// selector it is given.
    #[allow(clippy::too_many_arguments)]
    pub fn actions(
        &mut self,
        own_id: &str,
        behavior: &str,
        library: &[Act],
        pick: &PickList,
        item: Option<&Input>,
        inputs: &[Input],
    ) -> Outcome<Listing> {
        self.run(|s| {
            let ancestors = Self::ancestors(own_id, library);
            let Some(wanted) = It::from_name(behavior) else {
                let text = "Invalid type in lookup";
                s.out.push(Effect::Log("ERROR", text.to_owned()));
                return Err(SlotError::gremlin(text));
            };
            let selector = |a: &Act| {
                a.tag != "reference"
                    && a.tag != "root"
                    && a.behavior == wanted
                    && !ancestors.contains(&a.id)
            };
            let picked = pick(&selector);
            let entries = placed(&picked, item, inputs, library);
            Ok(s.hold(entries))
        })
    }

    /// `reuse_or_replace_selection_model`: the list held when it has the same entries, else
    /// a new one that keeps the selected value when the new entries have it.
    fn hold(&mut self, entries: Vec<Entry>) -> Listing {
        if let Some(cur) = &self.held {
            if cur.entries == entries {
                return Listing {
                    reused: true,
                    ..cur.clone()
                };
            }
        }
        let mut selected = 0;
        if let Some(cur) = &self.held {
            if let Some(old) = cur.entries.get(cur.selected) {
                if let Some(at) = entries.iter().position(|e| e.value == old.value) {
                    selected = at;
                }
            }
        }
        let listing = Listing {
            entries,
            selected,
            reused: false,
        };
        self.held = Some(listing.clone());
        listing
    }

    /// `_replace_reference(action)`.
    fn replace(&mut self, id: &str) {
        self.out
            .push(Effect::Backend("binding.append_action", id.to_owned()));
        self.out
            .push(Effect::Backend("binding.remove_action", String::new()));
    }

    /// `referenceAction(value)`: `exists` is whether the library has the action, `adopted`
    /// the id `library.adopt` answers.
    pub fn reference_action(&mut self, value: &str, exists: bool, adopted: &str) -> Outcome {
        self.run(|s| {
            let id = py_uuid(value)?;
            s.out
                .push(Effect::Backend("library.get_action", id.clone()));
            if !exists {
                let text = format!("Invalid key for library action: {id}");
                s.out.push(Effect::Log("ERROR", text.clone()));
                return Err(SlotError::gremlin(text));
            }
            s.out.push(Effect::Backend("library.adopt", id));
            s.replace(adopted);
            Ok(())
        })
    }

    /// `duplicateAction(value)`: `duplicate` is the id `library.duplicate` answers (`None`
    /// when it can't).
    pub fn duplicate_action(
        &mut self,
        value: &str,
        exists: bool,
        duplicate: Option<&str>,
    ) -> Outcome {
        self.run(|s| {
            let id = py_uuid(value)?;
            s.out
                .push(Effect::Backend("library.get_action", id.clone()));
            if !exists {
                let text = format!("Invalid key for library action: {id}");
                s.out.push(Effect::Log("ERROR", text.clone()));
                return Err(SlotError::gremlin(text));
            }
            s.out.push(Effect::Backend("library.duplicate", id));
            let Some(new) = duplicate else {
                let text = "Reference: this action can't be duplicated.";
                s.out.push(Effect::Log("ERROR", text.to_owned()));
                return Err(SlotError::gremlin(text));
            };
            s.replace(new);
            Ok(())
        })
    }
}

/// `reachable(roots)`: every action of these trees once, parents first.
fn reachable<'a>(roots: &[String], library: &'a [Act]) -> Vec<&'a Act> {
    let mut found: Vec<&Act> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut pending: Vec<&str> = roots.iter().map(String::as_str).collect();
    while !pending.is_empty() {
        let id = pending.remove(0);
        let Some(action) = library.iter().find(|a| a.id == id) else {
            continue;
        };
        if !seen.insert(action.id.as_str()) {
            continue;
        }
        found.push(action);
        pending.extend(action.children.iter().map(String::as_str));
    }
    found
}

/// `_placed(actions, item)`.
fn placed(actions: &[Act], item: Option<&Input>, inputs: &[Input], library: &[Act]) -> Vec<Entry> {
    let mut order: Vec<&Input> = item.into_iter().collect();
    order.extend(inputs.iter().filter(|i| !i.is_item));
    order.sort_by_cached_key(|e| {
        (
            natural_key(&e.mode),
            natural_key(&e.device),
            e.uid.clone(),
            natural_key(&e.name),
        )
    });
    let mut found: Vec<Entry> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for entry in order {
        let place = format!("[{}] {} - {}", entry.mode, entry.device, entry.name);
        for action in reachable(&entry.roots, library) {
            if !actions.iter().any(|a| a.id == action.id) || seen.contains(action.id.as_str()) {
                continue;
            }
            seen.insert(action.id.as_str());
            found.push(Entry {
                label: format!("{place} \u{203a} {}", action.label),
                value: action.id.clone(),
                icon: action.icon.clone(),
            });
        }
    }
    for a in actions {
        if !seen.contains(a.id.as_str()) {
            found.push(Entry {
                label: a.label.clone(),
                value: a.id.clone(),
                icon: a.icon.clone(),
            });
        }
    }
    found
}

#[cfg(test)]
mod tests;
