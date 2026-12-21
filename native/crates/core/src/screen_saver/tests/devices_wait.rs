// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: devices_wait.

use super::*;

#[test]
fn test_s21_power_off_waits_until_the_devices_are_done() {
    let e = Env::new();
    let dev = devices(&e, 2, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!((*lock(&dev.starts), e.api.off()), (1, 0));
    assert!(e.has("switching devices off first (2)"));
    assert!(!e.st().keeping_off && e.st().waiting_for_devices);
    e.run(5);
    assert_eq!(e.api.off(), 0);
    *lock(&dev.busy) = false;
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    assert!(e.has("devices switched off in "));
    let lines: Vec<String> = lock(&e.lines).iter().map(|(l, _)| l.clone()).collect();
    let first = lines
        .iter()
        .position(|l| l == "switching devices off first (2)")
        .unwrap();
    let sent = lines
        .iter()
        .position(|l| l == "action fired: power off displays: sent")
        .unwrap();
    assert!(first < sent);
    e.run(30);
    assert_eq!((e.api.off(), *lock(&dev.starts)), (1, 1));
}

#[test]
fn test_s21_power_off_sent_after_ten_seconds_when_never_done() {
    let e = Env::new();
    devices(&e, 1, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.run(9);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    assert!(e.has("devices still being switched off after 10 s: power off sent"));
}

#[test]
fn test_ssm2_devices_wait_setting_is_the_limit_and_clamped() {
    let e = Env::new();
    devices(&e, 1, None);
    e.mode.apply(&Settings {
        devices_wait_s: 3,
        ..off_only(0)
    });
    e.run(122);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.mode.apply(&Settings {
        devices_wait_s: 0,
        ..off_only(0)
    });
    assert_eq!(e.mode.settings().devices_wait_s, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 999,
        ..off_only(0)
    });
    assert_eq!(e.mode.settings().devices_wait_s, 60);
    assert_eq!(Settings::default().devices_wait_s, 10);
}

#[test]
fn test_s21_input_during_the_wait_cancels_the_power_off() {
    let e = Env::new();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let dev = devices(&e, 1, Some(calls.clone()));
    e.mode.apply(&off_only(0));
    e.run(120);
    e.device(0x1001, "keyboard");
    e.run(1);
    assert_eq!(*lock(&calls), vec!["after"]);
    *lock(&dev.busy) = false;
    e.run(15);
    assert!(e.api.off() == 0 && !e.st().keeping_off);
}

#[test]
fn test_after_input_once_at_the_input_that_ends_keep_off() {
    let e = Env::new();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let dev = devices(&e, 1, Some(calls.clone()));
    *lock(&dev.busy) = false;
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    e.input.note_input(true, None, "", false, false); // Gremlin's own: nothing
    e.run(3);
    assert!(lock(&calls).is_empty());
    e.device(0x1001, "mouse");
    e.run(3);
    e.device(0x1001, "mouse");
    e.run(3);
    assert_eq!(*lock(&calls), vec!["after"]);
}

#[test]
fn test_before_power_off_runs_just_before_the_first_power_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(119);
    assert!(calls_of(&calls).is_empty());
    e.run(1);
    // Called with no power-off sent yet; the power-off follows at once.
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_before_power_off_once_per_idle_period_not_for_resends() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    for _ in 0..3 {
        e.adv(1.5);
        e.mode.on_display_state(true);
    }
    e.adv(0.2);
    e.mode.on_display_state(true); // inside the gap: retried by the tick
    e.run(5);
    assert_eq!(e.api.off(), 5);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    e.note(Some(KB1), "mouse", false, false);
    e.run(120);
    assert_eq!(calls_of(&calls), vec!["before:0", "after:5", "before:5"]);
}

#[test]
fn test_after_input_not_for_gremlins_own_input() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    for _ in 0..10 {
        e.input.note_input(true, None, "", false, false);
        e.run(1);
    }
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert!(e.st().keeping_off);
}

#[test]
fn test_hooks_not_called_without_the_power_off_timer() {
    let e = Env::new();
    let calls = hooks(&e);
    // Input before the wait, the screen saver alone, then the mode off.
    e.mode.apply(&off_only(0));
    e.run(60);
    e.note(Some(KB1), "mouse", false, false);
    e.run(60);
    e.mode.apply(&on(true, 0, false, 0));
    e.run(200);
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(e.api.started(), 1);
    e.mode.apply(&Settings::default());
    e.run(500);
    e.mode.tick();
    assert!(calls_of(&calls).is_empty() && e.api.off() == 0);
}

