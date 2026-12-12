// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (`include!`), so the bridge sees its private
// methods. The Condition editor on the rules in `action_editors/condition.rs`:
// `ConditionModel` (the list), one editor for each kind of condition, one for each kind
// of comparator and the hat list. Each call reads what it needs from the action's data
// (`cond_list` / `cond_one` / `cond_cmp`: the Python model read them live), runs the rule
// on a one-condition copy (a list call on the whole list), writes what changed back
// before anything is replayed (`cond_apply`: the objects' own fields; the counted edits
// the rule listed are noted once there) and then replays the effects in order. No borrow
// is held across a Python call or a signal. The editors of a handle are kept in `CND`
// (the condition's number in its record, the editor's address); a removed condition's
// editor keeps its condition (the record keeps it) and stops following device names.

use crate::action_editors::condition as cnd;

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

fn kind_index(kind: cnd::Kind) -> i32 {
    match kind {
        cnd::Kind::Joystick => 0,
        cnd::Kind::Keyboard => 1,
        cnd::Kind::CurrentInput => 2,
        cnd::Kind::VJoy => 3,
        cnd::Kind::LogicalDevice => 4,
    }
}

/// The editor of the condition `key` (made on first use, as Python's `_condition_model`).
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
    let address = qobject::new_cond_editor(kind_index(kind), parent, handle, key);
    shared.entries.borrow_mut().push(CondEntry { key, address });
    host::call(
        handle,
        "condition",
        "cond_created",
        vec![
            json!(key),
            json!(address),
            json!(kind == cnd::Kind::Joystick),
        ],
    );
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
    let address = qobject::new_cmp_editor(index, parent, handle, ckey);
    let hat = if index == 2 {
        qobject::new_cond_hat(address, handle, ckey)
    } else {
        0
    };
    shared
        .cmps
        .borrow_mut()
        .insert(ckey, CmpEntry { address, hat });
    address
}

// ---- the data as the rules read and write it ------------------------------------------

fn it_of(v: &Value) -> cnd::It {
    cnd::It::from_name(v.as_str().unwrap_or_default()).unwrap_or(cnd::It::Invalid)
}

fn pair_of(v: &Value) -> Option<(cnd::It, i64)> {
    Some((it_of(v.get(0)?), v.get(1)?.as_i64()?))
}

fn state_of(v: &Value) -> Option<cnd::State> {
    Some(match v.get("k")?.as_str()? {
        "vjoy" => cnd::State::VJoy {
            id: v.get("id")?.as_i64()?,
            it: it_of(v.get("t")?),
            input: v.get("input")?.as_i64()?,
        },
        "key" => cnd::State::Key {
            scan: v.get("scan")?.as_i64()?,
            ext: v.get("ext")?.as_bool()?,
            name: v.get("name")?.as_str()?.to_owned(),
        },
        "joy" => cnd::State::Joy {
            guid: v.get("guid")?.as_str()?.to_owned(),
            it: it_of(v.get("t")?),
            input: v.get("input")?.as_i64()?,
            osc_uid: v.get("osc_uid").and_then(Value::as_str).map(str::to_owned),
            joystick: v.get("joystick")?.as_bool()?,
            lookup: v.get("lookup")?.as_bool()?,
        },
        "logical" => cnd::State::Logical {
            it: it_of(v.get("t")?),
            input: v.get("input")?.as_i64()?,
            uid: v.get("uid").and_then(Value::as_str).map(str::to_owned),
            present: v.get("present")?.as_bool()?,
        },
        _ => cnd::State::Current,
    })
}

