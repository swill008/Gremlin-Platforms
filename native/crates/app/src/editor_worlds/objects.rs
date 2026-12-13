// SPDX-License-Identifier: GPL-3.0-only

//! The Qt objects the action editors' worlds create, read and call, as one port
//! ([`EditorObjects`]): the `InputIdentifier` objects, the selection lists (Python
//! `LabelValueSelectionModel`), the main thread's queue (`QTimer.singleShot(0)`) and the
//! Macro model's recorder slots. [`QtEditorObjects`] (feature `qt`) is the program's, over
//! `gremlin_ui`; [`FakeObjects`] (tests) records every call and holds no Qt object.

use serde_json::Value;

use gremlin_ui::action_editor_backend::rest_world::IdFields;
use gremlin_ui::action_editor_host::Handle;

/// What the worlds do to Qt objects. Addresses are `QObject*` values (0: none).
pub(crate) trait EditorObjects: Send + Sync {
    /// The editor's object (`rec.qobject`), while there is one.
    fn editor(&self, handle: Handle) -> Option<u64>;
    /// A new `InputIdentifier` owned by the QObject at `parent` (0: none).
    fn identifier_new(&self, parent: u64) -> u64;
    /// `input_identifier.fields` of the object at `address` (None: no such object or not
    /// understood).
    fn identifier_get(&self, address: u64) -> Option<IdFields>;
    /// `input_identifier.set_fields`.
    fn identifier_set(&self, address: u64, fields: &IdFields);
    /// A new selection list owned by the QObject at `parent`, `selected` the selected row.
    fn list_new(
        &self,
        parent: u64,
        labels: &[String],
        values: &[String],
        bootstrap: &[String],
        selected: Option<usize>,
    ) -> u64;
    /// The list's selected row as QML last set it (None: no such object).
    fn list_index(&self, address: u64) -> Option<i64>;
    /// Map to Logical Device's control picker of the editor `handle`, a child of the QObject
    /// at `parent` (the editor's); the editor's one when it has it already (0: no parent).
    fn control_picker_new(&self, parent: u64, handle: Handle) -> u64;
    /// `signal.logicalDeviceModified` / `signal.cantSendChanged`: every control picker reads
    /// its list again (`ControlPicker.refresh`).
    fn pickers_changed(&self);
    /// `deleteLater` of the object.
    fn delete_later(&self, address: u64);
    /// Runs `job` on the Qt main thread once the current slot has returned.
    fn post(&self, job: Box<dyn FnOnce() + Send>);
    /// Calls the slot `name` of the object at `address` with `args`; false when there is no
    /// such method.
    fn invoke(&self, address: u64, name: &str, args: Vec<Value>) -> bool;
    /// Emits the signal `name` of the object at `address` (`invoke` skips signals); false
    /// when there is no such object.
    fn emit(&self, address: u64, name: &str) -> bool;
    /// The Macro model's recorder for an editor deleted while recording
    /// (`macro_orphan_record`).
    fn orphan_record(&self, handle: Handle, kind: &str, args: &Value);
    /// The live dot of a Response Curve editor (`rc_live_event`).
    fn live_value(&self, handle: Handle, value: f64);
}

#[cfg(feature = "qt")]
pub(crate) use qt::QtEditorObjects;

#[cfg(feature = "qt")]
mod qt {
    use std::sync::Arc;

    use gremlin_core::references::IdKey;
    use gremlin_ui::action_editor_models as models;
    use gremlin_ui::input_identifier_model as identifier;
    use gremlin_ui::main_window::device::InputIdentifier as Rules;
    use gremlin_ui::profile_qml::selection::Selection;

    use crate::runtime::main_jobs::MainJobs;

    use super::*;

    /// The program's objects: gremlin_ui's, called on the main thread (`post` hands a job to
    /// the main thread's jobs).
    pub(crate) struct QtEditorObjects {
        main: Arc<MainJobs>,
    }

    impl QtEditorObjects {
        pub(crate) fn new(main: Arc<MainJobs>) -> Self {
            Self { main }
        }
    }

    fn rules_of(fields: &IdFields) -> Rules {
        let id = match &fields.id {
            Value::Null => None,
            Value::Number(n) => n.as_i64().map(IdKey::Num),
            Value::Array(parts) => match (parts.first().and_then(Value::as_i64), parts.get(1)) {
                (Some(scan), Some(ext)) => Some(IdKey::Key(scan, ext.as_bool().unwrap_or(false))),
                _ => None,
            },
            Value::String(text) => Some(IdKey::Text(text.clone())),
            _ => None,
        };
        Rules::new(fields.guid.as_deref(), fields.kind, id)
    }