#[test]
fn test_hooks_not_called_while_the_mode_is_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.mode.apply(&Settings::default());
    e.note(Some(KB1), "mouse", false, false);
    e.run(300);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
}

#[test]
fn test_hook_held_back_by_the_gap_runs_with_the_power_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(5));
    e.run(4);
    lock(&e.mode.inner).last_power_off = e.clock.monotonic().as_secs_f64() + 0.5;
    e.run(1);
    assert!(calls_of(&calls).is_empty() && e.api.off() == 0);
    e.run(1);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_none_hooks_are_fine() {
    let e = Env::new();
    e.mode.set_device_hooks(None, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    e.run(120);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_hooks_are_traced() {
    let e = Env::new();
    hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    let lines = e.lines();
    let hook_lines: Vec<&String> = lines.iter().filter(|x| x.contains("device hook")).collect();
    assert_eq!(
        hook_lines,
        vec!["device hook: before power off", "device hook: after input"]
    );
    let hook = lines
        .iter()
        .position(|l| l == "device hook: before power off")
        .unwrap();
    let sent = lines
        .iter()
        .position(|l| l == "action fired: power off displays: sent")
        .unwrap();
    assert!(hook < sent);
}

#[test]
fn test_s21_nothing_to_wait_for_powers_off_at_once() {
    let e = Env::new();
    e.mode.set_device_hooks(before(|| None), None); // no devices / no helper
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    let done = multi(&e, 1);
    done.set_busy(false); // already done when asked
    e.note(Some(KB1), "keyboard", false, false);
    e.run(120);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_unticked_input_does_not_end_keep_off_or_call_after_input() {
    let e = wake_env();
    let calls = hooks(&e);
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.device(MOUSE, "mouse");
    e.run(2);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert!(e.st().keeping_off);
    e.device(KB, "keyboard");
    e.run(1);
    assert_eq!(calls_of(&calls), vec!["before:0", "after:1"]);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_ssm2_devices_wait_is_clamped_and_defaults_to_10() {
    let e = Env::new();
    assert_eq!(Settings::default().devices_wait_s, 10);
    e.mode.apply(&Settings {
        devices_wait_s: 0,
        ..Settings::default()
    });
    assert_eq!(e.mode.settings().devices_wait_s, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 500,
        ..Settings::default()
    });
    assert_eq!(e.mode.settings().devices_wait_s, 60);
}

#[test]
fn test_ssm2_devices_wait_setting_is_the_limit() {
    let e = Env::new();
    multi(&e, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 3,
        ..off_only(0)
    });
    e.run(120);
    assert!(e.st().waiting_for_devices);
    e.run(2);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert!(e.api.off() == 1 && !e.st().waiting_for_devices);
    assert!(e.has("devices still being switched off after 3 s: power off sent"));
}

#[test]
fn test_ssm2_listener_poll_sends_the_power_off_without_a_tick() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(!lock(&e.listener.0).polls.is_empty() && e.api.off() == 0);
    // Still busy: the poll asks for more time.
    e.adv(0.1);
    assert!(e.mode.on_power_wait_timer().is_some());
    dev.set_busy(false);
    e.adv(0.1);
    assert_eq!(e.mode.on_power_wait_timer(), None); // no tick in between
    assert!(e.api.off() == 1 && e.st().keeping_off);
    // Its trace lines wait for the main thread.
    assert!(!e.has("devices switched off in "));
    e.mode.tick();
    assert!(e.has("devices switched off in "));
    e.run(3);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_ssm2_listener_poll_sends_at_the_limit() {
    let e = Env::new();
    multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.adv(10.0);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_ssm2_listener_poll_never_sends_after_input() {
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    dev.set_busy(false);
    e.adv(0.1);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_ssm2_window_proc_poll_timer_kills_it_and_polls() {
    // The window procedure is the listener thread's; it calls the mode's poll timer.
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    dev.set_busy(false);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_s38_counts_are_read_at_each_status() {
    for mode_off in [false, true] {
        let e = Arc::new(Env::new());
        let dev = multi(&e, 3);
        e.mode.apply(&off_only(0));
        away_and_back(&e, &dev);
        if mode_off {
            e.mode.apply(&Settings::default()); // status() is the off status
        }
        let record = dev.record(0);
        lock_probe(&e, &dev); // counts() must run with the mode's lock free
        assert_eq!(device_counts(&e), (0, 0));
        lock(&record).0 = 2;
        assert_eq!(device_counts(&e), (2, 0));
        lock(&record).1 = 1;
        assert_eq!(device_counts(&e), (2, 1));
        lock(&record).1 = 2;
        assert_eq!(device_counts(&e), (2, 2));
    }
}

#[test]
fn test_s38_the_next_power_off_leaves_last_away_until_it_ends() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    away_and_back(&e, &dev);
    *lock(&dev.record(0)) = (2, 1);
    dev.set_busy(true);
    e.run(125); // the next one is switching devices off
    assert!(lock(&dev.records).len() == 2 && e.st().waiting_for_devices);
    lock(&dev.record(1)).0 = 1;
    assert_eq!(device_counts(&e), (2, 1));
    // Cancelled by input: still the time before.
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(device_counts(&e), (2, 1));
    dev.set_busy(false);
    e.run(125);
    assert!(e.st().keeping_off && lock(&dev.records).len() == 3);
    lock(&dev.record(2)).0 = 1;
    assert_eq!(device_counts(&e), (2, 1));
    lock(&dev.record(0)).1 = 2; // plugged in later: still counts in its own time
    assert_eq!(device_counts(&e), (2, 2));
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(device_counts(&e), (1, 0));
    // Ended by the mode instead: nothing changes.
    e.run(125);
    assert!(e.st().keeping_off);
    e.mode.apply(&Settings::default());
    assert_eq!(device_counts(&e), (1, 0));
}

#[test]
fn test_s38_no_record_counts_nothing() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    away_and_back(&e, &dev);
    lock(&dev.record(0)).0 = 2;
    e.mode.set_device_hooks(before(|| None), None); // no devices / no helper
    away_and_back(&e, &dev);
    assert_eq!(device_counts(&e), (0, 0));
}

#[test]
fn test_s38_a_repeated_power_off_without_devices_keeps_the_record() {
    let e = Env::new();
    let dev = multi(&e, 2);
    dev.set_busy(false);
    e.mode.apply(&off_only(0));
    e.run(125);
    lock(&dev.record(0)).0 = 2;
    e.mode.set_device_hooks(before(|| None), None);
    e.mode.turn_off_now(); // within the same time away
    e.run(5);
    e.note(Some(KB1), "keyboard", true, false);
    e.run(1);
    assert_eq!(device_counts(&e), (2, 0));
}

#[test]
fn test_hook_exceptions_are_logged_and_the_power_off_still_sent() {
    // Rust hooks can't raise: a panicking hook is the same outcome (logged, power-off sent).
    let e = Env::new();
    let before: BeforePowerOff = Box::new(|| panic!("helper gone (before power off)"));
    let after: AfterInput = Box::new(|| panic!("helper gone (after input)"));
    e.mode.set_device_hooks(Some(before), Some(after));
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.device(0x1001, "keyboard");
    e.run(1);
    assert!(!e.st().keeping_off);
    assert!(logged(
        "Screen Saver Mode: device hook before power off failed"
    ));
    assert!(logged("Screen Saver Mode: device hook after input failed"));
    assert!(e.has("device hook before power off failed (see the log)"));
    assert!(e.has("device hook after input failed (see the log)"));
}

#[test]
fn test_s38_a_raising_record_is_logged() {
    let e = Env::new();
    let record = Arc::new(Raising {
        busy_panics: Mutex::new(false),
        counts_panics: Mutex::new(false),
    });
    let r = record.clone();
    let hook: BeforePowerOff = Box::new(move || Some(r.clone() as Arc<dyn PowerOffWait>));
    e.mode.set_device_hooks(Some(hook), None);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 0); // busy
    *lock(&record.busy_panics) = true;
    e.run(1);
    assert_eq!(e.api.off(), 1); // a panicking busy() is not busy
    e.device(0x1001, "mouse");
    e.run(1);
    *lock(&record.counts_panics) = true;
    assert_eq!(device_counts(&e), (0, 0));
    assert!(logged("Screen Saver Mode: device wait probe failed"));
    assert!(logged("Screen Saver Mode: device counts could not be read"));
}
