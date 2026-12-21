// SPDX-License-Identifier: GPL-3.0-only

// The bridge and Rust impl of the Reference editor model (`ReferenceModel`) on the rules in
// `action_editors/reference.rs`: the library's actions, inputs and pick list are read from
// the backend's Reference calls on each read of `actions` (the Python model read them live),
// the rules decide the list, and the backend keeps the `LabelValueSelectionModel` handed to
// QML (`ReferenceCalls::listing`). The two flows replace the placeholder through the rules'
// own lines (`library.get_action`, `library.adopt` / `library.duplicate`,
// `binding.append_action`, `binding.remove_action`), run in order by [`RefSink`] as the
// Reference calls' typed methods; a raise stops the rest, as it did in Python.

use super::condition_model::no_object;
use super::qobject as shims;
use super::*;

#[path = "../action_editor_reference_model_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

use crate::action_editors::reference::{Act, ReferenceEditor};

/// Rust state behind `ReferenceModel`. The rules' editor holds the list last handed out; it
/// is taken out while a rule runs, so no borrow is held across a backend call.
#[derive(Default)]
pub struct ReferenceModelRust {
    handle: Handle,
    address: usize,
    editor: RefCell<ReferenceEditor>,
}

impl Behavior for ReferenceModelRust {}

action_base!(ReferenceModel);

/// Replays the flows' effects: the model's signals through [`QtSink`], the rules' backend
/// lines in order, stopping at the first raise (`<slot> raised: ...`, once).
struct RefSink {
    inner: QtSink,
    slot: &'static str,
    failed: bool,
}

impl Sink for RefSink {
    fn signal(&mut self, name: &'static str) {
        self.inner.signal(name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        self.inner.item_signal(name, index);
    }

    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        if self.failed {
            return;
        }
        let done = editor_try(handle, |cx| {
            let calls = cx.backend.reference()?;
            match name {
                "library.get_action" => calls.get_action(cx, arg),
                "library.adopt" => calls.adopt(cx),
                // The copy was made before the rule ran (`prepare_duplicate`).
                "library.duplicate" => Ok(()),
                "binding.append_action" => calls.append_action(cx),
                "binding.remove_action" => calls.remove_placeholder(cx),
                other => Err(PyError {
                    class: "KeyError".to_owned(),
                    text: format!("'{other}'"),
                }),
            }
        });
        if let Err(e) = done {
            log::error!("{} raised: {e}", self.slot);
            self.failed = true;
        }
    }
}

impl qobject::ReferenceModel {
    fn at(&self) -> (Handle, usize) {
        (self.rust().handle, self.rust().address)
    }

    /// `actions`: the list to pick from.
    fn actions_get(&self) -> QVariant {
        let (h, a) = self.at();
        let Some(state) = editor_call(h, "actions", |cx| cx.backend.reference()?.state(cx)) else {
            return no_object();
        };
        let mut editor = std::mem::take(&mut *self.rust().editor.borrow_mut());
        // The row QML selected in the list it holds.
        if let Some(row) = state.selected.and_then(|r| u64::try_from(r).ok()) {
            editor.select(usize::try_from(row).unwrap_or(usize::MAX));
        }
        let library = &state.acts;
        // The library's pick list over the actions the rules let through.
        let pick = |selector: &dyn Fn(&Act) -> bool| -> Vec<Act> {
            let ids: Vec<String> = library
                .iter()
                .filter(|act| selector(act))
                .map(|act| act.id.clone())
                .collect();
            editor_call(h, "actions", |cx| cx.backend.reference()?.pick(cx, &ids))
                .unwrap_or_default()
        };
        let outcome = editor.actions(
            &state.own,
            &state.behavior,
            library,
            &pick,
            state.item.as_ref(),
            &state.inputs,
        );
        *self.rust().editor.borrow_mut() = editor;
        let mut sink = QtSink { address: a };
        let Some(listing) = host::finish(h, "actions", outcome, &mut sink) else {
            return no_object();
        };
        let labels: Vec<String> = listing.entries.iter().map(|e| e.label.clone()).collect();
        let values: Vec<String> = listing.entries.iter().map(|e| e.value.clone()).collect();
        let icons: Vec<String> = listing.entries.iter().map(|e| e.icon.clone()).collect();
        let selected = i64::try_from(listing.selected).unwrap_or(0);
        let address = editor_call(h, "actions", |cx| {
            let calls = cx.backend.reference()?;
            Ok(calls.listing(cx, &labels, &values, &icons, listing.reused, selected))
        });
        match address.and_then(|n| usize::try_from(n).ok()) {
            Some(address) => shims::editor_object_variant(address),
            None => no_object(),
        }
    }

    fn ref_sink(&self, slot: &'static str) -> RefSink {
        RefSink {
            inner: QtSink {
                address: self.rust().address,
            },
            slot,
            failed: false,
        }
    }

    /// Whether the action `value` names is in the library (a bad id: the rules raise).
    fn exists(&self, slot: &str, value: &str) -> bool {
        editor_call(self.rust().handle, slot, |cx| {
            Ok(cx.backend.reference()?.exists(cx, value))
        })
        .unwrap_or(false)
    }

    fn reference_action(self: Pin<&mut Self>, a0: &QString) {
        let h = self.rust().handle;
        let value = a0.to_string();
        let exists = self.exists("referenceAction", &value);
        // The id `library.adopt` answers is only a line's argument: the backend keeps the action.
        let outcome = ReferenceEditor::new().reference_action(&value, exists, &value);
        host::finish(
            h,
            "referenceAction",
            outcome,
            &mut self.ref_sink("referenceAction"),
        );
    }

    fn duplicate_action(self: Pin<&mut Self>, a0: &QString) {
        let h = self.rust().handle;
        let value = a0.to_string();
        let exists = self.exists("duplicateAction", &value);
        // `library.duplicate` runs first: its answer decides the rules' next line (nothing
        // observable happens between it and `library.get_action`, which only logs a miss).
        let mut copy: Option<String> = None;
        if exists {
            match editor_try(h, |cx| {
                cx.backend.reference()?.prepare_duplicate(cx, &value)
            }) {
                Ok(made) => copy = made.flatten(),
                Err(e) => {
                    log::error!("duplicateAction raised: {e}");
                    return;
                }
            }
        }
        let outcome = ReferenceEditor::new().duplicate_action(&value, exists, copy.as_deref());
        host::finish(
            h,
            "duplicateAction",
            outcome,
            &mut self.ref_sink("duplicateAction"),
        );
    }
}
