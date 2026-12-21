// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode tests: wake.

use super::*;

#[test]
fn test_wakes_restart_with_the_next_keep_off() {
    let e = Env::new();
    keep_off(&e);
    for _ in 0..3 {
        e.adv(1.5);
        e.mode.on_display_state(true);
    }
    assert_eq!(e.st().wakes, 3);
    e.input();
    e.run(119);
    assert_eq!(e.st().wakes, 3);
    e.run(1);
    let st = e.st();
    assert!(st.keeping_off && st.wakes == 0);
}

#[test]
fn test_unticked_device_input_does_not_count() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.to_lowercase()]);
    e.mode.apply(&on(true, 30, false, 0));
    e.run(20);
    e.device(MOUSE, "mouse");
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 21.0) && st.last_reset_kind.is_empty());
    e.run(9);
    assert!(!e.api.s().started.is_empty());
    e.device(KB, "keyboard");
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 1.0));
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("Razer BlackWidow V3", "keyboard")
    );
    assert!(e.has("not counted: G502 HERO Gaming Mouse (mouse) is not ticked"));
}

#[test]
fn test_program_input_always_counts_with_a_wake_list() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.input.note_input(false, None, "mouse", false, false);
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 1.0) && st.last_reset_kind == "program");
}

#[test]
fn test_nothing_ticked_holds_both_timers() {
    let e = wake_env();
    e.mode.set_wake_devices(&[]);
    e.mode.apply(&both());
    e.run(300);
    assert_eq!(e.api.actions(), 0);
    let st = e.st();
    assert_eq!(st.hold, HOLD_NO_WAKE_DEVICE);
    assert!(st.saver_remaining_s == 0.0 && st.off_remaining_s == 0.0);
    e.api.s().locked = true;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_LOCKED);
    e.api.s().locked = false;
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.run(1);
    assert_eq!(e.st().hold, "");
    e.run(60);
    assert!(!e.api.s().started.is_empty());
}

#[test]
fn test_physical_id_looked_up_once_per_handle() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    for _ in 0..5 {
        e.device(KB, "keyboard");
    }
    assert_eq!(e.api.s().physical_calls, vec![KB]);
}

#[test]
fn test_presses_and_activity_reach_the_listeners() {
    let e = wake_env();
    let presses: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let active: Arc<Mutex<Vec<String>>> = Arc::default();
    let p = presses.clone();
    let a = active.clone();
    e.mode
        .set_press_listener(Some(Arc::new(move |id: &str, kind: &str| {
            lock(&p).push((id.into(), kind.into()))
        })));
    e.mode
        .set_activity_listener(Some(Arc::new(move |id: &str| lock(&a).push(id.into()))));
    assert!(e.mode.wants_drain());
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.input.note_input(false, Some(KB), "keyboard", true, false); // within a second
    e.input.note_input(false, Some(MOUSE), "mouse", false, true); // a wheel is not a press
    e.mode.drain();
    assert_eq!(
        *lock(&presses),
        vec![(KB_ID.to_uppercase(), "keyboard".to_owned())]
    );
    assert_eq!(
        *lock(&active),
        vec![KB_ID.to_uppercase(), MOUSE_ID.to_uppercase()]
    );
    e.adv(1.0);
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert_eq!(lock(&presses).len(), 2);
}

#[test]
fn test_detection_starts_and_stops_the_listener_while_off() {
    let e = Env::new();
    assert!(e.mode.start_detection());
    assert_eq!(lock(&e.listener.0).started, 1);
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 1);
    e.mode.start_detection();
    e.mode.apply(&both());
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 1); // kept for Wake PC
}

#[test]
fn test_no_wake_list_yet_counts_every_device() {
    let e = wake_env();
    e.mode.apply(&both());
    e.run(20);
    e.device(MOUSE, "mouse");
    e.run(1);
    assert!(approx(e.st().idle_s, 1.0));
    assert_eq!(e.st().hold, "");
    assert!(e.api.s().physical_calls.is_empty()); // no list, no listener: no lookup
}

