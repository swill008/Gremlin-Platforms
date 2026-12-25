// SPDX-License-Identifier: GPL-3.0-only

//! What a device file would do on this PC, for the question before an import, a copy or a
//! restore (08 S137, S139; 10 S69).

use serde_json::json;

use super::describe::{base_name, control_label, moved_actions};
use super::sounds::sound_in_file;
use super::*;
use crate::file_refs::{is_unlinked, shown};
use crate::library_copy::vjoy_sends;

/// A program or profile of the file that does nothing until it is linked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkFact {
    /// "program" or "profile".
    pub kind: String,
    /// The path as it came (`file_refs::shown`): the key of `Selection::links`.
    pub path: String,
    pub arguments: String,
    /// Where it is used: "Button 20 in Keys".
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub links: Vec<LinkFact>,
    /// Whole sentences: keys it types, addresses it sends to, sounds it brings, controls the
    /// vJoy here doesn't have.
    pub does: Vec<String>,
}

impl Facts {
    /// `{"links": [{kind, path, arguments, inputs}], "does": [text]}`.
    pub fn to_value(&self) -> Value {
        let links: Vec<Value> = self
            .links
            .iter()
            .map(|l| json!({"kind": l.kind, "path": l.path, "arguments": l.arguments, "inputs": l.inputs}))
            .collect();
        json!({"links": links, "does": self.does})
    }
}

/// An input the file's actions are on (also the control a flow is inserted onto).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) mode: String,
    pub(crate) kind: &'static str,
    pub(crate) number: i64,
    /// "Button 20", "X Axis".
    pub(crate) label: String,
}

/// What an action names, and the inputs (by their place in the plan) that reach it.
type Use = (PackRef, Vec<usize>);

/// "a, b and c".
pub(crate) fn and_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Controls by name, each kind by number: "Button 1, Button 2 and Hat 1". Four or more buttons
/// or hats in a row are "Button 65 to Button 128".
pub(crate) fn named(controls: &[(&str, i64, String)]) -> String {
    let mut kinds: Vec<&str> = Vec::new();
    for (kind, _, _) in controls {
        if !kinds.contains(kind) {
            kinds.push(kind);
        }
    }
    let mut parts: Vec<String> = Vec::new();
    for kind in kinds {
        let of_kind: BTreeMap<i64, &String> = controls
            .iter()
            .filter(|(k, _, _)| *k == kind)
            .map(|(_, number, label)| (*number, label))
            .collect();
        let mut runs: Vec<Vec<(i64, &String)>> = Vec::new();
        for (number, label) in of_kind {
            let before = runs
                .last()
                .and_then(|run| run.last())
                .map(|(held, _)| *held);
            match runs.last_mut() {
                Some(run) if before == Some(number - 1) => run.push((number, label)),
                _ => runs.push(vec![(number, label)]),
            }
        }
        for run in runs {
            match run.as_slice() {
                [(_, first), .., (_, last)]
                    if run.len() > 3 && matches!(kind, "button" | "hat") =>
                {
                    parts.push(format!("{first} to {last}"));
                }
                all => parts.extend(all.iter().map(|(_, label)| (*label).clone())),
            }
        }
    }
    and_list(&parts)
}

/// The inputs by mode: "Button 1 and Button 2 in Keys; Button 4 in Default".
fn where_text(places: &[&Place]) -> String {
    let mut modes: Vec<&str> = Vec::new();
    for place in places {
        if !modes.contains(&place.mode.as_str()) {
            modes.push(&place.mode);
        }
    }
    let of_mode = |mode: &str| {
        let controls: Vec<(&str, i64, String)> = places
            .iter()
            .filter(|p| p.mode == mode)
            .map(|p| (p.kind, p.number, p.label.clone()))
            .collect();
        format!("{} in {mode}", named(&controls))
    };
    let texts: Vec<String> = modes.into_iter().map(of_mode).collect();
    texts.join("; ")
}

