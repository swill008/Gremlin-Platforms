// SPDX-License-Identifier: GPL-3.0-only

//! The docked Action Library panel in its stage 1 form (16 S153, S156-S161, S167, S189,
//! S190, S199): **Find**, the **Fits** line and the **Plain actions** group, its rows in the
//! offered order of the Add Action Menu (16 S135, through FORMS-A's `offered`), each kind once.
//! No (i) button in stage 1 (S161).

use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::chart::type_words;
use crate::action_editors::offered::{OfferedKinds, HEADING_ORDER};

/// The panel's Find and whether **Fits** was switched off (16 S160; not remembered, S158).
#[derive(Clone, Debug, Default)]
pub struct LibraryState {
    pub find: String,
    pub fits_off: bool,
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

/// `library_json` (2.1). `fits` is the control **Fits** filters by (None: off, or not one
/// control shown); `offered` was asked for that control's type (or for every kind).
pub fn library_json(
    state: &LibraryState,
    fits: Option<&FitsControl>,
    offered: &OfferedKinds,
    running: bool,
) -> Value {
    let find = pytext::casefold(state.find.trim());
    let rows: Vec<Value> = tags_by_heading(offered)
        .into_iter()
        .filter_map(|(tag, name)| {
            let declared = action_registry::get(&tag);
            let what = declared.map_or("", |d| d.what_it_does);
            let shown = find.is_empty()
                || pytext::casefold(&name).contains(&find)
                || pytext::casefold(what).contains(&find);
            shown.then(|| {
                json!({
                    "name": name,
                    "tag": tag,
                    "heading": declared.map_or("", |d| d.heading.title()),
                    "what_it_does": what,
                    "enabled": !running,
                })
            })
        })
        .collect();
    json!({
        "find": state.find,
        "fits": {"text": fits_text(fits), "on": fits.is_some()},
        "groups": [{
            "title": format!("Plain actions ({})", rows.len()),
            // 16 S154: Plain actions is closed at first (the panel's QML keeps a fold the person made).
            "open": false,
            "rows": rows,
        }],
    })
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
