// SPDX-License-Identifier: GPL-3.0-only

/// What the Find bar and the filters hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub search: String,
    pub type_filter: String,
    pub ungrouped_only: bool,
    pub no_writer: bool,
    pub no_actions: bool,
    pub cant_send_only: bool,
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            search: String::new(),
            type_filter: "all".into(),
            ungrouped_only: false,
            no_writer: false,
            no_actions: false,
            cant_send_only: false,
        }
    }
}

/// `_matches`.
pub fn default_matches(item: &Item, search: &str, type_filter: &str) -> bool {
    if !matches!(type_filter, "" | "all") && kind_word(item.kind) != type_filter {
        return false;
    }
    if search.is_empty() {
        return true;
    }
    let hay = [
        item.system_name.as_str(),
        item.second_name.as_str(),
        item.group_str(),
        item.label.as_str(),
    ]
    .join(" ");
    search_tags::finds(search, &hay)
}

/// `_visible_parent`.
pub fn default_visible_parent(
    filter: &Filter,
    item: &Item,
    extra_count: usize,
    action_count: usize,
) -> bool {
    if filter.ungrouped_only && !item.group_str().is_empty() {
        return false;
    }
    if filter.no_writer && extra_count > 0 {
        return false;
    }
    if filter.no_actions && action_count > 0 {
        return false;
    }
    default_matches(item, &filter.search, &filter.type_filter)
}

/// `_filtering`.
pub fn default_filtering(filter: &Filter) -> bool {
    !filter.search.is_empty()
        || !matches!(filter.type_filter.as_str(), "" | "all")
        || filter.ungrouped_only
        || filter.no_writer
        || filter.no_actions
        || filter.cant_send_only
}

/// A link record inside an Undo step: an input's copy before and after, or a page's own
/// record (`op` other than `"input"`, e.g. Logical's `"add"` and `"remove"`).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub op: String,
    pub key: Option<InputKey>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    /// The mode a page record names (Python `link.get("mode")`).
    pub mode: Option<String>,
    /// The rest of a page's record.
    pub data: Value,
}

impl Link {
    pub fn input(key: InputKey, before: Option<Value>, after: Option<Value>) -> Self {
        Self {
            op: "input".into(),
            key: Some(key),
            before,
            after,
            mode: None,
            data: Value::Null,
        }
    }
}

/// One Undo or Redo step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub before: Value,
    pub after: Value,
    pub links: Vec<Link>,
    pub label: String,
    /// The OSC page's `feedbackOnly` mark on a step (Undo and Redo of it work while a profile
    /// runs); false for every other page.
    pub feedback_only: bool,
}

/// The Change Mode actions in a step's kept input follow a renamed mode (04 S44).
fn rename_in_kept_input(side: Option<&mut Value>, old: &str, new: &str) {
    let actions = side
        .and_then(|s| s.get_mut("actions"))
        .and_then(Value::as_array_mut);
    for action in actions.into_iter().flatten() {
        if let Some(text) = action
            .as_str()
            .and_then(|a| rename_mode_in_copy(a, old, new))
        {
            *action = Value::String(text);
        }
    }
}

/// What the pane's draft holds (`gremlin.profile.Draft`).
#[derive(Debug, Clone, PartialEq)]
pub struct DraftInfo {
    pub whole: bool,
    /// `len(draft.item.action_sequences)`.
    pub sequences: usize,
    /// `bindings_fingerprint(draft.item.action_sequences)`.
    pub fingerprint: String,
    /// `draft.item.mode`.
    pub mode: String,
}

/// Everything the engine tells the outside, in Python's order.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    RevisionChanged,
    GroupsChanged,
    SelectionChanged,
    PaneModelChanged,
    PaneLost,
    /// `dataChanged(index(first), index(last))`.
    DataChanged(usize, usize),
    RowsRemoved(usize, usize),
    RowsInserted(usize, usize),
    /// `signal.showNotification.emit(title, text)`.
    Notify(String, String),
    /// `signal.actionsChanged.emit()`.
    ActionsChanged,
    /// A `system` log line: level (`info` or `warning`) and text.
    Log(&'static str, String),
    /// A pane model is made over the draft's input (`InputItemModel(shadow, 0, self)`).
    PaneModelCreated,
    /// The pane model goes (`deleteLater`).
    PaneModelDeleted,
}

/// A change to the shown rows, carrying the rows it brings ([`Page::rows_changed`]): what a Qt
/// model needs to bracket the change (`beginInsertRows` ...) and keep its own copy of the
/// shown rows in step. `first`/`last` are row indexes after the earlier changes of the same
/// publish.
#[derive(Debug, Clone, PartialEq)]
pub enum RowChange {
    /// Rows `first ..= first + rows.len() - 1` now read `rows` (`dataChanged`).
    /// `roles`: the role ids that changed (empty: all of them).
    Changed {
        first: usize,
        rows: Vec<Row>,
        roles: Vec<i32>,
    },
    /// Rows `first ..= last` went (`rowsRemoved`).
    Removed { first: usize, last: usize },
    /// `rows` were inserted at `first` (`rowsInserted`).
    Inserted { first: usize, rows: Vec<Row> },
}

impl RowChange {
    /// The row event Python's model sent for this change.
    pub fn event(&self) -> Event {
        match self {
            Self::Changed { first, rows, .. } => Event::DataChanged(*first, first + rows.len() - 1),
            Self::Removed { first, last } => Event::RowsRemoved(*first, *last),
            Self::Inserted { first, rows } => Event::RowsInserted(*first, first + rows.len() - 1),
        }
    }
}
