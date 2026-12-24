// SPDX-License-Identifier: GPL-3.0-only

// The bridge and Rust impl of the Condition editor on the rules in `action_editors/condition.rs`:
// `ConditionModel` (the list), one editor for each kind of condition, one for each kind
// of comparator and the hat list. Each call reads what it needs from the action's data
// (`cond_list` / `cond_one` / `cond_cmp`, read live), runs the rule
// on a one-condition copy (a list call on the whole list), writes what changed back
// before anything is replayed (`ConditionCalls::apply`: the objects' own fields; nothing
// counts as an edit, the dialog's OK is the one step) and then replays the effects in order. The calls are the backend's typed ones (`RustEditorBackend::condition`). No
// borrow is held across a backend call or a signal. The editors of a handle are kept in `CND`
// (the condition's number in its record, the editor's address); a removed condition's
// editor keeps its condition (the record keeps it) and stops following device names.

use super::qobject as shims;
use super::*;

#[path = "../action_editor_condition_model_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

use crate::action_editor_backend::condition::ConditionEnv;
use crate::action_editors::condition as cnd;
use cxx_qt_lib::QStringList;

/// One condition's editor (a child of the list model) and the key of its condition.
struct CondEntry {
    key: i64,
    address: usize,
}

/// One comparator's editor and, for a direction comparator, its hat list.
struct CmpEntry {
    address: usize,
    hat: usize,
}

/// What the editors of one record share (all on the Qt thread).
struct CondShared {
    /// The list model's address (0: a condition with no list).
    model: usize,
    entries: RefCell<Vec<CondEntry>>,
    cmps: RefCell<HashMap<i64, CmpEntry>>,
}

thread_local! {
    static CND: RefCell<HashMap<Handle, Rc<CondShared>>> = RefCell::new(HashMap::new());
}

fn shared_of(handle: Handle) -> Option<Rc<CondShared>> {
    CND.with(|map| map.borrow().get(&handle).cloned())
}

fn shared_for(handle: Handle, model: usize) -> Rc<CondShared> {
    if let Some(found) = shared_of(handle) {
        return found;
    }
    let made = Rc::new(CondShared {
        model,
        entries: RefCell::new(Vec::new()),
        cmps: RefCell::new(HashMap::new()),
    });
    CND.with(|map| map.borrow_mut().insert(handle, Rc::clone(&made)));
    made
}

/// The list's `addCondition` number of a mode test (`Kind::Mode`'s value).
const KIND_MODE: i32 = 6;

fn kind_index(kind: cnd::Kind) -> i32 {
    match kind {
        cnd::Kind::Joystick => 0,
        cnd::Kind::Keyboard => 1,
        cnd::Kind::CurrentInput => 2,
        cnd::Kind::VJoy => 3,
        cnd::Kind::LogicalDevice => 4,
        cnd::Kind::Mode => 5,
    }
}

/// The editor of the condition `key` (made on first use, as `_condition_model` does).
fn ensure_editor(
    handle: Handle,
    shared: &CondShared,
    key: i64,
    kind: cnd::Kind,
    parent: usize,
) -> usize {
    let found = shared
        .entries
        .borrow()
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.address);
    if let Some(address) = found {
        return address;
    }
    let address = shims::new_cond_editor(kind_index(kind), parent, handle, key);
    shared.entries.borrow_mut().push(CondEntry { key, address });
    let at = u64::try_from(address).unwrap_or(0);
    editor_call(handle, "condition", |cx| {
        cx.backend
            .condition()?
            .created(cx, key, at, kind == cnd::Kind::Joystick)
    });
    address
}

fn editor_address(shared: &CondShared, key: i64) -> Option<usize> {
    shared
        .entries
        .borrow()
        .iter()
        .find(|e| e.key == key)
        .map(|e| e.address)
}

