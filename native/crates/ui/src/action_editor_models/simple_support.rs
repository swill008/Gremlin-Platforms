// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (`include!`), so the bridge sees its private
// items: the table-driven (simple.rs) editors' value reading and writing, and the Python call helpers.

// ---- table-driven editors (simple.rs) -----------------------------------------------------

/// A field's value from `simple_state`: int and float kept apart (`1` and `1.0`), an enum by
/// its name, a list of texts, a list of lists of action ids.
fn val_of(v: &Value) -> Option<Val> {
    Some(match v {
        Value::Bool(b) => Val::B(*b),
        Value::Number(n) if !n.is_f64() => Val::I(n.as_i64()?),
        Value::Number(n) => Val::F(n.as_f64()?),
        Value::String(t) => Val::S(t.clone()),
        Value::Array(items) if items.iter().all(Value::is_array) && !items.is_empty() => Val::LL(
            items
                .iter()
                .map(|l| {
                    l.as_array()
                        .map(|ids| {
                            ids.iter()
                                .map(|id| id.as_str().unwrap_or_default().to_owned())
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect(),
        ),
        Value::Array(items) => Val::L(
            items
                .iter()
                .map(|t| t.as_str().unwrap_or_default().to_owned())
                .collect(),
        ),
        // `float("nan")` has no JSON form: the backend sends it as null.
        Value::Null => Val::F(f64::NAN),
        Value::Object(_) => return None,
    })
}

fn val_json(v: &Val) -> Value {
    match v {
        Val::F(x) => serde_json::Number::from_f64(*x).map_or(Value::Null, Value::Number),
        Val::I(x) => json!(x),
        Val::S(x) => json!(x),
        Val::B(x) => json!(x),
        Val::L(x) => json!(x),
        Val::LL(x) => json!(x),
    }
}

/// Runs one rule of the table-driven editor `name` on the data as it is now: the fields are
/// read from Python first (no copy is kept, so every read is live as Python's was), the rule
/// runs, and the fields it changed are written back before anything is replayed (a value
/// by assignment, which counts the edit as Python's did; a list Python changed in place
/// back into the same list).
fn simple_run<T>(
    handle: Handle,
    name: &str,
    slot: &str,
    f: impl FnOnce(&mut SimpleEditor) -> Outcome<T>,
) -> Option<Outcome<T>> {
    let Some(spec) = simple::spec_of(name) else {
        log::error!("{slot}: no editor table for {name}");
        return None;
    };
    let mut fields: Vec<&str> = Vec::new();
    for prop in spec.props {
        if !fields.contains(&prop.field) {
            fields.push(prop.field);
        }
    }
    for field in simple::rule_fields(name) {
        if !fields.contains(field) {
            fields.push(field);
        }
    }
    let state = host::try_call(handle, "simple_state", vec![json!(fields)]);
    let state = match state {
        Ok(state) => state,
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return None;
        }
    };
    let mut data = std::collections::BTreeMap::new();
    if let Some(found) = state.get("fields").and_then(Value::as_object) {
        for (field, value) in found {
            if let Some(v) = val_of(value) {
                data.insert(field.clone(), v);
            }
        }
    }
    let mut editor = SimpleEditor::new(spec, data);
    editor.first_mode = state
        .get("first_mode")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    editor.enumeration_index = state
        .get("enumeration_index")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let before = editor.data().clone();
    let outcome = f(&mut editor);
    let mut changed = Map::new();
    for (field, value) in editor.data() {
        // Compared as Python's repr: NaN over NaN is no change.
        if before.get(field).map(Val::text) != Some(value.text()) {
            changed.insert(field.clone(), val_json(value));
        }
    }
    if !changed.is_empty() {
        let in_place: Vec<&str> = editor
            .in_place_fields()
            .iter()
            .map(String::as_str)
            .collect();
        // Python set a list it changed in place back on the data (Change Mode's modes):
        // an EditNoted the changed values alone don't account for. The write-back sets
        // the same list again, which counts it the same way.
        let noted = outcome
            .effects
            .iter()
            .filter(|e| **e == Effect::EditNoted)
            .count();
        let assigned = changed
            .keys()
            .filter(|f| !in_place.contains(&f.as_str()))
            .count();
        let set_again = noted > assigned;
        host::call(
            handle,
            slot,
            "simple_write",
            vec![Value::Object(changed), json!(in_place), json!(set_again)],
        );
    }
    Some(outcome)
}

/// A table-driven editor's property as QML reads it.
fn simple_get(handle: Handle, name: &str, qml: &str) -> Option<Val> {
    simple_run(handle, name, qml, |e| Outcome {
        effects: Vec::new(),
        result: Ok(e.get(qml)),
    })
    .and_then(|o| o.result.ok().flatten())
}

/// `model.<qml> = value`.
fn simple_set(handle: Handle, address: usize, name: &str, qml: &str, value: Val) {
    if let Some(outcome) = simple_run(handle, name, qml, |e| e.set(qml, value)) {
        host::finish(handle, qml, outcome, &mut QtSink { address });
    }
}

/// A slot beyond the properties; its return value.
// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn simple_call(
    handle: Handle,
    address: usize,
    name: &str,
    slot: &str,
    args: &[Val],
) -> Option<Val> {
    let outcome = simple_run(handle, name, slot, |e| e.call(slot, args))?;
    host::finish(handle, slot, outcome, &mut QtSink { address }).flatten()
}

fn val_f64(v: Option<Val>) -> f64 {
    match v {
        Some(Val::F(x)) => x,
        Some(Val::I(x)) => x as f64,
        _ => 0.0,
    }
}

// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn val_i32(v: Option<Val>) -> i32 {
    match v {
        Some(Val::I(x)) => i32::try_from(x).unwrap_or(0),
        // PySide turned a float into an int property by truncation.
        Some(Val::F(x)) if x.is_finite() => x as i32,
        _ => 0,
    }
}

// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn val_bool(v: Option<Val>) -> bool {
    matches!(v, Some(Val::B(true)))
}

// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn val_qstring(v: Option<Val>) -> QString {
    match v {
        Some(Val::S(x)) => QString::from(x.as_str()),
        Some(other) => QString::from(other.text().as_str()),
        None => QString::default(),
    }
}

// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn val_list(v: Option<Val>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    match v {
        Some(Val::L(items)) => {
            for item in items {
                list.append(QVariant::from(&QString::from(item.as_str())));
            }
        }
        Some(Val::LL(items)) => {
            for item in items {
                list.append(variant_of(&json!(item)));
            }
        }
        _ => {}
    }
    list
}

/// Axis Sensitivity's `graphValues`: the output at x = -1..1 (simple.rs `graph_values`).
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn simple_graph(handle: Handle, name: &str) -> QList<QVariant> {
    let values = simple_run(handle, name, "graphValues", |e| Outcome {
        effects: Vec::new(),
        result: Ok(e.graph_values()),
    })
    .and_then(|o| o.result.ok())
    .unwrap_or_default();
    let mut list = QList::<QVariant>::default();
    for v in values {
        list.append(QVariant::from(&v));
    }
    list
}

/// A value the editor's Python data side gives (`register_tag` function `name`), as the
/// table's rules hold values.
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn py_val(handle: Handle, name: &str, args: Vec<Value>) -> Option<Val> {
    val_of(&host::call(handle, name, name, args))
}

