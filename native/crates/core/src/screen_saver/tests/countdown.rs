// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: countdown.

use super::*;

#[test]
fn test_off_starts_nothing() {
    let e = Env::new();
    e.mode.apply(&Settings::default());
    e.run(500);
    assert_eq!(lock(&e.listener.0).started, 0);
    assert!(!e.mode.running());
    assert_eq!(e.api.actions(), 0);
    assert!(!e.st().enabled);
}

#[test]
fn test_fires_once_per_idle_period() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    assert_eq!(lock(&e.listener.0).started, 1);
    assert!(e.mode.running());
    e.run(119);
    assert_eq!(e.api.off(), 0);
    assert!(approx(e.st().off_remaining_s, 1.0));
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.run(1000);
    assert_eq!(e.api.off(), 1);
    assert!(e.st().off_fired);
    assert!(e.api.s().started.is_empty());
}

#[test]
fn test_input_resets_the_countdown_and_fired() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(100);
    e.input();
    e.run(100);
    assert_eq!(e.api.off(), 0);
    e.run(20);
    assert_eq!(e.api.off(), 1);
    e.input();
    e.run(119);
    assert_eq!(e.api.off(), 1);
    e.run(1);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_own_input_does_not_reset() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(100);
    e.input.note_input(true, None, "", false, false);
    e.run(20);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_screen_saver_uses_windows_wait_and_path() {
    let e = Env::new();
    e.mode.apply(&on(true, 0, false, 0));
    let st = e.st();
    assert!(st.saver_wait_s == 60 && st.saver_windows_wait_s == 60 && st.saver_from_windows);
    e.run(60);
    assert_eq!(
        e.api.s().started,
        vec![r"C:\Windows\System32\Mystify.scr".to_owned()]
    );
    e.run(500);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_override_replaces_windows_wait() {
    let e = Env::new();
    e.mode.apply(&off_only(30));
    let st = e.st();
    assert!(st.off_wait_s == 30 && st.off_windows_wait_s == 120 && !st.off_from_windows);
    e.run(30);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_windows_wait_read_again_when_countdown_starts() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(10);
    e.api.s().display_wait = 40;
    e.input();
    e.run(40);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_windows_never_stops_only_that_row() {
    let e = Env::new();
    e.api.s().display_wait = 0;
    e.mode.apply(&both());
    e.run(5000);
    assert_eq!(e.api.off(), 0);
    assert_eq!(e.api.s().started.len(), 1);
    let st = e.st();
    assert_eq!(st.off_problem, PROBLEM_WINDOWS_NEVER);
    assert!(st.saver_problem.is_empty() && st.problem.is_empty());
}

#[test]
fn test_no_screen_saver_stops_only_that_row_even_with_a_typed_time() {
    let e = Env::new();
    e.api.s().path.clear();
    e.mode.apply(&on(true, 10, true, 0));
    e.run(500);
    assert!(e.api.s().started.is_empty());
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().saver_problem, PROBLEM_NO_SCREEN_SAVER);
}

#[test]
fn test_not_listening_does_nothing() {
    let e = Env::new();
    lock(&e.listener.0).fail = true;
    e.mode.apply(&both());
    e.run(500);
    assert_eq!(e.api.actions(), 0);
    assert_eq!(e.st().problem, PROBLEM_NOT_LISTENING);
    assert!(!e.st().listening);
}

#[test]
fn test_switching_off_stops_the_clock() {
    let e = Env::new();
    e.mode.apply(&both());
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 1);
    e.run(500);
    assert_eq!(e.api.actions(), 0);
}

#[test]
fn test_no_second_screen_saver_while_one_runs() {
    let e = Env::new();
    e.api.s().saver_running = true;
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    assert!(e.api.s().started.is_empty());
    assert!(e.st().saver_fired);
    assert!(e.has("screen saver already running: not started again"));
}

#[test]
fn test_listener_may_call_back_into_the_mode() {
    let e = Arc::new(wake_env());
    let weak = Arc::downgrade(&e);
    e.mode
        .set_press_listener(Some(Arc::new(move |id: &str, _kind: &str| {
            if let Some(env) = weak.upgrade() {
                env.mode.set_wake_devices(&[id.to_owned()]);
            }
        })));
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.mode.drain();
    e.mode.apply(&both());
    e.run(60);
    assert!(!e.api.s().started.is_empty());
}

