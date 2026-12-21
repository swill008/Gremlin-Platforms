// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: status_trace.

use super::*;

#[test]
fn test_status_idle_times() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(42);
    let st = e.st();
    assert!(approx(st.idle_s, 42.0) && approx(st.windows_idle_s, 0.5));
}

#[test]
fn test_status_off_shows_both_windows_times_and_reads_at_most_once_a_second() {
    let e = Env::new();
    let st = e.st();
    assert!(!st.enabled && st.saver_wait_s == 60 && st.off_wait_s == 120);
    let reads = e.api.s().wait_reads;
    e.st();
    e.st();
    assert_eq!(e.api.s().wait_reads, reads);
    e.adv(1.0);
    e.st();
    assert_eq!(e.api.s().wait_reads, reads + 1);
}

#[test]
fn test_last_reset_by_device_kind_and_program_rate() {
    let e = Env::new();
    e.api
        .s()
        .names
        .insert(0x1001, "G502 HERO Gaming Mouse".into());
    e.mode.apply(&both());
    e.device(0x1001, "mouse");
    e.run(3);
    let st = e.st();
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("G502 HERO Gaming Mouse", "mouse")
    );
    assert!(approx(st.last_reset_age_s, 3.0));
    for _ in 0..5 {
        e.input();
        e.adv(1.0);
    }
    e.mode.tick();
    let st = e.st();
    assert_eq!(
        (st.last_reset_kind.as_str(), st.program_input_per_min),
        ("program", 5)
    );
    e.run(61);
    assert_eq!(e.st().program_input_per_min, 0);
}

#[test]
fn test_device_name_looked_up_once_per_handle() {
    let e = Env::new();
    e.api.s().names.insert(7, "Keyboard".into());
    e.mode.apply(&both());
    for _ in 0..5 {
        e.device(7, "keyboard");
        e.run(1);
    }
    assert_eq!(e.api.s().name_calls, vec![7]);
}

#[test]
fn test_restart_line_names_same_mouse_as_last_traced() {
    let e = Env::new();
    e.api.s().names.insert(0x1001, "Mouse".into());
    e.mode.apply(&off_only(5));
    e.device(0x1001, "mouse");
    e.run(6);
    assert_eq!(e.api.off(), 1);
    e.device(0x1001, "mouse");
    e.run(1);
    assert!(e.has("input after action: countdown restarts (by Mouse (mouse))"));
    e.run(5);
    e.input();
    e.run(1);
    assert!(e.has("input after action: countdown restarts (by input sent by a program)"));
}

#[test]
fn test_status_json_has_pythons_fields() {
    let e = Env::new();
    let keys: Vec<String> = match e.st().to_json() {
        Value::Object(map) => map.keys().cloned().collect(),
        _ => Vec::new(),
    };
    // dataclasses.asdict(Status()) in the old screen saver mode module, in order.
    let want = [
        "enabled",
        "listening",
        "idle_s",
        "windows_idle_s",
        "saver_wait_s",
        "saver_windows_wait_s",
        "saver_from_windows",
        "saver_fired",
        "saver_remaining_s",
        "saver_problem",
        "off_wait_s",
        "off_windows_wait_s",
        "off_from_windows",
        "off_fired",
        "off_remaining_s",
        "off_problem",
        "keeping_off",
        "wakes",
        "wake_count",
        "waiting_for_devices",
        "last_away",
        "hold",
        "hold_program",
        "hold_device",
        "problem",
        "last_reset_by",
        "last_reset_kind",
        "last_reset_age_s",
        "program_input_per_min",
    ];
    assert_eq!(keys, want);
    keep_off(&e);
    let v = e.st().to_json();
    assert_eq!(v["keeping_off"], Value::Bool(true));
    assert_eq!(v["off_wait_s"], json!(120));
    assert_eq!(v["last_away"], Value::Null);
}

#[test]
fn test_age_and_wait_texts() {
    assert_eq!(age_text(0.84), "0.8 s");
    assert_eq!(age_text(14.9), "14 s");
    assert_eq!(age_text(150.0), "2 min"); // round half to even, as Python
    assert_eq!(age_text(7500.0), "2 h 5 min");
    assert_eq!(wait_text(0), "none");
    assert_eq!(minutes_text(90), "90 s");
    assert_eq!(fmt_g(5.0), "5");
    assert_eq!(fmt_g(2.5), "2.5");
}