/// The editor of the comparator `ckey` (a direction comparator's with its hat list).
fn ensure_cmp(handle: Handle, shared: &CondShared, ckey: i64, kind: &str, parent: usize) -> usize {
    if let Some(found) = shared.cmps.borrow().get(&ckey) {
        return found.address;
    }
    let index = match kind {
        "range" => 0,
        "pressed" => 1,
        _ => 2,
    };
    let address = shims::new_cmp_editor(index, parent, handle, ckey);
    let hat = if index == 2 {
        shims::new_cond_hat(address, handle, ckey)
    } else {
        0
    };
    shared
        .cmps
        .borrow_mut()
        .insert(ckey, CmpEntry { address, hat });
    address
}

/// What the rules ask of the PC: the backend's [`ConditionEnv`] for the editor `handle`.
/// A failed question is logged as `condition raised: <error>` and reads as nothing.
struct CondEnv(Handle);

impl CondEnv {
    fn ask<T: Default>(&self, f: impl FnOnce(&dyn ConditionEnv) -> Result<T, EditorError>) -> T {
        editor_call(self.0, "condition", |cx| f(cx.backend.condition()?.env())).unwrap_or_default()
    }
}

impl cnd::Env for CondEnv {
    fn logical_controls(&self) -> Vec<(cnd::It, i64)> {
        self.ask(|env| env.logical_controls())
    }
    fn logical_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        self.ask(|env| env.logical_resolve(uid, it, id))
    }
    fn logical_label(&self, it: cnd::It, id: i64) -> Option<String> {
        self.ask(|env| env.logical_label(it, id))
    }
    fn logical_guid(&self) -> String {
        self.ask(|env| env.logical_guid())
    }
    fn first_claimed_output(&self) -> Option<(i64, cnd::It, i64)> {
        self.ask(|env| env.first_claimed_output())
    }
    fn vjoy_module_name(&self, id: i64) -> Option<String> {
        self.ask(|env| env.vjoy_module_name(id))
    }
    fn key_name(&self, scan: i64, ext: bool) -> String {
        self.ask(|env| env.key_name(scan, ext))
    }
    fn joystick_present(&self, guid: &str) -> bool {
        self.ask(|env| env.joystick_present(guid))
    }
    fn has_mapping(&self, guid: &str) -> bool {
        self.ask(|env| env.has_mapping(guid))
    }
    fn input_name(&self, guid: &str, it: cnd::It, id: i64) -> String {
        self.ask(|env| env.input_name(guid, it, id))
            .unwrap_or_default()
    }
    fn ui_string(&self, it: cnd::It, id: i64) -> String {
        self.ask(|env| env.ui_string(it, id)).unwrap_or_default()
    }
    fn shown_name(&self, guid: &str) -> String {
        self.ask(|env| env.shown_name(guid))
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        self.ask(|env| env.osc_resolve(uid, it, id))
    }
    fn osc_identifier(&self, uid: &str) -> Option<(cnd::It, i64)> {
        self.ask(|env| env.osc_identifier(uid))
    }
    fn osc_label(&self, uid: &str) -> Option<String> {
        self.ask(|env| env.osc_label(uid))
    }
    fn osc_rows(&self) -> Vec<cnd::OscRow> {
        self.ask(|env| env.osc_rows())
    }
}

/// The whole list as the rules read it.
fn list_editor(handle: Handle) -> Option<cnd::ConditionEditor> {
    let list = editor_call(handle, "conditions", |cx| cx.backend.condition()?.list(cx))?;
    Some(cnd::ConditionEditor::new(
        list.op,
        list.behavior,
        list.conds.into_iter().map(|view| view.cond).collect(),
    ))
}

/// One condition as the rules read it (alone in its list, so its index is 0).
/// The operator is `all` (2), as the one-condition model reads it.
fn one_editor(handle: Handle, key: i64) -> Option<cnd::ConditionEditor> {
    let (behavior, view) = editor_call(handle, "condition", |cx| {
        cx.backend.condition()?.one(cx, key)
    })??;
    Some(cnd::ConditionEditor::new(2, behavior, vec![view.cond]))
}

