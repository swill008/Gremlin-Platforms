// SPDX-License-Identifier: GPL-3.0-only

//! J2-W1A: the Search and Health windows' view of the index's rows: the snapshot the window
//! was given, the handle of each row in it and the way back from a handle to the program's own
//! row (`rust_install._SearchBackend.rows_json` and `_row`; Health's backend had the same
//! code). A handle is the snapshot's number and the row's place in it; a number that moved on
//! means the row is gone.

use std::sync::{Arc, Mutex};

use gremlin_core::search_index::{Rows, SearchIndex, SearchRow, Status};
use gremlin_core::sync::lock;

use crate::search_window::{IndexStatus, WindowRow};

/// The row handle's low bits are the row's place in its snapshot.
pub const HANDLE_BITS: u32 = 24;

/// Why a handle names no row.
#[derive(Debug, PartialEq, Eq)]
pub struct RowGone;

struct State {
    number: i64,
    held: Option<Rows>,
    rows: Vec<Arc<WindowRow>>,
}

/// The rows last handed to a window, numbered.
pub struct Snapshots {
    state: Mutex<State>,
}

impl Default for Snapshots {
    fn default() -> Self {
        Self::new()
    }
}

impl Snapshots {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State {
                number: 0,
                held: None,
                rows: Vec::new(),
            }),
        }
    }

    /// The index's rows as the window gets them. The number moves when the index hands out
    /// other rows (another snapshot), and the rows get their handles then.
    pub fn rows(&self, index: &SearchIndex) -> Vec<Arc<WindowRow>> {
        let now = index.rows();
        let mut state = lock(&self.state);
        let same = state
            .held
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, &now));
        if same && state.number != 0 {
            return state.rows.clone();
        }
        state.number += 1;
        let number = state.number;
        state.rows = now
            .iter()
            .enumerate()
            .map(|(place, row)| {
                let mut window = WindowRow::from_search_row(row);
                window.handle = (number << HANDLE_BITS) | i64::try_from(place).unwrap_or(0);
                Arc::new(window)
            })
            .collect();
        state.held = Some(now);
        state.rows.clone()
    }

    /// The program's own row of a handle (`_row`).
    pub fn row(&self, handle: i64) -> Result<Arc<SearchRow>, RowGone> {
        let number = handle >> HANDLE_BITS;
        let place = handle & ((1 << HANDLE_BITS) - 1);
        let state = lock(&self.state);
        if number != state.number {
            return Err(RowGone);
        }
        let held = state.held.as_ref().ok_or(RowGone)?;
        usize::try_from(place)
            .ok()
            .and_then(|place| held.get(place))
            .cloned()
            .ok_or(RowGone)
    }
}

/// `search_index().status()` as the window reads it.
pub fn status_of(index: &SearchIndex) -> IndexStatus {
    let status: Status = index.status();
    IndexStatus {
        state: status.state.to_owned(),
        done: i64::try_from(status.done).unwrap_or(i64::MAX),
        total: i64::try_from(status.total).unwrap_or(i64::MAX),
        unreadable: status.unreadable,
    }
}
