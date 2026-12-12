// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (`include!`), so the bridge sees its private
// methods. The Reference editor model (`ReferenceModel`) on the rules in
// `action_editors/reference.rs`: the library's actions, inputs and pick list are read from
// Python on each read of `actions` (the Python model read them live), the rules decide the
// list, and Python keeps the `LabelValueSelectionModel` handed to QML (`ref_listing`). The
// two flows replace the placeholder through the rules' own lines (`library.get_action`,
// `library.adopt` / `library.duplicate`, `binding.append_action`, `binding.remove_action`),
// run in order by [`RefSink`]; a Python raise stops the rest, as it did in Python.

use crate::action_editors::condition::It;
use crate::action_editors::reference::{Act, Input, ReferenceEditor};

/// Rust state behind `ReferenceModel`. The rules' editor holds the list last handed out; it
/// is taken out while a rule runs, so no borrow is held across a Python call.
#[derive(Default)]
pub struct ReferenceModelRust {
    handle: Handle,
    address: usize,
    editor: RefCell<ReferenceEditor>,
}

impl Behavior for ReferenceModelRust {}

action_base!(ReferenceModel);

fn act_of(v: &Value) -> Option<Act> {
    Some(Act {
        id: v.get("id")?.as_str()?.to_owned(),
        tag: v.get("tag")?.as_str()?.to_owned(),
        behavior: It::from_name(v.get("behavior")?.as_str()?).unwrap_or(It::Invalid),
        label: v.get("label")?.as_str()?.to_owned(),
        icon: v.get("icon")?.as_str()?.to_owned(),
        children: v
            .get("children")?
            .as_array()?
            .iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect(),
    })
}

fn input_of(v: &Value) -> Option<Input> {
    Some(Input {
        mode: v.get("mode")?.as_str()?.to_owned(),
        device: v.get("device")?.as_str()?.to_owned(),
        name: v.get("name")?.as_str()?.to_owned(),
        uid: v.get("uid")?.as_str()?.to_owned(),
        roots: v
            .get("roots")?
            .as_array()?
            .iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect(),
        is_item: v.get("is_item")?.as_bool()?,
    })
}

fn acts_of(v: Option<&Value>) -> Vec<Act> {
    v.and_then(Value::as_array)
        .map(|l| l.iter().filter_map(act_of).collect())
        .unwrap_or_default()
}

/// Replays the flows' effects: the model's signals through [`QtSink`], the rules' backend
/// lines in order, stopping at the first Python raise (`<slot> raised: ...`, once).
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
        if let Err(e) = host::try_call(handle, name, vec![json!(arg)]) {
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
        let state = host::call(h, "actions", "ref_state", Vec::new());
        let Some(state) = state.as_object() else {
            return QVariant::default();
        };
        let library = acts_of(state.get("acts"));
        let inputs: Vec<Input> = state
            .get("inputs")
            .and_then(Value::as_array)
            .map(|l| l.iter().filter_map(input_of).collect())
            .unwrap_or_default();
        let item = state.get("item").and_then(input_of);
        let own = state.get("own").and_then(Value::as_str).unwrap_or_default();
        let behavior = state
            .get("behavior")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut editor = std::mem::take(&mut *self.rust().editor.borrow_mut());
        // The row QML selected in the list it holds.
        if let Some(row) = state.get("selected").and_then(Value::as_u64) {
            editor.select(usize::try_from(row).unwrap_or(usize::MAX));
        }
        // The library's pick list over the actions the rules let through.
        let pick = |selector: &dyn Fn(&Act) -> bool| -> Vec<Act> {
            let ids: Vec<Value> = library
                .iter()
                .filter(|act| selector(act))
                .map(|act| json!(act.id))
                .collect();
            let picked = host::call(h, "actions", "ref_pick", vec![Value::Array(ids)]);
            acts_of(Some(&picked))
        };
        let outcome = editor.actions(own, behavior, &library, &pick, item.as_ref(), &inputs);
        *self.rust().editor.borrow_mut() = editor;
        let mut sink = QtSink { address: a };
        let Some(listing) = host::finish(h, "actions", outcome, &mut sink) else {
            return QVariant::default();
        };
        let labels: Vec<Value> = listing.entries.iter().map(|e| json!(e.label)).collect();
        let values: Vec<Value> = listing.entries.iter().map(|e| json!(e.value)).collect();
        let icons: Vec<Value> = listing.entries.iter().map(|e| json!(e.icon)).collect();
        let address = host::call(
            h,
            "actions",
            "ref_listing",
            vec![
                Value::Array(labels),
                Value::Array(values),
                Value::Array(icons),
                json!(listing.reused),
                json!(listing.selected),
            ],
        );
        match address.as_u64().and_then(|n| usize::try_from(n).ok()) {
            Some(address) => qobject::editor_object_variant(address),
            None => QVariant::default(),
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
        host::call(self.rust().handle, slot, "ref_exists", vec![json!(value)])
            .as_bool()
            .unwrap_or(false)
    }

    fn reference_action(self: Pin<&mut Self>, a0: &QString) {
        let h = self.rust().handle;
        let value = a0.to_string();
        let exists = self.exists("referenceAction", &value);
        // The id `library.adopt` answers is only a line's argument: Python keeps the action.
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
            match host::try_call(h, "ref_prepare_duplicate", vec![json!(value)]) {
                Ok(v) => copy = v.as_str().map(str::to_owned),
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
