// SPDX-License-Identifier: GPL-3.0-only

//! `sync`: the [`Event`], and a build without the `lock-owners` switch keeping no lock owner
//! (01 S243). The owner records' own tests are in `owners/tests.rs` (test builds only).

use super::*;

#[test]
fn wait_returns_at_once_when_set() {
    let event = Event::new();
    event.set();
    assert!(event.wait_timeout(Duration::from_secs(5)));
    event.clear();
    assert!(!event.is_set());
}

#[test]
fn wait_times_out_when_not_set() {
    assert!(!Event::new().wait_timeout(Duration::from_millis(10)));
}

/// Release builds carry none of it (S243): a thread waits for a held lock and nothing is on
/// record. Fails on the old code, where it does not compile (`lock_waits` did not exist).
#[cfg(not(feature = "lock-owners"))]
#[test]
fn a_build_without_the_switch_keeps_no_lock_owner() {
    use std::sync::mpsc::channel;
    use std::sync::Arc;

    let shared = Arc::new(Mutex::new(0u32));
    let held = lock(&shared);
    let (tx, rx) = channel();
    let waiter = {
        let shared = Arc::clone(&shared);
        crate::threads::start(
            "sync-waiter",
            move || {
                tx.send(()).unwrap();
                *lock(&shared) += 1;
            },
            None,
        )
        .unwrap()
    };
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    Event::new().wait_timeout(Duration::from_millis(50));
    assert!(lock_waits().is_empty(), "{:?}", lock_waits());
    drop(held);
    assert!(waiter.wait(Duration::from_secs(5)), "the waiter ends");
    assert_eq!(*lock(&shared), 1);
}