#[test]
fn test_both_timers_fire_in_order_once_per_idle_period() {
    let e = Env::new();
    e.mode.apply(&both());
    let st = e.st();
    assert!(approx(st.saver_remaining_s, 60.0) && approx(st.off_remaining_s, 120.0));
    e.run(59);
    assert_eq!(e.api.actions(), 0);
    e.run(1);
    assert!(e.api.s().started == vec![PATH.to_owned()] && e.api.off() == 0);
    let st = e.st();
    assert!(st.saver_fired && !st.off_fired);
    assert!(st.saver_remaining_s == 0.0 && approx(st.off_remaining_s, 60.0));
    e.run(59);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.run(1000);
    assert!(e.api.started() == 1 && e.api.off() == 1);
    let st = e.st();
    assert!(st.saver_fired && st.off_fired);
    e.input();
    e.run(60);
    assert!(e.api.started() == 2 && e.api.off() == 1);
    e.run(60);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_each_timer_has_its_own_typed_or_windows_wait() {
    let e = Env::new();
    e.mode.apply(&on(true, 10, true, 0));
    let st = e.st();
    assert_eq!(
        (
            st.saver_wait_s,
            st.saver_windows_wait_s,
            st.saver_from_windows
        ),
        (10, 60, false)
    );
    assert_eq!(
        (st.off_wait_s, st.off_windows_wait_s, st.off_from_windows),
        (120, 120, true)
    );
    e.run(10);
    assert_eq!(e.api.started(), 1);
    // Windows' screen saver wait changes: only the typed row ignores it.
    {
        let mut s = e.api.s();
        s.saver_wait = 600;
        s.display_wait = 30;
    }
    e.input();
    e.run(1);
    let st = e.st();
    assert_eq!((st.saver_wait_s, st.saver_windows_wait_s), (10, 600));
    assert_eq!((st.off_wait_s, st.off_windows_wait_s), (30, 30));
    // Cleared: Windows' time again.
    e.mode.apply(&on(true, 0, true, 5));
    let st = e.st();
    assert!(st.saver_wait_s == 600 && st.saver_from_windows);
    assert!(st.off_wait_s == 5 && !st.off_from_windows);
}

#[test]
fn test_windows_never_on_the_screen_saver_row() {
    let e = Env::new();
    e.api.s().saver_wait = 0;
    e.mode.apply(&both());
    e.run(200);
    assert!(e.api.s().started.is_empty() && e.api.off() == 1);
    assert_eq!(e.st().saver_problem, PROBLEM_WINDOWS_NEVER);
    e.mode.apply(&on(true, 15, true, 0)); // a typed time fixes it
    assert_eq!(e.st().saver_problem, "");
}

#[test]
fn test_a_switched_off_timer_never_fires() {
    let e = Env::new();
    e.mode.apply(&on(false, 0, true, 0));
    e.run(500);
    assert!(e.api.s().started.is_empty() && e.api.off() == 1);
    assert_eq!(e.st().saver_remaining_s, 0.0);
    e.mode.apply(&on(true, 0, false, 0));
    e.input();
    e.run(500);
    assert!(e.api.started() == 1 && e.api.off() == 1);
    assert_eq!(e.st().off_remaining_s, 0.0);
}

#[test]
fn test_timer_rearms_while_on_and_stops_when_off() {
    let e = Env::new();
    let timers = Arc::new(FakeMainTimer::default());
    e.mode.set_main_timer(Some(timers.clone()));
    e.mode.apply(&both());
    assert_eq!(*lock(&timers.armed), vec![TICK_S]);
    e.adv(1.0);
    e.mode.on_timer();
    assert_eq!(lock(&timers.armed).len(), 2);
    e.mode.apply(&Settings::default());
    assert_eq!(*lock(&timers.cancelled), 1);
    e.mode.on_timer();
    assert_eq!(lock(&timers.armed).len(), 2);
}

#[test]
fn test_a_failing_screen_saver_check_falls_back_to_the_window_in_front() {
    // Rust's `screen_saver_running` answers false where the old program's raises.
    let e = Env::new();
    e.api.s().saver_running = false;
    e.mode.apply(&enabled());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(200);
    assert_eq!(e.api.off(), 0);
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
}
