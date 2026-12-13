// SPDX-License-Identifier: GPL-3.0-only

//! The window placement settings over the program's settings (`gremlin/ui/window_placement.py`
//! `_ensure`, `cfg.value`, `cfg.set`): [`AppPlacement`] is `window_placement::PlacementBackend`.
//! The HidHide window keeps its pane divider here (`pane-splits`). It registers the same
//! twelve settings in the same order, keeping a value that exists already, as Python did on
//! every call.

use std::sync::Arc;

use gremlin_core::config::{Config, PropertyType, Value};
use gremlin_core::pyjson::{self, Style};
use gremlin_ui::window_placement::{
    PlacementBackend, DEFAULT_H, DEFAULT_W, KEY_CLOSE_PANE, KEY_DISPLAY_PANELS, KEY_H,
    KEY_LIST_APPEARANCE, KEY_MAX, KEY_PANE_W, KEY_TOOLS, KEY_TOOL_ROWS, KEY_W, KEY_X, KEY_Y,
};
use serde_json::{Map, Value as Json};

const SECTION: &str = "global";
const GROUP: &str = "internal";
/// `KEY_SPLITS` (the Rust side keeps the name in `backends::hidhide`).
const KEY_SPLITS: &str = "pane-splits";

/// What one placement setting holds.
enum Kind {
    Int(i64),
    Bool(bool),
    Text(&'static str),
}

const SPECS: [(&str, Kind); 12] = [
    (KEY_X, Kind::Int(0)),
    (KEY_Y, Kind::Int(0)),
    (KEY_W, Kind::Int(DEFAULT_W)),
    (KEY_H, Kind::Int(DEFAULT_H)),
    (KEY_MAX, Kind::Bool(false)),
    (KEY_DISPLAY_PANELS, Kind::Text("{}")),
    (KEY_CLOSE_PANE, Kind::Bool(false)),
    (KEY_PANE_W, Kind::Int(560)),
    (KEY_TOOLS, Kind::Text("{}")),
    (KEY_SPLITS, Kind::Text("{}")),
    (KEY_TOOL_ROWS, Kind::Text("{}")),
    (KEY_LIST_APPEARANCE, Kind::Text("{}")),
];

/// The placement settings in the program's settings file.
pub(crate) struct AppPlacement {
    config: Arc<Config>,
}

impl AppPlacement {
    pub(crate) fn new(config: Arc<Config>) -> Self {
        Self { config }
    }
}

impl PlacementBackend for AppPlacement {
    fn ensure(&self) {
        for (name, kind) in &SPECS {
            let (data_type, initial, properties) = match kind {
                Kind::Int(i) => {
                    let mut range = Map::new();
                    range.insert("min".to_owned(), Json::from(-100_000));
                    range.insert("max".to_owned(), Json::from(100_000));
                    (PropertyType::Int, Value::Int(*i), range)
                }
                Kind::Bool(b) => (PropertyType::Bool, Value::Bool(*b), Map::new()),
                Kind::Text(t) => (
                    PropertyType::String,
                    Value::Text((*t).to_owned()),
                    Map::new(),
                ),
            };
            // A value that exists is kept, as `_ensure` read it before registering.
            let initial = if self.config.exists(SECTION, GROUP, name) {
                self.config.value(SECTION, GROUP, name).unwrap_or(initial)
            } else {
                initial
            };
            if let Err(error) = self.config.register(
                SECTION,
                GROUP,
                name,
                data_type,
                initial,
                "Saved main window placement.",
                properties,
                false,
            ) {
                log::warn!(target: "system", "Window placement: {name} not registered: {error}");
            }
        }
    }

    /// `json.dumps(cfg.value(...))`; `null` when it cannot be read.
    fn value(&self, key: &str) -> String {
        let json = match self.config.value(SECTION, GROUP, key) {
            Ok(Value::Int(i)) => Json::from(i),
            Ok(Value::Bool(b)) => Json::Bool(b),
            Ok(Value::Text(t) | Value::Path(t)) => Json::String(t),
            Ok(Value::Float(f)) => Json::from(f),
            _ => Json::Null,
        };
        pyjson::dumps(&json, &Style::DEFAULT)
    }

    /// `cfg.set(..., json.loads(text))`; a value the setting refuses is logged.
    fn set(&self, key: &str, json_text: &str) {
        let value = match pyjson::parse(json_text) {
            Ok(Json::Bool(b)) => Value::Bool(b),
            Ok(Json::Number(n)) => match n.as_i64() {
                Some(i) => Value::Int(i),
                None => Value::Float(n.as_f64().unwrap_or(0.0)),
            },
            Ok(Json::String(t)) => Value::Text(t),
            _ => return,
        };
        if let Err(error) = self.config.set(SECTION, GROUP, key, value) {
            log::warn!(target: "system", "Window placement: {key} not saved: {error}");
        }
    }

    /// The program's main window is not one of these settings' business here.
    fn main_window_address(&self) -> usize {
        0
    }
}
