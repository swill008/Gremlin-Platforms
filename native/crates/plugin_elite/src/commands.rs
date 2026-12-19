// SPDX-License-Identifier: GPL-3.0-only
//! The commands table: id -> area, group, order, shown name (S14).
//!
//! `plugins/elite-dangerous/data/commands.json`, built into the DLL. Made by
//! `tools/elite_catalog_to_table.py` from EliteIntel's ActionCatalog (422 commands; data from
//! ED:Bindings, MIT, `licenses/edbindings.txt`). A command not in the table (one a later game
//! version adds) falls back to group "Other" and a name made from its id.

use crate::util::spaced;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::OnceLock;

const COMMANDS_JSON: &str = include_str!("../../../../plugins/elite-dangerous/data/commands.json");

/// Elite's four areas in StartPreset.4.start line order: (id, shown name).
pub const AREAS: [(&str, &str); 4] = [
    ("general", "General"),
    ("ship", "Ship"),
    ("srv", "SRV"),
    ("on-foot", "On Foot"),
];

/// The group of a command that is not in the table.
pub const OTHER_GROUP: &str = "Other";

/// What the table knows about one command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInfo {
    pub id: String,
    pub area: String,
    pub group: String,
    /// Order inside the group; 0 = not known (sorted after the known ones, in file order).
    pub order: u32,
    pub name: String,
    /// False for a command the table does not know.
    pub known: bool,
}

/// The loaded table.
pub struct CommandTable {
    by_id: HashMap<String, CommandInfo>,
    group_order: HashMap<String, Vec<String>>,
}

fn text_of<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key).and_then(Value::as_str)
}

fn parse(text: &str) -> CommandTable {
    let mut by_id = HashMap::new();
    let mut group_order = HashMap::new();
    if let Ok(root) = serde_json::from_str::<Value>(text) {
        if let Some(map) = root.get("groupOrder").and_then(Value::as_object) {
            for (area, groups) in map {
                let list: Vec<String> = groups
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|g| g.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                group_order.insert(area.clone(), list);
            }
        }
        if let Some(list) = root.get("commands").and_then(Value::as_array) {
            for item in list {
                let (Some(id), Some(area)) = (text_of(item, "id"), text_of(item, "area")) else {
                    continue;
                };
                let info = CommandInfo {
                    id: id.to_string(),
                    area: area.to_string(),
                    group: text_of(item, "group").unwrap_or(OTHER_GROUP).to_string(),
                    order: item
                        .get("order")
                        .and_then(Value::as_u64)
                        .and_then(|o| u32::try_from(o).ok())
                        .unwrap_or(0),
                    name: text_of(item, "name").map_or_else(|| spaced(id), str::to_string),
                    known: true,
                };
                by_id.insert(id.to_string(), info);
            }
        }
    }
    CommandTable { by_id, group_order }
}

/// The table built into the DLL.
pub fn table() -> &'static CommandTable {
    static TABLE: OnceLock<CommandTable> = OnceLock::new();
    TABLE.get_or_init(|| parse(COMMANDS_JSON))
}

/// The area a command probably belongs to when the table does not know it, from its id's prefix:
/// `Humanoid...` On Foot, `Buggy...` SRV, the camera, map and interface commands General, else Ship.
fn guess_area(id: &str) -> &'static str {
    const GENERAL: [&str; 9] = [
        "UI_",
        "GalaxyMap",
        "CamZoom",
        "CamTranslate",
        "FreeCam",
        "StoreCamera",
        "Holo",
        "Playlist",
        "Interface",
    ];
    if id.starts_with("Humanoid") {
        "on-foot"
    } else if id.starts_with("Buggy") {
        "srv"
    } else if GENERAL.iter().any(|p| id.starts_with(p)) {
        "general"
    } else {
        "ship"
    }
}

impl CommandTable {
    /// The table's row for `id`, or the fallback (group "Other", name made from the id).
    pub fn info(&self, id: &str) -> CommandInfo {
        if let Some(info) = self.by_id.get(id) {
            return info.clone();
        }
        CommandInfo {
            id: id.to_string(),
            area: guess_area(id).to_string(),
            group: OTHER_GROUP.to_string(),
            order: 0,
            name: spaced(id),
            known: false,
        }
    }

    /// Where a group stands in its area's list; "Other" and unknown groups come last.
    pub fn group_rank(&self, area: &str, group: &str) -> usize {
        if group == OTHER_GROUP {
            return usize::MAX;
        }
        self.group_order
            .get(area)
            .and_then(|l| l.iter().position(|g| g == group))
            .unwrap_or(usize::MAX - 1)
    }
}
