// SPDX-License-Identifier: GPL-3.0-only

//! The open profile's lend (D-XI-FIXES 13 and 14): what is told meanwhile waits for its end, a
//! second ask on the same thread is refused, and the device names need no lend.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::tests::{spawn, world};
use super::*;

/// A notice sent inside a lend reaches a subscriber that asks for the profile. Fails on the old
/// code: the subscriber ran inside the lend and waited for this thread's own lock for good (the
/// answer does not come within `join`'s 30 s).
#[test]
fn a_subscriber_that_reads_the_profile_hears_a_notice_sent_inside_a_lend() {
    let w = world("x4-held", 0);
    let reads = Arc::new(AtomicUsize::new(0));
    let (host, counted) = (Arc::downgrade(&w.host), Arc::clone(&reads));
    w.hub.subscribe(
        Topic::OscDeviceReloaded,
        Delivery::Direct,
        Arc::new(move |_| {
            if let Some(host) = host.upgrade() {
                host.with_open(|model| model.mode_names());
                counted.fetch_add(1, Ordering::SeqCst);
            }
        }),
    );
    let (host, hub, during) = (Arc::clone(&w.host), Arc::clone(&w.hub), Arc::clone(&reads));
    let inside = spawn("a notice inside a lend", move || {
        host.with_open(|_| {
            hub.send(Notice::Plain(Topic::OscDeviceReloaded), Origin::Rust);
            during.load(Ordering::SeqCst)
        })
    });
    assert_eq!(inside.join(), 0, "not told while the profile is lent");
    assert_eq!(reads.load(Ordering::SeqCst), 1, "told right after");
}

/// A second ask on the same thread panics, whichever way it asks, and the profile can be used
/// afterwards. Fails on the old code: each of them waited for good.
#[test]
fn a_second_ask_on_the_same_thread_panics_instead_of_waiting() {
    let w = world("x4-twice", 0);
    let host = Arc::clone(&w.host);
    let asked = spawn("a second ask", move || {
        let asks: [&dyn Fn(); 4] = [
            &|| host.with_open(|_| ()),
            &|| drop(host.profile_path()),
            &|| drop(host.mode_names()),
            &|| {
                let open: &dyn OpenProfile = host.as_ref();
                open.with(&mut |_| ());
            },
        ];
        let refused = asks
            .iter()
            .filter(|ask| catch_unwind(AssertUnwindSafe(|| host.with_open(|_| ask()))).is_err())
            .count();
        (refused, host.mode_names().is_empty())
    });
    assert_eq!(asked.join(), (4, false));
}

/// A device's name is asked on another thread while the profile is lent (the input thread
/// labels an event during an import). Fails on the old code: the name waited for the lend.
#[test]
fn another_thread_names_a_device_while_the_profile_is_lent() {
    let w = world("x4-names", 0);
    let id = "77777777-7777-4777-8777-777777777777";
    w.host
        .with_open(|model| model.remember_device(id, "Lent Stick"));
    let named = w.host.with_open(|_| {
        let (tx, rx) = mpsc::channel();
        let host = Arc::clone(&w.host);
        std::thread::spawn(move || {
            let _ = tx.send(host.device_name(id, ""));
        });
        rx.recv_timeout(Duration::from_secs(5))
    });
    assert_eq!(named.as_deref(), Ok("Lent Stick"));
}