#[test]
fn test_status_off_shows_windows_wait() {
    let e = Env::new();
    // Before any apply and before the first tick: Windows' 120 s, not "never".
    let st = e.st();
    assert!(!st.enabled);
    assert!(st.off_windows_wait_s == 120 && st.off_wait_s == 120);
    assert!(st.off_from_windows);
    e.mode.apply(&Settings {
        enabled: false,
        power_off_wait_s: 45,
        ..Settings::default()
    });
    let st = e.st();
    assert!(st.off_windows_wait_s == 120 && st.off_wait_s == 45);
    assert!(!st.off_from_windows);
    assert!(st.saver_windows_wait_s == 60 && st.saver_wait_s == 60);
    assert!(st.saver_from_windows);
}

#[test]
fn test_status_off_shows_both_windows_times_and_row_problems() {
    let e = Env::new();
    let st = e.st();
    assert_eq!((st.saver_windows_wait_s, st.off_windows_wait_s), (60, 120));
    e.mode.apply(&Settings {
        enabled: false,
        screen_saver_wait_s: 30,
        ..Settings::default()
    });
    let st = e.st();
    assert_eq!((st.saver_wait_s, st.saver_windows_wait_s), (30, 60));
    assert!(!st.saver_from_windows && st.off_from_windows);
    assert!(st.saver_problem.is_empty() && st.off_problem.is_empty());
    {
        let mut s = e.api.s();
        s.path.clear();
        s.display_wait = 0;
    }
    e.mode.apply(&Settings::default());
    let st = e.st();
    assert_eq!(st.saver_problem, PROBLEM_NO_SCREEN_SAVER);
    assert_eq!(st.off_problem, PROBLEM_WINDOWS_NEVER);
    assert!(st.saver_windows_wait_s == 0 && st.off_windows_wait_s == 0);
}

#[test]
fn test_status_off_after_switching_off() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(5);
    e.mode.apply(&Settings::default());
    let st = e.st();
    assert!(!st.enabled && st.off_windows_wait_s == 120);
    assert_eq!(st.saver_windows_wait_s, 60);
}

#[test]
fn test_status_off_reads_windows_at_most_once_a_second() {
    let e = Env::new();
    for _ in 0..20 {
        e.st();
    }
    assert_eq!(e.api.s().wait_reads, 1);
    e.api.s().display_wait = 300;
    assert_eq!(e.st().off_windows_wait_s, 120); // cached within the second
    e.adv(1.0);
    assert_eq!(e.st().off_windows_wait_s, 300);
    assert_eq!(e.api.s().wait_reads, 2);
}

#[test]
fn test_trace_settings_listener_and_countdown() {
    let e = Env::new();
    e.mode.apply(&both());
    assert!(e.has(
        "settings applied: on, screen saver on (wait from Windows), \
         power off displays on (wait from Windows)"
    ));
    assert!(e.has("listener started"));
    assert!(e.has(
        "countdown started: screen saver 60 s (from Windows; Windows 60 s), \
         power off displays 120 s (from Windows; Windows 120 s)"
    ));
    e.clear();
    e.mode.apply(&on(false, 0, true, 30));
    assert!(e.has("screen saver off, power off displays on (wait 30 s)"));
    assert!(e.has(
        "countdown started: screen saver off, \
         power off displays 30 s (typed; Windows 120 s)"
    ));
    e.mode.apply(&Settings::default());
    assert!(e.has("listener stopped"));
}

#[test]
fn test_trace_listener_failed() {
    let e = Env::new();
    {
        let mut l = lock(&e.listener.0);
        l.fail = true;
        l.reason = "raw input not registered (Windows error 87)".into();
    }
    e.mode.apply(&both());
    assert!(e.has("listener failed: raw input not registered (Windows error 87)"));
    assert!(logged("raw input not registered (Windows error 87)"));
    assert!(e.has("problem: not_listening"));
}

