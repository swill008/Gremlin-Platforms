// SPDX-License-Identifier: GPL-3.0-only

//! The rows the "Trace for N minutes first" countdown switches on besides the devices (01 S213):
//! Path, User actions and System. The person's own Trace tab selections are put back after.

/// The Trace rows' saved keys (`Row::key` in the core crate): Path, User actions, System.
pub const COUNTDOWN_ROWS: [&str; 3] = ["path", "user-actions", "system"];

/// The Trace tab's rows, by key; the dialog's trace control implements it over the tracer.
pub trait RowSwitch {
    fn row_on(&self, key: &str) -> bool;
    fn set_row(&self, key: &str, on: bool);
}

/// The rows the countdown switched on (the ones already on stay the person's).
#[derive(Debug, Default)]
pub struct CountdownRows {
    added: Vec<&'static str>,
}

impl CountdownRows {
    /// Switches on every [`COUNTDOWN_ROWS`] row that is off.
    pub fn start(rows: &dyn RowSwitch) -> Self {
        let mut added = Vec::new();
        for key in COUNTDOWN_ROWS {
            if !rows.row_on(key) {
                rows.set_row(key, true);
                added.push(key);
            }
        }
        Self { added }
    }

    /// Puts the rows back as they were; a second call does nothing.
    pub fn restore(&mut self, rows: &dyn RowSwitch) {
        for key in std::mem::take(&mut self.added) {
            rows.set_row(key, false);
        }
    }
}
