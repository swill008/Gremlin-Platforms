// SPDX-License-Identifier: GPL-3.0-only

//! Writing the settings file: the History step, the safe write (the one shared save,
//! [`crate::module_file_io::write_bytes`], 01 S242) and the file text.

use super::*;

/// The file written, the activity line, then History. `clock` is the settings' own: the safe
/// write waits on it between tries of a refused swap. A failure's reason is kept as
/// [`Config::last_save_failure`] until a save works.
pub(super) fn save_file(path: &Path, shared: &Mutex<Inner>, clock: &dyn Clock) -> Result<()> {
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
        None => write_settings(path, &text, clock),
    };
    match written {
        Ok(()) => {
            {
                let mut inner = lock(shared);
                inner.dirty = false;
                inner.last_save_failure = None;
            }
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
            inner.last_save_failure = Some(reason);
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

/// The settings file through the one shared save: a temporary file, then a swap (01 S29,
/// S242), on the settings' own clock. The OS error is kept, so the notice and the log read as
/// before.
fn write_settings(path: &Path, text: &str, clock: &dyn Clock) -> std::io::Result<()> {
    crate::module_file_io::write_bytes(path, text.as_bytes(), clock).map_err(|e| e.error)
}

/// The file text: JSON with sorted keys and an indent of 4.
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

#[cfg(test)]
mod clock_tests {
    /// 01 S242 (FT-FILES): a settings save Windows refuses for a moment (another program holds
    /// the file) waits between tries on the settings' own clock. Fails on the old code: the
    /// write used `SystemClock`, so the test clock never had a sleeper and the first wait
    /// below gives up.
    #[cfg(windows)]
    #[test]
    fn a_refused_settings_swap_waits_on_the_settings_clock() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::Arc;
        use std::time::Duration;

        use crate::clock::{Clock, SystemClock, VirtualClock};
        use crate::config::Config;

        let dir = std::env::temp_dir().join(format!(
            "gremlin-config-clock-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("configuration.json");
        std::fs::write(&file, b"{}").unwrap();
        let clock = Arc::new(VirtualClock::starting_now());
        let config = Arc::new(Config::open(
            file.clone(),
            Arc::clone(&clock) as Arc<dyn Clock>,
        ));
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let saver = Arc::clone(&config);
        let _thread = crate::threads::start(
            "test settings save",
            move || {
                let _ = tx.send(saver.save_now().is_ok());
            },
            None,
        )
        .unwrap();
        let real = SystemClock;
        let began = real.monotonic();
        while clock.sleeping() == 0 {
            assert!(
                real.monotonic() - began < Duration::from_secs(10),
                "the save never waited on the settings' clock"
            );
            real.sleep(Duration::from_millis(5));
        }
        // The other program lets go while the save waits; the next try goes through.
        drop(held);
        let saved = loop {
            if let Ok(saved) = rx.try_recv() {
                break saved;
            }
            assert!(
                real.monotonic() - began < Duration::from_secs(20),
                "the save never ended"
            );
            if clock.sleeping() > 0 {
                let _ = clock.step(Duration::from_secs(1));
            } else {
                real.sleep(Duration::from_millis(5));
            }
        };
        assert!(saved, "the swap went through once the file was free");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
