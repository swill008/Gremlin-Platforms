// SPDX-License-Identifier: GPL-3.0-only

//! What the engine tells the outside: [`Event`] and [`RowChange`]. The Undo steps are the
//! profile's (its one Undo list, 3.5), not the page's.

use super::rows::Row;

/// Everything the engine tells the outside, in the order it is told.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    RevisionChanged,
    GroupsChanged,
    SelectionChanged,
    /// `dataChanged(index(first), index(last))`.
    DataChanged(usize, usize),
    RowsRemoved(usize, usize),
    RowsInserted(usize, usize),
    /// `signal.showNotification.emit(title, text)`.
    Notify(String, String),
    /// A `system` log line: level (`info` or `warning`) and text.
    Log(&'static str, String),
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
    /// The row event the model sends for this change.
    pub fn event(&self) -> Event {
        match self {
            Self::Changed { first, rows, .. } => Event::DataChanged(*first, first + rows.len() - 1),
            Self::Removed { first, last } => Event::RowsRemoved(*first, *last),
            Self::Inserted { first, rows } => Event::RowsInserted(*first, first + rows.len() - 1),
        }
    }
}
