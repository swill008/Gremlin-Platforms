// SPDX-License-Identifier: GPL-3.0-only

//! The Log When Not Responding check (01 S236) over the program's own registered settings.
//! Fails on the old code: the doctor had no checks (the module did not exist).

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Value;
use gremlin_core::doctor::Doctor;

use super::*;

/// 01 S236: off (the default) is ok; on is a warning with the place to switch it off.
#[test]
fn log_when_not_responding_on_is_a_warning() {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-doctor-watchdog-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(VirtualClock::starting_now()),
    ));
    let here = dir.display().to_string();
    gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
    let doctor = Doctor::new();
    for c in checks(&config) {
        doctor.register(c);
    }
    let run = || doctor.run(Some(AREA), &Scope::FULL).checks;

    let off = run();
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].result, Outcome::Ok);
    // Fails on the old code: the line was named "Log When Not Responding is off" and kept that
    // name beside a warning that said it was on (01 S236, T5).
    assert_eq!(off[0].check, "Log When Not Responding");
    assert_eq!(off[0].detail, "Log When Not Responding is off.");

    let (section, group, name) = crate::watchdog::OPTION;
    config.set(section, group, name, Value::Bool(true)).unwrap();
    let on = run();
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].result, Outcome::Warning);
    assert_eq!(on[0].fix, ON_FIX);
    assert_eq!(on[0].check, "Log When Not Responding");
    let _ = std::fs::remove_dir_all(&dir);
}
