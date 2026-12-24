// SPDX-License-Identifier: GPL-3.0-only

//! The numbers Options › Logs sets (01 S248, S249): their keys, ranges and defaults, and how a
//! writer reads them at each line. The program reads them from its settings
//! ([`Limits::from_config`]); the Device Helper and the Input Tester, which don't hold the
//! settings, read the settings file and read it again whenever it changes
//! ([`from_settings_file`]).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use serde_json::Value as Json;

use crate::config::{Config, Value};
use crate::sync::lock;

/// The settings' section and group of the log settings (`global/logs/<name>`).
pub const SECTION: &str = "global";
pub const GROUP: &str = "logs";

/// The settings file's name in the Gremlin folder (`%USERPROFILE%\Gremlin Platforms`).
pub const SETTINGS_FILE: &str = "configuration.json";

/// A megabyte as the log sizes count it.
pub const MB: u64 = 1024 * 1024;

/// One whole-number setting on Options › Logs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: &'static str,
    pub low: i64,
    pub high: i64,
    pub default: i64,
}

/// **Each log is up to (MB)**.
pub const MAX_MB: Setting = Setting {
    name: "max-mb",
    low: 1,
    high: 1000,
    default: 1,
};
/// **Older copies to keep of each log**.
pub const COPIES: Setting = Setting {
    name: "copies",
    low: 1,
    high: 10,
    default: 1,
};
/// **Trace file (trace.log) up to (MB)** (the trace reads it; 01 S149).
pub const TRACE_MAX_MB: Setting = Setting {
    name: "trace-max-mb",
    low: 1,
    high: 1000,
    default: 5,
};
/// **Crash dumps to keep**.
pub const CRASH_DUMPS: Setting = Setting {
    name: "crash-dumps",
    low: 1,
    high: 100,
    default: 5,
};

/// Every log setting, in the Logs page's order.
pub const SETTINGS: [Setting; 4] = [MAX_MB, COPIES, TRACE_MAX_MB, CRASH_DUMPS];

impl Setting {
    /// `value` when it is in range, else the default (a hand-edited 0 can't stop rotation).
    pub fn pick(&self, value: Option<i64>) -> i64 {
        value
            .filter(|v| (self.low..=self.high).contains(v))
            .unwrap_or(self.default)
    }

    /// The saved value, in one lock and with no error made when the key is missing: this is
    /// read inside a log write, where a logged error would write a line from a line.
    pub fn read(&self, config: &Config) -> i64 {
        let saved = config.value_if_exists(SECTION, GROUP, self.name);
        self.pick(match saved {
            Some(Value::Int(v)) => Some(v),
            _ => None,
        })
    }

    /// The value in a settings file's JSON (`global/logs/<name>/value`, saved as text).
    fn in_json(&self, file: &Json) -> i64 {
        let raw = &file[SECTION][GROUP][self.name]["value"];
        let value = match raw {
            Json::String(text) => text.trim().parse::<i64>().ok(),
            Json::Number(n) => n.as_i64(),
            _ => None,
        };
        self.pick(value)
    }
}

/// The size a log rotates at and the number of older copies it keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_bytes: u64,
    pub copies: u32,
}

/// What a writer asks at each line.
pub type LimitsFn = Arc<dyn Fn() -> Limits + Send + Sync>;

impl Limits {
    /// The first values (1 MB, one older copy): before the settings are read, or when they
    /// can't be.
    pub const DEFAULT: Limits = Limits {
        max_bytes: MB,
        copies: 1,
    };

    /// From the two settings' values (each checked against its range).
    pub fn of(max_mb: Option<i64>, copies: Option<i64>) -> Limits {
        Limits {
            max_bytes: u64::try_from(MAX_MB.pick(max_mb)).unwrap_or(1) * MB,
            copies: u32::try_from(COPIES.pick(copies)).unwrap_or(1),
        }
    }

    /// From the program's settings.
    pub fn from_config(config: &Config) -> Limits {
        Limits::of(Some(MAX_MB.read(config)), Some(COPIES.read(config)))
    }

