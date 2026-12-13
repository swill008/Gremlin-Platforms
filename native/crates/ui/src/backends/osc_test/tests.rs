// SPDX-License-Identifier: GPL-3.0-only

//! OSC test mode's backend over a real OSC manager (a fake host, 127.0.0.1 and OS-picked
//! ports only; 09 S178-S180).

use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};

use super::*;
use crate::backends::osc_support::{manager, tracer};

const WAIT: Duration = Duration::from_secs(5);

fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = SystemClock.monotonic() + WAIT;
    while !done() && SystemClock.monotonic() < deadline {
        SystemClock.sleep(Duration::from_millis(5));
    }
    done()
}

#[test]
fn it_starts_off_with_no_status_line() {
    let backend = OscTestBackend::new(manager(&tracer()));
    assert!(!backend.on());
    assert_eq!(backend.status_text(), "");
    assert_eq!(backend.result_text(), "");
    assert!(!backend.busy());
}

#[test]
fn the_switch_shows_the_exact_status_line_while_on_and_clears_when_off() {
    let manager = manager(&tracer());
    let backend = OscTestBackend::new(manager.clone());
    backend.set_on(true);
    assert!(backend.on());
    let port = manager.loopback_port().expect("open");
    assert_eq!(
        backend.status_text(),
        format!(
            "OSC test mode: listening on 127.0.0.1:{port} only. Your OSC settings are paused \
             until you switch it off."
        )
    );
    backend.set_on(false);
    assert!(!backend.on());
    assert_eq!(backend.status_text(), "");
}

#[test]
fn send_test_message_does_nothing_while_off() {
    let backend = OscTestBackend::new(manager(&tracer()));
    backend.send_test();
    assert!(!backend.busy());
    assert_eq!(backend.result_text(), "");
}

#[test]
fn send_test_message_shows_the_received_line_and_the_next_switch_clears_it() {
    let backend = OscTestBackend::new(manager(&tracer()));
    backend.set_on(true);
    backend.send_test();
    assert!(wait_until(
        || !backend.busy() && !backend.result_text().is_empty()
    ));
    let text = backend.result_text();
    assert!(
        text.starts_with("Test message received in ") && text.ends_with(" ms."),
        "{text}"
    );
    backend.set_on(false);
    assert_eq!(backend.result_text(), "");
}

#[test]
fn the_switch_is_not_in_any_file_a_new_backend_starts_off() {
    // The switch is the manager's memory only (09 S178): a manager of a new start is off.
    let tracer = tracer();
    let first = OscTestBackend::new(manager(&tracer));
    first.set_on(true);
    let second = OscTestBackend::new(manager(&tracer));
    assert!(!second.on());
}