/// A comparator alone, as a comparator's editor reads it.
fn cmp_editor(handle: Handle, ckey: i64) -> Option<cnd::ConditionEditor> {
    let comparator = editor_call(handle, "comparator", |cx| {
        cx.backend.condition()?.comparator(cx, ckey)
    })??;
    Some(cnd::ConditionEditor::new(
        2,
        cnd::It::Button,
        vec![cnd::Cond {
            kind: cnd::Kind::Joystick,
            comparator: Some(comparator),
            states: Vec::new(),
            modes: Vec::new(),
        }],
    ))
}

/// The counted edits (`EditNoted`) an outcome lists.
fn counted<T>(outcome: &Outcome<T>) -> u64 {
    let count = outcome
        .effects
        .iter()
        .filter(|e| matches!(e, Effect::EditNoted))
        .count();
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// Replays a condition's, comparator's or the list's effects on the editors' objects.
struct CondSink {
    handle: Handle,
    key: i64,
    /// The comparator whose editor ran (`comparator.*` effects).
    ckey: Option<i64>,
}

impl CondSink {
    /// `statesChanged(names)`: the names as they read now (their log lines were the
    /// rule's own; none are made twice).
    fn names(&self) -> QList<QVariant> {
        if let Some(mut ed) = one_editor(self.handle, self.key) {
            if let Ok(names) = ed.states(0, &CondEnv(self.handle)).result {
                return names_list(names);
            }
        }
        QList::<QVariant>::default()
    }
}

impl Sink for CondSink {
    /// The Condition's program lines (a refused add's `showNotification:Condition:<text>`, a
    /// notice by its signal name) are its own (`ConditionCalls::program`).
    fn program(&mut self, handle: Handle, name: &'static str) {
        editor_call(handle, name, |cx| cx.backend.condition()?.program(cx, name));
    }

    fn signal(&mut self, name: &'static str) {
        let model = shared_of(self.handle).map_or(0, |s| s.model);
        if model != 0 {
            emit(model, name);
        }
    }

    fn item_signal(&mut self, name: &'static str, _index: usize) {
        let Some(shared) = shared_of(self.handle) else {
            return;
        };
        if let Some(rest) = name.strip_prefix("comparator.") {
            let target = self
                .ckey
                .and_then(|k| shared.cmps.borrow().get(&k).map(|e| (e.address, e.hat)));
            match (target, rest) {
                (Some((_, hat)), "hat.directionsChanged") => {
                    if hat != 0 {
                        emit(hat, "directionsChanged");
                    }
                }
                (Some((address, _)), other) if !other.starts_with("hat.") => {
                    emit(address, other);
                }
                _ => {}
            }
            return;
        }
        let Some(address) = editor_address(&shared, self.key) else {
            return;
        };
        if name == "statesChanged" {
            let names = self.names();
            shims::editor_emit_variant(address, &QString::from(name), &QVariant::from(&names));
        } else {
            emit(address, name);
        }
    }
}

/// One condition's rule: read, run on the one-item list, write back, replay.
fn run_cond<T>(
    handle: Handle,
    key: i64,
    slot: &str,
    f: impl FnOnce(&mut cnd::ConditionEditor, &CondEnv) -> Outcome<T>,
) -> Option<T> {
    let mut ed = one_editor(handle, key)?;
    let before = ed.conditions()[0].clone();
    let outcome = f(&mut ed, &CondEnv(handle));
    let edits = counted(&outcome);
    let after = ed.conditions()[0].clone();
    if after != before || edits > 0 {
        editor_call(handle, slot, |cx| {
            cx.backend
                .condition()?
                .apply(cx, key, after.comparator.as_ref(), &after.states)
        });
    }
    let mut sink = CondSink {
        handle,
        key,
        ckey: None,
    };
    let changed = after != before || edits > 0;
    host::finish_changed(handle, slot, outcome, &mut sink, changed)
}

/// One comparator's rule.
fn run_cmp<T>(
    handle: Handle,
    ckey: i64,
    slot: &str,
    f: impl FnOnce(&mut cnd::ConditionEditor) -> Outcome<T>,
) -> Option<T> {
    let mut ed = cmp_editor(handle, ckey)?;
    let before = ed.conditions()[0].comparator.clone();
    let outcome = f(&mut ed);
    let edits = counted(&outcome);
    let after = ed.conditions()[0].comparator.clone();
    if let Some(after) = &after {
        if Some(after) != before.as_ref() || edits > 0 {
            editor_call(handle, slot, |cx| {
                cx.backend.condition()?.apply_comparator(cx, ckey, after)
            });
        }
    }
    let mut sink = CondSink {
        handle,
        key: 0,
        ckey: Some(ckey),
    };
    let changed = match (&after, &before) {
        (Some(a), b) => Some(a) != b.as_ref() || edits > 0,
        _ => false,
    };
    host::finish_changed(handle, slot, outcome, &mut sink, changed)
}

/// A condition's comparator editor (made on first use; null: no comparator).
fn comparator_variant(handle: Handle, key: i64) -> QVariant {
    let one = editor_call(handle, "comparator", |cx| {
        cx.backend.condition()?.one(cx, key)
    });
    let Some(Some((_, view))) = one else {
        return no_object();
    };
    let Some(kind) = view
        .cond
        .comparator
        .as_ref()
        .map(cnd::Comparator::type_name)
    else {
        return no_object();
    };
    let ckey = view.comparator_key;
    let Some(shared) = shared_of(handle) else {
        return no_object();
    };
    let Some(parent) = editor_address(&shared, key) else {
        return no_object();
    };
    shims::editor_object_variant(ensure_cmp(handle, &shared, ckey, kind, parent))
}

/// A property that has no object: QML reads null.
pub(super) fn no_object() -> QVariant {
    shims::editor_object_variant(0)
}

fn names_list(names: Vec<String>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for name in names {
        list.append(QVariant::from(&QString::from(name.as_str())));
    }
    list
}

/// The events the picker sent (plain maps: `deviceGuid`, `eventType`, `identifier`).
fn events_of(list: &QList<QVariant>) -> Vec<cnd::Ev> {
    list.iter()
        .filter_map(|v| {
            let v = json_of(v);
            let ident = v.get("identifier")?.as_array()?;
            let first = ident.first().and_then(Value::as_i64).unwrap_or(0);
            let ext = ident.get(1).and_then(Value::as_i64).unwrap_or(0) != 0;
            let it = v.get("eventType")?.as_str().unwrap_or_default();
            Some(cnd::Ev {
                it: cnd::It::from_name(it).unwrap_or(cnd::It::Invalid),
                guid: v.get("deviceGuid")?.as_str()?.to_owned(),
                id: first,
                scan: (first, ext),
            })
        })
        .collect()
}

macro_rules! cond_editor {
    ($ty:ident, $rust:ident) => {
        /// Rust state behind one condition's editor: its record and condition.
        #[derive(Default)]
        pub struct $rust {
            handle: Handle,
            key: i64,
        }

        impl qobject::$ty {
            fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
                self.as_mut().rust_mut().handle = handle;
                self.as_mut().rust_mut().key = key;
            }

            fn at(&self) -> (Handle, i64) {
                (self.rust().handle, self.rust().key)
            }

            fn can_switch_get(&self) -> bool {
                let (h, k) = self.at();
                one_editor(h, k).is_some_and(|e| e.can_switch(0))
            }

            fn is_valid_get(&self) -> bool {
                let (h, k) = self.at();
                one_editor(h, k).is_some_and(|e| e.is_valid(0))
            }

            fn comparator_get(&self) -> QVariant {
                let (h, k) = self.at();
                comparator_variant(h, k)
            }

            fn condition_type_get(&self) -> QString {
                let (h, k) = self.at();
                one_editor(h, k)
                    .map(|e| QString::from(e.condition_type(0)))
                    .unwrap_or_default()
            }

            fn states_get(&self) -> QList<QVariant> {
                let (h, k) = self.at();
                run_cond(h, k, "states", |e, env| e.states(0, env))
                    .map(names_list)
                    .unwrap_or_default()
            }

            fn follow_names(self: Pin<&mut Self>) {
                let (h, k) = self.at();
                run_cond(h, k, "followNames", |e, env| e.follow_names(0, env));
            }
        }
    };
}

