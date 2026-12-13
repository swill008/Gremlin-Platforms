// SPDX-License-Identifier: GPL-3.0-only

#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use super::*;

/// A foreground that the test moves; pid 9 has no readable path.
struct Fake {
    pid: AtomicU32,
}

impl ForegroundSource for Fake {
    fn foreground_pid(&self) -> u32 {
        self.pid.load(Ordering::SeqCst)
    }
    fn image_path(&self, pid: u32) -> String {
        match pid {
            9 | 0 => String::new(),
            n => format!("C:/games/game{n}.exe"),
        }
    }
}

const TICK: Duration = Duration::from_millis(5);

fn until(mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(TICK);
    }
    done()
}

fn watcher(pid: u32) -> (Arc<Fake>, Arc<Mutex<Vec<String>>>, ProcessMonitor) {
    let fake = Arc::new(Fake {
        pid: AtomicU32::new(pid),
    });
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink: Sink = {
        let seen = Arc::clone(&seen);
        Arc::new(move |path| lock(&seen).push(path))
    };
    let monitor = ProcessMonitor::with_period(fake.clone(), sink, TICK);
    (fake, seen, monitor)
}

#[test]
fn announces_once_per_change_not_per_poll() {
    let (fake, seen, monitor) = watcher(1);
    monitor.start().unwrap();
    assert!(until(|| lock(&seen).len() == 1));
    // Many polls of the same program add nothing (fails on a watcher without the de-duplication).
    std::thread::sleep(TICK * 10);
    assert_eq!(*lock(&seen), ["C:/games/game1.exe"]);
    fake.pid.store(2, Ordering::SeqCst);
    assert!(until(|| lock(&seen).len() == 2));
    std::thread::sleep(TICK * 10);
    assert_eq!(*lock(&seen), ["C:/games/game1.exe", "C:/games/game2.exe"]);
    monitor.stop();
}

#[test]
fn an_unreadable_program_is_not_announced() {
    let (fake, seen, monitor) = watcher(1);
    monitor.start().unwrap();
    assert!(until(|| lock(&seen).len() == 1));
    fake.pid.store(9, Ordering::SeqCst);
    std::thread::sleep(TICK * 10);
    // The old program's path is not sent again as if it were this one.
    assert_eq!(lock(&seen).len(), 1);
    // Back to the first program: a change from 9, so it is announced again.
    fake.pid.store(1, Ordering::SeqCst);
    assert!(until(|| lock(&seen).len() == 2));
    monitor.stop();
}

#[test]
fn stop_ends_the_thread_and_a_restart_announces_again() {
    let (_fake, seen, monitor) = watcher(3);
    monitor.start().unwrap();
    assert!(monitor.running());
    assert!(until(|| lock(&seen).len() == 1));
    monitor.stop();
    assert!(!monitor.running());
    // (The thread registry is shared with the other tests' monitors, so the name alone
    // cannot say this one ended; `stop` waited for its handle.)
    monitor.start().unwrap();
    assert!(until(|| lock(&seen).len() == 2));
    monitor.stop();
}

#[test]
fn a_second_start_while_running_makes_no_second_thread() {
    let (_fake, seen, monitor) = watcher(4);
    monitor.start().unwrap();
    monitor.start().unwrap();
    assert!(until(|| !lock(&seen).is_empty()));
    std::thread::sleep(TICK * 10);
    assert_eq!(lock(&seen).len(), 1);
    monitor.stop();
}
