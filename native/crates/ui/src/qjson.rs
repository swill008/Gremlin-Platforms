// SPDX-License-Identifier: GPL-3.0-only

//! JSON values as the `QVariant`s the old program's PySide6 layer made of the same values, and back: what a
//! slot returned to QML (`list`, `dict`, numbers, text) and what QML hands a slot.
//! A big integer held by `gremlin_core::pyjson` becomes a `double`, as the old PySide6 layer sent an
//! int beyond 64 bits.

use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant};
use serde_json::{Map, Value};

/// QML's `QVariantMap`.
pub type VariantMap = QMap<QMapPair_QString_QVariant>;

/// A JSON value as the `QVariant` QML reads.
pub fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                match i32::try_from(i) {
                    Ok(small) => QVariant::from(&small),
                    Err(_) => QVariant::from(&i),
                }
            } else if let Some(u) = n.as_u64() {
                QVariant::from(&u)
            } else {
                QVariant::from(&n.as_f64().unwrap_or(f64::NAN))
            }
        }
        Value::String(s) => match gremlin_core::pyjson::held_literal(s) {
            Some("NaN") => QVariant::from(&f64::NAN),
            Some("Infinity") => QVariant::from(&f64::INFINITY),
            Some("-Infinity") => QVariant::from(&f64::NEG_INFINITY),
            Some(digits) => QVariant::from(&digits.parse::<f64>().unwrap_or(f64::NAN)),
            None => QVariant::from(&QString::from(s.as_str())),
        },
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

/// A JSON list as a `QVariantList`.
pub fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

/// A JSON object as a `QVariantMap`.
pub fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

/// What QML handed a slot, as the value the old PySide6 layer made of it. A JavaScript object or
/// array given to a `QVariant` parameter arrives as a `QJSValue`; it is read as the plain
/// value first, for every slot (one owner, not each slot).
pub fn json_of(variant: &QVariant) -> Value {
    let plain = crate::hardware_profile_model::qobject::plain_variant(variant);
    match plain.type_name() {
        "bool" => plain.value::<bool>().map_or(Value::Null, Value::Bool),
        "int" | "short" | "qlonglong" | "long" | "char" | "signed char" => {
            plain.value::<i64>().map_or(Value::Null, Value::from)
        }
        "uint" | "ushort" | "qulonglong" | "ulong" | "uchar" => {
            plain.value::<u64>().map_or(Value::Null, Value::from)
        }
        "double" | "float" => variant
            .value::<f64>()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::Null, Value::Number),
        "QString" => variant
            .value::<QString>()
            .map_or(Value::Null, |t| Value::String(t.to_string())),
        // A dropped file's address: its text (it becomes a QUrl of the text again).
        "QUrl" => variant
            .value::<cxx_qt_lib::QUrl>()
            .map_or(Value::Null, |u| Value::String(u.to_qstring().to_string())),
        "QStringList" => plain.value::<QStringList>().map_or(Value::Null, |l| {
            Value::Array(l.iter().map(|s| Value::String(s.to_string())).collect())
        }),
        "QVariantList" => plain.value::<QList<QVariant>>().map_or(Value::Null, |l| {
            Value::Array(l.iter().map(json_of).collect())
        }),
        "QVariantMap" => variant
            .value::<VariantMap>()
            .map_or(Value::Null, |m| Value::Object(json_map(&m))),
        _ => Value::Null,
    }
}

/// A `QVariantMap` as a JSON object.
pub fn json_map(map: &VariantMap) -> Map<String, Value> {
    map.iter()
        .map(|(k, v)| (k.to_string(), json_of(v)))
        .collect()
}