    /// From a settings file's JSON.
    fn from_json(file: &Json) -> Limits {
        Limits::of(Some(MAX_MB.in_json(file)), Some(COPIES.in_json(file)))
    }
}

/// The same limits at every line.
pub fn fixed(limits: Limits) -> LimitsFn {
    Arc::new(move || limits)
}

/// A settings file's size and time, which tell a changed file from the one already read.
type Stamp = (u64, Option<SystemTime>);

/// The limits in the settings file at `path`, for a program that doesn't hold the settings
/// (the Device Helper, the Input Tester). The file is read again when its size or time
/// changes, so an Options change reaches a running helper or tester at its next line; a file
/// that isn't JSON gives the defaults. A file that can't be found or read for a moment (the
/// program is saving it, a scanner holds it) keeps the values read last, and is tried again at
/// the next line; before any good read that is the defaults.
pub fn from_settings_file(path: PathBuf) -> LimitsFn {
    let seen: Mutex<Option<(Stamp, Limits)>> = Mutex::new(None);
    Arc::new(move || {
        let last = |seen: &Option<(Stamp, Limits)>| seen.map_or(Limits::DEFAULT, |(_, l)| l);
        let Ok(meta) = std::fs::metadata(&path) else {
            return last(&lock(&seen));
        };
        let stamp = (meta.len(), meta.modified().ok());
        let mut seen = lock(&seen);
        if let Some((was, limits)) = *seen {
            if was == stamp {
                return limits;
            }
        }
        let Ok(bytes) = std::fs::read(&path) else {
            return last(&seen);
        };
        let limits = serde_json::from_slice::<Json>(&bytes)
            .ok()
            .map_or(Limits::DEFAULT, |file| Limits::from_json(&file));
        *seen = Some((stamp, limits));
        limits
    })
}

