// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: keeping_off.

use super::*;

#[test]
fn test_keep_off_answers_display_on_with_one_power_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.on_display_state(false);
    e.adv(1.5);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
    assert_eq!(e.st().wakes, 1);
    e.mode.on_display_state(false);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 3);
    let st = e.st();
    assert!(st.wakes == 2 && st.keeping_off);
}

#[test]
fn test_keep_off_respects_the_gap_and_retries_after_it() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.1);
    e.mode.on_display_state(true);
    assert_eq!((e.api.off(), e.st().wakes), (1, 0));
    e.adv(0.8);
    e.mode.tick();
    assert_eq!((e.api.off(), e.st().wakes), (2, 1));
    e.adv(1.0);
    e.mode.tick();
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_held_back_resend_goes_out_from_the_timer_without_a_tick() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    let armed = lock(&e.listener.0).armed.clone();
    assert!(armed.len() == 1 && approx(armed[0], 0.8));
    e.adv(0.1);
    e.mode.on_display_state(true);
    assert_eq!(lock(&e.listener.0).armed.len(), 1);
    assert!(approx(e.mode.on_retry_timer().unwrap(), 0.7));
    assert_eq!(e.api.off(), 1);
    e.adv(0.7);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!((e.api.off(), e.st().wakes), (2, 1));
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_timer_resend_dropped_on_input_or_display_off() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.input();
    e.adv(0.9);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!((e.api.off(), e.st().wakes), (1, 0));
}

#[test]
fn test_timer_resend_trace_carries_the_send_time() {
    let e = Env::new();
    keep_off(&e);
    let t0 = e.clock.now();
    e.adv(0.2);
    let waited_at = e.clock.now();
    e.mode.on_display_state(true);
    e.adv(0.8);
    let sent_at = e.clock.now();
    e.mode.on_retry_timer();
    e.adv(29.0);
    lock(&e.lines).clear();
    e.mode.tick();
    let lines = lock(&e.lines).clone();
    let sent: Vec<_> = lines
        .iter()
        .filter(|(l, _)| l.contains("power off sent again (#1)"))
        .map(|(_, t)| *t)
        .collect();
    let waited: Vec<_> = lines
        .iter()
        .filter(|(l, _)| l.contains("sent again when the gap ends"))
        .map(|(_, t)| *t)
        .collect();
    assert_eq!(sent, vec![Some(sent_at)]);
    assert_eq!(waited, vec![Some(waited_at)]);
    assert!(t0 < waited_at);
    assert!(lines.iter().any(|(l, _)| l
        .contains(": no input seen before it; no vJoy/Xbox write yet")
        || l.contains("last input input sent by a program")));
}

#[test]
fn test_keep_off_stops_on_input() {
    let e = Env::new();
    keep_off(&e);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
    e.device(0x1001, "keyboard");
    e.adv(2.0);
    e.mode.on_display_state(true); // a person woke it: stays on
    assert_eq!(e.api.off(), 2);
    e.run(1);
    let st = e.st();
    assert!(!st.keeping_off && st.wakes == 1);
    assert!(e.has("keep off ended: keyboard or mouse input; 1 wakes"));
    e.adv(5.0);
    e.mode.on_display_state(true);
    e.run(5);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_ignores_gremlins_own_input() {
    let e = Env::new();
    keep_off(&e);
    for _ in 0..10 {
        e.input.note_input(true, None, "", false, false);
    }
    e.run(2);
    assert!(e.st().keeping_off);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_stops_when_switched_off_or_power_off_row_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&Settings::default());
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&on(true, 0, false, 0));
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_screen_saver_alone_does_not_keep_off() {
    let e = Env::new();
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert!(e.api.off() == 0 && !e.st().keeping_off);
}

#[test]
fn test_timer_power_off_also_respects_the_gap() {
    let e = Env::new();
    e.mode.apply(&off_only(5));
    e.run(4);
    // A re-send moments before the wait ends.
    lock(&e.mode.inner).last_power_off = e.clock.monotonic().as_secs_f64() + 0.5;
    e.run(1);
    assert!(e.api.off() == 0 && !e.st().off_fired);
    e.run(1);
    assert!(e.api.off() == 1 && e.st().off_fired);
}