    fn fields_of(rules: &Rules) -> IdFields {
        let id = match rules.input_id() {
            None => Value::Null,
            Some(IdKey::Num(n)) => Value::from(*n),
            Some(IdKey::Key(scan, ext)) => serde_json::json!([scan, ext]),
            Some(other) => Value::String(other.to_string()),
        };
        IdFields {
            guid: rules.device_guid().map(str::to_owned),
            kind: rules.input_type(),
            id,
        }
    }

    impl EditorObjects for QtEditorObjects {
        fn editor(&self, handle: Handle) -> Option<u64> {
            models::editor_model_address(handle).and_then(|a| u64::try_from(a).ok())
        }

        fn identifier_new(&self, parent: u64) -> u64 {
            identifier::new_address(usize::try_from(parent).unwrap_or(0)) as u64
        }

        fn identifier_get(&self, address: u64) -> Option<IdFields> {
            identifier::rules_at(usize::try_from(address).ok()?).map(|r| fields_of(&r))
        }

        fn identifier_set(&self, address: u64, fields: &IdFields) {
            if let Ok(address) = usize::try_from(address) {
                identifier::set_rules_at(address, &rules_of(fields));
            }
        }

        fn list_new(
            &self,
            parent: u64,
            labels: &[String],
            values: &[String],
            bootstrap: &[String],
            selected: Option<usize>,
        ) -> u64 {
            let mut list = Selection::new(
                labels.to_vec(),
                values.to_vec(),
                bootstrap.to_vec(),
                Vec::new(),
            );
            if let Some(value) = selected.and_then(|i| values.get(i)) {
                let _ = list.set_current_value(value);
            }
            gremlin_ui::profile_qml_model::new_selection(usize::try_from(parent).unwrap_or(0), list)
                as u64
        }

        fn list_index(&self, address: u64) -> Option<i64> {
            models::int_property(usize::try_from(address).ok()?, "currentSelectionIndex")
                .map(i64::from)
        }

        fn control_picker_new(&self, parent: u64, handle: Handle) -> u64 {
            let parent = usize::try_from(parent).unwrap_or(0);
            gremlin_ui::control_picker_model::picker_address(parent, handle) as u64
        }

        fn pickers_changed(&self) {
            gremlin_ui::control_picker_model::changed_all();
        }

        fn delete_later(&self, address: u64) {
            if let Ok(address) = usize::try_from(address) {
                models::delete_later(address);
            }
        }

        fn post(&self, job: Box<dyn FnOnce() + Send>) {
            self.main.post(job);
        }

        fn invoke(&self, address: u64, name: &str, args: Vec<Value>) -> bool {
            usize::try_from(address).is_ok_and(|a| models::invoke_json(a, name, &args))
        }

        fn emit(&self, address: u64, name: &str) -> bool {
            let Ok(address) = usize::try_from(address) else {
                return false;
            };
            models::emit_signal(address, name);
            true
        }

        fn orphan_record(&self, handle: Handle, kind: &str, args: &Value) {
            if let Some(text) = models::macro_orphan_record(handle, kind, args) {
                ::log::error!(target: "system", "{text}");
            }
        }

        fn live_value(&self, handle: Handle, value: f64) {
            models::rc_live_event(handle, value);
        }
    }
}

#[cfg(test)]
pub(crate) use fake::FakeObjects;

#[cfg(test)]
mod fake {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct State {
        next: u64,
        identifiers: HashMap<u64, IdFields>,
        lists: HashMap<u64, (Vec<String>, Vec<String>, i64)>,
        deleted: Vec<u64>,
        posted: Vec<Box<dyn FnOnce() + Send>>,
        invoked: Vec<(u64, String, Vec<Value>)>,
        emitted: Vec<(u64, String)>,
        editors: HashMap<Handle, u64>,
        gone: Vec<Handle>,
        orphans: Vec<(Handle, String, Value)>,
        live: Vec<(Handle, f64)>,
        parents: HashMap<u64, u64>,
        pickers: HashMap<u64, u64>,
        picker_refreshes: usize,
    }

    /// Qt objects as numbers: nothing is made, everything is written down.
    #[derive(Default)]
    pub(crate) struct FakeObjects(Mutex<State>);

    impl FakeObjects {
        fn st(&self) -> std::sync::MutexGuard<'_, State> {
            self.0.lock().unwrap_or_else(|e| e.into_inner())
        }

        /// An editor object for `handle` (as `new_editor` made it).
        pub(crate) fn add_editor(&self, handle: Handle, address: u64) {
            self.st().editors.insert(handle, address);
        }

        pub(crate) fn drop_editor(&self, handle: Handle) {
            let mut st = self.st();
            st.editors.remove(&handle);
            st.gone.push(handle);
        }

