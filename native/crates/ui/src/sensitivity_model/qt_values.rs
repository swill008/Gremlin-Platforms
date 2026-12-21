// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the slot index and text helpers, and the values handed to Qt.

use super::*;

pub(super) fn index(slot: Slot) -> usize {
    match slot {
        Slot::Normal => 0,
        Slot::Precision => 1,
    }
}

pub(super) fn text(value: &str) -> QString {
    QString::from(value)
}

// ---- Qt values ----------------------------------------------------------------------------

pub(super) fn variant_of(value: &Value) -> QVariant {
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
        Value::String(t) => QVariant::from(&QString::from(t.as_str())),
        Value::Array(items) => QVariant::from(&list_of(items)),
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, item) in map {
                out.insert(QString::from(key.as_str()), variant_of(item));
            }
            QVariant::from(&out)
        }
    }
}

pub(super) fn list_of(items: &[Value]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(variant_of(item));
    }
    list
}

pub(super) fn strings_of(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(&QString::from(item.as_str())));
    }
    list
}

pub(super) fn floats_of(items: &[f64]) -> QVariant {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(item));
    }
    QVariant::from(&list)
}

pub(super) fn log_raise(name: &str, e: PyError) {
    log::error!("{name} raised: {}: {}", e.class(), e.message());
}

/// A value of a property getter that Python raised in: no value.
pub(super) fn no_value(name: &str, e: PyError) -> QVariant {
    log_raise(name, e);
    QVariant::default()
}

pub(super) fn invoke_editor(address: usize, name: &str, args: Vec<QVariant>) {
    let mut list = QList::<QVariant>::default();
    for arg in args {
        list.append(arg);
    }
    editors_rs::invoke(address, name, &list);
}

/// The slot name Python used for a Qt-facing log line.
pub(super) fn is_curve(name: &str) -> bool {
    Slot::parse(name).is_some()
}