#[test]
fn test_ssm2_last_away_filled_when_input_ends_keep_off() {
    let e = Env::new();
    let dev = devices(&e, 2, None);
    e.mode.apply(&off_only(0));
    assert!(e.st().last_away.is_none());
    e.run(120);
    *lock(&dev.busy) = false;
    e.run(1);
    e.adv(1.5);
    e.mode.on_display_state(true);
    e.run(60);
    e.device(0x1001, "mouse");
    e.run(1);
    let away = e.st().last_away.unwrap();
    assert!(away.wakes == 1 && away.devices_off == 0);
    assert!((61.0..=63.0).contains(&away.off_s));
    assert!(away.end >= away.start && approx(away.start, 5121.0));
    *lock(&dev.counts) = (2, 1);
    let away = e.st().last_away.unwrap(); // counts read at each status
    assert_eq!((away.devices_off, away.devices_back), (2, 1));
    e.mode.apply(&Settings::default());
    assert_eq!(e.st().last_away.unwrap().devices_off, 2);
}

#[test]
fn test_display_on_without_keep_off_does_nothing() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(10);
    e.mode.on_display_state(true);
    e.mode.on_display_state(false);
    e.mode.on_display_state(true);
    e.run(1);
    assert_eq!(e.api.off(), 0);
    let st = e.st();
    assert!(!st.keeping_off && st.wakes == 0);
}

#[test]
fn test_timer_resend_is_at_most_once_a_second() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.8);
    e.mode.on_retry_timer();
    assert_eq!(e.api.off(), 2);
    e.adv(0.3); // another report 0.3 s after the re-send: held back again
    e.mode.on_display_state(true);
    assert!(e.api.off() == 2 && lock(&e.listener.0).armed.len() == 2);
    e.adv(0.7);
    e.mode.on_retry_timer();
    assert!(e.api.off() == 3 && e.st().wakes == 2);
}

#[test]
fn test_window_proc_timer_kills_it_and_sends() {
    // The window procedure itself is the listener thread's (OS); what it calls is the
    // mode's retry timer, which sends once the gap has ended.
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.8);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_retry_dropped_when_windows_reports_off() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.1);
    e.mode.on_display_state(false); // went off by itself
    e.run(3);
    assert!(e.api.off() == 1 && e.st().wakes == 0);
}

#[test]
fn test_power_off_is_logged() {
    let e = Env::new();
    keep_off(&e);
    assert!(logged("displays powered off"));
}

#[test]
fn test_trace_each_resend_and_the_end() {
    let e = Env::new();
    keep_off(&e);
    assert!(e.has("keep off started"));
    e.clear();
    e.adv(0.3);
    e.mode.on_display_state(true); // inside the gap
    assert!(e.lines().is_empty()); // nothing traced on the listener thread
    e.run(1);
    assert!(e.has("sent again when the gap ends"));
    assert!(e.has("power off sent again (#1)"));
    e.adv(1.5);
    e.mode.on_display_state(true);
    e.run(1);
    assert!(e.has("power off sent again (#2)"));
    e.input();
    e.run(1);
    assert!(e.has("keep off ended: keyboard or mouse input; 2 wakes"));
}

#[test]
fn test_failed_resend_is_logged() {
    let e = Env::new();
    keep_off(&e);
    e.api.s().off_error = Some("no window".into());
    e.adv(2.0);
    e.mode.on_display_state(true);
    e.run(1);
    assert!(e.has("keep off: power off #1 failed"));
    assert!(logged("keep off power off #1 failed (no window)"));
}

#[test]
fn test_notify_failure_is_reported() {
    let e = Env::new();
    lock(&e.listener.0).notify =
        "display state notification not registered (Windows error 5)".into();
    e.mode.apply(&both());
    assert!(logged("the displays can't be kept off"));
    assert!(e.has("Windows error 5"));
}

#[test]
fn test_keep_off_stops_when_switched_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&Settings::default());
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_keep_off_stops_when_power_off_row_switched_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&on(true, 0, false, 0));
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}