#[test]
fn test_trace_hold_action_and_input() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(10);
    e.api.s().busy = true;
    e.run(3);
    e.api.s().busy = false;
    e.run(1);
    assert!(e.has("hold began: fullscreen"));
    assert!(e.has("hold ended: fullscreen"));
    assert_eq!(
        e.lines()
            .iter()
            .filter(|t| t.contains("hold began"))
            .count(),
        1
    );
    e.run(120);
    assert!(e.has("action fired: power off displays: sent"));
    e.clear();
    e.input();
    e.run(1);
    assert_eq!(
        e.lines()[0],
        "input after action: countdown restarts (by input sent by a program)"
    );
    assert!(e.has("countdown started"));
    e.clear();
    // Ordinary input in a running countdown is never traced.
    for _ in 0..5 {
        e.input();
        e.run(1);
    }
    assert!(e.lines().is_empty());
}

#[test]
fn test_trace_problem_changed() {
    let e = Env::new();
    e.api.s().display_wait = 0;
    e.mode.apply(&both());
    e.run(3);
    assert_eq!(e.count("power off displays problem: windows_never"), 1);
    assert!(!e.has("screen saver problem"));
    e.api.s().display_wait = 50;
    e.mode.apply(&Settings {
        hold_fullscreen: false,
        ..both()
    });
    assert!(e.has("power off displays problem cleared"));
}

#[test]
fn test_failed_screen_saver_start_is_logged() {
    let e = Env::new();
    e.api.s().start_fails = true;
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    assert!(e.has("could not start"));
    assert!(logged("could not start"));
}

#[test]
fn test_action_exception_is_logged() {
    let e = Env::new();
    e.api.s().off_error = Some("no displays".into());
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.has("action fired: power off displays: failed (no displays)"));
    assert!(!e.st().keeping_off);
    assert!(logged("action failed: no displays"));
}

#[test]
fn test_last_reset_by_device_kind_and_age() {
    let e = Env::new();
    {
        let mut s = e.api.s();
        s.names.insert(KB1, "Razer BlackWidow V3".into());
        s.names.insert(MOUSE2, "G502 HERO Gaming Mouse".into());
    }
    e.mode.apply(&both());
    let st = e.st();
    assert!(st.last_reset_kind.is_empty() && st.last_reset_by.is_empty());
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    let st = e.st();
    assert_eq!(st.last_reset_by, "Razer BlackWidow V3");
    assert_eq!(st.last_reset_kind, "keyboard");
    assert!(approx(st.last_reset_age_s, 1.0));
    e.run(4);
    assert!(approx(e.st().last_reset_age_s, 5.0));
    e.note(Some(MOUSE2), "mouse", false, false);
    e.run(2);
    let st = e.st();
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("G502 HERO Gaming Mouse", "mouse")
    );
    assert!(approx(st.last_reset_age_s, 2.0));
}

#[test]
fn test_last_reset_by_program_input() {
    let e = Env::new();
    e.mode.apply(&both());
    e.note(None, "mouse", false, false);
    e.run(1);
    let st = e.st();
    assert!(st.last_reset_kind == "program" && st.last_reset_by.is_empty());
    assert_eq!(st.program_input_per_min, 1);
    assert!(e.api.s().name_calls.is_empty());
}

#[test]
fn test_program_input_rate_over_60_s() {
    let e = Env::new();
    e.mode.apply(&both());
    for _ in 0..30 {
        // 30 s, 10 program inputs a second
        for _ in 0..10 {
            e.input();
        }
        e.run(1);
    }
    assert_eq!(e.st().program_input_per_min, 300);
    e.run(15); // 45 s after the first: all still in the minute
    assert_eq!(e.st().program_input_per_min, 300);
    e.run(15); // 60 s after the first: the first second has left
    assert_eq!(e.st().program_input_per_min, 290);
    e.run(30); // all out of the minute
    assert_eq!(e.st().program_input_per_min, 0);
    // Device input never counts as program input.
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    assert_eq!(e.st().program_input_per_min, 0);
}

