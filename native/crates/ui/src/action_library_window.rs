// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window's rules (16 S151-S175, S201, S210; 13 S179; 01 S262), with no Qt,
//! shared with the Binding Flow Editor's docked panel (contract B-Q1 a: one row builder). The Qt
//! element is LIBWIN's `action_library_model.rs`, a thin shell over [`LibraryWindow`]; the
//! program is the installed [`ActionLibraryEnv`]. Every word is made here; QML only lays it out.
//!
//! - [`rows`]: the row keys, the filters, the one row builder and the row lookup.
//! - [`details`]: the details of the selected row; [`how_it_flows`]: its read-only chart.
//! - [`menu`]: the item menu of the window and the panel.
//! - [`runs`]: each action's store call and its answer; [`memory`]: Show and Level kept.
//!
//! Every answer is "" (done), a sentence (a refusal, 13 S121) or JSON (`{"row", "key"}` after a
//! duplicate; `{"error", "code"}` for `not_found`, `bad_args`, `failed`). Import and export are
//! not here: the Qt element calls C's `action_library_files` and then [`LibraryWindow::select`]
//! (the lead's decision B-2). **Use in Flow Editor** comes with group D (D2, contract B 2.3).

pub mod details;
pub mod how_it_flows;
pub mod memory;
pub mod menu;
pub mod rows;
pub mod runs;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use gremlin_core::action_library::{ItemOrigin, LibraryItem};
use serde_json::json;

use self::menu::MenuPlace;
use self::rows::{
    FitsFilter, Group, GroupKey, LevelFilter, LibraryFilter, Lookup, RowKey, ShowFilter,
};
use self::runs::Answer;
use crate::action_editors::offered::OfferedKinds;
pub use crate::backends::action_library::ActionLibraryEnv;
use crate::backends::flow_editor::FlowRunState;
use crate::flow_editor_window::Known;

/// The Action Library window's state and rules.
pub struct LibraryWindow {
    env: Arc<dyn ActionLibraryEnv>,
    /// The window keeps Show and Level (01 S262); the panel's menu helper doesn't.
    remember: bool,
    filter: LibraryFilter,
    selected: Option<RowKey>,
    /// Folding the user did; a group not here is as it starts (16 S154; not kept, 3.8 b).
    open: BTreeMap<GroupKey, bool>,
    /// The last refusal (13 S121), for the element's `refusal`.
    refusal: String,
}

impl LibraryWindow {
    /// The window (`remember` true: Show and Level as it was left, 01 S262) or the panel's menu
    /// helper (false). Find starts empty and Fits at any control (16 S155; the window then calls
    /// [`start_fits`](Self::start_fits)).
    pub fn new(env: Arc<dyn ActionLibraryEnv>, remember: bool) -> Self {
        let mut filter = LibraryFilter::default();
        if remember {
            let (show, level) = memory::load(&*env.settings());
            filter.show = show;
            filter.level = level;
        }
        Self {
            env,
            remember,
            filter,
            selected: None,
            open: BTreeMap::new(),
            refusal: String::new(),
        }
    }

    /// 16 S155: Fits at open is the kind of the control the editor shows (its `control_input`:
    /// "button", "axis", "hat"), else any control.
    pub fn start_fits(&mut self, control_input: &str) {
        self.filter.fits = memory::fits_at_open(control_input).input();
    }

    fn plain(&self) -> OfferedKinds {
        rows::offered(None)
    }

    fn items(&self) -> Vec<LibraryItem> {
        self.env.store().items()
    }

    fn running(&self) -> bool {
        self.env.running()
    }

    /// The groups as filtered, with the user's folding.
    fn groups(&self, items: &[LibraryItem]) -> Vec<Group> {
        let mut groups = rows::groups(&self.filter, &self.plain(), items, self.running());
        for group in &mut groups {
            if let Some(open) = self.open.get(&group.key) {
                group.open = *open;
            }
        }
        groups
    }

    /// The selected row's key; "" when none.
    pub fn selected(&self) -> String {
        self.selected.as_ref().map(RowKey::text).unwrap_or_default()
    }

    /// The last refusal; "" when the last action was done.
    pub fn refusal(&self) -> &str {
        &self.refusal
    }

    /// `list_json` (contract B 3.4).
    pub fn list_json(&self) -> String {
        let items = self.items();
        json!({
            "find": self.filter.find,
            "show": self.filter.show.word(),
            "level": self.filter.level.word(),
            "fits": FitsFilter::of_input(self.filter.fits).word(),
            "selected": self.selected(),
            "running": self.running(),
            "groups": rows::window_json(&self.groups(&items)),
        })
        .to_string()
    }

