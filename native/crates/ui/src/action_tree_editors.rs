// SPDX-License-Identifier: GPL-3.0-only

//! One editor object per node of a binding's action tree (the Qt half of Python's
//! `InputItemBindingModel._create_action_models`): each `InputItemBindingModel` holds the
//! editors of its binding, children of it, made through the installed
//! [`RustEditorBackend`](crate::action_editor_backend::RustEditorBackend) (a record per
//! node) and the editor models' factory. The binding model's `rootAction` is node 0's
//! editor.
//!
//! When the tree changes (the backend's move, remove and sync, the binding model's Treat
//! as) the editors are made again: the old ones are let go (their records closed, the
//! objects deleted once control is back in the event loop, so a slot of one of them that
//! asked for the change finishes first) and the binding model sends `rootActionChanged`.
//!
//! The app's `EditorWorld` gives its `binding_redrawn` and `editor_objects` to
//! [`redrawn`] and [`objects`]. Main thread only (Qt objects).

use std::sync::Mutex;

use crate::action_editor_backend::installed;
use crate::action_editor_host::Handle;
use crate::action_editor_models::{delete_later, emit, new_editor};
use crate::profile_qml::bindings::BindingAt;

/// One binding model's editors.
struct Entry {
    /// The `InputItemBindingModel`'s address (the editors' parent).
    model: usize,
    at: BindingAt,
    enumeration_index: i64,
    /// Per node: the record and the editor object (0: the action type has no editor).
    editors: Vec<(Handle, usize)>,
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn entries() -> std::sync::MutexGuard<'static, Vec<Entry>> {
    ENTRIES.lock().unwrap_or_else(|e| e.into_inner())
}

/// A binding model was made: its editors are made when `rootAction` is first read.
pub fn attach(model: usize, at: BindingAt, enumeration_index: i64) {
    entries().push(Entry {
        model,
        at,
        enumeration_index,
        editors: Vec::new(),
    });
}

/// The binding model is going: its editors' records close (Qt frees the objects, its
/// children).
pub fn detach(model: usize) {
    let gone: Vec<Entry> = {
        let mut all = entries();
        let (gone, kept) = std::mem::take(&mut *all)
            .into_iter()
            .partition(|e| e.model == model);
        *all = kept;
        gone
    };
    if let Some(backend) = installed() {
        for entry in gone {
            for (handle, _) in entry.editors {
                backend.close_editor(handle);
            }
        }
    }
}

/// Makes the editors of every node (no lock held: an editor's set-up may call back).
fn make(model: usize, at: &BindingAt, enumeration_index: i64) -> Vec<(Handle, usize)> {
    let Some(backend) = installed() else {
        return Vec::new();
    };
    let count = backend.tree(at).tree().nodes().len();
    let mut made = Vec::with_capacity(count);
    for node in 0..count {
        let Some(handle) = backend.open_editor(at, node, enumeration_index) else {
            made.push((0, 0));
            continue;
        };
        let tag = backend.record(handle).map(|r| r.tag).unwrap_or_default();
        let address = new_editor(&tag, handle, model);
        if address == 0 {
            backend.close_editor(handle);
            made.push((0, 0));
        } else {
            made.push((handle, address));
        }
    }
    made
}

/// The root editor's address of the binding model at `model` (its editors made on first
/// use); 0 without a backend or for a model not attached.
pub fn root_editor(model: usize) -> usize {
    let found = {
        let all = entries();
        all.iter().find(|e| e.model == model).map(|e| {
            (
                e.editors.first().map(|(_, a)| *a),
                e.at.clone(),
                e.enumeration_index,
            )
        })
    };
    let Some((first, at, index)) = found else {
        return 0;
    };
    if let Some(address) = first {
        return address;
    }
    let made = make(model, &at, index);
    let root = made.first().map_or(0, |(_, a)| *a);
    if let Some(entry) = entries().iter_mut().find(|e| e.model == model) {
        entry.editors = made;
    }
    root
}

/// Lets go of one binding model's editors and makes them again (no signal).
pub fn remake(model: usize) {
    let old = {
        let mut all = entries();
        let Some(entry) = all.iter_mut().find(|e| e.model == model) else {
            return;
        };
        (
            std::mem::take(&mut entry.editors),
            entry.at.clone(),
            entry.enumeration_index,
        )
    };
    let (editors, at, index) = old;
    if let Some(backend) = installed() {
        for (handle, address) in editors {
            backend.close_editor(handle);
            delete_later(address);
        }
    }
    let made = make(model, &at, index);
    if let Some(entry) = entries().iter_mut().find(|e| e.model == model) {
        entry.editors = made;
    }
}

/// `EditorWorld::binding_redrawn`: every binding model of that binding makes its editors
/// again and sends `rootActionChanged` (Python `_create_action_models` and the signal).
pub fn redrawn(at: &BindingAt) {
    let models: Vec<usize> = entries()
        .iter()
        .filter(|e| e.at.root == at.root)
        .map(|e| e.model)
        .collect();
    for model in models {
        remake(model);
        emit(model, "rootActionChanged");
    }
}

/// `EditorWorld::editor_objects`: the editors of these nodes (of the first binding model
/// of that binding; 0 for a node without one).
pub fn objects(at: &BindingAt, nodes: &[usize]) -> Vec<u64> {
    let all = entries();
    let Some(entry) = all.iter().find(|e| e.at.root == at.root) else {
        return Vec::new();
    };
    nodes
        .iter()
        .map(|n| entry.editors.get(*n).map_or(0, |(_, a)| *a as u64))
        .collect()
}

#[cfg(test)]
mod tests; // off-screen, in its own process
