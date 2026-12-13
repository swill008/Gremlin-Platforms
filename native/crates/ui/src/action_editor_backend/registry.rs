// SPDX-License-Identifier: GPL-3.0-only

//! Every action type's own editor calls, registered in one place (ACT-INSTALL): the 10
//! families (`register_tag` of each) over the worlds the program supplies. Python registered
//! them where each action's model module was imported (`action_plugins/*/model.py`); the
//! tags with no calls of their own (the table-driven editors) are answered by `fields`.

use std::sync::Arc;

use super::condition::{ConditionCalls, ConditionEnv};
use super::macro_tag::{MacroTag, MacroWorld};
use super::map_to_keyboard::SharedLayout;
use super::map_to_xbox::XboxWorld;
use super::response_curve::CurveWorld;
use super::rest_world::{Identifiers, SelectionLists};
use super::send_osc::OscWorld;
use super::{axis_pair, map_to_keyboard, map_to_logical_device, map_to_xbox, reference};
use super::{response_curve, send_osc, RustEditorBackend};

/// What the families need from the program, one world each.
pub struct FamilyWorlds {
    pub condition: Arc<dyn ConditionEnv>,
    pub macro_world: Arc<dyn MacroWorld>,
    pub osc: Arc<dyn OscWorld>,
    pub xbox: Arc<dyn XboxWorld>,
    pub curve: Arc<dyn CurveWorld>,
    pub layout: Arc<dyn SharedLayout>,
    pub lists: Arc<dyn SelectionLists>,
    pub ids: Arc<dyn Identifiers>,
}

/// The calls the program talks to after they are registered: the Condition editor's
/// notices (`device_names_changed`, `condition_changed`) and Macro's recorder
/// (`queue_event`, `queue_osc`).
pub struct Registered {
    pub condition: Arc<ConditionCalls>,
    pub macro_tag: Arc<MacroTag>,
}

/// The tags registered here, sorted.
pub const TAGS: [&str; 10] = [
    "condition",
    "dual-axis-deadzone",
    "macro",
    "map-to-keyboard",
    "map-to-logical-device",
    "map-to-xbox",
    "merge-axis",
    "reference",
    "response-curve",
    "send-osc",
];

/// Registers every family's calls with the backend.
pub fn register_all(backend: &RustEditorBackend, worlds: FamilyWorlds) -> Registered {
    let condition = Arc::new(ConditionCalls::new(worlds.condition));
    backend.register_tag("condition", condition.clone());
    let macro_tag = Arc::new(MacroTag::new(worlds.macro_world));
    backend.register_tag("macro", macro_tag.clone());
    map_to_keyboard::register(backend, worlds.layout);
    map_to_logical_device::register(backend, Arc::clone(&worlds.ids));
    map_to_xbox::register(backend, worlds.xbox);
    send_osc::register(backend, worlds.osc);
    response_curve::register(backend, worlds.curve);
    reference::register(backend, Arc::clone(&worlds.lists));
    axis_pair::register(backend, worlds.ids, worlds.lists);
    Registered {
        condition,
        macro_tag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The registry covers every tag a family agent registered (a new family's tag must be
    /// added here and to `TAGS`).
    #[test]
    fn the_tags_are_the_ten_family_tags_in_order() {
        let mut sorted = TAGS;
        sorted.sort_unstable();
        assert_eq!(sorted, TAGS);
        let table: Vec<&str> = gremlin_actions::plugin_table::PLUGINS
            .iter()
            .map(|(tag, _, _)| *tag)
            .collect();
        for tag in TAGS {
            assert!(table.contains(&tag), "{tag} is not an action type");
        }
    }
}
