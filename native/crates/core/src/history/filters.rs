// SPDX-License-Identifier: GPL-3.0-only

//! The History window's filters (`_matches`, `_thing`).

use super::*;

// ---- filters (`_matches`, `_thing`) ----------------------------------------------------

pub(super) fn subjects_of(entry: &Entry) -> Vec<Entry> {
    let mut found = vec![obj(entry.get("subject")).cloned().unwrap_or_default()];
    if str_of(entry, "kind") == "group" {
        for side in ["after", "before"] {
            for part in entry
                .get(side)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(s) = obj(part.as_object().and_then(|p| p.get("subject"))) {
                    found.push(s.clone());
                }
            }
        }
    }
    found
}

/// 08 S43: a module-file entry (it has a fileName) of the device with this id.
pub(super) fn of_device_id(subject: &Entry, device_id: &str, name: &str) -> bool {
    if !subject.get("fileName").is_some_and(truthy) {
        return false;
    }
    let theirs = id_of(subject.get("deviceId"));
    if !theirs.is_empty() {
        return !device_id.is_empty() && theirs == id_of(Some(&Value::String(device_id.into())));
    }
    !name.is_empty() && norm(subject.get("device")) == norm(Some(&Value::String(name.into())))
}

/// 10 S56: a change to the device's module file, or a Device Library change
/// that lists it.
pub(super) fn about_device(subject: &Entry, want: &Entry) -> bool {
    let file_name = norm(want.get("fileName"));
    if !file_name.is_empty() && norm(subject.get("fileName")) == file_name {
        return true;
    }
    let device_id = {
        let a = py_or_empty(want.get("deviceId"));
        if a.is_empty() {
            py_or_empty(want.get("guid"))
        } else {
            a
        }
    };
    let want_name = py_or_empty(want.get("name"));
    if (!device_id.is_empty() || !want_name.is_empty())
        && of_device_id(subject, &device_id, &want_name)
    {
        return true;
    }
    let (guid, name) = (norm(want.get("guid")), norm(want.get("name")));
    for dev in subject
        .get("devices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(dev) = dev.as_object() else { continue };
        let theirs = norm(dev.get("guid"));
        if !guid.is_empty() && !theirs.is_empty() {
            if theirs == guid {
                return true;
            }
        } else if !name.is_empty() && norm(dev.get("name")) == name {
            return true;
        }
    }
    false
}

/// `_matches`: does the entry fit the window's filter?
pub fn matches(host: &dyn HistoryHost, entry: &Entry, wanted: &Entry) -> bool {
    let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
    for (key, value) in wanted {
        match key.as_str() {
            "area" => {
                if truthy(value) && entry.get("area") != Some(value) {
                    return false;
                }
            }
            "profile" => {
                let theirs = py_or_empty(subject.get("profile"));
                if !host.same_path(&theirs, &py_or_empty(Some(value))) {
                    return false;
                }
            }
            "ofDevice" => {
                let empty = Entry::new();
                let want = value.as_object().unwrap_or(&empty);
                if !subjects_of(entry).iter().any(|s| about_device(s, want)) {
                    return false;
                }
            }
            "deviceName" => {}
            "deviceId" => {
                if subject.get("deviceId").is_some_and(truthy) {
                    if id_of(subject.get("deviceId")) != id_of(Some(value)) {
                        return false;
                    }
                } else if !of_device_id(&subject, "", &py_or_empty(wanted.get("deviceName"))) {
                    return false;
                }
            }
            other => {
                if norm(subject.get(other)) != norm(Some(value)) {
                    return false;
                }
            }
        }
    }
    true
}

/// The files of a plugin file entry's side, one per line: the file's name, then its folder;
/// "Not there." for a file that did not exist on that side.
pub(super) fn plugin_files_text(side: Option<&Value>) -> String {
    let files = side_of(side)
        .and_then(|s| s.get("files"))
        .and_then(Value::as_array);
    let Some(files) = files.filter(|f| !f.is_empty()) else {
        return "No files.".into();
    };
    files
        .iter()
        .map(|f| {
            let path = Path::new(f.get("path").and_then(Value::as_str).unwrap_or(""));
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let folder = path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let exists = f.get("exists").and_then(Value::as_bool).unwrap_or(false);
            if exists {
                format!("{name}\n{folder}")
            } else {
                format!("{name}\n{folder}\nNot there.")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Every file of the side can be put back: it was not there (removed again) or a copy of
/// it is kept.
pub(super) fn plugin_files_restorable(side: Option<&Value>) -> bool {
    let files = side_of(side)
        .and_then(|s| s.get("files"))
        .and_then(Value::as_array);
    files.is_some_and(|files| {
        !files.is_empty()
            && files.iter().all(|f| {
                !f.get("exists").and_then(Value::as_bool).unwrap_or(false)
                    || f.get("keptFile")
                        .and_then(Value::as_str)
                        .is_some_and(|k| !k.is_empty())
            })
    })
}

/// `_thing`: what an entry changed, for folding repeated changes into one
/// row; "" never folds.
pub fn thing(entry: &Entry) -> String {
    let kind = str_of(entry, "kind");
    let area = py_or_empty(entry.get("area"));
    let subject = obj(entry.get("subject")).cloned().unwrap_or_default();
    if matches!(
        kind,
        GROUP_KIND | CLEARED_KIND | RESTORE_KIND | PLUGIN_FILE_KIND
    ) {
        return String::new();
    }
    if area == "profile" && kind == "input" {
        let parts = ["profile", "deviceId", "inputType", "inputId", "mode"];
        return format!(
            "input|{}",
            parts
                .iter()
                .map(|k| norm(subject.get(*k)))
                .collect::<Vec<_>>()
                .join("|")
        );
    }
    if area == "profile" {
        // `f"profile|{kind}|..."`: a missing kind reads "None".
        let kind = entry.get("kind").map_or_else(|| "None".to_string(), py_str);
        return format!("profile|{kind}|{}", norm(subject.get("profile")));
    }
    if area == "settings" {
        let mut keys: Vec<String> = match subject.get("keys") {
            Some(Value::Array(a)) => a.iter().map(py_str).collect(),
            _ => Vec::new(),
        };
        keys.sort();
        return if keys.is_empty() {
            String::new()
        } else {
            format!("settings|{}", keys.join(","))
        };
    }
    if kind == "library" {
        return format!("library|{}", norm(entry.get("title")));
    }
    let device = {
        let id = id_of(subject.get("deviceId"));
        if id.is_empty() {
            norm(subject.get("fileName"))
        } else {
            id
        }
    };
    if device.is_empty() {
        String::new()
    } else {
        format!("module|{device}")
    }
}