#[test]
fn test_physical_id_lookup_failure_is_not_counted() {
    let e = wake_env();
    // A lookup that fails answers "": the device is never counted (the old program's broken lookup).
    e.input.set_physical_lookup(Arc::new(|_| String::new()));
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.device(KB, "keyboard");
    e.run(1);
    assert!(approx(e.st().idle_s, 21.0));
}

#[test]
fn test_presses_reach_the_listener_on_the_main_thread() {
    let e = wake_env();
    let got = press_collector(&e);
    assert!(e.mode.start_detection());
    assert_eq!(lock(&e.listener.0).started, 1);
    assert!(e.mode.wants_drain()); // the main thread drains while off
    e.note(Some(KB), "keyboard", true, false);
    e.note(Some(MOUSE), "mouse", true, false);
    assert!(lock(&got).is_empty()); // never called on the listener thread
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![
            (KB_ID.to_owned(), "keyboard".to_owned()),
            (MOUSE_ID.to_owned(), "mouse".to_owned())
        ]
    );
}

#[test]
fn test_moves_wheel_and_key_up_are_not_presses() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.start_detection();
    e.note(Some(MOUSE), "mouse", false, false);
    e.note(Some(KB), "keyboard", false, false);
    e.note(None, "keyboard", true, false); // a program
    e.mode.drain();
    assert!(lock(&got).is_empty());
}

#[test]
fn test_presses_reported_once_a_second_per_device_and_kind() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.start_detection();
    for _ in 0..5 {
        e.note(Some(KB), "keyboard", true, false);
    }
    e.note(Some(KB), "mouse", true, false);
    e.adv(0.5);
    e.note(Some(KB), "keyboard", true, false);
    e.adv(0.5);
    e.note(Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![
            (KB_ID.to_owned(), "keyboard".to_owned()),
            (KB_ID.to_owned(), "mouse".to_owned()),
            (KB_ID.to_owned(), "keyboard".to_owned())
        ]
    );
}

#[test]
fn test_press_from_an_unticked_device_is_reported_but_not_counted() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.set_wake_devices(&[]);
    e.mode.apply(&both());
    e.run(20);
    e.note(Some(MOUSE), "mouse", true, false);
    e.run(1); // the tick drains while the mode is on
    assert_eq!(*lock(&got), vec![(MOUSE_ID.to_owned(), "mouse".to_owned())]);
    assert!(approx(e.st().idle_s, 21.0));
}

#[test]
fn test_no_press_listener_reports_nothing() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.set_press_listener(None);
    e.mode.start_detection();
    e.note(Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
    assert!(e.api.s().physical_calls.is_empty());
}

#[test]
fn test_activity_reaches_the_listener_on_the_main_thread() {
    let e = wake_env();
    let got = activity_collector(&e);
    assert!(e.mode.start_detection());
    assert!(e.mode.wants_drain()); // drained while off
    e.note(Some(MOUSE), "mouse", false, false); // movement, no press
    e.note(Some(KB), "keyboard", false, false); // key up
    assert!(lock(&got).is_empty()); // never called on the listener thread
    e.mode.drain();
    assert_eq!(*lock(&got), vec![MOUSE_ID.to_owned(), KB_ID.to_owned()]);
}

#[test]
fn test_activity_from_ticked_and_unticked_devices() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.note(Some(MOUSE), "mouse", false, false);
    e.note(Some(KB), "keyboard", true, false);
    e.run(1); // the tick drains while the mode is on
    assert_eq!(*lock(&got), vec![MOUSE_ID.to_owned(), KB_ID.to_owned()]);
}

