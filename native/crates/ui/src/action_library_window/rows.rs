// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library's rows (16 S152-S158, S167, S168; 13 S124): the one row builder for the
//! window and the docked panel ([`groups`], contract B-Q1 a), the row keys, the four filters and
//! the lookup of a row by its key or its shown name (16 S210).
//!
//! Four groups, in this order (S154): **Plain actions** (the Add Action Menu's kinds, S156),
//! **Built-in flows** (S208's order), **Mine** and **Imported** (newest first, as the store
//! lists them: nothing is sorted here). Plain actions start closed, the other three open (risk 9,
//! answered b). Find, Show, Level and Fits narrow one list and the counts follow (S152); Level
//! filters flows only (B-Q7 a); Show Actions or Flows leaves the other groups out (detail 3.8 a).

use gremlin_core::action_library::names::same_name;
use gremlin_core::action_library::{FlowLevel, ItemKey, ItemOrigin, LibraryItem, SavedFlow};
use gremlin_core::action_registry;
use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};

use crate::action_editor_backend;
use crate::action_editors::offered::{offered_kinds, OfferedKinds};
use crate::flow_editor_window::library_panel::tags_by_heading;

/// The kinds offered for `input` (None: every kind), in the person's order (16 S135): the one
/// owner of "the offered kinds", used by the editor's Insert, the panel and the window.
pub fn offered(input: Option<InputType>) -> OfferedKinds {
    match action_editor_backend::installed() {
        Some(backend) => backend.offered(input),
        None => offered_kinds(input, false, &Value::Null),
    }
}

/// The inputs a control can be, in the facts line's order (button, axis, hat; A's
/// `fits_inputs` order).
pub const CONTROL_INPUTS: [InputType; 3] = [
    InputType::JoystickButton,
    InputType::JoystickAxis,
    InputType::JoystickHat,
];

/// A Plain action's key starts with this (A's `ItemKey` text covers the rest).
const PLAIN_KEY: &str = "plain:";

/// One row's identity (contract B 3.1): a Plain action by its kind's tag, or a store item by
/// A's [`ItemKey`]. Its text is the row's `key` in every JSON and every API argument.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowKey {
    Plain(&'static str),
    Item(ItemKey),
}

impl RowKey {
    /// `plain:<tag>`, else A's [`ItemKey::text`] (`builtIn:<n>`, `file:<file name>`).
    pub fn text(&self) -> String {
        match self {
            RowKey::Plain(tag) => format!("{PLAIN_KEY}{tag}"),
            RowKey::Item(key) => key.text(),
        }
    }

    /// The reverse of [`text`](Self::text): `plain:<tag>` of a declared kind here, every other
    /// text through A's [`ItemKey::parse`]; None for anything else (a shown name).
    pub fn parse(text: &str) -> Option<RowKey> {
        if let Some(tag) = text.strip_prefix(PLAIN_KEY) {
            return action_registry::get(tag).map(|d| RowKey::Plain(d.tag));
        }
        ItemKey::parse(text).map(RowKey::Item)
    }
}

/// **Show** (16 S152).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShowFilter {
    #[default]
    All,
    Actions,
    Flows,
}

impl ShowFilter {
    /// The API's and the settings' word (13 S179).
    pub fn word(self) -> &'static str {
        match self {
            ShowFilter::All => "all",
            ShowFilter::Actions => "actions",
            ShowFilter::Flows => "flows",
        }
    }

    pub fn of_word(word: &str) -> Option<ShowFilter> {
        [ShowFilter::All, ShowFilter::Actions, ShowFilter::Flows]
            .into_iter()
            .find(|s| s.word() == word.trim())
    }

    fn shows(self, group: GroupKey) -> bool {
        match self {
            ShowFilter::All => true,
            ShowFilter::Actions => group == GroupKey::Plain,
            ShowFilter::Flows => group != GroupKey::Plain,
        }
    }
}

/// **Level** (16 S152, S168): it filters flows only (B-Q7 a).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LevelFilter {
    #[default]
    Any,
    Simple,
    Advanced,
}