        /// Runs what was posted, in order.
        pub(crate) fn run_posted(&self) {
            loop {
                let jobs: Vec<_> = std::mem::take(&mut self.st().posted);
                if jobs.is_empty() {
                    break;
                }
                for job in jobs {
                    job();
                }
            }
        }

        pub(crate) fn identifier(&self, address: u64) -> Option<IdFields> {
            self.st().identifiers.get(&address).cloned()
        }

        /// How many jobs wait to run on the main thread; the count starts again after
        /// [`run_posted`](Self::run_posted).
        pub(crate) fn posted_count(&self) -> usize {
            self.st().posted.len()
        }

        pub(crate) fn invoked(&self) -> Vec<(u64, String, Vec<Value>)> {
            self.st().invoked.clone()
        }

        /// The signals emitted on editor objects: (address, name).
        pub(crate) fn emitted(&self) -> Vec<(u64, String)> {
            self.st().emitted.clone()
        }

        pub(crate) fn deleted(&self) -> Vec<u64> {
            self.st().deleted.clone()
        }

        pub(crate) fn orphans(&self) -> Vec<(Handle, String, Value)> {
            self.st().orphans.clone()
        }

        pub(crate) fn live(&self) -> Vec<(Handle, f64)> {
            self.st().live.clone()
        }

        /// How many times every control picker was asked to read its list again.
        pub(crate) fn picker_refreshes(&self) -> usize {
            self.st().picker_refreshes
        }

        pub(crate) fn parent_of(&self, address: u64) -> Option<u64> {
            self.st().parents.get(&address).copied()
        }

        pub(crate) fn list(&self, address: u64) -> Option<(Vec<String>, Vec<String>)> {
            self.st()
                .lists
                .get(&address)
                .map(|(l, v, _)| (l.clone(), v.clone()))
        }

        /// QML chose a row of the list.
        pub(crate) fn pick(&self, address: u64, row: i64) {
            if let Some(list) = self.st().lists.get_mut(&address) {
                list.2 = row;
            }
        }
    }

    impl EditorObjects for FakeObjects {
        fn editor(&self, handle: Handle) -> Option<u64> {
            self.st().editors.get(&handle).copied()
        }

        fn identifier_new(&self, parent: u64) -> u64 {
            let mut st = self.st();
            st.next += 1;
            let address = 1000 + st.next;
            st.identifiers.insert(
                address,
                IdFields {
                    guid: None,
                    kind: None,
                    id: Value::Null,
                },
            );
            st.parents.insert(address, parent);
            address
        }

        fn identifier_get(&self, address: u64) -> Option<IdFields> {
            self.st().identifiers.get(&address).cloned()
        }

        fn identifier_set(&self, address: u64, fields: &IdFields) {
            self.st().identifiers.insert(address, fields.clone());
        }

        fn list_new(
            &self,
            parent: u64,
            labels: &[String],
            values: &[String],
            _bootstrap: &[String],
            selected: Option<usize>,
        ) -> u64 {
            let mut st = self.st();
            st.next += 1;
            let address = 5000 + st.next;
            let row = selected.and_then(|r| i64::try_from(r).ok()).unwrap_or(0);
            st.lists
                .insert(address, (labels.to_vec(), values.to_vec(), row));
            st.parents.insert(address, parent);
            address
        }

        fn list_index(&self, address: u64) -> Option<i64> {
            self.st().lists.get(&address).map(|l| l.2)
        }

        fn control_picker_new(&self, parent: u64, _handle: Handle) -> u64 {
            let mut st = self.st();
            if parent == 0 {
                return 0;
            }
            if let Some(found) = st.pickers.get(&parent) {
                return *found;
            }
            st.next += 1;
            let address = 7000 + st.next;
            st.pickers.insert(parent, address);
            st.parents.insert(address, parent);
            address
        }

        fn pickers_changed(&self) {
            self.st().picker_refreshes += 1;
        }

        fn delete_later(&self, address: u64) {
            self.st().deleted.push(address);
        }

        fn post(&self, job: Box<dyn FnOnce() + Send>) {
            self.st().posted.push(job);
        }

        fn invoke(&self, address: u64, name: &str, args: Vec<Value>) -> bool {
            let mut st = self.st();
            let known = st.editors.values().any(|a| *a == address);
            st.invoked.push((address, name.to_owned(), args));
            known
        }

        fn emit(&self, address: u64, name: &str) -> bool {
            let mut st = self.st();
            let known = st.editors.values().any(|a| *a == address);
            st.emitted.push((address, name.to_owned()));
            known
        }

        fn orphan_record(&self, handle: Handle, kind: &str, args: &Value) {
            self.st()
                .orphans
                .push((handle, kind.to_owned(), args.clone()));
        }

        fn live_value(&self, handle: Handle, value: f64) {
            self.st().live.push((handle, value));
        }
    }
}
