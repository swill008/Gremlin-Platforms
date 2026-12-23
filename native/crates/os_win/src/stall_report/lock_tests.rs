// SPDX-License-Identifier: GPL-3.0-only

//! The lock waits at the end of every thread's stack (01 S243). Fails on the old code, where
//! it does not compile (`lock_waits_block` and `gremlin_core::sync::lock_waits` did not exist,
//! and no stack block named a lock wait). In a test build (`--features
//! gremlin_core/lock-owners`) the second case drives the real records; in a release build it
//! checks that the block is never there.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::sync::{lock, lock_waits, Event};

use super::{lock_waits_block, thread_stacks_block};

#[test]
fn the_lock_waits_block_has_a_header_and_one_line_per_waiting_thread() {
    assert_eq!(lock_waits_block(&[]), "");
    let lines = [
        "thread a (ThreadId(2)) waits at x.rs:1:5 for the lock on u32 (0x10), held by thread b \
         (ThreadId(3)), which took it at y.rs:2:5"
            .to_owned(),
        "thread b (ThreadId(3)) waits at y.rs:3:5 for the lock on u8 (0x20), held by thread a \
         (ThreadId(2)), which took it at x.rs:0:5"
            .to_owned(),
    ];
    assert_eq!(
        lock_waits_block(&lines),
        format!("Lock waits (test build):\n  {}\n  {}", lines[0], lines[1])
    );
}

#[test]
fn every_thread_stack_ends_with_the_lock_waits_in_a_test_build_and_none_in_a_release_build() {
    let shared = Arc::new(Mutex::new(0u32));
    let held = lock(&shared);
    let (tx, rx) = channel();
    let waiter = {
        let shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("stall-report-lock-waiter".to_owned())
            .spawn(move || {
                tx.send(()).unwrap();
                *lock(&shared) += 1;
            })
            .unwrap()
    };
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    // A test build has the waiter on record at once; a release build never does.
    let mine = |lines: &[String]| {
        lines
            .iter()
            .any(|line| line.starts_with("thread stall-report-lock-waiter ("))
    };
    let pause = Event::new();
    let mut recorded = mine(&lock_waits());
    for _ in 0..20 {
        if recorded {
            break;
        }
        pause.wait_timeout(Duration::from_millis(10));
        recorded = mine(&lock_waits());
    }
    let text = thread_stacks_block();
    drop(held);
    waiter.join().unwrap();
    assert_eq!(*lock(&shared), 1);
    if recorded {
        assert!(text.contains("\nLock waits (test build):\n"), "{text}");
        assert!(
            text.contains("\n  thread stall-report-lock-waiter ("),
            "{text}"
        );
    } else {
        assert!(!text.contains("Lock waits"), "{text}");
    }
}
