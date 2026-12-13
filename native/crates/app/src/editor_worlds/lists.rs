// SPDX-License-Identifier: GPL-3.0-only

//! The selection lists and identifier objects of the editors (Python `LabelValueSelectionModel`
//! kept in `rec.extra`, `input_identifier.make`): [`AppLists`] and [`AppIdentifiers`] over the
//! program's Qt objects ([`EditorObjects`]). The objects are children of the editor's model
//! (Python's `parent=editor`), so they go with it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use gremlin_core::event::InputType;
use gremlin_ui::action_editor_backend::rest_world::{
    IdFields, Identifiers, PickerFacts, SelectionLists,
};
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::action_editor_host::Handle;

use super::objects::EditorObjects;
use super::picker::PickerSource;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One held list: its object and its entries.
struct Held {
    address: u64,
    labels: Vec<String>,
    values: Vec<String>,
    bootstrap: Vec<String>,
}

/// The lists the editors hold, by editor and key.
pub(crate) struct AppLists {
    objects: Arc<dyn EditorObjects>,
    held: Mutex<HashMap<(Handle, String), Held>>,
}

impl AppLists {
    pub(crate) fn new(objects: Arc<dyn EditorObjects>) -> Self {
        Self {
            objects,
            held: Mutex::new(HashMap::new()),
        }
    }

    fn parent(&self, handle: Handle) -> u64 {
        self.objects.editor(handle).unwrap_or(0)
    }

    /// Puts a new list in place of the held one; the old one is deleted later.
    fn put(
        &self,
        handle: Handle,
        key: &str,
        entries: (&[String], &[String], &[String]),
        selected: Option<usize>,
    ) -> u64 {
        let (labels, values, bootstrap) = entries;
        let address =
            self.objects
                .list_new(self.parent(handle), labels, values, bootstrap, selected);
        let old = lock(&self.held).insert(
            (handle, key.to_owned()),
            Held {
                address,
                labels: labels.to_vec(),
                values: values.to_vec(),
                bootstrap: bootstrap.to_vec(),
            },
        );
        if let Some(old) = old {
            self.objects.delete_later(old.address);
        }
        address
    }
}

impl SelectionLists for AppLists {
    /// `reuse_or_replace_selection_model`: the held list when it holds the same entries,
    /// else a new one with the selected value kept when the new entries have it.
    fn reuse_or_replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
    ) -> u64 {
        let kept = {
            let held = lock(&self.held);
            match held.get(&(handle, key.to_owned())) {
                Some(h) if h.labels == labels && h.values == values && h.bootstrap == bootstrap => {
                    return h.address;
                }
                Some(h) => self
                    .objects
                    .list_index(h.address)
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| h.values.get(i).cloned()),
                None => None,
            }
        };
        let selected = kept.and_then(|value| values.iter().position(|v| *v == value));
        self.put(handle, key, (labels, values, bootstrap), selected)
    }

    fn held(&self, handle: Handle, key: &str) -> Option<u64> {
        lock(&self.held)
            .get(&(handle, key.to_owned()))
            .map(|h| h.address)
    }

    fn selection(&self, handle: Handle, key: &str) -> Option<i64> {
        let address = self.held(handle, key)?;
        self.objects.list_index(address)
    }

    fn replace(
        &self,
        handle: Handle,
        key: &str,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
        selected: i64,
    ) -> u64 {
        self.put(
            handle,
            key,
            (labels, values, bootstrap),
            usize::try_from(selected).ok(),
        )
    }
}

/// The identifier objects of the editors.
pub(crate) struct AppIdentifiers {
    objects: Arc<dyn EditorObjects>,
    picker: Arc<dyn PickerSource>,
    views: Mutex<HashMap<(Handle, i64), u64>>,
}

impl AppIdentifiers {
    pub(crate) fn new(objects: Arc<dyn EditorObjects>, picker: Arc<dyn PickerSource>) -> Self {
        Self {
            objects,
            picker,
            views: Mutex::new(HashMap::new()),
        }
    }

    fn made(&self, handle: Handle, fields: &IdFields) -> u64 {
        let parent = self.objects.editor(handle).unwrap_or(0);
        let address = self.objects.identifier_new(parent);
        self.objects.identifier_set(address, fields);
        address
    }
}

impl Identifiers for AppIdentifiers {
    fn make(&self, handle: Handle, guid: Option<&str>, kind: Option<InputType>, id: &Value) -> u64 {
        self.made(
            handle,
            &IdFields {
                guid: guid.map(str::to_owned),
                kind,
                id: id.clone(),
            },
        )
    }

    /// An axis pair editor's axis `idx`: one object per editor and axis, made when first
    /// asked, with no device, type or number yet.
    fn view(&self, handle: Handle, idx: i64) -> u64 {
        let known = lock(&self.views).get(&(handle, idx)).copied();
        if let Some(address) = known {
            return address;
        }
        let address = self.made(
            handle,
            &IdFields {
                guid: None,
                kind: None,
                id: Value::Null,
            },
        );
        lock(&self.views).insert((handle, idx), address);
        address
    }

    fn fields(&self, address: u64) -> Option<IdFields> {
        self.objects.identifier_get(address)
    }

    fn set_fields(&self, address: u64, fields: IdFields) {
        self.objects.identifier_set(address, &fields);
    }

    /// Map to Logical Device's control picker: a QObject of its own, the editor's child
    /// (Python `ControlPicker`), made when first asked and the editor's own after.
    fn control_picker(&self, record: &Record) -> u64 {
        let Some(parent) = self.objects.editor(record.handle) else {
            ::log::error!(
                target: "system",
                "Map to Logical Device: editor {} has no object for its control picker",
                record.handle
            );
            return 0;
        };
        self.objects.control_picker_new(parent, record.handle)
    }

    fn picker_facts(
        &self,
        record: &Record,
        kind: InputType,
        id: i64,
        uid: Option<&str>,
    ) -> PickerFacts {
        self.picker.facts(record, kind, id, uid)
    }
}

#[cfg(test)]
mod tests;