/// The number of crash dumps to keep, from the program's settings.
pub fn crash_dumps_kept(config: &Config) -> usize {
    usize::try_from(CRASH_DUMPS.read(config)).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("log_limits_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        dir
    }

    fn settings(max_mb: &str, copies: &str) -> String {
        serde_json::json!({"global": {"logs": {
            "max-mb": {"data_type": "int", "expose": true, "properties": {}, "value": max_mb},
            "copies": {"data_type": "int", "expose": true, "properties": {}, "value": copies},
        }}})
        .to_string()
    }

    // Fails on the old code: there were no log settings (a fixed 1 MB and one copy).
    #[test]
    fn out_of_range_values_give_the_default_and_the_ranges_are_the_logs_pages() {
        assert_eq!(Limits::of(None, None), Limits::DEFAULT);
        assert_eq!(
            Limits::of(Some(5), Some(3)),
            Limits {
                max_bytes: 5 * MB,
                copies: 3
            }
        );
        // A hand-edited 0 or 99999 can't stop rotation.
        assert_eq!(Limits::of(Some(0), Some(0)), Limits::DEFAULT);
        assert_eq!(Limits::of(Some(1001), Some(11)), Limits::DEFAULT);
        let ranges: Vec<(&str, i64, i64, i64)> = SETTINGS
            .iter()
            .map(|s| (s.name, s.low, s.high, s.default))
            .collect();
        assert_eq!(
            ranges,
            [
                ("max-mb", 1, 1000, 1),
                ("copies", 1, 10, 1),
                ("trace-max-mb", 1, 1000, 5),
                ("crash-dumps", 1, 100, 5)
            ]
        );
    }

    // Fails on the old code: the Device Helper and the Input Tester read no settings.
    #[test]
    fn a_settings_file_is_read_again_when_it_changes() {
        let dir = temp("file");
        let path = dir.join(SETTINGS_FILE);
        let limits = from_settings_file(path.clone());
        assert_eq!(limits(), Limits::DEFAULT, "no file yet");
        std::fs::write(&path, settings("2", "3")).unwrap_or_default();
        assert_eq!(
            limits(),
            Limits {
                max_bytes: 2 * MB,
                copies: 3
            }
        );
        // A change of size is seen at the next call.
        std::fs::write(&path, settings("10", "1")).unwrap_or_default();
        assert_eq!(
            limits(),
            Limits {
                max_bytes: 10 * MB,
                copies: 1
            }
        );
        std::fs::write(&path, b"not json").unwrap_or_default();
        assert_eq!(limits(), Limits::DEFAULT);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails if the stamp used the length only (the other test changes the length each time).
    #[test]
    fn a_same_length_change_is_seen_when_the_time_changes() {
        let dir = temp("same_length");
        let path = dir.join(SETTINGS_FILE);
        let limits = from_settings_file(path.clone());
        std::fs::write(&path, settings("3", "3")).unwrap_or_default();
        let first = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap();
        assert_eq!(
            limits(),
            Limits {
                max_bytes: 3 * MB,
                copies: 3
            }
        );
        // The same length ("4" for "3"), with its time moved forward on purpose: a quick
        // rewrite can land on the same clock tick.
        std::fs::write(&path, settings("4", "3")).unwrap_or_default();
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(first + std::time::Duration::from_secs(5))
            .unwrap();
        drop(file);
        assert_eq!(
            limits(),
            Limits {
                max_bytes: 4 * MB,
                copies: 3
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails to compile on the old code (no `value_if_exists`); the old two-step read could also
    // make and log an error inside a log write when the setting went between the two locks.
    #[test]
    fn reading_a_missing_log_setting_gives_the_default_and_logs_nothing() {
        use crate::error::LOGGED;
        let dir = temp("missing_setting");
        let config = Config::open(
            dir.join(SETTINGS_FILE),
            Arc::new(crate::clock::SystemClock),
        );
        crate::log::tests::test_log();
        let _ = LOGGED.with(|l| std::mem::take(&mut *l.borrow_mut()));
        assert_eq!(MAX_MB.read(&config), MAX_MB.default);
        assert_eq!(COPIES.read(&config), COPIES.default);
        assert_eq!(Limits::from_config(&config), Limits::DEFAULT);
        assert_eq!(LOGGED.with(|l| l.borrow().clone()), Vec::<String>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The saved value is read through the one-lock path.
    #[test]
    fn a_saved_log_setting_is_read() {
        let dir = temp("saved_setting");
        let config = Config::open(
            dir.join(SETTINGS_FILE),
            Arc::new(crate::clock::SystemClock),
        );
        let range = serde_json::json!({"min": COPIES.low, "max": COPIES.high});
        config
            .register(
                SECTION,
                GROUP,
                COPIES.name,
                crate::config::PropertyType::Int,
                Value::Int(COPIES.default),
                "",
                range.as_object().cloned().unwrap_or_default(),
                true,
            )
            .unwrap_or_default();
        config
            .set(SECTION, GROUP, COPIES.name, Value::Int(4))
            .unwrap_or_default();
        assert_eq!(COPIES.read(&config), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Fails on the old code: one failed look at the file gave 1 MB and one copy, so the next
    // rotation of a Device Helper or Input Tester log deleted every copy above the first.
    #[test]
    fn a_settings_file_that_cant_be_read_for_a_moment_keeps_the_last_values() {
        let dir = temp("moment");
        let path = dir.join(SETTINGS_FILE);
        let limits = from_settings_file(path.clone());
        std::fs::write(&path, settings("50", "10")).unwrap_or_default();
        let good = Limits {
            max_bytes: 50 * MB,
            copies: 10,
        };
        assert_eq!(limits(), good);
        // Gone for a moment (the program is replacing it).
        let _ = std::fs::remove_file(&path);
        assert_eq!(limits(), good, "a missing file keeps the last values");
        // There but can't be read (a folder stands in for a file another program holds).
        std::fs::create_dir_all(&path).unwrap_or_default();
        assert_eq!(limits(), good, "a failed read keeps the last values");
        assert_eq!(limits(), good, "and isn't remembered as the defaults");
        let _ = std::fs::remove_dir_all(&path);
        std::fs::write(&path, settings("3", "2")).unwrap_or_default();
        assert_eq!(
            limits(),
            Limits {
                max_bytes: 3 * MB,
                copies: 2
            },
            "the next good read is taken"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