cond_editor!(JoystickConditionModel, JoystickConditionModelRust);
cond_editor!(KeyboardConditionModel, KeyboardConditionModelRust);
cond_editor!(CurrentInputConditionModel, CurrentInputConditionModelRust);
cond_editor!(VJoyConditionModel, VJoyConditionModelRust);
cond_editor!(LogicalDeviceConditionModel, LogicalDeviceConditionModelRust);

impl qobject::JoystickConditionModel {
    fn osc_inputs_get(&self) -> QList<QVariant> {
        let rows = cnd::ConditionEditor::osc_inputs(&CondEnv(self.rust().handle));
        let mut list = QList::<QVariant>::default();
        for (uid, text) in rows {
            list.append(variant_of(&json!({"uid": uid, "text": text})));
        }
        list
    }

    fn update_from_user_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let (h, k) = self.at();
        let events = events_of(data);
        run_cond(h, k, "updateFromUserInput", |e, env| {
            e.joystick_update(0, &events, env)
        });
    }

    fn set_osc_input(self: Pin<&mut Self>, uid: &QString) {
        let (h, k) = self.at();
        let uid = uid.to_string();
        run_cond(h, k, "setOscInput", |e, env| e.set_osc_input(0, &uid, env));
    }
}

impl qobject::KeyboardConditionModel {
    fn update_from_user_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let (h, k) = self.at();
        let events = events_of(data);
        run_cond(h, k, "updateFromUserInput", |e, env| {
            e.keyboard_update(0, &events, env)
        });
    }
}

