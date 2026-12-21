// SPDX-License-Identifier: GPL-3.0-only

//! What the engine tells the outside and what an Undo step holds: [`Link`], [`Step`],
//! [`DraftInfo`], [`Event`] and [`RowChange`].

use serde_json::Value;

use super::rows::{InputKey, Row};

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