impl LevelFilter {
    pub fn word(self) -> &'static str {
        match self {
            LevelFilter::Any => "any",
            LevelFilter::Simple => "simple",
            LevelFilter::Advanced => "advanced",
        }
    }

    pub fn of_word(word: &str) -> Option<LevelFilter> {
        [LevelFilter::Any, LevelFilter::Simple, LevelFilter::Advanced]
            .into_iter()
            .find(|l| l.word() == word.trim())
    }

    fn keeps(self, level: FlowLevel) -> bool {
        match self {
            LevelFilter::Any => true,
            LevelFilter::Simple => level == FlowLevel::Simple,
            LevelFilter::Advanced => level == FlowLevel::Advanced,
        }
    }
}

/// The window's **Fits** (16 S152); the panel keeps its stage 1 Fits (following the control, or
/// off).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FitsFilter {
    #[default]
    Any,
    Button,
    Axis,
    Hat,
}

impl FitsFilter {
    pub fn word(self) -> &'static str {
        match self {
            FitsFilter::Any => "any",
            FitsFilter::Button => "button",
            FitsFilter::Axis => "axis",
            FitsFilter::Hat => "hat",
        }
    }

    pub fn of_word(word: &str) -> Option<FitsFilter> {
        [
            FitsFilter::Any,
            FitsFilter::Button,
            FitsFilter::Axis,
            FitsFilter::Hat,
        ]
        .into_iter()
        .find(|f| f.word() == word.trim())
    }

    /// The input it keeps; None: any control.
    pub fn input(self) -> Option<InputType> {
        match self {
            FitsFilter::Any => None,
            FitsFilter::Button => Some(InputType::JoystickButton),
            FitsFilter::Axis => Some(InputType::JoystickAxis),
            FitsFilter::Hat => Some(InputType::JoystickHat),
        }
    }

    /// The choice that keeps `input`; any other input (a key) is any control (16 S155).
    pub fn of_input(input: Option<InputType>) -> FitsFilter {
        match input {
            Some(InputType::JoystickButton) => FitsFilter::Button,
            Some(InputType::JoystickAxis) => FitsFilter::Axis,
            Some(InputType::JoystickHat) => FitsFilter::Hat,
            _ => FitsFilter::Any,
        }
    }
}

/// What narrows the list (16 S152).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryFilter {
    pub find: String,
    pub show: ShowFilter,
    pub level: LevelFilter,
    pub fits: Option<InputType>,
}

/// One of the four groups (16 S154).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GroupKey {
    Plain,
    BuiltIn,
    Mine,
    Imported,
}

/// The four groups in the list's order.
pub const GROUPS: [GroupKey; 4] = [
    GroupKey::Plain,
    GroupKey::BuiltIn,
    GroupKey::Mine,
    GroupKey::Imported,
];

impl GroupKey {
    /// The group's key in the JSON and in `toggle_group`.
    pub fn word(self) -> &'static str {
        match self {
            GroupKey::Plain => "plain",
            GroupKey::BuiltIn => "builtIn",
            GroupKey::Mine => "mine",
            GroupKey::Imported => "imported",
        }
    }

    pub fn of_word(word: &str) -> Option<GroupKey> {
        GROUPS.into_iter().find(|g| g.word() == word.trim())
    }

    /// The heading's words before its count (16 S154).
    pub fn heading(self) -> &'static str {
        match self {
            GroupKey::Plain => "Plain actions",
            GroupKey::BuiltIn => "Built-in flows",
            GroupKey::Mine => "Mine",
            GroupKey::Imported => "Imported",
        }
    }

    /// Plain actions start closed, the others open (16 S154, S157; risk 9 answered b).
    pub fn open_at_first(self) -> bool {
        self != GroupKey::Plain
    }

    pub fn of_origin(origin: ItemOrigin) -> GroupKey {
        match origin {
            ItemOrigin::BuiltIn => GroupKey::BuiltIn,
            ItemOrigin::Mine => GroupKey::Mine,
            ItemOrigin::Imported => GroupKey::Imported,
        }
    }

    /// The group a row is in.
    pub fn of_row(key: &RowKey, origin: Option<ItemOrigin>) -> GroupKey {
        match (key, origin) {
            (RowKey::Plain(_), _) => GroupKey::Plain,
            (RowKey::Item(_), Some(origin)) => GroupKey::of_origin(origin),
            (RowKey::Item(ItemKey::BuiltIn(_)), None) => GroupKey::BuiltIn,
            (RowKey::Item(ItemKey::File(_)), None) => GroupKey::Mine,
        }
    }
}

