// SPDX-License-Identifier: GPL-3.0-only

//! The User actions row of Trace (01 S227): each button, menu item, selection, tab, keyboard shortcut
//! and value control the user uses writes one USER line with the window, the control's id and
//! its shown text. A value control writes only "<id> changed", never what was typed or picked
//! (setting 3). The lines are trace lines only: nothing here writes Tools > History (08).
//!
//! Off means off: with the row cleared, [`used`] costs one atomic load ([`Tracer::row_on`]) and
//! builds nothing. A control API call that runs an action or a menu command (`action.run`,
//! `command.run`, `window.open`) is not the user: the Backend wraps those runs in an
//! [`api_scope`], and a use reported inside it writes no line.
//!
//! Where the QML side reports from: the one action list (`theme/Gremlin/Menus/commands.js`,
//! `runOwn` for the window's own controls, `trigger` for menu commands and shortcuts) and the
//! shared value controls of `theme/GremlinStyle`; the QML object is `UserTrace`
//! (`gremlin_ui::user_trace`).

use std::cell::Cell;

use crate::trace::{global, Row, Tracer};

/// The longest shown text a line keeps, in characters.
const TEXT_MAX: usize = 80;

/// What kind of control was used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserKind {
    Button,
    MenuItem,
    Select,
    Tab,
    Shortcut,
    Value,
}

impl UserKind {
    pub const ALL: [UserKind; 6] = [
        UserKind::Button,
        UserKind::MenuItem,
        UserKind::Select,
        UserKind::Tab,
        UserKind::Shortcut,
        UserKind::Value,
    ];

    /// The name QML uses: "button" "menu-item" "select" "tab" "shortcut" "value".
    pub fn key(self) -> &'static str {
        match self {
            UserKind::Button => "button",
            UserKind::MenuItem => "menu-item",
            UserKind::Select => "select",
            UserKind::Tab => "tab",
            UserKind::Shortcut => "shortcut",
            UserKind::Value => "value",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }
}

thread_local! {
    /// How many control API runs are open on this thread (the QML side runs on one thread).
    static API_DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Held while the control API runs an action or a menu command; see [`api_scope`].
#[must_use = "the scope ends when it is dropped"]
pub struct ApiScope {
    counted: bool,
}

impl Drop for ApiScope {
    fn drop(&mut self) {
        if self.counted {
            API_DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
        }
    }
}

/// Marks the control API's own runs of an action or command as not the user's: a use reported
/// while the returned guard lives writes no line. Does nothing unless the row is on.
pub fn api_scope() -> ApiScope {
    let counted = global().row_on(Row::UserActions);
    if counted {
        API_DEPTH.with(|d| d.set(d.get() + 1));
    }
    ApiScope { counted }
}

/// Whether the row is on: the one check a hook makes before it works out an id or a title.
pub fn active() -> bool {
    global().row_on(Row::UserActions)
}

/// The user used a control: one USER line when the row is on. `Value` writes "<id> changed" and
/// never the text or value.
pub fn used(window: &str, kind: UserKind, id: &str, shown_text: &str) {
    used_on(global(), window, kind, id, shown_text);
}

/// [`used`] for the kind name QML sends; an unknown kind does nothing.
pub fn used_by_key(window: &str, kind: &str, id: &str, shown_text: &str) {
    if let Some(kind) = UserKind::from_key(kind) {
        used(window, kind, id, shown_text);
    }
}

fn used_on(tracer: &Tracer, window: &str, kind: UserKind, id: &str, shown_text: &str) {
    if !tracer.row_on(Row::UserActions) {
        return;
    }
    if API_DEPTH.with(Cell::get) > 0 {
        return;
    }
    let window = clean(window);
    let id = clean(id);
    let detail = if kind == UserKind::Value {
        format!("value {id} changed")
    } else {
        let text = clean(shown_text);
        if text.is_empty() {
            format!("{} {id}", kind.key())
        } else {
            format!("{} {id} \"{text}\"", kind.key())
        }
    };
    tracer.row_line(Row::UserActions, &window, &detail, false);
}

/// One line of text: line breaks and tabs become spaces, the ends trimmed, at most
/// [`TEXT_MAX`] characters.
fn clean(text: &str) -> String {
    let one: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one.trim().chars().take(TEXT_MAX).collect()
}

#[cfg(test)]
mod tests;
