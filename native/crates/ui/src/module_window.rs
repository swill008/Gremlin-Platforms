// SPDX-License-Identifier: GPL-3.0-only

//! Home's status cards (03 S34-S90, 01 S143): the rules of `ModuleListModel` in
//! `gremlin/ui/module_model.py` that need no Qt, no hardware and no module file. The saved
//! card layout (hidden cards, order, stacks, sizes, split, compact view), its Undo / Redo
//! steps, which card shows, the target text of each card, the can't-send line and tip, and
//! the card status. Moved from `module_model.py`, names kept (`merged_order` is
//! `_merged_order`, `Home::stack_selected` is `ModuleListModel._stack_selected`).
//!
//! No Qt. What stays behind the backend (Python until the model is ported): reading and
//! writing the layout options ([`Status`]: `config.Configuration` under display/status and
//! `window_placement`'s Home divider), the Logical Device picture and a device image kept
//! for Undo, the module files (through the closure of [`renamed_cards`]), the profile's wires
//! and can't-send bindings, hardware and vJoy checks, the card rows' own reload, the
//! joystick polling, and the module file watch (`ModuleFileWatch.mapParts` stats the file, so
//! it stays with the store reads; [`map_parts`] is its text rule).
//!
//! Python's slots call `self._reload()`, `panesChanged.emit()` and the like in the middle of a
//! slot. Here a slot records [`Effect`]s in order in [`Home::take_effects`]; the model runs
//! them in that order when the slot returns (the rows are replaced at a reload, so a slot
//! never relies on rows replaced inside itself).

use std::collections::{BTreeMap, BTreeSet};

use gremlin_core::action_write::PyInt;
use gremlin_core::modules;
use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

pub use gremlin_core::json_value::truthy;

/// The `display` / `status` option names (`_CFG_*`).
pub const CFG_HIDDEN: &str = "hidden-slugs";
pub const CFG_ORDER: &str = "card-order";
pub const CFG_SHOW_STUBS: &str = "show-stubs";
pub const CFG_SPLIT: &str = "split-mode";
pub const CFG_COMPACT: &str = "compact-view";
/// The Home band's Show disconnected tick box (03 S81, S96; on by default).
pub const CFG_SHOW_DISCONNECTED: &str = "show-disconnected";
pub const CFG_SPLIT_RATIO: &str = "split-ratio";
pub const CFG_STACKS: &str = "card-stacks";
pub const CFG_SIZES: &str = "card-sizes";
pub const CFG_KEPT_STUBS: &str = "kept-stubs";

/// The window Module Setup's imports (and their Undo) belong to.
pub const IMPORT_WINDOW: &str = "Configure Module";
/// Module Setup's edit (`HardwareProfile.beginEditFor(name, "setup")`).
pub const SETUP_EDIT: &str = "setup";
/// Home's Undo / Redo depth.
pub const HOME_STEPS: usize = 50;
/// The options one Home step keeps and puts back.
pub const HOME_LAYOUT_KEYS: [&str; 6] = [
    CFG_ORDER,
    CFG_STACKS,
    CFG_SIZES,
    CFG_COMPACT,
    CFG_SPLIT,
    CFG_SHOW_DISCONNECTED,
];

pub const DAMAGED_STATUS: &str = "This module file is damaged, so its inputs are blocked.";
/// The status of a card whose device is not plugged in (03 S96); the card's tag says it.
pub const NOT_CONNECTED_STATUS: &str = "Not connected";
/// A card's can't-send tip lists this many bindings, then "... and n more".
pub const CANT_SEND_TIP_LIMIT: usize = 10;
/// Pictures Import Image takes as they are; anything else is saved as `.jpg`.
pub const PHOTO_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".bmp"];

/// Where an OSC input's friendly name is kept in OSC's claim (`osc_friendly_key`).
pub fn osc_friendly_key(uid: &str) -> String {
    format!("osc:{uid}")
}

/// The extension Import Image saves a picture as (`import_photo`): the picked file's own
/// when it is one of [`PHOTO_EXT`], else `.jpg`. `suffix` is `Path.suffix` as written.
pub fn photo_ext(suffix: &str) -> String {
    let lower = pytext::lower(suffix);
    if PHOTO_EXT.contains(&lower.as_str()) {
        lower
    } else {
        ".jpg".to_string()
    }
}

/// The file a picture is saved as: `photo<ext>`.
#[cfg(test)]
pub fn photo_name(suffix: &str) -> String {
    format!("photo{}", photo_ext(suffix))
}

/// An input card takes Add / Change / Remove Image (`_takes_image`).
pub fn takes_image(row: &Card) -> bool {
    row.direction == "source" && row.slug != "logical"
}

/// The Device Mapping Editor's keys of a module file's map (`_MAP_KEYS`).
pub const MAP_KEYS: [&str; 1] = ["nodes"];

/// `map_parts`: the map parts of the module file's document as one string, "" when the file is
/// missing, damaged or empty. `json.dumps({"nodes": doc.get("nodes")}, sort_keys=True)`.
pub fn map_parts(doc: Option<&Value>) -> String {
    let Some(doc) = doc else {
        return String::new();
    };
    if !truthy(doc) {
        return String::new();
    }
    let mut parts = Map::new();
    for key in MAP_KEYS {
        parts.insert(
            key.to_string(),
            doc.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    pyjson::dumps(&Value::Object(parts), &Style::DEFAULT.sorted())
}

/// The stored defaults of a card's page Appearance (`_DEFAULT_VIEW`).
pub fn default_view() -> Value {
    json!({
        "layout": "pads_meters_grid",
        "padAX": 1,
        "padAY": 2,
        "padBX": 4,
        "padBY": 5,
        "showPads": true,
        "showHats": true,
        "showMeters": true,
        "meterStyle": "vertical",
        "meterWidth": 22,
        "meters": [],
        "buttonSize": "medium",
        "buttonColumns": 12,
        "buttonWidth": 64,
        "colorLive": "",
        "colorMeter": "",
        "colorPress": "",
        "colorScreen": "#00000000",
        "screenImage": "",
    })
}

mod card_rows;
mod card_sizes;
mod cards;
mod home;
pub mod live;
mod options;
mod stacks;
mod status;
mod steps;
mod view;

pub use card_rows::*;
pub use cards::*;
pub use options::*;
pub use status::*;
pub use steps::*;

/// The status cards' layout rules (the part of `ModuleListModel` that holds the cards, the
/// focus, the hidden names and the Undo / Redo steps).
#[derive(Debug, Default)]
pub struct Home {
    /// The cards showing now (`_rows`); the model replaces them at each reload.
    pub rows: Vec<Card>,
    /// `_focus`.
    pub focus: String,
    /// `_hidden_names`: slug to the name a hidden card shows.
    pub hidden_names: BTreeMap<String, String>,
    undo_steps: Vec<Step>,
    redo_steps: Vec<Step>,
    step_depth: u32,
    divider_before: Option<Map<String, Value>>,
    steps_profile: Option<u64>,
    effects: Vec<Effect>,
    /// `_last`: each card's last input line, (friendly, hardware).
    last: BTreeMap<String, (String, String)>,
}

#[cfg(test)]
mod tests;
