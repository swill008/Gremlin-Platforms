// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use gremlin_core::event::InputId;

const GUID: &str = "{11111111-2222-3333-4444-555555555555}";

fn axis(index: u32, value: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(index),
        GUID,
        InputValue::Axis(value),
    )
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// `_process_axis`: the first value only starts the record; a move of more than 0.33 from the
/// last significant value counts and becomes the new reference; 5 s of silence starts anew.
#[test]
fn an_axis_counts_after_a_move_of_a_third() {
    let s = Significance::default();
    assert!(!s.should_process(&axis(1, 0.0), secs(1)));
    assert!(!s.should_process(&axis(1, 0.3), secs(2)));
    assert!(s.should_process(&axis(1, 0.5), secs(3)));
    // The reference is now 0.5.
    assert!(!s.should_process(&axis(1, 0.6), secs(4)));
    // Over 5 s of quiet: seen anew, not significant, then moves count again.
    assert!(!s.should_process(&axis(1, -0.9), secs(10)));
    assert!(s.should_process(&axis(1, 0.0), secs(11)));
}

/// Each axis has its own record.
#[test]
fn axes_are_told_apart() {
    let s = Significance::default();
    assert!(!s.should_process(&axis(1, 0.0), secs(1)));
    assert!(!s.should_process(&axis(2, 0.9), secs(1)));
    assert!(s.should_process(&axis(1, 0.9), secs(2)));
}

/// `_process_button` (always) and `_process_hat` (unless centred); other types never.
#[test]
fn buttons_and_hats() {
    let s = Significance::default();
    let button = Event::new(
        InputType::JoystickButton,
        InputId::Index(2),
        GUID,
        InputValue::Button(false),
    );
    assert!(s.should_process(&button, secs(1)));
    let hat = |d| {
        Event::new(
            InputType::JoystickHat,
            InputId::Index(1),
            GUID,
            InputValue::Hat(d),
        )
    };
    assert!(!s.should_process(&hat(HatDirection::Center), secs(1)));
    assert!(s.should_process(&hat(HatDirection::North), secs(1)));
    let key = Event::new(
        InputType::Keyboard,
        InputId::Key {
            scan_code: 30,
            extended: false,
        },
        GUID,
        InputValue::Button(true),
    );
    assert!(!s.should_process(&key, secs(1)));
}

/// The program has one instance: what one asker saw, the other knows (the old program's singleton).
#[test]
fn the_program_has_one_instance() {
    let (a, b) = (program(), program());
    assert!(Arc::ptr_eq(&a, &b));
    let event = axis(77, 0.0);
    assert!(!a.should_process(&event, secs(1)));
    assert!(b.should_process(&axis(77, 0.9), secs(2)));
}
