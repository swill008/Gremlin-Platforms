// SPDX-License-Identifier: GPL-3.0-only

//! The Device Library's owners over the test-mode program.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_core::device_pack::PackStore;
use gremlin_core::notices::Delivery;

use super::*;
use crate::program_screens::tests::world;

#[test]
fn the_store_lists_the_fake_stick_with_its_counts() {
    let w = world("lib-live");
    let library = w.install();
    let live = library.store.live_devices();
    assert!(
        live.iter().any(|d| !d.is_virtual && d.axis_count > 0),
        "the plugged-in fake stick: {live:?}"
    );
    w.finish();
}

#[test]
fn the_wires_read_the_output_modules_claims() {
    let w = world("lib-wires");
    let _library = w.install();
    let engine = w.runtime.engine().unwrap();
    let wires = ProgramWires {
        engine: Arc::downgrade(engine),
        owners: Arc::clone(&_library.owners),
    };
    // No output module claims vJoy 7, so nothing is allowed there; an unknown kind never is.
    assert!(!wires.vjoy_allows(7, "axis", 1));
    assert!(!wires.vjoy_allows(1, "knob", 1));
    assert_eq!(wires.vjoy_module_name(-1), "");
    w.finish();
}

#[test]
fn the_calendar_date_of_a_day_number_is_right() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(19_723), (2024, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
}

#[test]
fn the_pack_window_announces_what_an_import_changed() {
    let w = world("lib-announce");
    let _library = w.install();
    let heard = Arc::new(Mutex::new(Vec::new()));
    for topic in [
        Topic::ConfigChanged,
        Topic::ProfileChanged,
        Topic::LogicalDeviceModified,
    ] {
        let heard = Arc::clone(&heard);
        w.notices.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |_| heard.lock().unwrap().push(topic)),
        );
    }
    let os = ProgramPackOs {
        notices: Arc::clone(&w.notices),
        activity: Arc::new(ActivityLog::new()),
        desktop: Arc::new(crate::xbox_wiring::QuietDesktop),
    };
    os.announce(Changed::Undone {
        logical: true,
        osc: false,
    });
    let got = heard.lock().unwrap().clone();
    assert!(got.contains(&Topic::LogicalDeviceModified));
    assert!(got.contains(&Topic::ConfigChanged) && got.contains(&Topic::ProfileChanged));
    w.finish();
}
