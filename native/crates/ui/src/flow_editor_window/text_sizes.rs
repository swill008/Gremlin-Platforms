// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's Options menu, the Rust part (G10 questions 71 and 72 a; the user:
//! "these should be in a new menu for options, so we have a place to put them."): **Text Size**
//! for the four kinds of map text. They are program settings (`global/internal/flow-editor-*`,
//! the settings registry), the same for every profile; a change writes nothing to the profile and
//! no History line (History leaves the `internal` group out). The menu's **Switch the Map to the
//! Control You Move** is the editor's `follow_presses` (the program's option, read at each press).
//!
//! A box is as tall as its text at the chosen sizes (G6, G10): its title and its rows as one
//! block, with today's 23 units of space round it, never less than `BOX.h` (the points stay
//! where `BOX.h` puts them). At the default sizes that is today's figures: 56 for one row and 16
//! more for each after it. The QML's `flow_text.js` counts the same.

use gremlin_core::flow_layout::BOX;
use serde_json::{json, Map, Value};

use super::FlowEditor;
use crate::backends::flow_editor::FlowEditorEnv;

/// One kind of map text: its name in `optionsJson` and the chart's `layout.text`, its program
/// setting, today's size (the default) and the sizes Options › Text Size offers.
pub struct TextKind {
    pub name: &'static str,
    pub key: &'static str,
    pub default: i32,
    pub sizes: &'static [i32],
}

/// The four kinds (question 71: "lets use what ever font size it is now as default, then
/// smaller and lower font sizes that are approprate"), in the menu's order. The QML's
/// `flow_text.js` `KINDS` lists the same (`test_flow_text_sizes.py` keeps them equal).
pub const KINDS: [TextKind; 4] = [
    TextKind {
        name: "title",
        key: "flow-editor-text-title",
        default: 13,
        sizes: &[10, 11, 12, 13, 14, 16, 18],
    },
    TextKind {
        name: "detail",
        key: "flow-editor-text-detail",
        default: 11,
        sizes: &[9, 10, 11, 12, 13, 14, 16],
    },
    TextKind {
        name: "label",
        key: "flow-editor-text-label",
        default: 10,
        sizes: &[8, 9, 10, 11, 12, 14],
    },
    TextKind {
        name: "note",
        key: "flow-editor-text-note",
        default: 10,
        sizes: &[8, 9, 10, 11, 12, 14],
    },
];

/// The space round a box's text block, top and bottom together: today's one-row box (56) less
/// its title (17) and its row (16).
const PAD: i32 = 23;

/// The size of each kind of map text, in chart units (pixels at 100 %).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSizes {
    pub title: i32,
    pub detail: i32,
    pub label: i32,
    pub note: i32,
}

impl Default for TextSizes {
    fn default() -> Self {
        Self {
            title: KINDS[0].default,
            detail: KINDS[1].default,
            label: KINDS[2].default,
            note: KINDS[3].default,
        }
    }
}

/// `n * num / den`, rounded up.
fn ceil_ratio(n: i32, num: i32, den: i32) -> i32 {
    (n * num + den - 1) / den
}

impl TextSizes {
    /// The kind named `name` ("title", "detail", "label", "note").
    pub fn kind(name: &str) -> Option<&'static TextKind> {
        KINDS.iter().find(|k| k.name == name)
    }

    pub fn get(&self, name: &str) -> Option<i32> {
        match name {
            "title" => Some(self.title),
            "detail" => Some(self.detail),
            "label" => Some(self.label),
            "note" => Some(self.note),
            _ => None,
        }
    }

    /// Sets one kind; false for a kind or a size the menu doesn't offer.
    pub fn set(&mut self, name: &str, size: i32) -> bool {
        let Some(kind) = Self::kind(name) else {
            return false;
        };
        if !kind.sizes.contains(&size) {
            return false;
        }
        match name {
            "title" => self.title = size,
            "detail" => self.detail = size,
            "label" => self.label = size,
            _ => self.note = size,
        }
        true
    }

    /// `{"title", "detail", "label", "note"}`: the chart's `layout.text`.
    pub fn json(&self) -> Value {
        json!({"title": self.title, "detail": self.detail, "label": self.label, "note": self.note})
    }

    /// The title line's height (13: 17, today's).
    pub fn title_h(&self) -> i32 {
        ceil_ratio(self.title, 17, 13)
    }

    /// One row of details (11: 14, today's).
    pub fn row_h(&self) -> i32 {
        ceil_ratio(self.detail, 14, 11)
    }

    /// From one row's top to the next's (11: 16, today's).
    pub fn step(&self) -> i32 {
        self.row_h() + 2
    }

    /// A box with its title and `rows` rows of details (at least one): the block and the space
    /// round it, never less than `BOX.h`.
    pub fn box_h(&self, rows: usize) -> i32 {
        let rows = i32::try_from(rows.max(1)).unwrap_or(1);
        (self.title_h() + rows * self.step() + PAD).max(BOX.h)
    }
}

