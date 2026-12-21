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
use super::*;
use super::qobject as shims;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        // BEGIN EDITOR ReferenceModel
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QVariant, actions, cxx_name = "actions", READ = actions_get, NOTIFY = model_changed)]
        // BEGIN BASE ReferenceModel
        #[qproperty(i32, input_type, cxx_name = "inputType", READ = input_type_get, NOTIFY = action_changed)]
        #[qproperty(QString, name, READ = name_get, NOTIFY = action_changed)]
        #[qproperty(QString, qml_path, cxx_name = "qmlPath", READ = qml_path_get, NOTIFY = action_changed)]
        #[qproperty(QString, icon, READ = icon_get, CONSTANT)]
        #[qproperty(QList_QVariant, user_feedback, cxx_name = "userFeedback", READ = user_feedback_get, NOTIFY = action_changed)]
        #[qproperty(QString, shared_with, cxx_name = "sharedWith", READ = shared_with_get, NOTIFY = action_changed)]
        #[qproperty(bool, is_valid, cxx_name = "isValid", READ = is_valid_get, NOTIFY = action_changed)]
        #[qproperty(QString, id, READ = id_get, NOTIFY = action_changed)]
        #[qproperty(i32, sequence_index, cxx_name = "sequenceIndex", READ = sequence_index_get, NOTIFY = action_changed)]
        #[qproperty(QString, root_action_id, cxx_name = "rootActionId", READ = root_action_id_get, NOTIFY = action_changed)]
        #[qproperty(bool, last_in_container, cxx_name = "lastInContainer", READ = last_in_container_get, NOTIFY = action_changed)]
        #[qproperty(bool, can_change_activation, cxx_name = "canChangeActivation", READ = can_change_activation_get, CONSTANT)]
        #[qproperty(QString, action_behavior, cxx_name = "actionBehavior", READ = action_behavior_get, NOTIFY = action_changed)]
        #[qproperty(QStringList, compatible_actions, cxx_name = "compatibleActions", READ = compatible_actions_get, NOTIFY = action_changed)]
        #[qproperty(QString, action_label, cxx_name = "actionLabel", READ = action_label_get, WRITE = action_label_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_press, cxx_name = "activateOnPress", READ = activate_on_press_get, WRITE = activate_on_press_set, NOTIFY = action_changed)]
        #[qproperty(bool, activate_on_release, cxx_name = "activateOnRelease", READ = activate_on_release_get, WRITE = activate_on_release_set, NOTIFY = action_changed)]
        type ReferenceModel = super::ReferenceModelRust;

        #[qsignal]
        fn action_changed(self: Pin<&mut ReferenceModel>);

        fn input_type_get(self: &ReferenceModel) -> i32;

        fn name_get(self: &ReferenceModel) -> QString;

        fn qml_path_get(self: &ReferenceModel) -> QString;

        fn icon_get(self: &ReferenceModel) -> QString;

        fn user_feedback_get(self: &ReferenceModel) -> QList_QVariant;

        fn shared_with_get(self: &ReferenceModel) -> QString;

        fn is_valid_get(self: &ReferenceModel) -> bool;

        fn id_get(self: &ReferenceModel) -> QString;

        fn sequence_index_get(self: &ReferenceModel) -> i32;

        fn root_action_id_get(self: &ReferenceModel) -> QString;

        fn last_in_container_get(self: &ReferenceModel) -> bool;

        fn can_change_activation_get(self: &ReferenceModel) -> bool;

        fn action_behavior_get(self: &ReferenceModel) -> QString;

        fn compatible_actions_get(self: &ReferenceModel) -> QStringList;

        fn action_label_get(self: &ReferenceModel) -> QString;
        fn action_label_set(self: Pin<&mut ReferenceModel>, value: &QString);

        fn activate_on_press_get(self: &ReferenceModel) -> bool;
        fn activate_on_press_set(self: Pin<&mut ReferenceModel>, value: bool);

        fn activate_on_release_get(self: &ReferenceModel) -> bool;
        fn activate_on_release_set(self: Pin<&mut ReferenceModel>, value: bool);

        /// The child editors in the container `selector`.
        #[qinvokable]
        fn get_actions(self: &ReferenceModel, selector: &QString) -> QList_QVariant;

        /// Adds a new action to the end of the container.
        #[qinvokable]
        fn append_action(self: Pin<&mut ReferenceModel>, action_name: &QString, selector: &QString);

        /// Handles dropping an action on another.
        #[qinvokable]
        fn drop_action(self: Pin<&mut ReferenceModel>, source: i32, target: i32, method: &QString);

        /// Removes the action with that sequence index.
        #[qinvokable]
        fn remove_action(self: Pin<&mut ReferenceModel>, index: i32);

        /// The binding's `behaviorChanged` (Python connects it).
        #[qinvokable]
        fn behavior_changed(self: Pin<&mut ReferenceModel>);

        /// The editor's backend record and its own address; set once by the factory.
        fn set_handle(self: Pin<&mut ReferenceModel>, handle: u64, address: usize);
        // END BASE ReferenceModel

        #[qsignal]
        #[cxx_name = "modelChanged"]
        fn model_changed(self: Pin<&mut ReferenceModel>);

        fn actions_get(self: &ReferenceModel) -> QVariant;

        #[qinvokable]
        #[cxx_name = "referenceAction"]
        fn reference_action(self: Pin<&mut ReferenceModel>, a0: &QString);

        #[qinvokable]
        #[cxx_name = "duplicateAction"]
        fn duplicate_action(self: Pin<&mut ReferenceModel>, a0: &QString);
        // END EDITOR ReferenceModel
    }

}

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