    /// `details_json` (contract B 3.4); "{}" with nothing selected.
    pub fn details_json(&self) -> String {
        match &self.selected {
            Some(RowKey::Plain(tag)) => {
                let name = rows::plain_kinds(&self.plain())
                    .into_iter()
                    .find(|(t, _)| t == tag)
                    .map_or_else(
                        || gremlin_core::action_registry::shown_name(tag),
                        |(_, n)| n,
                    );
                details::plain_details(tag, &name).to_string()
            }
            Some(RowKey::Item(key)) => self.env.store().get(key).map_or_else(
                || "{}".to_owned(),
                |item| details::flow_details(&item, no_facts().facts()).to_string(),
            ),
            None => "{}".to_owned(),
        }
    }

    /// The item menu of `row` (16 S171) in the window or the panel: `{row, rows}`, or
    /// `{"error", "code"}` when `row` names no row or several.
    pub fn menu_json(&self, row: &str, place: MenuPlace) -> String {
        let items = self.items();
        match self.lookup(row, &items) {
            Ok(key) => {
                let origin = origin_of(&key, &items);
                menu::menu_json(&key, origin, place, self.running()).to_string()
            }
            Err(answer) => answer.text(),
        }
    }

    fn lookup(&self, row: &str, items: &[LibraryItem]) -> Result<RowKey, Answer> {
        match rows::lookup(row, &self.plain(), items) {
            Lookup::One(key) => Ok(key),
            Lookup::Missing(text) => Err(Answer::not_found(text)),
            Lookup::Several(text) => Err(Answer::bad_args(text)),
        }
    }

    /// Keeps the answer's refusal and hands its text on.
    fn answer(&mut self, answer: Answer) -> String {
        self.refusal = match &answer {
            Answer::Refused(sentence) => sentence.clone(),
            _ => String::new(),
        };
        answer.text()
    }

    /// Selects `row` (a key, or a shown name one row has) and opens its group (detail 3.8 c).
    pub fn select(&mut self, row: &str) -> String {
        let items = self.items();
        match self.lookup(row, &items) {
            Ok(key) => {
                let group = GroupKey::of_row(&key, origin_of(&key, &items));
                self.select_key(key, group);
                self.answer(Answer::Done)
            }
            Err(answer) => self.answer(answer),
        }
    }

    fn select_key(&mut self, key: RowKey, group: GroupKey) {
        self.open.insert(group, true);
        self.selected = Some(key);
    }

    /// Find, Show, Level and Fits (16 S152); None leaves a part as it is. Show and Level are kept
    /// for the next opening (01 S262). A word not of the choices is `bad_args`.
    pub fn set_filter(
        &mut self,
        find: Option<&str>,
        show: Option<&str>,
        level: Option<&str>,
        fits: Option<&str>,
    ) -> String {
        let show = match show.map(|w| ShowFilter::of_word(w).ok_or(("show", w))) {
            Some(Err(bad)) => return self.answer(bad_word(bad)),
            other => other.and_then(Result::ok),
        };
        let level = match level.map(|w| LevelFilter::of_word(w).ok_or(("level", w))) {
            Some(Err(bad)) => return self.answer(bad_word(bad)),
            other => other.and_then(Result::ok),
        };
        let fits = match fits.map(|w| FitsFilter::of_word(w).ok_or(("fits", w))) {
            Some(Err(bad)) => return self.answer(bad_word(bad)),
            other => other.and_then(Result::ok),
        };
        if let Some(find) = find {
            find.clone_into(&mut self.filter.find);
        }
        if let Some(fits) = fits {
            self.filter.fits = fits.input();
        }
        if show.is_some() || level.is_some() {
            self.filter.show = show.unwrap_or(self.filter.show);
            self.filter.level = level.unwrap_or(self.filter.level);
            if self.remember {
                memory::save(&*self.env.settings(), self.filter.show, self.filter.level);
            }
        }
        self.answer(Answer::Done)
    }

    /// Folds or unfolds a group ("plain", "builtIn", "mine", "imported"); not kept (3.8 b).
    pub fn toggle_group(&mut self, group: &str) {
        if let Some(key) = GroupKey::of_word(group) {
            let open = self.open.get(&key).copied().unwrap_or(key.open_at_first());
            self.open.insert(key, !open);
        }
    }

    /// 16 S170: reads the folder again (on the window's focus); true when the list changed. A
    /// selected item whose file went is no longer selected.
    pub fn reload(&mut self) -> bool {
        let store = self.env.store();
        let changed = store.reload();
        if let Some(RowKey::Item(key)) = &self.selected {
            if store.get(key).is_none() {
                self.selected = None;
            }
        }
        changed
    }