impl qobject::CurrentInputConditionModel {
    fn comparator_kinds_get(&self) -> QStringList {
        let (h, k) = self.at();
        let kinds: Vec<String> = one_editor(h, k)
            .map(|e| {
                e.comparator_kinds(0)
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        strings_of(&kinds)
    }

    fn set_comparator_kind(self: Pin<&mut Self>, name: &QString) {
        let (h, k) = self.at();
        let name = name.to_string();
        run_cond(h, k, "setComparatorKind", |e, env| {
            e.set_comparator_kind(0, &name, env)
        });
    }
}

impl qobject::VJoyConditionModel {
    fn vjoy_device_id_get(&self) -> i32 {
        let (h, k) = self.at();
        one_editor(h, k).map_or(0, |e| i32::try_from(e.vjoy(0).0).unwrap_or(0))
    }
    fn vjoy_device_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, k) = self.at();
        run_cond(h, k, "vjoyDeviceId", |e, env| {
            e.set_vjoy_device_id(0, i64::from(value), env)
        });
    }
    fn vjoy_input_id_get(&self) -> i32 {
        let (h, k) = self.at();
        one_editor(h, k).map_or(0, |e| i32::try_from(e.vjoy(0).1).unwrap_or(0))
    }
    fn vjoy_input_id_set(self: Pin<&mut Self>, value: i32) {
        let (h, k) = self.at();
        run_cond(h, k, "vjoyInputId", |e, env| {
            e.set_vjoy_input_id(0, i64::from(value), env)
        });
    }
    fn vjoy_input_type_get(&self) -> QString {
        let (h, k) = self.at();
        one_editor(h, k)
            .map(|e| QString::from(e.vjoy(0).2))
            .unwrap_or_default()
    }
    fn vjoy_input_type_set(self: Pin<&mut Self>, value: &QString) {
        let (h, k) = self.at();
        let text = value.to_string();
        run_cond(h, k, "vjoyInputType", |e, env| {
            e.set_vjoy_input_type(0, &text, env)
        });
    }
}

impl qobject::LogicalDeviceConditionModel {
    fn logical_input_identifier_get(&self) -> QVariant {
        let (h, k) = self.at();
        let Some(ed) = one_editor(h, k) else {
            return no_object();
        };
        let (_guid, it, id) = match ed.logical_input(0, &CondEnv(h)) {
            Ok(found) => found,
            Err(e) => {
                host::log_raise("logicalInputIdentifier", &e);
                return no_object();
            }
        };
        let Some(address) = shared_of(h).and_then(|s| editor_address(&s, k)) else {
            return no_object();
        };
        let parent = u64::try_from(address).unwrap_or(0);
        let made = editor_call(h, "logicalInputIdentifier", |cx| {
            Ok(cx.backend.condition()?.identifier(parent, it, id))
        });
        match made.and_then(|n| usize::try_from(n).ok()) {
            Some(address) => shims::editor_object_variant(address),
            None => no_object(),
        }
    }

