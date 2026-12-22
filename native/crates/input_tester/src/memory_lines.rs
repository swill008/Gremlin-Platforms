// SPDX-License-Identifier: GPL-3.0-only

//! `--memory-lines` (02 S155): the Input Tester's process memory lines for tester.log at each
//! window open and close, in the program's own MEMORY line text
//! (`gremlin_core::trace_memory::process_text`, 01 S215), each with its change since the line
//! before.
//!
//! Off unless the flag is given: no source is made and nothing is read or kept. Without a
//! data folder (`--gremlin-dir`), where tester.log is not a file, the flag writes nothing and the
//! tester says so on start ([`Start::note`], for stderr; the window title is unchanged).
//!
//! A read asks Windows for the process numbers (milliseconds): [`MemoryLines::line`] is never
//! called on the window thread.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_core::trace::MEMORY;
use gremlin_core::trace_memory::{
    failed_row, process_text, MemoryEvent, MemorySource, ProcessMemory,
};

/// What the tester says on start when `--memory-lines` has no tester.log to write to.
pub const NO_FILE_NOTE: &str = "Gremlin Input Tester: --memory-lines writes nothing without \
     --gremlin-dir (tester.log is not a file)";

/// Which window event a line is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowEvent {
    Opened,
    Closed,
}

impl WindowEvent {
    /// The words before the window's title. A close is only "window closed": the tester has no
    /// memory release after it (the program's 01 S199).
    fn head(self) -> &'static str {
        match self {
            WindowEvent::Opened => MemoryEvent::WindowOpened.text(),
            WindowEvent::Closed => "window closed",
        }
    }
}

/// What `--memory-lines` does this start.
pub enum Start {
    /// No flag: nothing.
    Off,
    /// The lines are written.
    On(MemoryLines),
    /// The flag, without a data folder: nothing, and [`Start::note`] says so.
    NoFile,
}

impl Start {
    /// `asked`: `--memory-lines` was given; `data_folder`: the tester's data folder (where
    /// tester.log is a file); `source` makes the process reader, only when the lines are on.
    pub fn at_start(
        asked: bool,
        data_folder: Option<&str>,
        source: impl FnOnce() -> Arc<dyn MemorySource>,
    ) -> Self {
        if !asked {
            return Start::Off;
        }
        if crate::state::valid_gremlin_dir(data_folder).is_none() {
            return Start::NoFile;
        }
        Start::On(MemoryLines::new(source()))
    }

    /// The start's note for stderr, when the flag can write nothing.
    pub fn note(&self) -> Option<&'static str> {
        matches!(self, Start::NoFile).then_some(NO_FILE_NOTE)
    }

    /// The lines' owner, when they are on.
    pub fn lines(&self) -> Option<&MemoryLines> {
        match self {
            Start::On(lines) => Some(lines),
            Start::Off | Start::NoFile => None,
        }
    }
}

/// Makes the process lines; keeps the last numbers for the changes in brackets.
pub struct MemoryLines {
    source: Arc<dyn MemorySource>,
    last: Mutex<Option<ProcessMemory>>,
}

impl MemoryLines {
    pub fn new(source: Arc<dyn MemorySource>) -> Self {
        Self {
            source,
            last: Mutex::new(None),
        }
    }

    /// The tester.log text of one process line for `title`'s `event`, read now, and whether it
    /// is a warning (a failed read): `MEMORY  window opened: <title> · private ...`. Never on
    /// the window thread.
    pub fn line(&self, event: WindowEvent, title: &str) -> (String, bool) {
        let head = format!("{}: {title}", event.head());
        match self.source.process() {
            Ok(now) => {
                let mut last = lock(&self.last);
                let text = process_text(&head, last.as_ref(), &now);
                *last = Some(now);
                (format!("{MEMORY}  {text}"), false)
            }
            Err(why) => {
                let (_, failed, warning) = failed_row(&head, &why);
                (format!("{MEMORY}  {head} · {failed}"), warning)
            }
        }
    }
}

#[cfg(test)]
mod tests;
