// SPDX-License-Identifier: GPL-3.0-only

//! The seven rows of 01 S225: cleared at a fresh start, one check while off, written at their
//! own points while on, saved and switched by name. Every test fails on the old code, which had
//! no rows (`Row`, `row_on` and the row points did not exist; it does not compile there).

use super::*;
use crate::clock::VirtualClock;
use crate::config::{Config, Value as Setting};
use crate::trace::{Line, Tracer, API, FILE, FILE_NAME, FRAMES};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};
use time::UtcOffset;

fn make(name: &str) -> (Tracer, VirtualClock, PathBuf) {
    let dir =
        std::env::temp_dir().join(format!("gremlin_trace_rows_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
        Duration::from_secs(1000),
    );
    let tracer =
        Tracer::new(Arc::new(clock.clone()), Some(dir.clone())).with_offset(UtcOffset::UTC);
    (tracer, clock, dir)
}

fn config_in(dir: &std::path::Path, clock: &VirtualClock) -> Arc<Config> {
    Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(clock.clone()),
    ))
}

fn saved_rows(config: &Config) -> String {
    match config.value("debug", "trace", "rows").unwrap() {
        Setting::Text(text) => text,
        other => panic!("{other:?}"),
    }
}

/// 01 S225: a fresh start has the seven rows after the Qt categories row and the two new
/// Response Times ticks, all cleared and saved as nothing; Tracing is off, so no row is on.
#[test]
fn at_a_fresh_start_the_seven_rows_and_the_two_ticks_are_unticked() {
    let (t, clock, dir) = make("fresh");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    assert_eq!(saved_rows(&config), "[]");
    assert!(t.rows_ticked().is_empty());
    let categories = t.categories();
    let names: Vec<&str> = categories.iter().map(|c| c.name.as_str()).collect();
    let at = names
        .iter()
        .position(|n| *n == "qt-categories/speed")
        .unwrap();
    assert_eq!(
        names[at + 1..],
        [
            "api",
            "redraws",
            "path",
            "user-actions",
            "system",
            "plugin-activity",
            "files"
        ]
    );
    for name in [
        "api",
        "redraws",
        "path",
        "user-actions",
        "system",
        "plugin-activity",
        "files",
        "response-times/calls-per-window-open",
        "response-times/startup",
    ] {
        let row = categories.iter().find(|c| c.name == name).expect(name);
        assert!(!row.ticked, "{name} starts cleared");
    }
    assert!(t.response_ticked().is_empty());
    t.restore_at_start();
    assert!(!t.enabled(), "Keep tracing on is off: Tracing starts off");
    assert!(Row::ALL.iter().all(|row| !t.row_on(*row)));
}

/// 01 S225, "cleared means off": with every row cleared and Tracing on, a fake source for
/// each row (an on_change hook that would hook, an event that would read) hooks nothing and
/// reads nothing, and no line of a row's point is written. Selected, the same source works.
#[test]
fn with_every_row_unticked_a_source_reads_and_hooks_nothing() {
    let (t, _clock, _dir) = make("unticked");
    let reads = Arc::new(AtomicUsize::new(0));
    let hooks = Arc::new(AtomicUsize::new(0));
    for row in Row::ALL {
        let (tracer, hooks) = (t.clone(), Arc::clone(&hooks));
        t.on_change(move || {
            if tracer.row_on(row) {
                hooks.fetch_add(1, Ordering::SeqCst);
            }
        });
    }
    let event = |row: Row| {
        if t.row_on(row) {
            reads.fetch_add(1, Ordering::SeqCst);
            t.row_line(row, "Source", "read", false);
        }
    };
    t.set_enabled(true);
    t.set_window(true);
    for _ in 0..100 {
        for row in Row::ALL {
            event(row);
            t.row_line(row, "Source", "written straight", false);
        }
    }
    assert_eq!(reads.load(Ordering::SeqCst), 0, "no read");
    assert_eq!(hooks.load(Ordering::SeqCst), 0, "no hook");
    let lines = t.lines();
    for row in Row::ALL {
        assert!(
            lines.iter().all(|l| l.point != row.point()),
            "no {} line",
            row.point()
        );
    }
    t.set_row(Row::System, true);
    assert_eq!(hooks.load(Ordering::SeqCst), 1, "the System source hooks");
    event(Row::System);
    event(Row::Api);
    assert_eq!(
        reads.load(Ordering::SeqCst),
        1,
        "only the selected row reads"
    );
}