    fn logical_input_identifier_set(self: Pin<&mut Self>, value: &QVariant) {
        let (h, k) = self.at();
        let address = shims::editor_variant_object(value);
        if address == 0 {
            let error = EditorError::BadValue("no input identifier was given".into());
            log::error!("logicalInputIdentifier raised: {error}");
            return;
        }
        let object = u64::try_from(address).unwrap_or(0);
        let Some((it, id)) = editor_call(h, "logicalInputIdentifier", |cx| {
            Ok(cx.backend.condition()?.identifier_read(object))
        }) else {
            return;
        };
        run_cond(h, k, "logicalInputIdentifier", |e, env| {
            e.set_logical_input(0, it, id, env)
        });
    }
}

// ---- the mode test ----------------------------------------------------------------------

/// Rust state behind a mode test's editor: its record and condition.
#[derive(Default)]
pub struct ModeConditionModelRust {
    handle: Handle,
    key: i64,
}

/// A list of names as QML reads it.
fn strings_of(names: &[String]) -> QStringList {
    let mut list = QList::<QString>::default();
    for name in names {
        list.append(QString::from(name.as_str()));
    }
    QStringList::from(&list)
}

/// One mode test's rule: read, run on the one-item list, write the modes back, replay.
fn run_mode<T>(
    handle: Handle,
    key: i64,
    slot: &str,
    f: impl FnOnce(&mut cnd::ConditionEditor) -> Outcome<T>,
) -> Option<T> {
    let mut ed = one_editor(handle, key)?;
    let before = ed.modes(0).to_vec();
    let outcome = f(&mut ed);
    let after = ed.modes(0).to_vec();
    let changed = after != before;
    if changed {
        editor_call(handle, slot, |cx| {
            cx.backend.condition()?.apply_modes(cx, key, &after)
        });
    }
    let mut sink = CondSink {
        handle,
        key,
        ckey: None,
    };
    host::finish_changed(handle, slot, outcome, &mut sink, changed)
}

impl qobject::ModeConditionModel {
    fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().key = key;
    }

    fn condition_type_get(&self) -> QString {
        QString::from(cnd::Kind::Mode.name())
    }

    fn is_valid_get(&self) -> bool {
        one_editor(self.rust().handle, self.rust().key).is_some_and(|e| e.is_valid(0))
    }

    fn modes_get(&self) -> QStringList {
        one_editor(self.rust().handle, self.rust().key)
            .map(|e| strings_of(e.modes(0)))
            .unwrap_or_default()
    }

    fn all_modes_get(&self) -> QStringList {
        let all = editor_call(self.rust().handle, "allModes", |cx| {
            cx.backend.condition()?.all_modes(cx)
        })
        .unwrap_or_default();
        strings_of(&all)
    }

    fn set_mode(self: Pin<&mut Self>, name: &QString, on: bool) {
        let (h, k) = (self.rust().handle, self.rust().key);
        let name = name.to_string();
        run_mode(h, k, "setMode", |e| e.set_mode(0, &name, on));
    }
}

// ---- comparators ------------------------------------------------------------------------

macro_rules! cmp_editor {
    ($ty:ident, $rust:ident) => {
        /// Rust state behind one comparator's editor: its record and comparator.
        #[derive(Default)]
        pub struct $rust {
            handle: Handle,
            key: i64,
        }

        impl qobject::$ty {
            fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
                self.as_mut().rust_mut().handle = handle;
                self.as_mut().rust_mut().key = key;
            }

            fn read(&self) -> Option<cnd::Comparator> {
                cmp_editor(self.rust().handle, self.rust().key)
                    .and_then(|e| e.conditions()[0].comparator.clone())
            }

            fn type_name_get(&self) -> QString {
                self.read()
                    .map(|c| QString::from(c.type_name()))
                    .unwrap_or_default()
            }
        }
    };
}

