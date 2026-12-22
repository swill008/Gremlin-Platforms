// SPDX-License-Identifier: GPL-3.0-only

//! The facts owner (13 S132): named fact sections read now, a few kept sets and a field by
//! field comparison. Each owner registers its own section with a reader (`memory` is the first,
//! registered by the program's memory wiring); this file knows no section by name. Kept sets
//! live in memory only, at most [`KEEP_MAX`]; a fifth drops the oldest.
//!
//! A reader is called with no lock held (it may take its owner's lock or call the tracer).

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use serde_json::{json, Map, Value};

use crate::sync::lock;

/// Reads one section now: its JSON, or why it could not be read.
pub type FactReader = Arc<dyn Fn() -> Result<Value, String> + Send + Sync>;

/// Kept sets at most ("a few at most", contract question 13).
pub const KEEP_MAX: usize = 4;
/// The name `compare` takes for "read now"; never a kept name.
pub const NOW: &str = "now";
/// A kept name's longest length in characters.
pub const NAME_MAX: usize = 40;

/// Why a facts request could not be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactsError {
    /// No such section or kept set (the text names what there is).
    NotFound(String),
    /// A name `keep` cannot take.
    BadName(String),
}

impl fmt::Display for FactsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(text) | Self::BadName(text) => f.write_str(text),
        }
    }
}

/// What `keep` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub name: String,
    /// The sections kept, in registration order.
    pub sections: Vec<String>,
    /// The oldest set, dropped to make room.
    pub dropped: Option<String>,
}

/// One field that differs: `a` or `b` is null where the field is missing on that side.
#[derive(Clone, Debug, PartialEq)]
pub struct Difference {
    /// `<section>.<field>[.<field or index>...]`, e.g. `memory.private_bytes`.
    pub path: String,
    pub a: Value,
    pub b: Value,
    /// `b - a` when both are numbers.
    pub change: Option<Value>,
}

/// `compare`'s answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub differences: Vec<Difference>,
    /// How many fields are the same on both sides.
    pub same: usize,
}

#[derive(Default)]
struct Inner {
    sections: Vec<(String, FactReader)>,
    /// Oldest first.
    kept: VecDeque<(String, Map<String, Value>)>,
}

/// The facts: one per program ([`global`]); tests make their own.
#[derive(Default)]
pub struct Facts {
    inner: Mutex<Inner>,
}

/// The program's facts.
pub fn global() -> &'static Facts {
    static FACTS: OnceLock<Facts> = OnceLock::new();
    FACTS.get_or_init(Facts::default)
}

/// Whether `keep` takes `name`: 1 to [`NAME_MAX`] characters of letters, digits, space, `_`,
/// `.` and `-`, and not [`NOW`].
pub fn check_name(name: &str) -> Result<(), FactsError> {
    let length = name.chars().count();
    let chars_ok = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '.' | '-'));
    if length == 0 || length > NAME_MAX || !chars_ok {
        return Err(FactsError::BadName(format!(
            "name: 1 to {NAME_MAX} characters of letters, digits, space, _, . and -."
        )));
    }
    if name == NOW {
        return Err(FactsError::BadName(format!(
            "name: '{NOW}' means the facts read now; pick another name."
        )));
    }
    Ok(())
}

impl Facts {
    /// Adds a section; a section registered again replaces its reader (it keeps its place).
    pub fn register(&self, section: &str, reader: FactReader) {
        let mut inner = lock(&self.inner);
        match inner.sections.iter_mut().find(|(name, _)| name == section) {
            Some(slot) => slot.1 = reader,
            None => inner.sections.push((section.to_owned(), reader)),
        }
    }

