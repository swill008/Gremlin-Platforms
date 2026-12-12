// SPDX-License-Identifier: GPL-3.0-only

//! The on/off state of running actions, read by OSC Feedback (09 S157-S158). Python
//! `gremlin/action_state.py`: a functor with a `feedback_state` registers under its
//! action's id; the readers ask by that id. Weak references: a dropped action leaves by
//! itself, Run start and Stop clear the rest ([`clear`]).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, Weak};

use gremlin_core::sync::lock;

/// What an action with a state reports (`feedback_state`, `feedback_text`).
pub trait StateSource: Send + Sync {
    /// Smart Toggle: on while the children are held; Tempo: on after a long press.
    fn feedback_state(&self) -> bool;

    /// The state as text where the action has one (Tempo: "short", "long", "").
    fn feedback_text(&self) -> Option<String> {
        None
    }
}

type Registry = HashMap<String, Vec<Weak<dyn StateSource>>>;

static REGISTRY: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(Registry::new()));

/// Python reads an id as a UUID, so its case and braces do not matter.
fn key(action_id: &str) -> String {
    action_id
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .to_lowercase()
}

/// `register`: adds an action's state under its id.
pub fn register(action_id: &str, source: Weak<dyn StateSource>) {
    let mut registry = lock(&*REGISTRY);
    let list = registry.entry(key(action_id)).or_default();
    list.retain(|s| s.strong_count() > 0);
    list.push(source);
}

/// `clear`: forgets every action (Run start and Stop).
pub fn clear() {
    lock(&*REGISTRY).clear();
}

fn live(action_id: &str) -> Vec<std::sync::Arc<dyn StateSource>> {
    let registry = lock(&*REGISTRY);
    registry
        .get(&key(action_id))
        .map(|list| list.iter().filter_map(Weak::upgrade).collect())
        .unwrap_or_default()
}

/// `read`: on if any instance of the action is on (S158); `None` when none is alive.
pub fn read(action_id: &str) -> Option<bool> {
    let sources = live(action_id);
    if sources.is_empty() {
        return None;
    }
    Some(sources.iter().any(|s| s.feedback_state()))
}

/// `read_text`: the state as text of the first instance that is on, else the first; "on"
/// or "off" for an action with no text of its own.
pub fn read_text(action_id: &str) -> Option<String> {
    let sources = live(action_id);
    let chosen = sources
        .iter()
        .find(|s| s.feedback_state())
        .or_else(|| sources.first())?;
    Some(
        chosen
            .feedback_text()
            .unwrap_or_else(|| if chosen.feedback_state() { "on" } else { "off" }.to_owned()),
    )
}
