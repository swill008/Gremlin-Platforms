// SPDX-License-Identifier: GPL-3.0-only

//! 01 S235: the input thread's one queue shows its depth now and its highest depth. Fails on
//! the old code: `queue_depth` and `queue_highest` did not exist (it does not compile there).

use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::clock::{Clock, SystemClock};

const LONG: Duration = Duration::from_secs(5);

fn until(check: impl Fn() -> bool) -> bool {
    let clock = SystemClock;
    let deadline = clock.monotonic() + LONG;
    while clock.monotonic() < deadline {
        if check() {
            return true;
        }
        clock.sleep(Duration::from_millis(5));
    }
    check()
}

#[test]
fn the_queue_counts_calls_and_events_together_and_keeps_its_highest() {
    let t: InputThread<u32> = InputThread::new(Arc::new(SystemClock));
    t.start().unwrap();
    assert_eq!((t.queue_depth(), t.queue_highest()), (0, 0));
    // A call that holds the loop, so what follows waits in the queue.
    let release = Arc::new(Event::new());
    let r = Arc::clone(&release);
    t.call(move || {
        r.wait_timeout(LONG);
    })
    .unwrap();
    assert!(
        until(|| t.queue_depth() == 0),
        "the loop took the first call"
    );
    t.set_handler(Some(Box::new(|_| {})));
    t.call(|| {}).unwrap();
    t.deliver(1).unwrap();
    t.deliver(2).unwrap();
    assert_eq!(t.queue_depth(), 3);
    assert_eq!(t.queue_highest(), 3);
    release.set();
    // Drained before `wait_idle`, whose own call is queued too: sent while the held call still
    // ran, it would be a fourth.
    assert!(until(|| t.queue_depth() == 0));
    assert!(t.wait_idle(LONG));
    assert_eq!(
        t.queue_highest(),
        3,
        "the highest stays after the queue empties"
    );
    assert!(t.stop(LONG).unwrap());
}

#[test]
fn a_refused_send_is_not_counted() {
    let t: InputThread<u32> = InputThread::new(Arc::new(SystemClock));
    // Not started: the call is refused and nothing is counted.
    assert!(t.call(|| {}).is_err());
    assert_eq!((t.queue_depth(), t.queue_highest()), (0, 0));
}
