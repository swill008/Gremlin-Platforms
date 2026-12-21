// SPDX-License-Identifier: GPL-3.0-only

//! Which settings History compares, and the lines it records for a change.

use super::*;

// Settings the user chooses go in History; window places, sizes and other things the program
// remembers for itself don't (Python `_HIDHIDE_PLACES`, `_NOT_IN_HISTORY`).
const HIDHIDE_PLACES: [&str; 4] = [
    "window-width",
    "window-height",
    "split-ratio",
    "module-links",
];
const NOT_IN_HISTORY: [(&str, &str, &str); 4] = [
    ("global", "general", "log-level"),
    ("global", "general", "log-when-not-responding"),
    ("display", "hidhide", "managed"),
    ("global", "trace", "keep-on"),
];

/// A setting's value as History compares it, or none for one History leaves out (Python
/// `_view_entry`).
fn view_entry(key: &Key, entry: &Entry) -> Option<Json> {
    let (section, group, name) = (key.0.as_str(), key.1.as_str(), key.2.as_str());
    if group == "internal" {
        return None;
    }
    if NOT_IN_HISTORY.contains(&(section, group, name))
        || (section, group) == ("global", "screen-saver-mode")
    {
        return None;
    }
    let hidhide = (section, group) == ("display", "hidhide");
    if !entry.expose && !hidhide {
        return None;
    }
    if hidhide && HIDHIDE_PLACES.contains(&name) {
        return None;
    }
    Some(entry.value.to_json())
}

pub(super) fn settings_view(data: &BTreeMap<Key, Entry>) -> BTreeMap<String, Json> {
    data.iter()
        .filter_map(|(key, entry)| view_entry(key, entry).map(|v| (key_text(key), v)))
        .collect()
}

/// A setting that appears (registered the first time, or shown in Options from now on) is noted
/// with the value it starts with, so a change before the next save is still a change (Python
/// `_note_first_appearance`).
pub(super) fn note_first_appearance(inner: &mut Inner, key: &Key) {
    let Some(entry) = inner.data.get(key) else {
        return;
    };
    let name = key_text(key);
    let shown = view_entry(key, entry);
    if let (Some(view), Some(shown)) = (inner.view.as_mut(), shown) {
        view.entry(name).or_insert(shown);
    }
}

/// The History baseline takes a setting's current value (a program-filled first-time default).
pub(super) fn note_initial_value(inner: &mut Inner, key: &Key) {
    let Some(shown) = inner.data.get(key).and_then(|e| view_entry(key, e)) else {
        return;
    };
    if let Some(view) = inner.view.as_mut() {
        view.insert(key_text(key), shown);
    }
}

/// Tools > History title of a settings change (Python `settings_history_title`): the names
/// Options shows, a repeated name once.
pub fn settings_history_title(title: Option<&TitleFn>, keys: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for key in keys {
        let last = key.rsplit('/').next().unwrap_or(key);
        let name = title.map_or_else(|| last.to_owned(), |t| t(last, key));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    format!("Changed {}", names.join(", "))
}

/// Tools > History: the settings this save changed (only ones that were there before: a
/// setting appearing for the first time isn't a change) (Python `_record_history`).
pub(super) fn record_history(shared: &Mutex<Inner>) {
    let (before, after, history, title) = {
        let mut inner = lock(shared);
        let after = settings_view(&inner.data);
        let before = inner.view.replace(after.clone());
        (before, after, inner.history.clone(), inner.title.clone())
    };
    let Some(before) = before else {
        return;
    };
    let changed: Vec<String> = after
        .iter()
        .filter(|(key, value)| before.get(*key).is_some_and(|old| old != *value))
        .map(|(key, _)| key.clone())
        .collect();
    if changed.is_empty() {
        return;
    }
    let pick = |view: &BTreeMap<String, Json>| {
        Json::Object(
            changed
                .iter()
                .filter_map(|key| view.get(key).map(|v| (key.clone(), v.clone())))
                .collect(),
        )
    };
    let Some(history) = history else {
        return;
    };
    history.record(
        "settings",
        &settings_history_title(title.as_ref(), &changed),
        serde_json::json!({ "keys": changed }),
        pick(&before),
        pick(&after),
        "save",
    );
}
