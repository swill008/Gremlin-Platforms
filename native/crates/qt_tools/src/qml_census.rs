// SPDX-License-Identifier: GPL-3.0-only

//! The QML object census (01 S218, 13 S133; feature `qt`): [`QtCensus`], core's
//! [`CensusSource`] over Qt's object hooks (`src/qml_census.cpp`). While counting, each QObject
//! made or ended is noted by address; its type and the QML file that made it are read later on
//! the window thread; the counts run from a mark. Off, no census hook is called and nothing is
//! kept. The program's tracer turns counting on and off ([`CensusSource::set_counting`]);
//! `--qml-census` starts it before the event loop ([`start_now`]; the program and the Input
//! Tester, 02 S155); the program's control API marks and reads it (`qml.objects`, [`read`]) and
//! counts every object now without the hooks (`qml.objects.now`, [`now`]); the tester reads it
//! at its window's close.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use std::sync::Arc;

use gremlin_core::notices::MainThread;
use gremlin_core::trace_memory::{CensusRead, CensusSource, CensusType};
use serde_json::Value;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_qml_census.h");

        /// Starts counting (window thread); false when Qt's hooks are another version.
        #[cxx_name = "gremlin_ui_census_start"]
        fn census_start() -> bool;
        /// Stops counting and lets go of everything (window thread).
        #[cxx_name = "gremlin_ui_census_stop"]
        fn census_stop();
        /// Sets the mark (window thread); nothing when off.
        #[cxx_name = "gremlin_ui_census_mark"]
        fn census_mark();
        /// Whether the census is counting (any thread).
        #[cxx_name = "gremlin_ui_census_counting"]
        fn census_counting() -> bool;
        /// The counts since the mark, CensusRead as JSON (window thread).
        #[cxx_name = "gremlin_ui_census_read"]
        fn census_read(top: i32) -> QString;
        /// Every object in the windows and the engines' root objects now, as JSON (window
        /// thread).
        #[cxx_name = "gremlin_ui_census_now"]
        fn census_now(top: i32) -> QString;
    }
}

/// What the log says once when the census cannot start (the program's log; the Input Tester's
/// tester.log).
pub const CANNOT_START: &str =
    "QML object census: not started, Qt's object hooks are not the version it was written for.";

/// The census over Qt's object hooks (the program's one [`CensusSource`]); `main` takes the
/// tracer's turn-on and turn-off to the window thread.
#[derive(Clone)]
pub struct QtCensus {
    main: Arc<dyn MainThread>,
}

impl QtCensus {
    /// The census whose turn-on and turn-off are posted through `main` (the program's
    /// `QtMainThread`).
    pub fn new(main: Arc<dyn MainThread>) -> Self {
        Self { main }
    }
}

impl CensusSource for QtCensus {
    /// Posted to the window thread; never waits for it.
    fn set_counting(&self, on: bool) {
        self.main.post(Box::new(move || {
            if on {
                start_now();
            } else {
                ffi::census_stop();
            }
        }));
    }

    fn read(&self, top: usize) -> Result<CensusRead, String> {
        read(top)
    }
}

/// The counts since the mark, at most `top` types (window thread).
pub fn read(top: usize) -> Result<CensusRead, String> {
    parse_read(&ffi::census_read(top_arg(top)).to_string())
}

/// Starts counting now (window thread; `--qml-census` before the event loop, and the
/// tracer's turn-on). False, with one warning in the program log, when Qt's hooks are not the
/// version the census was written for.
pub fn start_now() -> bool {
    let started = ffi::census_start();
    if !started {
        log::warn!("{CANNOT_START}");
    }
    started
}

/// Whether the census is counting (any thread).
pub fn counting() -> bool {
    ffi::census_counting()
}

/// Sets the mark (window thread): every count starts again from 0. False, and nothing is
/// marked, while the census is off.
pub fn mark() -> bool {
    if !ffi::census_counting() {
        return false;
    }
    ffi::census_mark();
    true
}

/// Every object that exists now, counted by type and file (window thread; works with the
/// census off): `{"total", "windows", "took_ms", "types": [{"type_name", "file", "count"}]}`.
pub fn now(top: usize) -> Result<Value, String> {
    serde_json::from_str(&ffi::census_now(top_arg(top)).to_string())
        .map_err(|e| format!("the object count could not be read: {e}"))
}

fn top_arg(top: usize) -> i32 {
    i32::try_from(top).unwrap_or(i32::MAX)
}

/// The C++ read's JSON as core's [`CensusRead`].
pub(crate) fn parse_read(text: &str) -> Result<CensusRead, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("the census could not be read: {e}"))?;
    let count = |v: &Value, name: &str| v.get(name).and_then(Value::as_u64).unwrap_or(0);
    let text_of = |v: &Value, name: &str| {
        v.get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let types = value
        .get("types")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| CensusType {
                    type_name: text_of(row, "type_name"),
                    file: text_of(row, "file"),
                    made: count(row, "made"),
                    ended: count(row, "ended"),
                    alive: row.get("alive").and_then(Value::as_i64).unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(CensusRead {
        counting: value
            .get("counting")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        since_start: value
            .get("since_start")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        mark_age_s: value
            .get("mark_age_s")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        types,
        unclassified_made: count(&value, "unclassified_made"),
        unclassified_ended: count(&value, "unclassified_ended"),
        other_threads: count(&value, "other_threads"),
    })
}

#[cfg(test)]
mod tests;
