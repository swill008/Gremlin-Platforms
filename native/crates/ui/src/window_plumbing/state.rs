// SPDX-License-Identifier: GPL-3.0-only

//! What is known about the main window (01 S175-S178):
//! the plain store the window taps fill, the window event lines ([`WindowState::note`],
//! [`WindowState::warn`]) and the values kept for the Not responding dump
//! ([`WindowState::last_known`]). No Qt: the UI side registers the reader that builds the Save
//! Window State text. Any thread; nothing here starts a thread, waits or fails.
//!
//! There is one store; [`global`] is the program's one. The lines go to the
//! program's tracer: the recent events always, a WINDOW line while the Window row is on.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use gremlin_core::clock::{self, Clock};
use gremlin_core::sync::lock;
use gremlin_core::trace::{self as core_trace, Tracer};

use super::trace::{RememberValue, MAIN};

/// The tray's own "hidden to the tray" flag (`set_tray_state_reader`); None when the tray did not
/// answer in time (unknown: the dump writes "unknown", not "no").
pub type TrayReader = Arc<dyn Fn() -> Option<bool> + Send + Sync>;
/// The UI's Save Window State text builder (`set_state_reader`).
pub type StateReader = Arc<dyn Fn() -> String + Send + Sync>;
/// Local time as `HH:MM:SS` (`time.strftime("%H:%M:%S")`).
pub type ClockText = Arc<dyn Fn() -> String + Send + Sync>;

/// A copy of the pages and the remembered values the Save Window State block shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// Each page's last report, in the order the pages first reported.
    pub pages: Vec<(String, String)>,
    /// `displays` and `power` with the clock text of when they were noted; None when never.
    pub displays: Option<String>,
    pub displays_at: Option<String>,
    pub power: Option<String>,
    pub power_at: Option<String>,
}

#[derive(Default)]
struct Inner {
    last: BTreeMap<String, RememberValue>,
    pages: Vec<(String, String)>,
    tray_reader: Option<TrayReader>,
    state_reader: Option<StateReader>,
}

/// The store.
pub struct WindowState {
    tracer: Tracer,
    clock_text: ClockText,
    inner: Mutex<Inner>,
}

impl WindowState {
    pub fn new(tracer: Tracer, clock_text: ClockText) -> Self {
        Self {
            tracer,
            clock_text,
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn clock_text(&self) -> String {
        (self.clock_text)()
    }

    /// `remember(**values)`.
    pub fn remember(&self, values: Vec<(&str, RememberValue)>) {
        let mut inner = lock(&self.inner);
        for (key, value) in values {
            inner.last.insert(key.to_owned(), value);
        }
    }

    /// The value last remembered under `key`.
    pub fn recall(&self, key: &str) -> Option<RememberValue> {
        lock(&self.inner).last.get(key).cloned()
    }

    /// `recall("page_trayed")`: None when never remembered or remembered as None.
    pub fn recall_page_trayed(&self) -> Option<bool> {
        match self.recall("page_trayed") {
            Some(RememberValue::Bool(value)) => value,
            _ => None,
        }
    }

    /// A page's last report (loaded, unloaded, failed to load).
    pub fn set_page(&self, name: &str, what: &str) {
        let mut inner = lock(&self.inner);
        match inner.pages.iter_mut().find(|(n, _)| n == name) {
            Some(page) => page.1 = what.to_owned(),
            None => inner.pages.push((name.to_owned(), what.to_owned())),
        }
    }

    /// Copies of the pages and of the remembered displays and power values.
    pub fn snapshot(&self) -> Snapshot {
        let inner = lock(&self.inner);
        let text = |key: &str| match inner.last.get(key) {
            Some(RememberValue::Text(t)) if !t.is_empty() => Some(t.clone()),
            _ => None,
        };
        Snapshot {
            pages: inner.pages.clone(),
            displays: text("displays"),
            displays_at: text("displays_at"),
            power: text("power"),
            power_at: text("power_at"),
        }
    }

    /// One window event: to the recent events when `ring`, and a WINDOW line while the Window
    /// row is on. Any thread.
    pub fn note(&self, control: &str, text: &str, ring: bool) {
        if ring {
            self.tracer.recent(control, text, None);
        }
        self.tracer.window(control, text);
        if let Some(shown) = text.strip_prefix("displays ") {
            self.remember(vec![
                ("displays", RememberValue::Text(shown.to_owned())),
                ("displays_at", RememberValue::Text(self.clock_text())),
            ]);
        } else if text == "sleeping" || text == "resumed" {
            self.remember(vec![
                ("power", RememberValue::Text(text.to_owned())),
                ("power_at", RememberValue::Text(self.clock_text())),
            ]);
        }
    }

    /// system.log Warning "Window: <text>" followed by the recent events; the line also goes to
    /// the recent events.
    pub fn warn(&self, text: &str) {
        let lines = self.tracer.recent_lines();
        let body = if lines.is_empty() {
            "  (none)".to_owned()
        } else {
            lines
                .iter()
                .map(|l| format!("  {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        log::warn!(
            target: "system",
            "Window: {text}\nRecent window events (last {}):\n{body}",
            core_trace::RECENT_MAX
        );
        self.note(MAIN, &format!("warning: {text}"), true);
    }

    /// The tray's own "hidden to the tray" flag, for the differ mark.
    pub fn set_tray_state_reader(&self, reader: Option<TrayReader>) {
        lock(&self.inner).tray_reader = reader;
    }

    /// What the tray says; None without a reader, or when the reader could not tell in time.
    pub fn tray_says(&self) -> Option<bool> {
        let reader = lock(&self.inner).tray_reader.clone();
        reader.and_then(|read| read())
    }

    /// The UI's Save Window State text builder.
    pub fn set_state_reader(&self, reader: Option<StateReader>) {
        lock(&self.inner).state_reader = reader;
    }

    /// The Save Window State block; None when the UI side has not registered its reader.
    pub fn state_text(&self) -> Option<String> {
        let reader = lock(&self.inner).state_reader.clone();
        reader.map(|read| read())
    }

    /// Plain values kept by the taps, with `tray_says_trayed` (any thread; no Qt calls): for the
    /// Not responding dump.
    pub fn last_known(&self) -> BTreeMap<String, RememberValue> {
        let mut out = lock(&self.inner).last.clone();
        out.insert(
            "tray_says_trayed".to_owned(),
            RememberValue::Bool(self.tray_says()),
        );
        out
    }
}

/// `time.strftime("%H:%M:%S")` for `clock`'s now, in the local zone.
pub fn local_clock_text(clock: &dyn Clock) -> String {
    let secs = clock
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let offset = gremlin_os_win::process_paths::local_offset(secs).unwrap_or(0);
    hms(secs + i64::from(offset))
}

/// `HH:MM:SS` of a time of day in seconds (any whole number of days is dropped).
pub fn hms(secs: i64) -> String {
    let day = secs.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, day % 3600 / 60, day % 60)
}

static GLOBAL: OnceLock<WindowState> = OnceLock::new();

/// The program's store, over the program's tracer and clock.
pub fn global() -> &'static WindowState {
    GLOBAL.get_or_init(|| {
        WindowState::new(
            core_trace::global().clone(),
            Arc::new(|| local_clock_text(clock::program().as_ref())),
        )
    })
}

#[cfg(test)]
mod tests;
