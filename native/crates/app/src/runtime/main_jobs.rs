// SPDX-License-Identifier: GPL-3.0-only

//! The main thread's job queue: Python's `threads.main_call` and Qt's queued calls. Without
//! Qt (the headless test mode) the loop in `main` runs the jobs; with the Qt event loop (J3)
//! a waker asks Qt's main thread to run them on its next turn ([`MainJobs::set_waker`]). It
//! is the notice hub's [`MainThread`] without Qt (the Qt GUI thread's twin is
//! `ui/src/main_thread_qt.rs`).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::Duration;

use gremlin_core::notices::MainThread;
use gremlin_core::sync::{lock, Event as Signal};

type Job = Box<dyn FnOnce() + Send>;
/// What asks the main thread to run the queue (J3: a queued call into Qt's event loop).
type Waker = Box<dyn Fn() + Send + Sync>;

/// Jobs for the main thread, run in the order they were posted.
pub struct MainJobs {
    jobs: Mutex<VecDeque<Job>>,
    wake: Signal,
    /// The thread that made it: the main thread.
    main: ThreadId,
    /// Called after each post when set (the Qt event loop runs the queue then).
    waker: Mutex<Option<Waker>>,
}

impl Default for MainJobs {
    /// Made on the main thread: the thread that makes it is the one that runs the jobs.
    fn default() -> Self {
        Self {
            jobs: Mutex::default(),
            wake: Signal::new(),
            main: std::thread::current().id(),
            waker: Mutex::default(),
        }
    }
}

impl MainJobs {
    /// Queues `job` for the main thread and wakes it.
    pub fn post(&self, job: Job) {
        lock(&self.jobs).push_back(job);
        self.wake.set();
        if let Some(waker) = lock(&self.waker).as_ref() {
            waker();
        }
    }

    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Qt event loop (feature qt) wakes the queue")
    )]
    /// From now on each post also calls `waker`, which must make the main thread call
    /// [`MainJobs::run_pending`] (the Qt event loop's queued call, J3).
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Runs the queued jobs, oldest first; how many ran. Main thread only.
    pub fn run_pending(&self) -> usize {
        self.wake.clear();
        let mut ran = 0;
        // One at a time, the lock not held while a job runs (a job may post).
        loop {
            let job = lock(&self.jobs).pop_front();
            let Some(job) = job else {
                break;
            };
            job();
            ran += 1;
        }
        ran
    }

    #[cfg_attr(
        feature = "qt",
        allow(
            dead_code,
            reason = "the headless test mode without Qt (CI's parity corpus)"
        )
    )]
    /// Waits (bounded) for a job to be posted.
    pub fn wait(&self, limit: Duration) {
        self.wake.wait_timeout(limit);
    }
}

impl MainThread for MainJobs {
    fn is_main(&self) -> bool {
        std::thread::current().id() == self.main
    }

    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        MainJobs::post(self, job);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn jobs_run_in_order_on_the_thread_that_made_the_queue() {
        let jobs = Arc::new(MainJobs::default());
        assert!(MainThread::is_main(jobs.as_ref()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (q, s) = (Arc::clone(&jobs), Arc::clone(&seen));
        std::thread::spawn(move || {
            assert!(!MainThread::is_main(q.as_ref()));
            for i in 0..3 {
                let s = Arc::clone(&s);
                MainThread::post(q.as_ref(), Box::new(move || lock(&s).push(i)));
            }
        })
        .join()
        .unwrap();
        assert_eq!(jobs.run_pending(), 3);
        assert_eq!(*lock(&seen), vec![0, 1, 2]);
    }

    #[test]
    fn a_waker_is_called_after_each_post_with_the_job_queued() {
        let jobs = Arc::new(MainJobs::default());
        let woken = Arc::new(Mutex::new(Vec::new()));
        let (j, w) = (Arc::downgrade(&jobs), Arc::clone(&woken));
        jobs.set_waker(Box::new(move || {
            let queued = j.upgrade().map_or(0, |j| lock(&j.jobs).len());
            lock(&w).push(queued);
        }));
        jobs.post(Box::new(|| {}));
        jobs.post(Box::new(|| {}));
        assert_eq!(*lock(&woken), vec![1, 2]);
        assert_eq!(jobs.run_pending(), 2);
    }

    #[test]
    fn a_job_may_post_another_which_runs_in_the_same_pass() {
        let jobs = Arc::new(MainJobs::default());
        let again = Arc::clone(&jobs);
        jobs.post(Box::new(move || again.post(Box::new(|| {}))));
        assert_eq!(jobs.run_pending(), 2);
    }
}