fn state_json(s: &cnd::State) -> Value {
    match s {
        cnd::State::VJoy { id, it, input } => {
            json!({"k": "vjoy", "id": id, "t": it.name(), "input": input})
        }
        cnd::State::Key { scan, ext, name } => {
            json!({"k": "key", "scan": scan, "ext": ext, "name": name})
        }
        cnd::State::Joy {
            guid,
            it,
            input,
            osc_uid,
            joystick,
            lookup,
        } => json!({
            "k": "joy", "guid": guid, "t": it.name(), "input": input,
            "osc_uid": osc_uid, "joystick": joystick, "lookup": lookup,
        }),
        cnd::State::Current => json!({"k": "current"}),
        cnd::State::Logical {
            it,
            input,
            uid,
            present,
        } => json!({
            "k": "logical", "t": it.name(), "input": input, "uid": uid, "present": present,
        }),
    }
}

/// A range limit as the backend sends it: a number, or the text `"inf"`, `"-inf"` or
/// `"nan"` for one that is not finite (a JSON value cannot hold it).
fn limit_of(v: &Value) -> Option<f64> {
    match v {
        Value::String(s) => match s.as_str() {
            "inf" => Some(f64::INFINITY),
            "-inf" => Some(f64::NEG_INFINITY),
            "nan" => Some(f64::NAN),
            _ => None,
        },
        other => other.as_f64(),
    }
}

fn limit_json(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else if v.is_nan() {
        json!("nan")
    } else if v > 0.0 {
        json!("inf")
    } else {
        json!("-inf")
    }
}

fn cmp_of(v: &Value) -> Option<cnd::Comparator> {
    Some(match v.get("type")?.as_str()? {
        "range" => cnd::Comparator::Range {
            lower: limit_of(v.get("lower")?)?,
            upper: limit_of(v.get("upper")?)?,
        },
        "pressed" => cnd::Comparator::Pressed {
            is_pressed: v.get("is_pressed")?.as_bool()?,
            test: v.get("test")?.as_str()?.to_owned(),
        },
        _ => cnd::Comparator::Direction(
            v.get("directions")?
                .as_array()?
                .iter()
                .filter_map(|d| d.as_str().map(str::to_owned))
                .collect(),
        ),
    })
}

fn cmp_json(c: &cnd::Comparator) -> Value {
    match c {
        cnd::Comparator::Range { lower, upper } => {
            json!({"type": "range", "lower": limit_json(*lower), "upper": limit_json(*upper)})
        }
        cnd::Comparator::Pressed { is_pressed, test } => {
            json!({"type": "pressed", "is_pressed": is_pressed, "test": test})
        }
        cnd::Comparator::Direction(d) => json!({"type": "direction", "directions": d}),
    }
}

fn cond_of(v: &Value) -> Option<cnd::Cond> {
    Some(cnd::Cond {
        kind: cnd::Kind::from_name(v.get("kind")?.as_str()?)?,
        comparator: v.get("comparator").and_then(cmp_of),
        states: v
            .get("states")?
            .as_array()?
            .iter()
            .filter_map(state_of)
            .collect(),
    })
}

fn cond_json(c: &cnd::Cond) -> Value {
    json!({
        "kind": c.kind.name(),
        "comparator": c.comparator.as_ref().map(cmp_json),
        "states": c.states.iter().map(state_json).collect::<Vec<_>>(),
    })
}

/// What the rules ask of the PC, through the backend's `cond_env`.
struct PyEnv(Handle);

impl PyEnv {
    fn ask(&self, name: &str, args: Vec<Value>) -> Value {
        let mut all = vec![json!(name)];
        all.extend(args);
        host::call(self.0, "condition", "cond_env", all)
    }

    fn resolved(v: &Value) -> (Option<(cnd::It, i64)>, Option<String>) {
        (
            v.get(0).and_then(pair_of),
            v.get(1).and_then(Value::as_str).map(str::to_owned),
        )
    }
}

