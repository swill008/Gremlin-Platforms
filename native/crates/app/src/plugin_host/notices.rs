// SPDX-License-Identifier: GPL-3.0-only

//! Plugin notices (15 S4; gripe list 2 item 14): a line a plugin asks the program to show in
//! the main window's footer and in Health's Plugins part, even with its window closed. They
//! come in a plugin's reply (`notices: [{level, text}]`, read by the worker) and stay until the
//! user dismisses them, the plugin is turned off or removed, or the program ends. They are
//! never History (History is configuration only): a first appearance is one `system` log line.
//!
//! A plugin's text is untrusted: control characters are dropped, the text is cut at
//! [`MAX_TEXT`] characters, a plugin keeps at most [`MAX_PER_PLUGIN`] notices (the oldest go),
//! the level is `info` or `warning`. The same text again is not a new notice, and a text the
//! user dismissed stays dismissed until the plugin says something else.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

use gremlin_core::sync::lock;
use gremlin_ui::plugins_port::{self, PluginNotice, PortEvent};

pub(crate) const MAX_TEXT: usize = 300;
pub(crate) const MAX_PER_PLUGIN: usize = 10;

/// One stored notice (the plugin's name is looked up when the list is shown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub id: u64,
    pub plugin_id: String,
    pub level: String,
    pub text: String,
}

/// The notices of every plugin.
#[derive(Debug, Default)]
pub(crate) struct Store {
    next: u64,
    items: Vec<Notice>,
    dismissed: HashSet<(String, String)>,
}

fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn level_of(level: &str) -> &'static str {
    match level.trim().to_ascii_lowercase().as_str() {
        "warning" | "warn" | "error" => "warning",
        _ => "info",
    }
}

impl Store {
    /// Adds a notice; true when the list changed (not for empty, repeated or dismissed text).
    pub(crate) fn add(&mut self, plugin_id: &str, level: &str, text: &str) -> bool {
        let text = clean(text);
        if text.is_empty()
            || self
                .items
                .iter()
                .any(|n| n.plugin_id == plugin_id && n.text == text)
            || self
                .dismissed
                .contains(&(plugin_id.to_owned(), text.clone()))
        {
            return false;
        }
        // Something new from the plugin: what it said before and was dismissed may show again.
        self.dismissed.retain(|(id, _)| id != plugin_id);
        self.next += 1;
        self.items.push(Notice {
            id: self.next,
            plugin_id: plugin_id.to_owned(),
            level: level_of(level).to_owned(),
            text,
        });
        let own: Vec<u64> = self
            .items
            .iter()
            .filter(|n| n.plugin_id == plugin_id)
            .map(|n| n.id)
            .collect();
        if own.len() > MAX_PER_PLUGIN {
            let drop: Vec<u64> = own[..own.len() - MAX_PER_PLUGIN].to_vec();
            self.items.retain(|n| !drop.contains(&n.id));
        }
        true
    }

    pub(crate) fn list(&self) -> Vec<Notice> {
        self.items.clone()
    }

    /// Dismisses one notice; true when it was there.
    pub(crate) fn dismiss(&mut self, id: u64) -> bool {
        let Some(at) = self.items.iter().position(|n| n.id == id) else {
            return false;
        };
        let gone = self.items.remove(at);
        self.dismissed.insert((gone.plugin_id, gone.text));
        true
    }

    /// Forgets everything of one plugin (turned off or removed).
    pub(crate) fn clear_plugin(&mut self, plugin_id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|n| n.plugin_id != plugin_id);
        self.dismissed.retain(|(id, _)| id != plugin_id);
        self.items.len() != before
    }
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::default()));

/// A plugin's notice (from a reply); tells the windows when the list changed. True when it
/// was new (the host then tells the notice hub, `pluginNotice`).
pub(crate) fn add(plugin_id: &str, level: &str, text: &str) -> bool {
    let added = lock(&STORE).add(plugin_id, level, text);
    if added {
        ::log::info!(target: "system", "Plugin {plugin_id}: notice: {}", clean(text));
        plugins_port::tell(PortEvent::NoticesChanged);
    }
    added
}

pub(crate) fn list() -> Vec<Notice> {
    lock(&STORE).list()
}

pub(crate) fn dismiss(id: u64) {
    if lock(&STORE).dismiss(id) {
        plugins_port::tell(PortEvent::NoticesChanged);
    }
}

/// The plugin was turned off or removed: its notices go.
pub(crate) fn clear_plugin(plugin_id: &str) {
    if lock(&STORE).clear_plugin(plugin_id) {
        plugins_port::tell(PortEvent::NoticesChanged);
    }
}

/// The list for the port, with each plugin's shown name (`name_of`).
pub(crate) fn shown(name_of: impl Fn(&str) -> String) -> Vec<PluginNotice> {
    list()
        .into_iter()
        .map(|n| PluginNotice {
            plugin_name: name_of(&n.plugin_id),
            id: n.id,
            plugin_id: n.plugin_id,
            level: n.level,
            text: n.text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails on the old code: there was no notices store.
    #[test]
    fn a_notice_is_listed_once_and_dismissed_stays_dismissed() {
        let mut s = Store::default();
        assert!(s.add("elite", "warning", "A stick is missing"));
        assert!(
            !s.add("elite", "warning", "A stick is missing"),
            "same text: not new"
        );
        assert_eq!(s.list().len(), 1);
        let id = s.list()[0].id;
        assert!(s.dismiss(id));
        assert!(s.list().is_empty());
        assert!(
            !s.add("elite", "warning", "A stick is missing"),
            "dismissed text stays gone"
        );
        assert!(s.add("elite", "info", "Snapshot saved"), "other text shows");
        assert!(
            s.add("elite", "warning", "A stick is missing"),
            "and the old one may return"
        );
    }

    /// Fails on the old code: plugin text was not limited anywhere.
    #[test]
    fn untrusted_text_is_cleaned_and_limited() {
        let mut s = Store::default();
        s.add("p", "ERROR", &format!("a\u{0}b\n{}", "x".repeat(400)));
        let n = &s.list()[0];
        assert_eq!(n.level, "warning");
        assert!(!n.text.contains('\u{0}') && !n.text.contains('\n'));
        assert_eq!(n.text.chars().count(), MAX_TEXT);
        s.add("p", "weird", "second");
        assert_eq!(s.list()[1].level, "info");
        assert!(!s.add("p", "info", "  \u{7} "), "empty after cleaning");
        for i in 0..15 {
            s.add("p", "info", &format!("n{i}"));
        }
        assert_eq!(
            s.list().iter().filter(|n| n.plugin_id == "p").count(),
            MAX_PER_PLUGIN
        );
        assert_eq!(
            s.list().last().map(|n| n.text.clone()),
            Some("n14".to_owned())
        );
    }

    #[test]
    fn turning_a_plugin_off_clears_only_its_notices() {
        let mut s = Store::default();
        s.add("a", "info", "one");
        s.add("b", "info", "two");
        assert!(s.clear_plugin("a"));
        assert_eq!(s.list().len(), 1);
        assert_eq!(s.list()[0].plugin_id, "b");
        assert!(!s.clear_plugin("a"));
    }
}