cmp_editor!(RangeComparatorModel, RangeComparatorModelRust);
cmp_editor!(PressedComparatorModel, PressedComparatorModelRust);
cmp_editor!(DirectionComparatorModel, DirectionComparatorModelRust);

impl qobject::RangeComparatorModel {
    fn limits(&self) -> (f64, f64) {
        match self.read() {
            Some(cnd::Comparator::Range { lower, upper }) => (lower, upper),
            _ => (0.0, 0.0),
        }
    }
    fn lower_limit_get(&self) -> f64 {
        self.limits().0
    }
    fn lower_limit_set(self: Pin<&mut Self>, value: f64) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "lowerLimit", |e| e.set_lower(0, value));
    }
    fn upper_limit_get(&self) -> f64 {
        self.limits().1
    }
    fn upper_limit_set(self: Pin<&mut Self>, value: f64) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "upperLimit", |e| e.set_upper(0, value));
    }
}

impl qobject::PressedComparatorModel {
    fn is_pressed_get(&self) -> bool {
        matches!(
            self.read(),
            Some(cnd::Comparator::Pressed {
                is_pressed: true,
                ..
            })
        )
    }
    fn is_pressed_set(self: Pin<&mut Self>, value: bool) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "isPressed", |e| e.set_is_pressed(0, value));
    }
    fn test_get(&self) -> QString {
        match self.read() {
            Some(cnd::Comparator::Pressed { test, .. }) => QString::from(test.as_str()),
            _ => QString::default(),
        }
    }
    fn test_set(self: Pin<&mut Self>, value: &QString) {
        let (h, k) = (self.rust().handle, self.rust().key);
        let value = value.to_string();
        run_cmp(h, k, "test", |e| e.set_test(0, &value));
    }
}

impl qobject::DirectionComparatorModel {
    fn model_get(&self) -> QVariant {
        let hat = shared_of(self.rust().handle)
            .and_then(|s| s.cmps.borrow().get(&self.rust().key).map(|e| e.hat))
            .unwrap_or(0);
        if hat == 0 {
            no_object()
        } else {
            shims::editor_object_variant(hat)
        }
    }
}

/// Rust state behind a direction comparator's hat list.
#[derive(Default)]
pub struct HatDirectionsRust {
    handle: Handle,
    key: i64,
}

impl qobject::HatDirections {
    fn set_ref(mut self: Pin<&mut Self>, handle: u64, key: i64) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().key = key;
    }

    fn hat(&self, direction: &str) -> bool {
        cmp_editor(self.rust().handle, self.rust().key).is_some_and(|e| e.hat(0, direction))
    }

    fn put_hat(self: Pin<&mut Self>, direction: &str, on: bool) {
        let (h, k) = (self.rust().handle, self.rust().key);
        run_cmp(h, k, "hat", |e| e.set_hat(0, direction, on));
    }

    fn hat_north_get(&self) -> bool {
        self.hat("North")
    }
    fn hat_north_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("North", value);
    }
    fn hat_north_east_get(&self) -> bool {
        self.hat("NorthEast")
    }
    fn hat_north_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("NorthEast", value);
    }
    fn hat_east_get(&self) -> bool {
        self.hat("East")
    }
    fn hat_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("East", value);
    }
    fn hat_south_east_get(&self) -> bool {
        self.hat("SouthEast")
    }
    fn hat_south_east_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("SouthEast", value);
    }
    fn hat_south_get(&self) -> bool {
        self.hat("South")
    }
    fn hat_south_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("South", value);
    }
    fn hat_south_west_get(&self) -> bool {
        self.hat("SouthWest")
    }
    fn hat_south_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("SouthWest", value);
    }
    fn hat_west_get(&self) -> bool {
        self.hat("West")
    }
    fn hat_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("West", value);
    }
    fn hat_north_west_get(&self) -> bool {
        self.hat("NorthWest")
    }
    fn hat_north_west_set(self: Pin<&mut Self>, value: bool) {
        self.put_hat("NorthWest", value);
    }
}

// ---- the list ---------------------------------------------------------------------------