impl cnd::Env for PyEnv {
    fn logical_controls(&self) -> Vec<(cnd::It, i64)> {
        let v = self.ask("logical_controls", vec![]);
        v.as_array()
            .map(|l| l.iter().filter_map(pair_of).collect())
            .unwrap_or_default()
    }
    fn logical_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        Self::resolved(&self.ask(
            "logical_resolve",
            vec![json!(uid), json!(it.name()), json!(id)],
        ))
    }
    fn logical_label(&self, it: cnd::It, id: i64) -> Option<String> {
        self.ask("logical_label", vec![json!(it.name()), json!(id)])
            .as_str()
            .map(str::to_owned)
    }
    fn logical_guid(&self) -> String {
        self.ask("logical_guid", vec![])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn first_claimed_output(&self) -> Option<(i64, cnd::It, i64)> {
        let v = self.ask("first_claimed_output", vec![]);
        Some((v.get(0)?.as_i64()?, it_of(v.get(1)?), v.get(2)?.as_i64()?))
    }
    fn vjoy_module_name(&self, id: i64) -> Option<String> {
        self.ask("vjoy_module_name", vec![json!(id)])
            .as_str()
            .map(str::to_owned)
    }
    fn key_name(&self, scan: i64, ext: bool) -> String {
        self.ask("key_name", vec![json!(scan), json!(ext)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn joystick_present(&self, guid: &str) -> bool {
        self.ask("joystick_present", vec![json!(guid)])
            .as_bool()
            .unwrap_or(false)
    }
    fn has_mapping(&self, guid: &str) -> bool {
        self.ask("has_mapping", vec![json!(guid)])
            .as_bool()
            .unwrap_or(false)
    }
    fn input_name(&self, guid: &str, it: cnd::It, id: i64) -> String {
        self.ask("input_name", vec![json!(guid), json!(it.name()), json!(id)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn ui_string(&self, it: cnd::It, id: i64) -> String {
        self.ask("ui_string", vec![json!(it.name()), json!(id)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn shown_name(&self, guid: &str) -> String {
        self.ask("shown_name", vec![json!(guid)])
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }
    fn osc_resolve(
        &self,
        uid: Option<&str>,
        it: cnd::It,
        id: i64,
    ) -> (Option<(cnd::It, i64)>, Option<String>) {
        Self::resolved(&self.ask("osc_resolve", vec![json!(uid), json!(it.name()), json!(id)]))
    }
    fn osc_identifier(&self, uid: &str) -> Option<(cnd::It, i64)> {
        pair_of(&self.ask("osc_identifier", vec![json!(uid)]))
    }
    fn osc_label(&self, uid: &str) -> Option<String> {
        self.ask("osc_label", vec![json!(uid)])
            .as_str()
            .map(str::to_owned)
    }
    fn osc_rows(&self) -> Vec<cnd::OscRow> {
        self.ask("osc_rows", vec![])
            .as_array()
            .map(|rows| {
                rows.iter()
                    .filter_map(|r| {
                        Some(cnd::OscRow {
                            uid: r.get(0)?.as_str()?.to_owned(),
                            label: r.get(1)?.as_str()?.to_owned(),
                            it: it_of(r.get(2)?),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The whole list as the rules read it.
fn list_editor(handle: Handle) -> Option<cnd::ConditionEditor> {
    let v = host::call(handle, "conditions", "cond_list", Vec::new());
    let conds: Vec<cnd::Cond> = v
        .get("conds")?
        .as_array()?
        .iter()
        .filter_map(cond_of)
        .collect();
    Some(cnd::ConditionEditor::new(
        v.get("op")?.as_i64()?,
        it_of(v.get("behavior")?),
        conds,
    ))
}

/// One condition as the rules read it (alone in its list, so its index is 0).
fn one_editor(handle: Handle, key: i64) -> Option<cnd::ConditionEditor> {
    let v = host::call(handle, "condition", "cond_one", vec![json!(key)]);
    let cond = cond_of(v.get("cond")?)?;
    Some(cnd::ConditionEditor::new(
        v.get("op")?.as_i64()?,
        it_of(v.get("behavior")?),
        vec![cond],
    ))
}

/// A comparator alone, as a comparator's editor reads it.
fn cmp_editor(handle: Handle, ckey: i64) -> Option<cnd::ConditionEditor> {
    let v = host::call(handle, "comparator", "cond_cmp", vec![json!(ckey)]);
    let comparator = cmp_of(v.get("cmp")?)?;
    Some(cnd::ConditionEditor::new(
        2,
        cnd::It::Button,
        vec![cnd::Cond {
            kind: cnd::Kind::Joystick,
            comparator: Some(comparator),
            states: Vec::new(),
        }],
    ))
}

/// The counted edits (`EditNoted`) an outcome lists.
fn counted<T>(outcome: &Outcome<T>) -> usize {
    outcome
        .effects
        .iter()
        .filter(|e| matches!(e, Effect::EditNoted))
        .count()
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
            if let Ok(names) = ed.states(0, &PyEnv(self.handle)).result {
                return names_list(names);
            }
        }
        QList::<QVariant>::default()
    }
}

impl Sink for CondSink {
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
            qobject::editor_emit_variant(address, &QString::from(name), &QVariant::from(&names));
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
    f: impl FnOnce(&mut cnd::ConditionEditor, &PyEnv) -> Outcome<T>,
) -> Option<T> {
    let mut ed = one_editor(handle, key)?;
    let before = ed.conditions()[0].clone();
    let outcome = f(&mut ed, &PyEnv(handle));
    let edits = counted(&outcome);
    let after = ed.conditions()[0].clone();
    if after != before || edits > 0 {
        host::call(
            handle,
            slot,
            "cond_apply",
            vec![json!(key), cond_json(&after), json!(edits)],
        );
    }
    let mut sink = CondSink {
        handle,
        key,
        ckey: None,
    };
    host::finish(handle, slot, outcome, &mut sink)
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
            host::call(
                handle,
                slot,
                "cond_apply_cmp",
                vec![json!(ckey), cmp_json(after), json!(edits)],
            );
        }
    }
    let mut sink = CondSink {
        handle,
        key: 0,
        ckey: Some(ckey),
    };
    host::finish(handle, slot, outcome, &mut sink)
}

/// A condition's comparator editor (made on first use; null: no comparator).
fn comparator_variant(handle: Handle, key: i64) -> QVariant {
    let v = host::call(handle, "comparator", "cond_one", vec![json!(key)]);
    let Some(cond) = v.get("cond") else {
        return no_object();
    };
    let Some(kind) = cond
        .get("comparator")
        .and_then(|c| c.get("type"))
        .and_then(Value::as_str)
    else {
        return no_object();
    };
    let ckey = cond
        .get("comparator_key")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let Some(shared) = shared_of(handle) else {
        return no_object();
    };
    let Some(parent) = editor_address(&shared, key) else {
        return no_object();
    };
    qobject::editor_object_variant(ensure_cmp(handle, &shared, ckey, kind, parent))
}

/// A property that is `None` in Python: QML reads null.
fn no_object() -> QVariant {
    qobject::editor_object_variant(0)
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
            Some(cnd::Ev {
                it: it_of(v.get("eventType")?),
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

            fn condition_changed(self: Pin<&mut Self>, what: &QString) {
                let (h, k) = self.at();
                let what = what.to_string();
                run_cond(h, k, "conditionChanged", |e, env| e.notify(0, &what, env));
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
        let rows = cnd::ConditionEditor::osc_inputs(&PyEnv(self.rust().handle));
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
        let (_guid, it, id) = match ed.logical_input(0, &PyEnv(h)) {
            Ok(found) => found,
            Err(e) => {
                host::log_raise("logicalInputIdentifier", &e);
                return no_object();
            }
        };
        let Some(address) = shared_of(h).and_then(|s| editor_address(&s, k)) else {
            return no_object();
        };
        let made = host::call(
            h,
            "logicalInputIdentifier",
            "cond_identifier",
            vec![json!(address), json!(it.name()), json!(id)],
        );
        match made.as_u64().and_then(|n| usize::try_from(n).ok()) {
            Some(address) => qobject::editor_object_variant(address),
            None => no_object(),
        }
    }

    fn logical_input_identifier_set(self: Pin<&mut Self>, value: &QVariant) {
        let (h, k) = self.at();
        let address = qobject::editor_variant_object(value);
        if address == 0 {
            log::error!(
                "logicalInputIdentifier raised: AttributeError: 'NoneType' object has no \
                 attribute 'input_type'"
            );
            return;
        }
        let fields = host::call(
            h,
            "logicalInputIdentifier",
            "cond_identifier_read",
            vec![json!(address)],
        );
        let (Some(kind), Some(id)) = (fields.get(0), fields.get(1).and_then(Value::as_i64)) else {
            return;
        };
        let it = it_of(kind);
        run_cond(h, k, "logicalInputIdentifier", |e, env| {
            e.set_logical_input(0, it, id, env)
        });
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
            qobject::editor_object_variant(hat)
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
        let v = host::call(h, "conditions", "cond_list", Vec::new());
        let shared = shared_for(h, address);
        let mut list = QList::<QVariant>::default();
        for cond in v
            .get("conds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let (Some(key), Some(kind)) = (
                cond.get("key").and_then(Value::as_i64),
                cond.get("kind")
                    .and_then(Value::as_str)
                    .and_then(cnd::Kind::from_name),
            ) else {
                continue;
            };
            let editor = ensure_editor(h, &shared, key, kind, address);
            list.append(qobject::editor_object_variant(editor));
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
        let edits = counted(&outcome);
        if edits > 0 {
            let op = ed.logical_operator().parse::<i64>().unwrap_or(0);
            host::call(
                h,
                "logicalOperator",
                "cond_set_operator",
                vec![json!(op), json!(edits)],
            );
        }
        host::finish(h, "logicalOperator", outcome, &mut self.list_sink());
    }

    fn add_condition(self: Pin<&mut Self>, a0: i32) {
        let h = self.rust().handle;
        let Some(mut ed) = list_editor(h) else {
            return;
        };
        let before = ed.conditions().len();
        let outcome = ed.add_condition(i64::from(a0), &PyEnv(h));
        let edits = counted(&outcome);
        if ed.conditions().len() == before + 1 {
            if let Some(made) = ed.conditions().last() {
                host::call(
                    h,
                    "addCondition",
                    "cond_append",
                    vec![json!(made.kind.name()), cond_json(made), json!(edits)],
                );
            }
        } else if edits > 0 {
            // The condition was begun (its edits counted) and the add then raised.
            host::call(h, "addCondition", "cond_note", vec![json!(edits)]);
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
        let edits = counted(&outcome);
        if ed.conditions().len() + 1 == before {
            let len = i64::try_from(before).unwrap_or(0);
            let at = if a0 < 0 {
                i64::from(a0) + len
            } else {
                i64::from(a0)
            };
            let gone = host::call(
                h,
                "removeCondition",
                "cond_remove",
                vec![json!(at), json!(edits)],
            );
            if let Some(key) = gone.as_i64() {
                // Its editor no longer follows device names.
                // (The editor itself lives on, as the Python one did: it still reads its
                // condition and its comparator.)
                host::call(h, "removeCondition", "cond_dispose", vec![json!(key)]);
            }
        }
        host::finish(h, "removeCondition", outcome, &mut self.list_sink());
    }
}

/// `gremlin_ui.new_comparator_editor`: the editor of a comparator that is in no condition.
pub fn new_solo_comparator_editor(handle: u64, key: i64, kind: &str, parent: usize) -> usize {
    let shared = shared_for(handle, 0);
    ensure_cmp(handle, &shared, key, kind, parent)
}

/// `gremlin_ui.new_condition_editor`: the editor of a condition that is in no list.
pub fn new_solo_condition_editor(handle: u64, key: i64, kind: &str, parent: usize) -> usize {
    let Some(kind) = cnd::Kind::from_name(kind) else {
        return 0;
    };
    let shared = shared_for(handle, 0);
    ensure_editor(handle, &shared, key, kind, parent)
}
