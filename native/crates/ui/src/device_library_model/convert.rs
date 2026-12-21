// SPDX-License-Identifier: GPL-3.0-only

//! JSON to and from `QVariant`: the values QML hands the model and the ones it reads.

use super::*;

fn text(value: &str) -> QVariant {
    QVariant::from(&QString::from(value))
}

/// A JSON value as Python's value reached QML (an int fits 32 bits where it can).
pub(crate) fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        Value::String(t) => text(t),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => QVariant::from(&map_of(map)),
    }
}

pub(super) fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

fn map_of(map: &Map<String, Value>) -> VariantMap {
    let mut out = VariantMap::default();
    for (key, item) in map {
        out.insert(QString::from(key.as_str()), variant_of(item));
    }
    out
}

pub(crate) fn map_value(value: &Value) -> VariantMap {
    match value {
        Value::Object(map) => map_of(map),
        _ => VariantMap::default(),
    }
}

pub(super) fn list_value(value: &Value) -> QList<QVariant> {
    match value {
        Value::Array(items) => list_of(items),
        _ => QList::default(),
    }
}

/// What QML handed in, as JSON (Python got the same values from PySide6).
pub(crate) fn json_of(variant: &QVariant) -> Value {
    match variant.type_name() {
        "" | "std::nullptr_t" => Value::Null,
        "bool" => json!(variant.value::<bool>().unwrap_or(false)),
        "int" | "short" | "qlonglong" | "uint" | "ushort" | "long" | "char" | "schar" | "uchar" => {
            json!(variant.value::<i64>().unwrap_or(0))
        }
        "qulonglong" | "ulong" => json!(variant.value::<u64>().unwrap_or(0)),
        "double" | "float" => {
            let f = variant.value::<f64>().unwrap_or(0.0);
            serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
        }
        "QVariantList" => json_list(&variant.value::<QList<QVariant>>().unwrap_or_default()),
        "QVariantMap" => json_map(&variant.value::<VariantMap>().unwrap_or_default()),
        "QStringList" => Value::Array(
            variant
                .value::<cxx_qt_lib::QStringList>()
                .map(|l| {
                    QList::<QString>::from(&l)
                        .iter()
                        .map(|s| json!(s.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        "QUrl" => json!(variant
            .value::<cxx_qt_lib::QUrl>()
            .map(|u| u.to_string())
            .unwrap_or_default()),
        _ => variant
            .value::<QString>()
            .map_or(Value::Null, |t| json!(t.to_string())),
    }
}

pub(super) fn json_list(list: &QList<QVariant>) -> Value {
    Value::Array(list.iter().map(json_of).collect())
}

pub(super) fn json_items(list: &QList<QVariant>) -> Vec<Value> {
    list.iter().map(json_of).collect()
}

pub(crate) fn json_map(map: &VariantMap) -> Value {
    Value::Object(
        map.iter()
            .map(|(k, v)| (k.to_string(), json_of(v)))
            .collect(),
    )
}

pub(super) fn strings(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(text(item));
    }
    list
}

/// `_paths(urls)`: the ticked profiles as local paths; "" is the open profile never saved.
pub(super) fn paths(urls: &QList<QVariant>) -> Value {
    Value::Array(
        json_items(urls)
            .iter()
            .map(|u| {
                let s = py_str(u);
                json!(if s.is_empty() {
                    String::new()
                } else {
                    win::to_local_path(&s).0
                })
            })
            .collect(),
    )
}
