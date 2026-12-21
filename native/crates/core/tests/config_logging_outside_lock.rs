// SPDX-License-Identifier: GPL-3.0-only

//! HANG-FIX: a missing calibration key is not an error (the old program's `get_calibration` checks
//! `exists` first), and a Config error line is never written while the Config mutex is held
//! (D-14, logging outside locks). One process logger for this file: the integration test
//! owns the global `log` hook, so these tests are here and not in the unit tests.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, ThreadId};
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_core::config::{Config, Value};
use gremlin_core::threads;

/// Every line logged, with the thread that logged it. `log()` also reads the Config the way
/// a log hook that reads a setting would, so a held Config mutex shows as a hang.
struct HookLog {
    lines: Mutex<Vec<(ThreadId, String)>>,
    config: OnceLock<Arc<Config>>,
}

static HOOK: HookLog = HookLog {
    lines: Mutex::new(Vec::new()),
    config: OnceLock::new(),
};

impl log::Log for HookLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if let Some(config) = self.config.get() {
            // Old code: the Config mutex is still held here (the error is made inside the
            // locked statement), so this second lock never returns.
            let _ = config.exists("global", "hook", "probe");
        }
        self.lines
            .lock()
            .unwrap()
            .push((thread::current().id(), record.args().to_string()));
    }

    fn flush(&self) {}
}

fn lines_of(id: ThreadId) -> Vec<String> {
    HOOK.lines
        .lock()
        .unwrap()
        .iter()
        .filter(|(t, _)| *t == id)
        .map(|(_, l)| l.clone())
        .collect()
}

fn setup() -> Arc<Config> {
    static ONCE: OnceLock<Arc<Config>> = OnceLock::new();
    Arc::clone(ONCE.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("gremlin-hook-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = Arc::new(Config::open(
            dir.join("configuration.json"),
            Arc::new(SystemClock),
        ));
        let _ = HOOK.config.set(Arc::clone(&config));
        log::set_logger(&HOOK).unwrap();
        log::set_max_level(log::LevelFilter::Trace);
        config
    }))
}

// Fails on the old code: `get_calibration` read the value without `exists`, so a missing key
// made a GremlinError and logged "No parameter with key ... exists." at ERROR.
#[test]
fn a_missing_calibration_key_logs_nothing_and_gives_the_default() {
    let config = setup();
    let curve = config.get_calibration("7e570001-0001-7e57-7e57-000000000001", 3);
    assert_eq!(curve, (-32768, 0, 0, 32767, true));
    assert_eq!(lines_of(thread::current().id()), Vec::<String>::new());
}

// Fails on the old code: `entry` made the error inside the locked statement, so the hook's
// own Config read waited on the mutex the same thread held: the bounded wait times out.
// The ERROR line is still written (an error cannot exist without its line).
#[test]
fn the_error_line_is_written_with_the_config_lock_free() {
    let config = setup();
    let seen = Arc::new(Mutex::new(None));
    let handle = {
        let (config, seen) = (Arc::clone(&config), Arc::clone(&seen));
        threads::start(
            "test: missing key read",
            move || {
                let id = thread::current().id();
                let result = config.value("global", "no", "such");
                let set = config.set("global", "no", "such", Value::Int(1));
                *seen.lock().unwrap() = Some((id, result.is_err(), set.is_err()));
            },
            None,
        )
        .unwrap()
    };
    assert!(
        handle.wait(Duration::from_secs(10)),
        "the read hung: the Config lock was held while the error was logged"
    );
    let (id, read_failed, set_failed) = seen.lock().unwrap().take().unwrap();
    assert!(read_failed && set_failed);
    let lines = lines_of(id);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().all(|l| l.contains("No parameter with key")));
}
