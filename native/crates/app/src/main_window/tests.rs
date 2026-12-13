// SPDX-License-Identifier: GPL-3.0-only

//! The main window's own glue over the owners (fakes only).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::notices::MainThread;
use gremlin_core::search_index::Callback;

use super::*;
use crate::main_health::tests::{index_over, replace_open, rows, FakeFacts, Queue};

/// Health: the engine's `state.health` reads the program's count, and a change of Health's
/// results is queued to the main thread and told as `healthChanged` once per change.
#[test]
fn health_count_reaches_the_engine_and_a_change_reaches_the_backend() {
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-mainwin-health-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let engine = crate::test_mode::Engine::with(
        &dir,
        Arc::new(crate::runtime::main_jobs::MainJobs::default()),
        None,
    )
    .unwrap();
    let facts = FakeFacts::new(true);
    let made = index_over(&facts, rows(facts.as_ref(), "open"), Vec::new());
    let broken = made.count.count();
    assert!(
        broken > 0,
        "the fixture has bindings whose output is not found"
    );
    let main = Arc::new(Queue::default());
    let told = Arc::new(AtomicUsize::new(0));
    let emit: Callback = {
        let told = Arc::clone(&told);
        Arc::new(move || {
            told.fetch_add(1, Ordering::SeqCst);
        })
    };
    wire_health(
        &made.count,
        Some(&engine),
        Arc::clone(&main) as Arc<dyn MainThread>,
        emit,
    );
    assert_eq!(engine.state()["health"], broken);
    replace_open(&made, Vec::new());
    assert_eq!(
        engine.state()["health"],
        0,
        "the engine reads the live count"
    );
    assert_eq!(
        told.load(Ordering::SeqCst),
        0,
        "queued, not told on the changing thread"
    );
    main.drain();
    assert!(
        told.load(Ordering::SeqCst) >= 1,
        "healthChanged reached the window"
    );
    engine.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// `input_devices` (Python `device_initialization.input_devices`): the physical devices and the
/// vJoy devices the open profile marks as inputs; a device that is not plugged in is named from
/// what the open profile stored, not "".
#[test]
fn input_devices_follow_the_profiles_vjoy_as_input_and_unplugged_names_are_looked_up() {
    let w = crate::program_screens::tests::world("mainwin-devices");
    let list = Arc::clone(w.runtime.devices().unwrap());
    let host = crate::profile_host::tests::world("mainwin-devices", 0);
    let devices = AppDevices {
        list: Arc::clone(&list),
        profile: Arc::clone(&host.host),
    };
    let vjoy_ids = |rows: &[DeviceRow]| -> Vec<i64> {
        rows.iter()
            .filter(|r| r.vjoy_id > 0)
            .map(|r| r.vjoy_id)
            .collect()
    };
    let physical = devices.physical_devices().unwrap().len();
    let plain = devices.input_devices().unwrap();
    assert_eq!(
        plain.len(),
        physical,
        "a new profile marks no vJoy as input"
    );
    assert!(vjoy_ids(&plain).is_empty());
    host.host
        .with_open(|model| model.edit_settings(|s| s.set_vjoy_as_input(1, true)));
    let marked = devices.input_devices().unwrap();
    assert_eq!(vjoy_ids(&marked), [1], "vJoy 1 is an input now");
    assert_eq!(marked.len(), physical + 1);
    // An unplugged device is named by the device list's rule (the driver's name, else the
    // one the profile stored), the same as the screens show.
    let unknown = "{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}";
    assert_eq!(
        devices.shown_name(unknown).unwrap(),
        list.shown_name(unknown)
    );
    w.finish();
}