#[test]
fn test_activity_once_per_device_every_half_second() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.start_detection();
    for _ in 0..5 {
        e.note(Some(KB), "keyboard", false, false);
    }
    e.note(Some(KB), "mouse", false, false); // same device, other kind
    e.note(Some(MOUSE), "mouse", false, false);
    e.adv(0.4);
    e.note(Some(KB), "keyboard", false, false);
    e.adv(0.1);
    e.note(Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![KB_ID.to_owned(), MOUSE_ID.to_owned(), KB_ID.to_owned()]
    );
}

#[test]
fn test_activity_skips_program_and_own_input() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.start_detection();
    e.note(None, "keyboard", true, false);
    e.input.note_input(true, Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
}

#[test]
fn test_activity_and_press_listeners_side_by_side() {
    let e = wake_env();
    let acts = activity_collector(&e);
    let presses = press_collector(&e);
    e.mode.start_detection();
    for _ in 0..3 {
        e.note(Some(KB), "keyboard", true, false);
        e.note(Some(MOUSE), "mouse", false, false);
    }
    e.mode.drain();
    assert_eq!(*lock(&acts), vec![KB_ID.to_owned(), MOUSE_ID.to_owned()]);
    assert_eq!(
        *lock(&presses),
        vec![(KB_ID.to_owned(), "keyboard".to_owned())]
    );
    assert_eq!(e.api.s().physical_calls, vec![KB, MOUSE]); // cached per handle
}

#[test]
fn test_no_activity_listener_reports_nothing() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.set_activity_listener(None);
    e.mode.start_detection();
    e.note(Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
    assert!(e.api.s().physical_calls.is_empty());
}

#[test]
fn test_activity_is_not_traced() {
    let e = wake_env();
    e.mode.set_activity_listener(Some(Arc::new(|_: &str| {})));
    e.mode.start_detection();
    let before = e.lines();
    e.note(Some(KB), "keyboard", false, false);
    e.note(Some(MOUSE), "mouse", false, false);
    e.mode.drain();
    assert_eq!(e.lines(), before);
}

#[test]
fn test_detection_leaves_the_listener_to_the_mode() {
    let e = Env::new();
    e.mode.apply(&both());
    e.mode.start_detection();
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 0); // the mode is on: it keeps listening
    e.mode.start_detection();
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 0); // Wake PC is still detecting
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 1);
}

#[test]
fn test_trace_wake_devices_not_counted_and_press() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    assert!(e.lines().iter().any(|l| l == "wake devices: 1 ticked"));
    e.mode
        .set_press_listener(Some(Arc::new(|_: &str, _: &str| {})));
    e.mode.apply(&both());
    for _ in 0..5 {
        e.note(Some(MOUSE), "mouse", false, false);
    }
    e.run(1);
    let line = "not counted: G502 HERO Gaming Mouse (mouse) is not ticked";
    assert_eq!(e.count(line), 1);
    e.note(Some(KB), "keyboard", true, false);
    e.run(1);
    assert!(e
        .lines()
        .iter()
        .any(|l| l == "press: Razer BlackWidow V3 (keyboard)"));
    e.mode.set_wake_devices(&[KB_ID.into()]); // the list changed: reported again
    e.note(Some(MOUSE), "mouse", false, false);
    e.run(1);
    assert_eq!(e.count(line), 2);
}

#[test]
fn test_ssm2_press_from_a_device_off_the_wake_list_is_not_a_press() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock));
    c.set_physical_lookup(Arc::new(|_| "OTHER".into()));
    c.set_wake_ids(Some(HashSet::from(["WAKE".to_owned()])));
    c.note_input(false, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 0.0);
}

#[test]
fn test_input_clock_last_press() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock.clone()));
    let tick = || clock.step(Duration::from_secs(1));
    assert_eq!(c.last_press(), 0.0);
    tick(); // 6
    c.note_input(false, Some(0x1001), "mouse", false, false); // movement
    assert!(c.last_press() == 0.0 && c.last_input() == 6.0);
    tick(); // 7
    c.note_input(false, Some(0x1001), "mouse", false, true);
    assert_eq!(c.last_press(), 7.0);
    tick(); // 8
    c.note_input(false, None, "keyboard", true, false); // a program
    c.note_input(true, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 7.0);
    tick(); // 9
    c.note_input(false, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 9.0);
}

