// SPDX-License-Identifier: GPL-3.0-only

//! The window state store (the old program's window state): the plain values, the pages, the window
//! event lines and the readers. The tracer is its own (a virtual clock, memory only).

use std::sync::Arc;

use gremlin_core::clock::VirtualClock;
use gremlin_core::trace::Tracer;

use super::{hms, local_clock_text, Snapshot, WindowState};
use crate::window_plumbing::trace::{RememberValue, MAIN};

fn store() -> (WindowState, Tracer) {
    let tracer = Tracer::new(Arc::new(VirtualClock::starting_now()), None);
    let state = WindowState::new(tracer.clone(), Arc::new(|| "12:34:56".to_owned()));
    (state, tracer)
}

fn text(s: &str) -> RememberValue {
    RememberValue::Text(s.to_owned())
}

#[test]
fn remember_and_recall_keep_the_last_value() {
    let (state, _) = store();
    assert_eq!(state.recall("visible"), None);
    state.remember(vec![("visible", RememberValue::Bool(Some(true)))]);
    state.remember(vec![("visible", RememberValue::Bool(Some(false)))]);
    assert_eq!(
        state.recall("visible"),
        Some(RememberValue::Bool(Some(false)))
    );
    assert_eq!(state.recall_page_trayed(), None);
    state.remember(vec![("page_trayed", RememberValue::Bool(Some(true)))]);
    assert_eq!(state.recall_page_trayed(), Some(true));
    state.remember(vec![("page_trayed", RememberValue::Bool(None))]);
    assert_eq!(state.recall_page_trayed(), None);
}

#[test]
fn pages_keep_the_order_they_first_reported_in() {
    let (state, _) = store();
    state.set_page("Home", "loaded");
    state.set_page("Settings", "loaded");
    state.set_page("Home", "unloaded");
    assert_eq!(
        state.snapshot().pages,
        vec![
            ("Home".to_owned(), "unloaded".to_owned()),
            ("Settings".to_owned(), "loaded".to_owned())
        ]
    );
}

#[test]
fn a_note_goes_to_the_recent_events_and_the_window_row() {
    let (state, tracer) = store();
    // Window row off: only the recent events.
    state.note(MAIN, "moved", true);
    state.note(MAIN, "quiet", false);
    let recent = tracer.recent_lines();
    assert_eq!(recent.len(), 1);
    assert!(recent[0].ends_with("  Main window  moved"), "{}", recent[0]);
    assert!(tracer.lines().is_empty());
    // Tracing on with the Window row selected: WINDOW lines as well.
    tracer.set_enabled(true);
    tracer.set_window(true);
    state.note(MAIN, "restored", true);
    state.note(MAIN, "active", false);
    let lines: Vec<_> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.control == MAIN)
        .map(|l| l.detail)
        .collect();
    assert_eq!(lines, vec!["restored".to_owned(), "active".to_owned()]);
    assert_eq!(tracer.recent_lines().len(), 2, "the quiet ones stay out");
}

#[test]
fn displays_and_power_are_remembered_with_the_clock() {
    let (state, _) = store();
    state.note(MAIN, "displays 2 (was 3)", true);
    state.note(MAIN, "sleeping", true);
    state.note(MAIN, "resumed", true);
    assert_eq!(
        state.snapshot(),
        Snapshot {
            pages: Vec::new(),
            displays: Some("2 (was 3)".to_owned()),
            displays_at: Some("12:34:56".to_owned()),
            power: Some("resumed".to_owned()),
            power_at: Some("12:34:56".to_owned()),
        }
    );
}

#[test]
fn a_warning_is_noted_after_its_log_line() {
    let (state, tracer) = store();
    state.note(MAIN, "earlier", true);
    state.warn("window lost");
    let recent = tracer.recent_lines();
    assert_eq!(recent.len(), 2);
    assert!(
        recent[1].ends_with("  Main window  warning: window lost"),
        "{}",
        recent[1]
    );
}

#[test]
fn the_readers_answer_what_was_registered() {
    let (state, _) = store();
    assert_eq!(state.tray_says(), None);
    assert_eq!(state.state_text(), None, "Python raised without a reader");
    state.set_tray_state_reader(Some(Arc::new(|| Some(true))));
    state.set_state_reader(Some(Arc::new(|| "block".to_owned())));
    assert_eq!(state.tray_says(), Some(true));
    assert_eq!(state.state_text().as_deref(), Some("block"));
    state.remember(vec![("place", text("0,0 1x1"))]);
    let known = state.last_known();
    assert_eq!(known["place"], text("0,0 1x1"));
    assert_eq!(known["tray_says_trayed"], RememberValue::Bool(Some(true)));
    state.set_tray_state_reader(None);
    assert_eq!(
        state.last_known()["tray_says_trayed"],
        RememberValue::Bool(None)
    );
}

#[test]
fn the_clock_text_is_hours_minutes_seconds() {
    assert_eq!(hms(0), "00:00:00");
    assert_eq!(hms(3661), "01:01:01");
    assert_eq!(hms(86_399 + 86_400 * 3), "23:59:59");
    assert_eq!(hms(-1), "23:59:59");
    let now = local_clock_text(&VirtualClock::starting_now());
    assert_eq!(now.len(), 8);
    assert!(now.chars().filter(|c| *c == ':').count() == 2, "{now}");
}
