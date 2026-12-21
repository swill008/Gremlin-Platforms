// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: holds.

use super::*;

#[test]
fn test_hold_blocks_and_restarts_countdown() {
    for (which, hold) in [
        (0, HOLD_LOCKED),
        (1, HOLD_FULLSCREEN),
        (2, HOLD_DISPLAY_REQUEST),
    ] {
        let e = Env::new();
        let set = |v: bool| {
            let mut s = e.api.s();
            match which {
                0 => s.locked = v,
                1 => s.busy = v,
                _ => s.display_flag = v,
            }
        };
        e.mode.apply(&both());
        e.run(50);
        set(true);
        e.run(300);
        assert_eq!(e.api.actions(), 0, "{hold}");
        let st = e.st();
        assert_eq!(st.hold, hold);
        assert!(st.off_remaining_s == 0.0 && st.saver_remaining_s == 0.0);
        set(false);
        e.run(59);
        assert_eq!(e.api.actions(), 0);
        e.run(1);
        assert_eq!((e.api.started(), e.api.off()), (1, 0));
        e.run(59);
        assert_eq!(e.api.off(), 0);
        e.run(1);
        assert_eq!(e.api.off(), 1);
    }
}

#[test]
fn test_fullscreen_hold_can_be_switched_off() {
    let e = Env::new();
    e.mode.apply(&Settings {
        hold_fullscreen: false,
        ..both()
    });
    e.api.s().busy = true;
    e.run(120);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_hold_program_named_for_fullscreen() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(1);
    let st = e.st();
    assert_eq!(
        (st.hold.as_str(), st.hold_program.as_str()),
        (HOLD_FULLSCREEN, "StarCitizen.exe")
    );
    assert_eq!(
        e.mode.hold_now(),
        (HOLD_FULLSCREEN.into(), "StarCitizen.exe".into())
    );
    assert!(e.has("hold began: fullscreen (StarCitizen.exe)"));
}

#[test]
fn test_ssm2_own_window_never_holds() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    {
        let mut s = e.api.s();
        s.busy = true;
        s.own_in_front = true;
    }
    e.run(120);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_controller_hold_holds_both_timers() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(50);
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Thrustmaster T.16000M".into();
    }
    e.run(300);
    assert_eq!(e.api.actions(), 0);
    let st = e.st();
    assert_eq!(st.hold, HOLD_CONTROLLER);
    assert_eq!(st.hold_device, "Thrustmaster T.16000M");
    assert!(st.hold_program.is_empty());
    assert_eq!(
        e.mode.hold_now(),
        ("controller".into(), "Thrustmaster T.16000M".into())
    );
    assert!(e.has("hold began: controller (Thrustmaster T.16000M)"));
    lock(&e.tracker.0).used = false;
    e.run(59);
    assert_eq!(e.api.actions(), 0);
    e.run(1);
    assert_eq!(e.api.s().started.len(), 1);
    assert!(e.has("hold ended: controller (Thrustmaster T.16000M)"));
    assert!(e.st().hold_device.is_empty());
}

#[test]
fn test_hold_order_fullscreen_then_controller_then_flag() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad".into();
    }
    {
        let mut s = e.api.s();
        s.busy = true;
        s.display_flag = true;
    }
    e.run(1);
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
    e.api.s().busy = false;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_CONTROLLER);
    lock(&e.tracker.0).used = false;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_DISPLAY_REQUEST);
}

#[test]
fn test_settings_apply_configures_and_attaches_tracker() {
    let e = Env::new();
    e.mode
        .set_controller_ignored(&["HID\\VID_28DE&PID_1142&MI_02\\7&1".into(), String::new()]);
    assert_eq!(
        lock(&e.tracker.0).ignored,
        vec!["HID\\VID_28DE&PID_1142&MI_02\\7&1".to_owned()]
    );
    e.mode.apply(&Settings {
        controller_movement_pct: 10,
        controller_hold_s: 600,
        ..both()
    });
    assert_eq!(lock(&e.tracker.0).configured.last(), Some(&(10, 600)));
    assert!(lock(&e.tracker.0).attached);
    assert!(e.has("hold game controller on, movement 10%, hold 10 min"));
    e.mode.apply(&Settings {
        hold_controller: false,
        ..both()
    });
    assert!(!lock(&e.tracker.0).attached);
    assert!(e.has("hold game controller off, movement 5%, hold 5 min"));
    e.mode.apply(&both());
    assert!(lock(&e.tracker.0).attached);
    e.mode.shutdown();
    assert!(!lock(&e.tracker.0).attached);
    assert!(lock(&e.tracker.0).cleared >= 2);
}