/// A selected row writes one line at its point while Tracing is on; Tracing off clears the mask
/// its hooks read, and Tracing on sets it again.
#[test]
fn a_ticked_row_writes_at_its_point_only_while_tracing_is_on() {
    let (t, _clock, dir) = make("ticked");
    t.set_row(Row::Api, true);
    assert!(t.row_ticked(Row::Api));
    assert!(!t.row_on(Row::Api), "Tracing is off");
    t.row_line(Row::Api, "gremlin-ctl", "{}", false);
    assert!(t.lines().is_empty());
    t.set_enabled(true);
    assert!(t.row_on(Row::Api));
    assert!(!t.row_on(Row::Files));
    t.row_line(Row::Api, "gremlin-ctl", r#"{"call":"state"}"#, false);
    t.row_line(Row::Files, "library", "Library\\index.json", false);
    t.row_line(Row::Redraws, "Main window", "drawing without input", true);
    let lines = t.lines();
    let api: Vec<&Line> = lines.iter().filter(|l| l.point == API).collect();
    assert_eq!(api.len(), 1, "{lines:?}");
    assert_eq!(
        (
            api[0].control.as_str(),
            api[0].detail.as_str(),
            api[0].warning
        ),
        ("gremlin-ctl", r#"{"call":"state"}"#, false)
    );
    assert!(lines.iter().all(|l| l.point != FILE && l.point != FRAMES));
    t.file_sync();
    let file = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    assert!(
        file.contains(r#"gremlin-ctl  API  {"call":"state"}"#),
        "{file}"
    );
    t.set_enabled(false);
    assert!(!t.row_on(Row::Api), "Tracing off clears the mask");
    t.set_enabled(true);
    assert!(t.row_on(Row::Api), "Tracing on sets it again");
    t.set_row(Row::Api, false);
    assert!(!t.row_on(Row::Api));
    assert!(!t.row_ticked(Row::Api));
}

/// The ticks are saved in the rows' order and a fresh start reads them back into the mask;
/// `trace.set {rows}` and `trace.on {category}` reach them by key (set_category).
#[test]
fn the_rows_are_saved_read_back_and_switched_by_name() {
    let (t, clock, dir) = make("saved");
    let config = config_in(&dir, &clock);
    t.attach_config(Arc::clone(&config));
    t.set_row(Row::Files, true);
    t.set_row(Row::Path, true);
    assert_eq!(saved_rows(&config), "[\"path\", \"files\"]");
    let (u, _clock, _dir) = make("saved_again");
    u.attach_config(Arc::clone(&config));
    assert_eq!(u.rows_ticked(), [Row::Path, Row::Files]);
    u.set_enabled(true);
    assert!(u.row_on(Row::Path), "the saved tick reaches the mask");
    for row in Row::ALL {
        assert!(u.set_category(row.key(), true), "{}", row.key());
    }
    assert_eq!(u.rows_ticked(), Row::ALL);
    assert!(u.set_category("user-actions", false));
    assert!(!u.row_ticked(Row::UserActions));
    assert!(
        !u.set_category("plugins", true),
        "the row is Plugin activity (setting 46)"
    );
    let ticked: Vec<String> = u
        .categories()
        .into_iter()
        .filter(|c| c.ticked)
        .map(|c| c.name)
        .collect();
    assert_eq!(
        ticked,
        [
            "api",
            "redraws",
            "path",
            "system",
            "plugin-activity",
            "files"
        ]
    );
    assert_eq!(
        saved_rows(&config),
        "[\"api\", \"redraws\", \"path\", \"system\", \"plugin-activity\", \"files\"]"
    );
}

/// The rows' keys, Trace tab names and points, in the Trace tab's order.
#[test]
fn the_rows_keys_names_and_points() {
    let rows: Vec<(&str, &str, &str)> = Row::ALL
        .iter()
        .map(|r| (r.key(), r.name(), r.point()))
        .collect();
    assert_eq!(
        rows,
        [
            ("api", "API", "API"),
            ("redraws", "Redraws", "FRAMES"),
            ("path", "Path", "PATH"),
            ("user-actions", "User actions", "USER"),
            ("system", "System", "SYSTEM"),
            ("plugin-activity", "Plugin activity", "PLUGIN"),
            ("files", "Files", "FILE"),
        ]
    );
    for row in Row::ALL {
        assert_eq!(Row::from_key(row.key()), Some(row));
    }
    assert_eq!(Row::from_key("API"), None);
}