/// A group with its rows, as filtered.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub key: GroupKey,
    /// "Built-in flows (9)": the count follows the filters (16 S152).
    pub title: String,
    pub open: bool,
    /// Mine only: selected boxes dropped on it are kept as a flow (16 S205, C's run).
    pub takes_boxes: bool,
    pub rows: Vec<Row>,
}

/// One row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: RowKey,
    pub name: String,
    /// It can be put in the profile now (not while the profile runs, 16 S199).
    pub enabled: bool,
    /// The inputs of button, axis and hat it fits, in that order (16 S167).
    pub fits: Vec<InputType>,
    pub body: RowBody,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowBody {
    Plain(PlainRow),
    Flow(FlowRow),
}

/// A Plain action's row (16 S156).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlainRow {
    pub tag: &'static str,
    /// Its heading's words ("Logic and Timing").
    pub heading: &'static str,
    pub what_it_does: &'static str,
}

/// A flow's row (A 3.8's field names).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowRow {
    pub origin: ItemOrigin,
    pub description: String,
    pub level: FlowLevel,
    pub boxes: usize,
    pub open_ends: usize,
}

impl Row {
    /// The first sentence of What it does: the card on hover (16 S161) and the row's `first`.
    pub fn first(&self) -> String {
        match &self.body {
            RowBody::Plain(p) => first_sentence(p.what_it_does),
            RowBody::Flow(f) => first_sentence(&f.description),
        }
    }

    fn kind(&self) -> &'static str {
        match self.body {
            RowBody::Plain(_) => "plain",
            RowBody::Flow(_) => "flow",
        }
    }

    /// The window's row (contract B 3.4 `list_json`).
    pub fn window_json(&self) -> Value {
        let mut row = json!({
            "key": self.key.text(),
            "kind": self.kind(),
            "name": self.name,
            "tag": self.level_tag(),
            "first": self.first(),
            "enabled": self.enabled,
            "fits": fits_words(&self.fits),
        });
        self.add_flow_fields(&mut row);
        row
    }

    /// The docked panel's row (contract B 3.4): Stage 1's keys (`name`, `tag` the kind's tag,
    /// `heading`, `what_it_does`, `enabled`), then `key`, `kind`, `fits`, `first` and `levelTag`;
    /// a flow adds A's fields.
    pub fn panel_json(&self) -> Value {
        let (tag, heading, what) = match &self.body {
            RowBody::Plain(p) => (p.tag, p.heading, p.what_it_does.to_owned()),
            RowBody::Flow(f) => ("", "", f.description.clone()),
        };
        let mut row = json!({
            "name": self.name,
            "tag": tag,
            "heading": heading,
            "what_it_does": what,
            "enabled": self.enabled,
            "key": self.key.text(),
            "kind": self.kind(),
            "fits": fits_words(&self.fits),
            "first": self.first(),
            "levelTag": self.level_tag(),
        });
        self.add_flow_fields(&mut row);
        row
    }

    /// "Simple" or "Advanced"; a Plain action has no tag (16 S154).
    fn level_tag(&self) -> &'static str {
        match &self.body {
            RowBody::Plain(_) => "",
            RowBody::Flow(f) => level_word(f.level),
        }
    }

    fn add_flow_fields(&self, row: &mut Value) {
        if let RowBody::Flow(f) = &self.body {
            row["origin"] = json!(f.origin.word());
            row["description"] = json!(f.description);
            row["level"] = json!(f.level.word());
            row["boxes"] = json!(f.boxes);
            row["openEnds"] = json!(f.open_ends);
            row["readOnly"] = json!(f.origin == ItemOrigin::BuiltIn);
        }
    }
}