#[test]
fn test_screen_saver_in_front_does_not_hold_the_power_off_timer() {
    // Found on the user's PC (2026-11-15): with the screen saver running, Windows reports
    // "busy" and the screen saver is in front; the power-off timer must still fire (S6, S7).
    let e = Env::new();
    e.mode.apply(&enabled()); // both timers: screen saver 60 s, power off 120 s
    e.run(60);
    assert!(!e.api.s().started.is_empty());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "scrnsave.scr".into();
    }
    e.run(61);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
}

#[test]
fn test_screen_saver_behind_another_window_does_not_hold_the_power_off() {
    // Found on the user's PC (2026-11-16, a TV as a second display): the screen saver runs,
    // Windows reports "busy", but the program in front stays claude.exe (S6, S7).
    let e = Env::new();
    e.mode.apply(&enabled());
    e.run(60);
    assert!(!e.api.s().started.is_empty());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.saver_running = true;
        s.foreground = "claude.exe".into();
    }
    e.run(61);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
}

#[test]
fn test_a_real_full_screen_program_still_holds_the_power_off() {
    let e = Env::new();
    e.mode.apply(&enabled());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(200);
    assert!(e.api.off() == 0 && e.api.s().started.is_empty());
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
}

#[test]
fn test_controller_hold_off_when_switched_off() {
    let e = Env::new();
    e.mode.apply(&Settings {
        hold_controller: false,
        ..both()
    });
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad".into();
    }
    e.run(120);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
    assert!(!lock(&e.tracker.0).attached);
}

#[test]
fn test_shutdown_detaches_tracker() {
    let e = Env::new();
    e.mode.apply(&both());
    assert!(lock(&e.tracker.0).attached);
    e.mode.shutdown();
    assert!(!lock(&e.tracker.0).attached);
}

#[test]
fn test_hold_program_unknown_is_empty() {
    // Rust's `foreground_program` answers "" where the old program's raises.
    let e = Env::new();
    e.mode.apply(&both());
    e.api.s().busy = true;
    e.api.s().foreground = String::new();
    e.run(2);
    let st = e.st();
    assert_eq!(
        (st.hold.as_str(), st.hold_program.as_str()),
        (HOLD_FULLSCREEN, "")
    );
}

/// SSM-DEADLOCK (2026-12-13 freeze, verified from the dump): tracing on with Screen Saver Mode
/// ticked, a timer tick whose hold changes tells the tracer, and the tracer's Screen Saver Mode
/// snapshot provider reads the mode's hold (`hold_now`, as the UI backend's provider does).
/// The old tick called the tracer while it held the mode's lock: the provider waited on that
/// lock on the same thread, the thread never ended and the 5 s wait failed. Now the mode sends
/// its trace calls after letting go, so the snapshot reads the new hold, after its line.
#[test]
fn test_hold_change_with_tracing_on_does_not_deadlock() {
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        )),
        None,
    );
    let (to_line, to_snapshot) = (tracer.clone(), tracer.clone());
    let e = Arc::new(Env::with_trace(Some(SsmTrace {
        line: Box::new(move |text, ring, t| to_line.screen_saver(text, ring, t)),
        snapshot_changed: Box::new(move || to_snapshot.snapshot_changed(SNAPSHOT_SECTION)),
    })));
    let weak = Arc::downgrade(&e);
    tracer.register_snapshot(SNAPSHOT_SECTION, move || {
        let Some(e) = weak.upgrade() else {
            return Vec::new();
        };
        let (hold, _by) = e.mode.hold_now();
        vec![format!("SSM hold: {hold}")]
    });
    tracer.set_screen_saver(true);
    tracer.set_enabled(true);
    e.mode.apply(&both());
    let worker = Arc::clone(&e);
    let handle = crate::threads::start(
        "ssm-deadlock-test",
        move || {
            worker.api.s().locked = true;
            worker.adv(1.0);
            worker.mode.on_timer();
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "the tick called the tracer under the mode's lock (deadlock)"
    );
    let details: Vec<String> = tracer.lines().iter().map(|l| l.detail.clone()).collect();
    let at = |text: &str| details.iter().position(|d| d == text);
    let began = at("hold began: locked").expect("the hold line");
    let changed = at("State (Screen Saver Mode changed)").expect("the snapshot");
    assert!(began < changed);
    assert_eq!(
        details.get(changed + 1).map(String::as_str),
        Some("SSM hold: locked")
    );
}

