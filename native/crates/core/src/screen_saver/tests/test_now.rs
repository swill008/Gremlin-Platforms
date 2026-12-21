// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: test_now.

use super::*;

#[test]
fn test_ssm2_test_now_counts_down_then_runs_the_sequence() {
    let e = Env::new();
    let dev = devices(&e, 1, None);
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.start_test(5.0);
    assert!(e.has("Test now: starting in 5 s"));
    assert_eq!(e.mode.test_remaining(), 5);
    e.run(4);
    assert_eq!((e.mode.test_remaining(), *lock(&dev.starts)), (1, 0));
    e.run(1);
    assert_eq!(e.mode.test_remaining(), 0);
    assert!(e.has("Test now: sequence started"));
    assert_eq!((*lock(&dev.starts), e.api.off()), (1, 0));
    *lock(&dev.busy) = false;
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    assert!(e.api.s().started.is_empty());
    e.run(30);
    assert_eq!(e.api.off(), 1);
    e.device(0x1001, "mouse");
    e.run(1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_ssm2_press_during_the_countdown_cancels() {
    for (kind, press, wheel) in [
        ("keyboard", true, false),
        ("mouse", true, false),
        ("mouse", false, true),
    ] {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.mode.start_test(5.0);
        e.run(2);
        e.input.note_input(false, Some(0x1001), kind, press, wheel);
        e.run(1);
        assert!(e.has("Test now: cancelled") && e.mode.test_remaining() == 0);
        e.run(10);
        assert_eq!(e.api.off(), 0);
    }
}

#[test]
fn test_ssm2_movement_or_program_input_does_not_cancel() {
    let cases: [(Option<u64>, &str, bool, bool); 4] = [
        (Some(0x1001), "mouse", false, false),
        (Some(0x1001), "keyboard", false, false),
        (None, "keyboard", true, false),
        (None, "mouse", false, true),
    ];
    for (source, kind, press, wheel) in cases {
        let e = Env::new();
        let dev = devices(&e, 1, None);
        e.mode.apply(&on(true, 3600, true, 7200));
        e.mode.start_test(5.0);
        e.run(2);
        e.input.note_input(false, source, kind, press, wheel);
        e.run(1);
        assert!(!e.has("Test now: cancelled") && e.mode.test_remaining() == 2);
        e.run(2);
        assert!(e.has("Test now: sequence started") && *lock(&dev.starts) == 1);
    }
}

#[test]
fn test_ssm2_cancel_test() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.mode.start_test(5.0);
    e.mode.cancel_test();
    assert!(e.has("Test now: cancelled") && e.mode.test_remaining() == 0);
    e.run(10);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_ssm2_turn_off_now_is_immediate() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.run(5);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_s40_timers_still_wake_on_movement() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(120);
    e.adv(0.5);
    e.device(0x1001, "mouse");
    e.mode.tick();
    assert!(!e.st().keeping_off);
}

#[test]
fn test_s40_movement_during_the_device_wait_does_not_cancel() {
    for (source, kind, press, wheel) in NOT_PRESSES {
        let e = Env::new();
        let dev = turn_off_waiting(&e);
        e.adv(0.05);
        e.note(source, kind, press, wheel); // right after the menu click
        assert_eq!(e.mode.on_power_wait_timer(), Some(DEVICES_POLL_S));
        e.run(1);
        dev.set_busy(false);
        assert_eq!(e.mode.on_power_wait_timer(), None);
        assert!(e.api.off() == 1 && e.st().keeping_off);
    }
}

#[test]
fn test_s40_press_during_the_device_wait_cancels() {
    for (kind, press, wheel) in PRESSES {
        let e = Env::new();
        let dev = turn_off_waiting(&e);
        e.adv(0.05);
        e.note(Some(0x1001), kind, press, wheel);
        assert_eq!(e.mode.on_power_wait_timer(), None);
        e.run(1);
        dev.set_busy(false);
        e.run(5);
        assert!(e.api.off() == 0 && !e.st().keeping_off);
    }
}

#[test]
fn test_s40_movement_within_2_s_after_power_off_does_not_wake() {
    for (source, kind, press, wheel) in NOT_PRESSES {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.run(2);
        e.mode.turn_off_now();
        assert_eq!(e.api.off(), 1);
        e.adv(1.5);
        e.note(source, kind, press, wheel);
        e.mode.tick();
        assert!(e.st().keeping_off);
        e.adv(0.2);
        e.mode.on_display_state(true); // Windows woke them: keep off still re-sends
        assert_eq!(e.api.off(), 2);
        e.run(10);
        assert!(e.st().keeping_off); // the in-time movement never wakes later
        e.note(source, kind, press, wheel); // after the 2 s
        e.run(1);
        assert!(!e.st().keeping_off);
    }
}

#[test]
fn test_s40_press_within_2_s_after_power_off_wakes() {
    for (kind, press, wheel) in PRESSES {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.run(2);
        e.mode.turn_off_now();
        e.adv(0.5);
        e.note(Some(0x1001), kind, press, wheel);
        e.mode.tick();
        assert!(!e.st().keeping_off);
    }
}

#[test]
fn test_s40_timer_device_wait_still_cancelled_by_movement() {
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(dev.starts() == 1 && e.api.off() == 0);
    e.adv(0.05);
    e.note(Some(0x1001), "mouse", false, false);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    dev.set_busy(false);
    e.run(1);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_s40_test_now_still_wakes_on_movement_after_power_off() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.mode.start_test(1.0);
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.adv(0.5);
    e.note(Some(0x1001), "mouse", false, false);
    e.mode.tick();
    assert!(!e.st().keeping_off);
}

#[test]
fn test_s40_quiet_time_ends_with_the_next_wake() {
    let e = Env::new();
    e.mode.apply(&off_only(60));
    e.run(2);
    e.mode.turn_off_now();
    e.run(5);
    e.note(Some(0x1001), "mouse", false, false);
    e.run(1);
    assert!(!e.st().keeping_off);
    e.run(60); // the timer's own power-off: movement wakes at once again
    assert!(e.api.off() == 2 && e.st().keeping_off);
    e.adv(0.5);
    e.note(Some(0x1001), "mouse", false, false);
    e.mode.tick();
    assert!(!e.st().keeping_off);
}
