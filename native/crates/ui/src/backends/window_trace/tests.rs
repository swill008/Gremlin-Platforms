// SPDX-License-Identifier: GPL-3.0-only

//! The window trace and memory release hosts over a store of their own (a virtual clock and a
//! memory-only tracer).

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_core::trace::{Tracer, RECENT_MAX};

use super::{RustMemoryReleaseHost, RustWindowTraceHost};
use crate::window_plumbing::state::WindowState;
use crate::window_plumbing::trace::{RememberValue, MAIN};
use crate::window_trace_model::{MemoryReleaseHost, WindowTraceHost};

fn rig() -> (
    RustWindowTraceHost,
    Tracer,
    Arc<VirtualClock>,
    &'static WindowState,
) {
    let clock = Arc::new(VirtualClock::starting_now());
    let tracer = Tracer::new(clock.clone(), None);
    let state: &'static WindowState = Box::leak(Box::new(WindowState::new(
        tracer.clone(),
        Arc::new(|| "08:09:10".to_owned()),
    )));
    let host = RustWindowTraceHost::new(
        state,
        tracer.clone(),
        clock.clone(),
        Arc::new(|| "on, keeping displays off no".to_owned()),
    );
    (host, tracer, clock, state)
}

#[test]
fn the_host_reads_and_writes_the_store() {
    let (host, tracer, _, state) = rig();
    host.note(MAIN, "restored", true);
    host.set_page("Home", "loaded");
    host.remember("page_trayed", Some(true));
    assert_eq!(host.recall_page_trayed(), Some(true));
    assert_eq!(host.snapshot().pages, state.snapshot().pages);
    assert_eq!(host.recent_lines(), tracer.recent_lines());
    assert_eq!(host.recent_lines().len(), 1);
    assert_eq!(host.recent_max(), RECENT_MAX as i64);
    assert_eq!(host.screen_saver_text(), "on, keeping displays off no");
    assert_eq!(host.tray_says(), None);
    state.set_tray_state_reader(Some(Arc::new(|| Some(false))));
    assert_eq!(host.tray_says(), Some(false));
}

#[test]
fn remember_all_adds_the_clock_text() {
    let (host, _, _, state) = rig();
    host.remember_all(vec![
        ("visible", RememberValue::Bool(Some(true))),
        ("state", RememberValue::Text("normal".to_owned())),
    ]);
    assert_eq!(
        state.recall("at"),
        Some(RememberValue::Text("08:09:10".into()))
    );
    assert_eq!(
        state.recall("visible"),
        Some(RememberValue::Bool(Some(true)))
    );
    assert_eq!(
        state.recall("state"),
        Some(RememberValue::Text("normal".into()))
    );
}

#[test]
fn the_window_row_gets_the_save_window_state_block() {
    let (host, tracer, _, _) = rig();
    tracer.set_enabled(true);
    tracer.set_window(true);
    host.trace_window(MAIN, "block");
    let ours: Vec<_> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.control == MAIN)
        .collect();
    assert_eq!(ours.len(), 1);
    assert_eq!(ours[0].detail, "block");
}

#[test]
fn the_monotonic_time_follows_the_clock() {
    let (host, _, clock, _) = rig();
    let before = host.monotonic();
    clock.step(Duration::from_millis(1500));
    assert!((host.monotonic() - before - 1.5).abs() < 1e-6);
}

#[test]
fn a_destroyed_window_reads_without_a_python_wrapper() {
    let (host, _, _, _) = rig();
    assert_eq!(host.window_gone_text(), "the main window was destroyed");
}

#[test]
fn the_memory_release_notes_the_main_window() {
    let (_, tracer, _, state) = rig();
    let host = RustMemoryReleaseHost::new(state);
    host.collect();
    host.note("unused QML memory released");
    let recent = tracer.recent_lines();
    assert_eq!(recent.len(), 1);
    assert!(
        recent[0].ends_with("  Main window  unused QML memory released"),
        "{}",
        recent[0]
    );
}