impl PackImport<'_> {
    /// What the plan's actions do here: the programs and profiles that wait to be linked, the
    /// keys they type, the addresses they send to, the sounds they play and what the vJoy here
    /// doesn't have.
    pub fn facts(&self, loaded: &Loaded, plan: &Plan, selection: &Selection) -> Facts {
        let places: Vec<Option<Place>> = plan.inputs.iter().map(|b| self.place_of(b)).collect();
        let uses = uses_of(plan);
        let at = |inputs: &[usize]| -> Vec<&Place> {
            inputs.iter().filter_map(|n| places[*n].as_ref()).collect()
        };
        let mut facts = Facts::default();
        let mut typed: Vec<usize> = Vec::new();
        let mut addresses: Vec<String> = Vec::new();
        let mut brought: Vec<String> = Vec::new();
        let mut played: Vec<String> = Vec::new();
        for (found, inputs) in &uses {
            match found {
                PackRef::Program { path, arguments } => {
                    facts.link("program", path, arguments, &at(inputs), selection);
                }
                PackRef::Profile(path) => {
                    facts.link("profile", path, "", &at(inputs), selection);
                }
                PackRef::Keys => typed.extend(inputs),
                PackRef::OscTarget { id, .. } => {
                    if let Some(text) = self.address_of(plan, id) {
                        if !addresses.contains(&text) {
                            addresses.push(text);
                        }
                    }
                }
                PackRef::Sound(path) => {
                    if let Some((name, _)) = sound_in_file(loaded, &plan.exported_guid, path) {
                        if !brought.contains(name) {
                            brought.push(name.clone());
                        }
                        continue;
                    }
                    let missing = if self.sound_file_here(path).is_some() {
                        ""
                    } else {
                        " (not on this PC)"
                    };
                    let text = format!("Plays a sound: {}{missing}", shown(path));
                    if !played.contains(&text) {
                        played.push(text);
                    }
                }
                _ => {}
            }
        }
        if !typed.is_empty() {
            let text = where_text(&at(&typed));
            facts.does.push(format!("Types keys: {text}"));
        }
        facts.does.extend(addresses);
        if !brought.is_empty() {
            let noun = if brought.len() == 1 {
                "sound"
            } else {
                "sounds"
            };
            let names = and_list(&brought);
            let count = brought.len();
            facts.does.push(format!("Brings {count} {noun}: {names}"));
        }
        facts.does.extend(played);
        facts
            .does
            .extend(self.missing_on_vjoy(loaded, plan, selection));
        facts
    }

    fn place_of(&self, block: &str) -> Option<Place> {
        let node = parse_element(block).ok()?;
        let (kind, number) = input_ref(&node)?;
        let mode = find_text(&node, "mode").filter(|m| !m.is_empty());
        Some(Place {
            mode: mode.unwrap_or_else(|| "Default".to_owned()),
            kind: kind.name(),
            number: i64::try_from(number).unwrap_or(i64::MAX),
            label: control_label(&node, self.world)
                .unwrap_or_else(|| format!("{} {number}", capitalize(kind.name()))),
        })
    }

    /// Where a Send OSC target sends once the file is in: the target here, else the one the
    /// file adds.
    fn address_of(&self, plan: &Plan, id: &str) -> Option<String> {
        let id = plan.osc_target_moves.get(id).map_or(id, String::as_str);
        let here = self.world.osc_targets();
        let row = here
            .iter()
            .chain(&plan.osc_targets)
            .find(|row| row.get("id").map(py_str).as_deref() == Some(id))?;
        let host = first_text(&[row.get("host")]);
        let port = first_text(&[row.get("port")]);
        Some(format!(
            "Sends to a network address: {host}, port {port} (Send OSC)"
        ))
    }

    /// The vJoy controls the actions send to, once the outputs are where they are put, that
    /// the vJoy here doesn't have. A vJoy that isn't here at all is said with the drivers.
    fn missing_on_vjoy(&self, loaded: &Loaded, plan: &Plan, selection: &Selection) -> Vec<String> {
        let moves = output_moves(&loaded.outputs, &selection.outputs, &|n| {
            self.store.folder_name_for(n)
        });
        let mut sends: BTreeMap<i64, BTreeSet<(usize, i64)>> = BTreeMap::new();
        for block in moved_actions(&plan.actions, &moves) {
            let Ok(node) = parse_element(&block) else {
                continue;
            };
            for (vjoy, kind, number) in vjoy_sends(&node) {
                // Map to vJoy treats keys as buttons.
                let kind = match kind.trim().to_lowercase().as_str() {
                    "button" | "key" => 0,
                    "axis" => 1,
                    "hat" => 2,
                    _ => continue,
                };
                if number > 0 {
                    sends.entry(vjoy).or_default().insert((kind, number));
                }
            }
        }
        let mut said = Vec::new();
        for (vjoy, controls) in sends {
            let Some(has) = self.vjoy_limits(vjoy) else {
                continue;
            };
            let missing: Vec<(&str, i64, String)> = controls
                .into_iter()
                .map(|(kind, number)| (["button", "axis", "hat"][kind], number))
                .filter(|(kind, number)| !has.get(*kind).is_some_and(|h| h.contains(number)))
                .map(|(kind, number)| (kind, number, base_name(kind, &number.to_string(), false)))
                .collect();
            if missing.is_empty() {
                continue;
            }
            let them = if missing.len() == 1 { "it" } else { "them" };
            said.push(format!(
                "vJoy {vjoy} here doesn't have {}. Actions that send to {them} do nothing.",
                named(&missing)
            ));
        }
        said
    }
}