impl Group {
    fn json(&self, row: fn(&Row) -> Value) -> Value {
        json!({
            "key": self.key.word(),
            "title": self.title,
            "open": self.open,
            "takesBoxes": self.takes_boxes,
            "rows": self.rows.iter().map(row).collect::<Vec<_>>(),
        })
    }
}

/// The window's `groups` (contract B 3.4).
pub fn window_json(groups: &[Group]) -> Value {
    Value::Array(groups.iter().map(|g| g.json(Row::window_json)).collect())
}

/// The docked panel's `groups` (contract B 3.4): the same groups, the panel's rows.
pub fn panel_json(groups: &[Group]) -> Value {
    Value::Array(groups.iter().map(|g| g.json(Row::panel_json)).collect())
}

/// "Simple" or "Advanced" (16 S154, S168).
pub fn level_word(level: FlowLevel) -> &'static str {
    match level {
        FlowLevel::Simple => "Simple",
        FlowLevel::Advanced => "Advanced",
    }
}

/// The `fits` list's words: "button", "axis", "hat".
pub fn fits_words(inputs: &[InputType]) -> Vec<&'static str> {
    inputs.iter().map(|i| i.name()).collect()
}

/// The inputs of button, axis and hat a Plain action accepts (`action_registry::accepts`, the
/// rule the panel's Fits uses).
pub fn plain_fits(tag: &str) -> Vec<InputType> {
    CONTROL_INPUTS
        .into_iter()
        .filter(|i| action_registry::accepts(tag, *i))
        .collect()
}

/// The text up to and with the first full stop that ends a sentence; the whole (trimmed) text
/// when it has none.
pub fn first_sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '.' | '!' | '?') && chars.peek().is_none_or(|(_, next)| next.is_whitespace())
        {
            return text[..i + c.len_utf8()].to_owned();
        }
    }
    text.to_owned()
}

/// Every text Find looks in for a flow (16 S153): its name and description, and a built-in's
/// three other texts (each note of How it flows counts).
fn flow_texts(flow: &SavedFlow) -> Vec<&str> {
    let mut texts = vec![flow.name.as_str(), flow.description.as_str()];
    if let Some(t) = &flow.texts {
        texts.push(&t.where_to_use);
        texts.extend(t.how_it_flows.iter().map(|n| n.text.as_str()));
        texts.push(&t.settings_to_change);
    }
    texts
}

/// Find (16 S153): the trimmed text, without case, inside one of `texts`; empty finds all.
fn found(find: &str, texts: &[&str]) -> bool {
    find.is_empty() || texts.iter().any(|t| pytext::casefold(t).contains(find))
}

/// The Plain actions offered, as (declared tag, shown name), in `tags_by_heading`'s order (16
/// S156).
pub fn plain_kinds(plain: &OfferedKinds) -> Vec<(&'static str, String)> {
    tags_by_heading(plain)
        .into_iter()
        .filter_map(|(tag, name)| action_registry::get(&tag).map(|d| (d.tag, name)))
        .collect()
}

/// A Plain action's row.
pub fn plain_row(tag: &'static str, name: &str, running: bool) -> Row {
    let declared = action_registry::get(tag);
    Row {
        key: RowKey::Plain(tag),
        name: name.to_owned(),
        enabled: !running,
        fits: plain_fits(tag),
        body: RowBody::Plain(PlainRow {
            tag,
            heading: declared.map_or("", |d| d.heading.title()),
            what_it_does: declared.map_or("", |d| d.what_it_does),
        }),
    }
}

