// SPDX-License-Identifier: GPL-3.0-only

//! The Input Monitor tab (01 S125): its rows, the Find box and the capture the program feeds it.
//! Split out of `live_log_window.rs` for the file size limit; a pure move.

use gremlin_core::search_tags;

use super::{html_rows, Colors, Entry, Event};

/// What the Input Monitor tab needs from the program (the Input Monitor feed, the profile check).
pub trait MonitorEnv: Send + Sync {
    fn enabled(&self) -> bool;
    fn set_enabled(&self, on: bool);
    fn version(&self) -> i64;
    /// `(ran, text)` oldest first; `ran` is false for an input with no bindings.
    fn entries(&self) -> Vec<(bool, String)>;
    fn clear(&self);
    fn profile_running(&self) -> bool;
}

/// The Input Monitor tab (`InputMonitor`).
pub struct InputMonitor {
    env: std::sync::Arc<dyn MonitorEnv>,
    events: Vec<Event>,
    find: String,
    unbound: bool,
    muted: String,
    rows: Vec<Entry>,
    shown: Vec<Entry>,
    version: i64,
    running: bool,
}

impl InputMonitor {
    pub fn new(env: std::sync::Arc<dyn MonitorEnv>) -> InputMonitor {
        InputMonitor {
            env,
            events: Vec::new(),
            find: String::new(),
            unbound: true,
            muted: "#9CA3AF".into(),
            rows: Vec::new(),
            shown: Vec::new(),
            version: -1,
            running: false,
        }
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn monitoring(&self) -> bool {
        self.env.enabled()
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn show_unbound(&self) -> bool {
        self.unbound
    }
    pub fn muted_color(&self) -> &str {
        &self.muted
    }
    pub fn running(&self) -> bool {
        self.running
    }
    pub fn shown_count(&self) -> i32 {
        self.shown.len() as i32
    }
    pub fn total_count(&self) -> i32 {
        self.rows.len() as i32
    }
    pub fn html(&self) -> String {
        html_rows(
            &self.shown,
            &Colors {
                warn: String::new(),
                error: String::new(),
                divider: String::new(),
                muted: self.muted.clone(),
            },
        )
    }
    pub fn shown_text(&self) -> String {
        self.shown
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn apply(&mut self) {
        self.shown = self
            .rows
            .iter()
            .filter(|(rank, text)| {
                (self.unbound || *rank >= 0) && search_tags::finds(&self.find, text)
            })
            .cloned()
            .collect();
        self.events.push(Event::Changed);
    }

    pub fn set_monitoring(&mut self, on: bool) {
        if on != self.env.enabled() {
            self.env.set_enabled(on);
            self.version = -1;
            self.refresh();
            self.events.push(Event::Changed);
        }
    }
    pub fn set_find(&mut self, value: &str) {
        if self.find != value {
            self.find = value.to_string();
            self.apply();
        }
    }
    pub fn set_show_unbound(&mut self, value: bool) {
        if self.unbound != value {
            self.unbound = value;
            self.apply();
        }
    }
    pub fn set_muted_color(&mut self, value: &str) {
        if self.muted != value {
            self.muted = value.to_string();
            self.apply();
        }
    }

    pub fn refresh(&mut self) {
        let running = self.env.profile_running();
        if running != self.running {
            self.running = running;
            self.events.push(Event::Changed);
        }
        if self.env.version() == self.version {
            return;
        }
        let rows = self.env.entries();
        self.version = self.env.version();
        self.rows = rows
            .into_iter()
            .map(|(ran, text)| (if ran { 1 } else { -1 }, text))
            .collect();
        self.apply();
    }

    pub fn clear(&mut self) {
        self.env.clear();
        self.version = -1;
        self.refresh();
    }
}