/// Rust state behind `ConditionModel`.
#[derive(Default)]
pub struct ConditionModelRust {
    handle: Handle,
    address: usize,
}

impl Drop for ConditionModelRust {
    fn drop(&mut self) {
        let handle = self.handle;
        // The thread's map may be gone already at exit.
        let _ = CND.try_with(|map| map.borrow_mut().remove(&handle));
    }
}

impl Behavior for ConditionModelRust {}

action_base!(ConditionModel);

impl qobject::ConditionModel {
    fn list_sink(&self) -> CondSink {
        CondSink {
            handle: self.rust().handle,
            key: 0,
            ckey: None,
        }
    }

    fn logical_operators_get(&self) -> QList<QVariant> {
        match cnd::ConditionEditor::logical_operators() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn condition_operators_get(&self) -> QList<QVariant> {
        match cnd::ConditionEditor::condition_operators() {
            Value::Array(items) => list_of(&items),
            _ => QList::default(),
        }
    }

    fn conditions_get(&self) -> QList<QVariant> {
        let (h, address) = (self.rust().handle, self.rust().address);
        let conds = editor_call(h, "conditions", |cx| cx.backend.condition()?.list(cx))
            .map(|list| list.conds)
            .unwrap_or_default();
        let shared = shared_for(h, address);
        let mut list = QList::<QVariant>::default();
        for view in conds {
            let editor = ensure_editor(h, &shared, view.key, view.cond.kind, address);
            list.append(shims::editor_object_variant(editor));
        }
        list
    }

    fn logical_operator_get(&self) -> QString {
        list_editor(self.rust().handle)
            .map(|e| QString::from(e.logical_operator().as_str()))
            .unwrap_or_default()
    }

    fn logical_operator_set(self: Pin<&mut Self>, value: &QString) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let outcome = ed.set_logical_operator(&value.to_string());
        if counted(&outcome) > 0 {
            let op = ed.logical_operator().parse::<i64>().unwrap_or(0);
            editor_call(h, "logicalOperator", |cx| {
                cx.backend.condition()?.set_operator(cx, op)
            });
        }
        host::finish(h, "logicalOperator", outcome, &mut self.list_sink());
    }

    /// `addCondition(kind, mode)`: `mode` is the mode a new mode test starts on (the dialog's
    /// own, USER 14); "" asks the backend for the box's (16 S45; `default_mode`). Other kinds
    /// ignore it.
    fn add_condition(self: Pin<&mut Self>, a0: i32, mode: &QString) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let mut mode = mode.to_string();
        if a0 == KIND_MODE && mode.is_empty() {
            mode = editor_call(h, "addCondition", |cx| {
                cx.backend.condition()?.default_mode(cx)
            })
            .unwrap_or_default();
        }
        let before = ed.conditions().len();
        let outcome = ed.add_condition(i64::from(a0), &mode, &CondEnv(h));
        if ed.conditions().len() == before + 1 {
            if let Some(made) = ed.conditions().last() {
                editor_call(h, "addCondition", |cx| {
                    cx.backend.condition()?.append(cx, made)
                });
            }
        }
        host::finish(h, "addCondition", outcome, &mut self.list_sink());
    }

    fn remove_condition(self: Pin<&mut Self>, a0: i32) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let before = ed.conditions().len();
        let outcome = ed.remove_condition(i64::from(a0));
        if ed.conditions().len() + 1 == before {
            let len = i64::try_from(before).unwrap_or(0);
            let at = if a0 < 0 {
                i64::from(a0) + len
            } else {
                i64::from(a0)
            };
            let gone = editor_call(h, "removeCondition", |cx| {
                cx.backend.condition()?.remove(cx, at)
            });
            if let Some(key) = gone {
                // Its editor no longer follows device names.
                // (The editor itself lives on: it still reads its
                // condition and its comparator.)
                editor_call(h, "removeCondition", |cx| {
                    cx.backend.condition()?.dispose(cx, key);
                    Ok(())
                });
            }
        }
        host::finish(h, "removeCondition", outcome, &mut self.list_sink());
    }
}
