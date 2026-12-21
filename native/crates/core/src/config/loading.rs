// SPDX-License-Identifier: GPL-3.0-only

//! Opening and reading the settings file, and the notices it raises.

use super::*;

impl Config {
    /// Loads `path` (no file or an empty one: no settings).
    pub fn open(path: impl Into<PathBuf>, clock: Arc<dyn Clock>) -> Self {
        let config = Self {
            path: path.into(),
            clock,
            inner: Arc::new(Mutex::new(Inner::default())),
        };
        config.load();
        config
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file again, unless it was read less than a second ago (Python `load`).
    pub fn load(&self) {
        {
            let inner = lock(&self.inner);
            if let Some(at) = inner.last_reload {
                if self.clock.monotonic().saturating_sub(at) < RELOAD_SKIP {
                    return;
                }
            }
        }
        self.load_now();
    }

    /// Reads the file again whatever the time since the last read (the part of Python `load`
    /// after its skip check).
    pub fn load_now(&self) {
        // A save still waiting goes to disk first, so the file read is current.
        self.flush();
        log::info!(target: "system", "Loading configuration from {}.", self.path.display());
        let (json, result) = self.read_file();
        let trace = lock(&self.inner).trace.clone();
        if let Some(trace) = trace {
            trace(
                "READ",
                "Program Settings",
                "load",
                &self.path.display().to_string(),
                result,
            );
        }
        let mut data = BTreeMap::new();
        let mut skipped: Vec<String> = Vec::new();
        for (section, sec_data) in &json {
            let Some(sec_data) = sec_data.as_object() else {
                skipped.push(section.clone());
                continue;
            };
            for (group, grp_data) in sec_data {
                let Some(grp_data) = grp_data.as_object() else {
                    skipped.push(format!("{section}/{group}"));
                    continue;
                };
                for (name, entry) in grp_data {
                    let key = (section.clone(), group.clone(), name.clone());
                    match parse_entry(entry) {
                        Ok(parsed) => {
                            data.insert(key, parsed);
                        }
                        // A bad setting falls back to its default (register).
                        Err(_) => skipped.push(format!("{section}/{group}/{name}")),
                    }
                }
            }
        }
        if !skipped.is_empty() {
            log::warn!(
                target: "system",
                "Settings with a value that could not be read use their default: {}",
                skipped.join(", ")
            );
        }
        let mut inner = lock(&self.inner);
        // A re-read keeps the defaults the options registered with (11a).
        for (key, entry) in &mut data {
            entry.default = inner.data.get(key).and_then(|e| e.default.clone());
        }
        inner.view = Some(settings_view(&data));
        inner.data = data;
        inner.last_reload = Some(self.clock.monotonic());
    }

    /// The file's top-level object; an unreadable file is kept aside and gives none.
    fn read_file(&self) -> (Map<String, Json>, &'static str) {
        if !self.path.is_file() {
            return (Map::new(), "missing");
        }
        let parsed = std::fs::read(&self.path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| String::from_utf8(bytes).map_err(|e| e.to_string()))
            .and_then(|text| {
                if text.trim().is_empty() {
                    // An empty file holds no settings: the same as no file.
                    return Ok(Map::new());
                }
                match pyjson::parse(&text)? {
                    Json::Object(map) => Ok(map),
                    _ => Err("not a settings file".to_owned()),
                }
            });
        match parsed {
            Ok(map) => (map, "ok"),
            Err(reason) => {
                self.keep_damaged_file(&reason);
                (Map::new(), "damaged")
            }
        }
    }

    /// Moves an unreadable settings file aside so nothing overwrites it.
    fn keep_damaged_file(&self, reason: &str) {
        let utc = OffsetDateTime::from(self.clock.now());
        let local = UtcOffset::local_offset_at(utc).map_or(utc, |o| utc.to_offset(o));
        const STAMP: &[FormatItem<'static>] =
            format_description!("[year][month][day]-[hour][minute][second]");
        let stamp = local.format(STAMP).unwrap_or_default();
        let mut copy_name = self.path.clone().into_os_string();
        copy_name.push(format!(".bad-{stamp}"));
        let copy = PathBuf::from(copy_name);
        let kept = std::fs::rename(&self.path, &copy).is_ok();
        let copy_text = if kept {
            copy.display().to_string()
        } else {
            String::new()
        };
        lock(&self.inner).damaged_copy = if kept {
            copy_text.clone()
        } else {
            self.path.display().to_string()
        };
        let kept_text = if kept {
            format!(" The file was kept as {copy_text}.")
        } else {
            String::new()
        };
        log::error!(
            target: "system",
            "Settings file could not be read ({reason}); defaults are used.{kept_text}"
        );
    }

    /// Notices not yet handed over: a damaged file (once, when the main window is up) and the
    /// first failed write of the session.
    pub fn take_notices(&self) -> Vec<Notice> {
        let mut inner = lock(&self.inner);
        let mut notices = std::mem::take(&mut inner.notices);
        if !inner.damaged_copy.is_empty() {
            let copy = std::mem::take(&mut inner.damaged_copy);
            notices.insert(
                0,
                Notice {
                    title: "Settings Reset".to_owned(),
                    message: format!(
                        "Your settings file couldn't be read, so Gremlin-Platforms started \
                         with default settings. The old file was kept as:\n{copy}"
                    ),
                },
            );
        }
        notices
    }
}
