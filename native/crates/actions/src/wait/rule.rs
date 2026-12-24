// SPDX-License-Identifier: GPL-3.0-only

//! The one reader of a Wait box's settings, what makes one unfinished, and a new box's settings
//! (16 S29, S32; `validity.rs` registers `finished` and `template`, 3.4a of the stage 1 contract).
//!
//! The settings are `wait-ms` (whole ms, at least 10), `repeat-mode` (`hold`, `count` or
//! `toggle`: Macro's words, 06 S65) and `repeat-count` (rounds, at least 1), with the shared
//! `action-label` and `activation-mode` every action has.

use std::time::Duration;

use gremlin_core::action_registry::WAIT;
use gremlin_core::action_write::{read_int, read_string};
use gremlin_core::profile_model::{actions::property, CreateCtx};
use gremlin_core::profile_xml::{Element, Node};

/// The shortest wait time, in ms (16 S29).
pub(crate) const MIN_WAIT_MS: i64 = 10;

/// What a new Wait box starts with: 200 ms, Hold, and 2 rounds for when Count is chosen.
const NEW_BOX: [(&str, &str, &str); 3] = [
    ("int", "wait-ms", "200"),
    ("string", "repeat-mode", "hold"),
    ("int", "repeat-count", "2"),
];

/// When a loop through the box ends (16 S32-S35).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repeat {
    Hold,
    Count,
    Toggle,
}

impl Repeat {
    /// From the stored word.
    pub(crate) fn from_word(word: &str) -> Option<Self> {
        match word {
            "hold" => Some(Self::Hold),
            "count" => Some(Self::Count),
            "toggle" => Some(Self::Toggle),
            _ => None,
        }
    }
}

/// A finished box's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    pub wait: Duration,
    pub repeat: Repeat,
    /// Count's rounds in all (16 S34).
    pub count: u32,
}

/// The settings, or why the box is unfinished: one line per setting that is not set right.
pub(crate) fn read(action: &Element) -> Result<Settings, Vec<String>> {
    let wait = read_int(action, "wait-ms")
        .and_then(|ms| ms.as_i64())
        .filter(|ms| *ms >= MIN_WAIT_MS)
        .and_then(|ms| u64::try_from(ms).ok());
    let repeat = read_string(action, "repeat-mode").and_then(|word| Repeat::from_word(&word));
    let count = read_int(action, "repeat-count")
        .and_then(|n| n.as_i64())
        .filter(|n| *n >= 1);
    match (wait, repeat, count) {
        (Some(ms), Some(repeat), Some(count)) => Ok(Settings {
            wait: Duration::from_millis(ms),
            repeat,
            count: u32::try_from(count).unwrap_or(u32::MAX),
        }),
        _ => {
            let mut errors = Vec::new();
            if wait.is_none() {
                errors.push("Set a wait time of at least 10 ms.".to_owned());
            }
            if repeat.is_none() {
                errors.push("Choose Hold, Count or Toggle for Repeat.".to_owned());
            }
            if count.is_none() {
                errors.push("Set at least 1 round.".to_owned());
            }
            Err(errors)
        }
    }
}

/// What makes a Wait box unfinished (a wait time under 10 ms is refused, 16 S29): the Run
/// leaves such a box out and a save drops it, as for every kind.
pub(crate) fn finished(action: &Element) -> Vec<String> {
    read(action).err().unwrap_or_default()
}

/// A new Wait box: 200 ms, Hold, 2 rounds, the kind's name as its label, and the activation
/// mode containers are saved with (the box reads press and release itself).
pub(crate) fn template(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    let id = ctx.next_id();
    let mut action = Element::new("action");
    action.set_attribute("id", &id);
    action.set_attribute("type", WAIT);
    let shared = [
        ("string", "action-label", ctx.name),
        ("activation-mode", "activation-mode", "disallowed"),
    ];
    for (kind, name, value) in NEW_BOX.into_iter().chain(shared) {
        action
            .children
            .push(Node::Element(property(kind, name, value)));
    }
    Some(action)
}
