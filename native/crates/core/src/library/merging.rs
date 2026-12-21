// SPDX-License-Identifier: GPL-3.0-only

//! History restore of the list (`_merge`): the three-way merge of the list's JSON.

use super::*;

/// The marker for "not there" in a merge (Python `_GONE`).
type Slot = Option<Value>;

fn keyed(v: &Value) -> bool {
    matches!(v, Value::Array(a) if a.iter().all(|i| i.is_object() && truthy(i.get("key"))))
}

fn keyed_slot(v: Option<&Value>) -> bool {
    v.is_some_and(keyed)
}

pub(super) fn key_of(v: &Value) -> String {
    v.get("key")
        .map(|k| k.as_str().map_or_else(|| k.to_string(), str::to_owned))
        .unwrap_or_default()
}

/// `_merge`: `now` with the change `was` to `to` applied; `None` is "not
/// there". A value changed since (neither `was` nor `to`) stays as it is now.
fn merge(now: &Slot, was: &Slot, to: &Slot) -> Slot {
    if was == to {
        return now.clone();
    }
    if now == was {
        return to.clone();
    }
    if now.is_none() {
        if let Some(Value::Object(t)) = to {
            if keyed_slot(t.get("setups")) {
                let old: Slot = match was {
                    Some(Value::Object(w)) if keyed_slot(w.get("setups")) => {
                        w.get("setups").cloned()
                    }
                    _ => Some(json!([])),
                };
                let back = merge(&Some(json!([])), &old, &t.get("setups").cloned());
                return match back {
                    Some(Value::Array(a)) if !a.is_empty() => {
                        let mut out = t.clone();
                        out.insert("setups".into(), Value::Array(a));
                        Some(Value::Object(out))
                    }
                    _ => None,
                };
            }
        }
        return None;
    }
    match (now, was, to) {
        (Some(Value::Object(n)), Some(Value::Object(w)), Some(Value::Object(t))) => {
            let mut out = n.clone();
            let mut names: Vec<&String> = w.keys().collect();
            names.extend(t.keys().filter(|k| !w.contains_key(*k)));
            for key in names {
                let got = merge(
                    &n.get(key).cloned(),
                    &w.get(key).cloned(),
                    &t.get(key).cloned(),
                );
                match got {
                    None => {
                        out.shift_remove(key);
                    }
                    Some(v) => {
                        out.insert(key.clone(), v);
                    }
                }
            }
            return Some(Value::Object(out));
        }
        (Some(n), Some(w), Some(t)) if keyed(n) && keyed(w) && keyed(t) => {
            let (Value::Array(n), Value::Array(w), Value::Array(t)) = (n, w, t) else {
                return now.clone();
            };
            return Some(Value::Array(merge_keyed(n, w, t)));
        }
        (Some(Value::Object(n)), Some(Value::Object(w)), None) => {
            if keyed_slot(n.get("setups")) && keyed_slot(w.get("setups")) {
                let mine: HashSet<String> = setups_of(&Value::Object(w.clone()))
                    .iter()
                    .map(key_of)
                    .collect();
                let left: Vec<Value> = setups_of(&Value::Object(n.clone()))
                    .iter()
                    .filter(|s| !mine.contains(&key_of(s)))
                    .cloned()
                    .collect();
                if left.is_empty() {
                    return None;
                }
                let mut out = n.clone();
                out.insert("setups".into(), Value::Array(left));
                return Some(Value::Object(out));
            }
            return None;
        }
        _ => {}
    }
    now.clone()
}

fn merge_keyed(now: &[Value], was: &[Value], to: &[Value]) -> Vec<Value> {
    let was_by: HashMap<String, &Value> = was.iter().map(|v| (key_of(v), v)).collect();
    let to_by: HashMap<String, &Value> = to.iter().map(|v| (key_of(v), v)).collect();
    let mut out: Vec<Value> = Vec::new();
    for item in now {
        let key = key_of(item);
        if !was_by.contains_key(&key) && !to_by.contains_key(&key) {
            out.push(item.clone());
            continue;
        }
        let got = merge(
            &Some(item.clone()),
            &was_by.get(&key).map(|v| (*v).clone()),
            &to_by.get(&key).map(|v| (*v).clone()),
        );
        if let Some(v) = got {
            out.push(v);
        }
    }
    let mut have: HashSet<String> = now.iter().map(key_of).collect();
    for (index, item) in to.iter().enumerate() {
        let key = key_of(item);
        if have.contains(&key) {
            continue;
        }
        let got = merge(
            &None,
            &was_by.get(&key).map(|v| (*v).clone()),
            &Some(item.clone()),
        );
        let Some(got) = got else { continue };
        let mut at = 0;
        for prev in to[..index].iter().rev() {
            let pk = key_of(prev);
            if let Some(spot) = out.iter().position(|v| key_of(v) == pk) {
                at = spot + 1;
                break;
            }
        }
        out.insert(at, got);
        have.insert(key);
    }
    out
}

/// `_merged_list`: `library.json` as it is now with the change of an entry
/// (the list `was_text` becoming `to_text`; `None` is "no list") applied. The
/// outer `None` means the list is to be removed. `Err` when a side or the
/// list now can't be read.
pub(super) fn merged_list(
    now_text: Option<&str>,
    was_text: Option<&str>,
    to_text: Option<&str>,
) -> Result<Option<String>, String> {
    let doc_of = |t: Option<&str>| -> Option<Map<String, Value>> {
        match t {
            None => Some(empty_doc()),
            Some(text) => match crate::pyjson::parse(text) {
                Ok(Value::Object(o)) => Some(o),
                _ => None,
            },
        }
    };
    let (Some(was), Some(to)) = (doc_of(was_text), doc_of(to_text)) else {
        return Err("that version of the list can't be read".to_owned());
    };
    let now = match now_text {
        None => empty_doc(),
        Some(t) => match crate::pyjson::parse(t) {
            Ok(Value::Object(o)) if o.get("devices").is_none_or(Value::is_array) => {
                let mut base = empty_doc();
                for (k, v) in o {
                    base.insert(k, v);
                }
                base
            }
            _ => return Err(format!("{LIST_NAME} couldn't be read")),
        },
    };
    if to_text.is_none() && (now_text.is_none() || now == was) {
        return Ok(None);
    }
    let merged = merge(
        &Some(Value::Object(now)),
        &Some(Value::Object(was)),
        &Some(Value::Object(to)),
    );
    let Some(Value::Object(doc)) = merged else {
        return Ok(None);
    };
    Ok(Some(LibraryFile { doc }.write()))
}