/// The saved sizes: each default where none is saved or the saved size isn't offered.
pub(super) fn saved(env: &dyn FlowEditorEnv) -> TextSizes {
    let mut text = TextSizes::default();
    for kind in &KINDS {
        let size = env
            .option(kind.key)
            .and_then(|v| v.as_i64())
            .and_then(|n| i32::try_from(n).ok());
        if let Some(size) = size {
            text.set(kind.name, size);
        }
    }
    text
}

impl FlowEditor {
    /// `optionsJson`: each text size by its key, `{"flow-editor-text-title": 13, ...}`, the
    /// six leader defaults (`leader_defaults.rs`, `{"flow-editor-leader-shape": "right-angle",
    /// ...}`), Auto-Adjust Items While Resizing (`sizes.rs`, `"flow-editor-auto-adjust": true`), Show
    /// Unbound Items (`unbound.rs`, `"flow-editor-show-unbound": true`) and the Default Layout
    /// (`layouts.rs`, `"flow-editor-default-layout": "left-to-right"`).
    pub fn options_json(&self) -> String {
        let mut out = Map::new();
        for kind in &KINDS {
            out.insert(kind.key.into(), json!(self.text_sizes.get(kind.name)));
        }
        self.leader_options(&mut out);
        self.resize_options(&mut out);
        self.unbound_options(&mut out);
        self.layout_options(&mut out);
        Value::Object(out).to_string()
    }

    /// `flowEditor.option.textSize`, `flowEditor.option.leaderDefault` and Auto-Adjust Items
    /// While Resizing: one setting by its key, `value` as JSON text (`12`, `"curved"`, `false`).
    /// A text size redraws the chart at once; a leader default is the look of the next leader
    /// drawn; Auto-Adjust is read at the next resize. Nothing goes in the profile.
    pub fn set_option(&mut self, key: &str, value: &str) -> String {
        let Ok(value) = serde_json::from_str::<Value>(value) else {
            return self.refuse(format!("The value of {key} isn't JSON."));
        };
        if super::leader_defaults::is_key(key) {
            return self.set_leader_default(key, &value);
        }
        if key == super::sizes::AUTO_ADJUST {
            return self.set_auto_adjust(&value);
        }
        if key == super::unbound::SHOW_UNBOUND {
            return self.set_show_unbound(&value);
        }
        if key == super::layouts::DEFAULT_LAYOUT {
            return self.set_default_layout(&value);
        }
        let Some(kind) = KINDS.iter().find(|k| k.key == key) else {
            return self.refuse(format!("There's no Options setting {key}."));
        };
        let mut text = self.text_sizes;
        let size = value.as_i64().and_then(|n| i32::try_from(n).ok());
        if !size.is_some_and(|size| text.set(kind.name, size)) {
            let sizes: Vec<String> = kind.sizes.iter().map(i32::to_string).collect();
            return self.refuse(format!("{key} is one of {}.", sizes.join(", ")));
        }
        self.set_text_sizes(text)
    }

    /// `flowEditor.option.resetTextSizes`: Options › Reset Text Sizes, every kind back to today's
    /// size.
    pub fn reset_text_sizes(&mut self) -> String {
        self.set_text_sizes(TextSizes::default())
    }

    /// The sizes now (the tests' read).
    pub fn text_sizes(&self) -> TextSizes {
        self.text_sizes
    }

    fn set_text_sizes(&mut self, text: TextSizes) -> String {
        let was = self.text_sizes;
        if was == text {
            return String::new();
        }
        for kind in &KINDS {
            let size = text.get(kind.name);
            if size != was.get(kind.name) {
                self.env.set_option(kind.key, &json!(size));
            }
        }
        self.text_sizes = text;
        self.refresh();
        String::new()
    }
}
