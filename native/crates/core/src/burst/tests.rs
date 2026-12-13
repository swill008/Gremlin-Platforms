// SPDX-License-Identifier: GPL-3.0-only

//! The burst notice over a fake event loop: Qt runs the calls posted so far, then the
//! zero-length timers, and repeats. No real thread waits more than a bounded join.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use super::*;
use crate::sync::lock;

/// A fake main thread: `is_main` is true on the thread that made it (or on any thread when
/// `everywhere`), jobs queue until [`FakeTurns::run`].
pub(crate) struct FakeTurns {
    main: thread::ThreadId,
    pub app: AtomicBool,
    posted: Mutex<Vec<Job>>,
    timers: Mutex<Vec<Job>>,
}

impl FakeTurns {
    pub(crate) fn new(app: bool) -> Arc<Self> {
        Arc::new(Self {
            main: thread::current().id(),
            app: AtomicBool::new(app),
            posted: Mutex::default(),
            timers: Mutex::default(),
        })
    }

    /// One pass of the loop as Qt does it: posted calls, then timers; until nothing is left.
    pub(crate) fn run(&self) -> usize {
        let mut ran = 0;
        loop {
            let posted: Vec<Job> = std::mem::take(&mut *lock(&self.posted));
            if !posted.is_empty() {
                ran += posted.len();
                for job in posted {
                    job();
                }
                continue;
            }
            let timers: Vec<Job> = std::mem::take(&mut *lock(&self.timers));
            if timers.is_empty() {
                return ran;
            }
            ran += timers.len();
            for job in timers {
                job();
            }
        }
    }
}

impl Turns for FakeTurns {
    fn has_app(&self) -> bool {
        self.app.load(Ordering::SeqCst)
    }
    fn is_main(&self) -> bool {
        thread::current().id() == self.main
    }
    fn next_turn(&self, job: Job) {
        lock(&self.timers).push(job);
    }
    fn to_main(&self, job: Job) {
        lock(&self.posted).push(job);
    }
}

fn counted(turns: &Arc<FakeTurns>) -> (Arc<Burst>, Arc<AtomicUsize>) {
    let sent = Arc::new(AtomicUsize::new(0));
    let sent2 = Arc::clone(&sent);
    let burst = Burst::new(
        Arc::new(move || {
            sent2.fetch_add(1, Ordering::SeqCst);
        }),
        None,
        turns.clone(),
    );
    (burst, sent)
}

#[test]
fn without_an_application_the_notice_goes_out_at_once_each_time() {
    let turns = FakeTurns::new(false);
    let (burst, sent) = counted(&turns);
    assert!(!burst.watch().unwrap());
    burst.notify().unwrap();
    burst.notify().unwrap();
    assert_eq!(sent.load(Ordering::SeqCst), 2);
}

#[test]
fn many_asks_before_the_turn_send_once_and_a_later_ask_sends_again() {
    let turns = FakeTurns::new(true);
    let (burst, sent) = counted(&turns);
    assert!(burst.watch().unwrap());
    burst.ask();
    burst.ask();
    burst.notify().unwrap();
    assert_eq!(
        sent.load(Ordering::SeqCst),
        0,
        "not before the burst is over"
    );
    turns.run();
    assert_eq!(sent.load(Ordering::SeqCst), 1);
    burst.notify().unwrap();
    turns.run();
    assert_eq!(sent.load(Ordering::SeqCst), 2);
}

#[test]
fn listen_runs_once_when_the_notice_starts() {
    let turns = FakeTurns::new(true);
    let heard = Arc::new(AtomicUsize::new(0));
    let heard2 = Arc::clone(&heard);
    let burst = Burst::new(
        Arc::new(|| {}),
        Some(Arc::new(move |_| {
            heard2.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })),
        turns.clone(),
    );
    assert!(burst.watch().unwrap());
    assert!(burst.watch().unwrap());
    burst.notify().unwrap();
    assert_eq!(heard.load(Ordering::SeqCst), 1);
    assert!(burst.started());
}