    /// The section names, in registration order.
    pub fn names(&self) -> Vec<String> {
        lock(&self.inner)
            .sections
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// The kept sets' names, oldest first.
    pub fn kept_names(&self) -> Vec<String> {
        lock(&self.inner)
            .kept
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Every section read now, or only `section`. A section whose reader fails reads
    /// `{"error": why}`.
    pub fn read(&self, section: Option<&str>) -> Result<Map<String, Value>, FactsError> {
        let readers: Vec<(String, FactReader)> = {
            let inner = lock(&self.inner);
            inner
                .sections
                .iter()
                .filter(|(name, _)| section.is_none_or(|wanted| wanted == name))
                .map(|(name, reader)| (name.clone(), Arc::clone(reader)))
                .collect()
        };
        if let Some(wanted) = section.filter(|_| readers.is_empty()) {
            return Err(FactsError::NotFound(format!(
                "No facts section '{wanted}'. Sections: {}.",
                list_text(&self.names())
            )));
        }
        let mut out = Map::new();
        for (name, reader) in readers {
            let value = reader().unwrap_or_else(|why| json!({ "error": why }));
            out.insert(name, value);
        }
        Ok(out)
    }

    /// Keeps every section read now under `name`; a name kept again is replaced and becomes
    /// the newest. With [`KEEP_MAX`] sets kept, the oldest is dropped.
    pub fn keep(&self, name: &str) -> Result<Kept, FactsError> {
        check_name(name)?;
        let sections = self.read(None)?;
        let section_names: Vec<String> = sections.keys().cloned().collect();
        let mut inner = lock(&self.inner);
        inner.kept.retain(|(kept, _)| kept != name);
        let dropped = if inner.kept.len() >= KEEP_MAX {
            inner.kept.pop_front().map(|(old, _)| old)
        } else {
            None
        };
        inner.kept.push_back((name.to_owned(), sections));
        let order: Vec<String> = inner
            .sections
            .iter()
            .map(|(n, _)| n.clone())
            .filter(|n| section_names.contains(n))
            .collect();
        drop(inner);
        Ok(Kept {
            name: name.to_owned(),
            sections: order,
            dropped,
        })
    }

    /// The differences between two kept sets, field by field; [`NOW`] reads the facts now.
    pub fn compare(&self, a: &str, b: &str) -> Result<Comparison, FactsError> {
        let left = self.set_of(a)?;
        let right = self.set_of(b)?;
        Ok(compare_sets(&left, &right))
    }

    fn set_of(&self, name: &str) -> Result<Map<String, Value>, FactsError> {
        if name == NOW {
            return self.read(None);
        }
        let inner = lock(&self.inner);
        let found = inner
            .kept
            .iter()
            .find(|(kept, _)| kept == name)
            .map(|(_, set)| set.clone());
        let kept: Vec<String> = inner.kept.iter().map(|(n, _)| n.clone()).collect();
        drop(inner);
        found.ok_or_else(|| {
            FactsError::NotFound(format!(
                "No kept facts named '{name}'. Kept: {}; '{NOW}' reads them now.",
                list_text(&kept)
            ))
        })
    }
}

/// The compare rule over two sets of sections, field by field (`facts.compare`, and
/// `env.changes` over two kept start environments, 13 S141): each leaf of one side against the
/// same path on the other, a missing field reading null.
pub fn compare_sets(left: &Map<String, Value>, right: &Map<String, Value>) -> Comparison {
    let mut a_leaves = BTreeMap::new();
    let mut b_leaves = BTreeMap::new();
    for (section, value) in left {
        leaves(section, value, &mut a_leaves);
    }
    for (section, value) in right {
        leaves(section, value, &mut b_leaves);
    }
    let mut paths: Vec<&String> = a_leaves.keys().chain(b_leaves.keys()).collect();
    paths.sort();
    paths.dedup();
    let mut differences = Vec::new();
    let mut same = 0;
    for path in paths {
        let x = a_leaves.get(path).cloned().unwrap_or(Value::Null);
        let y = b_leaves.get(path).cloned().unwrap_or(Value::Null);
        if x == y {
            same += 1;
            continue;
        }
        let change = change_of(&x, &y);
        differences.push(Difference {
            path: path.clone(),
            a: x,
            b: y,
            change,
        });
    }
    Comparison { differences, same }
}

fn list_text(names: &[String]) -> String {
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}

/// Every leaf of `value` under `prefix`: objects by field name, lists by index.
fn leaves(prefix: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, inner) in map {
                leaves(&format!("{prefix}.{key}"), inner, out);
            }
        }
        Value::Array(list) if !list.is_empty() => {
            for (i, inner) in list.iter().enumerate() {
                leaves(&format!("{prefix}.{i}"), inner, out);
            }
        }
        _ => {
            out.insert(prefix.to_owned(), value.clone());
        }
    }
}

/// `b - a` when both are numbers: whole numbers stay whole.
fn change_of(a: &Value, b: &Value) -> Option<Value> {
    let whole = |v: &Value| {
        v.as_i64()
            .map(i128::from)
            .or_else(|| v.as_u64().map(i128::from))
    };
    if let (Some(x), Some(y)) = (whole(a), whole(b)) {
        return i64::try_from(y - x).ok().map(Value::from);
    }
    let (x, y) = (a.as_f64()?, b.as_f64()?);
    Some(json!(y - x))
}

#[cfg(test)]
mod tests;
