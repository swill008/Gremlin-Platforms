// SPDX-License-Identifier: GPL-3.0-only

//! Lock owners (01 S243) in a test build: `cargo test -p gremlin_core --features lock-owners
//! sync::`. Every case fails on the old code, where it does not compile (`sync::lock_waits`
//! and the owner records did not exist; the old lock kept nothing).
//!
//! The deadlock and re-take cases leave their threads stuck for good (a stuck `Mutex::lock`
//! never returns): their mutexes are leaked so they outlive the test, the threads end with the
//! test process, and every check reads only its own threads' lines. Waits are real and bounded.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::sync::{lock, lock_waits, Event};
use crate::threads::{self, ThreadHandle, PREFIX};

/// The longest a check waits for its lines: well under the 5 s of a freeze report.
const LIMIT: Duration = Duration::from_secs(3);
const STEP: Duration = Duration::from_millis(10);

/// A mutex that lives for the rest of the test process.
fn leaked(value: u32) -> &'static Mutex<u32> {
    Box::leak(Box::new(Mutex::new(value)))
}

/// Starts `f` on a program thread called `PREFIX + name` (the name the lock records show).
fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> ThreadHandle {
    threads::start(name, f, None).unwrap()
}

/// A test thread's name as the lock records show it.
fn shown(name: &str) -> String {
    format!("{PREFIX}{name}")
}

/// The lines of the thread started as `name`, read until there are `want` of them or
/// [`LIMIT`] has run out.
fn lines_of(name: &str, want: usize) -> Vec<String> {
    let prefix = format!("thread {} (", shown(name));
    let pause = Event::new();
    let mut waited = Duration::ZERO;
    loop {
        let lines: Vec<String> = lock_waits()
            .into_iter()
            .filter(|line| line.starts_with(&prefix))
            .collect();
        if lines.len() >= want || waited >= LIMIT {
            return lines;
        }
        pause.wait_timeout(STEP);
        waited += STEP;
    }
}

/// Takes `first`, says it is ready, waits (bounded) for the other thread, sends the lines of
/// its two takes, then takes `second`.
fn take_both(
    first: &'static Mutex<u32>,
    second: &'static Mutex<u32>,
    places: &Sender<(u32, u32)>,
    ready: &Event,
    other: &Event,
) {
    let (_first, first_at) = (lock(first), line!());
    ready.set();
    other.wait_timeout(LIMIT);
    places.send((first_at, line!() + 1)).unwrap();
    let _second = lock(second);
}

#[test]
fn two_threads_deadlocked_on_two_locks_are_both_named_with_their_places() {
    let (a, b) = (leaked(1), leaked(2));
    let (a_ready, b_ready) = (Arc::new(Event::new()), Arc::new(Event::new()));
    let (tx, rx) = channel();
    {
        let (tx, mine, other) = (tx.clone(), Arc::clone(&a_ready), Arc::clone(&b_ready));
        spawn("lock-owners-deadlock-a", move || {
            take_both(a, b, &tx, &mine, &other);
        });
    }
    {
        let (mine, other) = (Arc::clone(&b_ready), Arc::clone(&a_ready));
        spawn("lock-owners-deadlock-b", move || {
            take_both(b, a, &tx, &mine, &other);
        });
    }
    let places = rx.recv_timeout(LIMIT).unwrap();
    assert_eq!(
        rx.recv_timeout(LIMIT).unwrap(),
        places,
        "both run the same lines"
    );
    let (took_at, waits_at) = places;
    let file = file!();
    for (name, holder) in [
        ("lock-owners-deadlock-a", "lock-owners-deadlock-b"),
        ("lock-owners-deadlock-b", "lock-owners-deadlock-a"),
    ] {
        let lines = lines_of(name, 1);
        assert_eq!(lines.len(), 1, "{name}: {:?}", lock_waits());
        let line = &lines[0];
        assert!(
            line.contains(&format!("waits at {file}:{waits_at}:")),
            "{line}"
        );
        assert!(line.contains("for the lock on u32 (0x"), "{line}");
        assert!(
            line.contains(&format!("held by thread {} (", shown(holder))),
            "{line}"
        );
        assert!(
            line.contains(&format!("which took it at {file}:{took_at}:")),
            "{line}"
        );
    }
}

#[test]
fn a_thread_taking_a_lock_it_holds_is_reported_at_once_with_both_places() {
    let shared = leaked(3);
    let (tx, rx) = channel();
    spawn("lock-owners-retake", move || {
        let (_held, first_at) = (lock(shared), line!());
        tx.send((first_at, line!() + 1)).unwrap();
        let _again = lock(shared);
    });
    let (first_at, again_at) = rx.recv_timeout(LIMIT).unwrap();
    // On record (after the system.log line) within LIMIT: long before a freeze report.
    let lines = lines_of("lock-owners-retake", 1);
    assert_eq!(lines.len(), 1, "{:?}", lock_waits());
    let line = &lines[0];
    let file = file!();
    assert!(
        line.contains(&format!("waits at {file}:{again_at}:")),
        "{line}"
    );
    assert!(
        line.contains(&format!(
            "which it holds itself: it took it at {file}:{first_at}:"
        )),
        "{line}"
    );
}

#[test]
fn a_waiting_thread_names_the_holder_and_leaves_the_list_once_it_has_the_lock() {
    let shared = Arc::new(Mutex::new(0u32));
    let me = thread::current().name().unwrap_or("(unnamed)").to_owned();
    let (held, held_at) = (lock(&shared), line!());
    let (tx, rx) = channel();
    let waiter = {
        let shared = Arc::clone(&shared);
        spawn("lock-owners-waiter", move || {
            tx.send(line!() + 1).unwrap();
            *lock(&shared) += 1;
        })
    };
    let waits_at = rx.recv_timeout(LIMIT).unwrap();
    let lines = lines_of("lock-owners-waiter", 1);
    drop(held);
    assert!(waiter.wait(LIMIT), "the waiter ends");
    assert_eq!(lines.len(), 1, "{:?}", lock_waits());
    let line = &lines[0];
    let file = file!();
    assert!(
        line.contains(&format!("waits at {file}:{waits_at}:")),
        "{line}"
    );
    assert!(line.contains(&format!("held by thread {me} (")), "{line}");
    assert!(
        line.contains(&format!("which took it at {file}:{held_at}:")),
        "{line}"
    );
    assert!(
        !lock_waits()
            .iter()
            .any(|line| line.starts_with(&format!("thread {} (", shown("lock-owners-waiter")))),
        "{:?}",
        lock_waits()
    );
    assert_eq!(*lock(&shared), 1);
}
