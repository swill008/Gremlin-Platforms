// SPDX-License-Identifier: GPL-3.0-only

//! The item menu (16 S171; right-click on a row, the Menu key or Shift+F10), for the window and
//! the docked panel, every row with the action it runs (13 S119, S127).
//!
//! In the window at S2-2: Mine and Imported 6 rows, a built-in 2, a Plain action none. The
//! window's **Use in Flow Editor** row comes with group D (D2, contract B 2.3). In the panel the
//! Use row runs the editor's `flowEditor.flow.insert` (Stage 1's), so the panel's menu is S171's
//! whole list: 7, 3 and 1; its other rows are the editor's Library ids (B-Q6 a) and C's Export.
//! Library work goes on while the profile runs (S175): only the panel's Use row is greyed then.

use gremlin_core::action_library::ItemOrigin;
use serde_json::{json, Value};

use super::rows::RowKey;

/// Where the menu opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuPlace {
    Window,
    Panel,
}

impl MenuPlace {
    /// "window" or "panel" (the Qt element's argument).
    pub fn of_word(word: &str) -> Option<MenuPlace> {
        match word.trim() {
            "window" => Some(MenuPlace::Window),
            "panel" => Some(MenuPlace::Panel),
            _ => None,
        }
    }
}

/// The profile is running (16 S164; the glossary's words, Stage 1's).
pub const RUNNING: &str = "The profile is running.";

/// One row of the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuRow {
    pub text: &'static str,
    pub action_id: &'static str,
    pub enabled: bool,
    pub reason: &'static str,
}

impl MenuRow {
    fn on(text: &'static str, action_id: &'static str) -> MenuRow {
        MenuRow {
            text,
            action_id,
            enabled: true,
            reason: "",
        }
    }

    pub fn json(&self) -> Value {
        json!({
            "text": self.text,
            "actionId": self.action_id,
            "enabled": self.enabled,
            "reason": self.reason,
        })
    }
}

/// The ids a menu's rows run: the window's own (13 S179, B-Q5 a) or the editor's Library ids
/// (B-Q6 a) with C's Export.
struct Ids {
    duplicate: &'static str,
    rename: &'static str,
    describe: &'static str,
    export: &'static str,
    show_in_folder: &'static str,
    delete: &'static str,
}

impl Ids {
    fn of(place: MenuPlace) -> Ids {
        match place {
            MenuPlace::Window => Ids {
                duplicate: "actionLibrary.duplicateToMine",
                rename: "actionLibrary.rename",
                describe: "actionLibrary.describe",
                export: "actionLibrary.export",
                show_in_folder: "actionLibrary.showInFolder",
                delete: "actionLibrary.delete",
            },
            MenuPlace::Panel => Ids {
                duplicate: "flowEditor.library.duplicateToMine",
                rename: "flowEditor.library.rename",
                describe: "flowEditor.library.describe",
                export: "flowEditor.flow.export",
                show_in_folder: "flowEditor.library.showInFolder",
                delete: "flowEditor.library.delete",
            },
        }
    }
}

/// The rows of a row's menu, in S171's order. `origin` is None for a Plain action.
pub fn menu_rows(origin: Option<ItemOrigin>, place: MenuPlace, running: bool) -> Vec<MenuRow> {
    let ids = Ids::of(place);
    let mut rows = Vec::new();
    if place == MenuPlace::Panel {
        rows.push(MenuRow {
            text: "Use in Flow Editor",
            action_id: "flowEditor.flow.insert",
            enabled: !running,
            reason: if running { RUNNING } else { "" },
        });
    }
    let Some(origin) = origin else {
        return rows;
    };
    rows.push(MenuRow::on("Duplicate to Mine", ids.duplicate));
    let own = origin != ItemOrigin::BuiltIn;
    if own {
        rows.push(MenuRow::on("Rename...", ids.rename));
        rows.push(MenuRow::on("Edit Description...", ids.describe));
    }
    rows.push(MenuRow::on("Export Flow...", ids.export));
    if own {
        rows.push(MenuRow::on("Show in Folder", ids.show_in_folder));
        rows.push(MenuRow::on("Delete...", ids.delete));
    }
    rows
}

/// `menu_json` (contract B 3.3): `{row: <key>, rows: [{text, actionId, enabled, reason}]}`.
pub fn menu_json(
    key: &RowKey,
    origin: Option<ItemOrigin>,
    place: MenuPlace,
    running: bool,
) -> Value {
    json!({
        "row": key.text(),
        "rows": menu_rows(origin, place, running).iter().map(MenuRow::json).collect::<Vec<_>>(),
    })
}
