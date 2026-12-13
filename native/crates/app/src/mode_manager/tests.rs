// SPDX-License-Identifier: GPL-3.0-only

//! The stopped program's mode manager over a real configuration file (no engine): the stored
//! last mode per profile, Last Active, the stopped mode and the editor follow (04 S44, S46, S52).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::VirtualClock;

use super::*;

/// A configuration file of its own (never the program's).
pub(crate) fn config(tag: &str) -> Arc<Config> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-mode-manager-{tag}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    let here = dir.display().to_string();
    gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
    config
}

/// A manager over its own configuration file.
pub(crate) fn manager(tag: &str) -> Arc<ModeManager> {
    ModeManager::new(config(tag))
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

const FILE: &str = "C:\\Profiles\\flight.xml";

/// 04 S52, D-04-LAST-ACTIVE: a named start-up mode is used as itself; Last Active is the mode
/// the profile was last on while running when it still exists, else the top row.
#[test]
fn resolve_start_mode_picks_last_active() {
    let m = manager("resolve");
    let modes = names(&["Combat", "Default", "Flight"]);
    // Nothing stored: the top row.
    assert_eq!(
        m.resolve_start_mode(Some(FILE), LAST_ACTIVE, &modes, "Combat"),
        "Combat"
    );
    m.note_mode(FILE, "Flight");
    // Kept in memory: already the last mode.
    assert_eq!(
        m.resolve_start_mode(Some(FILE), LAST_ACTIVE, &modes, "Combat"),
        "Flight"
    );
    // Saved, and the same file however it is written.
    m.flush();
    assert_eq!(
        m.resolve_start_mode(
            Some("c:/profiles/FLIGHT.xml"),
            LAST_ACTIVE,
            &modes,
            "Combat"
        ),
        "Flight"
    );
    // A named start-up mode wins; one that no longer exists is Last Active.
    assert_eq!(
        m.resolve_start_mode(Some(FILE), "Default", &modes, "Combat"),
        "Default"
    );
    assert_eq!(
        m.resolve_start_mode(Some(FILE), "Gone", &modes, "Combat"),
        "Flight"
    );
    // A last mode that was removed from the profile falls back to the top row.
    let fewer = names(&["Combat", "Default"]);
    assert_eq!(
        m.resolve_start_mode(Some(FILE), LAST_ACTIVE, &fewer, "Combat"),
        "Combat"
    );
    // Another profile has none.
    assert_eq!(
        m.resolve_start_mode(
            Some("C:\\Profiles\\other.xml"),
            LAST_ACTIVE,
            &modes,
            "Combat"
        ),
        "Combat"
    );
}

/// 04 S44: a rename of a mode moves the stored last mode (only when it was that mode).
#[test]
fn the_stored_last_mode_follows_a_rename() {
    let m = manager("rename");
    m.note_mode(FILE, "Flight");
    m.flush();
    m.rename_stored(FILE, "Combat", "Battle");
    assert_eq!(
        m.last_mode_of(FILE).as_deref(),
        Some("Flight"),
        "another mode"
    );
    m.rename_stored("c:/profiles/flight.xml", "Flight", "Cruise");
    assert_eq!(m.last_mode_of(FILE).as_deref(), Some("Cruise"));
    assert_eq!(m.saved().len(), 1, "one entry per file, saved");
}

/// 04 S46: a deleted mode is dropped from the stored last mode.
#[test]
fn the_stored_last_mode_is_dropped_with_its_mode() {
    let m = manager("drop");
    m.note_mode(FILE, "Flight");
    m.flush();
    m.drop_stored(FILE, "Combat");
    assert_eq!(m.last_mode_of(FILE).as_deref(), Some("Flight"));
    m.drop_stored(FILE, "Flight");
    assert_eq!(m.last_mode_of(FILE), None);
    assert!(m.saved().is_empty());
}

/// The last mode is kept in memory during a Run and saved at the stop (not on every switch).
#[test]
fn the_last_mode_is_saved_at_the_flush_only() {
    let m = manager("flush");
    m.note_mode(FILE, "Flight");
    assert!(m.saved().is_empty(), "not yet saved");
    m.flush();
    assert_eq!(m.saved()[FILE], "Flight");
}

/// The toolbar's mode while stopped persists, and follows a rename or delete of the mode it
/// shows (the new name; a delete moves to the first mode), not another mode's.
#[test]
fn the_stopped_mode_persists_and_follows_the_editor() {
    let m = manager("stopped");
    assert_eq!(m.stopped_mode(), "");
    m.set_stopped_mode("Flight");
    assert_eq!(m.stopped_mode(), "Flight");
    m.follow_editor("Combat", "Battle");
    assert_eq!(m.stopped_mode(), "Flight");
    m.follow_editor("Flight", "Cruise");
    assert_eq!(m.stopped_mode(), "Cruise");
    m.follow_editor("Cruise", "Default");
    assert_eq!(m.stopped_mode(), "Default");
    m.follow_editor("Default", "");
    assert_eq!(m.stopped_mode(), "Default", "no new name: stays");
}

/// The window's follow runs for every rename or delete.
#[test]
fn the_window_follow_is_called() {
    let m = manager("follow");
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    m.set_follow(Arc::new(move |old, new| {
        sink.lock().unwrap().push(format!("{old}>{new}"));
    }));
    m.follow_editor("A", "B");
    assert_eq!(*heard.lock().unwrap(), ["A>B"]);
}

/// 04 S55: a last mode kept in memory is saved an hour after the last change even when no Run
/// stop or quit comes (`deferred_write.schedule("last-mode", .., 3_600_000, hold=True)`); each
/// change moves the hour later. On the old code nothing ever saved it before a flush.
#[test]
fn a_changed_last_mode_is_saved_an_hour_after_the_last_change() {
    let clock = Arc::new(VirtualClock::starting_now());
    let m = ModeManager::with_clock(config("hourly"), clock.clone());
    m.note_mode(FILE, "Flight");
    assert!(m.saved().is_empty(), "kept in memory first");
    clock.step(Duration::from_secs(3000));
    // A later change moves the hour: 3000 s after the first, 600 s after the second would
    // have saved the first alone.
    m.note_mode(FILE, "Combat");
    clock.step(Duration::from_secs(3000));
    assert!(
        m.saved().is_empty(),
        "the hour restarted at the second change"
    );
    clock.step(Duration::from_secs(700));
    assert_eq!(
        m.saved().get(FILE).and_then(Value::as_str),
        Some("Combat"),
        "saved an hour after the last change"
    );
}

/// 04 S55: a flush (Run stop, quit) saves at once and the hour's timer does not save again.
#[test]
fn a_flush_cancels_the_hours_safety_flush() {
    let clock = Arc::new(VirtualClock::starting_now());
    let m = ModeManager::with_clock(config("hourly-flush"), clock.clone());
    m.note_mode(FILE, "Flight");
    m.flush();
    assert_eq!(m.saved().get(FILE).and_then(Value::as_str), Some("Flight"));
    assert_eq!(clock.timers(), 0, "no timer waits after the flush");
}