#[test]
fn test_program_input_memory_is_bounded() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::ZERO);
    let c = InputClock::new(Arc::new(clock.clone()));
    for _second in 0..500 {
        for _ in 0..50 {
            c.note_input(false, None, "", false, false);
        }
        clock.step(Duration::from_secs(1));
    }
    assert!(lock(&c.state).program.len() <= 61);
    let now = clock.monotonic().as_secs_f64();
    assert_eq!(c.program_input_per_min(now), 59 * 50);
}

#[test]
fn test_own_input_is_not_shown_or_counted() {
    let e = Env::new();
    e.api.s().names.insert(KB1, "Razer BlackWidow V3".into());
    e.mode.apply(&both());
    e.note(Some(KB1), "keyboard", false, false);
    e.run(3);
    for _ in 0..20 {
        e.input.note_input(true, None, "", false, false);
    }
    e.run(1);
    let st = e.st();
    assert_eq!(st.last_reset_kind, "keyboard");
    assert_eq!(st.last_reset_by, "Razer BlackWidow V3");
    assert!(approx(st.last_reset_age_s, 4.0));
    assert_eq!(st.program_input_per_min, 0);
}

#[test]
fn test_unnamed_device_is_looked_up_once_too() {
    let e = Env::new();
    e.mode.apply(&both());
    for _ in 0..10 {
        e.note(Some(KB1), "keyboard", false, false);
        e.run(1);
    }
    assert_eq!(e.api.s().name_calls, vec![KB1]);
    assert_eq!(e.st().last_reset_by, "");
    assert_eq!(e.st().last_reset_kind, "keyboard");
}

#[test]
fn test_trace_reset_source_on_change_only() {
    let e = Env::new();
    {
        let mut s = e.api.s();
        s.names.insert(KB1, "Razer BlackWidow V3".into());
        s.names.insert(MOUSE2, "G502".into());
    }
    e.mode.apply(&both());
    e.clear();
    for _ in 0..10 {
        e.note(Some(KB1), "keyboard", false, false);
        e.run(1);
    }
    assert_eq!(
        e.lines(),
        vec!["last reset by: Razer BlackWidow V3 (keyboard)"]
    );
    for _ in 0..5 {
        e.input();
        e.run(1);
    }
    e.note(Some(MOUSE2), "mouse", false, false);
    e.run(3);
    assert_eq!(
        e.lines(),
        vec![
            "last reset by: Razer BlackWidow V3 (keyboard)",
            "last reset by: input sent by a program",
            "last reset by: G502 (mouse)",
        ]
    );
}

#[test]
fn test_restart_line_names_program() {
    let e = Env::new();
    assert_eq!(
        restart_line(&e, None, ""),
        "input after action: countdown restarts (by input sent by a program)"
    );
}

#[test]
fn test_restart_line_unknown_device_name() {
    let e = Env::new();
    assert_eq!(
        restart_line(&e, Some(MOUSE2), "mouse"),
        "input after action: countdown restarts (by a device (mouse))"
    );
}

#[test]
fn test_trace_hold_program_when_hold_begins() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(5);
    assert_eq!(e.count("hold began: fullscreen (StarCitizen.exe)"), 1);
    assert!(!e.has("hold program:"));
    e.api.s().foreground = "vlc.exe".into();
    e.run(3);
    assert_eq!(e.count("hold program: vlc.exe"), 1);
}

#[test]
fn test_settings_and_status_shapes() {
    let s = Settings::default();
    assert_eq!(
        (s.enabled, s.screen_saver_on, s.screen_saver_wait_s),
        (false, true, 0)
    );
    assert_eq!(
        (s.power_off_on, s.power_off_wait_s, s.hold_fullscreen),
        (true, 0, true)
    );
    assert_eq!(POWER_OFF_GAP_S, 1.0);
}

#[test]
fn test_controller_hold_traces_a_new_device() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad A".into();
    }
    e.run(2);
    lock(&e.tracker.0).name = "Pad B".into();
    e.run(1);
    assert!(e.has("hold device: Pad B"));
    assert_eq!(
        e.lines()
            .iter()
            .filter(|t| t.contains("hold began"))
            .count(),
        1
    );
}
