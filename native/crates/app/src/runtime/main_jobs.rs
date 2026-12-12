// SPDX-License-Identifier: GPL-3.0-only

//! The main thread's job queue when there is no Qt event loop (test mode): Python's
//! `threads.main_call` and Qt's queued calls. The loop in `main` runs the jobs. It is the
//! notice hub's [`MainThread`] in test mode (the Qt GUI thread's twin is
//! `ui/src/main_thread_qt.rs`).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::Duration;

use gremlin_core::notices::MainThread;
use gremlin_core::sync::{lock, Event as Signal};

type Job = Box<dyn FnOnce() + Send>;

/// Jobs for the main thread, run in the order they were posted.
pub struct MainJobs {
    jobs: Mutex<VecDeque<Job>>,
    wake: Signal,
    /// The thread that made it: the main thread.
    main: ThreadId,
}

impl Default for MainJobs {
    /// Made on the main thread: the thread that makes it is the one that runs the jobs.
    fn default() -> Self {
        Self {
            jobs: Mutex::default(),
            wake: Signal::new(),
            main: std::thread::current().id(),
        }
    }
}

impl MainJobs {
    /// Queues `job` for the main thread and wakes it.
    pub fn post(&self, job: Job) {
        lock(&self.jobs).push_back(job);
        self.wake.set();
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
    fn a_job_may_post_another_which_runs_in_the_same_pass() {
        let jobs = Arc::new(MainJobs::default());
        let again = Arc::clone(&jobs);
        jobs.post(Box::new(move || again.post(Box::new(|| {}))));
        assert_eq!(jobs.run_pending(), 2);
    }
}