/// LOCK-FIX (LOCK-AUDIT item 1), PROOF-SSM: Screen Saver Mode switched off, and the program
/// shut down, with tracing on and a hold active. The tracer half (`stop` telling the tracer
/// the snapshot changed) was already outboxed by SSM-DEADLOCK on the old code, which is why
/// this test used to pass there. What the old `stop` still did under the mode's lock was
/// `listener.stop()`: here the listener's stop reads the hold (`hold_now`, as the tracer's
/// provider does) once armed, so it waits on the lock `stop`'s own thread holds, the thread
/// never ends and the 5 s wait fails. Now `stop` defers `listener.stop()` until the lock is
/// let go, and the tracer calls go out then too. The probe is armed only just before each
/// switch-off or shutdown, so the listener's starts do not hide the stop's deadlock.
#[test]
fn test_switch_off_and_shutdown_with_a_hold_and_tracing_do_not_deadlock() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        )),
        None,
    );
    let (to_line, to_snapshot) = (tracer.clone(), tracer.clone());
    let e = Arc::new(Env::with_trace(Some(SsmTrace {
        line: Box::new(move |text, ring, t| to_line.screen_saver(text, ring, t)),
        snapshot_changed: Box::new(move || to_snapshot.snapshot_changed(SNAPSHOT_SECTION)),
    })));
    let weak = Arc::downgrade(&e);
    tracer.register_snapshot(SNAPSHOT_SECTION, move || {
        let Some(e) = weak.upgrade() else {
            return Vec::new();
        };
        let (hold, _by) = e.mode.hold_now();
        vec![format!("SSM hold: {hold}")]
    });
    tracer.set_screen_saver(true);
    tracer.set_enabled(true);
    let armed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (probe_env, probe_armed) = (Arc::downgrade(&e), Arc::clone(&armed));
    lock(&e.listener.0).probe = Some(Arc::new(move || {
        if probe_armed.load(Ordering::SeqCst) {
            if let Some(env) = probe_env.upgrade() {
                let _ = env.mode.hold_now();
            }
        }
    }));
    let done = Arc::new(AtomicUsize::new(0));
    let (worker, finished, arm) = (Arc::clone(&e), Arc::clone(&done), Arc::clone(&armed));
    let handle = crate::threads::start(
        "ssm-stop-lock-test",
        move || {
            for shut_down in [false, true] {
                worker.mode.apply(&both());
                worker.api.s().locked = true;
                worker.adv(1.0);
                worker.mode.tick();
                arm.store(true, Ordering::SeqCst);
                if shut_down {
                    worker.mode.shutdown();
                } else {
                    worker.mode.apply(&Settings::default());
                }
                arm.store(false, Ordering::SeqCst);
                worker.api.s().locked = false;
                finished.fetch_add(1, Ordering::SeqCst);
            }
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "stop stopped the listener under the mode's lock (deadlock)"
    );
    assert_eq!(done.load(Ordering::SeqCst), 2);
    let details: Vec<String> = tracer.lines().iter().map(|l| l.detail.clone()).collect();
    let count = |text: &str| details.iter().filter(|d| *d == text).count();
    assert_eq!(count("hold began: locked"), 2);
    // Each hold began and each stop with the hold active told the tracer.
    assert_eq!(count("State (Screen Saver Mode changed)"), 4);
}
