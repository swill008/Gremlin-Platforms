// SPDX-License-Identifier: GPL-3.0-only

//! Notices held back while a thread has the open profile lent (D-XI-FIXES 14). All fail on
//! the old code, which had no hold: a Direct subscriber ran inside the send.

use super::*;

/// A main thread that is never this one; nothing is posted here.
struct NoMain;

impl MainThread for NoMain {
    fn is_main(&self) -> bool {
        false
    }
    fn post(&self, _job: Box<dyn FnOnce() + Send>) {}
}

/// A hub whose subscriber of two topics writes each into the list.
fn hub() -> (Arc<Hub>, Arc<Mutex<Vec<String>>>) {
    let hub = Arc::new(Hub::new(Arc::new(NoMain)));
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    for topic in [Topic::ConfigChanged, Topic::ProfileChanged] {
        let seen = Arc::clone(&seen);
        hub.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |_| lock(&seen).push(topic.python_name().to_owned())),
        );
    }
    (hub, seen)
}

fn send(hub: &Hub, topic: Topic) {
    hub.send(Notice::Plain(topic), Origin::Rust);
}

fn names(topics: &[Topic]) -> Vec<String> {
    topics.iter().map(|t| t.python_name().to_owned()).collect()
}

#[test]
fn held_notices_are_told_in_order_after_the_outermost_hold() {
    let (hub, seen) = hub();
    hold_back(|| {
        send(&hub, Topic::ProfileChanged);
        hold_back(|| send(&hub, Topic::ConfigChanged));
        assert!(lock(&seen).is_empty(), "nothing is told inside");
        send(&hub, Topic::ProfileChanged);
    });
    assert_eq!(
        *lock(&seen),
        names(&[
            Topic::ProfileChanged,
            Topic::ConfigChanged,
            Topic::ProfileChanged
        ])
    );
    send(&hub, Topic::ConfigChanged);
    assert_eq!(lock(&seen).len(), 4, "outside a hold it is told at once");
}

#[test]
fn held_notices_are_told_when_the_work_panics_and_the_panic_goes_on() {
    let (hub, seen) = hub();
    let out = panic::catch_unwind(AssertUnwindSafe(|| {
        hold_back::<()>(|| {
            send(&hub, Topic::ProfileChanged);
            panic!("the work failed");
        })
    }));
    assert!(out.is_err());
    assert_eq!(*lock(&seen), names(&[Topic::ProfileChanged]));
    send(&hub, Topic::ConfigChanged);
    assert_eq!(lock(&seen).len(), 2, "the hold ended");
}

#[test]
fn another_thread_is_not_held_back() {
    let (hub, seen) = hub();
    hold_back(|| {
        let other = Arc::clone(&hub);
        let sent = std::thread::scope(|s| s.spawn(|| send(&other, Topic::ConfigChanged)).join());
        assert!(sent.is_ok());
        assert_eq!(*lock(&seen), names(&[Topic::ConfigChanged]));
    });
}