#[test]
fn the_notice_waits_for_the_turn_after_calls_posted_later() {
    // Qt runs a zero-length timer after the calls posted before the loop's turn, also those
    // posted after the ask: the viewer fix (d3368926) rests on this.
    let turns = FakeTurns::new(true);
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let order2 = Arc::clone(&order);
    let burst = Burst::new(
        Arc::new(move || lock(&order2).push("burst")),
        None,
        turns.clone(),
    );
    assert!(burst.watch().unwrap());
    burst.ask();
    let order3 = Arc::clone(&order);
    turns.to_main(Box::new(move || lock(&order3).push("queued after the ask")));
    turns.run();
    assert_eq!(*lock(&order), ["queued after the ask", "burst"]);
}

#[test]
fn a_worker_asking_lands_on_the_main_thread_once() {
    let turns = FakeTurns::new(true);
    let sent_on = Arc::new(Mutex::new(Vec::<bool>::new()));
    let (sent2, turns2) = (Arc::clone(&sent_on), Arc::clone(&turns));
    let burst = Burst::new(
        Arc::new(move || lock(&sent2).push(turns2.is_main())),
        None,
        turns.clone(),
    );
    assert!(burst.watch().unwrap());
    let (tx, rx) = mpsc::channel();
    let worker = {
        let burst = Arc::clone(&burst);
        crate::threads::start(
            "d1-test-worker",
            move || {
                burst.notify().unwrap();
                burst.notify().unwrap();
                tx.send(()).unwrap();
            },
            None,
        )
        .expect("worker starts")
    };
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(worker.wait(Duration::from_secs(20)), "worker ended");
    assert!(lock(&sent_on).is_empty(), "queued to the main thread");
    turns.run();
    assert_eq!(*lock(&sent_on), [true]);
}

#[test]
fn a_notice_not_started_yet_is_started_on_the_main_thread_by_a_worker_ask() {
    let turns = FakeTurns::new(true);
    let (burst, sent) = counted(&turns);
    let worker = {
        let burst = Arc::clone(&burst);
        crate::threads::start("d1-test-worker", move || burst.notify().unwrap(), None)
            .expect("worker starts")
    };
    assert!(worker.wait(Duration::from_secs(20)), "worker ended");
    assert!(!burst.started());
    turns.run();
    assert!(burst.started());
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}

#[test]
fn a_panicking_listener_does_not_stop_the_next_burst() {
    let turns = FakeTurns::new(true);
    let calls = Arc::new(AtomicUsize::new(0));
    let calls2 = Arc::clone(&calls);
    let burst = Burst::new(
        Arc::new(move || {
            if calls2.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("a listener failed");
            }
        }),
        None,
        turns.clone(),
    );
    assert!(burst.watch().unwrap());
    burst.notify().unwrap();
    turns.run();
    burst.notify().unwrap();
    turns.run();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn race_workers_asking_while_the_main_thread_runs_the_loop_lose_no_burst() {
    let turns = FakeTurns::new(true);
    let (burst, sent) = counted(&turns);
    assert!(burst.watch().unwrap());
    let mut workers = Vec::new();
    for _ in 0..4 {
        let burst = Arc::clone(&burst);
        workers.push(
            crate::threads::start(
                "d1-test-worker",
                move || {
                    for _ in 0..200 {
                        burst.notify().unwrap();
                    }
                },
                None,
            )
            .expect("worker starts"),
        );
    }
    for worker in workers {
        assert!(worker.wait(Duration::from_secs(20)), "worker ended");
        turns.run();
    }
    turns.run();
    let sent = sent.load(Ordering::SeqCst);
    assert!(sent >= 1, "at least the last burst is sent");
    assert!(
        !burst.pending.load(Ordering::SeqCst),
        "nothing is left pending"
    );
}

#[test]
fn a_start_that_failed_is_run_again_by_the_next_watch() {
    let turns = FakeTurns::new(true);
    let tries = Arc::new(AtomicUsize::new(0));
    let tries2 = Arc::clone(&tries);
    let burst = Burst::new(
        Arc::new(|| {}),
        Some(Arc::new(move |_| {
            if tries2.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(crate::error::GremlinError::Gremlin(
                    // UNLOGGED: a fake hook raising an arbitrary exception.
                    crate::error::ErrorText::unlogged("hook raised"),
                ))
            } else {
                Ok(())
            }
        })),
        turns.clone(),
    );
    assert!(burst.watch().is_err());
    assert!(!burst.started());
    assert!(burst.watch().unwrap());
    assert!(burst.started());
    assert!(burst.watch().unwrap());
    assert_eq!(
        tries.load(Ordering::SeqCst),
        2,
        "run again once, then not again"
    );
}
