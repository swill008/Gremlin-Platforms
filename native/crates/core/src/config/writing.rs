// SPDX-License-Identifier: GPL-3.0-only

//! Writing the settings file: the History step, the safe write and the file text.

use super::*;

/// Python `save_now`: the file written, the activity line, then History.
pub(super) fn save_file(path: &Path, shared: &Mutex<Inner>) -> Result<()> {
    let (text, trace, writer) = {
        let inner = lock(shared);
        (
            to_file_text(&inner.data),
            inner.trace.clone(),
            inner.writer.clone(),
        )
    };
    let tell = |result: &str| {
        if let Some(trace) = &trace {
            trace(
                "SAVE",
                "Program Settings",
                "save",
                &path.display().to_string(),
                result,
            );
        }
    };
    let written = match writer {
        Some(writer) => writer(path, &text),
        None => write_atomic(path, &text),
    };
    match written {
        Ok(()) => {
            lock(shared).dirty = false;
            tell("ok");
            record_history(shared);
            Ok(())
        }
        Err(e) => {
            let reason = e.to_string();
            crate::module_file_io::note_io_failure(path, &e);
            let plain = crate::stores::plain_save_failure_closed(
                &path.to_string_lossy(),
                crate::module_file_io::error_class(&e),
                &reason,
            );
            tell("failed");
            log::error!(target: "system", "Settings could not be saved: {reason}");
            let mut inner = lock(shared);
            let mut deliver = None;
            if !inner.write_failure_told {
                inner.write_failure_told = true;
                let notice = Notice {
                    title: "Settings Not Saved".to_owned(),
                    message: plain,
                };
                match inner.on_notice.clone() {
                    Some(sink) => deliver = Some((sink, notice)),
                    None => inner.notices.push(notice),
                }
            }
            drop(inner);
            if let Some((sink, notice)) = deliver {
                sink(notice);
            }
            Err(GremlinError::Io {
                context: format!("writing {}", path.display()),
                source: e,
            })
        }
    }
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    std::fs::write(&tmp, text.as_bytes())?;
    std::fs::rename(&tmp, path)
}

/// The file text: Python `json.JSONEncoder(sort_keys=True, indent=4).encode`.
fn to_file_text(data: &BTreeMap<Key, Entry>) -> String {
    let mut root = Map::new();
    for ((section, group, name), entry) in data {
        let mut item = Map::new();
        item.insert("value".to_owned(), entry.value.to_json());
        item.insert(
            "data_type".to_owned(),
            Json::String(entry.data_type.name().to_owned()),
        );
        item.insert(
            "properties".to_owned(),
            Json::Object(entry.properties.clone()),
        );
        item.insert("expose".to_owned(), Json::Bool(entry.expose));
        let Json::Object(sec) = root
            .entry(section.clone())
            .or_insert_with(|| Json::Object(Map::new()))
        else {
            continue;
        };
        let Json::Object(grp) = sec
            .entry(group.clone())
            .or_insert_with(|| Json::Object(Map::new()))
        else {
            continue;
        };
        grp.insert(name.clone(), Json::Object(item));
    }
    let mut out = String::new();
    write_json(&Json::Object(root), 0, &mut out);
    out
}

fn write_json(value: &Json, level: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => {
            if n.is_i64() || n.is_u64() {
                out.push_str(&n.to_string());
            } else {
                out.push_str(&float_repr(n.as_f64().unwrap_or(0.0)));
            }
        }
        Json::String(s) => match pyjson::held_literal(s) {
            Some(literal) => out.push_str(literal),
            None => pyjson::write_string(s, out),
        },
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                out.push_str(if i == 0 { "\n" } else { ",\n" });
                out.push_str(&" ".repeat(4 * (level + 1)));
                write_json(item, level + 1, out);
            }
            out.push('\n');
            out.push_str(&" ".repeat(4 * level));
            out.push(']');
        }
        Json::Object(map) if map.is_empty() => out.push_str("{}"),
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                out.push_str(if i == 0 { "\n" } else { ",\n" });
                out.push_str(&" ".repeat(4 * (level + 1)));
                pyjson::write_string(key, out);
                out.push_str(": ");
                if let Some(item) = map.get(key) {
                    write_json(item, level + 1, out);
                }
            }
            out.push('\n');
            out.push_str(&" ".repeat(4 * level));
            out.push('}');
        }
    }
}
