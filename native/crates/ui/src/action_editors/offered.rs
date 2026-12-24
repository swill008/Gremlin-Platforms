// SPDX-License-Identifier: GPL-3.0-only

//! The kinds the Add Action Menu offers (05 S3, S4, S6, S8; 16 S47): the kinds that fit an input
//! type, in the person's order without the ones they hid, the first three as quick adds and the
//! rest under the registry's headings. No Qt. One rule decides the order and the hiding:
//! [`super::base::compatible_actions`].

use std::collections::HashMap;

use serde_json::Value;

use gremlin_core::action_registry::{self, Heading};
use gremlin_core::event::InputType;

use super::base::compatible_actions;

/// The headings in the order the menu shows them. A `match` over [`Heading`] in the tests fails
/// to compile when a heading is added and this list is not.
pub const HEADING_ORDER: [Heading; 4] = [
    Heading::MapTo,
    Heading::AxisAndHat,
    Heading::LogicAndTiming,
    Heading::Other,
];

/// How many kinds are quick adds.
const QUICK: usize = 3;

/// One kind of the menu: its tag and its shown name.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OfferedKind {
    pub tag: String,
    pub name: String,
}

/// The kinds under one heading.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OfferedGroup {
    pub title: String,
    pub kinds: Vec<OfferedKind>,
}

/// What the menu shows: the quick adds, then the rest by heading (not repeating the quick three).
/// Its JSON (serde) is `{quick: [{tag, name}], groups: [{title, kinds: [{tag, name}]}]}`: the form
/// the editor's panel, the menus and the rows' Insert read.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OfferedKinds {
    pub quick: Vec<OfferedKind>,
    pub groups: Vec<OfferedGroup>,
}

/// (shown name, tag) of the kinds that fit: `input` None is every kind (Fits off, 05 S4); a map to
/// vJoy only when `vjoy_output`.
fn fitting(input: Option<InputType>, vjoy_output: bool) -> Vec<(String, String)> {
    let all = default_list();
    match input {
        // The same list in the same order as Fits off, only the kinds that fit kept: a kind the
        // person's order doesn't hold (Wait) stays where the default puts it either way (16 S156).
        Some(input) => {
            let fits: Vec<&str> = action_registry::offered_for(input, vjoy_output)
                .into_iter()
                .map(|d| d.tag)
                .collect();
            all.into_iter()
                .filter(|(_, tag)| fits.contains(&tag.as_str()))
                .collect()
        }
        // Fits off is every kind, except a map to vJoy with no vJoy output (05 S4, S9).
        None => all
            .into_iter()
            .filter(|(_, tag)| vjoy_output || tag != "map-to-vjoy")
            .collect(),
    }
}

/// Every kind in the order a new install offers them.
fn default_list() -> Vec<(String, String)> {
    action_registry::offered_order()
        .into_iter()
        .map(|tag| (action_registry::shown_name(tag), tag.to_owned()))
        .collect()
}

/// The kinds of the menu for `input`, with the person's order and hidden kinds (`priority` is the
/// "action-priorities" setting). A damaged list gives the default order, never an empty menu
/// (05 S6).
pub fn offered_kinds(
    input: Option<InputType>,
    vjoy_output: bool,
    priority: &Value,
) -> OfferedKinds {
    let available = fitting(input, vjoy_output);
    let names = compatible_actions(priority, &available).unwrap_or_else(|_| {
        // The default order of the kinds that fit.
        let default = default_list();
        default
            .into_iter()
            .filter(|(_, tag)| available.iter().any(|(_, t)| t == tag))
            .map(|(name, _)| name)
            .collect()
    });
    let tags: HashMap<&str, &str> = available
        .iter()
        .map(|(name, tag)| (name.as_str(), tag.as_str()))
        .collect();
    let kinds: Vec<OfferedKind> = names
        .iter()
        .filter_map(|name| {
            tags.get(name.as_str()).map(|tag| OfferedKind {
                tag: (*tag).to_owned(),
                name: name.clone(),
            })
        })
        .collect();
    let (quick, rest) = kinds.split_at(QUICK.min(kinds.len()));
    let groups = HEADING_ORDER
        .iter()
        .filter_map(|heading| {
            let under: Vec<OfferedKind> = rest
                .iter()
                .filter(|k| action_registry::get(&k.tag).is_some_and(|d| d.heading == *heading))
                .cloned()
                .collect();
            (!under.is_empty()).then(|| OfferedGroup {
                title: heading.title().to_owned(),
                kinds: under,
            })
        })
        .collect();
    OfferedKinds {
        quick: quick.to_vec(),
        groups,
    }
}

#[cfg(test)]
mod tests;