#[test]
fn test_input_clock_note_input() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock.clone()));
    clock.step(Duration::from_secs(4));
    c.note_input(true, None, "", false, false);
    assert_eq!(c.last_input(), 5.0);
    c.note_input(false, None, "", false, false);
    assert_eq!(c.last_input(), 9.0);
}

#[test]
fn test_group_input_devices_one_row_per_physical_device() {
    let rows = group_input_devices(vec![
        part("USB\\SC", "", "mouse"),
        part("USB\\SC", "Steam Controller", "keyboard"),
        part("USB\\SC", "Other name", "mouse"),
        part("USB\\KB", "Keyboard", "keyboard"),
        part("", "Unknown", "mouse"),
    ]);
    assert_eq!(
        rows,
        vec![
            device("USB\\SC", "Steam Controller", &["keyboard", "mouse"]),
            device("USB\\KB", "Keyboard", &["keyboard"]),
        ]
    );
}

#[test]
fn test_input_devices_groups_parts_and_skips_pathless() {
    let api = FakeApi::new();
    {
        let mut s = api.s();
        s.raw_parts = vec![
            (1, "mouse".into()),
            (2, "keyboard".into()),
            (3, "mouse".into()),
            (4, "keyboard".into()),
        ];
        // Handle 4 has no path; 3 has one but a different physical device.
        for (h, p) in [
            (1u64, r"\\?\HID#SC&Col01#1#{g}"),
            (2, r"\\?\HID#SC&Col02#1#{g}"),
            (3, "x#y"),
        ] {
            s.paths.insert(h, p.into());
        }
        s.physical.insert(1, "USB\\SC".into());
        s.physical.insert(2, "USB\\SC".into());
        s.physical.insert(3, "USB\\OTHER".into());
        s.physical.insert(4, "USB\\GHOST".into());
        s.names.insert(2, "Steam Controller".into());
    }
    assert_eq!(
        api.input_devices(),
        vec![
            device("USB\\SC", "Steam Controller", &["keyboard", "mouse"]),
            device("USB\\OTHER", "", &["mouse"]),
        ]
    );
}

#[test]
fn test_input_devices_never_raises() {
    let api = FakeApi::new();
    api.s().raw_parts_error = Some("no list".into());
    assert_eq!(api.input_devices(), Vec::<InputDevice>::new());
}

/// LOCK-FIX (LOCK-AUDIT item 3): the listener starts and stops with the mode's lock let go,
/// so a listener whose start or stop calls the mode back (its thread reading the mode) does
/// not deadlock. The old code started and stopped it inside `with`: the call back waited on
/// the mode's lock on the same thread, the thread never ended and the 5 s wait failed.
#[test]
fn test_listener_start_and_stop_may_call_the_mode() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let e = Arc::new(Env::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (weak, seen) = (Arc::downgrade(&e), Arc::clone(&calls));
    lock(&e.listener.0).probe = Some(Arc::new(move || {
        if let Some(env) = weak.upgrade() {
            let _ = env.mode.settings();
            seen.fetch_add(1, Ordering::SeqCst);
        }
    }));
    let worker = Arc::clone(&e);
    let handle = crate::threads::start(
        "ssm-listener-lock-test",
        move || {
            worker.mode.apply(&both()); // start
            worker.mode.apply(&Settings::default()); // stop
            worker.mode.start_detection(); // start
            worker.mode.stop_detection(); // stop
            worker.mode.apply(&both()); // start
            worker.mode.shutdown(); // stop
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "the listener was started or stopped under the mode's lock (deadlock)"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 6);
    let s = lock(&e.listener.0);
    assert_eq!((s.started, s.stopped), (3, 3));
}
