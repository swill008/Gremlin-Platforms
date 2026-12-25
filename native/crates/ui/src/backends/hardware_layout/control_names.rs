// SPDX-License-Identifier: GPL-3.0-only

//! A joystick control's own name for the Binding Flow Editor (LG19, the user 2026-12-25: 100 a,
//! 101 a, "so this wuld need one owner"), by the Device Bindings page's one owner of it (S129):
//! the held name, unsaved until File > Save Profile writes it into the device's module file
//! (the name Module Setup reads), else the file's. Rename on the map is the page's own Rename:
//! the same rule ([`own_name`]), the same held write and one step in the Device Bindings place
//! (`Rename <system name>`), which Undo plays back through this page's restore (B1).

use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, ListenerId, PendingListener};
use gremlin_core::profile_model::{normalize_uuid, PagePart, PageRestore};
use serde_json::{json, Map, Value};

use super::restore_maker;
use crate::binding_pages::hardware_layout::own_name;
use crate::binding_pages::page_restore::RedrawNotice;

/// One control as the held names know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedControl {
    /// The device's id (any form).
    pub guid: String,
    /// The held name's key: "button:3", "axis:1", "hat:1".
    pub key: String,
    /// The device's name, by which its module file is found.
    pub device_name: String,
    /// Its system name ("Button 3"): renamed to it, the control has no name of its own.
    pub system: String,
}

/// The program's one: the held layouts and the Device Bindings place's redraw notice.
pub struct ControlNames {
    held: Arc<HeldLayouts>,
    redraw: RedrawNotice,
}

impl ControlNames {
    pub fn new(held: Arc<HeldLayouts>, redraw: RedrawNotice) -> Self {
        Self { held, redraw }
    }

    /// Hears every change of the held names, from any window (a rename, an Undo, a save): the
    /// map draws its titles again.
    pub fn listen(&self, callback: PendingListener) -> ListenerId {
        self.held.add_listener(callback)
    }

    pub fn unlisten(&self, id: ListenerId) {
        self.held.remove_listener(id);
    }

    /// The control's own name, unsaved included; "" when it has none.
    pub fn name(&self, c: &NamedControl) -> String {
        self.held.friendly_name_for(&c.guid, &c.key, &c.device_name)
    }

    /// Renames it as the page's Rename does ("" or its system name clears it): the name is
    /// held, and the step's page part and restore come back for the caller to put on the
    /// profile's one list. None: the name is as it was (no step, 06 S83).
    pub fn rename(&self, c: &NamedControl, text: &str) -> Option<(PagePart, PageRestore)> {
        let old = self.name(c);
        let new = own_name(text, &c.system);
        if new == old {
            return None;
        }
        let before = self.memento(c, &old);
        self.held
            .set_pending_name(&c.guid, &c.key, &new, &c.device_name);
        let after = self.memento(c, &new);
        let part = PagePart {
            device: Some(normalize_uuid(&c.guid)),
            modes: Vec::new(),
            before,
            after,
        };
        Some((
            part,
            restore_maker(Arc::clone(&self.held), self.redraw.clone())(),
        ))
    }

    /// The page's memento (`HardwareStore::memento`) with this control's name only: its held
    /// layout as it is, so playing it back changes the one name.
    fn memento(&self, c: &NamedControl, name: &str) -> Value {
        let layout = self.held.layout_for(&c.guid, &c.device_name);
        let group_of: Map<String, Value> = layout
            .group_of
            .iter()
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        json!({
            "guid": c.guid,
            "device_name": c.device_name,
            "layout": {"groups": layout.groups, "order": layout.order, "group_of": group_of},
            "names": {c.key.as_str(): name},
        })
    }
}