    /// 16 S173: Duplicate to Mine; the copy is selected and Mine opened (3.8 i). Answers
    /// `{"row": "<the copy's name>", "key": "<its key>"}`.
    pub fn duplicate(&mut self, row: &str) -> String {
        let items = self.items();
        let answer = self.lookup(row, &items).and_then(|key| {
            let store = self.env.store();
            let copy = runs::duplicate(&store, &key)?;
            let name = store.get(&copy).map(|i| i.flow.name).unwrap_or_default();
            Ok((copy, name))
        });
        match answer {
            Ok((copy, name)) => {
                let key = RowKey::Item(copy);
                let text = key.text();
                self.select_key(key, GroupKey::Mine);
                self.answer(Answer::Json(json!({"row": name, "key": text})))
            }
            Err(answer) => self.answer(answer),
        }
    }

    /// 16 S172: Rename… (one line cut to 40, the store's rule); the row stays selected under
    /// its new key.
    pub fn rename(&mut self, row: &str, name: &str) -> String {
        let items = self.items();
        let answer = self
            .lookup(row, &items)
            .and_then(|key| Ok((runs::rename(&self.env.store(), &key, name)?, key)));
        match answer {
            Ok((new, old)) => {
                if self.selected.as_ref() == Some(&old) {
                    self.selected = Some(RowKey::Item(new));
                }
                self.answer(Answer::Done)
            }
            Err(answer) => self.answer(answer),
        }
    }

    /// 16 S172: Edit Description… (any length).
    pub fn describe(&mut self, row: &str, description: &str) -> String {
        let items = self.items();
        let answer = match self.lookup(row, &items) {
            Ok(key) => runs::describe(&self.env.store(), &key, description),
            Err(answer) => answer,
        };
        self.answer(answer)
    }

    /// The question Delete… asks first (16 S174; 01 S140): `{title, text, warning, yes, no}`.
    pub fn delete_question(&mut self, row: &str) -> String {
        let items = self.items();
        let answer = match self.lookup(row, &items) {
            Ok(key) => runs::delete_question(&self.env.store(), &key),
            Err(answer) => answer,
        };
        self.answer(answer)
    }

    /// 16 S174: removes the item's file, after the question was answered. A deleted selected row
    /// passes the selection to the next row of its group, else the one before, else none (3.8 g).
    pub fn delete(&mut self, row: &str) -> String {
        let items = self.items();
        let key = match self.lookup(row, &items) {
            Ok(key) => key,
            Err(answer) => return self.answer(answer),
        };
        let next = (self.selected.as_ref() == Some(&key))
            .then(|| self.neighbour(&key, &items))
            .flatten();
        let answer = runs::delete(&self.env.store(), &key);
        if answer == Answer::Done && self.selected.as_ref() == Some(&key) {
            self.selected = next;
        }
        self.answer(answer)
    }

    /// The row after `key` in its group as listed, else the one before.
    fn neighbour(&self, key: &RowKey, items: &[LibraryItem]) -> Option<RowKey> {
        let groups = self.groups(items);
        let rows = &groups
            .iter()
            .find(|g| g.rows.iter().any(|r| &r.key == key))?
            .rows;
        let at = rows.iter().position(|r| &r.key == key)?;
        rows.get(at + 1)
            .or_else(|| at.checked_sub(1).and_then(|i| rows.get(i)))
            .map(|r| r.key.clone())
    }

    /// 16 S171 (B-Q5 a): Show in Folder.
    pub fn show_in_folder(&mut self, row: &str) -> String {
        let items = self.items();
        let answer = match self.lookup(row, &items) {
            Ok(key) => runs::show_in_folder(&self.env, &key),
            Err(answer) => answer,
        };
        self.answer(answer)
    }
}

/// The facts while the window knows no devices (the editor's own "nothing known"): a box's line
/// names its destination plainly.
pub(crate) fn no_facts() -> Known {
    Known {
        facts: None,
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    }
}

/// The group a store row is in; None for a Plain action.
fn origin_of(key: &RowKey, items: &[LibraryItem]) -> Option<ItemOrigin> {
    match key {
        RowKey::Plain(_) => None,
        RowKey::Item(item) => items.iter().find(|i| &i.key == item).map(|i| i.origin),
    }
}

/// `bad_args` for a filter word not of its choices, in the shared argument check's words
/// (`commands.js` `_checkArgs`).
fn bad_word((part, _): (&str, &str)) -> Answer {
    let choices = match part {
        "show" => "all, actions, flows",
        "level" => "any, simple, advanced",
        _ => "any, button, axis, hat",
    };
    Answer::bad_args(format!("'{part}' must be one of: {choices}."))
}