/// A typed call of the editor `handle` on the installed backend
/// ([`on_editor`](crate::action_editor_backend::RustEditorBackend::on_editor)): None when the
/// editor's binding is gone.
fn editor_try<T>(
    handle: Handle,
    f: impl FnOnce(&CallCx<'_>) -> Result<T, PyError>,
) -> Result<Option<T>, PyError> {
    match crate::action_editor_backend::installed() {
        Some(backend) => backend.on_editor(handle, f),
        None => Err(PyError {
            class: "RuntimeError".to_owned(),
            text: "no action editor backend".to_owned(),
        }),
    }
}

/// [`editor_try`] with a failure logged as `<what> raised: <error>`; None after it.
fn editor_call<T>(
    handle: Handle,
    what: &str,
    f: impl FnOnce(&CallCx<'_>) -> Result<T, PyError>,
) -> Option<T> {
    match editor_try(handle, f) {
        Ok(answer) => answer,
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

/// A setter changed the data: the program's notice, then the property's notify signal, as
/// Python's setter emitted them.
fn setter_changed(handle: Handle, address: usize, what: &str, signal: &'static str) {
    let outcome: Outcome = Outcome {
        effects: vec![Effect::ActionsChanged, Effect::Signal(signal)],
        result: Ok(()),
    };
    host::finish(handle, what, outcome, &mut QtSink { address });
}

/// A value the editor's Python data side gives (`register_tag` function `name`) as QML
/// reads it (lists and maps included).
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn py_variant(handle: Handle, name: &str) -> QVariant {
    variant_of(&host::call(handle, name, name, Vec::new()))
}

/// A setter the editor's Python data side runs (`register_tag` function `name`, given the
/// value) that answers None for no change, else `{"item": row or None}`: then each of
/// `signals` with the program's notice before it, as Python's setter emitted them, then
/// `inputItemChanged(row)` when there is a row.
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn py_setter_then(
    handle: Handle,
    address: usize,
    name: &str,
    value: Value,
    signals: &[&'static str],
) {
    let answer = host::call(handle, name, name, vec![value]);
    if answer.is_null() {
        return;
    }
    let mut effects = Vec::new();
    for signal in signals {
        effects.push(Effect::ActionsChanged);
        effects.push(Effect::Signal(signal));
    }
    if let Some(row) = answer.get("item").and_then(Value::as_i64) {
        effects.push(Effect::ItemChanged(row));
    }
    let outcome: Outcome = Outcome {
        effects,
        result: Ok(()),
    };
    host::finish(handle, name, outcome, &mut QtSink { address });
}

/// A QObject the editor's Python data side made (`register_tag` function `name`, which gives
/// its address), as a `QVariant` holding its `QObject*`.
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn py_object(handle: Handle, name: &str, args: Vec<Value>) -> QVariant {
    let address = host::call(handle, name, name, args)
        .as_u64()
        .and_then(|a| usize::try_from(a).ok())
        .unwrap_or(0);
    qobject::editor_object_variant(address)
}

/// Map to Logical Device's `logicalInputIdentifier = identifier`: an identifier on the
/// Logical Device goes through the table's rule; any other (another device, no type) is
/// the Python data side's `setIdentifier`, which compares and assigns as the old model did.
/// Either way the program's notice, the picker, then the property's signal.
// Used by the table-driven editors (kept by hand).
#[allow(dead_code)]
fn set_logical_identifier(handle: Handle, address: usize, value: &QVariant) {
    let object = qobject::editor_variant_object(value);
    let fields = host::call(
        handle,
        "identifierFields",
        "identifierFields",
        vec![json!(object)],
    );
    let Some([whole, kind, id]) = fields.as_array().map(Vec::as_slice) else {
        // The read raised (logged by the call): the setter stops, as Python's did.
        return;
    };
    if let (Value::Bool(true), Value::String(kind), Some(id)) = (whole, kind, id.as_i64()) {
        simple_call(
            handle,
            address,
            "map_to_logical_device",
            "setLogicalInputIdentifier",
            &[Val::S(kind.clone()), Val::I(id)],
        );
    } else if host::call(
        handle,
        "setIdentifier",
        "setIdentifier",
        vec![json!(object)],
    )
    .as_bool()
        == Some(true)
    {
        let outcome: Outcome = Outcome {
            effects: vec![
                Effect::ActionsChanged,
                Effect::Signal("picker.changed"),
                Effect::Signal("logicalInputIdentifierChanged"),
            ],
            result: Ok(()),
        };
        host::finish(
            handle,
            "logicalInputIdentifier",
            outcome,
            &mut QtSink { address },
        );
    }
}

/// The control picker's `pick`: Map to Logical Device's editor `handle` drives control `id` of
/// the type `kind` (`set_target`: the identifier setter's own rule, so the same signals).
pub fn set_logical_target(handle: Handle, kind: &str, id: i64) {
    if let Some(address) = editor_model_address(handle) {
        simple_call(
            handle,
            address,
            "map_to_logical_device",
            "setLogicalInputIdentifier",
            &[Val::S(kind.to_owned()), Val::I(id)],
        );
    }
}

/// QML's value for a slot argument or a setter, as the table's rules take it.
// Used by the table-driven editors per property and slot type (kept by hand).
#[allow(dead_code)]
fn val_from_variant(v: &QVariant) -> Val {
    val_of(&json_of(v)).unwrap_or(Val::S(String::new()))
}
