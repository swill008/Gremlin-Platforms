// SPDX-License-Identifier: GPL-3.0-only

//! The docked Action Library panel (16 S153, S156-S161, S167, S189, S190, S199): **Find**,
//! **Show** and **Level**, the **Fits** line and the four groups (Plain actions, Built-in
//! flows, Mine, Imported). The groups are a view of the one row builder the Action Library
//! window uses ([`rows::groups`], contract B-Q1 a), so the panel and the window list the same
//! items; the Plain actions are the kinds in the offered order of the Add Action Menu (16 S135,
//! through [`rows::offered`]), each kind once. The panel's Find, Show, Level and Fits are never
//! saved (S158): Show starts at All and Level at Any every time the editor opens.

use gremlin_core::action_library::LibraryItem;
use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::chart::type_words;
use super::FlowEditor;
use crate::action_editors::offered::{OfferedKinds, HEADING_ORDER};
use crate::action_library_window::rows::{
    self, FitsFilter, LevelFilter, LibraryFilter, ShowFilter,
};
use crate::backends::action_library as library_env;

#[cfg(test)]
mod tests;

/// The panel's Find, Show and Level, and whether **Fits** was switched off (16 S158, S160; none
/// of it remembered).
#[derive(Clone, Debug, Default)]
pub struct LibraryState {
    pub find: String,
    pub fits_off: bool,
    pub show: ShowFilter,
    pub level: LevelFilter,
}

/// The control **Fits** follows (16 S159): its shown name and the input type it passes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FitsControl {
    pub label: String,
    pub input: InputType,
}

/// "Fits: <control> (a button / an axis / a hat)", or "Fits: any control" (16 S157, S159).
pub fn fits_text(fits: Option<&FitsControl>) -> String {
    match fits {
        Some(f) => format!("Fits: {} ({})", f.label, type_words(f.input)),
        None => "Fits: any control".to_owned(),
    }
}

/// The kinds offered, each once: the quick ones, then each group's (16 S135).
pub fn offered_tags(offered: &OfferedKinds) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let all = offered
        .quick
        .iter()
        .chain(offered.groups.iter().flat_map(|g| g.kinds.iter()));
    for kind in all {
        if !out.iter().any(|(tag, _)| *tag == kind.tag) {
            out.push((kind.tag.clone(), kind.name.clone()));
        }
    }
    out
}

/// The kinds offered under their headings (16 S156): Map to, Axis and Hat, Logic and Timing,
/// Other, each heading's kinds in the Add Action Menu's order. The same with or without Fits.
pub fn tags_by_heading(offered: &OfferedKinds) -> Vec<(String, String)> {
    let all = offered_tags(offered);
    let heading_of = |tag: &str| action_registry::get(tag).map(|d| d.heading);
    let mut out = Vec::with_capacity(all.len());
    for heading in HEADING_ORDER {
        out.extend(
            all.iter()
                .filter(|(tag, _)| heading_of(tag) == Some(heading))
                .cloned(),
        );
    }
    // A kind with no heading of its own is never dropped: it goes last.
    out.extend(
        all.iter()
            .filter(|(tag, _)| heading_of(tag).is_none_or(|h| !HEADING_ORDER.contains(&h)))
            .cloned(),
    );
    out
}

/// The items of the Action Library (the built-in flows, Mine, Imported, in the store's order);
/// none while the program side isn't installed (the editor's own tests).
pub fn store_items() -> Vec<LibraryItem> {
    library_env::env().map_or_else(Vec::new, |env| env.store().items())
}

/// The shown control's kind as the panel's `control_input` says it: "button", "axis" or "hat";
/// "" for no control or one that is none of the three (a key; 16 S155).
fn control_input_word(control: Option<&FitsControl>) -> &'static str {
    match FitsFilter::of_input(control.map(|c| c.input)) {
        FitsFilter::Any => "",
        other => other.word(),
    }
}

/// `library_json` (16 S157; contract B 3.4): `{find, show, level, fits: {text, on},
/// control_input, groups}`. `fits` is the control **Fits** filters by (None: off, or not one
/// control shown); `control` is the shown control even when Fits is off (its kind is
/// `control_input`, where the Library window starts its Fits, S155); `offered` was asked for
/// the `fits` control's type (or for every kind); `items` are the store's.
pub fn library_json(
    state: &LibraryState,
    fits: Option<&FitsControl>,
    control: Option<&FitsControl>,
    offered: &OfferedKinds,
    items: &[LibraryItem],
    running: bool,
) -> Value {
    let filter = LibraryFilter {
        find: state.find.clone(),
        show: state.show,
        level: state.level,
        fits: fits.map(|f| f.input),
    };
    let groups = rows::groups(&filter, offered, items, running);
    json!({
        "find": state.find,
        "show": state.show.word(),
        "level": state.level.word(),
        "fits": {"text": fits_text(fits), "on": fits.is_some()},
        "control_input": control_input_word(control),
        "groups": rows::panel_json(&groups),
    })
}

impl FlowEditor {
    /// The panel's list as it is now (`library_json`, with the store's items and the shown
    /// control): what the Qt object's `library_json` property gives.
    pub(super) fn library_value(&self) -> Value {
        let known = self.known();
        let fits = self.fits(&known);
        let control = self.shown_control(&known);
        let offered = rows::offered(fits.as_ref().map(|f| f.input));
        library_json(
            &self.library,
            fits.as_ref(),
            control.as_ref(),
            &offered,
            &store_items(),
            known.run.running,
        )
    }

    /// The panel's Show and Level (16 S152, S158; an empty word leaves a part as it is), then
    /// the list. Not remembered. A word that is not one of the choices is `bad_args` and
    /// changes neither.
    pub fn library_view(&mut self, show: &str, level: &str) -> String {
        let show = match show.trim() {
            "" => None,
            word => match ShowFilter::of_word(word) {
                Some(s) => Some(s),
                None => return bad_choice("show", "all, actions, flows"),
            },
        };
        let level = match level.trim() {
            "" => None,
            word => match LevelFilter::of_word(word) {
                Some(l) => Some(l),
                None => return bad_choice("level", "any, simple, advanced"),
            },
        };
        self.library.show = show.unwrap_or(self.library.show);
        self.library.level = level.unwrap_or(self.library.level);
        self.library_value().to_string()
    }
}

/// 13 S121: a word not of the choices, as `{error, code}` (the shared check's own form).
fn bad_choice(name: &str, choices: &str) -> String {
    json!({"error": format!("'{name}' must be one of: {choices}."), "code": "bad_args"}).to_string()
}

/// A Plain action's tag by its shown name (13 S176: rows are named by the shown name), or by
/// its tag; any case.
pub fn tag_of_name(name: &str) -> Option<&'static str> {
    let wanted = pytext::casefold(name.trim());
    action_registry::all()
        .iter()
        .find(|d| pytext::casefold(d.name) == wanted || d.tag == name.trim())
        .map(|d| d.tag)
}

/// 16 S190: "<name> doesn't fit <control>: it takes <a button / an axis / a hat>." when the
/// kind doesn't take what the control passes; None when it fits.
pub fn doesnt_fit(tag: &str, control: &str, input: InputType) -> Option<String> {
    if action_registry::accepts(tag, input) {
        return None;
    }
    let declared = action_registry::get(tag)?;
    let mut takes: Vec<&str> = Vec::new();
    for t in declared.inputs {
        let words = type_words(*t);
        if !takes.contains(&words) {
            takes.push(words);
        }
    }
    Some(format!(
        "{} doesn't fit {control}: it takes {}.",
        declared.name,
        takes.join(" or ")
    ))
}