impl Facts {
    /// A program or profile the actions at `places` start. One a saved setup keeps linked is
    /// nothing to ask about. The plan before inserting a flow words its links by this one
    /// rule too (16 S197, 08 S149: `keep_links` false, so each one shows Link...).
    pub(crate) fn link(
        &mut self,
        kind: &str,
        path: &str,
        arguments: &str,
        places: &[&Place],
        selection: &Selection,
    ) {
        if path.trim().is_empty() || (selection.keep_links && !is_unlinked(path)) {
            return;
        }
        let path = shown(path);
        let same = self
            .links
            .iter()
            .position(|l| l.kind == kind && l.path == path && l.arguments == arguments);
        let at = same.unwrap_or_else(|| {
            self.links.push(LinkFact {
                kind: kind.to_owned(),
                path,
                arguments: arguments.to_owned(),
                inputs: Vec::new(),
            });
            self.links.len() - 1
        });
        for place in places {
            let text = format!("{} in {}", place.label, place.mode);
            if !self.links[at].inputs.contains(&text) {
                self.links[at].inputs.push(text);
            }
        }
    }
}

/// Everything the plan's actions name, with the inputs that reach it through any action (the
/// one list of ids, [`ids_in`]).
fn uses_of(plan: &Plan) -> Vec<Use> {
    let blocks: HashMap<String, usize> = plan
        .actions
        .iter()
        .enumerate()
        .filter_map(|(n, block)| Some((block_id(block)?, n)))
        .collect();
    let below: Vec<Vec<String>> = plan.actions.iter().map(|b| ids_in(b)).collect();
    let names: Vec<Vec<PackRef>> = plan.actions.iter().map(|b| refs_of(b)).collect();
    let mut uses: Vec<Use> = Vec::new();
    for (input, block) in plan.inputs.iter().enumerate() {
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut pending = ids_in(block);
        while let Some(id) = pending.pop() {
            if let Some(n) = blocks.get(&id).copied() {
                if seen.insert(n) {
                    pending.extend(below[n].iter().cloned());
                }
            }
        }
        for found in seen.into_iter().flat_map(|n| &names[n]) {
            match uses.iter_mut().find(|(held, _)| held == found) {
                Some((_, inputs)) if inputs.last() == Some(&input) => {}
                Some((_, inputs)) => inputs.push(input),
                None => uses.push((found.clone(), vec![input])),
            }
        }
    }
    uses
}