/// A store item's row.
pub fn item_row(item: &LibraryItem, running: bool) -> Row {
    Row {
        key: RowKey::Item(item.key.clone()),
        name: item.flow.name.clone(),
        enabled: !running,
        fits: item.flow.fits_inputs(),
        body: RowBody::Flow(FlowRow {
            origin: item.origin,
            description: item.flow.description.clone(),
            level: item.flow.level,
            boxes: item.flow.boxes.len(),
            open_ends: item.flow.open_ends.len(),
        }),
    }
}

/// The one row builder (16 S154, S157): Plain actions (from `plain`, in `tags_by_heading`'s
/// order), Built-in flows, Mine, Imported (from `items`, in the store's order), each narrowed by
/// `filter`. Show leaves groups out; an empty group that is shown stays, with "(0)". `open` is
/// each group's start (Plain closed); the window keeps its own folding on top. `running` greys
/// putting a row in the profile (16 S199).
pub fn groups(
    filter: &LibraryFilter,
    plain: &OfferedKinds,
    items: &[LibraryItem],
    running: bool,
) -> Vec<Group> {
    let find = pytext::casefold(filter.find.trim());
    let mut out = Vec::new();
    for key in GROUPS {
        if !filter.show.shows(key) {
            continue;
        }
        let rows: Vec<Row> = if key == GroupKey::Plain {
            plain_kinds(plain)
                .into_iter()
                .filter(|(tag, name)| {
                    let what = action_registry::get(tag).map_or("", |d| d.what_it_does);
                    found(&find, &[name, what])
                        && filter
                            .fits
                            .is_none_or(|input| action_registry::accepts(tag, input))
                })
                .map(|(tag, name)| plain_row(tag, &name, running))
                .collect()
        } else {
            items
                .iter()
                .filter(|item| GroupKey::of_origin(item.origin) == key)
                .filter(|item| {
                    found(&find, &flow_texts(&item.flow))
                        && filter.level.keeps(item.flow.level)
                        && filter.fits.is_none_or(|input| item.flow.fits(input))
                })
                .map(|item| item_row(item, running))
                .collect()
        };
        out.push(Group {
            key,
            title: format!("{} ({})", key.heading(), rows.len()),
            open: key.open_at_first(),
            takes_boxes: key == GroupKey::Mine,
            rows,
        });
    }
    out
}

/// What a row argument names (13 S124, 16 S210).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    One(RowKey),
    /// `not_found`'s sentence.
    Missing(String),
    /// `bad_args`'s sentence, listing the rows' keys.
    Several(String),
}

/// A row by its key, else by its shown name when exactly one row has it (a Plain action's
/// without case, a flow's by A's `same_name`); a name
/// several rows share, in any groups, is refused listing their keys (13 S124, 16 S210). The
/// words are D's (approved 2026-12-24, D17 and D18). The Plain rows are the kinds `plain`
/// offers.
pub fn lookup(row: &str, plain: &OfferedKinds, items: &[LibraryItem]) -> Lookup {
    let text = row.trim();
    if let Some(key) = RowKey::parse(text) {
        let known = match &key {
            RowKey::Plain(tag) => plain_kinds(plain).iter().any(|(t, _)| t == tag),
            RowKey::Item(item) => items.iter().any(|i| &i.key == item),
        };
        if known {
            return Lookup::One(key);
        }
    }
    let wanted = pytext::casefold(text);
    let mut keys: Vec<RowKey> = plain_kinds(plain)
        .into_iter()
        .filter(|(_, name)| pytext::casefold(name.trim()) == wanted)
        .map(|(tag, _)| RowKey::Plain(tag))
        .collect();
    keys.extend(
        items
            .iter()
            .filter(|i| same_name(&i.flow.name, text))
            .map(|i| RowKey::Item(i.key.clone())),
    );
    match keys.len() {
        0 => Lookup::Missing(format!("Nothing in the Action Library is called {text}.")),
        1 => Lookup::One(keys.remove(0)),
        n => Lookup::Several(format!(
            "{n} items are called {text}: {}.",
            keys.iter().map(RowKey::text).collect::<Vec<_>>().join(", ")
        )),
    }
}
