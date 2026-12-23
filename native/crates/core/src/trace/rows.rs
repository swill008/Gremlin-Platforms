// SPDX-License-Identifier: GPL-3.0-only

//! The seven Trace rows of 01 S225, after the Memory and Qt categories rows: API, Redraws,
//! Path, User actions, System, Plugin activity and Files. Each is one tick, cleared by default
//! and saved like the others (`debug/trace/rows`). The tracer only keeps the ticks and writes
//! the lines; each row's owner hooks, reads and times its own events, and checks
//! [`Tracer::row_on`] first: one atomic load, so an cleared row (or Tracing off) costs one
//! check per event and nothing else.

use super::*;

/// A row of 01 S225, in the Trace tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Row {
    /// Each control call (13 S138).
    Api,
    /// The windows' frames and page builds (S226).
    Redraws,
    /// An input's way through the wiring (06 S196).
    Path,
    /// What the user pressed, switched or changed (S227).
    UserActions,
    /// Sleep, displays, locking and the clock (S228).
    System,
    /// The plugins' and scripts' events and calls (15 S55).
    PluginActivity,
    /// The program's data-file writes (S242).
    Files,
}

impl Row {
    pub const ALL: [Row; 7] = [
        Self::Api,
        Self::Redraws,
        Self::Path,
        Self::UserActions,
        Self::System,
        Self::PluginActivity,
        Self::Files,
    ];

    /// The saved name, and the name `trace.set` and `trace.on` take.
    pub fn key(self) -> &'static str {
        match self {
            Self::Api => "api",
            Self::Redraws => "redraws",
            Self::Path => "path",
            Self::UserActions => "user-actions",
            Self::System => "system",
            Self::PluginActivity => "plugin-activity",
            Self::Files => "files",
        }
    }

    /// The Trace tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Api => "API",
            Self::Redraws => "Redraws",
            Self::Path => "Path",
            Self::UserActions => "User actions",
            Self::System => "System",
            Self::PluginActivity => "Plugin activity",
            Self::Files => "Files",
        }
    }

    /// The point of the row's lines.
    pub fn point(self) -> &'static str {
        match self {
            Self::Api => API,
            Self::Redraws => FRAMES,
            Self::Path => PATH,
            Self::UserActions => USER,
            Self::System => SYSTEM,
            Self::PluginActivity => PLUGIN,
            Self::Files => FILE,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }
}

impl Tracer {
    /// The row's saved tick (Tracing on or off).
    pub fn row_ticked(&self, row: Row) -> bool {
        self.state().rows.contains(&row)
    }

    /// The selected rows, in order.
    pub fn rows_ticked(&self) -> Vec<Row> {
        self.state().rows.iter().copied().collect()
    }

    /// Selects or clears a row; saved; on_change hooks run (an owner starts or stops what it
    /// hooks there).
    pub fn set_row(&self, row: Row, on: bool) {
        {
            let mut s = self.state();
            if on {
                s.rows.insert(row);
            } else {
                s.rows.remove(&row);
            }
        }
        self.persist();
        self.rows_sync();
        self.run_hooks();
    }

    /// Tracing is on and the row is selected: one atomic load, every hook's first and only check
    /// while the row is off.
    pub fn row_on(&self, row: Row) -> bool {
        self.inner.rows_flag.load(Ordering::Acquire) & row.bit() != 0
    }

    /// One line at the row's point; nothing unless [`row_on`](Self::row_on).
    pub fn row_line(&self, row: Row, control: &str, detail: &str, warning: bool) {
        if !self.row_on(row) {
            return;
        }
        self.state()
            .add(row.point(), control, detail, warning, None);
    }

    /// Keeps the mask [`row_on`](Self::row_on) reads: the selected rows while Tracing is on, else
    /// none. Worked out and stored under the state lock, so the last change wins.
    pub(super) fn rows_sync(&self) {
        let s = self.state();
        let bits = if self.enabled() {
            s.rows.iter().fold(0, |bits, row| bits | row.bit())
        } else {
            0
        };
        self.inner.rows_flag.store(bits, Ordering::Release);
    }
}

#[cfg(test)]
mod tests;
